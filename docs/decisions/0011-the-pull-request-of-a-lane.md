# 11. The pull request of a lane

- Status: accepted, but the plan dropped the long form on 2026-12-07.
- Date: 2026-12-06

## Context

The GitButler app shows a PR mark and the PR title on a lane with a PR. Only
`but` knows the PR state, and plain git cannot read it. `rstat` never runs
`but` (records 0007 and 0008). A `but` call costs about 35 ms or more, and it
can wait on the GitButler write lock.

GitButler keeps the PRs in a file:

- Version 0.23.5 caches the PRs in the SQLite table `forge_reviews` of
  `.git/gitbutler/but.sqlite`. It has one row for each PR and one file for
  each repository.
- The app syncs the table every 15 minutes and on focus. The commands
  `but refresh`, `but status --refresh-prs` and `but pr` also write it. With
  the app closed, the rows can be old for any time.
- The file is in WAL mode. A read-only open with `mode=ro` creates
  `but.sqlite-shm` and `but.sqlite-wal` in `.git/gitbutler/`. Only the URI
  option `immutable=1` writes nothing and takes no lock.
- The schema has no public promise. The column `struct_version` is 4 in
  0.23.5, and GitButler drops the rows of another version. The file has
  `PRAGMA user_version`, which is 0. A value above 0 means that older
  GitButler versions must not open the file. One migration in 0.23.5 emptied
  the table.
- GitButler links a PR to a branch by `source_branch`. This is the short name
  of the remote branch that the branch pushes to. A PR from a fork matches
  only when a remote of the repository fetches from or pushes to that fork.

## Decision

- **Each lane of `stacks` (record 0009) gets the field `pr`** when the cache
  holds a PR for it. A lane with no PR has no field `pr`. The JSON only adds
  a field, so `version` stays 1.
- **`pr` has these fields:**
  - `number`, `title` and `state`.
  - `url`: the column `html_url`.
  - `last_sync_at`: the time of the last sync of that row, as GitButler
    writes it. It is local time with no zone, such as
    `2026-12-06 10:35:56.368498`. Each PR has its own value. A sync stamps
    the open rows and leaves the merged and closed rows as they are.
- **`state` is one of four values.** It is `merged` when `merged_at` has a
  value. Else it is `closed` when `closed_at` has a value. Else it is `draft`
  when `draft` is 1. Else it is `open`.
- **The read** uses the file `gitbutler/but.sqlite` in the git folder that
  the worktrees share. `rstat` opens it read-only with
  `file:<path>?immutable=1`, never with `mode=ro` or read-write. It skips the
  read when `PRAGMA user_version` is above 0. It selects only named columns,
  with `struct_version = 4`. It reads the file only when the workspace has at
  least one lane.
- **The read fails soft.** A missing file, a file that is no SQLite database,
  a missing table or column, a `user_version` above 0, or any other error
  gives no field `pr` on any lane. `rstat` shows no error and exits as usual.
- **The link to a lane.** The key of a lane is the short name of
  `branch.<lane>.merge`, without `refs/heads/`. With no such key, it is the
  name of the lane. A PR belongs to the lane whose key equals its
  `source_branch`. When several rows have the same `source_branch`, the row
  with the highest number wins.
- **A PR from a fork** is a row where `head_repo_is_fork` is 1. Its URL is
  `repository_https_url`, else `repository_ssh_url`. It belongs to a lane
  only when a remote matches it. A remote matches when its fetch URL or push
  URL has the same owner and repository name. The match ignores case. It
  does not compare the host. A fork row with no URL matches no remote.
- **The crate is `rusqlite`** with the feature `bundled`, so `rstat` needs no
  system SQLite (plan decisions 34 and 35). The binary grows by about 1.8 MB.

## Deferred

- `immutable=1` does not read the WAL. A commit that a GitButler connection
  did not yet checkpoint is not visible until that connection closes. A
  checkpoint during the read can give a torn page. Then the read fails, and
  no lane gets `pr`.
- `immutable=1` takes no lock, so a GitButler write does not block the read.
  The read gets the rows of the file as it is.
- GitButler picks between rows with one `source_branch` in this order: open
  first, then merged, then not from a fork, then the highest number. `rstat`
  takes the highest number only.
- GitButler lets a fork PR match when no remote URL names a forge repository.
  `rstat` needs a match.
- A path of the repository with `?`, `#` or `%` breaks the URI. The read then
  fails soft, and no lane gets `pr`.
- The table `ci_checks` holds the CI state. `rstat` does not read it.

## Consequences

- The prompt of a later step can count the PRs. The long form can show the PR
  title and "PRs as of <last_sync_at>".
- A schema change in GitButler makes the PRs disappear from the output.
  Nothing else breaks.
- A read costs under 1 ms in process (spike, step 9a of the plan). It starts
  no `but` process, and it leaves `.git/gitbutler/` as it was.
