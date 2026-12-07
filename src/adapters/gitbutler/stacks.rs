//! The stacks of a GitButler workspace, with their lanes. Decision record 0009 gives the rules.

use std::collections::HashSet;

use super::{TARGET_KEY, WORKSPACE_BRANCHES};
use crate::git::{Branch, CommitFacts, CommitId, Repo};
use crate::model::{Commit, Lane, Stack};
use crate::{Detail, Error};

/// The branches of GitButler that are no lane, such as `gitbutler/workspace`.
const TECHNICAL_BRANCHES: &str = "gitbutler/";

/// The trailer that GitButler adds to the message of a conflicted commit.
const CONFLICT_TRAILER: &str = "GitButler-Conflict";

/// The most commits that the JSON lists for one lane, as the sidebar of the app shows.
const COMMITS_PER_LANE: usize = 8;

/// The stacks of the workspace in `repo`, or `None` when the target is unknown. Each lane
/// has the parts that `detail` asks for.
pub fn read(repo: &Repo, detail: Detail) -> Result<Option<Vec<Stack>>, Error> {
    let Some(target) = target(repo)? else {
        return Ok(None);
    };
    let head = repo.head_commit()?;
    let workspace: HashSet<CommitId> = repo.commits_between(head, &[target])?.into_iter().collect();
    let mut lanes = Vec::new();
    for branch in repo.local_branches()? {
        if !branch.name.starts_with(TECHNICAL_BRANCHES) && workspace.contains(&branch.tip) {
            let reach = reach(repo, branch.tip, target)?;
            lanes.push((branch, reach));
        }
    }
    let mut stacks = Vec::new();
    let mut placed = HashSet::new();
    for tip in stack_tips(repo, head)? {
        if workspace.contains(&tip)
            && let Some(stack) = stack(repo, tip, target, &lanes, &mut placed, detail)?
        {
            stacks.push(stack);
        }
    }
    Ok(Some(stacks))
}

/// The commit of the target branch, or `None` when the config has no target or the
/// branch does not exist.
fn target(repo: &Repo) -> Result<Option<CommitId>, Error> {
    match repo.local_config_value(TARGET_KEY) {
        Some(target) => Ok(repo.ref_commit(&target)?),
        None => Ok(None),
    }
}

/// The tips of the stacks: the parents of the workspace commit, or HEAD in
/// single-branch mode.
fn stack_tips(repo: &Repo, head: CommitId) -> Result<Vec<CommitId>, Error> {
    let on_workspace = repo
        .branch()?
        .is_some_and(|branch| WORKSPACE_BRANCHES.contains(&branch.as_str()));
    if on_workspace {
        Ok(repo.parents(head)?)
    } else {
        Ok(vec![head])
    }
}

/// The commits that `tip` reaches and the target does not reach.
fn reach(repo: &Repo, tip: CommitId, target: CommitId) -> Result<HashSet<CommitId>, Error> {
    Ok(repo.commits_between(tip, &[target])?.into_iter().collect())
}

/// The stack whose top commit is `tip`, with each lane of `lanes` that `tip` reaches and
/// that no earlier stack holds. It is `None` when it has no lane.
fn stack(
    repo: &Repo,
    tip: CommitId,
    target: CommitId,
    lanes: &[(Branch, HashSet<CommitId>)],
    placed: &mut HashSet<String>,
    detail: Detail,
) -> Result<Option<Stack>, Error> {
    let stack_reach = reach(repo, tip, target)?;
    let mut stack: Vec<(&Branch, Vec<CommitId>)> = Vec::new();
    for (branch, branch_reach) in lanes {
        if stack_reach.contains(&branch.tip) && placed.insert(branch.name.clone()) {
            stack.push((branch, lower_tips(branch, branch_reach, lanes)));
        }
    }
    if stack.is_empty() {
        return Ok(None);
    }
    // A lane above another lane has more lanes below it.
    stack.sort_by(|(a, a_lower), (b, b_lower)| {
        b_lower.len().cmp(&a_lower.len()).then(a.name.cmp(&b.name))
    });
    let mut lanes = Vec::new();
    for (branch, lower) in stack {
        lanes.push(lane(repo, branch, target, &lower, detail)?);
    }
    Ok(Some(Stack { lanes }))
}

