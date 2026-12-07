//! The adapter for a GitButler workspace. It reads plain git and never runs `but`.

mod pull_requests;
mod stacks;
mod target;

use crate::detect::{Adapter, Folder};
use crate::model::Workspace;
use crate::{Detail, Error, Status};

/// The config key where GitButler keeps its target branch. `but` writes it to the config file
/// of the repository, so a value in another config file has no effect.
const TARGET_KEY: &str = "gitbutler.project.targetRef";

/// The branches of the workspace commit. An older GitButler used `gitbutler/integration`.
const WORKSPACE_BRANCHES: [&str; 2] = ["gitbutler/workspace", "gitbutler/integration"];

pub struct GitButler;

impl Adapter for GitButler {
    fn name(&self) -> &'static str {
        "gitbutler"
    }

    fn applies(&self, folder: &Folder) -> Result<bool, Error> {
        let Some(repo) = folder.git()? else {
            return Ok(false);
        };
        if repo.local_config_value(TARGET_KEY).is_some() {
            return Ok(true);
        }
        // With no config key, HEAD on a workspace branch still marks a GitButler workspace.
        // An older GitButler made one, and kept its target in a file with no key.
        Ok(repo
            .branch()?
            .is_some_and(|branch| WORKSPACE_BRANCHES.contains(&branch.as_str())))
    }

    fn status(&self, folder: &Folder, detail: Detail) -> Result<Option<Status>, Error> {
        let repo = folder
            .git()?
            .expect("detection calls status only after applies");
        let Some(status) = super::git::core(repo, Workspace::GitButler)? else {
            return Ok(None);
        };
        let mut stacks = stacks::read(repo, detail)?;
        if let Some(stacks) = &mut stacks {
            pull_requests::add(repo, stacks);
        }
        Ok(Some(Status {
            target: target::read(repo, TARGET_KEY)?,
            stacks,
            ..status
        }))
    }
}
