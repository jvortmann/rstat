#[allow(dead_code)]
mod support;

use rstat::Detail;
use support::{CONFLICT_TRAILER, Repo, commit_files};

#[test]
fn a_summary_of_a_workspace_counts_the_commits_of_each_lane_and_lists_none() {
    let repo = Repo::init("main")
        .commit("README")
        .lane("lane-a", "a1.txt")
        .commit("a2.txt")
        .gitbutler_project("refs/heads/main")
        .gitbutler_workspace("gitbutler/workspace", &["lane-a"]);

    let status = rstat::status(repo.path(), Detail::Summary)
        .unwrap()
        .expect("a workspace has a status");
    let lanes: Vec<_> = status
        .stacks
        .expect("a workspace with a target has stacks")
        .into_iter()
        .flat_map(|stack| stack.lanes)
        .map(|lane| {
            (
                lane.name,
                lane.count,
                lane.unpushed,
                lane.conflicted,
                lane.commits.map(|commits| commits.len()),
            )
        })
        .collect();

    assert_eq!(lanes, [("lane-a".to_string(), 2, 2, None, None)]);
}

#[test]
fn in_full_a_lane_has_a_conflict_only_with_a_commit_that_counts_as_conflicted() {
    let repo = Repo::init("main").commit("README").lane("lane-a", "a.txt");
    commit_files(
        &repo,
        &[".conflict-side-0/a.txt"],
        &[],
        &["[conflict] a", CONFLICT_TRAILER],
    );
    repo.git(&["switch", "--quiet", "main"]);
    let repo = repo.lane("lane-b", "b.txt");
    commit_files(
        &repo,
        &["f.txt"],
        &[],
        &["[conflict] trailer only", CONFLICT_TRAILER],
    );
    let repo = repo
        .gitbutler_project("refs/heads/main")
        .gitbutler_workspace("gitbutler/workspace", &["lane-a", "lane-b"]);

    let status = rstat::status(repo.path(), Detail::Full)
        .unwrap()
        .expect("a workspace has a status");
    let lanes: Vec<_> = status
        .stacks
        .expect("a workspace with a target has stacks")
        .into_iter()
        .flat_map(|stack| stack.lanes)
        .map(|lane| (lane.name, lane.conflicted, lane.has_conflict))
        .collect();

    assert_eq!(
        lanes,
        [
            ("lane-a".to_string(), Some(1), true),
            ("lane-b".to_string(), Some(0), false)
        ]
    );
}
