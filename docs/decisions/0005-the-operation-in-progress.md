# 5. The operation in progress

- Status: accepted
- Date: 2026-12-04

## Context

Git can stop in the middle of an operation, such as a rebase or a bisect. The
zsh prompt `git_prompt_string` shows some of these operations. When HEAD is
detached, it prints the text that `git branch` gives for HEAD. Git makes that
text in the function `get_head_description` in `builtin/branch.c`:

- A rebase of a branch gives `no branch, rebasing side`.
- A rebase of a detached HEAD gives `no branch, rebasing detached HEAD <name>`.
  The name is the detached name of record 0003.
- A bisect gives `no branch, bisect started on main`. When the bisect started
  on a detached HEAD, the text has the short id of that commit.
- Each other operation gives the detached text of record 0003.

When HEAD is on a branch, the prompt prints the branch name for each
operation. The status model of record 0003 has no part for an operation.
So `rstat` printed the detached text during a rebase or a bisect (record 0004).

Record 0004 also says that `refs/heads/` in a detached name is a fault. That
is not correct. Git keeps `refs/heads/` in the name when the last checkout
went to a branch by its name. After `git switch --detach side`, `git status`
prints `HEAD detached at refs/heads/side`, and the zsh prompt prints the same
text. During a rebase, the name came from the checkout before the rebase.

## Decision

- **The JSON gets the field `operation`.** It is present only when an
  operation is in progress. It holds these fields:
  - `kind`: one of `rebase`, `bisect`, `am`, `merge`, `cherry-pick` and
    `revert`.
  - `branch`: the branch that the operation started on, when git records it.
    A rebase records the branch that it rebases, and a bisect records the
    branch that it started on.
  - `commit`: the short id of the commit that a bisect started on, when the
    bisect started on a detached HEAD.
  - For example: `{"kind": "rebase", "branch": "side"}`.
- **The field holds one operation.** When more than one is in progress,
  `rstat` takes the first in this order: rebase, bisect, am, merge,
  cherry-pick and revert. A rebase and a bisect come first, because they
  change the text of `git branch`, and git checks the rebase first.
- **The git adapter reads the state files of git.** They are in the git folder
  of the worktree:
  - `rebase-merge/`, or `rebase-apply/` with no `applying` file, is a
    rebase. The file `head-name` holds the branch. It holds
    `detached HEAD` for a rebase of a detached HEAD.
  - `BISECT_LOG` is a bisect. The file `BISECT_START` holds the branch, or
    the id of the commit when the bisect started on a detached HEAD.
  - `rebase-apply/applying` is an am. `MERGE_HEAD` is a merge,
    `CHERRY_PICK_HEAD` is a cherry-pick and `REVERT_HEAD` is a revert.
  - A name in `head-name` or `BISECT_START` loses `refs/heads/`, as in the
    function `get_branch` of git.
- **The prompt line shows a rebase and a bisect as git does.** When HEAD is
  detached, the line has the text of `git branch` in place of the detached
  text. When HEAD is on a branch, the line shows the branch.
- **A detached name keeps `refs/heads/`, as in git.**

## Consequences

- Bare `rstat` prints the same bytes as the zsh prompt during a rebase or a
  bisect.
- A merge, a cherry-pick, a revert and an am do not change the prompt line,
  as in zsh. Only the JSON shows them.
- When a merge stops during a bisect, the JSON shows the bisect only.
- Git also finds a cherry-pick or a revert from the file
  `sequencer/todo` when `CHERRY_PICK_HEAD` or `REVERT_HEAD` is absent. `rstat`
  does not read that file.
- The JSON only adds a field, so `version` stays 1.
