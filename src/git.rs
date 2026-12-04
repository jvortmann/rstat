//! The git primitives. This is the only module that calls `gix`.
//! It only reads, and it never writes the index.

use std::path::Path;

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
}
