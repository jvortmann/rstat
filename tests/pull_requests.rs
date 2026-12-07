#[allow(dead_code)]
mod support;

use std::collections::BTreeMap;
use std::path::Path;

use rusqlite::Connection;
use serde_json::json;
use support::{
    CONFLICT_TRAILER, Repo, commit_files, each_lane, failing_stub, json_of, lanes_with, rstat_in,
};

#[test]
fn a_lane_with_a_pull_request_in_the_cache_of_gitbutler_reports_it() {
    let repo = two_lanes();
    cache(&repo, 0, &[Row::open(31, "lane-a")]);

    assert_eq!(
        each_lane(&stacks_of(&repo), |lane| json!([
            lane["name"],
            lane.get("pr").unwrap_or(&json!("absent"))
        ])),
        json!([
            [[
                "lane-a",
                {
                    "number": 31,
                    "title": "Title of 31",
                    "url": "https://github.com/owner/repo/pull/31",
                    "state": "open",
                    "last_sync_at": "2026-12-06 10:35:56.368498"
                }
            ]],
            [["lane-b", "absent"]]
        ])
    );
}

#[test]
fn a_pull_request_is_merged_else_closed_else_draft_else_open() {
    let repo = lanes(&["lane-a", "lane-b", "lane-c", "lane-d"]);
    cache(
        &repo,
        0,
        &[
            Row::open(1, "lane-a").merged().closed(),
            Row::open(2, "lane-b").closed().draft(),
            Row::open(3, "lane-c").draft(),
            Row::open(4, "lane-d"),
        ],
    );

    assert_eq!(
        each_lane(&stacks_of(&repo), |lane| json!([
            lane["name"],
            lane["pr"]["state"]
        ])),
        json!([
            [["lane-a", "merged"]],
            [["lane-b", "closed"]],
            [["lane-c", "draft"]],
            [["lane-d", "open"]]
        ])
    );
}

#[test]
fn a_lane_gets_the_pull_request_of_the_remote_branch_that_it_merges_else_of_its_name() {
    let repo = two_lanes();
    repo.git(&["config", "branch.lane-a.remote", "origin"]);
    repo.git(&["config", "branch.lane-a.merge", "refs/heads/pushed-a"]);
    cache(
        &repo,
        0,
        &[
            Row::open(31, "pushed-a"),
            Row::open(32, "lane-a"),
            Row::open(33, "lane-b"),
        ],
    );

    assert_eq!(
        each_lane(&stacks_of(&repo), |lane| json!([
            lane["name"],
            lane["pr"]["number"]
        ])),
        json!([[["lane-a", 31]], [["lane-b", 33]]])
    );
}

#[test]
fn of_two_pull_requests_of_one_branch_the_one_with_the_higher_number_wins() {
    let repo = two_lanes();
    cache(
        &repo,
        0,
        &[
            Row::open(41, "lane-a"),
            Row::open(40, "lane-a").closed(),
            Row::open(42, "lane-b").closed(),
            Row::open(43, "lane-b"),
        ],
    );

    assert_eq!(
        each_lane(&stacks_of(&repo), |lane| json!([
            lane["name"],
            lane["pr"]["number"]
        ])),
        json!([[["lane-a", 41]], [["lane-b", 43]]])
    );
}

#[test]
fn a_pull_request_from_a_fork_needs_a_remote_with_the_owner_and_the_name_of_the_fork() {
    let repo = lanes(&["lane-a", "lane-b", "lane-c", "lane-d", "lane-e"]);
    repo.git(&["remote", "add", "origin", "git@github.com:Me/Repo.git"]);
    repo.git(&[
        "remote",
        "add",
        "upstream",
        "https://github.com/owner/repo.git",
    ]);
    repo.git(&["remote", "add", "mirror", "/nonexistent"]);
    repo.git(&[
        "config",
        "remote.mirror.pushurl",
        "ssh://git@example.com:22/pusher/repo",
    ]);
    cache(
        &repo,
        0,
        &[
            Row::open(31, "lane-a").of_fork(Some("https://github.com/me/repo.git"), None),
            Row::open(32, "lane-b").of_fork(Some("https://github.com/someone/repo"), None),
            Row::open(33, "lane-c").of_fork(None, Some("git@github.com:me/repo.git")),
            Row::open(34, "lane-d").of_fork(Some("https://github.com/pusher/repo"), None),
            Row::open(35, "lane-e").of_fork(None, None),
        ],
    );

    assert_eq!(
        each_lane(&stacks_of(&repo), |lane| json!([
            lane["name"],
            lane["pr"]["number"]
        ])),
        json!([
            [["lane-a", 31]],
            [["lane-b", null]],
            [["lane-c", 33]],
            [["lane-d", 34]],
            [["lane-e", null]]
        ])
    );
}

