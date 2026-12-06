# 13. The Nerd Font setting

- Status: accepted
- Date: 2026-12-06

## Context

The workspace group of record 0012 uses Unicode symbols: `⧉` for the stacks,
`⑂` for the lanes and `#` for the pull requests. A terminal with a Nerd Font
can show icons that look more like the GitButler app. The user asked for an
option, off by default. It shows Nerd Font icons for the stacks, the
branches (lanes) and the pull requests.

A glyph that takes two cells in the terminal but one cell in zsh breaks the
prompt. zsh then puts the cursor in the wrong column, and the line editor
writes over the text. A scratch Herdr core (ghostty 1.3.2-dev) measured the
width of each glyph against the width that zsh gives:

- U+EBD2, U+F418 and U+F407 take one cell in both, as `⧓ ◎ → • ⧉ ⑂` do.
- U+2630 `☰` takes two cells in Herdr and one cell in zsh.

FiraCode Nerd Font has the three icons. It is not the Mono variant, and it
draws these icons wider than their one cell. The icon then covers the next
cell, and the count after it looks merged into the icon. The cell count
stays right: zsh and Herdr both count one cell for each icon.

## Decision

- **The git config key `rstat.nerdfont` turns on the Nerd Font icons.** It
  takes the boolean forms of git. Upper and lower case make no difference.
  The values `true`, `yes`, `on` or a number other than 0 mean true. The
  values `false`, `no`, `off`, `0` or an empty value mean false. A key with
  no `=` is true.
- **rstat reads the key as record 0008 reads `rstat.vcs`.** The value in the
  repository wins over the global value, and the global value wins over the
  system value. `GIT_CONFIG_COUNT` and its keys win over the files.
  `git -c` has no effect, because `gix` does not read it. rstat reads the
  key from the repository that detection uses.
- **Absent or false: the symbols of record 0012 stay.**
- **True: three symbols change**, and nothing else:

  | Count | Default | Nerd Font | Nerd Font name |
  |---|---|---|---|
  | stacks | `⧉` | U+EBD2 | `nf-cod-layers` |
  | lanes | `⑂` | U+F418 | `nf-oct-git_branch` |
  | pull requests | `#` | U+F407 | `nf-oct-git_pull_request` |

  Each icon has one space after it, before its count. The space is part of
  the symbol in the Nerd style, not of the renderer. The default style
  does not change: it keeps `⧉1 ⑂1 #8`.

  `⧓ ◎ → ↑ ↓ !`, the change marks, the brackets and the paints stay.
- **A value that is not a boolean works as false, with a note.** The note
  goes in `notes` of the JSON and quotes the value, as record 0008 does for
  an unknown value of `rstat.vcs`. The prompt line does not change.
- **The icons live in a style, not in the renderer.** `Style::nerd_font()`
  is the default style with the three symbols changed. The binary picks the
  style from the setting. `--no-color` empties the paints of either style.
  The renderer does not change.
- **Each glyph of each style takes one cell in zsh and in the terminal.** A
  test lists the measured glyphs. It fails for each other glyph outside
  ASCII in a style. It does not use the width that zsh gives,
  because zsh gives one cell for `☰` too.

## Consequences

- The terminal must use a Nerd Font. Without one, the three icons show as
  boxes or as the replacement glyph of the font.
- The Nerd line is wider by one cell for each icon that shows.
- The JSON does not show the setting. Only its note shows. `version` stays 1.
- The setting has no effect on the line of a plain repository, which uses
  none of the three symbols.
- A new glyph in a style needs a measurement in zsh and in the terminal
  first. Then it gets a line in the list of the test. Never use `☰` or an
  emoji.
