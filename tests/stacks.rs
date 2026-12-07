#[allow(dead_code)]
mod support;

use std::path::Path;

use serde_json::json;
use support::{
    CONFLICT_TRAILER, Repo, commit_files, each_lane, lanes_with, list, rstat_in, values_of,
};

#[test]
fn a_workspace_with_no_lane_reports_no_stack() {
    let repo = Repo::init("main")
        .commit("README")
        .gitbutler_project("refs/heads/main")
        .gitbutler_workspace("gitbutler/workspace", &["main"]);

    assert_eq!(stacks_of(repo.path()), json!([]));
}

#[test]
fn each_stack_lists_its_lanes_from_the_top_with_the_count_of_their_own_commits() {
    let repo = four_lanes_in_three_stacks();

    assert_eq!(
        lanes_with(&stacks_of(repo.path()), &["name", "count"]),
        json!([
            [["lane-d", 1], ["lane-a", 1]],
            [["lane-b", 3]],
            [["lane-c", 1]]
        ])
    );
}

#[test]
fn a_branch_in_the_target_outside_the_workspace_or_of_gitbutler_is_no_lane() {
    let repo = Repo::init("main")
        .commit("README")
        .lane("done", "done.txt")
        .lane("lane-a", "a.txt");
    repo.git(&["switch", "--quiet", "main"]);
    let repo = repo.lane("unapplied", "unapplied.txt");
    repo.git(&["switch", "--quiet", "main"]);
    repo.git(&["merge", "--quiet", "--ff-only", "done"]);
    repo.git(&["branch", "gitbutler/edit", "lane-a"]);
    let repo = repo
        .gitbutler_project("refs/heads/main")
        .gitbutler_workspace("gitbutler/workspace", &["lane-a"]);

    assert_eq!(
        lanes_with(&stacks_of(repo.path()), &["name", "count"]),
        json!([[["lane-a", 1]]])
    );
}

#[test]
fn in_single_branch_mode_the_branch_of_head_tops_the_only_stack() {
    let repo = Repo::init("main")
        .commit("README")
        .lane("lane-a", "a.txt")
        .lane("lane-c", "c1.txt")
        .commit("c2.txt")
        .gitbutler_project("refs/heads/main");

    assert_eq!(
        lanes_with(&stacks_of(repo.path()), &["name", "count"]),
        json!([[["lane-c", 2], ["lane-a", 1]]])
    );
}

#[test]
fn each_lane_lists_its_own_commits_newest_first_with_their_ids_and_titles() {
    let repo = four_lanes_in_three_stacks();
    let commit =
        |rev: &str, title: &str| json!([repo.git_output(&["rev-parse", "--short", rev]), title]);

    assert_eq!(
        commits_with(&stacks_of(repo.path()), &["id", "title"]),
        json!([
            [[commit("lane-d", "d.txt")], [commit("lane-a", "a.txt")]],
            [[
                commit("lane-b", "b3.txt"),
                commit("lane-b~1", "b2.txt"),
                commit("lane-b~2", "b1.txt")
            ]],
            [[commit("lane-c", "c.txt")]]
        ])
    );
}

#[test]
fn a_lane_lists_only_its_8_newest_commits_and_counts_them_all() {
    let mut repo = Repo::init("main").commit("README").lane("lane-a", "01.txt");
    for number in 2..=10 {
        repo = repo.commit(&format!("{number:02}.txt"));
    }
    let repo = repo
        .gitbutler_project("refs/heads/main")
        .gitbutler_workspace("gitbutler/workspace", &["lane-a"]);

    let stacks = stacks_of(repo.path());

    assert_eq!(
        (
            lanes_with(&stacks, &["count"]),
            commits_with(&stacks, &["title"])
        ),
        (
            json!([[[10]]]),
            json!([[[
                ["10.txt"],
                ["09.txt"],
                ["08.txt"],
                ["07.txt"],
                ["06.txt"],
                ["05.txt"],
                ["04.txt"],
                ["03.txt"]
            ]]])
        )
    );
}

#[test]
fn a_commit_with_the_conflict_trailer_and_a_conflict_entry_in_its_tree_is_conflicted() {
    let repo = with_conflicted_commits();

    assert_eq!(
        commits_with(&stacks_of(repo.path()), &["title", "conflicted"]),
        json!([[[
            ["[conflict] lowercase trailer", true],
            ["[conflict] trailer and a .conflict- entry", true],
            ["a .conflict- entry only", false],
            ["[conflict] trailer only", false],
            ["[conflict] trailer and .auto-resolution", true],
            ["plain", false],
            ["a.txt", false]
        ]]])
    );
}