#[test]
fn the_prompt_line_counts_the_lanes_with_an_open_or_a_draft_pull_request() {
    let repo = lanes(&["lane-a", "lane-b", "lane-c", "lane-d"]);
    cache(
        &repo,
        0,
        &[
            Row::open(1, "lane-a"),
            Row::open(2, "lane-b").draft(),
            Row::open(3, "lane-c").merged(),
            Row::open(4, "lane-d").closed(),
        ],
    );

    rstat_in(repo.path())
        .args(["--shell", "ansi"])
        .assert()
        .success()
        .stdout(concat!(
            "\x1b(B\x1b[m[\x1b(B\x1b[m",
            "\x1b[34m⧓\x1b(B\x1b[m ",
            "\x1b(B\x1b[m\x1b[1m◎\x1b(B\x1b[m ",
            "\x1b(B\x1b[m\x1b[1mmain\x1b(B\x1b[m",
            "\x1b(B\x1b[m]\x1b(B\x1b[m",
            "\x1b(B\x1b[m[\x1b(B\x1b[m",
            "\x1b[34m⧉4\x1b(B\x1b[m ",
            "\x1b[34m⑂4\x1b(B\x1b[m ",
            "\x1b[32m#2\x1b(B\x1b[m ",
            "\x1b[36m↑4\x1b(B\x1b[m",
            "\x1b(B\x1b[m]\x1b(B\x1b[m\n",
        ));
}

#[test]
fn the_prompt_line_without_color_counts_the_pull_requests_with_no_color_code() {
    let repo = two_lanes();
    cache(&repo, 0, &[Row::open(31, "lane-a")]);

    rstat_in(repo.path())
        .arg("--no-color")
        .assert()
        .success()
        .stdout("[⧓ ◎ main][⧉2 ⑂2 #1 ↑2]\n");
}

#[test]
fn the_prompt_line_shows_the_conflicted_lanes_after_the_pull_requests() {
    let repo = Repo::init("main").commit("README").lane("lane-a", "a.txt");
    repo.git(&["switch", "--quiet", "main"]);
    let repo = repo.lane("lane-b", "b.txt");
    commit_files(
        &repo,
        &[".conflict-side-0/b.txt"],
        &[],
        &["[conflict] b", CONFLICT_TRAILER],
    );
    let repo = repo
        .gitbutler_project("refs/heads/main")
        .gitbutler_workspace("gitbutler/workspace", &["lane-a", "lane-b"]);
    cache(&repo, 0, &[Row::open(31, "lane-a")]);

    rstat_in(repo.path())
        .arg("--no-color")
        .assert()
        .success()
        .stdout("[⧓ ◎ main][⧉2 ⑂2 #1 Ϟ1 ↑3]\n");
}

#[test]
fn the_nerd_font_setting_shows_nerd_font_icons_for_the_stacks_the_lanes_and_the_pull_requests() {
    let repo = two_lanes();
    cache(&repo, 0, &[Row::open(31, "lane-a")]);
    repo.git(&["config", "rstat.nerdfont", "true"]);

    rstat_in(repo.path())
        .arg("--no-color")
        .assert()
        .success()
        .stdout("[⧓ ◎ main][\u{ebd2} 2 \u{f418} 2 \u{f407} 1 ↑2]\n");
}

#[test]
fn a_cache_that_older_versions_of_gitbutler_must_not_open_gives_no_pull_request() {
    let repo = two_lanes();
    cache(&repo, 1, &[Row::open(31, "lane-a")]);

    assert_eq!(
        lanes_with(&stacks_of(&repo), &["name", "pr"]),
        json!([[["lane-a", null]], [["lane-b", null]]])
    );
}

