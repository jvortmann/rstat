#[allow(dead_code)]
mod support;

use std::path::Path;

use serde_json::json;
use support::{Repo, rstat_in};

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

/// The lanes of each stack in `stacks`, each lane as the list of its values for `fields`.
fn lanes_with(stacks: &serde_json::Value, fields: &[&str]) -> serde_json::Value {
    each_lane(stacks, |lane| values_of(lane, fields))
}

/// The stacks of `stacks`, with `of_lane` of each lane in place of the lane.
fn each_lane(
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
fn values_of(value: &serde_json::Value, fields: &[&str]) -> serde_json::Value {
    fields.iter().map(|field| value[field].clone()).collect()
}

/// The items of the list `value`. It panics with `name` when `value` is no list.
fn list<'a>(value: &'a serde_json::Value, name: &str) -> &'a Vec<serde_json::Value> {
    value
        .as_array()
        .unwrap_or_else(|| panic!("{name} is no list: {value}"))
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