#[test]
fn a_lane_counts_its_conflicted_commits_also_after_the_8_that_it_lists() {
    let mut repo = Repo::init("main").commit("README").lane("lane-a", "a.txt");
    commit_files(
        &repo,
        &[".auto-resolution/f.txt"],
        &[],
        &["[conflict] old", CONFLICT_TRAILER],
    );
    for number in 1..=8 {
        repo = repo.commit(&format!("{number}.txt"));
    }
    let repo = repo
        .gitbutler_project("refs/heads/main")
        .gitbutler_workspace("gitbutler/workspace", &["lane-a"]);

    assert_eq!(
        lanes_with(&stacks_of(repo.path()), &["count", "conflicted"]),
        json!([[[10, 1]]])
    );
}

#[test]
fn a_lane_counts_the_commits_that_its_upstream_lacks_or_all_with_no_upstream() {
    let repo = Repo::init("main")
        .commit("README")
        .lane("pushed", "p1.txt")
        .commit("p2.txt");
    repo.git(&["switch", "--quiet", "main"]);
    let repo = repo.lane("never-pushed", "n.txt");
    repo.git(&["remote", "add", "origin", "/nonexistent"]);
    repo.git(&[
        "update-ref",
        "refs/remotes/origin/pushed-remote",
        "pushed~1",
    ]);
    repo.git(&["config", "branch.pushed.remote", "origin"]);
    repo.git(&["config", "branch.pushed.merge", "refs/heads/pushed-remote"]);
    let repo = repo
        .gitbutler_project("refs/heads/main")
        .gitbutler_workspace("gitbutler/workspace", &["pushed", "never-pushed"]);

    assert_eq!(
        lanes_with(&stacks_of(repo.path()), &["name", "unpushed", "remote"]),
        json!([
            [["pushed", 1, "origin/pushed-remote"]],
            [["never-pushed", 1, null]]
        ])
    );
}

#[test]
fn a_lane_with_no_upstream_compares_with_the_remote_branch_of_its_name_on_the_first_remote() {
    let repo = Repo::init("main")
        .commit("README")
        .lane("lane-a", "a1.txt")
        .commit("a2.txt");
    for remote in ["upstream", "fork"] {
        repo.git(&["remote", "add", remote, "/nonexistent"]);
        let remote_branch = format!("refs/remotes/{remote}/lane-a");
        repo.git(&["update-ref", &remote_branch, "lane-a~1"]);
    }
    let repo = repo
        .gitbutler_project("refs/heads/main")
        .gitbutler_workspace("gitbutler/workspace", &["lane-a"]);

    assert_eq!(
        lanes_with(&stacks_of(repo.path()), &["unpushed", "remote"]),
        json!([[[1, "fork/lane-a"]]])
    );
}

#[test]
fn a_lane_rebased_after_its_push_counts_the_commits_that_its_remote_branch_lacks() {
    let repo = Repo::init("main")
        .commit("README")
        .lane("lane-a", "a1.txt")
        .commit("a2.txt");
    repo.git(&["remote", "add", "origin", "/nonexistent"]);
    repo.git(&["update-ref", "refs/remotes/origin/lane-a", "lane-a"]);
    repo.git(&["commit", "--quiet", "--amend", "--message", "a2 again"]);
    let repo = repo
        .gitbutler_project("refs/heads/main")
        .gitbutler_workspace("gitbutler/workspace", &["lane-a"]);

    assert_eq!(
        lanes_with(&stacks_of(repo.path()), &["count", "unpushed", "remote"]),
        json!([[[2, 1, "origin/lane-a"]]])
    );
}

#[test]
fn a_lane_with_a_merge_lists_its_commits_breadth_first_from_the_tip() {
    let repo = Repo::init("main")
        .commit("README")
        .lane("lane-a", "a1.txt")
        .lane("side", "s1.txt");
    repo.git(&["switch", "--quiet", "lane-a"]);
    let repo = repo.commit("a2.txt");
    repo.git(&[
        "merge",
        "--quiet",
        "--no-ff",
        "--message",
        "Merge side",
        "side",
    ]);
    repo.git(&["branch", "--quiet", "--delete", "side"]);
    let repo = repo
        .gitbutler_project("refs/heads/main")
        .gitbutler_workspace("gitbutler/workspace", &["lane-a"]);

    assert_eq!(
        commits_with(&stacks_of(repo.path()), &["title"]),
        json!([[[["Merge side"], ["a2.txt"], ["s1.txt"], ["a1.txt"]]]])
    );
}

