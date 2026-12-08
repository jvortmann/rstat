# rstat

rstat shows the state of the repository in the current folder.

## What it does

rstat is one Rust binary with two outputs. Bare `rstat` prints a prompt line for the shell. `rstat status` prints JSON for programs.

Version 1 of rstat is for plain git, and version 2 is for GitButler projects. [CHANGELOG.md](CHANGELOG.md) and the [releases page](https://github.com/jvortmann/rstat/releases) list what each release holds. The crate version is not the `version` field of the JSON schema. rstat reads plain git with `gix`, a git implementation in Rust. It never starts a `git` process. It never writes to the repository, so it does not touch the index and does not fetch.

With `--shell zsh` and `TERM=xterm-256color`, the prompt line matches, byte for byte, the output of the zsh prompt function that rstat replaces. The records in `docs/decisions/` (0003, 0004 and 0006) list the cases that differ.

## The prompt line

A branch `main` is 1 commit ahead and 1 behind its upstream. The repository has an untracked, a changed and a staged file:

```console
$ rstat --no-color
[main][↑1↓1•••]
```

The marks come in this order, each with its default color:

- `↑N` commits ahead of the upstream (cyan), `↓N` behind (red).
- `Ϟ` conflict (red).
- `•` deleted (red), `•` untracked (blue), `•` changed (yellow), `•` staged (green).

With no mark, the second pair of brackets is absent: `[main]`.

Other states:

- Detached HEAD: `[HEAD detached at a0a2464]` (yellow). The text says `from` when HEAD moved on.
- Rebase: `[no branch, rebasing side][Ϟ]`.
- Bisect: `[no branch, bisect started on main]`.
- Outside a repository, and before the first commit: no output, exit 0.

### In a GitButler workspace

In a GitButler project, the line describes the workspace, as the GitButler app does, and not the branch of HEAD. In the trunk flow, the target `trunk` has 2 commits that wait for the fast-forward of `main`. `main` has 1 commit to push. The workspace has 2 stacks with 3 lanes, 1 open pull request and 4 lane commits to push:

```console
$ rstat --no-color
[⧓ ◎ trunk 2 → main ↑1][⧉2 ⑂3 #1 ↑4][•]
```

The first group is the target. It starts with `⧓`, the mark of GitButler mode (blue). Then come `◎`, the mark of the target, and the target branch, in bold:

- With an upstream: `↑N` commits to push (cyan) and `↓N` commits to pull (red), such as `[⧓ ◎ main ↑2 ↓1]`.
- In the trunk flow, with no upstream: `N → main`, the commits of the target that wait for the fast-forward of `main` (cyan). The arrow and `main` show also when `N` is 0. Then come `↑N` and `↓N` of `main` against its upstream, and `!N`, the commits of `main` that the target does not have (red).

The second group is the workspace:

- `⧉N` stacks and `⑂N` lanes (blue).
- `#N` lanes with an open or a draft pull request (green). The count comes from the PR cache of GitButler. **Experimental**, see below.
- `ϞN` lanes with a commit that GitButler marked as conflicted, such as after a `but pull` (red). The worktree can stay clean.
- `↑N` lane commits that their remote branches do not have (cyan).

**Experimental: pull requests.** The PR info is experimental, because rstat reads the internal cache of GitButler directly: the table `forge_reviews` in `.git/gitbutler/but.sqlite`. This is for speed, and rstat stays self-contained. The read takes under 1 ms, while a run of `but` costs about 35 ms and needs `but` installed. A future GitButler release can change that table. Then rstat shows no PR info, because its checks make the read fail soft, and nothing else breaks.

The target counts and the lane counts come from the remote-tracking refs, so they are as of the last fetch. rstat never fetches.

The workspace `↑N` counts commits, not content. It counts the lane commits that the remote branch of each lane does not have. A rebase, such as the one that `but pull` makes, gives each lane commit a new id. The remote branch then has none of them. So every commit of each rebased lane counts, until you push the lane again. A lane with no remote branch counts all its commits.

A count of zero does not show. The stack count is the exception, so a workspace with no lane shows `[⧉0]`. The change marks follow in a last group. A detached HEAD, such as during a rebase, shows first in its own group, before the target group. Decision records 0012, 0015 and 0016 give the rules.

Options, also valid after `status`. Both have no effect on `status`, because it prints JSON:

- `--no-color`: no color codes.
- `--shell zsh|ansi`: how to escape the color codes. `zsh` puts each code between `%{` and `%}` for `PROMPT`. `ansi` writes plain codes for a terminal.

Without `--shell`, a terminal on stdout gives `ansi`. Else a zsh parent process gives `zsh`. Else the result is `ansi`. A script or `env` between zsh and rstat hides the zsh parent, so a zsh prompt must pass `--shell zsh`:

```zsh
setopt prompt_subst
PROMPT='$(rstat --shell zsh) %# '
```

#### Nerd Font icons

If the terminal uses a Nerd Font, such as FiraCode Nerd Font, the workspace group can show icons. They replace three symbols. Set the git config key `rstat.nerdfont` to true:

```sh
git config --global rstat.nerdfont true
```

```console
$ rstat --no-color
[⧓ ◎ main][ 4  9  8 ↑13][•]
```

| Count | Default | Nerd Font | Nerd Font name |
|---|---|---|---|
| stacks | `⧉` | `` (U+EBD2) | `nf-cod-layers` |
| lanes (branches) | `⑂` | `` (U+F418) | `nf-oct-git_branch` |
| pull requests | `#` | `` (U+F407) | `nf-oct-git_pull_request` |

Each icon has a space after it. Some Nerd Fonts draw an icon wider than its cell, and the space keeps the count apart from the icon. The other symbols do not change, and the key is off by default. It takes the boolean forms of git, such as `true`, `yes`, `on` and `1`. A value that is not a boolean works as false, and rstat adds a note to `notes`.

rstat reads the key as it reads `rstat.vcs` (see "How detection works"). The value in the repository wins over the global value, and `git -c` has no effect. Each icon takes one cell, as each default symbol does, so the zsh prompt stays aligned. Decision record 0013 gives the rules.

## JSON

`rstat status` and `rstat status --json` print the same JSON on one line.

Same repository as above:

```json
{"version":1,"vcs":"git","workspace":"plain","branch":"main","upstream":{"ahead":1,"behind":1},"changes":{"conflict":false,"deleted":false,"untracked":true,"changed":true,"staged":true}}
```

A merge stopped on a conflict:

```json
{"version":1,"vcs":"git","workspace":"plain","branch":"main","operation":{"kind":"merge"},"changes":{"conflict":true,"deleted":false,"untracked":false,"changed":false,"staged":false}}
```

Detached HEAD:

```json
{"version":1,"vcs":"git","workspace":"plain","detached":{"at":"a0a2464"},"changes":{"conflict":false,"deleted":false,"untracked":false,"changed":false,"staged":false}}
```

A GitButler workspace in the trunk flow, with one lane that has an open pull request. Its prompt line is `[⧓ ◎ trunk 2 → main ↑1][⧉1 ⑂1 #1 ↑1][•]`. rstat prints one line. Here `jq` formats it for reading:

```json
{
  "version": 1,
  "vcs": "git",
  "workspace": "gitbutler",
  "target": {
    "branch": "trunk",
    "publish": {
      "branch": "main",
      "fast_forward": 2,
      "upstream": {
        "ahead": 1,
        "behind": 0
      }
    }
  },
  "branch": "gitbutler/workspace",
  "changes": {
    "conflict": false,
    "deleted": false,
    "untracked": true,
    "changed": false,
    "staged": false
  },
  "stacks": [
    {
      "lanes": [
        {
          "name": "feat-search",
          "count": 2,
          "unpushed": 1,
          "remote": "origin/feat-search",
          "conflicted": 0,
          "commits": [
            {
              "id": "cadaa4f",
              "title": "Search as you type",
              "conflicted": false
            },
            {
              "id": "8365a8a",
              "title": "Add a search box",
              "conflicted": false
            }
          ],
          "pr": {
            "number": 7,
            "title": "Add a search box",
            "url": "https://github.com/<account>/demo/pull/7",
            "state": "open",
            "last_sync_at": "2026-12-07 10:30:00"
          }
        }
      ]
    }
  ]
}
```

Schema, version 1. A field that does not apply is absent, not null. A count that applies can be 0.

- `version`: `1`. New fields do not change it.
- `vcs`: the kind of repository, `"git"`.
- `workspace`: `"plain"` for a plain git repository, `"gitbutler"` for a GitButler project. "How detection works" says which adapter gives which value.
- `branch`: the checked-out branch. Absent with a detached HEAD. In a workspace, it is the branch that HEAD sits on, such as `gitbutler/workspace`, or a lane in single-branch mode.
- `detached`: `{"at": name}` when HEAD is at the commit of the last checkout. `{"from": name}` when it moved on. The name is a tag, a remote branch, a `refs/heads/<branch>` or a short commit id, as `git status` prints it. One exception: the HEAD reflog can have no checkout entry. Then rstat gives `at` and the short id, where git shows "no branch".
- `upstream`: `{"ahead": n, "behind": n}`. Present only when the branch has an upstream and its remote-tracking ref exists. The numbers are as of the last fetch.
- `operation`: present only during an operation that stopped. `kind` is `rebase`, `bisect`, `am`, `merge`, `cherry-pick` or `revert`. A rebase or a bisect that started on a branch adds `branch`. A bisect from a detached HEAD adds `commit`, a short id. Only one operation shows, the first of that list.
- `changes`: always present, with five booleans: `conflict` (both sides changed a file), `deleted` (unstaged delete), `untracked`, `changed` (unstaged change), `staged`.
- `notes`: a list of sentences for a person. One tells why rstat did not use the adapter that `rstat.vcs` names. One tells that `rstat.nerdfont` has a value that is not a boolean. Absent when there is no note. The prompt line does not show them.
- `target`: from the GitButler adapter only. Absent when rstat cannot find the target branch. Decision record 0010 has the rules. Fields:
  - `branch`: the target branch, such as `trunk`.
  - `upstream`: `{"ahead": n, "behind": n}` of the target against its upstream, as of the last fetch. Absent when the target has no upstream.
  - `publish`: present only in the trunk flow, when the target has no upstream. It names the branch that you fast-forward to the target and then push, such as `main`. rstat finds it as the local branch that tracks the default branch of the remote. Fields:
    - `branch`: that branch.
    - `fast_forward`: the commits of the target that it does not have.
    - `upstream`: `{"ahead": n, "behind": n}` against its own upstream. Absent when the branch has no upstream or its remote-tracking ref does not exist.
    - `not_in_target`: the commits of it that the target does not have. Absent when there are none.
- `stacks`: from the GitButler adapter only. The stacks of the workspace, in the order of the parents of the workspace commit. A workspace with no lane gives `[]`. Absent when rstat cannot read the target. Each stack has `lanes`, the top lane first. A lane has these fields:
  - `name`: the branch.
  - `count`: the commits of the lane that the target and the lanes below it do not have.
  - `unpushed`: the commits of `count` that the remote branch of the lane does not have. With no remote branch, all of them.
  - `remote`: the remote branch, such as `origin/lane-a`. Absent when there is none.
  - `conflicted`: the commits of `count` that GitButler marked as conflicted.
  - `commits`: the 8 newest commits, newest first, each with `id`, `title` and `conflicted`.
  - `pr`: the pull request of the lane (**experimental**, see "Experimental: pull requests" under "In a GitButler workspace"), with `number`, `title`, `url`, `state` (`open`, `draft`, `closed` or `merged`) and `last_sync_at`. It comes from the PR cache of GitButler in `.git/gitbutler/but.sqlite`. rstat opens it read-only, so the data is as old as the last sync. `last_sync_at` is local time with no zone, as GitButler writes it. Absent when the lane has no pull request, or when rstat cannot read the cache. Decision record 0011 has the details.

Outside a repository, and before the first commit: no output, exit 0. The records in `docs/decisions/` hold the details.

## How detection works

rstat walks up from the current folder. In each folder it asks the adapters, most specific first. The first adapter that applies wins, unless `rstat.vcs` names an adapter (see below). There are two adapters: GitButler first, then git.

The GitButler adapter applies when `.git/config` of the repository has the key `gitbutler.project.targetRef`, wherever HEAD is. `but` writes the key there. The key in the global or system config has no effect. With no key, the adapter applies when HEAD is on `gitbutler/workspace` or `gitbutler/integration`. It reads only that key and the name of HEAD. It never runs `but`.

The git config key `rstat.vcs` overrides the detection:

- `auto`: detection picks the adapter. This is the default, also when the key is absent.
- `git`: rstat uses the git adapter, so a GitButler project gives `workspace: "plain"`.
- `gitbutler`: rstat uses the GitButler adapter. Where it does not apply, rstat uses `auto` and adds a note to `notes`.

An unknown value works as `auto`, and rstat adds a note. The value in the repository wins over the global value, as in git:

```sh
git config --global rstat.vcs git   # every repository
git config rstat.vcs auto           # this repository
```

To try a value once, set it in the environment. rstat reads `GIT_CONFIG_COUNT`, but not `GIT_CONFIG_PARAMETERS`, so `git -c` has no effect on it:

```sh
GIT_CONFIG_COUNT=1 GIT_CONFIG_KEY_0=rstat.vcs GIT_CONFIG_VALUE_0=git rstat status
```

An adapter fills a neutral status model. Renderers (the prompt line and JSON) pick the layout. A shell adapter adds the zero-width markers.

The git adapter reads refs, config, the HEAD reflog and the worktree status through `gix`. The reflog gives the detached name, as git does. For an operation in progress, it reads the state files of git: `rebase-merge/`, `rebase-apply/`, `BISECT_LOG`, `MERGE_HEAD`, `CHERRY_PICK_HEAD` and `REVERT_HEAD`.

## Speed

The budget is 11 ms or less for one warm prompt call in a plain repository. In an earlier measurement, the zsh function that rstat replaces took about 11.5 ms. That figure set the budget. In a GitButler workspace, the budget is 18 milliseconds. That is the plain budget plus about 6.6 milliseconds to read the lanes from refs, with some slack.

The load on the machine differed from case to case. Each line says the load when it matters. The bench cases ran with `bench/speed.zsh` on an Apple M3 Max. Each bench case is 50 calls of `$(rstat)` in zsh.

- A plain clone, 331 tracked files in 115 folders. Median 7.2 to 8.2 ms, p95 8.0 to 10.1 ms, over 3 passes. The zsh function: 9.1 to 10.4 ms.
- A generated repository, 30,000 files in 3,300 folders. Median 78 to 95 ms. The zsh function: 53 ms. This misses the budget. `gix` has no untracked cache, and version 1 accepts that.
- No repository: 2.8 to 3.4 ms. No commit: 3.2 to 4.1 ms. A stopped rebase: 4.0 to 5.0 ms.
- A real GitButler project with 4 stacks and 9 lanes. Median 10.7 ms on a quiet machine.
- The generated workspace of the bench has 800 files, 9 lanes in 4 stacks and 117 lane commits. It has 8 open PRs. Median 11.8 to 13.5 ms, p95 13.5 to 20.5 ms, over 4 passes. Other builds gave a load average of 11 to 19.
- A real project with 4 lanes, under that load: p95 of 18.4 to 23.9 ms. That is over the budget. A run on a quiet machine is still to do.

Run it with `zsh -f bench/speed.zsh [options] WORKDIR </dev/null`. WORKDIR is a new or empty folder. Each run times five cases. They are a generated GitButler workspace, a generated large plain repository, no repository, no commit and a stopped rebase. The bench makes the workspace without `but`, but it needs the `sqlite3` program. It prints the median, the p95 and the prompt line of each case.

Options:

- `-c <source>[@<branch>]`: clone a repository as one more plain case. You can give it more than once.
- `-r <repository>`: time a repository in place, such as a real GitButler project. The bench writes nothing there. You can give it more than once.
- `-f <files>`: the number of files of the generated large repository. The default is 30000.
- `-p <file that defines git_prompt_string>`: time the zsh function too.
- `-n <runs>`: the number of runs. The default is 50.
- `-b <binary>`: the binary to time. The default is a release build.
- `-h`: show the usage.

## Install

You need a Rust toolchain.

```sh
cargo install --git https://github.com/jvortmann/rstat
```

With mise and its cargo backend, add this line to `~/.config/mise/config.toml` under `[tools]`:

```toml
"cargo:https://github.com/jvortmann/rstat" = "branch:main"
```

Then run `mise install`.

## Limits

- rstat detects a GitButler project and gives `workspace: "gitbutler"`. The JSON gives the stacks and their lanes, with their pull requests. With no target key in `.git/config`, the prompt line stays in the plain form, such as `[gitbutler/workspace][•]`.
- The prompt line counts lanes, not commits: `ϞN` is the number of lanes with a conflicted commit. The JSON gives the conflicted commits of each lane as a count in `conflicted`. It marks each listed commit with `conflicted`.
- `gix` cannot read a reftable repository.
- A warm repository with many folders is slower than git with its untracked cache.

## License

This tool is under the MIT license. See [LICENSE](LICENSE).
