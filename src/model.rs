//! The status model. It does not depend on one kind of repository.
//! A part that an adapter cannot fill is `None`, and the JSON omits it.

use serde::Serialize;

mod pull_request;
mod target;
pub use pull_request::{PullRequest, PullRequestState};
pub use target::{Publish, Target};

/// How much of the status the caller asks for. Decision record 0014 gives the rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Detail {
    /// The parts that the prompt line shows: a lane has no `conflicted` and no `commits`.
    Summary,
    /// Every part, as the JSON shows it.
    Full,
}

/// The status of one repository.
#[derive(Debug, Serialize)]
pub struct Status {
    /// The kind of repository.
    pub vcs: Vcs,
    /// The kind of workspace on top of the repository. Absent for a kind of repository
    /// that has no such idea.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub workspace: Option<Workspace>,
    /// The target branch of the workspace, and the commits that wait between it and the remote.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<Target>,
    /// The branch (or bookmark) that is checked out.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    /// Where HEAD is when it points at a commit and not at a branch.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detached: Option<Detached>,
    /// An operation that stopped before its end, such as a rebase.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub operation: Option<Operation>,
    /// The commits ahead of and behind the upstream of the branch.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub upstream: Option<Upstream>,
    /// The kinds of change in the files.
    pub changes: Changes,
    /// Sentences for a person, such as why `rstat` did not use the adapter that the
    /// setting `rstat.vcs` names.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
    /// The stacks of a workspace, with their lanes. Decision record 0009 gives the rules.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stacks: Option<Vec<Stack>>,
    /// The setting `rstat.nerdfont`: the prompt line shows the icons of a Nerd Font.
    /// Decision record 0013 gives the rules. The JSON does not show it.
    #[serde(skip)]
    pub nerd_font: bool,
}

/// Where a detached HEAD is, with the name of a commit.
#[derive(Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Detached {
    /// HEAD is at the commit of the last checkout.
    At(String),
    /// HEAD moved on from the commit of the last checkout.
    From(String),
}

/// An operation in progress. Decision record 0005 gives the rules.
#[derive(Debug, Serialize)]
pub struct Operation {
    pub kind: OperationKind,
    /// Where the operation started, when the repository records it.
    #[serde(flatten, skip_serializing_if = "Option::is_none")]
    pub start: Option<Start>,
}

/// Where an operation started. The JSON has the field `branch` or the field `commit`.
#[derive(Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Start {
    /// The branch that the operation started on.
    Branch(String),
    /// The short id of the commit that the operation started on, when HEAD was detached.
    Commit(String),
}

/// The kind of an operation in progress.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum OperationKind {
    Rebase,
    Bisect,
    Am,
    Merge,
    CherryPick,
    Revert,
}

/// The counts of commits against the upstream, as of the last fetch.
#[derive(Debug, Serialize)]
pub struct Upstream {
    /// The commits on the branch that the upstream does not have.
    pub ahead: usize,
    /// The commits on the upstream that the branch does not have.
    pub behind: usize,
}

/// The kinds of change in the files. Each one is `true` when at least one file has it.
#[derive(Debug, Default, Serialize)]
pub struct Changes {
    /// A file that both sides changed in a merge (`UU`). Decision record 0003 says
    /// which flags the other kinds of conflict set.
    pub conflict: bool,
    /// A deletion of a file that you did not stage.
    pub deleted: bool,
    /// A file that the repository does not track.
    pub untracked: bool,
    /// A change to a file that you did not stage.
    pub changed: bool,
    /// A staged change.
    pub staged: bool,
}

/// The kind of repository.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Vcs {
    Git,
}

/// The kind of workspace on top of a git repository.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Workspace {
    /// A git repository with no workspace tool.
    Plain,
    /// A GitButler project.
    #[serde(rename = "gitbutler")]
    GitButler,
}

/// A stack of lanes in a workspace.
#[derive(Debug, Serialize)]
pub struct Stack {
    /// The lanes of the stack, the top lane first.
    pub lanes: Vec<Lane>,
}

/// A lane of a stack: a branch with its own commits.
#[derive(Debug, Serialize)]
pub struct Lane {
    /// The short name of the branch.
    pub name: String,
    /// The commits of the lane that the target and the lanes below it do not have.
    pub count: usize,
    /// The commits of `count` that the remote branch of the lane does not have. With no
    /// remote branch, all of them.
    pub unpushed: usize,
    /// The short name of the remote branch of the lane, such as `origin/lane-a`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remote: Option<String>,
    /// The commits of `count` that GitButler marked as conflicted. Absent with `Detail::Summary`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub conflicted: Option<usize>,
    /// A commit of `count` has the conflict marks of GitButler. With `Detail::Summary`, the
    /// trailer alone sets it. With `Detail::Full`, it is true when `conflicted` is more than
    /// 0. The JSON does not show it.
    #[serde(skip)]
    pub has_conflict: bool,
    /// The newest of those commits, newest first. Decision record 0009 gives the limit.
    /// Absent with `Detail::Summary`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub commits: Option<Vec<Commit>>,
    /// The pull request of the lane, from the PR cache of GitButler.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pr: Option<PullRequest>,
}

/// A commit of a lane.
#[derive(Debug, Serialize)]
pub struct Commit {
    /// The short id.
    pub id: String,
    /// The first line of the message.
    pub title: String,
    /// GitButler could not rebase the commit cleanly, and keeps both sides in it.
    pub conflicted: bool,
}
