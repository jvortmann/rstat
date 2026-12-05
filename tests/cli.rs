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
fn a_clean_repository_reports_its_kind_its_branch_and_no_change() {
    let repo = Repo::init("main").commit("README");

    assert_eq!(
        status_json(repo.path()),
        json!({
            "version": 1,
            "vcs": "git",
            "branch": "main",
            "changes": {
                "conflict": false,
                "deleted": false,
                "untracked": false,
                "changed": false,
                "staged": false
            }
        })
    );
}

#[test]
fn a_subfolder_reports_the_repository_that_holds_it() {
    let repo = Repo::init("topic").commit("README");
    let subfolder = repo.path().join("docs/notes");
    std::fs::create_dir_all(&subfolder).unwrap();

    assert_eq!(status_json(&subfolder)["branch"], "topic");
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

#[test]
fn an_untracked_file_sets_the_untracked_flag() {
    let repo = started();
    repo.write("new.txt", "new\n");

    assert_eq!(status_json(repo.path())["changes"], changes(&["untracked"]));
}

#[test]
fn a_changed_file_sets_the_changed_flag() {
    let repo = started();
    repo.write("kept.txt", "changed\n");

    assert_eq!(status_json(repo.path())["changes"], changes(&["changed"]));
}

#[test]
fn a_deleted_file_sets_the_deleted_flag() {
    let repo = started();
    repo.remove("gone.txt");

    assert_eq!(status_json(repo.path())["changes"], changes(&["deleted"]));
}

#[test]
fn a_staged_change_sets_the_staged_flag() {
    let repo = started();
    repo.write("kept.txt", "changed\n");
    repo.git(&["add", "kept.txt"]);

    assert_eq!(status_json(repo.path())["changes"], changes(&["staged"]));
}

#[test]
fn a_conflict_where_both_sides_changed_the_file_sets_the_conflict_flag() {
    let repo = started();
    conflict_after(
        &repo,
        |side| side.write("kept.txt", "side\n"),
        |main| main.write("kept.txt", "main\n"),
    );

    assert_eq!(status_json(repo.path())["changes"], changes(&["conflict"]));
}

#[test]
fn a_conflict_where_the_other_side_deleted_the_file_sets_the_deleted_flag() {
    let repo = started();
    conflict_after(
        &repo,
        |side| side.remove("kept.txt"),
        |main| main.write("kept.txt", "main\n"),
    );

    assert_eq!(status_json(repo.path())["changes"], changes(&["deleted"]));
}

#[test]
fn a_conflict_where_both_sides_added_the_file_sets_the_staged_flag() {
    let repo = started();
    conflict_after(
        &repo,
        |side| side.write("new.txt", "side\n"),
        |main| main.write("new.txt", "main\n"),
    );

    assert_eq!(status_json(repo.path())["changes"], changes(&["staged"]));
}

#[test]
fn commits_ahead_of_the_upstream_show_in_the_upstream_counts() {
    let repo = started().track_upstream();
    repo.git(&["commit", "--quiet", "--allow-empty", "--message", "Ahead"]);

    assert_eq!(
        status_json(repo.path())["upstream"],
        json!({ "ahead": 1, "behind": 0 })
    );
}

#[test]
fn commits_behind_the_upstream_show_in_the_upstream_counts() {
    let repo = started().track_upstream();
    repo.push_from_another_clone();

    assert_eq!(
        status_json(repo.path())["upstream"],
        json!({ "ahead": 0, "behind": 1 })
    );
}

#[test]
fn bare_rstat_prints_the_status_as_json() {
    let repo = Repo::init("main").commit("README");

    assert_eq!(json_from(repo.path(), &[]), status_json(repo.path()));
}

#[test]
fn the_status_command_prints_json_without_the_json_flag() {
    let repo = Repo::init("main").commit("README");

    assert_eq!(
        json_from(repo.path(), &["status"]),
        status_json(repo.path())
    );
}

/// The start of each case of the zsh prompt test: the branch `main`,
/// with the files `kept.txt` and `gone.txt` in its commits.
fn started() -> Repo {
    Repo::init("main").commit("kept.txt").commit("gone.txt")
}

/// Commits `on_side` on the branch `side` and `on_main` on `main`.
/// Then it merges `side` into `main`, which stops on a conflict.
fn conflict_after(repo: &Repo, on_side: impl FnOnce(&Repo), on_main: impl FnOnce(&Repo)) {
    repo.git(&["switch", "--quiet", "--create", "side"]);
    on_side(repo);
    repo.git(&["add", "--all"]);
    repo.git(&["commit", "--quiet", "--message", "Side"]);
    repo.git(&["switch", "--quiet", "main"]);
    on_main(repo);
    repo.git(&["add", "--all"]);
    repo.git(&["commit", "--quiet", "--message", "Main"]);
    repo.merge_with_conflict("side");
}

/// The `changes` of the JSON, with only the flags in `set` true.
fn changes(set: &[&str]) -> serde_json::Value {
    let flags = ["conflict", "deleted", "untracked", "changed", "staged"];
    flags
        .iter()
        .map(|flag| (flag.to_string(), json!(set.contains(flag))))
        .collect::<serde_json::Map<_, _>>()
        .into()
}

/// Runs `rstat status --json` in `dir` and reads its output.
fn status_json(dir: &Path) -> serde_json::Value {
    json_from(dir, &["status", "--json"])
}

/// Runs `rstat` with `args` in `dir` and reads its JSON output.
fn json_from(dir: &Path, args: &[&str]) -> serde_json::Value {
    let output = rstat_in(dir).args(args).assert().success();
    let stdout = &output.get_output().stdout;
    serde_json::from_slice(stdout).unwrap_or_else(|error| {
        panic!(
            "stdout is not JSON ({error}): {:?}",
            String::from_utf8_lossy(stdout)
        )
    })
}
