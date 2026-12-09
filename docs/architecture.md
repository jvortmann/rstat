# Architecture

This document describes the modules, the flow of one call, the status model
and the rules that hold the design. Use it to reason about a change before
you make it. The records in [`decisions/`](decisions/) say why each rule
exists.

## The modules

Each arrow points from a module to a module that it uses. The diagram does not
show `error.rs`, because most modules use it. The binary uses the library. Detection picks an adapter. The adapters read git and fill the
model. The renderers read only the model.

```mermaid
flowchart TD
  main["main.rs<br/>command line (clap)"]
  lib["lib.rs<br/>rstat::status"]
  detect["detect.rs<br/>Adapter trait, Folder, detect"]
  adapters["adapters.rs<br/>ALL: GitButler, then Git"]
  gitbutler["adapters/gitbutler.rs<br/>stacks, target, pull_requests"]
  gitadapter["adapters/git.rs<br/>core of the status"]
  git["git.rs<br/>branches, graph, history<br/>the only caller of gix"]
  model["model.rs<br/>target, pull_request"]
  render["render.rs<br/>prompt, json"]
  styles["style.rs<br/>Style, Symbols"]
  shells["shell.rs<br/>Shell: Zsh, Ansi"]

  main --> lib
  main --> model
  main --> render
  main --> styles
  main --> shells
  lib --> detect
  lib --> adapters
  adapters --> gitbutler
  adapters --> gitadapter
  gitbutler --> gitadapter
  gitbutler --> git
  gitadapter --> git
  gitbutler -. "implements Adapter" .-> detect
  gitadapter -. "implements Adapter" .-> detect
  detect --> git
  detect --> model
  gitbutler --> model
  gitadapter --> model
  git --> model
  render --> model
  render --> styles
  render --> shells
  shells --> styles
```

| Module | Role |
|---|---|
| [`src/main.rs`](../src/main.rs) | Parses the command line. Bare `rstat` prints the prompt line. `rstat status` prints the JSON. |
| [`src/lib.rs`](../src/lib.rs) | The library interface: `rstat::status(folder, detail)`, the model, the renderers, the shell adapters, the style and `Error`. |
| [`src/detect.rs`](../src/detect.rs) | The `Adapter` trait, the `Folder` that opens the repository handle once, and the detection. |
| [`src/adapters.rs`](../src/adapters.rs) | `ALL`, the list of adapters, the most specific first. |
| [`src/adapters/git.rs`](../src/adapters/git.rs) | The adapter for a plain git repository. Its `core` function also gives the core of a GitButler status. |
| [`src/adapters/gitbutler.rs`](../src/adapters/gitbutler.rs) | The adapter for a GitButler workspace. Its submodules read the stacks, the target and the pull requests. |
| [`src/git.rs`](../src/git.rs) | The git primitives. Only this module and its submodules call `gix`. They return the model parts `Changes`, `Detached`, `Operation` and `Upstream`. |
| [`src/model.rs`](../src/model.rs) | The status model. It does not depend on one kind of repository. |
| [`src/render.rs`](../src/render.rs) | The renderers: the prompt line and the JSON. |
| [`src/style.rs`](../src/style.rs) | The paints, the symbols and the brackets of the prompt line. |
| [`src/shell.rs`](../src/shell.rs) | The shell adapters. Each one writes the zero-width markers of one shell. |
| [`src/error.rs`](../src/error.rs) | `Error`, the error that stops a read of the repository. |

`detect`, `adapters`, `git` and `error` are private to the crate. Most tests in
[`tests/`](../tests/) run the binary. `tests/detail.rs` and `tests/style.rs`
call the library interface.

## The flow of one call

### Detection

`rstat::status` walks up from the current folder. In each folder, detection
picks the adapter as this diagram shows.

```mermaid
flowchart TD
  start(["the current folder"]) --> open["Folder::new: open the git handle at the first request"]
  open --> setting{"rstat.vcs"}
  setting -- "not set, or auto" --> order
  setting -- "git or gitbutler" --> named{"Does the named adapter apply?"}
  setting -- "another value" --> unknown["note: unknown value"] --> order
  named -- "yes" --> fill
  named -- "no" --> notapplied["note: the adapter does not apply"] --> order
  order{"Does an adapter of ALL apply, in order?"}
  order -- "yes, the first one" --> fill["adapter.status(folder, detail)"]
  order -- "no" --> parent{"Is there a parent folder?"}
  parent -- "yes" --> open
  parent -- "no" --> nothing(["None: rstat prints nothing"])
  fill --> settings["add the notes and rstat.nerdfont"] --> result(["the Status, or None before the first commit"])
```

- A folder is a repository when it holds `.git`
  ([`src/git.rs`](../src/git.rs), `Repo::open`).
- The GitButler adapter applies when `.git/config` has the key
  `gitbutler.project.targetRef`, or when HEAD is on `gitbutler/workspace` or
  `gitbutler/integration`. The git adapter applies to each git repository.
