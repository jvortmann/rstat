# 15. The conflicted lanes of the prompt line

- Status: accepted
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
3. **With `Summary`, rstat reads the message of each lane commit until the
   first commit with the trailer `GitButler-Conflict`.** It reads no root
   tree. Upper and lower case of the key make no difference, as in record
   0009. A lane with no conflict reads every message.
4. **The model has the field `has_conflict` on each lane.** The renderer
   reads only this field (decision 16 of the plan). With `Summary`, the
   trailer alone sets it. With `Full`, it is true when `conflicted` is more
   than 0, so it keeps the rule of record 0009.
5. **The JSON does not change.** `has_conflict` does not show in the JSON
   with either detail. With `Full`, `conflicted` of each lane already gives
   the same fact. With `Summary`, the JSON adds nothing. `version` stays 1.
6. **The Nerd Font style keeps `Ϟ`.** `Ϟ` is already the conflict flag of
   the line, and it takes one cell in zsh and in Herdr (record 0013). A
   Nerd Font icon would need a new measurement, and the line would then
   have two symbols for one idea.

### Why the trailer alone is enough for the prompt line

GitButler writes the trailer on a commit that it makes conflicted, together
with the conflict entries of the root tree. The root tree check stops one
rare case: a commit with the trailer and no conflict entry. An example is a
commit whose message a person copied from a conflicted commit. In that case,
the prompt line shows `Ϟ1`, and `rstat status` shows `conflicted: 0` for the
lane. A false `Ϟ1` costs one look at the workspace. A missed conflict costs
a push of a broken lane.

The case against: the root tree check costs one read of a tree for each lane
with the trailer. A workspace with no conflict has no such lane, so the check
costs nothing there. In the bench, one read of a loose object took about 30
microseconds. With the check, the prompt line and the JSON would always
agree.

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
- With `Summary` and `Full`, `has_conflict` can differ for a commit that has
  the trailer and no conflict entry in its root tree.
- A program that reads the model through the library can read
  `has_conflict` with either detail.
