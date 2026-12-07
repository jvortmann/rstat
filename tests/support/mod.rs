//! Test support: throwaway repositories, a `rstat` command that runs in them, readers of
//! its JSON, and a stub program that fails.

use std::fs::File;
use std::io::Read;
use std::os::fd::FromRawFd;
use std::os::unix::fs::PermissionsExt;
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

    /// Creates the branch `lane` at HEAD, switches to it and commits `file` on it.
    pub fn lane(self, lane: &str, file: &str) -> Self {
        self.git(&["switch", "--quiet", "--create", lane]);
        self.commit(file)
    }

    /// Makes the repository a GitButler project, as `but` does: it sets the config key
    /// `gitbutler.project.targetRef` to `target`, such as `refs/heads/main`.
    pub fn gitbutler_project(self, target: &str) -> Self {
        self.git(&["config", "gitbutler.project.targetRef", target]);
        self
    }

    /// Makes the workspace commit of GitButler on the new branch `branch`, and puts HEAD
    /// on it. The commit has one parent for each stack tip in `tips`, and its tree merges them.
    pub fn gitbutler_workspace(self, branch: &str, tips: &[&str]) -> Self {
        let (first, others) = tips.split_first().expect("a workspace needs a stack tip");
        self.git(&["switch", "--quiet", "--detach", first]);
        if !others.is_empty() {
            let mut merge = vec!["merge", "--quiet", "--no-ff", "--no-edit"];
            merge.extend(others);
            self.git(&merge);
        }
        let tree = self.git_output(&["rev-parse", "HEAD^{tree}"]);
        let mut commit_tree = vec!["commit-tree", &tree, "-m", "GitButler Workspace Commit"];
        for tip in tips {
            commit_tree.extend(["-p", tip]);
        }
        let commit = self.git_output(&commit_tree);
        self.git(&["switch", "--quiet", "--create", branch, &commit]);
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

/// A home folder in a temporary folder, with a global git config in it. It is deleted
/// when it goes out of scope.
pub struct GlobalConfig {
    home: TempDir,
}

impl GlobalConfig {
    /// Writes each key and value of `entries` to the global git config.
    pub fn with(entries: &[(&str, &str)]) -> Self {
        let config = GlobalConfig {
            home: TempDir::new().unwrap(),
        };
        for (key, value) in entries {
            let mut git = StdCommand::new("git");
            isolate(&mut git);
            let output = git
                .arg("config")
                .arg("--file")
                .arg(config.file())
                .args([key, value])
                .output()
                .unwrap();
            assert!(output.status.success(), "git config {key} failed");
        }
        config
    }

    fn file(&self) -> std::path::PathBuf {
        self.home.path().join(".gitconfig")
    }
}

/// The `rstat` binary, started in `dir`, with `global` as its global git config and home folder.
pub fn rstat_with_global_config(dir: &Path, global: &GlobalConfig) -> Command {
    let mut rstat = rstat_in(dir);
    rstat
        .env("HOME", global.home.path())
        .env("GIT_CONFIG_GLOBAL", global.file());
    rstat
}

/// Sets the git config key `key` to `value` for `rstat`, through the environment.
pub fn config_in_env<'a>(rstat: &'a mut Command, key: &str, value: &str) -> &'a mut Command {
    rstat
        .env("GIT_CONFIG_COUNT", "1")
        .env("GIT_CONFIG_KEY_0", key)
        .env("GIT_CONFIG_VALUE_0", value)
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

/// Runs `rstat` and reads its JSON output.
pub fn json_of(rstat: &mut Command) -> serde_json::Value {
    let output = rstat.assert().success();
    let stdout = &output.get_output().stdout;
    serde_json::from_slice(stdout).unwrap_or_else(|error| {
        panic!(
            "stdout is not JSON ({error}): {:?}",
            String::from_utf8_lossy(stdout)
        )
    })
}

/// The lanes of each stack in `stacks`, each lane as the list of its values for `fields`.
pub fn lanes_with(stacks: &serde_json::Value, fields: &[&str]) -> serde_json::Value {
    each_lane(stacks, |lane| values_of(lane, fields))
}

/// The stacks of `stacks`, with `of_lane` of each lane in place of the lane.
pub fn each_lane(
    stacks: &serde_json::Value,
    of_lane: impl Fn(&serde_json::Value) -> serde_json::Value,
) -> serde_json::Value {
    list(stacks, "stacks")
        .iter()
        .map(|stack| {
            let lanes: Vec<_> = list(&stack["lanes"], "lanes")
                .iter()
                .map(&of_lane)
                .collect();
            serde_json::Value::from(lanes)
        })
        .collect()
}

/// The values of `fields` in the object `value`, as a list.
pub fn values_of(value: &serde_json::Value, fields: &[&str]) -> serde_json::Value {
    fields.iter().map(|field| value[field].clone()).collect()
}

/// The items of the list `value`. It panics with `name` when `value` is no list.
pub fn list<'a>(value: &'a serde_json::Value, name: &str) -> &'a Vec<serde_json::Value> {
    value
        .as_array()
        .unwrap_or_else(|| panic!("{name} is no list: {value}"))
}

/// Writes a program `name` in `dir` that adds its arguments to a file and fails.
/// It returns the path of that file, which exists only after a call.
pub fn failing_stub(dir: &Path, name: &str) -> std::path::PathBuf {
    let calls = dir.join("calls");
    let program = dir.join(name);
    let script = format!("#!/bin/sh\necho \"$*\" >> '{}'\nexit 1\n", calls.display());
    std::fs::write(&program, script).unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    calls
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

/// The trailer that GitButler adds to the message of a conflicted commit.
pub const CONFLICT_TRAILER: &str =
    "GitButler-Conflict: This is a GitButler-managed conflicted commit.";

/// Writes the files `write`, deletes the folders `delete`, and commits all with the
/// paragraphs of `message`.
pub fn commit_files(repo: &Repo, write: &[&str], delete: &[&str], message: &[&str]) {
    for file in write {
        let path = repo.path().join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "text\n").unwrap();
    }
    for folder in delete {
        repo.git(&["rm", "-r", "--quiet", folder]);
    }
    repo.git(&["add", "--all"]);
    let mut commit = vec!["commit", "--quiet"];
    for paragraph in message {
        commit.extend(["-m", paragraph]);
    }
    repo.git(&commit);
}

/// Keeps a repository around the test run, such as one that runs a hook, out of the tests.
const OUTER_REPOSITORY: [&str; 4] = [
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_CEILING_DIRECTORIES",
];

/// Keeps the git config of the user out of the tests.
const ISOLATION: [(&str, &str); 3] = [
    ("GIT_CONFIG_GLOBAL", "/dev/null"),
    ("GIT_CONFIG_NOSYSTEM", "1"),
    ("GIT_CONFIG_COUNT", "0"),
];

fn isolate(git: &mut StdCommand) {
    for (key, value) in ISOLATION {
        git.env(key, value);
    }
    for key in OUTER_REPOSITORY {
        git.env_remove(key);
    }
}
