/// An error that stops `rstat` from reading a repository.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("cannot read the git repository")]
    Git(#[from] crate::git::Error),
}
