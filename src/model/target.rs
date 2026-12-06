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
}