/// The tips of the other lanes that `branch` reaches: the lanes below it.
fn lower_tips(
    branch: &Branch,
    reach: &HashSet<CommitId>,
    lanes: &[(Branch, HashSet<CommitId>)],
) -> Vec<CommitId> {
    lanes
        .iter()
        .map(|(other, _)| other.tip)
        .filter(|tip| *tip != branch.tip && reach.contains(tip))
        .collect()
}

/// The lane of `branch`, with the commits that the target and the lanes below do not have.
/// With `Detail::Summary`, it reads no message, root tree or short id of these commits.
fn lane(
    repo: &Repo,
    branch: &Branch,
    target: CommitId,
    lower: &[CommitId],
    detail: Detail,
) -> Result<Lane, Error> {
    let mut hidden = vec![target];
    hidden.extend(lower);
    let commits = repo.commits_between(branch.tip, &hidden)?;
    let (conflicted, listed) = match detail {
        Detail::Summary => (None, None),
        Detail::Full => {
            let (conflicted, listed) = listed_commits(repo, &commits)?;
            (Some(conflicted), Some(listed))
        }
    };
    let remote = remote_branch(repo, &branch.name)?;
    let unpushed = match &remote {
        Some(remote) => {
            hidden.push(remote.tip);
            repo.commits_between(branch.tip, &hidden)?.len()
        }
        None => commits.len(),
    };
    Ok(Lane {
        name: branch.name.clone(),
        count: commits.len(),
        unpushed,
        remote: remote.map(|remote| remote.name),
        conflicted,
        commits: listed,
        pr: None,
    })
}

/// The number of conflicted commits in `commits`, and the first `COMMITS_PER_LANE` commits of
/// `commits`, each with its short id, title and conflicted flag.
fn listed_commits(repo: &Repo, commits: &[CommitId]) -> Result<(usize, Vec<Commit>), Error> {
    let mut listed = Vec::new();
    let mut conflicted = 0;
    for commit in commits {
        let facts = repo.commit_facts(*commit)?;
        let is_conflicted = is_conflicted(repo, *commit, &facts)?;
        conflicted += usize::from(is_conflicted);
        if listed.len() < COMMITS_PER_LANE {
            listed.push(Commit {
                id: repo.short_id(*commit)?,
                title: facts.title,
                conflicted: is_conflicted,
            });
        }
    }
    Ok((conflicted, listed))
}

/// Says whether GitButler marked the commit as conflicted: the message has the trailer
/// `GitButler-Conflict`, and the root tree has an entry `.auto-resolution` or `.conflict-*`.
/// It reads the root tree only for a message with the trailer.
fn is_conflicted(repo: &Repo, commit: CommitId, facts: &CommitFacts) -> Result<bool, Error> {
    let trailer = facts
        .trailer_keys
        .iter()
        .any(|key| key.eq_ignore_ascii_case(CONFLICT_TRAILER));
    if !trailer {
        return Ok(false);
    }
    Ok(repo
        .root_entries(commit)?
        .iter()
        .any(|name| name == ".auto-resolution" || name.starts_with(".conflict-")))
}

/// The remote branch of the lane `name`: its upstream, else the first
/// `refs/remotes/<remote>/<name>` that exists, with the remotes in their order by name.
fn remote_branch(repo: &Repo, name: &str) -> Result<Option<Branch>, Error> {
    if let Some(upstream) = repo.upstream_branch(name)? {
        return Ok(Some(upstream));
    }
    for remote in repo.remote_names() {
        let remote_branch = format!("{remote}/{name}");
        if let Some(tip) = repo.ref_commit(&format!("refs/remotes/{remote_branch}"))? {
            return Ok(Some(Branch {
                name: remote_branch,
                tip,
            }));
        }
    }
    Ok(None)
}
