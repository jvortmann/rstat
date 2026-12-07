//! The adapter for a plain git repository.

use crate::detect::{Adapter, Folder};
use crate::model::Workspace;
use crate::{Detail, Error, Status, Vcs, git};

pub struct Git;

impl Adapter for Git {
    fn name(&self) -> &'static str {
        "git"
    }

    fn applies(&self, folder: &Folder) -> Result<bool, Error> {
        Ok(folder.git()?.is_some())
    }

    fn status(&self, folder: &Folder, _detail: Detail) -> Result<Option<Status>, Error> {
        let repo = folder
            .git()?
            .expect("detection calls status only after applies");
        core(repo, Workspace::Plain)
    }
}

/// The core of the status of a git repository, with `workspace` as its kind of workspace.
/// It is `None` before the first commit.
pub(super) fn core(repo: &git::Repo, workspace: Workspace) -> Result<Option<Status>, Error> {
    if repo.is_unborn()? {
        return Ok(None);
    }
    let branch = repo.branch()?;
    let detached = match branch {
        Some(_) => None,
        None => Some(repo.detached()?),
    };
    Ok(Some(Status {
        target: None,
        vcs: Vcs::Git,
        workspace: Some(workspace),
        branch,
        detached,
        operation: repo.operation()?,
        upstream: repo.upstream()?,
        changes: repo.changes()?,
        notes: Vec::new(),
        stacks: None,
        nerd_font: false,
    }))
}