#[test]
fn a_row_of_another_struct_version_gives_no_pull_request() {
    let repo = two_lanes();
    cache(
        &repo,
        0,
        &[
            Row::open(31, "lane-a").struct_version(3),
            Row::open(32, "lane-b").struct_version(5),
        ],
    );

    assert_eq!(
        lanes_with(&stacks_of(&repo), &["name", "pr"]),
        json!([[["lane-a", null]], [["lane-b", null]]])
    );
}

#[test]
fn a_missing_or_broken_cache_gives_no_pull_request_and_no_error() {
    let cases: [(&str, MakeCache); 3] = [
        ("no cache", |_| {}),
        ("no SQLite file", |repo| {
            std::fs::write(cache_folder(repo).join("but.sqlite"), "no database").unwrap();
        }),
        ("no table", |repo| {
            open_cache(repo)
                .execute_batch("CREATE TABLE other (x);")
                .unwrap();
        }),
    ];
    for (case, make_cache) in cases {
        let repo = two_lanes();
        make_cache(&repo);

        assert_eq!(
            lanes_with(&stacks_of(&repo), &["name", "pr"]),
            json!([[["lane-a", null]], [["lane-b", null]]]),
            "{case}"
        );
    }
}

/// A function that makes the PR cache of a repository.
type MakeCache = fn(&Repo);

/// A row of the table `forge_reviews`.
struct Row {
    number: i64,
    source_branch: &'static str,
    draft: bool,
    merged_at: Option<&'static str>,
    closed_at: Option<&'static str>,
    struct_version: i64,
    head_repo_is_fork: bool,
    repository_https_url: Option<&'static str>,
    repository_ssh_url: Option<&'static str>,
}

impl Row {
    /// An open PR from a branch of the repository, not from a fork.
    fn open(number: i64, source_branch: &'static str) -> Row {
        Row {
            number,
            source_branch,
            draft: false,
            merged_at: None,
            closed_at: None,
            struct_version: 4,
            head_repo_is_fork: false,
            repository_https_url: None,
            repository_ssh_url: None,
        }
    }

    /// A PR from a fork, with the HTTPS URL and the SSH URL of the fork.
    fn of_fork(self, https_url: Option<&'static str>, ssh_url: Option<&'static str>) -> Row {
        Row {
            head_repo_is_fork: true,
            repository_https_url: https_url,
            repository_ssh_url: ssh_url,
            ..self
        }
    }

    fn struct_version(self, struct_version: i64) -> Row {
        Row {
            struct_version,
            ..self
        }
    }

    fn draft(self) -> Row {
        Row {
            draft: true,
            ..self
        }
    }

    fn merged(self) -> Row {
        Row {
            merged_at: Some("2026-12-05 09:00:00"),
            ..self
        }
    }

    fn closed(self) -> Row {
        Row {
            closed_at: Some("2026-12-05 09:00:00"),
            ..self
        }
    }
}

/// Writes the PR cache of GitButler 0.23.5, `.git/gitbutler/but.sqlite`, with `rows`
/// and the forward-compatibility number `user_version`.
fn cache(repo: &Repo, user_version: i64, rows: &[Row]) {
    let db = open_cache(repo);
    db.execute_batch(SCHEMA).unwrap();
    for row in rows {
        db.execute(
            "INSERT INTO forge_reviews (html_url, number, title, labels, draft, source_branch, \
             target_branch, sha, reviewers, unit_symbol, last_sync_at, struct_version, \
             merged_at, closed_at, head_repo_is_fork, repository_https_url, repository_ssh_url) \
             VALUES (?1, ?2, ?3, '[]', ?4, ?5, 'main', 'abc', '[]', '#', ?6, ?7, ?8, ?9, ?10, \
             ?11, ?12)",
            rusqlite::params![
                format!("https://github.com/owner/repo/pull/{}", row.number),
                row.number,
                format!("Title of {}", row.number),
                row.draft,
                row.source_branch,
                LAST_SYNC_AT,
                row.struct_version,
                row.merged_at,
                row.closed_at,
                row.head_repo_is_fork,
                row.repository_https_url,
                row.repository_ssh_url,
            ],
        )
        .unwrap();
    }
    db.pragma_update(None, "user_version", user_version)
        .unwrap();
}

