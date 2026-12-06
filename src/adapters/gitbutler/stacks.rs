//! The stacks of a GitButler workspace, with their lanes. Decision record 0009 gives the rules.

use std::collections::HashSet;

use super::{TARGET_KEY, WORKSPACE_BRANCHES};
use crate::Error;
use crate::git::{Branch, CommitId, Repo};
use crate::model::{Commit, Lane, Stack};

/// The branches of GitButler that are no lane, such as `gitbutler/workspace`.
const TECHNICAL_BRANCHES: &str = "gitbutler/";

/// The most commits that the JSON lists for one lane, as the sidebar of the app shows.
/// The plan keeps this limit as an open question.
const COMMITS_PER_LANE: usize = 8;

/// The stacks of the workspace in `repo`, or `None` when the target is unknown.
pub fn read(repo: &Repo) -> Result<Option<Vec<Stack>>, Error> {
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
            && let Some(stack) = stack(repo, tip, target, &lanes, &mut placed)?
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
        lanes.push(lane(repo, branch, target, &lower)?);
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
fn lane(repo: &Repo, branch: &Branch, target: CommitId, lower: &[CommitId]) -> Result<Lane, Error> {
    let mut hidden = vec![target];
    hidden.extend(lower);
    let commits = repo.commits_between(branch.tip, &hidden)?;
    let mut listed = Vec::new();
    for commit in commits.iter().take(COMMITS_PER_LANE) {
        let facts = repo.commit_facts(*commit)?;
        listed.push(Commit {
            id: repo.short_id(*commit)?,
            title: facts.title,
        });
    }
    Ok(Lane {
        name: branch.name.clone(),
        count: commits.len(),
        commits: listed,
    })
}
