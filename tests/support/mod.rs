//! Test support: throwaway repositories and a `rstat` command that runs in them.

use std::fs::File;
use std::io::Read;
use std::os::fd::FromRawFd;
use std::path::Path;
use std::process::{Command as StdCommand, Output, Stdio};

use assert_cmd::Command;
use tempfile::TempDir;

/// A git repository in a temporary folder, deleted when it goes out of scope.
pub struct Repo {
    dir: TempDir,
    /// The bare repository `origin`, when the repository has one.
    origin: Option<TempDir>,
}

impl Repo {
    /// Runs `git init` with `branch` as the first branch.
    pub fn init(branch: &str) -> Self {
        let repo = Repo {
            dir: TempDir::new().unwrap(),
            origin: None,
        };
        repo.git(&["init", "--quiet", "-b", branch]);
        repo
    }

    /// Adds a bare repository as `origin`, and pushes the branch to it as its upstream.
    pub fn track_upstream(mut self) -> Self {
        let origin = TempDir::new().unwrap();
        let url = origin.path().to_str().unwrap();
        self.git(&["init", "--quiet", "--bare", url]);
        self.git(&["remote", "add", "origin", url]);
        self.git(&["push", "--quiet", "--set-upstream", "origin", "HEAD"]);
        // A clone of `origin` then checks out the same branch.
        let head = self.run_git(&["symbolic-ref", "HEAD"]).stdout;
        let head = String::from_utf8(head).unwrap();
        self.git(&["--git-dir", url, "symbolic-ref", "HEAD", head.trim()]);
        self.origin = Some(origin);
        self
    }

    /// Pushes one more commit to `origin` from another clone, then fetches it.
    pub fn push_from_another_clone(&self) {
        let origin = self.origin.as_ref().expect("track_upstream first");
        let other = Repo {
            dir: TempDir::new().unwrap(),
            origin: None,
        };
        let (url, path) = (
            origin.path().to_str().unwrap(),
            other.path().to_str().unwrap(),
        );
        other.git(&["clone", "--quiet", url, path]);
        other.git(&[
            "commit",
            "--quiet",
            "--allow-empty",
            "--message",
            "Elsewhere",
        ]);
        other.git(&["push", "--quiet"]);
        self.git(&["fetch", "--quiet"]);
    }

    /// Writes `file` and commits it.
    pub fn commit(self, file: &str) -> Self {
        std::fs::write(self.path().join(file), format!("{file}\n")).unwrap();
        self.git(&["add", file]);
        self.git(&["commit", "--quiet", "-m", file]);
        self
    }

    /// Writes `text` to `file` in the worktree.
    pub fn write(&self, file: &str, text: &str) {
        std::fs::write(self.path().join(file), text).unwrap();
    }

    /// Deletes `file` from the worktree.
    pub fn remove(&self, file: &str) {
        std::fs::remove_file(self.path().join(file)).unwrap();
    }

    pub fn path(&self) -> &Path {
        self.dir.path()
    }

    /// Merges `branch`, and panics when the merge does not stop on a conflict.
    pub fn merge_with_conflict(&self, branch: &str) {
        let output = self.run_git(&["merge", branch]);
        assert!(
            !output.status.success(),
            "git merge {branch} had no conflict"
        );
    }

    /// Runs a git operation, such as a rebase, and panics when it does not stop.
    pub fn stop_in(&self, args: &[&str]) {
        let output = self.run_git(args);
        assert!(!output.status.success(), "git {args:?} did not stop");
    }

    /// Runs git in the repository and returns its output without the end of line.
    pub fn git_output(&self, args: &[&str]) -> String {
        let output = self.run_git(args);
        assert!(output.status.success(), "git {args:?} failed");
        String::from_utf8(output.stdout)
            .unwrap()
            .trim_end()
            .to_string()
    }

