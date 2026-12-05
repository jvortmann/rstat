//! The adapter trait and the detection that picks an adapter for a folder.

use std::cell::OnceCell;
use std::path::Path;

use crate::{Error, Status, git};

/// One kind of repository, such as git or a GitButler workspace.
///
/// Detection calls `status` only after `applies` returned `true` for the same folder.
/// An adapter fills the model and prints nothing.
pub trait Adapter {
    /// Says whether this adapter reads the repository whose top folder is `folder`.
    fn applies(&self, folder: &Folder) -> Result<bool, Error>;

    /// Fills the status model for that repository. It returns `None` when the
    /// repository has nothing to show, such as before its first commit.
    fn status(&self, folder: &Folder) -> Result<Option<Status>, Error>;
}

/// A folder that detection asks the adapters about.
///
/// It opens each repository handle once, at the first request, so that the adapters share it.
pub struct Folder<'a> {
    path: &'a Path,
    git: OnceCell<Option<git::Repo>>,
}

impl<'a> Folder<'a> {
    pub fn new(path: &'a Path) -> Self {
        Folder {
            path,
            git: OnceCell::new(),
        }
    }

    /// The git repository whose top folder is this folder, or `None`.
    pub fn git(&self) -> Result<Option<&git::Repo>, Error> {
        if let Some(repo) = self.git.get() {
            return Ok(repo.as_ref());
        }
        let repo = git::Repo::open(self.path)?;
        Ok(self.git.get_or_init(|| repo).as_ref())
    }
}

/// Walks up from `start`. In each folder, it asks the adapters in their order,
/// the most specific first, and uses the first that applies.
pub fn detect(start: &Path, adapters: &[&dyn Adapter]) -> Result<Option<Status>, Error> {
    for path in start.ancestors() {
        let folder = Folder::new(path);
        for adapter in adapters {
            if adapter.applies(&folder)? {
                return adapter.status(&folder);
            }
        }
    }
    Ok(None)
}
