//! The git primitives. This is the only module that calls `gix`.
//! It only reads, and it never writes the index.

mod branches;
mod graph;
mod history;

use std::cell::OnceCell;
use std::ops::ControlFlow;
use std::path::Path;
use std::sync::atomic::AtomicBool;

use gix::dir::walk::EmissionMode;
use gix::prelude::ObjectIdExt;
use gix::status::plumbing::index_as_worktree::{Change, Conflict, EntryStatus};
use gix::status::{Item, UntrackedFiles, index_worktree};

use crate::model::{Changes, Detached, Operation, OperationKind, Start, Upstream};

pub use graph::Graph;
pub use history::{Branch, CommitFacts, CommitId};

/// The memory limit of the gix cache for decoded objects. rstat reads some commits more than
/// once, in the trailer check and in the ahead/behind and target counts. The cache saves the
/// second decode. A non-zero user value in `gitoxide.objects.cacheLimit` or
/// `GIX_OBJECT_CACHE_MEMORY` wins.
const OBJECT_CACHE_BYTES: usize = 1024 * 1024;

/// An error that stops a read of the repository.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Gix(#[from] gix::Error),
    #[error("cannot read the reflog of HEAD")]
    Reflog(#[from] std::io::Error),
}

/// An open git repository.
pub struct Repo {
    repo: gix::Repository,
    /// The same repository with an object handle that never scans the pack folder again,
    /// for the short ids. Decision record 0014 says why.
    short_ids: OnceCell<gix::Repository>,
}

impl Repo {
    /// Opens the repository whose top folder is `dir`, or returns `None` when `dir` has no `.git`.
    pub fn open(dir: &Path) -> Result<Option<Repo>, Error> {
        if !dir.join(".git").exists() {
            return Ok(None);
        }
        let mut repo = gix::open(dir)?;
        repo.object_cache_size_if_unset(OBJECT_CACHE_BYTES);
        Ok(Some(Repo::new(repo)))
    }

    fn new(repo: gix::Repository) -> Repo {
        Repo {
            repo,
            short_ids: OnceCell::new(),
        }
    }

    /// The value of the config key `key`, such as `core.bare`, or `None` when it is not set.
    /// A value in the repository wins over the global value, as in git.
    pub fn config_value(&self, key: &str) -> Option<String> {
        self.repo
            .config_snapshot()
            .string(key)
            .map(|value| value.to_string())
    }

    /// The value of the config key `key` in a boolean form of git, such as `true`, `no` or
    /// `1`, or `None` when it is not set. A value that is not a boolean gives `Err` with that
    /// value. The precedence is the one of `config_value`.
    pub fn config_boolean(&self, key: &str) -> Option<Result<bool, String>> {
        match self.repo.config_snapshot().try_boolean(key) {
            Ok(value) => value.map(Ok),
            Err(_) => Some(Err(self.config_value(key).unwrap_or_default())),
        }
    }

    /// The value of the config key `key`, such as `core.bare`, in the config file of the
    /// repository, or `None` when that file does not set it. The global and the system
    /// config and the environment have no effect.
    pub fn local_config_value(&self, key: &str) -> Option<String> {
        self.repo
            .config_snapshot()
            .plumbing()
            .string_filter(key, |meta| meta.source == gix::config::Source::Local)
            .map(|value| value.to_string())
    }

    /// The git folder that the worktrees of the repository share, such as `.git`.
    pub fn common_dir(&self) -> &Path {
        self.repo.common_dir()
    }

    /// Says whether HEAD has no commit yet.
    pub fn is_unborn(&self) -> Result<bool, Error> {
        Ok(self.repo.head()?.is_unborn())
    }

    /// The short name of the branch that HEAD points to, or `None` when HEAD is detached.
    pub fn branch(&self) -> Result<Option<String>, Error> {
        Ok(self
            .repo
            .head_name()?
            .map(|name| name.shorten().to_string()))
    }

    /// Where HEAD is, when it points at a commit and not at a branch. This ports the function
    /// `wt_status_get_detached_from` in `wt-status.c` of git.
    pub fn detached(&self) -> Result<Detached, Error> {
        let Some((target, commit)) = self.last_checkout()? else {
            return Ok(Detached::At(self.short(self.repo.head_id()?.detach())?));
        };
        let name = self.checkout_name(&target, commit)?;
        if self.repo.head_id()? == commit {
            Ok(Detached::At(name))
        } else {
            Ok(Detached::From(name))
        }
    }

