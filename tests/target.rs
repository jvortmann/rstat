//! The target part of a GitButler project: decision record 0010.

#[allow(dead_code)]
mod support;

use serde_json::json;

use support::{Repo, rstat_in};

#[test]
fn a_target_ahead_of_its_upstream_reports_the_commits_to_push() {
    let repo = Repo::init("main").commit("README");
    track(&repo, "origin", "main", "HEAD");
    let repo = repo
        .commit("a.txt")
        .commit("b.txt")
        .gitbutler_project("refs/heads/main");

    assert_eq!(
        target_of(&repo),
        json!({"branch": "main", "upstream": {"ahead": 2, "behind": 0}})
    );
}

#[test]
fn a_target_behind_its_upstream_reports_the_commits_to_pull() {
    let repo = Repo::init("main").commit("README");
    let elsewhere = commit_elsewhere(&repo, "HEAD");
    track(&repo, "origin", "main", &elsewhere);
    let repo = repo.gitbutler_project("refs/heads/main");

    assert_eq!(
        target_of(&repo),
        json!({"branch": "main", "upstream": {"ahead": 0, "behind": 1}})
    );
}

#[test]
fn a_target_key_that_names_a_missing_branch_reports_no_target() {
    let repo = Repo::init("main").commit("README");
    track(&repo, "origin", "main", "HEAD");
    set_remote_head(&repo, "origin", "main");
    let repo = repo.gitbutler_project("refs/heads/trunk");

    assert_eq!(target_of(&repo), serde_json::Value::Null);
}

#[test]
fn a_target_with_no_upstream_and_no_publish_branch_reports_no_counts() {
    let repo = Repo::init("trunk")
        .commit("README")
        .gitbutler_project("refs/heads/trunk");

    assert_eq!(target_of(&repo), json!({"branch": "trunk"}));
}

/// Adds the remote `remote` with no repository behind it, and gives `branch` the upstream
/// `<remote>/<branch>` at the commit `at`. `rstat` never contacts a remote, so the
/// remote-tracking ref is enough.
fn track(repo: &Repo, remote: &str, branch: &str, at: &str) {
    repo.git(&[
        "remote",
        "add",
        remote,
        &format!("/nonexistent/{remote}.git"),
    ]);
    repo.git(&["config", &format!("branch.{branch}.remote"), remote]);
    let merge = format!("refs/heads/{branch}");
    repo.git(&["config", &format!("branch.{branch}.merge"), &merge]);
    let tracking = format!("refs/remotes/{remote}/{branch}");
    repo.git(&["update-ref", &tracking, at]);
}

/// Points `refs/remotes/<remote>/HEAD` at `<remote>/<branch>`, as a clone does.
fn set_remote_head(repo: &Repo, remote: &str, branch: &str) {
    let head = format!("refs/remotes/{remote}/HEAD");
    let target = format!("refs/remotes/{remote}/{branch}");
    repo.git(&["symbolic-ref", &head, &target]);
}

/// Makes a commit on top of `parent` that no branch holds, as a push from another clone
/// does, and returns its id.
fn commit_elsewhere(repo: &Repo, parent: &str) -> String {
    let tree = format!("{parent}^{{tree}}");
    repo.git_output(&["commit-tree", &tree, "-p", parent, "-m", "Elsewhere"])
}

/// The field `target` of the JSON of `rstat status`.
fn target_of(repo: &Repo) -> serde_json::Value {
    let output = rstat_in(repo.path()).arg("status").assert().success();
    let status: serde_json::Value = serde_json::from_slice(&output.get_output().stdout).unwrap();
    status["target"].clone()
}