- All adapters share one `gix` handle through `Folder`, so the repository
  opens once.

### Bare `rstat` and `rstat status --json`

The two commands take the same path. They differ in the `Detail` that they ask
for and in the renderer.

```mermaid
sequenceDiagram
  participant main as main.rs
  participant lib as rstat::status
  participant detect as detect.rs
  participant gb as GitButler adapter
  participant ga as adapters/git.rs
  participant git as git.rs
  participant render as render.rs

  main->>lib: status(current folder, Summary or Full)
  lib->>detect: detect(folder, ALL, detail)
  detect->>gb: applies(folder), then status(folder, detail)
  gb->>ga: core
  ga->>git: branch, detached, operation, upstream, changes
  gb->>git: stacks::read(detail): one walk of target..HEAD, and one more for a remote branch outside the workspace
  gb->>gb: pull_requests::add: read but.sqlite
  gb->>git: target::read: target and publish counts
  gb-->>detect: Status
  detect-->>main: Status with notes and nerd_font
  alt bare rstat (Detail::Summary)
    main->>render: prompt(status, style, shell)
  else rstat status --json (Detail::Full)
    main->>render: json(status)
  end
  render-->>main: one line for stdout
```

The git adapter takes the same path with `core` only. It ignores the detail.

The detail changes only the lanes of a GitButler workspace
([decision 0014](decisions/0014-the-detail-of-the-status.md)):

| Part of a lane | `Detail::Summary` (prompt line) | `Detail::Full` (JSON) |
|---|---|---|
| `count`, `unpushed`, `remote`, `pr` | filled | filled |
| `has_conflict` | filled, stops at the first conflicted commit | filled |
| `conflicted` | `None` | filled |
| `commits` | `None`, rstat reads no short id | the newest 8 commits |

`main.rs` makes the style from `rstat.nerdfont` and `--no-color`. It picks the
shell adapter from `--shell`, or from `shell::detect`.

## The model

The model is in [`src/model.rs`](../src/model.rs),
[`src/model/target.rs`](../src/model/target.rs) and
[`src/model/pull_request.rs`](../src/model/pull_request.rs). A part that an
adapter cannot fill is `None`, and the JSON omits it. `nerd_font` and
`has_conflict` are for the prompt line, and the JSON does not show them.

```mermaid
classDiagram
  class Status {
    vcs: Vcs
    workspace: Option~Workspace~
    target: Option~Target~
    branch: Option~String~
    detached: Option~Detached~
    operation: Option~Operation~
    upstream: Option~Upstream~
    changes: Changes
    notes: Vec~String~
    stacks: Option~Vec~Stack~~
    nerd_font: bool, not in JSON
  }
  class Changes {
    conflict: bool
    deleted: bool
    untracked: bool
    changed: bool
    staged: bool
  }
  class Upstream {
    ahead: usize
    behind: usize
  }
  class Detached {
    <<enum>>
    At(String)
    From(String)
  }
  class Operation {
    kind: OperationKind
    start: Option~Start~
  }
  class Start {
    <<enum>>
    Branch(String)
    Commit(String)
  }
  class Target {
    branch: String
    upstream: Option~Upstream~
    publish: Option~Publish~
  }
  class Publish {
    branch: String
    fast_forward: usize
    upstream: Option~Upstream~
    not_in_target: Option~usize~
  }
  class Stack {
    lanes: Vec~Lane~
  }
  class Lane {
    name: String
    count: usize
    unpushed: usize
    remote: Option~String~
    conflicted: Option~usize~
    has_conflict: bool, not in JSON
    commits: Option~Vec~Commit~~
    pr: Option~PullRequest~
  }
  class Commit {
    id: String
    title: String
    conflicted: bool
  }
  class PullRequest {
    number: i64
    title: String
    url: String
    state: PullRequestState
    last_sync_at: String
  }
  Status *-- Changes
  Status o-- Upstream
  Status o-- Detached
  Status o-- Operation
  Operation o-- Start
  Status o-- Target
  Target o-- Upstream
  Target o-- Publish
  Publish o-- Upstream
  Status o-- "0..*" Stack
  Stack *-- "1..*" Lane
  Lane o-- "0..8" Commit
  Lane o-- PullRequest
```

The enums with no data are:

- `Vcs`: `Git`.
- `Workspace`: `Plain` or `GitButler`.
- `OperationKind`: `Rebase`, `Bisect`, `Am`, `Merge`, `CherryPick` or `Revert`.
- `PullRequestState`: `Open`, `Draft`, `Closed` or `Merged`.
- `Detail`: `Summary` or `Full`. The caller gives it, and it is not part of a
  `Status`.

`render::json` writes the field `version`, now 1, and then the fields of
`Status` ([`src/render.rs`](../src/render.rs)).

## The external parts

