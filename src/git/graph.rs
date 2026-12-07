//! The commits that one walk reads, with their parents, so that later reads need no walk.

use std::collections::{HashMap, HashSet, VecDeque};

use super::{CommitId, Error, Repo};

/// Commits with their parents. A parent that the walk did not read has no entry.
pub struct Graph {
    parents: HashMap<CommitId, Vec<CommitId>>,
}

impl Repo {
    /// The commits that `tips` reach and that none of `hidden` reaches, with their parents.
    pub fn graph(&self, tips: &[CommitId], hidden: &[CommitId]) -> Result<Graph, Error> {
        let walk = self
            .repo
            .rev_walk(tips.iter().map(|tip| tip.0))
            .with_hidden(hidden.iter().map(|id| id.0))
            .all()?;
        let mut parents = HashMap::new();
        for info in walk {
            let info = info?;
            let ids = info.parent_ids.iter().map(|id| CommitId(*id)).collect();
            parents.insert(CommitId(info.id), ids);
        }
        Ok(Graph { parents })
    }
}

impl Graph {
    /// Says whether the graph has `commit`.
    pub fn contains(&self, commit: CommitId) -> bool {
        self.parents.contains_key(&commit)
    }

    /// Adds the commits of `other`.
    pub fn extend(&mut self, other: Graph) {
        self.parents.extend(other.parents);
    }

    /// The commits of the graph that `tip` reaches, `tip` too. It is empty when the graph
    /// does not have `tip`.
    pub fn reach(&self, tip: CommitId) -> HashSet<CommitId> {
        self.walk(tip, &HashSet::new()).into_iter().collect()
    }

    /// The commits of the graph that `tip` reaches and that none of `hidden` reaches. They
    /// come in the order of a breadth-first walk from `tip`, the default order of a walk of
    /// `gix`. A commit of `hidden` hides only the commits that it reaches in the graph, so a
    /// commit outside the graph hides nothing.
    pub fn commits_between(&self, tip: CommitId, hidden: &[CommitId]) -> Vec<CommitId> {
        let hidden = hidden.iter().flat_map(|id| self.reach(*id)).collect();
        self.walk(tip, &hidden)
    }

    /// A breadth-first walk from `tip`, with the parents in their order. It does not enter
    /// a commit of `hidden` or a commit outside the graph.
    fn walk(&self, tip: CommitId, hidden: &HashSet<CommitId>) -> Vec<CommitId> {
        let visible = |commit: &CommitId| self.contains(*commit) && !hidden.contains(commit);
        let mut commits = Vec::new();
        if !visible(&tip) {
            return commits;
        }
        let mut seen = HashSet::from([tip]);
        let mut queue = VecDeque::from([tip]);
        while let Some(commit) = queue.pop_front() {
            commits.push(commit);
            for parent in &self.parents[&commit] {
                if visible(parent) && seen.insert(*parent) {
                    queue.push_back(*parent);
                }
            }
        }
        commits
    }
}
