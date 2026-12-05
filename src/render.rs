//! The renderers. Each one picks its layout from the parts that the model holds.

use serde::Serialize;

use crate::Status;
use crate::model::{Detached, Operation, OperationKind, Start};
use crate::shell::{Shell, Zsh};
use crate::style::Code;

/// The JSON form for programs. `version` is the version of this JSON schema.
pub fn json(status: &Status) -> serde_json::Result<String> {
    #[derive(Serialize)]
    struct Json<'a> {
        version: u32,
        #[serde(flatten)]
        status: &'a Status,
    }
    serde_json::to_string(&Json { version: 1, status })
}

/// The short form for the zsh prompt: the branch in brackets, then the marks in brackets.
/// For a branch or a detached HEAD, it prints the text and codes of `git_prompt_string`.
/// Record 0004 names the cases that differ. When `color` is `false`, it prints the text only.
pub fn prompt(status: &Status, color: bool) -> String {
    let colors = if color { &XTERM } else { &NO_COLOR };
    let shell = &Zsh;
    let branch = match &status.detached {
        Some(detached) => colors.paint(
            shell,
            colors.detached,
            &detached_text(detached, &status.operation),
        ),
        None => colors.paint(
            shell,
            colors.branch,
            status.branch.as_deref().unwrap_or_default(),
        ),
    };

    let mut marks = String::new();
    if let Some(upstream) = &status.upstream {
        if upstream.ahead > 0 {
            marks += &colors.paint(shell, colors.ahead, &format!("↑{}", upstream.ahead));
        }
        if upstream.behind > 0 {
            marks += &colors.paint(shell, colors.behind, &format!("↓{}", upstream.behind));
        }
    }
    let changes = &status.changes;
    let flags = [
        (changes.conflict, colors.conflict, "Ϟ"),
        (changes.deleted, colors.deleted, "•"),
        (changes.untracked, colors.untracked, "•"),
        (changes.changed, colors.changed, "•"),
        (changes.staged, colors.staged, "•"),
    ];
    for (set, color, mark) in flags {
        if set {
            marks += &colors.paint(shell, color, mark);
        }
    }

    let mut line = colors.bracket(shell, &branch);
    if !marks.is_empty() {
        line += &colors.bracket(shell, &marks);
    }
    line
}

/// The text of `git branch` for a detached HEAD. A rebase or a bisect replaces the
/// detached text.
fn detached_text(detached: &Detached, operation: &Option<Operation>) -> String {
    let (word, name) = match detached {
        Detached::At(name) => ("at", name),
        Detached::From(name) => ("from", name),
    };
    match operation {
        Some(Operation {
            kind: OperationKind::Rebase,
            start,
        }) => match start {
            Some(Start::Branch(start) | Start::Commit(start)) => {
                format!("no branch, rebasing {start}")
            }
            None => format!("no branch, rebasing detached HEAD {name}"),
        },
        Some(Operation {
            kind: OperationKind::Bisect,
            start: Some(Start::Branch(start) | Start::Commit(start)),
        }) => format!("no branch, bisect started on {start}"),
        _ => format!("HEAD detached {word} {name}"),
    }
}

/// The codes that start and end each part of the prompt line.
struct Colors {
    reset: &'static [Code],
    branch: &'static [Code],
    behind: &'static [Code],
    conflict: &'static [Code],
    deleted: &'static [Code],
    staged: &'static [Code],
    detached: &'static [Code],
    changed: &'static [Code],
    untracked: &'static [Code],
    ahead: &'static [Code],
}

impl Colors {
    fn paint(&self, shell: &dyn Shell, color: &[Code], text: &str) -> String {
        let mut line = String::new();
        shell.zero_width(&mut line, color);
        line.push_str(text);
        shell.zero_width(&mut line, self.reset);
        line
    }

    fn bracket(&self, shell: &dyn Shell, text: &str) -> String {
        let mut line = String::new();
        shell.zero_width(&mut line, self.reset);
        line.push('[');
        shell.zero_width(&mut line, self.reset);
        line.push_str(text);
        shell.zero_width(&mut line, self.reset);
        line.push(']');
        shell.zero_width(&mut line, self.reset);
        line
    }
}

/// The colors of the dots `colors` file.
const XTERM: Colors = Colors {
    reset: &[Code::Reset],
    branch: &[Code::Reset, Code::Bold],
    behind: &[Code::Color(1)],
    conflict: &[Code::Color(1)],
    deleted: &[Code::Color(1)],
    staged: &[Code::Color(2)],
    detached: &[Code::Color(3)],
    changed: &[Code::Color(3)],
    untracked: &[Code::Color(4)],
    ahead: &[Code::Color(6)],
};

const NO_COLOR: Colors = Colors {
    reset: &[],
    branch: &[],
    behind: &[],
    conflict: &[],
    deleted: &[],
    staged: &[],
    detached: &[],
    changed: &[],
    untracked: &[],
    ahead: &[],
};
