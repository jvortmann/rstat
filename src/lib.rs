//! `rstat` reads the state of a repository. The binary in `main.rs` prints it.

mod adapters;
mod detect;
mod error;
mod git;
pub mod model;
pub mod render;

use std::path::Path;

pub use error::Error;
pub use model::{Status, Vcs};

/// Returns the status of the repository that holds `folder`, or `None` outside a repository.
pub fn status(folder: &Path) -> Result<Option<Status>, Error> {
    detect::detect(folder, adapters::ALL)
}
