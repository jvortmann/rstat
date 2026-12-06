# 7. The GitButler workspace

- Status: accepted, amended by record 0008
- Date: 2026-12-06

## Context

Version 2 adds GitButler. A GitButler workspace is also a git repository, so
the git adapter can already read it. The model needs one more fact: the kind
of workspace.

`but` writes the config key `gitbutler.project.targetRef` on its first run in
a repository. The value is a ref, for example `refs/heads/trunk`. The key
exists even before the first lane. HEAD is in one of three places:

- On `gitbutler/workspace`, when the workspace holds several lanes.
- On a lane branch, in single-branch mode.
- On the target, when the project has no lane.

An older GitButler used the branch `gitbutler/integration`. It kept its target
in a file, with no config key. The ref `refs/heads/gitbutler/target` is an
anchor of the `but` oplog. It is not a lane.

`rstat` never runs `but`. `but` takes a write lock, and a run costs about 30
milliseconds.

## Decision

- **The JSON gets the field `workspace`.** The git adapter gives `"plain"`.
  The GitButler adapter gives `"gitbutler"`. A later kind of repository with
  no such idea leaves the field absent. The JSON only adds a field, so
  `version` stays 1.
- **Detection asks the GitButler adapter before the git adapter.** This is
  the order of `adapters::ALL`.
  - When the config key exists, the adapter applies wherever HEAD is: on the
    workspace branch, on a lane, on the target, or detached.
  - With no key, it applies when HEAD is on `gitbutler/workspace` or
    `gitbutler/integration`.
  - It reads only the key and the name of HEAD, through the shared git
    primitives. It reads no other ref, so `gitbutler/target` has no effect.
- **The two adapters share one core.** The status of the GitButler adapter
  uses the function in `src/adapters/git.rs` that the git adapter uses, and
  sets `workspace` to `gitbutler`. The field `branch` stays the branch of HEAD.
  So the prompt line in a workspace has the plain form, such as
  `[gitbutler/workspace][•]` or `[trunk][•]`. A later step adds the workspace
  line.
- **The trait and `Folder` of record 0002 do not change.** The second adapter
  showed no misfit. `applies` and `status` take the shared git handle.

## Deferred

The value of the key, the target, has no use yet. The lanes and the target
counts of later steps need it. Then a value `refs/remotes/<remote>/<branch>`,
from an older GitButler, maps to the local branch that tracks it. A walk of
the lanes from the target to HEAD then tells two cases apart. One lane means
single-branch mode. No lane means HEAD is on the target.

## Consequences

- A repository where `but` ran once reports `gitbutler`, also with no lane.
- A detached HEAD in a project with the key reports `gitbutler`.
- Plain git cannot tell a lane from a branch that `git switch -c` made.
  GitButler treats both the same.
- The tests build the workspace with plain git. They set the key, and they
  make a `gitbutler/workspace` commit with one parent for each stack tip.
- A stub `but` that fails, first on `PATH`, shows that no `but` process
  starts.
