mod support;

use std::path::Path;

use predicates::prelude::*;
use serde_json::json;

use support::{Repo, rstat_in};

#[test]
fn prints_its_version() {
    rstat_in(Path::new("."))
        .arg("--version")
        .assert()
        .success()
        .stdout(predicate::str::is_match(r"^rstat \d+\.\d+\.\d+\n$").unwrap());
}

#[test]
fn a_repository_with_one_commit_reports_its_kind_and_branch() {
    let repo = Repo::init("main").commit("README");

    assert_eq!(
        status_json(repo.path()),
        json!({ "version": 1, "vcs": "git", "branch": "main" })
    );
}

#[test]
fn a_subfolder_reports_the_repository_that_holds_it() {
    let repo = Repo::init("topic").commit("README");
    let subfolder = repo.path().join("docs/notes");
    std::fs::create_dir_all(&subfolder).unwrap();

    assert_eq!(
        status_json(&subfolder),
        json!({ "version": 1, "vcs": "git", "branch": "topic" })
    );
}

#[test]
fn a_folder_outside_any_repository_gives_no_output() {
    let folder = tempfile::tempdir().unwrap();

    rstat_in(folder.path())
        .args(["status", "--json"])
        .assert()
        .success()
        .stdout("")
        .stderr("");
}

/// Runs `rstat status --json` in `dir` and reads its output.
fn status_json(dir: &Path) -> serde_json::Value {
    let output = rstat_in(dir).args(["status", "--json"]).assert().success();
    let stdout = &output.get_output().stdout;
    serde_json::from_slice(stdout).unwrap_or_else(|error| {
        panic!(
            "stdout is not JSON ({error}): {:?}",
            String::from_utf8_lossy(stdout)
        )
    })
}