#[test]
fn the_prompt_line_of_a_workspace_counts_its_stacks_lanes_and_commits_to_push() {
    let repo = four_lanes_in_three_stacks();

    rstat_in(repo.path())
        .arg("--no-color")
        .assert()
        .success()
        .stdout("[⧓ ◎ main][⧉3 ⑂4 ↑6]\n");
}

#[test]
fn the_prompt_line_of_a_workspace_counts_the_lanes_with_a_conflicted_commit() {
    let repo = Repo::init("main").commit("README").lane("lane-a", "a.txt");
    for side in ["0", "1"] {
        let file = format!(".conflict-side-{side}/a{side}.txt");
        commit_files(&repo, &[&file], &[], &["[conflict] a", CONFLICT_TRAILER]);
    }
    repo.git(&["switch", "--quiet", "main"]);
    let repo = repo.lane("lane-b", "b.txt");
    commit_files(
        &repo,
        &[".conflict-side-0/b.txt"],
        &[],
        &["[conflict] b", CONFLICT_TRAILER],
    );
    repo.git(&["switch", "--quiet", "main"]);
    let repo = repo
        .lane("lane-c", "c.txt")
        .gitbutler_project("refs/heads/main")
        .gitbutler_workspace("gitbutler/workspace", &["lane-a", "lane-b", "lane-c"]);

    rstat_in(repo.path())
        .arg("--no-color")
        .assert()
        .success()
        .stdout("[⧓ ◎ main][⧉3 ⑂3 Ϟ2 ↑6]\n");
}

#[test]
fn the_prompt_line_of_a_workspace_does_not_flag_a_lane_by_the_conflict_trailer_alone() {
    let repo = Repo::init("main").commit("README").lane("lane-a", "a.txt");
    commit_files(
        &repo,
        &["f.txt"],
        &[],
        &["[conflict] trailer only", CONFLICT_TRAILER],
    );
    let repo = repo
        .gitbutler_project("refs/heads/main")
        .gitbutler_workspace("gitbutler/workspace", &["lane-a"]);

    rstat_in(repo.path())
        .arg("--no-color")
        .assert()
        .success()
        .stdout("[⧓ ◎ main][⧉1 ⑂1 ↑2]\n");
}

#[test]
fn the_prompt_line_of_a_workspace_looks_past_a_commit_with_the_trailer_alone() {
    let repo = Repo::init("main").commit("README").lane("lane-a", "a.txt");
    commit_files(
        &repo,
        &[".conflict-side-0/a.txt"],
        &[],
        &["[conflict] a", CONFLICT_TRAILER],
    );
    commit_files(
        &repo,
        &["f.txt"],
        &[".conflict-side-0"],
        &["[conflict] trailer only", CONFLICT_TRAILER],
    );
    let repo = repo
        .gitbutler_project("refs/heads/main")
        .gitbutler_workspace("gitbutler/workspace", &["lane-a"]);

    rstat_in(repo.path())
        .arg("--no-color")
        .assert()
        .success()
        .stdout("[⧓ ◎ main][⧉1 ⑂1 Ϟ1 ↑3]\n");
}

#[test]
fn the_prompt_line_of_a_workspace_shows_the_change_flags_and_not_the_upstream_of_head() {
    let repo = Repo::init("main")
        .commit("README")
        .lane("lane-a", "a1.txt")
        .commit("a2.txt");
    repo.git(&["remote", "add", "origin", "/nonexistent"]);
    repo.git(&["update-ref", "refs/remotes/origin/lane-a", "lane-a~1"]);
    repo.git(&["config", "branch.lane-a.remote", "origin"]);
    repo.git(&["config", "branch.lane-a.merge", "refs/heads/lane-a"]);
    let repo = repo.gitbutler_project("refs/heads/main");
    repo.write("new.txt", "new\n");

    rstat_in(repo.path())
        .arg("--no-color")
        .assert()
        .success()
        .stdout("[⧓ ◎ main][⧉1 ⑂1 ↑1][•]\n");
}

