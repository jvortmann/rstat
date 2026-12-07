# 16. The fast-forward count beside the target

- Status: accepted, amends record 0012
- Date: 2026-12-07

## Context

Record 0012 puts the fast-forward count after the name of the publish branch,
as in `[⧓ ◎ trunk → main 3 ↑2 ↓1]`. The count belongs to `trunk`, because
`trunk` holds the commits that `main` lacks (`main..trunk`). The user
wants the line to show what is in `trunk` and not in `main` yet as
`trunk 2 → main`. Beside `main`, the line shows how `main` differs from its
upstream.

## Decision

- **The count stands right after the target branch, before the arrow.** The
  line reads `trunk 3 → main`: three commits of `trunk` wait to go into
  `main`. An example is `[⧓ ◎ trunk 3 → main ↑2 ↓1]`.
- **`→ main` always shows.** With a count of 0, the line is
  `[⧓ ◎ trunk → main]`.
- **The facts about `main` stay after its name.** These are `↑N` and
  `↓N` against its upstream, and `!N`, the commits of `main` that
  `trunk` lacks (`not_in_target`).
- **The count and `→ main` are one cyan (6) span**, with the paint of
  `fast_forward`. The count and `→ main` were cyan before, and the style
  gets no new field.

A target with an upstream, such as `[⧓ ◎ main ↓4]`, and the plain git line
do not change.

## Consequences

- The JSON does not change, and `version` stays 1. The count is still
  `publish.fast_forward`.
- In the style table of record 0012, the fast-forward row with `→ main 2`
  now reads `2 → main`. The paint stays cyan (6).
