//! The adapters, in the order that detection asks them: the most specific first.

mod git;

use crate::detect::Adapter;

pub const ALL: &[&dyn Adapter] = &[&git::Git];
