# 2. One adapter for each kind of repository, behind a trait

- Status: accepted
- Date: 2026-12-04

## Context

`rstat` does not depend on one kind of repository. The plan has two adapters:
git and GitButler. A GitButler workspace is also a git repository, but it
reports other facts. They are the target with its ahead and behind, the
stacks, the lanes and the commits of each lane. Other kinds, such as Jujutsu, can come
later.

## Decision

- **The status model is neutral.** `src/model.rs` holds the parts that an
  adapter fills. A part that an adapter cannot fill is `None`, and the JSON
  omits it. The JSON names are `version` (now 1), `vcs` (`"git"`) and
  `branch`. The GitButler adapter adds `workspace`, with the value `plain`
  or `gitbutler`.
- **The `Adapter` trait is the seam.** It is in `src/detect.rs` and has two
  methods. `applies` says whether the adapter reads the repository in a
  folder. `status` fills the model for that folder. An adapter prints
  nothing. The renderers in `src/render.rs` pick their layout from the parts
  that the model holds.
- **Detection picks the adapter.** It walks up from the current folder. In
  each folder, it asks the adapters in the order of `adapters::ALL`, the most
  specific first. The first adapter that applies wins. The list now holds git
  only. GitButler goes before git, and a `.jj` adapter goes before git.
- **A `Folder` shares the repository handles.** `Folder::git` opens the git
  repository at the first request and keeps it. All adapters use that handle.

The GitButler adapter fits this trait:

- Its `applies` reads the config key `gitbutler.project.targetref` and the
  name of HEAD through `Folder::git`. When it does not apply, the git adapter
  uses the same handle, so the repository opens once.
- Its `status` reads the refs, the ancestry and the worktree status through the
  same git primitives.

## Consequences

- The GitButler adapter can change the trait where it shows a misfit.
- A new kind adds one adapter. When it needs its own handle, it adds one more
  field to `Folder`, opened at the first request.
- The trait and `Folder` are private to the crate. The library interface is
  `rstat::status`, the model, the renderers and the error type. The tests use the command
  line only.
- Record 0007 replaces two points above. The git adapter also gives
  `workspace`, with the value `plain`, and the GitButler adapter gives
  `gitbutler`. `adapters::ALL` now holds the GitButler adapter, then the git
  adapter.
