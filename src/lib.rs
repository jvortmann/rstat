//! `rstat` reads the state of a repository. The binary in `main.rs` prints it.

mod adapters;
mod detect;
mod error;
mod git;
pub mod model;
pub mod render;
pub mod shell;
pub mod style;

use std::path::Path;

pub use error::Error;
pub use model::{Detail, Status, Vcs};

/// Returns the status of the repository that holds `folder`.
/// It returns `None` outside a repository, and when the repository has nothing to show.
/// `detail` says which parts the status holds.
pub fn status(folder: &Path, detail: Detail) -> Result<Option<Status>, Error> {
    detect::detect(folder, adapters::ALL, detail)
}
