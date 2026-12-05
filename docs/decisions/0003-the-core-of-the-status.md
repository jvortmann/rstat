# 3. The core of the status for a plain git repository

- Status: accepted
- Date: 2026-12-04

## Context

Step 3 of the plan fills the core of the status model for a plain git
repository. The spec is the zsh prompt of the user: `git_prompt_string` in
`zsh/conf/plugins/gitstatus.zsh` of the dots repository, and its test
`tests/zsh/conf/plugins/gitstatus_test.sh`. The prompt reads
`git status --porcelain=v2 --branch`. `rstat` reads the same facts with `gix`
(record 1) and must show the same marks.

## Decision

- **The JSON gets three fields.** They come beside `version`, `vcs` and
  `branch` of record 2.
  - `detached` replaces `branch` when HEAD points at a commit and not at a
    branch. It is `{"at": "<name>"}` when HEAD is still at the commit of the
    last checkout. It is `{"from": "<name>"}` when HEAD moved on from it.
    - The name is the short name of a tag or a remote branch, such as `v1`
      or `origin/main`. It is that name when the checkout went to a ref that
      points at that commit. Otherwise it is the short commit id.
    - This ports `wt_status_get_detached_from` in `wt-status.c` of git. That
      function reads the newest `checkout: moving from A to B` entry of the
      HEAD reflog. When the reflog has no such entry, `rstat` gives `at` and
      the short id of HEAD. Git shows "no branch" there.
  - `upstream` is `{"ahead": <n>, "behind": <n>}`. It is present only when
    the branch has an upstream (`branch.<name>.remote` and
    `branch.<name>.merge`) and its remote-tracking ref exists. `rstat` never
    fetches, so the counts are as of the last fetch.
  - `changes` holds five booleans, always present: `conflict`, `deleted`,
    `untracked`, `changed` and `staged`.
- **The five flags port the zsh patterns.** They test the two letters XY that
  `git status --porcelain=v2` prints for each file. `conflict` is an unmerged
  file with `UU`. `deleted` is Y equal to `D`. `untracked` is an untracked
  file. `changed` is Y equal to `T`, `M`, `R` or `C`. `staged` is X equal to
  `A`, `T`, `M`, `R`, `C` or `D`.
- **A conflict maps to the letters of git.** `gix` gives the kind of a
  conflict, not the letters. `rstat` maps BothDeleted to `DD`, AddedByUs to
  `AU`, DeletedByThem to `UD`, AddedByThem to `UA`, DeletedByUs to `DU`,
  BothAdded to `AA` and BothModified to `UU`. Then the same rules apply.
- **Before the first commit, `rstat` prints nothing,** as the prompt does. The
  `status` method of the `Adapter` trait now returns an `Option`. An adapter
  returns `None` when its repository has nothing to show. Detection still
  stops at that repository, so the status of a parent repository does not
  show.

## Consequences

- Only a `UU` conflict sets `conflict`. The other kinds show through the other
  flags: `UD` sets `deleted`, `AA` sets `staged`, and `UA` sets no flag. The
  port keeps these rules so that the prompt does not change. A later change
  can set `conflict` for each kind, and the prompt then changes with it.
- When the reflog of HEAD has no checkout entry, the prompt shows the short id
  of HEAD. Today it shows `no branch` there.
- A consumer reads `detached` when `branch` is absent.
- The JSON only adds fields, so `version` stays 1.
