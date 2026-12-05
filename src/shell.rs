//! The shell adapters. Each adapter writes the escape codes of the prompt line for one shell or a
//! terminal. It adds the markers that its target needs.

use std::fmt::Write;
use std::io::IsTerminal;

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

/// Picks the adapter when no `--shell` is given. Decision record 0006 gives the rules.
pub fn detect() -> &'static dyn Shell {
    if std::io::stdout().is_terminal() {
        return &Ansi;
    }
    match parent_name().as_deref() {
        Some("zsh") => &Zsh,
        _ => &Ansi,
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

/// The name of the program of the parent process, such as `zsh`, read without a new process.
#[cfg(target_os = "linux")]
fn parent_name() -> Option<String> {
    let parent = std::os::unix::process::parent_id();
    let name = std::fs::read_to_string(format!("/proc/{parent}/comm")).ok()?;
    Some(name.trim_end().to_owned())
}

/// The name of the program of the parent process, such as `zsh`, read without a new process.
#[cfg(target_os = "macos")]
fn parent_name() -> Option<String> {
    let parent = libc::c_int::try_from(std::os::unix::process::parent_id()).ok()?;
    let mut name = [0u8; 64];
    // SAFETY: `proc_name` copies 32 bytes and refuses a buffer smaller than that. `name` has room
    // for 64 bytes, and the call returns the name length, or 0 on an error.
    let written = unsafe { libc::proc_name(parent, name.as_mut_ptr().cast(), name.len() as u32) };
    let written = usize::try_from(written)
        .ok()
        .filter(|&written| written > 0)?;
    String::from_utf8(name[..written].to_vec()).ok()
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn parent_name() -> Option<String> {
    None
}
