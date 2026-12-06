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
fn the_trunk_flow_reports_the_commits_to_fast_forward_to_push_and_to_pull() {
    let repo = Repo::init("main").commit("README");
    let elsewhere = commit_elsewhere(&repo, "HEAD");
    track(&repo, "origin", "main", &elsewhere);
    set_remote_head(&repo, "origin", "main");
    let repo = repo
        .commit("a.txt")
        .commit("b.txt")
        .lane("trunk", "c.txt")
        .commit("d.txt")
        .commit("e.txt")
        .gitbutler_project("refs/heads/trunk");

    assert_eq!(
        target_of(&repo),
        json!({
            "branch": "trunk",
            "publish": {
                "branch": "main",
                "fast_forward": 3,
                "upstream": {"ahead": 2, "behind": 1}
            }
        })
    );
}

#[test]
fn a_commit_on_the_publish_branch_alone_reports_the_commits_that_the_target_lacks() {
    let repo = Repo::init("main").commit("README");
    track(&repo, "origin", "main", "HEAD");
    set_remote_head(&repo, "origin", "main");
    repo.git(&["branch", "trunk"]);
    let repo = repo
        .commit("only-main.txt")
        .gitbutler_project("refs/heads/trunk");

    assert_eq!(
        target_of(&repo),
        json!({
            "branch": "trunk",
            "publish": {
                "branch": "main",
                "fast_forward": 0,
                "upstream": {"ahead": 1, "behind": 0},
                "not_in_target": 1
            }
        })
    );
}

#[test]
fn the_publish_branch_is_the_default_branch_when_the_remote_has_no_head() {
    let repo = Repo::init("main").commit("README");
    track(&repo, "origin", "main", "HEAD");
    repo.git(&["config", "init.defaultBranch", "main"]);
    let repo = repo
        .lane("trunk", "a.txt")
        .gitbutler_project("refs/heads/trunk");

    assert_eq!(target_of(&repo)["publish"]["branch"], "main");
}

#[test]
fn the_publish_branch_tracks_the_head_of_the_only_remote() {
    let repo = Repo::init("main").commit("README");
    track(&repo, "upstream", "main", "HEAD");
    set_remote_head(&repo, "upstream", "main");
    let repo = repo
        .lane("trunk", "a.txt")
        .gitbutler_project("refs/heads/trunk");

    assert_eq!(target_of(&repo)["publish"]["branch"], "main");
}

