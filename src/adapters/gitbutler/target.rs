//! The target part of a GitButler project: decision record 0010.

use crate::model::Target;
use crate::{Error, git};

/// The target that the config key `key` names in `.git/config`, or `None` when the key
/// does not name a local branch that exists.
pub(super) fn read(repo: &git::Repo, key: &str) -> Result<Option<Target>, Error> {
    let Some(value) = repo.local_config_value(key) else {
        return Ok(None);
    };
    let Some(branch) = value.strip_prefix("refs/heads/") else {
        return Ok(None);
    };
    if !repo.has_branch(branch)? {
        return Ok(None);
    }
    let upstream = if repo.has_upstream(branch)? {
        repo.upstream_of(branch)?
    } else {
        None
    };
    Ok(Some(Target {
        branch: branch.to_string(),
        upstream,
    }))
}
