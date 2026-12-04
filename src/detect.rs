//! The adapter trait and the detection that picks an adapter for a folder.

use std::path::Path;

use crate::{Error, Status};

/// One kind of repository, such as git or a GitButler workspace.
///
/// Detection calls `status` only after `applies` returned `true` for the same folder.
/// An adapter fills the model and prints nothing.
pub trait Adapter {
    /// Says whether this adapter reads the repository whose top folder is `folder`.
    fn applies(&self, folder: &Path) -> Result<bool, Error>;

    /// Fills the status model for that repository.
    fn status(&self, folder: &Path) -> Result<Status, Error>;
}

/// Asks the adapters in their order, the most specific first, and uses the first that applies.
pub fn detect(start: &Path, adapters: &[&dyn Adapter]) -> Result<Option<Status>, Error> {
    for adapter in adapters {
        if adapter.applies(start)? {
            return adapter.status(start).map(Some);
        }
    }
    Ok(None)
}
