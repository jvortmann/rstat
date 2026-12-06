//! Reads of branches and remotes by their names, such as the target of a workspace.

use super::{Error, Repo};
use crate::model::Upstream;

impl Repo {
    /// The counts of the local branch `branch` against its upstream. It is `None` when the
    /// branch does not exist, when the config names no upstream, or when the remote-tracking
    /// ref does not exist.
    pub fn upstream_of(&self, branch: &str) -> Result<Option<Upstream>, Error> {
        let Some(tracking) = self.upstream_ref(branch)? else {
            return Ok(None);
        };
        let Some(mut upstream) = self.repo.try_find_reference(&tracking)? else {
            return Ok(None);
        };
        let upstream = upstream.peel_to_id()?.detach();
        let local = self.branch_id(branch)?;
        Ok(Some(Upstream {
            ahead: self.commits_only_in(local, upstream)?,
            behind: self.commits_only_in(upstream, local)?,
        }))
    }

    /// Says whether the local branch `branch` exists.
    pub fn has_branch(&self, branch: &str) -> Result<bool, Error> {
        Ok(self.local_branch(branch)?.is_some())
    }

    /// Says whether the local branch `branch` exists and the config names its upstream. The
    /// remote-tracking ref may not exist.
    pub fn has_upstream(&self, branch: &str) -> Result<bool, Error> {
        Ok(self.upstream_ref(branch)?.is_some())
    }

    /// The full name of the remote-tracking ref that the config names as the upstream of the
    /// local branch `branch`, or `None` when the branch or the config does not exist.
    fn upstream_ref(&self, branch: &str) -> Result<Option<String>, Error> {
        let Some(local) = self.local_branch(branch)? else {
            return Ok(None);
        };
        let tracking = self
            .repo
            .branch_remote_tracking_ref_name(local.name(), gix::remote::Direction::Fetch);
        Ok(match tracking {
            Some(tracking) => Some(tracking?.as_bstr().to_string()),
            None => None,
        })
    }

    /// The ref of the local branch `branch`, or `None` when it does not exist.
    fn local_branch(&self, branch: &str) -> Result<Option<gix::Reference<'_>>, Error> {
        Ok(self
            .repo
            .try_find_reference(&format!("refs/heads/{branch}"))?)
    }

    /// The commit of the local branch `branch`.
    fn branch_id(&self, branch: &str) -> Result<gix::ObjectId, Error> {
        let mut reference = self.repo.find_reference(&format!("refs/heads/{branch}"))?;
        Ok(reference.peel_to_id()?.detach())
    }
}
