//! The renderers. Each one picks its layout from the parts that the model holds.

use serde::Serialize;

use crate::Status;
use crate::model::{Detached, Operation, OperationKind, Start};
use crate::shell::{Shell, Zsh};
use crate::style::{Code, Style};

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
    let style = if color {
        Style::default()
    } else {
        Style::default().without_color()
    };
    let painter = Painter {
        style: &style,
        shell: &Zsh,
    };
    let branch = match &status.detached {
        Some(detached) => {
            painter.paint(&style.detached, &detached_text(detached, &status.operation))
        }
        None => painter.paint(&style.branch, status.branch.as_deref().unwrap_or_default()),
    };

    let mut marks = String::new();
    if let Some(upstream) = &status.upstream {
        if upstream.ahead > 0 {
            marks += &painter.paint(
                &style.ahead,
                &format!("{}{}", style.symbols.ahead, upstream.ahead),
            );
        }
        if upstream.behind > 0 {
            marks += &painter.paint(
                &style.behind,
                &format!("{}{}", style.symbols.behind, upstream.behind),
            );
        }
    }
    let changes = &status.changes;
    let flags = [
        (changes.conflict, &style.conflict, &style.symbols.conflict),
        (changes.deleted, &style.deleted, &style.symbols.deleted),
        (
            changes.untracked,
            &style.untracked,
            &style.symbols.untracked,
        ),
        (changes.changed, &style.changed, &style.symbols.changed),
        (changes.staged, &style.staged, &style.symbols.staged),
    ];
    for (set, paint, mark) in flags {
        if set {
            marks += &painter.paint(paint, mark);
        }
    }

    let mut line = painter.bracket(&branch);
    if !marks.is_empty() {
        line += &painter.bracket(&marks);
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

/// Writes the parts of the prompt line with the paints of a style and the markers of a shell.
struct Painter<'a> {
    style: &'a Style,
    shell: &'a dyn Shell,
}

impl Painter<'_> {
    fn paint(&self, paint: &[Code], text: &str) -> String {
        let mut line = String::new();
        self.shell.zero_width(&mut line, paint);
        line.push_str(text);
        self.shell.zero_width(&mut line, &self.style.reset);
        line
    }

    fn bracket(&self, text: &str) -> String {
        let reset = &self.style.reset;
        let mut line = String::new();
        self.shell.zero_width(&mut line, reset);
        line.push_str(&self.style.open);
        self.shell.zero_width(&mut line, reset);
        line.push_str(text);
        self.shell.zero_width(&mut line, reset);
        line.push_str(&self.style.close);
        self.shell.zero_width(&mut line, reset);
        line
    }
}
