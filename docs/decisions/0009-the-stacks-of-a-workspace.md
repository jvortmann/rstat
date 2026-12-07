# 9. The stacks of a GitButler workspace

- Status: accepted, but the plan dropped the long form on 2026-12-07.
- Date: 2026-12-06

## Context

The GitButler app shows each stack of the workspace with its lanes. Each lane
has a name, a count of commits to push, and its commits by title. A commit
that GitButler could not rebase cleanly shows as conflicted. `rstat` must give
the same facts without `but` (records 0007 and 0008).

Plain git has all of these facts:

- The target is the branch in the config key `gitbutler.project.targetRef`.
- The parents of the workspace commit are the tips of the stacks. In
  single-branch mode, HEAD is the only tip.
- A lane is a local branch whose tip is in `target..HEAD`. The branches
  `gitbutler/*` are technical branches of GitButler, and no lane.
- A lane on top of another lane in a stack holds the commits of the lower
  lane too. `git rev-list --count <target>..<lane>` counts them twice.
- `but push` writes `branch.<lane>.remote` and `branch.<lane>.merge`. With no
  such keys, the app uses `refs/remotes/<remote>/<lane>`.
- GitButler marks a conflicted commit in the commit itself. The message has a
  `GitButler-Conflict` trailer. The root tree has an entry `.auto-resolution`
  or an entry that starts with `.conflict-`.

## Decision

- **The JSON gets the field `stacks`** from the GitButler adapter. It is a
  list of stacks, in the order of the parents of the workspace commit. A
  workspace with no lane gives an empty list. The git adapter leaves the field
  absent. The JSON only adds a field, so `version` stays 1.
- **A stack is an object with the field `lanes`.** The top lane comes first,
  and each lane after it is the lane below.
- **A lane has these fields:**
  - `name`: the short name of the branch.
  - `count`: the commits of the lane that no lower lane and not the target
    has. A stacked lane does not count the commits of its base.
  - `unpushed`: the commits of `count` that the remote branch of the lane
    does not have. A lane with no remote branch counts all its commits.
  - `remote`: the short name of the remote branch, such as `origin/lane-a`.
    It is absent when the lane has none.
  - `conflicted`: the commits of `count` that GitButler marked as conflicted.
  - `commits`: the newest commits of the lane, at most 8, newest first. Each
    commit has `id` (the short id), `title` and `conflicted`.
- **The remote branch of a lane** is the upstream of the branch, from
  `branch.<lane>.remote` and `branch.<lane>.merge`. With no upstream, or
  with no ref for it, it is the first `refs/remotes/<remote>/<lane>` that
  exists. The remotes are in the order of
  their names.
- **A commit counts as conflicted** when the message has the trailer
  `GitButler-Conflict` and the root tree has an entry `.auto-resolution` or
  `.conflict-*`. The match of the trailer key ignores case, as git does for
  trailer keys. The title prefix `[conflict] ` has no effect, and the title
  keeps it.
- **The limit of 8 commits** is one constant, `COMMITS_PER_LANE`. The sidebar
  of the app shows about 8 commits, then "… N more". A consumer gets the
  number of the other commits from `count`. The user confirmed the limit of
  8 on 2026-12-06 (decision 39 of the plan).

## Deferred

- `rstat` reads a target key with a `refs/remotes/...` value as it is.
  GitButler maps it to the local branch that tracks it.
- With no target key, or with a key that names a ref that does not exist,
  `rstat` cannot tell the target. Then the field `stacks` is absent.
- Two lanes with the same tip in one stack have no order in plain git. Both
  count the same commits.
- A branch that the user made at a commit inside a lane is a lane for `rstat`.
  Plain git cannot tell it from a lane of GitButler.
- An older GitButler marked a conflicted commit with the header
  `gitbutler-conflicted`. `rstat` reads only the trailer.
- The app does not use `refs/remotes/<remote>/<lane>` when another branch
  tracks that ref. `rstat` does not check this.

## Consequences

- The prompt and the long form of later steps read the counts from the model.
- A consumer reads `stacks` only when `workspace` is `gitbutler`.
- The read makes one walk of `target..HEAD`, and a second walk only for the
  remote branches outside the workspace (record 0014). It starts no `but`
  process.
