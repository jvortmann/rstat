//! The renderers. Each one picks its layout from the parts that the model holds.

use serde::Serialize;

use crate::Status;
use crate::model::{Detached, Operation, OperationKind, Start};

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
    let colors = if color { &ZSH } else { &NO_COLOR };
    let branch = match &status.detached {
        Some(detached) => colors.paint(colors.yellow, &detached_text(detached, &status.operation)),
        None => colors.paint(colors.bold, status.branch.as_deref().unwrap_or_default()),
    };

    let mut marks = String::new();
    if let Some(upstream) = &status.upstream {
        if upstream.ahead > 0 {
            marks += &colors.paint(colors.cyan, &format!("↑{}", upstream.ahead));
        }
        if upstream.behind > 0 {
            marks += &colors.paint(colors.red, &format!("↓{}", upstream.behind));
        }
    }
    let changes = &status.changes;
    let flags = [
        (changes.conflict, colors.red, "Ϟ"),
        (changes.deleted, colors.red, "•"),
        (changes.untracked, colors.blue, "•"),
        (changes.changed, colors.yellow, "•"),
        (changes.staged, colors.green, "•"),
    ];
    for (set, color, mark) in flags {
        if set {
            marks += &colors.paint(color, mark);
        }
    }

    let mut line = colors.bracket(&branch);
    if !marks.is_empty() {
        line += &colors.bracket(&marks);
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

/// The codes that wrap each part of the prompt line.
struct Colors {
    reset: &'static str,
    bold: &'static str,
    red: &'static str,
    green: &'static str,
    yellow: &'static str,
    blue: &'static str,
    cyan: &'static str,
}

impl Colors {
    fn paint(&self, color: &str, text: &str) -> String {
        format!("{color}{text}{}", self.reset)
    }

    fn bracket(&self, text: &str) -> String {
        let reset = self.reset;
        format!("{reset}[{reset}{text}{reset}]{reset}")
    }
}

/// The codes of the zsh prompt for `TERM=xterm-256color`. Decision record 0004 says why
/// each code has two `%{...%}` around it.
const ZSH: Colors = Colors {
    reset: "%{%{\x1b(B\x1b[m%}%}",
    bold: "%{%{\x1b(B\x1b[m%}%{\x1b[1m%}%}",
    red: "%{%{\x1b[31m%}%}",
    green: "%{%{\x1b[32m%}%}",
    yellow: "%{%{\x1b[33m%}%}",
    blue: "%{%{\x1b[34m%}%}",
    cyan: "%{%{\x1b[36m%}%}",
};

const NO_COLOR: Colors = Colors {
    reset: "",
    bold: "",
    red: "",
    green: "",
    yellow: "",
    blue: "",
    cyan: "",
};