#[test]
fn the_prompt_line_of_a_workspace_with_a_detached_head_shows_the_head_first() {
    let repo = Repo::init("main").commit("README").lane("lane-a", "a.txt");
    repo.write("README", "lane\n");
    repo.git(&["commit", "--quiet", "--all", "--message", "Lane"]);
    repo.git(&["switch", "--quiet", "main"]);
    repo.write("README", "main\n");
    repo.git(&["commit", "--quiet", "--all", "--message", "Main"]);
    let repo = repo.gitbutler_project("refs/heads/main");
    repo.git(&["switch", "--quiet", "lane-a"]);
    repo.stop_in(&["rebase", "main"]);

    rstat_in(repo.path())
        .arg("--no-color")
        .assert()
        .success()
        .stdout("[no branch, rebasing lane-a][⧓ ◎ main][⧉0][Ϟ]\n");
}

#[test]
fn the_prompt_line_of_a_workspace_with_no_target_group_shows_no_gitbutler_mark() {
    let repo = Repo::init("main").commit("README");
    repo.git(&["update-ref", "refs/remotes/origin/main", "main"]);
    let repo = repo
        .lane("lane-a", "a.txt")
        .gitbutler_project("refs/remotes/origin/main")
        .gitbutler_workspace("gitbutler/workspace", &["lane-a"]);

    rstat_in(repo.path())
        .arg("--no-color")
        .assert()
        .success()
        .stdout("[⧉1 ⑂1 ↑1]\n");
}

/// A workspace with the lane `lane-a`, whose commits have the marks of a conflicted
/// commit of GitButler: the trailer `GitButler-Conflict`, and entries in the root tree.
fn with_conflicted_commits() -> Repo {
    let repo = Repo::init("main").commit("README").lane("lane-a", "a.txt");
    let trailer = CONFLICT_TRAILER;
    let lowercase_trailer = CONFLICT_TRAILER.to_lowercase();
    // The files to write, the folders to delete, and the message.
    let commits: [(&[&str], &[&str], &[&str]); 6] = [
        (&["f.txt"], &[], &["plain"]),
        (
            &[".auto-resolution/f.txt"],
            &[],
            &["[conflict] trailer and .auto-resolution", trailer],
        ),
        (
            &["g.txt"],
            &[".auto-resolution"],
            &["[conflict] trailer only", trailer],
        ),
        (
            &[".conflict-side-0/f.txt"],
            &[],
            &["a .conflict- entry only"],
        ),
        (
            &["h.txt"],
            &[],
            &["[conflict] trailer and a .conflict- entry", trailer],
        ),
        (
            &["i.txt"],
            &[],
            &["[conflict] lowercase trailer", &lowercase_trailer],
        ),
    ];
    for (write, delete, message) in commits {
        commit_files(&repo, write, delete, message);
    }
    repo.gitbutler_project("refs/heads/main")
        .gitbutler_workspace("gitbutler/workspace", &["lane-a"])
}

/// The workspace of the research, section 2: 4 lanes in 3 stacks, with the target `main`.
/// `lane-d` sits on `lane-a`, so `git rev-list --count main..lane-d` gives 2.
fn four_lanes_in_three_stacks() -> Repo {
    let repo = Repo::init("main")
        .commit("README")
        .lane("lane-a", "a.txt")
        .lane("lane-d", "d.txt");
    repo.git(&["switch", "--quiet", "main"]);
    let repo = repo
        .lane("lane-b", "b1.txt")
        .commit("b2.txt")
        .commit("b3.txt");
    repo.git(&["switch", "--quiet", "main"]);
    repo.lane("lane-c", "c.txt")
        .gitbutler_project("refs/heads/main")
        .gitbutler_workspace("gitbutler/workspace", &["lane-d", "lane-b", "lane-c"])
}

/// The commits of each lane of each stack in `stacks`, each commit as the list of its
/// values for `fields`.
fn commits_with(stacks: &serde_json::Value, fields: &[&str]) -> serde_json::Value {
    each_lane(stacks, |lane| {
        list(&lane["commits"], "commits")
            .iter()
            .map(|commit| values_of(commit, fields))
            .collect()
    })
}

/// Runs `rstat status --json` in `dir` and returns the field `stacks`.
fn stacks_of(dir: &Path) -> serde_json::Value {
    let output = rstat_in(dir).args(["status", "--json"]).assert().success();
    let stdout = &output.get_output().stdout;
    let status: serde_json::Value = serde_json::from_slice(stdout).unwrap_or_else(|error| {
        panic!(
            "stdout is not JSON ({error}): {:?}",
            String::from_utf8_lossy(stdout)
        )
    });
    status["stacks"].clone()
}
