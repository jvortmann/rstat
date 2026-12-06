//! The adapter for a plain git repository.

use crate::detect::{Adapter, Folder};
use crate::model::Workspace;
use crate::{Error, Status, Vcs, git};

pub struct Git;

impl Adapter for Git {
    fn applies(&self, folder: &Folder) -> Result<bool, Error> {
        Ok(folder.git()?.is_some())
    }

    fn status(&self, folder: &Folder) -> Result<Option<Status>, Error> {
        let repo = folder
            .git()?
            .expect("detection calls status only after applies");
        core(repo)
    }
}

/// The core of the status of a git repository.
/// It is `None` before the first commit.
fn core(repo: &git::Repo) -> Result<Option<Status>, Error> {
    if repo.is_unborn()? {
        return Ok(None);
    }
    let branch = repo.branch()?;
    let detached = match branch {
        Some(_) => None,
        None => Some(repo.detached()?),
    };
    Ok(Some(Status {
        vcs: Vcs::Git,
        workspace: Some(Workspace::Plain),
        branch,
        detached,
        operation: repo.operation()?,
        upstream: repo.upstream()?,
        changes: repo.changes()?,
    }))
}
