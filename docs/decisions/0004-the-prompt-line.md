# 4. The prompt line

- Status: accepted, but the plan dropped the long form on 2026-12-07.
- Date: 2026-12-04

## Context

Step 4 of the plan makes bare `rstat` print the line that the zsh prompt
shows. Today `git_prompt_string` in `zsh/conf/plugins/gitstatus.zsh` of the
dots repository prints that line. The prompt puts the text into `PROMPT`, so
`rstat` must print the same bytes, with the color codes. The dots file
`zsh/conf/lib/colors` makes each code from the terminfo entry of `TERM`, and
puts it between `%{` and `%}`. The plugin puts each code between `%{` and `%}`
one more time.

## Decision

- **Bare `rstat` prints the prompt line.** The line is the branch in brackets,
  then the marks in brackets, such as `[main][↑1•]`. With no mark, the second
  pair of brackets is absent. Before the first commit and outside a
  repository, `rstat` prints nothing.
- **`rstat status` prints the JSON**, with or without `--json`, until a later
  step adds the long form. No `rstat prompt` command exists (question 7 of the
  plan).
- **`rstat` prints constant bytes for the codes.** They are the bytes that zsh makes for
  `TERM=xterm-256color`: `\e(B\e[m` resets, `\e[1m` is bold, and `\e[31m` to
  `\e[36m` are the colors. `rstat` reads no terminfo.
- **Each code keeps its two pairs of `%{` and `%}`,** as the prompt has today.
  zsh accepts them. A compare of the two outputs then shows no difference.
- **The name of the branch goes into the line as it is,** as in the zsh
  function. zsh expands a `%` in that name in both cases.
- **`--no-color` prints the text only.** A shell that is not zsh can use it.
- **The renderer reads only the model.** It picks its layout from the parts
  that the model holds (decision 16 of the plan).

## Consequences

- With a terminfo entry that has other bytes, `rstat` still prints the bytes
  of `xterm-256color`. For example, the reset of `tmux-256color` is `\e[m\x0f`.
  The terminal shows the same colors, but a byte compare with the zsh function
  then fails.
- The dots files do not set `$UNDER`. So a detached HEAD shows in yellow with
  no underline, in zsh and in `rstat`.
- During a rebase or a bisect, the line differs from the zsh function. In a
  rebase, the function prints the text that `git branch` gives for HEAD, such
  as `[no branch, rebasing side]`. `rstat` prints the detached name of the
  status model, such as `[HEAD detached from refs/heads/side]`. A bisect is
  the same kind of case, with `no branch, bisect started on main`. The cause
  is the detached-name rule of the git adapter (record 0003), not the
  renderer. The model has no state for an operation in progress, and a later
  step can add it. The `refs/heads/` in that name is a fault of the same rule.
- Record 0005 replaces the item above. Git keeps `refs/heads/` in a detached
  name, and the prompt line now shows a rebase and a bisect as zsh does.
- Record 0006 replaces the `--no-color` item above. `--shell ansi` is for a
  terminal, and a later adapter is for each other shell.