#[test]
fn the_publish_branch_tracks_the_head_of_the_push_remote_of_gitbutler() {
    let repo = Repo::init("main").commit("README");
    track(&repo, "fork", "main", "HEAD");
    set_remote_head(&repo, "fork", "main");
    repo.git(&["remote", "add", "origin", "/nonexistent/origin.git"]);
    repo.git(&["config", "gitbutler.project.pushRemote", "fork"]);
    let repo = repo
        .lane("trunk", "a.txt")
        .gitbutler_project("refs/heads/trunk");

    assert_eq!(target_of(&repo)["publish"]["branch"], "main");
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
fn a_target_with_an_upstream_that_was_never_fetched_reports_no_counts() {
    let repo = Repo::init("main").commit("README");
    track(&repo, "origin", "main", "HEAD");
    set_remote_head(&repo, "origin", "main");
    let repo = repo
        .lane("trunk", "a.txt")
        .gitbutler_project("refs/heads/trunk");
    repo.git(&["config", "branch.trunk.remote", "origin"]);
    repo.git(&["config", "branch.trunk.merge", "refs/heads/trunk"]);

    assert_eq!(target_of(&repo), json!({"branch": "trunk"}));
}

#[test]
fn the_publish_branch_has_the_name_of_the_remote_branch_when_two_branches_track_it() {
    let repo = Repo::init("main").commit("README");
    track(&repo, "origin", "main", "HEAD");
    set_remote_head(&repo, "origin", "main");
    repo.git(&["branch", "--track", "feature", "origin/main"]);
    let repo = repo
        .lane("trunk", "a.txt")
        .gitbutler_project("refs/heads/trunk");

    assert_eq!(target_of(&repo)["publish"]["branch"], "main");
}

#[test]
fn the_head_of_the_remote_wins_over_the_default_branch() {
    let repo = Repo::init("main").commit("README");
    track(&repo, "origin", "main", "HEAD");
    set_remote_head(&repo, "origin", "main");
    repo.git(&["branch", "develop"]);
    repo.git(&["config", "branch.develop.remote", "origin"]);
    repo.git(&["config", "branch.develop.merge", "refs/heads/develop"]);
    repo.git(&["update-ref", "refs/remotes/origin/develop", "HEAD"]);
    repo.git(&["config", "init.defaultBranch", "develop"]);
    let repo = repo
        .lane("trunk", "a.txt")
        .gitbutler_project("refs/heads/trunk");

    assert_eq!(target_of(&repo)["publish"]["branch"], "main");
}

#[test]
fn a_default_branch_with_no_upstream_is_no_publish_branch() {
    let repo = Repo::init("main").commit("README");
    repo.git(&["config", "init.defaultBranch", "main"]);
    let repo = repo
        .lane("trunk", "a.txt")
        .gitbutler_project("refs/heads/trunk");

    assert_eq!(target_of(&repo), json!({"branch": "trunk"}));
}

#[test]
fn a_target_with_no_upstream_and_no_publish_branch_reports_no_counts() {
    let repo = Repo::init("trunk")
        .commit("README")
        .gitbutler_project("refs/heads/trunk");

    assert_eq!(target_of(&repo), json!({"branch": "trunk"}));
}

#[test]
fn the_prompt_line_shows_the_commits_of_the_target_to_push_and_to_pull() {
    let repo = Repo::init("main").commit("README");
    let elsewhere = commit_elsewhere(&repo, "HEAD");
    track(&repo, "origin", "main", &elsewhere);
    let repo = repo
        .commit("a.txt")
        .commit("b.txt")
        .gitbutler_project("refs/heads/main");

    assert_eq!(prompt_of(&repo), "[main ↑2 ↓1][⧉0]\n");
}

#[test]
fn the_prompt_line_of_the_trunk_flow_shows_the_commits_to_fast_forward_to_push_and_to_pull() {
    let repo = Repo::init("main").commit("README");
    let elsewhere = commit_elsewhere(&repo, "HEAD");
    track(&repo, "origin", "main", &elsewhere);
    set_remote_head(&repo, "origin", "main");
    let repo = repo
        .commit("a.txt")
        .commit("b.txt")
        .lane("trunk", "c.txt")
        .commit("d.txt")
        .commit("e.txt")
        .gitbutler_project("refs/heads/trunk");

    assert_eq!(prompt_of(&repo), "[trunk →main 3 ↑2 ↓1][⧉0]\n");
}

#[test]
fn the_prompt_line_of_the_trunk_flow_names_the_publish_branch_also_when_nothing_waits() {
    let repo = Repo::init("main").commit("README");
    track(&repo, "origin", "main", "HEAD");
    set_remote_head(&repo, "origin", "main");
    let repo = repo
        .lane("trunk", "a.txt")
        .gitbutler_project("refs/heads/trunk");
    repo.git(&["switch", "--quiet", "main"]);
    repo.git(&["merge", "--quiet", "--ff-only", "trunk"]);
    repo.git(&["update-ref", "refs/remotes/origin/main", "main"]);
    repo.git(&["switch", "--quiet", "trunk"]);

    assert_eq!(prompt_of(&repo), "[trunk →main][⧉0]\n");
}

#[test]
fn the_prompt_line_of_the_trunk_flow_shows_the_commits_that_the_target_lacks() {
    let repo = Repo::init("main").commit("README");
    track(&repo, "origin", "main", "HEAD");
    set_remote_head(&repo, "origin", "main");
    repo.git(&["branch", "trunk"]);
    let repo = repo
        .commit("only-main.txt")
        .gitbutler_project("refs/heads/trunk");
    repo.git(&["switch", "--quiet", "trunk"]);

    assert_eq!(prompt_of(&repo), "[trunk →main ↑1 !1][⧉0]\n");
}

#[test]
fn the_prompt_line_of_a_workspace_paints_each_count_with_the_colors_of_the_style() {
    let repo = Repo::init("main").commit("README");
    let elsewhere = commit_elsewhere(&repo, "HEAD");
    track(&repo, "origin", "main", &elsewhere);
    set_remote_head(&repo, "origin", "main");
    repo.git(&["branch", "trunk"]);
    let repo = repo.commit("only-main.txt");
    repo.git(&["switch", "--quiet", "trunk"]);
    let repo = repo
        .commit("t.txt")
        .lane("lane-a", "a.txt")
        .gitbutler_project("refs/heads/trunk")
        .gitbutler_workspace("gitbutler/workspace", &["lane-a"]);

    rstat_in(repo.path())
        .args(["--shell", "ansi"])
        .assert()
        .success()
        .stdout(concat!(
            "\x1b(B\x1b[m[\x1b(B\x1b[m",
            "\x1b(B\x1b[m\x1b[1mtrunk\x1b(B\x1b[m ",
            "\x1b[36m→main 1\x1b(B\x1b[m ",
            "\x1b[36m↑1\x1b(B\x1b[m ",
            "\x1b[31m↓1\x1b(B\x1b[m ",
            "\x1b[31m!1\x1b(B\x1b[m",
            "\x1b(B\x1b[m]\x1b(B\x1b[m",
            "\x1b(B\x1b[m[\x1b(B\x1b[m",
            "\x1b[34m⧉1\x1b(B\x1b[m ",
            "\x1b[34m⑂1\x1b(B\x1b[m ",
            "\x1b[36m↑1\x1b(B\x1b[m",
            "\x1b(B\x1b[m]\x1b(B\x1b[m\n",
        ));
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

/// The prompt line of `rstat` without color codes.
fn prompt_of(repo: &Repo) -> String {
    let output = rstat_in(repo.path()).arg("--no-color").assert().success();
    String::from_utf8(output.get_output().stdout.clone()).unwrap()
}

/// The field `target` of the JSON of `rstat status`.
fn target_of(repo: &Repo) -> serde_json::Value {
    let output = rstat_in(repo.path()).arg("status").assert().success();
    let status: serde_json::Value = serde_json::from_slice(&output.get_output().stdout).unwrap();
    status["target"].clone()
}
