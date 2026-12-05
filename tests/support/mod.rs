//! Test support: throwaway repositories and a `rstat` command that runs in them.

use std::path::Path;
use std::process::Command as StdCommand;

use assert_cmd::Command;
use tempfile::TempDir;

/// A git repository in a temporary folder, deleted when it goes out of scope.
pub struct Repo {
    dir: TempDir,
}

impl Repo {
    /// Runs `git init` with `branch` as the first branch.
    pub fn init(branch: &str) -> Self {
        let repo = Repo {
            dir: TempDir::new().unwrap(),
        };
        repo.git(&["init", "--quiet", "-b", branch]);
        repo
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

    /// Runs git in the repository and panics when it fails.
    pub fn git(&self, args: &[&str]) {
        let mut git = StdCommand::new("git");
        isolate(&mut git);
        let status = git
            .args([
                "-c",
                "user.name=rstat",
                "-c",
                "user.email=rstat@example.com",
            ])
            .args(args)
            .current_dir(self.path())
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?} failed");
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
