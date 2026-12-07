//! The style of the prompt line.

use std::fmt;

/// The codes that the shell writes as zero width before or after a part of the prompt
/// line. An empty paint prints nothing.
pub type Paint = Vec<Code>;

/// The paints and the text of the prompt line: a paint for each part and each mark, the
/// symbol of each mark, and the brackets.
#[derive(Debug, Clone)]
pub struct Style {
    /// Ends each part, and stands on each side of each bracket.
    pub reset: Paint,
    pub branch: Paint,
    pub detached: Paint,
    pub ahead: Paint,
    pub behind: Paint,
    pub conflict: Paint,
    pub deleted: Paint,
    pub untracked: Paint,
    pub changed: Paint,
    pub staged: Paint,
    pub gitbutler: Paint,
    pub target: Paint,
    pub fast_forward: Paint,
    pub not_in_target: Paint,
    pub stacks: Paint,
    pub lanes: Paint,
    pub pull_requests: Paint,
    pub unpushed: Paint,
    pub symbols: Symbols,
    /// The text before each group.
    pub open: String,
    /// The text after each group.
    pub close: String,
    /// The text between two parts of a group of a workspace line, such as two counts.
    pub separator: String,
}

/// The symbol of each mark. The counts of commits follow the symbols `ahead` and `behind`.
#[derive(Debug, Clone)]
pub struct Symbols {
    pub ahead: String,
    pub behind: String,
    /// The change flag of a conflict, and the mark of the lanes with a conflicted commit.
    pub conflict: String,
    pub deleted: String,
    pub untracked: String,
    pub changed: String,
    pub staged: String,
    /// The mark of GitButler mode, at the start of the target group.
    pub gitbutler: String,
    /// Comes before the name of the target branch.
    pub target: String,
    /// Comes before the publish branch of the trunk flow. The commits that wait for the
    /// fast-forward of that branch come before this mark, after the target branch.
    pub fast_forward: String,
    /// The commits of the publish branch that the target does not have.
    pub not_in_target: String,
    /// The stacks of a workspace.
    pub stacks: String,
    /// The lanes of a workspace.
    pub lanes: String,
    /// The lanes with an open or a draft pull request.
    pub pull_requests: String,
    /// The commits of the lanes that their remote branches do not have.
    pub unpushed: String,
}

impl Default for Style {
    /// The colors of the dots `colors` file, and the marks and brackets of `gitstatus.zsh`.
    fn default() -> Self {
        Style {
            reset: vec![Code::Reset],
            branch: vec![Code::Reset, Code::Bold],
            detached: vec![Code::Color(3)],
            ahead: vec![Code::Color(6)],
            behind: vec![Code::Color(1)],
            conflict: vec![Code::Color(1)],
            deleted: vec![Code::Color(1)],
            untracked: vec![Code::Color(4)],
            changed: vec![Code::Color(3)],
            staged: vec![Code::Color(2)],
            gitbutler: vec![Code::Color(4)],
            target: vec![Code::Reset, Code::Bold],
            fast_forward: vec![Code::Color(6)],
            not_in_target: vec![Code::Color(1)],
            stacks: vec![Code::Color(4)],
            lanes: vec![Code::Color(4)],
            pull_requests: vec![Code::Color(2)],
            unpushed: vec![Code::Color(6)],
            symbols: Symbols {
                ahead: "↑".into(),
                behind: "↓".into(),
                conflict: "Ϟ".into(),
                deleted: "•".into(),
                untracked: "•".into(),
                changed: "•".into(),
                staged: "•".into(),
                gitbutler: "⧓".into(),
                target: "◎".into(),
                fast_forward: "→".into(),
                not_in_target: "!".into(),
                stacks: "⧉".into(),
                lanes: "⑂".into(),
                pull_requests: "#".into(),
                unpushed: "↑".into(),
            },
            open: "[".into(),
            close: "]".into(),
            separator: " ".into(),
        }
    }
}

impl Style {
    /// The default style with the icons of a Nerd Font for the stacks, the lanes and the
    /// pull requests. Each icon has a space after it, because some fonts draw an icon wider
    /// than its cell, and the icon then covers the count. Decision record 0013 gives the rules.
    pub fn nerd_font() -> Self {
        let default = Style::default();
        Style {
            symbols: Symbols {
                stacks: "\u{ebd2} ".into(),
                lanes: "\u{f418} ".into(),
                pull_requests: "\u{f407} ".into(),
                ..default.symbols
            },
            ..default
        }
    }

    /// The same style with an empty paint for each part.
    pub fn without_color(mut self) -> Self {
        let paints = [
            &mut self.reset,
            &mut self.branch,
            &mut self.detached,
            &mut self.ahead,
            &mut self.behind,
            &mut self.conflict,
            &mut self.deleted,
            &mut self.untracked,
            &mut self.changed,
            &mut self.staged,
            &mut self.gitbutler,
            &mut self.target,
            &mut self.fast_forward,
            &mut self.not_in_target,
            &mut self.stacks,
            &mut self.lanes,
            &mut self.pull_requests,
            &mut self.unpushed,
        ];
        for paint in paints {
            paint.clear();
        }
        self
    }
}

/// One terminal attribute. It prints the bytes of `TERM=xterm-256color`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Code {
    /// Turns off each attribute (terminfo `sgr0`).
    Reset,
    /// Bold text (terminfo `bold`).
    Bold,
    /// A foreground color of the xterm 256-color palette (terminfo `setaf`).
    Color(u8),
}

impl fmt::Display for Code {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Code::Reset => f.write_str("\x1b(B\x1b[m"),
            Code::Bold => f.write_str("\x1b[1m"),
            Code::Color(n @ 0..=7) => write!(f, "\x1b[3{n}m"),
            Code::Color(n @ 8..=15) => write!(f, "\x1b[9{}m", n - 8),
            Code::Color(n) => write!(f, "\x1b[38;5;{n}m"),
        }
    }
}
