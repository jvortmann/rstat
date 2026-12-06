//! The target part of a GitButler project: decision record 0010.

use crate::model::{Publish, Target};
use crate::{Error, git};

/// The config key where GitButler keeps the remote that it pushes to, when the user set one.
const PUSH_REMOTE_KEY: &str = "gitbutler.project.pushRemote";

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
    let (upstream, publish) = if repo.has_upstream(branch)? {
        (repo.upstream_of(branch)?, None)
    } else {
        (None, publish(repo, branch)?)
    };
    Ok(Some(Target {
        branch: branch.to_string(),
        upstream,
        publish,
    }))
}

/// The counts of the trunk flow for the target `target`, or `None` with no publish branch.
fn publish(repo: &git::Repo, target: &str) -> Result<Option<Publish>, Error> {
    let Some(branch) = publish_branch(repo, target)? else {
        return Ok(None);
    };
    let not_in_target = repo.commits_only_in_branch(&branch, target)?;
    Ok(Some(Publish {
        fast_forward: repo.commits_only_in_branch(target, &branch)?,
        upstream: repo.upstream_of(&branch)?,
        not_in_target: (not_in_target > 0).then_some(not_in_target),
        branch,
    }))
}

/// The local branch that tracks the default branch of the remote, else the branch that
/// `init.defaultBranch` names when it has an upstream. It is never the target.
fn publish_branch(repo: &git::Repo, target: &str) -> Result<Option<String>, Error> {
    let remote = remote(repo);
    let tracking = match repo.remote_head(&remote)? {
        Some(head) => branch_that_tracks(repo, &remote, &head)?,
        None => None,
    };
    let branch = match tracking {
        Some(branch) => Some(branch),
        None => default_branch(repo)?,
    };
    Ok(branch.filter(|branch| branch != target))
}

/// The local branch that tracks `head`, a ref of `remote`. When several branches track it,
/// the branch with the name of the remote branch wins, else the first by name.
fn branch_that_tracks(repo: &git::Repo, remote: &str, head: &str) -> Result<Option<String>, Error> {
    let branches = repo.branches_that_track(head)?;
    let name = head.strip_prefix(&format!("refs/remotes/{remote}/"));
    let same_name = branches.iter().find(|branch| Some(branch.as_str()) == name);
    Ok(same_name.or(branches.first()).cloned())
}

/// The remote of the publish branch: the push remote of GitButler in `.git/config`, else
/// the only remote, else `origin`.
fn remote(repo: &git::Repo) -> String {
    if let Some(remote) = repo.local_config_value(PUSH_REMOTE_KEY) {
        return remote;
    }
    match repo.remote_names().as_slice() {
        [only] => only.clone(),
        _ => "origin".to_string(),
    }
}

/// The branch that `init.defaultBranch` names, when it exists and has an upstream.
fn default_branch(repo: &git::Repo) -> Result<Option<String>, Error> {
    let Some(branch) = repo.config_value("init.defaultBranch") else {
        return Ok(None);
    };
    Ok(repo.has_upstream(&branch)?.then_some(branch))
}
