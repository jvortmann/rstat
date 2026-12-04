# 1. Read git with `gix` only

- Status: accepted
- Date: 2026-12-04

## Context

`rstat` reads the state of a git repository each time a prompt draws. It can
read the repository with `gix`, a git implementation in Rust. It can also run
`git` as a child process and parse its output.

A spike measured both methods:

- In a repository of 331 files and 102 folders, the full prompt took 5.5 ms
  with `gix` and 10.6 ms with one `git` process.
- `gix` gave the same prompt marks as `git` in all 18 cases of the zsh prompt
  test. It needed two small additions. One maps each conflict kind to the two
  letters of `git`. The other ports the rule of `git` for the name of a
  detached HEAD.
- With a cold index, `gix` was 2 to 2.6 times faster than `git` at each size.
- `git` was faster only on a warm repository with many folders, because of its
  untracked cache. At 3,000 folders, `git` took 53 ms and `gix` took 80 ms.

## Decision

The git primitives in `src/git.rs` use `gix` 0.91 with the features
`max-performance`, `revision` and `status`. There is no `git` fallback.

`src/git.rs` is the only module that calls `gix`. `rstat` only reads. It
never writes the index, and it never runs `git`.

## Consequences

- A warm repository with many folders (about 300 or more) is slower than
  with `git` and its untracked cache.
- `gix` cannot read a reftable repository. The spike did not test it, so
  `rstat` can fail there.
- `gix` does not refresh the stat data in the index. After a tool changes many
  files, `rstat` stays slow until a `git` command refreshes the index. A write
  by `gix` made the next `git status` slower, so `rstat` must not write.
- A `git` fallback can go into `src/git.rs` later. The model, the adapter
  trait and the detection then stay as they are.
