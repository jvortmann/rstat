//! The style of the prompt line.

use std::fmt;

/// The codes that the shell writes as zero width before or after a part of the prompt
/// line. An empty paint prints nothing.
pub type Paint = Vec<Code>;

/// The paints of the prompt line, one for each part and each mark.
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
}

impl Default for Style {
    /// The colors of the dots `colors` file, as `gitstatus.zsh` uses them.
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
        }
    }
}

impl Style {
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

#[cfg(test)]
mod tests {
    use super::Code;

    #[test]
    fn each_color_of_the_palette_prints_the_bytes_of_xterm_256color() {
        let expected = [
            (0, "\x1b[30m"),
            (7, "\x1b[37m"),
            (8, "\x1b[90m"),
            (15, "\x1b[97m"),
            (16, "\x1b[38;5;16m"),
            (214, "\x1b[38;5;214m"),
            (255, "\x1b[38;5;255m"),
        ];
        for (n, bytes) in expected {
            assert_eq!(Code::Color(n).to_string(), bytes, "color {n}");
        }
    }
}
