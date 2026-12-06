# 8. The `rstat.vcs` setting

- Status: accepted
- Date: 2026-12-06

## Context

Record 0007 lets detection pick the adapter. The user wants a switch that
overrides it, like the key `deltoids.tui.vcs` of deltoids. A user can then
read a GitButler project as plain git. A user can also say that every
repository must be a GitButler project.

Record 0007 also reads `gitbutler.project.targetRef` from every config file.
`but` writes the key to `.git/config` of the repository. A key in the global
config would then mark every repository as a GitButler project.

## Decision

- **The git config key `rstat.vcs` picks the adapter.** It has three values:
  - `auto` uses the detection of record 0007. This is the default, also when
    the key is absent.
  - `git` uses the git adapter. The JSON gives `workspace: "plain"`.
  - `gitbutler` uses the GitButler adapter.
- **rstat reads the key with the precedence of git.** The value in the
  repository wins over the global value, and the global value wins over the
  system value. rstat reads the key from the repository that detection asks.
  The environment variables `GIT_CONFIG_COUNT`, `GIT_CONFIG_KEY_<n>` and
  `GIT_CONFIG_VALUE_<n>` also set it, and they win over the files.
  `GIT_CONFIG_PARAMETERS`, which `git -c` sets, has no effect, because `gix`
  does not read it.
- **`gitbutler` falls back to `auto` when the GitButler adapter does not
  apply.** An example is a repository with no target key and HEAD on a
  normal branch. Detection then gives the git adapter, and the JSON gets a
  note. An error is not the answer: with a global `rstat.vcs = gitbutler`,
  the prompt would show `[rstat:1]` in each plain repository.
- **An unknown value works as `auto`, with a note.** deltoids also ignores a
  value that it does not accept. The values are lowercase, so `GitButler`
  is an unknown value.
- **The JSON gets the field `notes`.** It is a list of sentences for a
  person, such as the reason for a fallback. It is absent when it has no
  note. The JSON only adds a field, so `version` stays 1. The prompt line
  does not show the notes.
- **The adapter trait of record 0002 gets the method `name`.** It gives the
  value of `rstat.vcs` that selects the adapter: `git` or `gitbutler`.
- **rstat reads `gitbutler.project.targetRef` only from `.git/config`.** It
  ignores the key in the global and system config and in the environment.
  This replaces the first point of the detection in record 0007. HEAD on
  `gitbutler/workspace` or `gitbutler/integration` still marks a GitButler
  workspace, with no key.

## Consequences

- Today `gitbutler` gives the same adapter as `auto`. It only adds the note
  when the GitButler adapter does not apply. A later adapter, or a stricter
  GitButler detection, can make the two differ.
- A program that reads the JSON can find out why the workspace is `plain`.
- A typo in the value never stops the prompt. Only `rstat status --json`
  shows it.
