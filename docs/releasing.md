# Releasing rstat

The push of an annotated tag starts a release. CI builds the binaries and the GitHub release on that tag, with dist. The release notes are the CHANGELOG entry of that version.

The release workflow arrives in a later step. Until then, a tag push makes no release.

## Notes come from the CHANGELOG

dist matches the heading `## [X.Y.Z] - YYYY-MM-DD` in `CHANGELOG.md` to the version of the tag. When the entry is missing, the release has no notes, and dist reports no error.

dist reads `CHANGELOG.md` at the tagged commit. So the entry must be in the bump commit, or in a commit before it. For 0.2.2, the bump commit held only `Cargo.toml` and `Cargo.lock`, and the CHANGELOG came in later commits. That order no longer works.

## Routine

1. Add the entry `## [X.Y.Z] - YYYY-MM-DD` to `CHANGELOG.md`, above the older entries. Use the Keep a Changelog sections `### Added`, `### Changed` and `### Fixed`. List user-visible changes only.
2. Set `version` in `Cargo.toml` to `X.Y.Z`. Run `cargo check` to update `Cargo.lock`. Commit `Cargo.toml`, `Cargo.lock` and `CHANGELOG.md` as `Bump the version to X.Y.Z`. The entry can also go in a commit before the bump.
3. When the bump commit is on another branch, merge it into `main` first. A merge can change its hash, so tag the bump commit as `main` holds it.

   Write the tag message to a file. The first line is `rstat X.Y.Z`, then a blank line, then the body of the CHANGELOG entry, which is its `###` sections. Make an annotated tag on the bump commit. Name it with the bare version and no `v`, such as `0.2.3`:

   ```console
   $ git tag -a X.Y.Z -F <file> --cleanup=verbatim <commit>
   ```

   The default cleanup removes the `### Added` lines as comments. The option `--cleanup=verbatim` keeps them.

   When you tag later than the commit, set the date of the tag to the date of the commit:

   ```console
   $ GIT_COMMITTER_DATE="$(git log -1 --no-show-signature --format=%cI <commit>)" git tag -a X.Y.Z -F <file> --cleanup=verbatim <commit>
   ```

4. Push `main`:

   ```console
   $ git push origin main
   ```

5. Push the tag. This starts the release:

   ```console
   $ git push origin X.Y.Z
   ```

After the release runs, check that the release page shows the CHANGELOG entry as its notes.
