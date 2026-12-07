#[allow(dead_code)]
mod support;

use rstat::Detail;
use support::Repo;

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
