//! The pull requests of the lanes, from the PR cache of GitButler. Decision record 0011
//! gives the rules.

use std::path::Path;

use rusqlite::types::ValueRef;
use rusqlite::{Connection, OpenFlags};

use crate::git::Repo;
use crate::model::{PullRequest, PullRequestState, Stack};

/// The PR cache of GitButler, in the git folder that the worktrees share.
const CACHE: &str = "gitbutler/but.sqlite";

/// The highest `PRAGMA user_version` of the PR cache that `rstat` reads. GitButler sets a
/// higher value when older versions of GitButler must not open the file.
const USER_VERSION: i64 = 0;

/// The format of the rows that `rstat` reads, in the column `struct_version`.
const STRUCT_VERSION: i64 = 4;

/// Gives each lane of `stacks` its pull request from the PR cache. When the read fails,
/// no lane gets one.
pub fn add(repo: &Repo, stacks: &mut [Stack]) {
    if stacks.is_empty() {
        return;
    }
    let Ok(mut rows) = read(&repo.common_dir().join(CACHE)) else {
        return;
    };
    let remotes = remote_repositories(repo);
    rows.retain(|row| is_from_a_remote(row, &remotes));
    for lane in stacks.iter_mut().flat_map(|stack| stack.lanes.iter_mut()) {
        let key = remote_branch_name(repo, &lane.name);
        lane.pr = rows
            .iter()
            .filter(|row| row.source_branch == key)
            .max_by_key(|row| row.pr.number)
            .map(|row| row.pr.clone());
    }
}

/// A row of the table `forge_reviews`.
struct Row {
    source_branch: String,
    /// The pull request comes from a fork, and not from a branch of the repository.
    is_fork: bool,
    /// The URL of the fork, when the row has one.
    fork_url: Option<String>,
    pr: PullRequest,
}

/// The rows of the PR cache at `path`. The open with `immutable=1` writes no file and takes
/// no lock.
fn read(path: &Path) -> rusqlite::Result<Vec<Row>> {
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY
        | OpenFlags::SQLITE_OPEN_URI
        | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let db = Connection::open_with_flags(format!("file:{}?immutable=1", path.display()), flags)?;
    let user_version: i64 = db.pragma_query_value(None, "user_version", |row| row.get(0))?;
    if user_version > USER_VERSION {
        return Ok(Vec::new());
    }
    let mut select = db.prepare(
        "SELECT number, title, html_url, last_sync_at, source_branch, merged_at, closed_at, \
         draft, head_repo_is_fork, repository_https_url, repository_ssh_url \
         FROM forge_reviews WHERE struct_version = ?1",
    )?;
    let rows = select.query_map([STRUCT_VERSION], |row| {
        Ok(Row {
            source_branch: row.get("source_branch")?,
            is_fork: row.get("head_repo_is_fork")?,
            fork_url: fork_url(row)?,
            pr: PullRequest {
                number: row.get("number")?,
                title: row.get("title")?,
                url: row.get("html_url")?,
                state: state(row)?,
                last_sync_at: row.get("last_sync_at")?,
            },
        })
    })?;
    rows.collect()
}

/// The URL of the fork in `row`: the HTTPS URL, else the SSH URL.
fn fork_url(row: &rusqlite::Row) -> rusqlite::Result<Option<String>> {
    Ok(row
        .get::<_, Option<String>>("repository_https_url")?
        .or(row.get("repository_ssh_url")?))
}

/// The state of the pull request in `row`: merged when `merged_at` has a value, else closed
/// when `closed_at` has a value, else draft when `draft` is 1, else open.
fn state(row: &rusqlite::Row) -> rusqlite::Result<PullRequestState> {
    Ok(if has_value(row.get_ref("merged_at")?) {
        PullRequestState::Merged
    } else if has_value(row.get_ref("closed_at")?) {
        PullRequestState::Closed
    } else if row.get("draft")? {
        PullRequestState::Draft
    } else {
        PullRequestState::Open
    })
}

/// Says whether a column holds a value, and not `NULL`.
fn has_value(value: ValueRef) -> bool {
    !matches!(value, ValueRef::Null)
}

/// The owner and the name of the repository of each fetch URL and push URL of the remotes.
fn remote_repositories(repo: &Repo) -> Vec<(String, String)> {
    let mut repositories = Vec::new();
    for remote in repo.remote_names() {
        for key in ["url", "pushurl"] {
            if let Some(url) = repo.config_value(&format!("remote.{remote}.{key}"))
                && let Some(repository) = owner_and_name(&url)
            {
                repositories.push(repository);
            }
        }
    }
    repositories
}

/// Says whether the pull request in `row` comes from a branch of the repository, or from a
/// fork that one of `remotes` names. A fork with no URL matches no remote.
fn is_from_a_remote(row: &Row, remotes: &[(String, String)]) -> bool {
    if !row.is_fork {
        return true;
    }
    row.fork_url
        .as_deref()
        .and_then(owner_and_name)
        .is_some_and(|fork| remotes.contains(&fork))
}

/// The owner and the name of the repository in the URL `url`, in lowercase, such as
/// `("owner", "repo")` for `git@github.com:Owner/Repo.git`. It is `None` for a path with
/// no scheme, such as `/srv/repo.git`.
fn owner_and_name(url: &str) -> Option<(String, String)> {
    let path = match url.split_once("://") {
        Some((_, rest)) => rest.split_once('/')?.1,
        None => url.split_once(':')?.1,
    };
    let path = path.trim_end_matches('/');
    let path = path.strip_suffix(".git").unwrap_or(path);
    let (owner, name) = path.rsplit_once('/')?;
    let owner = owner.rsplit('/').next()?;
    Some((owner.to_lowercase(), name.to_lowercase()))
}

/// The name that the PR cache gives the branch of the lane `lane`: the short name of
/// `branch.<lane>.merge`, else the name of the lane.
fn remote_branch_name(repo: &Repo, lane: &str) -> String {
    match repo.config_value(&format!("branch.{lane}.merge")) {
        Some(merge) => merge
            .strip_prefix("refs/heads/")
            .unwrap_or(&merge)
            .to_string(),
        None => lane.to_string(),
    }
}
