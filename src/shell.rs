//! The shell adapters. Each one marks the escape codes of the prompt line for one shell.

use std::fmt::Write;

use crate::style::Code;

/// How a shell marks the escape codes that print nothing, so that it can count the width
/// of the prompt line. The renderer owns the layout. An adapter owns only the markers.
pub trait Shell {
    /// Appends `codes` to `line`, marked as zero width. It appends nothing when `codes`
    /// is empty.
    fn zero_width(&self, line: &mut String, codes: &[Code]);
}

/// zsh, which reads `%{` and `%}` in `PROMPT`. Each code gets its own pair, and the codes
/// of one call get one more pair. Decision record 0006 says why.
pub struct Zsh;

impl Shell for Zsh {
    fn zero_width(&self, line: &mut String, codes: &[Code]) {
        if codes.is_empty() {
            return;
        }
        line.push_str("%{");
        for code in codes {
            let _ = write!(line, "%{{{code}%}}");
        }
        line.push_str("%}");
    }
}

/// A terminal, which needs no markers.
pub struct Ansi;

impl Shell for Ansi {
    fn zero_width(&self, line: &mut String, codes: &[Code]) {
        for code in codes {
            let _ = write!(line, "{code}");
        }
    }
}
