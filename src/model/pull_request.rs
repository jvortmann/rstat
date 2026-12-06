//! The pull request of a lane. Decision record 0011 gives the rules.

use serde::Serialize;

/// A pull request, as the PR cache of GitButler holds it.
#[derive(Debug, Clone, Serialize)]
pub struct PullRequest {
    pub number: i64,
    pub title: String,
    pub url: String,
    pub state: PullRequestState,
    /// When GitButler last synced the pull request, in local time with no zone.
    pub last_sync_at: String,
}

/// The state of a pull request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PullRequestState {
    Open,
    Draft,
    Closed,
    Merged,
}
