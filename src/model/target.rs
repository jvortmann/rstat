//! The target part of a GitButler project. Decision record 0010 gives the rules.

use serde::Serialize;

use super::Upstream;

/// The target branch of a GitButler project.
#[derive(Debug, Serialize)]
pub struct Target {
    /// The short name of the target branch, such as `trunk`.
    pub branch: String,
    /// The counts of the target against its upstream.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub upstream: Option<Upstream>,
    /// The counts of the trunk flow, when the target has no upstream.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub publish: Option<Publish>,
}

/// The publish branch of the trunk flow, such as `main`. The user fast-forwards it to the
/// target and pushes it.
#[derive(Debug, Serialize)]
pub struct Publish {
    /// The short name of the publish branch.
    pub branch: String,
    /// The commits of the target that the publish branch does not have.
    pub fast_forward: usize,
    /// The counts of the publish branch against its upstream.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub upstream: Option<Upstream>,
    /// The commits of the publish branch that the target does not have. It is `None` when
    /// there is none, so when the publish branch is an ancestor of the target.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub not_in_target: Option<usize>,
}