    /// The operation in progress, from the state files in the git folder of the worktree.
    pub fn operation(&self) -> Result<Option<Operation>, Error> {
        let dir = self.repo.path();
        // An am keeps its state in `rebase-apply` too, with the file `applying`. The order
        // of the checks is the order of `wt_status_check_rebase` in `wt-status.c` of git.
        let apply = dir.join("rebase-apply");
        let merge = dir.join("rebase-merge");
        let (rebase, am) = if apply.join("applying").is_file() {
            (None, true)
        } else if apply.is_dir() {
            (Some(apply), false)
        } else if merge.is_dir() {
            (Some(merge), false)
        } else {
            (None, false)
        };
        if let Some(state) = rebase {
            return Ok(Some(Operation {
                kind: OperationKind::Rebase,
                start: self.read_start(&state.join("head-name"))?,
            }));
        }
        if dir.join("BISECT_LOG").is_file() {
            return Ok(Some(Operation {
                kind: OperationKind::Bisect,
                start: self.read_start(&dir.join("BISECT_START"))?,
            }));
        }
        let in_progress = [
            (am, OperationKind::Am),
            (dir.join("MERGE_HEAD").is_file(), OperationKind::Merge),
            (
                dir.join("CHERRY_PICK_HEAD").is_file(),
                OperationKind::CherryPick,
            ),
            (dir.join("REVERT_HEAD").is_file(), OperationKind::Revert),
        ];
        Ok(in_progress
            .into_iter()
            .find(|(found, _)| *found)
            .map(|(_, kind)| Operation { kind, start: None }))
    }

    /// The counts of the branch against its upstream, or `None` when it has no upstream.
    pub fn upstream(&self) -> Result<Option<Upstream>, Error> {
        let Some(branch) = self.repo.head_name()? else {
            return Ok(None);
        };
        let Some(tracking) = self
            .repo
            .branch_remote_tracking_ref_name(branch.as_ref(), gix::remote::Direction::Fetch)
        else {
            return Ok(None);
        };
        let Some(mut upstream) = self.repo.try_find_reference(tracking?.as_ref())? else {
            return Ok(None);
        };
        let upstream = upstream.peel_to_id()?.detach();
        let local = self.repo.head_id()?.detach();
        Ok(Some(Upstream {
            ahead: self.commits_only_in(local, upstream)?,
            behind: self.commits_only_in(upstream, local)?,
        }))
    }

    /// The kinds of change in the files of the worktree and the index.
    pub fn changes(&self) -> Result<Changes, Error> {
        // The walk for untracked files runs beside the status, as in the status of `gix`.
        let walk = Repo::new(self.repo.clone());
        std::thread::scope(|scope| {
            let untracked = scope.spawn(move || walk.untracked());
            let mut changes = Changes::default();
            let items = self
                .repo
                .status(gix::progress::Discard)?
                .untracked_files(UntrackedFiles::None)
                .into_iter(None)?;
            for item in items {
                match item? {
                    Item::IndexWorktree(item) => add_worktree_change(&mut changes, &item),
                    Item::TreeIndex(_) => changes.staged = true,
                }
            }
            changes.untracked = untracked.join().expect("the walk does not panic")?;
            Ok(changes)
        })
    }

    /// Says whether the status shows an untracked file.
    fn untracked(&self) -> Result<bool, Error> {
        Ok(self.shows_untracked_files() && self.has_untracked_file()?)
    }

    /// Says whether the config key `status.showUntrackedFiles` lets the status show
    /// untracked files. Only `no` and the false forms of a boolean hide them. A value
    /// that is not valid shows them, as in the lenient config of `gix`.
    fn shows_untracked_files(&self) -> bool {
        let key = &gix::config::tree::Status::SHOW_UNTRACKED_FILES;
        let Some(value) = self.repo.config_snapshot().string(key) else {
            return true;
        };
        !matches!(
            key.try_into_show_untracked_files(&*value),
            Ok(UntrackedFiles::None)
        )
    }

    /// Says whether the worktree has an untracked file that the ignore rules do not hide.
    /// The walk stops at the first one, as git does. The walk of a `gix` status reads
    /// each file of an untracked folder before it gives the folder.
    fn has_untracked_file(&self) -> Result<bool, Error> {
        let index = self.repo.index_or_empty()?;
        let options = self
            .repo
            .dirwalk_options()?
            .emit_untracked(EmissionMode::Matching);
        let mut delegate = FirstUntracked::default();
        self.repo.dirwalk(
            &index,
            Vec::<&str>::new(),
            &AtomicBool::default(),
            options,
            &mut delegate,
        )?;
        Ok(delegate.found)
    }

    /// The target and the new commit of the newest `checkout: moving from A to B`
    /// entry in the reflog of HEAD.
    fn last_checkout(&self) -> Result<Option<(String, gix::ObjectId)>, Error> {
        let head = self.repo.find_reference("HEAD")?;
        let mut log = head.log_iter();
        let Some(entries) = log.rev()? else {
            return Ok(None);
        };
        for entry in entries {
            let entry = entry?;
            let message = entry.message.to_string();
            if let Some((_, target)) = message
                .strip_prefix("checkout: moving from ")
                .and_then(|rest| rest.split_once(" to "))
            {
                return Ok(Some((target.to_string(), entry.new_oid)));
            }
        }
        Ok(None)
    }

