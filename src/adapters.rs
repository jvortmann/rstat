//! The adapters, in the order that detection asks them: the most specific first.

mod git;
mod gitbutler;

use crate::detect::Adapter;

/// A GitButler workspace is also a git repository, so GitButler comes first.
pub const ALL: &[&dyn Adapter] = &[&gitbutler::GitButler, &git::Git];