/// Opens the file `.git/gitbutler/but.sqlite` of `repo` to write it, in WAL mode, as
/// GitButler keeps it.
fn open_cache(repo: &Repo) -> Connection {
    let db = Connection::open(cache_folder(repo).join("but.sqlite")).unwrap();
    db.pragma_update(None, "journal_mode", "WAL").unwrap();
    db
}

/// The folder `.git/gitbutler` of `repo`, which this makes when it does not exist.
fn cache_folder(repo: &Repo) -> std::path::PathBuf {
    let folder = repo.path().join(".git/gitbutler");
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

/// The time of the last sync in each row of the fixture.
const LAST_SYNC_AT: &str = "2026-12-06 10:35:56.368498";

/// The table `forge_reviews` of GitButler 0.23.5, as `sqlite_master` holds it.
const SCHEMA: &str = "CREATE TABLE `forge_reviews`(
	`html_url` TEXT NOT NULL,
	`number` BIGINT NOT NULL PRIMARY KEY,
	`title` TEXT NOT NULL,
	`body` TEXT,
	`author` TEXT,
	`labels` TEXT NOT NULL,
	`draft` BOOL NOT NULL,
	`source_branch` TEXT NOT NULL,
	`target_branch` TEXT NOT NULL,
	`sha` TEXT NOT NULL,
	`created_at` TIMESTAMP,
	`modified_at` TIMESTAMP,
	`merged_at` TIMESTAMP,
	`closed_at` TIMESTAMP,
	`repository_ssh_url` TEXT,
	`repository_https_url` TEXT,
	`repo_owner` TEXT,
	`reviewers` TEXT NOT NULL,
	`unit_symbol` TEXT NOT NULL,
	`last_sync_at` TIMESTAMP NOT NULL,
	`struct_version` INTEGER NOT NULL
, `head_repo_is_fork` BOOL NOT NULL DEFAULT FALSE, `integration_commit_shas` TEXT NOT NULL DEFAULT '[]', `auto_merge_enabled` BOOL NOT NULL DEFAULT FALSE);";

/// A workspace with the target `main` and two stacks, each with one lane: `lane-a` and
/// `lane-b`.
fn two_lanes() -> Repo {
    lanes(&["lane-a", "lane-b"])
}

/// A workspace with the target `main` and one stack for each of `names`, each with one
/// lane of that name.
fn lanes(names: &[&str]) -> Repo {
    let mut repo = Repo::init("main").commit("README");
    for name in names {
        repo.git(&["switch", "--quiet", "main"]);
        repo = repo.lane(name, &format!("{name}.txt"));
    }
    repo.gitbutler_project("refs/heads/main")
        .gitbutler_workspace("gitbutler/workspace", names)
}

/// Runs `rstat status --json` in `repo` with a failing `but` first on `PATH`, and returns
/// the field `stacks`. It checks that `rstat` ran no `but` and left each file of
/// `.git/gitbutler` as it was, byte for byte, with no new file.
fn stacks_of(repo: &Repo) -> serde_json::Value {
    let folder = repo.path().join(".git/gitbutler");
    let before = files_in(&folder);
    let stubs = tempfile::tempdir().unwrap();
    let calls = failing_stub(stubs.path(), "but");
    let path = format!(
        "{}:{}",
        stubs.path().display(),
        std::env::var("PATH").unwrap()
    );

    let status = json_of(
        rstat_in(repo.path())
            .args(["status", "--json"])
            .env("PATH", path),
    );

    let after = files_in(&folder);
    assert_eq!(
        after.keys().collect::<Vec<_>>(),
        before.keys().collect::<Vec<_>>(),
        "rstat changed the files of .git/gitbutler"
    );
    assert!(after == before, "rstat changed a file of .git/gitbutler");
    assert!(!calls.exists(), "rstat ran but");
    status["stacks"].clone()
}

/// The name and the bytes of each file in `folder`. It is empty when `folder` does not exist.
fn files_in(folder: &Path) -> BTreeMap<String, Vec<u8>> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return BTreeMap::new();
    };
    entries
        .map(|entry| {
            let entry = entry.unwrap();
            let name = entry.file_name().to_string_lossy().into_owned();
            (name, std::fs::read(entry.path()).unwrap())
        })
        .collect()
}
