//! The adapter for a plain git repository.

use crate::detect::{Adapter, Folder};
use crate::{Error, Status, Vcs};

pub struct Git;

impl Adapter for Git {
    fn applies(&self, folder: &Folder) -> Result<bool, Error> {
        Ok(folder.git()?.is_some())
    }

    fn status(&self, folder: &Folder) -> Result<Status, Error> {
        let repo = folder
            .git()?
            .expect("detection calls status only after applies");
        Ok(Status {
            vcs: Vcs::Git,
            branch: repo.branch()?,
            upstream: repo.upstream()?,
            changes: repo.changes()?,
        })
    }
}