    /// Runs git in the repository and panics when it fails.
    pub fn git(&self, args: &[&str]) {
        let output = self.run_git(args);
        assert!(
            output.status.success(),
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    fn run_git(&self, args: &[&str]) -> Output {
        let mut git = StdCommand::new("git");
        isolate(&mut git);
        git.args([
            "-c",
            "user.name=rstat",
            "-c",
            "user.email=rstat@example.com",
        ])
        .args(args)
        .current_dir(self.path())
        .output()
        .unwrap()
    }
}

/// The `rstat` binary, started in `dir`.
pub fn rstat_in(dir: &Path) -> Command {
    let mut rstat = Command::cargo_bin("rstat").unwrap();
    rstat.current_dir(dir);
    for (key, value) in ISOLATION {
        rstat.env(key, value);
    }
    for key in OUTER_REPOSITORY {
        rstat.env_remove(key);
    }
    rstat
}

/// zsh with no startup files, which runs `script` in `dir`. `$RSTAT` holds the path of
/// the `rstat` binary.
pub fn zsh_in(dir: &Path, script: &str) -> Command {
    Command::from_std(zsh_command(dir, script))
}

/// Runs `zsh_in` with its output on a new terminal, and returns what the terminal shows.
/// The terminal turns each `\n` into `\r\n`.
pub fn zsh_in_terminal(dir: &Path, script: &str) -> String {
    let (mut terminal, output) = open_terminal();
    let mut zsh = zsh_command(dir, script);
    zsh.stdin(Stdio::null())
        .stdout(output.try_clone().unwrap())
        .stderr(output);
    let mut child = zsh.spawn().unwrap();
    // The read ends when no process holds the output side, so close the copies of the test.
    drop(zsh);
    let mut shown = Vec::new();
    let mut buffer = [0; 4096];
    // After the last write, macOS gives 0 bytes and Linux gives the error EIO.
    loop {
        match terminal.read(&mut buffer) {
            Ok(0) => break,
            Ok(count) => shown.extend_from_slice(&buffer[..count]),
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
            Err(error) if error.raw_os_error() == Some(libc::EIO) => break,
            Err(error) => panic!("cannot read the terminal: {error}"),
        }
    }
    assert!(child.wait().unwrap().success(), "zsh failed");
    String::from_utf8(shown).unwrap()
}

fn zsh_command(dir: &Path, script: &str) -> StdCommand {
    let mut zsh = StdCommand::new("zsh");
    isolate(&mut zsh);
    zsh.args(["-f", "+Z", "-c", script])
        .env("RSTAT", assert_cmd::cargo::cargo_bin("rstat"))
        .current_dir(dir);
    zsh
}

/// Opens a pseudo-terminal. It returns the side that a terminal reads, and the side that
/// a program writes its output to.
fn open_terminal() -> (File, File) {
    let (mut terminal, mut output) = (0, 0);
    let (name, settings, size) = (
        std::ptr::null_mut::<libc::c_char>(),
        std::ptr::null_mut::<libc::termios>(),
        std::ptr::null_mut::<libc::winsize>(),
    );
    // SAFETY: `openpty` writes two new file descriptors. It reads no name, settings or size.
    let result = unsafe { libc::openpty(&mut terminal, &mut output, name, settings, size) };
    assert_eq!(result, 0, "openpty failed");
    for fd in [terminal, output] {
        // A process that another test starts must not keep the terminal open.
        // SAFETY: `fcntl` only sets a flag on a file descriptor that `openpty` opened.
        let result = unsafe { libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC) };
        assert_eq!(result, 0, "fcntl failed");
    }
    // SAFETY: the two file descriptors are new, and nothing else owns them.
    unsafe { (File::from_raw_fd(terminal), File::from_raw_fd(output)) }
}

/// Keeps a repository around the test run, such as one that runs a hook, out of the tests.
const OUTER_REPOSITORY: [&str; 4] = [
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_CEILING_DIRECTORIES",
];

/// Keeps the git config of the user out of the tests.
const ISOLATION: [(&str, &str); 2] = [
    ("GIT_CONFIG_GLOBAL", "/dev/null"),
    ("GIT_CONFIG_NOSYSTEM", "1"),
];

fn isolate(git: &mut StdCommand) {
    for (key, value) in ISOLATION {
        git.env(key, value);
    }
    for key in OUTER_REPOSITORY {
        git.env_remove(key);
    }
}
