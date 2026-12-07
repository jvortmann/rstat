//! The renderers. Each one picks its layout from the parts that the model holds.

use serde::Serialize;

use crate::Status;
use crate::model::{
    Changes, Detached, Operation, OperationKind, PullRequestState, Stack, Start, Target, Upstream,
};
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
/// A status with the part `target` or the part `stacks` gives the workspace line of
/// decision record 0012 instead. The line takes the paints and the text from `style`, and
/// the markers of the codes from `shell`. For a branch or a detached HEAD, the default
/// style and the zsh adapter give the text and codes of `git_prompt_string`. Record 0004
/// names the cases that differ.
pub fn prompt(status: &Status, style: &Style, shell: &dyn Shell) -> String {
    let painter = Painter { style, shell };
    if status.target.is_some() || status.stacks.is_some() {
        return workspace(status, &painter);
    }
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

/// The short form for a workspace. It writes up to four groups. These are the head group,
/// the target group, the workspace group and the marks group. The head group shows only
/// for a detached HEAD. Decision record 0012 gives the layout.
fn workspace(status: &Status, painter: &Painter) -> String {
    let style = painter.style;
    let mut line = String::new();
    // A rebase or a bisect detaches HEAD, and the user must still see it.
    if let Some(detached) = &status.detached {
        let head = detached_text(detached, &status.operation);
        line += &painter.bracket(&painter.paint(&style.detached, &head));
    }
    if let Some(target) = &status.target {
        line += &painter.bracket(&target_group(target, painter));
    }
    if let Some(stacks) = &status.stacks {
        line += &painter.bracket(&stacks_group(stacks, painter));
    }
    // The workspace group counts the commits to push, so the upstream of HEAD does not show.
    let flags = flags(&status.changes, painter);
    if !flags.is_empty() {
        line += &painter.bracket(&flags);
    }
    line
}

/// The two marks, the target branch, and the commits that wait between it and the remote.
fn target_group(target: &Target, painter: &Painter) -> String {
    let style = painter.style;
    let mut parts = vec![
        painter.paint(&style.gitbutler, &style.symbols.gitbutler),
        painter.paint(&style.target, &style.symbols.target),
        painter.paint(&style.branch, &target.branch),
    ];
    parts.extend(upstream_counts(&target.upstream, painter));
    if let Some(publish) = &target.publish {
        // The count follows the target, which holds the waiting commits. The arrow and the
        // publish branch show also when nothing waits.
        let mut fast_forward = String::new();
        if publish.fast_forward > 0 {
            fast_forward += &format!("{}{}", publish.fast_forward, style.separator);
        }
        fast_forward += &format!(
            "{}{}{}",
            style.symbols.fast_forward, style.separator, publish.branch
        );
        parts.push(painter.paint(&style.fast_forward, &fast_forward));
        parts.extend(upstream_counts(&publish.upstream, painter));
        if let Some(not_in_target) = publish.not_in_target {
            parts.extend(painter.count(
                &style.not_in_target,
                &style.symbols.not_in_target,
                not_in_target,
            ));
        }
    }
    parts.join(&style.separator)
}

/// The counts of the stacks, the lanes, the pull requests, the conflicted lanes and the
/// commits to push.
fn stacks_group(stacks: &[Stack], painter: &Painter) -> String {
    let style = painter.style;
    let lanes = stacks.iter().flat_map(|stack| &stack.lanes);
    let unpushed: usize = lanes.clone().map(|lane| lane.unpushed).sum();
    // A merged or a closed pull request does not count.
    let pull_requests = lanes
        .clone()
        .filter_map(|lane| lane.pr.as_ref())
        .filter(|pr| matches!(pr.state, PullRequestState::Open | PullRequestState::Draft))
        .count();
    let conflicted = lanes.clone().filter(|lane| lane.has_conflict).count();
    // The stack count shows also as zero, so the group is never empty.
    let stack_count = format!("{}{}", style.symbols.stacks, stacks.len());
    let parts: Vec<String> = [painter.paint(&style.stacks, &stack_count)]
        .into_iter()
        .chain(painter.count(&style.lanes, &style.symbols.lanes, lanes.count()))
        .chain(painter.count(
            &style.pull_requests,
            &style.symbols.pull_requests,
            pull_requests,
        ))
        .chain(painter.count(&style.conflict, &style.symbols.conflict, conflicted))
        .chain(painter.count(&style.unpushed, &style.symbols.unpushed, unpushed))
        .collect();
    parts.join(&style.separator)
}

/// The commits to push and the commits to pull of a branch, each when it is not zero.
fn upstream_counts(upstream: &Option<Upstream>, painter: &Painter) -> Vec<String> {
    let Some(upstream) = upstream else {
        return Vec::new();
    };
    let style = painter.style;
    [
        painter.count(&style.ahead, &style.symbols.ahead, upstream.ahead),
        painter.count(&style.behind, &style.symbols.behind, upstream.behind),
    ]
    .into_iter()
    .flatten()
    .collect()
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

    /// The symbol and the count with the paint, or `None` when the count is zero.
    fn count(&self, paint: &[Code], symbol: &str, count: usize) -> Option<String> {
        (count > 0).then(|| self.paint(paint, &format!("{symbol}{count}")))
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
