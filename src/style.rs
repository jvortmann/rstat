//! The style of the prompt line.

use std::fmt;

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
