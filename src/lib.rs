//! `rstat` reads the state of a repository. The binary in `main.rs` prints it.

pub mod model;
pub mod render;

pub use model::{Status, Vcs};
