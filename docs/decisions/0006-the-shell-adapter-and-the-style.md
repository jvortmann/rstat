# 6. The shell adapter and the style of the prompt line

- Status: accepted
- Date: 2026-12-05

## Context

Record 0004 makes bare `rstat` print the zsh prompt line, with each color code
between `%{` and `%}`. zsh reads these markers only in `PROMPT`. In a terminal,
bare `rstat` shows them as text: `%{%{%}%}[...main...][↑24••]`. Also,
`--no-color` was an option of `rstat` only, so `rstat status --no-color` failed
with "unexpected argument '--no-color'".

The user asked for these changes:

- `--no-color` is valid before and after the command.
- A terminal gets plain ANSI codes.
- The zsh markers go into an adapter that `rstat` uses when it finds zsh. A
  bash adapter comes later.
- The renderer gets the colors and the marks from the caller, from a default
  set, so that a later step can change them.

## Decision

- **A shell adapter is a seam.** The trait `Shell` in `src/shell.rs` has one
  method. It writes the escape codes of one paint and marks them as zero width.
  So the shell can count the width of the line. Version 1 has two adapters:
  - `Zsh` puts the codes between `%{` and `%}`.
  - `Ansi` writes the codes with no markers, for a terminal.

  A bash adapter (`\[` and `\]`) is one more type that has the trait, and one
  more value of `--shell`. Nothing else changes. The adapters own only the
  markers. The renderer in `src/render.rs` owns the layout (decision 16 of the
  plan).
- **The zsh adapter keeps the two pairs of markers of record 0004.** One pair
  goes around the paint, as the plugin does. One pair goes around each code, as
  the dots `colors` file does. So the bold branch has
  `%{%{\e(B\e[m%}%{\e[1m%}%}`, and the output is the same as
  `git_prompt_string`, byte for byte.
- **`--shell zsh|ansi` selects the adapter.** Without it, `rstat` uses these
  rules, in this order:
  1. When standard output is a terminal, it uses `ansi`.
  2. When the name of the parent process is `zsh`, it uses `zsh`. In a zsh
     prompt, `$(rstat)` has zsh as its parent.
  3. Otherwise it uses `ansi`.

  The zsh prompt of step 7 passes `--shell zsh`, so the detection only helps a
  person who types the command.
- **`rstat` reads the name of the parent process without a new process.** On
  Linux it reads `/proc/<parent id>/comm`. On macOS it calls `proc_name` of
  `libc`. `libc` is a dependency on macOS only. The build already held it,
  through `gix`, so no new crate comes in. One call takes 0.4 to 0.6
  microseconds on an Apple M3 Max, as the mean of 1,000 calls. The budget was
  0.5 milliseconds, so a cheaper rule is not necessary.
- **The renderer gets a style from the caller.** `Style` in `src/style.rs`
  holds:
  - a paint for the reset, the branch and the detached HEAD
  - for each mark, its symbol and its paint
  - the two brackets

  A paint is a list of codes. A code is the reset (terminfo `sgr0`), bold, or a
  color of the xterm 256-color palette (terminfo `setaf`). A code gives the
  bytes of `TERM=xterm-256color`, as record 0004 says.
  `Style::default()` gives the colors of the dots `colors` file and the marks
  of `gitstatus.zsh`. No config file exists yet.
- **`--no-color` selects the default style with empty paints.** It is a global
  option, valid before and after `status`. `status` prints JSON, which has no
  color, so the option has no effect there yet. The help text says so.

## Consequences

- In a pipe from a program that is not zsh, bare `rstat` now prints ANSI codes
  and no zsh markers. The tests that check the zsh bytes pass `--shell zsh`.
- The detection reads only the direct parent. When a script or `env` starts
  `rstat` in a prompt, `rstat` prints ANSI codes. Then pass `--shell zsh`.
- A paint with no codes writes nothing, also no markers. So `--no-color` prints
  the same text with each adapter.
- Record 0004 says that `--no-color` is for a shell that is not zsh. This
  record replaces that item: `--shell ansi` is for a terminal, and a later
  adapter is for each other shell.
