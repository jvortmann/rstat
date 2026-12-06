//! The pull requests of the lanes, from the PR cache of GitButler. Decision record 0011
//! gives the rules.

use std::path::Path;

use rusqlite::types::ValueRef;
use rusqlite::{Connection, OpenFlags};

use crate::git::Repo;
use crate::model::{PullRequest, PullRequestState, Stack};

/// The PR cache of GitButler, in the git folder that the worktrees share.
const CACHE: &str = "gitbutler/but.sqlite";

/// Gives each lane of `stacks` its pull request from the PR cache. When the read fails,
/// no lane gets one.
pub fn add(repo: &Repo, stacks: &mut [Stack]) {
    if stacks.is_empty() {
        return;
    }
    let Ok(rows) = read(&repo.common_dir().join(CACHE)) else {
        return;
    };
    for lane in stacks.iter_mut().flat_map(|stack| stack.lanes.iter_mut()) {
        lane.pr = rows
            .iter()
            .find(|row| row.source_branch == lane.name)
            .map(|row| row.pr.clone());
    }
}

/// A row of the table `forge_reviews`.
struct Row {
    source_branch: String,
    pr: PullRequest,
}

/// The rows of the PR cache at `path`. The open with `immutable=1` writes no file and takes
/// no lock.
fn read(path: &Path) -> rusqlite::Result<Vec<Row>> {
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY
        | OpenFlags::SQLITE_OPEN_URI
        | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let db = Connection::open_with_flags(format!("file:{}?immutable=1", path.display()), flags)?;
    let mut select = db.prepare(
        "SELECT number, title, html_url, last_sync_at, source_branch, merged_at, closed_at, \
         draft FROM forge_reviews",
    )?;
    let rows = select.query_map([], |row| {
        Ok(Row {
            source_branch: row.get(4)?,
            pr: PullRequest {
                number: row.get(0)?,
                title: row.get(1)?,
                url: row.get(2)?,
                state: state(row)?,
                last_sync_at: row.get(3)?,
            },
        })
    })?;
    rows.collect()
}

/// The state of the pull request in `row`: merged when `merged_at` has a value, else closed
/// when `closed_at` has a value, else draft when `draft` is 1, else open.
fn state(row: &rusqlite::Row) -> rusqlite::Result<PullRequestState> {
    Ok(if has_value(row.get_ref(5)?) {
        PullRequestState::Merged
    } else if has_value(row.get_ref(6)?) {
        PullRequestState::Closed
    } else if row.get(7)? {
        PullRequestState::Draft
    } else {
        PullRequestState::Open
    })
}

/// Says whether a column holds a value, and not `NULL`.
fn has_value(value: ValueRef) -> bool {
    !matches!(value, ValueRef::Null)
}
