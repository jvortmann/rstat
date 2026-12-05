//! The git primitives. This is the only module that calls `gix`.
//! It only reads, and it never writes the index.

use std::path::Path;

use gix::status::plumbing::index_as_worktree::{Change, Conflict, EntryStatus};
use gix::status::{Item, index_worktree};

use crate::model::{Changes, Upstream};

/// An error from `gix`.
#[derive(Debug, thiserror::Error)]
#[error(transparent)]
pub struct Error(#[from] gix::Error);

/// An open git repository.
pub struct Repo {
    repo: gix::Repository,
}

impl Repo {
    /// Opens the repository whose top folder is `dir`, or returns `None` when `dir` has no `.git`.
    pub fn open(dir: &Path) -> Result<Option<Repo>, Error> {
        if !dir.join(".git").exists() {
            return Ok(None);
        }
        Ok(Some(Repo {
            repo: gix::open(dir)?,
        }))
    }

    /// The short name of the branch that HEAD points to, or `None` when HEAD is detached.
    pub fn branch(&self) -> Result<Option<String>, Error> {
        Ok(self
            .repo
            .head_name()?
            .map(|name| name.shorten().to_string()))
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
        let mut changes = Changes::default();
        let items = self.repo.status(gix::progress::Discard)?.into_iter(None)?;
        for item in items {
            match item? {
                Item::IndexWorktree(item) => add_worktree_change(&mut changes, &item),
                Item::TreeIndex(_) => changes.staged = true,
            }
        }
        Ok(changes)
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

/// Sets the flag for one difference between the index and the worktree.
fn add_worktree_change(changes: &mut Changes, item: &index_worktree::Item) {
    match item {
        index_worktree::Item::DirectoryContents { entry, .. } => {
            changes.untracked |= entry.status == gix::dir::entry::Status::Untracked;
        }
        index_worktree::Item::Modification { status, .. } => match status {
            EntryStatus::Conflict { summary, .. } => {
                add_conflict(changes, conflict_letters(*summary));
            }
            EntryStatus::Change(Change::Removed) => changes.deleted = true,
            EntryStatus::Change(Change::Modification { .. } | Change::Type { .. }) => {
                changes.changed = true;
            }
            _ => {}
        },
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
