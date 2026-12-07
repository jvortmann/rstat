# 15. The conflicted lanes of the prompt line

- Status: accepted, but the user chose the root tree check on 2026-12-07. It changed decisions 3 and 4.
- Date: 2026-12-07

## Context

A `but pull` can leave lane commits that GitButler marks as conflicted. The
worktree stays clean, so the change flag `Ϟ` of record 0003 does not show.
After one such pull in deltoids, ten lane commits had the conflict marks,
and the prompt line showed nothing. The user asked for the conflicts on the
prompt line.

GitButler marks a conflicted commit in two ways. The message starts with
`[conflict] ` and ends with the trailer `GitButler-Conflict`. The root tree
has the entries `.auto-resolution`, `.conflict-base-0`, `.conflict-files`,
`.conflict-side-0` and `.conflict-side-1`. Record 0009 counts a commit as
conflicted when it has the trailer and one of these entries. It fills
`conflicted` of a lane with this count, but only with `Detail::Full`. The
prompt line asks for `Detail::Summary`, which reads no message and no root
tree of a lane commit (record 0014).

The walk of record 0014 cannot give the messages. A repository with a
commit-graph file, such as deltoids or the workspace case of
`bench/speed.zsh`, gives the parents from that file. So the walk reads no
commit object. The walk of `gix` gives only the id and the parents of each
commit, and not the data that it read.

## Decision

1. **The workspace group shows `ϞN`, the lanes with a conflicted commit.** A
   zero does not show. The count comes after `#N` and before `↑N`, as in
   `[⧉3 ⑂4 #4 Ϟ2 ↑76]`. `⑂N`, `#N` and `ϞN` then stand together, as three
   counts of lanes. `↑N` counts commits, and it stays last, as in record
   0012. The red count stands just before the commits to push, so the user
   sees it before a push. The paint is the paint of the change flag `Ϟ`, red
   (1).
2. **The count is of lanes, not of commits.** One conflicted lane needs one
   fix, however many of its commits GitButler marked. A lane counts only its
   own commits, as in record 0009. So a conflicted commit of a lower lane
   does not count for the lane above it.
3. **With `Summary`, rstat reads the message of each lane commit.** It reads
   the root tree only of a commit with the trailer `GitButler-Conflict`. It
   stops at the first commit with the trailer and with an entry
   `.auto-resolution` or `.conflict-*` in its root tree. This is the rule of
   `Detail::Full` in record 0009. Upper and lower case of the key make no
   difference. A lane with no conflict reads every message.
4. **The model has the field `has_conflict` on each lane.** The renderer
   reads only this field (decision 16 of the plan). It is true when a
   lane commit counts as conflicted, by the rule of record 0009. With
   `Full`, the same fact shows as `conflicted` more than 0.
5. **The JSON does not change.** `has_conflict` does not show in the JSON
   with either detail. With `Full`, `conflicted` of each lane already gives
   the same fact. With `Summary`, the JSON adds nothing. `version` stays 1.
6. **The Nerd Font style keeps `Ϟ`.** `Ϟ` is already the conflict flag of
   the line, and it takes one cell in zsh and in Herdr (record 0013). A
   Nerd Font icon would need a new measurement, and the line would then
   have two symbols for one idea.

### Why the prompt line checks the root tree too

The first draft of this record used the trailer alone. GitButler writes the
trailer on a commit that it makes conflicted, together with the conflict
entries of the root tree. The root tree check stops one rare case: a commit
with the trailer and no conflict entry. An example is a commit whose message
a person copied from a conflicted commit. With the trailer alone, the prompt
line shows `Ϟ1`, and `rstat status` shows `conflicted: 0` for the lane. A
false `Ϟ1` costs one look at the workspace.

The first draft argued for the trailer alone because of the cost. The root
tree check reads one tree for each lane commit with the trailer. A workspace
with no conflict has no such commit, so the check costs nothing there. In the
bench, one read of a loose object took about 30 microseconds.

The user chose the root tree check, so that the prompt line and the JSON
always agree. The measurement below shows that the check costs nothing
that the bench can see.

## Consequences

- The prompt line reads the message of each lane commit in a workspace with
  no conflict. The numbers are calls of the release build, each binary in
  turn, in the same folder. There were 300 rounds, with a load average of 3
  to 4:

  | Case | Lane commits | Before | After |
  |---|---|---|---|
  | workspace case of `bench/speed.zsh` | 115 | 8.40 ms | 10.57 ms |
  | deltoids, read in place | 76 | 9.87 ms | 11.47 ms |

  The times are medians. A loose commit costs about 30 microseconds for
  each read. The workspace case has only loose objects.
- A workspace with a conflict reads fewer messages, because each lane stops
  at its first conflicted commit.
- The root tree check adds no cost that the bench can see. The numbers are
  calls of the release build, each binary in turn, with 300 rounds. The load
  average was 12 to 14, shared with a cargo build of another agent. Before
  is the trailer alone, and after is the trailer and the root tree:

  | Case | Before | After |
  |---|---|---|
  | workspace case of `bench/speed.zsh` (115 lane commits, no conflict) | 14.13 ms | 14.12 ms |
  | deltoids, read in place (no conflict) | 12.59 ms | 12.56 ms |

  The times are medians. A workspace with no conflict has no lane commit
  with the trailer, so it reads no extra tree. A commit with the trailer and
  no conflict entry costs one more tree read. Then the check goes on to the
  next commit.
- A program that reads the model through the library can read
  `has_conflict` with either detail.
