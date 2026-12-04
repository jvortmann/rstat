//! The status model. It does not depend on one kind of repository.
//! A part that an adapter cannot fill is `None`, and the JSON omits it.

use serde::Serialize;

/// The status of one repository.
#[derive(Debug, Serialize)]
pub struct Status {
    /// The kind of repository.
    pub vcs: Vcs,
    /// The branch (or bookmark) that is checked out.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
}

/// The kind of repository.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Vcs {
    Git,
}
