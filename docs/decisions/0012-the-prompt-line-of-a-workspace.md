# 12. The prompt line of a GitButler workspace

- Status: accepted, amended by record 0016. The plan dropped the long form on 2026-12-07.
- Date: 2026-12-06

## Context

In a GitButler workspace, the prompt line of record 0004 shows the branch of
HEAD, such as `[gitbutler/workspace][•]`. That name tells the user nothing.
`but` can also put HEAD on a lane in single-branch mode. The sidebar of the
GitButler app shows the stacks, the lanes, the pull requests and the commits
to push. The plan (decision 33) asks the prompt line to describe the
workspace in the same way.

The model already holds these facts:

- `target` gives the target branch and the counts that wait between it and
  the remote (record 0010).
- `stacks` gives the stacks, their lanes, the commits to push of each lane,
  and the pull request of each lane (records 0009 and 0011).

The user chose the symbols on 2026-12-06. Later that day the user added two
marks, one for GitButler mode and one for the target. The user also put a
space on each side of the arrow. A busy line in the trunk flow is then
`[⧓ ◎ trunk → main 2 ↑1][⧉2 ⑂3 #1 ↑4][•]`.

## Decision

- **The renderer picks the layout from the parts of the model.** A status
  with the part `target` or the part `stacks` gives the workspace line. A
  status with neither part gives the line of record 0004, byte for byte. So
  a plain repository does not change.
- **The workspace line has at most four groups**, each in brackets, in this
  order:
  1. The head group of record 0004. It shows only for a detached HEAD, so
     a rebase or a bisect stays visible, such as
     `[no branch, rebasing lane-a]`.
  2. The target group, when the part `target` is present. It stays second
     after a head group.
  3. The workspace group, when the part `stacks` is present.
  4. The marks group, with the change flags only. It is absent when the
     status has no flag. The counts of HEAD against its upstream do not
     show. The workspace group counts the commits to push of each lane.
- **The target group** starts with `⧓`, the mark of GitButler mode. Then
  comes `◎`, the mark of the target, and then the name of the target branch.
  - With an upstream, `↑N` and `↓N` follow: the commits to push and the
    commits to pull. An example is `[⧓ ◎ main ↑2 ↓1]`.
  - In the trunk flow, `→ <publish branch>` follows, with the commits that
    wait for the fast-forward. Then come `↑N` and `↓N` of the publish branch
    against its upstream. Then comes `!N`, the commits of the publish branch
    that the target does not have (`not_in_target`). An example is
    `[⧓ ◎ trunk → main 3 ↑2 ↓1]`.
  - The separator of the style stands on each side of the arrow.
- **The workspace group** has four counts:
  - `⧉N`: the stacks.
  - `⑂N`: the lanes (the branches) of all stacks.
  - `#N`: the lanes whose pull request is open or draft. A merged or a
    closed pull request does not count.
  - `↑N`: the commits to push of all lanes, the sum of `unpushed`.
- **A count of zero does not show.** A name always shows: the target branch,
  and `→ <publish branch>` in the trunk flow. So `[⧓ ◎ trunk → main]` says
  that nothing waits in the trunk flow.
- **The stack count is the one exception.** It always shows, also as `⧉0`.
  The workspace group is then never empty, and `[⧉0]` says that the
  workspace has no lane.
- **One space separates the parts of a group.**
- **The pull request count needs no new JSON field.** With no PR cache, no
  lane has `pr`, and the count is zero. A PR cache with no pull request also
  gives zero. A zero does not show, so the line is the same in both cases.
  The long form can add a field when it must tell the two cases apart.
- **The style holds the symbols and the paints.** `Style::default()` holds
  these values. The colors come from the palette of record 0006.

  | Part | Symbol | Paint |
  |---|---|---|
  | GitButler mode | `⧓` | blue (4) |
  | target | `◎` | bold, as a branch |
  | target branch | none | bold, as a branch |
  | fast-forward, `→ main 2` | `→` | cyan (6) |
  | ahead, target or publish branch | `↑` | cyan (6), as ahead |
  | behind, target or publish branch | `↓` | red (1), as behind |
  | not in the target | `!` | red (1) |
  | stacks | `⧉` | blue (4) |
  | lanes | `⑂` | blue (4) |
  | pull requests | `#` | green (2) |
  | commits to push of the lanes | `↑` | cyan (6) |
  | separator | one space | none |

## Consequences

- In single-branch mode, the name of the lane of HEAD does not show. The
  workspace group counts that lane.
- With no target key and HEAD on `gitbutler/workspace`, the model has no
  `target` and no `stacks`. The line is then the line of record 0004, such
  as `[gitbutler/workspace][•]`.
- A target key with a `refs/remotes/...` value gives `stacks` but no
  `target` (record 0010). The line then has no target group, so it has no
  `⧓` and no `◎`. The workspace group still shows the workspace.
- The line reads only the model, so it adds no read of the repository.
- The JSON does not change, and `version` stays 1.
