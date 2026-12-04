mod support;

use std::path::Path;

use predicates::prelude::*;

use support::rstat_in;

#[test]
fn prints_its_version() {
    rstat_in(Path::new("."))
        .arg("--version")
        .assert()
        .success()
        .stdout(predicate::str::is_match(r"^rstat \d+\.\d+\.\d+\n$").unwrap());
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
