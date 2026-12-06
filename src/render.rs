//! The renderers. Each one picks its layout from the parts that the model holds.

use serde::Serialize;

use crate::Status;
use crate::model::{Changes, Detached, Operation, OperationKind, Start};
use crate::shell::Shell;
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

/// The short form for a shell prompt: the branch in brackets, then the marks in brackets.
/// It takes the paints and the text from `style`, and the markers of the codes from
/// `shell`. For a branch or a detached HEAD, the default style and the zsh adapter give
/// the text and codes of `git_prompt_string`. Record 0004 names the cases that differ.
pub fn prompt(status: &Status, style: &Style, shell: &dyn Shell) -> String {
    let painter = Painter { style, shell };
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
    marks += &flags(&status.changes, &painter);

    let mut line = painter.bracket(&branch);
    if !marks.is_empty() {
        line += &painter.bracket(&marks);
    }
    line
}

/// The marks of the kinds of change, each with its paint.
fn flags(changes: &Changes, painter: &Painter) -> String {
    let style = painter.style;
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
    let mut marks = String::new();
    for (set, paint, mark) in flags {
        if set {
            marks += &painter.paint(paint, mark);
        }
    }
    marks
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