| Part | Role |
|---|---|
| `gix` | Reads git: config, refs, the HEAD reflog, commit walks, the file status and the untracked walk. A walk uses the commit-graph file when the repository has one ([decision 0015](decisions/0015-the-conflicted-lanes-of-the-prompt-line.md)). The object cache gets 1 MiB when the user sets no limit. A second handle with the refresh mode `Never` gives the short ids ([decision 0014](decisions/0014-the-detail-of-the-status.md)). |
| `rusqlite` | Reads the table `forge_reviews` of `.git/gitbutler/but.sqlite`, the PR cache of GitButler. It opens the file with `immutable=1`, so it writes no file and takes no lock ([decision 0011](decisions/0011-the-pull-request-of-a-lane.md)). |
| `serde`, `serde_json` | Write the model as JSON. The `serde` attributes on the model omit the absent parts. |
| `clap` | Parses the command line. |
| `thiserror`, `anyhow` | `thiserror` makes `Error` in the library. `anyhow` carries the errors in `main.rs`. |
| `libc` | On macOS, reads the name of the parent process for `shell::detect`. |

rstat reads these GitButler facts from the repository, and from no other
GitButler file:

- the config keys `gitbutler.project.targetRef` and
  `gitbutler.project.pushRemote` in `.git/config`
- the branches `gitbutler/workspace` and `gitbutler/integration`, and the
  parents of the workspace commit
- the trailer `GitButler-Conflict` and the root entries `.auto-resolution`
  and `.conflict-*` of a lane commit
- the PR cache `.git/gitbutler/but.sqlite`

## The rules of the design

| Rule | Where | Decision |
|---|---|---|
| rstat reads git with `gix` only. It never runs `git` and never writes the index. | `src/git.rs` | [0001](decisions/0001-gix-only.md) |
| rstat never runs `but`. It reads the files of GitButler and writes none. | `src/adapters/gitbutler.rs` | [0007](decisions/0007-the-gitbutler-workspace.md), [0011](decisions/0011-the-pull-request-of-a-lane.md) |
| The model does not depend on one kind of repository. An absent part is `None`, and the JSON omits it. | `src/model.rs` | [0002](decisions/0002-adapter-trait.md) |
| An adapter fills the model and prints nothing. | `src/detect.rs` | [0002](decisions/0002-adapter-trait.md) |
| Detection asks the adapters in the order of `ALL`, the most specific first. `rstat.vcs` can name the adapter. | `src/detect.rs`, `src/adapters.rs` | [0002](decisions/0002-adapter-trait.md), [0007](decisions/0007-the-gitbutler-workspace.md), [0008](decisions/0008-the-vcs-setting.md) |
| The renderers read only the model, and pick the layout from the parts that it holds. | `src/render.rs` | [0012](decisions/0012-the-prompt-line-of-a-workspace.md), [0014](decisions/0014-the-detail-of-the-status.md), [0015](decisions/0015-the-conflicted-lanes-of-the-prompt-line.md) |
| The renderer owns the layout. A shell adapter owns only the zero-width markers. The caller gives the style. | `src/render.rs`, `src/shell.rs`, `src/style.rs` | [0006](decisions/0006-the-shell-adapter-and-the-style.md), [0013](decisions/0013-the-nerd-font-setting.md) |
| The prompt line asks for `Detail::Summary`. `rstat status` asks for `Detail::Full`. | `src/main.rs` | [0014](decisions/0014-the-detail-of-the-status.md) |

## How to change it

### Add a kind of repository

1. Add an adapter in `src/adapters/<name>.rs` that implements
   `detect::Adapter`. `name` gives the value of `rstat.vcs`. `applies` must be
   cheap, because detection calls it for each folder on the way up.
2. Put it in `adapters::ALL`, before each adapter that also applies to the
   same repository. A GitButler workspace is a git repository, so GitButler
   comes before git.
3. When the adapter needs a handle of its own, add a field to `Folder` in
   `src/detect.rs`, opened at the first request.
4. Add a value to `Vcs` or `Workspace` in `src/model.rs` when the kind is new.
   Fill only the parts of the model that the kind has.
5. Write a decision record.

### Add a part to the prompt line

1. Make sure that the model holds the fact. If not, add it as the next
   section says.
2. Read the fact in `src/render.rs`: in `prompt` for a plain repository, or in
   the groups of `workspace` for a GitButler workspace.
3. Add its paint to `Style` and its symbol to `Symbols` in `src/style.rs`,
   for the default style and for the Nerd Font style. A shell adapter needs no
   change.
4. The prompt line must stay fast. Read the fact with `Detail::Summary` only
   when the prompt line shows it.

### Add a field to the JSON

1. Add the field to the struct in `src/model.rs` or one of its submodules, with
   `skip_serializing_if = "Option::is_none"` when an adapter cannot always
   fill it.
2. Fill it in each adapter that has the fact. An adapter that does not have
   it leaves `None`.
3. When only the JSON needs a field and the read is slow, fill it only with
   `Detail::Full`.
4. A fact that only the prompt line needs gets `#[serde(skip)]`, as
   `nerd_font` and `has_conflict` do.
