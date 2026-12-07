# Changelog

This file lists the changes of each release of rstat, newest first. The format follows Keep a Changelog. The crate version is not the `version` field of the JSON schema.

## [0.2.2] - 2026-12-07

### Added

- In a GitButler workspace, the prompt line shows `ϞN` in red after `#N`. N is the number of lanes with a commit that GitButler marked as conflicted, such as after a `but pull`. It uses the same rule as the `conflicted` field of `rstat status`.
- The speed bench `bench/speed.zsh` times a generated GitButler workspace, built without `but`. That case needs the `sqlite3` program. The option `-r` times a repository in place and writes nothing there.
- The README describes the GitButler workspace. It covers the prompt line, the `target` field of the JSON, the speed budget of 18 ms and the bench options. It also explains why the workspace `↑N` counts every lane commit after a rebase. This lasts until you push the lane again.

### Changed

- In the trunk flow, the count of commits that wait for the fast-forward of `main` stands after the target branch. The prompt shows `[⧓ ◎ trunk 2 → main ↑1]` in place of `[⧓ ◎ trunk → main 2 ↑1]`. The arrow and `main` also show when the count is 0.
- rstat keeps a 1 MiB cache of decoded git objects. A commit that it reads again comes from memory. In the bench workspace, the median prompt call went from 12.0 to 10.6 ms. A non-zero limit in `gitoxide.objects.cacheLimit` wins. So does one in `GIX_OBJECT_CACHE_MEMORY`.

## [0.2.1] - 2026-12-06

### Added

- The git config key `rstat.nerdfont` shows Nerd Font icons in the workspace group. The icons mark the stacks, the lanes and the pull requests. Each icon has a space after it. The key is off by default and takes the boolean forms of git. A value that is not a boolean works as false. rstat then adds a note to `notes`.

### Changed

- The prompt line in a GitButler workspace is faster. rstat reads the lane commits in one walk. It reads the root tree only for a commit with the `GitButler-Conflict` trailer. It scans the pack folder once for short ids. The release build uses settings for speed. In a real workspace with 4 stacks and 9 lanes, the median went from 20.1 to 10.7 ms.
- A panic stops the process at once, in place of exit status 101.

### Fixed

- A repository with a large untracked folder made rstat slow. The untracked check now stops at the first untracked file, as git does. In one such repository, a prompt call went from 77 to 7.7 ms.

## [0.2.0] - 2026-12-06

### Added

- The JSON field `workspace` gives `"gitbutler"` in a GitButler project and `"plain"` in a plain git repository. rstat detects a GitButler project from the key `gitbutler.project.targetRef` in `.git/config`, or from HEAD on `gitbutler/workspace` or `gitbutler/integration`. It never runs `but`.
- The git config key `rstat.vcs`, with the values `auto`, `git` and `gitbutler`, chooses the adapter. An unknown value works as `auto`. rstat then adds a note to the JSON field `notes`. When the named adapter does not apply, rstat uses `auto` and adds a note.
- In a GitButler workspace, the JSON gives `target`. It holds the counts of the target branch, or in the trunk flow the branch to fast-forward and push. The JSON also gives `stacks`. It holds the lanes of each stack. For each lane it holds the commit count, the commits to push, the conflicted commits and the 8 newest commits.
- In a GitButler workspace, each lane in the JSON field `stacks` gets `pr`, its pull request, from the PR cache of GitButler. This is experimental. When rstat cannot read the cache, the field is absent and nothing else breaks.
- In a GitButler workspace, the prompt line describes the workspace: `[⧓ ◎ trunk → main 2 ↑1][⧉2 ⑂3 #1 ↑4][•]`. The first group gives the target and its counts. The second gives the stacks, the lanes, the open pull requests and the lane commits to push. A detached HEAD shows first, in a group of its own.
- The README describes the GitButler detection, the key `rstat.vcs`, the JSON fields `workspace`, `notes`, `target` and `stacks`, and the prompt line of a workspace.

## [0.1.0] - 2026-12-05

### Added

- Bare `rstat` prints a prompt line for the shell, the same as the zsh prompt function that it replaces. The line shows the branch and `↑N` and `↓N` against the upstream. It shows `Ϟ` for a conflict, and a mark for deleted, untracked, changed and staged files.
- The prompt line of bare `rstat` and the JSON of `rstat status` show a detached HEAD by its name, as `git status` does. They also show a rebase, bisect, am, merge, cherry-pick or revert in progress.
- `rstat status` and `rstat status --json` print the status as JSON, schema version 1, with the fields `version`, `vcs`, `branch`, `detached`, `upstream`, `operation` and `changes`.
- Outside a repository, and before the first commit, rstat prints nothing and exits 0.
- The options `--no-color`, `--shell zsh|ansi` and `--version`. Without `--shell`, rstat picks the escaping from the terminal or the parent process. The options are also valid after `status`.
- rstat finds the repository from any subfolder. It reads plain git with `gix`. It never starts a `git` process and never writes to the repository.
- The speed bench `bench/speed.zsh` times rstat against the zsh prompt function.
- A README, the MIT license, and installation with `cargo install` or the mise cargo backend.