    /// The name of a checkout of `target` at `commit`. When `target` is a ref that
    /// points at `commit`, it is the short name of `target`. Otherwise it is the
    /// short id of `commit`.
    fn checkout_name(&self, target: &str, commit: gix::ObjectId) -> Result<String, Error> {
        // A checkout of `HEAD` names no ref, so git gives the short id.
        if target != "HEAD"
            && let Ok(Some(mut reference)) = self.repo.try_find_reference(target)
            && reference.peel_to_id()? == commit
        {
            let name = reference.name().as_bstr().to_string();
            let short = name
                .strip_prefix("refs/tags/")
                .or_else(|| name.strip_prefix("refs/remotes/"))
                .unwrap_or(&name);
            return Ok(short.to_string());
        }
        self.short(self.repo.find_object(commit)?.id)
    }

    /// The branch or the commit in a state file of git, such as `head-name`. A branch
    /// loses `refs/heads/`, and a commit id becomes short. It is `None` for a detached
    /// HEAD or a missing file. This ports the function `get_branch` in `wt-status.c` of git.
    fn read_start(&self, file: &Path) -> Result<Option<Start>, Error> {
        let Ok(text) = std::fs::read_to_string(file) else {
            return Ok(None);
        };
        let text = text.trim_end_matches('\n');
        if text == "detached HEAD" {
            return Ok(None);
        }
        if let Ok(id) = gix::ObjectId::from_hex(text.as_bytes()) {
            return Ok(Some(Start::Commit(self.short(id)?)));
        }
        let branch = text.strip_prefix("refs/heads/").unwrap_or(text);
        Ok(Some(Start::Branch(branch.to_string())))
    }

    /// The short id of `id`, as `git rev-parse --short` gives it.
    fn short(&self, id: gix::ObjectId) -> Result<String, Error> {
        let repo = self.short_ids.get_or_init(|| {
            let mut repo = self.repo.clone();
            repo.objects.refresh_never();
            repo
        });
        match id.attach(repo).shorten() {
            Ok(short) => Ok(short.to_string()),
            // A pack from another process can be new. The default handle scans for it.
            Err(_) => Ok(id.attach(&self.repo).shorten()?.to_string()),
        }
    }

    /// The number of commits that `tip` reaches and `base` does not reach.
    fn commits_only_in(&self, tip: gix::ObjectId, base: gix::ObjectId) -> Result<usize, Error> {
        let mut count = 0;
        for commit in self.repo.rev_walk([tip]).with_hidden([base]).all()? {
            commit?;
            count += 1;
        }
        Ok(count)
    }
}

/// A delegate of the directory walk that stops at the first untracked entry.
#[derive(Default)]
struct FirstUntracked {
    found: bool,
}

impl gix::dir::walk::Delegate for FirstUntracked {
    fn emit(
        &mut self,
        entry: gix::dir::EntryRef<'_>,
        _collapsed_directory_status: Option<gix::dir::entry::Status>,
    ) -> gix::dir::walk::Action {
        if entry.status == gix::dir::entry::Status::Untracked {
            self.found = true;
            return ControlFlow::Break(());
        }
        ControlFlow::Continue(())
    }
}

/// Sets the flag for one difference between the index and the worktree.
fn add_worktree_change(changes: &mut Changes, item: &index_worktree::Item) {
    let index_worktree::Item::Modification { status, .. } = item else {
        return;
    };
    match status {
        EntryStatus::Conflict { summary, .. } => {
            add_conflict(changes, conflict_letters(*summary));
        }
        EntryStatus::Change(Change::Removed) => changes.deleted = true,
        EntryStatus::Change(
            Change::Modification { .. } | Change::Type { .. } | Change::SubmoduleModification(_),
        ) => {
            changes.changed = true;
        }
        _ => {}
    }
}

/// Sets the flags for a conflict from its two letters XY, with the rules of the zsh prompt.
fn add_conflict(changes: &mut Changes, [x, y]: [u8; 2]) {
    changes.conflict |= [x, y] == *b"UU";
    changes.deleted |= y == b'D';
    changes.staged |= b"ATMRCD".contains(&x);
}

/// The two letters XY that `git status --porcelain=v2` prints for a kind of conflict.
fn conflict_letters(kind: Conflict) -> [u8; 2] {
    *match kind {
        Conflict::BothDeleted => b"DD",
        Conflict::AddedByUs => b"AU",
        Conflict::DeletedByThem => b"UD",
        Conflict::AddedByThem => b"UA",
        Conflict::DeletedByUs => b"DU",
        Conflict::BothAdded => b"AA",
        Conflict::BothModified => b"UU",
    }
}
