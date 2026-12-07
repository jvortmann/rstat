# 10. The target of a GitButler project

- Status: accepted, but the plan dropped the long form on 2026-12-07.
- Date: 2026-12-06

## Context

A GitButler project has a target branch. The config key
`gitbutler.project.targetRef` in `.git/config` names it, for example
`refs/heads/main` (record 0007). The user must know which commits wait
between the target and the remote.

There are two flows:

- **With an upstream.** The target has `branch.<target>.remote` and
  `branch.<target>.merge`. `but merge` puts a lane on the target, and the user
  pushes the target.
- **The trunk flow.** The target, for example `trunk`, has no upstream, so a
  merge does not push. The user fast-forwards a publish branch, for example
  `main`, to the target. Then the user pushes `main`, which tracks
  `origin/main`. No GitButler config names `main`.

`rstat` never fetches, so each count is as of the last fetch. With a target
that has no upstream, `but pull --check` does not fetch `origin` either. Only
`git fetch` updates `origin/main`.

## Decision

- **The JSON gets the field `target` in a GitButler project.** It holds:
  - `branch`: the short name of the target, for example `trunk`.
  - `upstream`: `{"ahead": n, "behind": n}`, the counts of the target against
    its upstream. It has the shape of the field `upstream` of record 0003.
  - `publish`: the counts of the trunk flow. The next points give them.
- **A target with no upstream in the config is the trunk flow.** Then
  `rstat` finds the publish branch with these rules, in this order:
  1. The remote is `gitbutler.project.pushRemote` from `.git/config`, when
     the key exists. Else it is the only remote. Else it is `origin`.
  2. The publish branch is the local branch whose upstream is the target of
     the symbolic ref `refs/remotes/<remote>/HEAD`. When several local
     branches track that ref, the branch with the short name of the remote
     branch wins (`main` for `refs/remotes/origin/main`). Else the first
     branch by name wins.
  3. Else it is the branch that `init.defaultBranch` names, when that branch
     exists and has an upstream.
  4. Else there is no publish branch, and `publish` is absent.

  The target is never the publish branch. A target whose upstream is in the
  config is not the trunk flow. This holds also when its remote-tracking ref
  does not exist yet, because nobody fetched it. Then the field `target`
  holds only `branch`.
- **`publish` holds four fields:**
  - `branch`: the short name of the publish branch, for example `main`.
  - `fast_forward`: the commits of the target that the publish branch does
    not have (`main..trunk`). They wait for the fast-forward.
  - `upstream`: `{"ahead": n, "behind": n}`, the counts of the publish branch
    against its upstream. `ahead` is `origin/main..main`, the commits that
    wait for the push. `behind` is `main..origin/main`, the commits that wait
    for the pull.
  - `not_in_target`: the commits of the publish branch that the target does
    not have (`trunk..main`). It is present only when the count is more than
    zero. Then `main` is not an ancestor of the target, and a fast-forward of
    `main` to the target cannot occur.
- **A part that `rstat` cannot fill is absent, never null.** An `upstream`
  is absent when the config names no upstream, or when its remote-tracking
  ref does not exist. A count of zero stays, because `rstat` filled it. The
  exception is `not_in_target`, which is zero in the normal case.
- **The field `target` is absent when `rstat` cannot read the target.** This
  occurs with no key in `.git/config`, for example with HEAD on
  `gitbutler/workspace` and no key. It also occurs when the value is not
  `refs/heads/<branch>`, or when that branch does not exist.
- **The JSON only adds a field, so `version` stays 1.** The git adapter gives
  no `target`.

Three examples:

```json
"target":{"branch":"main","upstream":{"ahead":2,"behind":0}}
"target":{"branch":"trunk","publish":{"branch":"main","fast_forward":3,"upstream":{"ahead":2,"behind":1}}}
"target":{"branch":"trunk"}
```

## Deferred

An older GitButler can write a value `refs/remotes/<remote>/<branch>`. That
value maps to the local branch that tracks it. A later step adds the map.
Until then, the field `target` is absent for such a value.

## Consequences

- The prompt line and the long form can show what to fast-forward, what to
  push and what to pull. The long form must say that the counts are as of the
  last fetch.
- With an upstream on the target, `rstat` does not look for a publish branch.
- A publish branch that is not an ancestor of the target shows as
  `not_in_target`. The `px` alias of the user refuses to push in that case.
