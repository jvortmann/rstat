# 14. The detail of the status

- Status: accepted
- Date: 2026-12-06

## Context

The prompt line must take less than 18 milliseconds. In a workspace with 4
stacks, 9 lanes and 8 pull requests it took about 17.8 milliseconds. In a
smaller workspace it took about 9 milliseconds.

A timed build measured the parts in the big workspace:

| Part | Time |
|---|---|
| Short ids of the lane commits | 4.3 milliseconds |
| Messages and root trees of 68 commits | 1.4 milliseconds |
| Walks of the commits | 3.0 milliseconds |
| File status | about 4.3 milliseconds |
| Start and end of the process | about 4.1 milliseconds |

The short ids are slow because `gix` scans the pack folder again for each
short id, about 80 microseconds each. This is the default refresh mode.

The workspace group of record 0012 shows only four things. These are the
count of stacks, the count of lanes, the open and draft pull requests, and
the sum of `unpushed`. It shows no commit of a lane: no short id, no title
and no conflict mark. The `conflicted` count of each lane does not show
either.

Record 0009 reads the commits with one walk of `target..<tip>` for each lane,
each stack and each remote branch.

## Decision

1. **The caller asks for a detail.** `rstat::status(folder, detail)` takes
   `Detail::Summary` or `Detail::Full` and gives it to the adapter. Bare
   `rstat`, the prompt line, asks for `Summary`. `rstat status` asks for
   `Full`. `Detail` lives in the model module, because the model says which
   parts can be absent.
2. **With `Summary`, the GitButler adapter does not fill the fields
   `conflicted` and `commits` of a lane.** They are absent (`None`) in the
   model. The adapter then reads no message, no root tree and no short id of
   a lane commit. Every other part is the same as with `Full`, also `count`
   and `unpushed`. The renderers read only the model (decision 16 of the
   plan). The prompt renderer does not change, because it never read these
   fields.
3. **With `Full`, the JSON does not change.** `conflicted` and `commits` are
   always there, and `version` stays 1.
4. **The conflict rule of record 0009 does not change.** rstat reads the
   root tree of a commit only when its message has the trailer
   `GitButler-Conflict`. The rule needs both, so the result is the same.
5. **The short ids come from a second handle on the same object store, with
   the refresh mode `Never`.** This handle never scans the pack folder
   again. The other reads keep the default handle. It scans again when an
   object is missing. So it still finds a pack that git or `but` writes
   during the run. The short-id handle shares the store, so it sees each pack
   that the default handle loaded. When the short-id handle does not find
   an object, rstat asks the default handle again.

   A rare race stays. A pack that git or `but` writes during the run can hold
   another object with the same prefix. The short id is then at least one
   character too short. `git rev-parse --short` has the same race.

   We rejected the refresh mode `Never` on the only handle. A fetch, a gc or a
   repack can move a ref to a new pack during the run. The read then gives
   an error.
6. **One walk of `target..HEAD` reads the commits of the workspace.** The walk
   also reads the parents of each commit. The lanes, the stacks, `count`,
   `unpushed` and the commits of each lane then come from this graph in
   memory. They follow the rules of record 0009. A commit of a lane is a
   commit that the lane tip reaches in the graph. No lower lane tip reaches
   it. The commits of a lane
   keep the order of a breadth-first walk from the tip, as before.

   A second walk reads the commits of the remote branches of the lanes that
   are not in the graph. It hides the target and HEAD. It runs only when
   such a remote branch exists. An example is a lane that the user rebased
   after its push. This walk also reads the parents of each commit that it
   finds. So the read makes one walk, or two, in place of about 30.

   A commit of the graph is on a remote branch when the remote tip reaches
   it. The tip reaches it in three steps. First it goes through the commits
   of the second walk. Then it goes through a parent of one of them that is
   in the graph. Then it goes through the parents in the graph. When the
   remote tip is in the graph already, the read needs no second walk for it.
7. **The release build uses `lto = true`, `codegen-units = 1`,
   `panic = "abort"` and `strip = true`.** A panic then ends the process
   at once with SIGABRT, in place of exit status 101. No destructor runs. The
   output that waits in the buffer of stdout is lost. A panic in the thread of
   the untracked walk ends the process before `join`. `strip` removes the
   function names from a backtrace. This is acceptable because rstat catches
   no panic (no `catch_unwind`), and a panic is a bug in each case.

## Consequences

- A program that reads the model through the library and needs the commits
  of a lane must ask for `Full`.
- A new part of the prompt line that needs a commit of a lane must change
  what `Summary` fills.
- The JSON does not change.
- The release build takes longer.
