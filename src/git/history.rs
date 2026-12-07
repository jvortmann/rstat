//! Reads of the commit graph: the local branches, the parents of a commit and walks.

use super::{Error, Repo};

/// The id of a commit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CommitId(gix::ObjectId);

/// A local branch and the commit at its tip.
pub struct Branch {
    /// The short name, such as `main` or `gitbutler/workspace`.
    pub name: String,
    pub tip: CommitId,
}

/// The facts of one commit.
pub struct CommitFacts {
    /// The first line of the message.
    pub title: String,
    /// The keys of the trailers of the message, such as `Signed-off-by`.
    pub trailer_keys: Vec<String>,
}

impl Repo {
    /// The facts of `commit`.
    pub fn commit_facts(&self, commit: CommitId) -> Result<CommitFacts, Error> {
        let commit = self.repo.find_commit(commit.0)?;
        let message = commit.message()?;
        let trailer_keys = message
            .body()
            .map(|body| {
                body.trailers()
                    .map(|trailer| trailer.token.to_string())
                    .collect()
            })
            .unwrap_or_default();
        Ok(CommitFacts {
            title: message.summary().to_string(),
            trailer_keys,
        })
    }

    /// The names of the entries in the root tree of `commit`.
    pub fn root_entries(&self, commit: CommitId) -> Result<Vec<String>, Error> {
        let commit = self.repo.find_commit(commit.0)?;
        let mut names = Vec::new();
        for entry in commit.tree()?.iter() {
            names.push(entry?.filename().to_string());
        }
        Ok(names)
    }

    /// The short id of `commit`, as `git rev-parse --short` gives it.
    pub fn short_id(&self, commit: CommitId) -> Result<String, Error> {
        self.short(commit.0)
    }

    /// The upstream of the local branch `name`, from `branch.<name>.remote` and
    /// `branch.<name>.merge`, or `None` when it has none or its ref does not exist.
    pub fn upstream_branch(&self, name: &str) -> Result<Option<Branch>, Error> {
        let Some(branch) = self
            .repo
            .try_find_reference(&format!("refs/heads/{name}"))?
        else {
            return Ok(None);
        };
        let Some(tracking) = self
            .repo
            .branch_remote_tracking_ref_name(branch.name(), gix::remote::Direction::Fetch)
        else {
            return Ok(None);
        };
        let Some(mut reference) = self.repo.try_find_reference(tracking?.as_ref())? else {
            return Ok(None);
        };
        Ok(Some(Branch {
            name: reference.name().shorten().to_string(),
            tip: CommitId(reference.peel_to_id()?.detach()),
        }))
    }

    /// The commit that HEAD points to.
    pub fn head_commit(&self) -> Result<CommitId, Error> {
        Ok(CommitId(self.repo.head_id()?.detach()))
    }

    /// The commit that the ref `name`, such as `refs/heads/main`, points to, or `None`
    /// when the ref does not exist.
    pub fn ref_commit(&self, name: &str) -> Result<Option<CommitId>, Error> {
        let Some(mut reference) = self.repo.try_find_reference(name)? else {
            return Ok(None);
        };
        Ok(Some(CommitId(reference.peel_to_id()?.detach())))
    }

    /// The parents of `commit`, in their order.
    pub fn parents(&self, commit: CommitId) -> Result<Vec<CommitId>, Error> {
        let commit = self.repo.find_commit(commit.0)?;
        Ok(commit
            .parent_ids()
            .map(|id| CommitId(id.detach()))
            .collect())
    }

    /// The local branches, with the commit at the tip of each.
    pub fn local_branches(&self) -> Result<Vec<Branch>, Error> {
        let references = self.repo.references()?;
        let mut branches = Vec::new();
        for reference in references.local_branches()? {
            let mut reference = reference?;
            let name = reference.name().shorten().to_string();
            let tip = CommitId(reference.peel_to_id()?.detach());
            branches.push(Branch { name, tip });
        }
        Ok(branches)
    }

    /// The commits that `tip` reaches and that none of `hidden` reaches, from the tip.
    pub fn commits_between(
        &self,
        tip: CommitId,
        hidden: &[CommitId],
    ) -> Result<Vec<CommitId>, Error> {
        let walk = self
            .repo
            .rev_walk([tip.0])
            .with_hidden(hidden.iter().map(|id| id.0))
            .all()?;
        let mut commits = Vec::new();
        for info in walk {
            commits.push(CommitId(info?.id));
        }
        Ok(commits)
    }
}
