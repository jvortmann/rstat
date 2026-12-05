//! The git primitives. This is the only module that calls `gix`.
//! It only reads, and it never writes the index.

use std::path::Path;

use gix::status::plumbing::index_as_worktree::{Change, EntryStatus};
use gix::status::{Item, index_worktree};

use crate::model::Changes;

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
}

/// Sets the flag for one difference between the index and the worktree.
fn add_worktree_change(changes: &mut Changes, item: &index_worktree::Item) {
    match item {
        index_worktree::Item::DirectoryContents { entry, .. } => {
            changes.untracked |= entry.status == gix::dir::entry::Status::Untracked;
        }
        index_worktree::Item::Modification { status, .. } => match status {
            EntryStatus::Change(Change::Removed) => changes.deleted = true,
            EntryStatus::Change(Change::Modification { .. } | Change::Type { .. }) => {
                changes.changed = true;
            }
            _ => {}
        },
        _ => {}
    }
}
