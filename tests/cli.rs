#[allow(dead_code)]
mod support;

use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use predicates::prelude::*;
use serde_json::json;

use support::{
    GlobalConfig, Repo, config_in_env, failing_stub, json_of, rstat_in, rstat_with_global_config,
    zsh_in, zsh_in_terminal,
};

#[test]
fn prints_its_version() {
    rstat_in(Path::new("."))
        .arg("--version")
        .assert()
        .success()
        .stdout(predicate::str::is_match(r"^rstat \d+\.\d+\.\d+\n$").unwrap());
}

#[test]
fn a_clean_repository_reports_its_kind_its_branch_and_no_change() {
    let repo = Repo::init("main").commit("README");

    assert_eq!(
        status_json(repo.path()),
        json!({
            "version": 1,
            "vcs": "git",
            "workspace": "plain",
            "branch": "main",
            "changes": {
                "conflict": false,
                "deleted": false,
                "untracked": false,
                "changed": false,
                "staged": false
            }
        })
    );
}

#[test]
fn a_gitbutler_workspace_reports_the_gitbutler_workspace() {
    let repo = with_a_lane()
        .gitbutler_project("refs/heads/main")
        .gitbutler_workspace("gitbutler/workspace", &["lane-a"]);

    assert_eq!(status_json(repo.path())["workspace"], "gitbutler");
}

#[test]
fn a_workspace_branch_without_the_config_key_reports_the_gitbutler_workspace() {
    for branch in ["gitbutler/workspace", "gitbutler/integration"] {
        let repo = with_a_lane().gitbutler_workspace(branch, &["lane-a"]);

        assert_eq!(
            status_json(repo.path())["workspace"],
            "gitbutler",
            "{branch}"
        );
    }
}

#[test]
fn a_gitbutler_project_reports_the_gitbutler_workspace_with_head_on_any_branch() {
    // The target, the branch of HEAD, and the case.
    let cases = [
        ("refs/heads/main", "lane-a", "single-branch mode"),
        ("refs/heads/main", "main", "HEAD on the target, no lane"),
        (
            "refs/remotes/origin/main",
            "main",
            "a target from an older GitButler",
        ),
    ];
    for (target, head, case) in cases {
        let repo = with_a_lane().gitbutler_project(target);
        repo.git(&["switch", "--quiet", head]);

        let status = status_json(repo.path());

        assert_eq!(
            (&status["workspace"], &status["branch"]),
            (&json!("gitbutler"), &json!(head)),
            "{case}"
        );
    }
}

#[test]
fn a_gitbutler_project_with_a_detached_head_reports_the_gitbutler_workspace() {
    let repo = with_a_lane().gitbutler_project("refs/heads/main");
    repo.git(&["switch", "--quiet", "--detach", "main"]);

    let status = status_json(repo.path());

    assert_eq!(
        (&status["workspace"], status["detached"].is_object()),
        (&json!("gitbutler"), true)
    );
}

#[test]
fn a_target_key_outside_the_repository_config_makes_no_gitbutler_project() {
    let (key, target) = ("gitbutler.project.targetRef", "refs/heads/main");
    let repo = with_a_lane();
    let global = GlobalConfig::with(&[(key, target)]);
    let in_global = rstat_with_global_config(repo.path(), &global);
    let mut in_env = rstat_in(repo.path());
    config_in_env(&mut in_env, key, target);

    for (mut rstat, place) in [(in_global, "global config"), (in_env, "environment")] {
        let status = json_of(rstat.args(["status", "--json"]));

        assert_eq!(status["workspace"], "plain", "{place}");
    }
}

#[test]
fn the_vcs_setting_git_reads_a_gitbutler_workspace_as_plain_git() {
    let repo = a_gitbutler_workspace();
    repo.git(&["config", "rstat.vcs", "git"]);

    assert_eq!(status_json(repo.path())["workspace"], "plain");
}

#[test]
fn the_vcs_setting_in_the_repository_wins_over_the_global_one() {
    // The value in the repository, and the workspace that rstat reports.
    let cases = [(None, "plain"), (Some("auto"), "gitbutler")];
    let global = GlobalConfig::with(&[("rstat.vcs", "git")]);
    for (local, workspace) in cases {
        let repo = a_gitbutler_workspace();
        if let Some(local) = local {
            repo.git(&["config", "rstat.vcs", local]);
        }

        let status =
            json_of(rstat_with_global_config(repo.path(), &global).args(["status", "--json"]));

        assert_eq!(status["workspace"], workspace, "repository value {local:?}");
    }
}

#[test]
fn the_vcs_setting_in_the_environment_wins_over_the_repository_one() {
    let repo = a_gitbutler_workspace();
    repo.git(&["config", "rstat.vcs", "auto"]);
    let mut rstat = rstat_in(repo.path());
    config_in_env(&mut rstat, "rstat.vcs", "git");

    let status = json_of(rstat.args(["status", "--json"]));

    assert_eq!(status["workspace"], "plain");
}

#[test]
fn the_vcs_setting_gitbutler_falls_back_to_plain_git_with_a_note_where_it_does_not_apply() {
    let note = "rstat.vcs is gitbutler, but the gitbutler adapter does not apply to this \
                repository. rstat uses auto.";
    // The repository, the workspace and the notes that rstat reports.
    let cases = [
        (with_a_lane(), "plain", json!([note])),
        (a_gitbutler_workspace(), "gitbutler", json!(null)),
    ];
    for (repo, workspace, notes) in cases {
        repo.git(&["config", "rstat.vcs", "gitbutler"]);

        let status = status_json(repo.path());

        assert_eq!(
            (&status["workspace"], &status["notes"]),
            (&json!(workspace), &notes)
        );
    }
}

#[test]
fn an_unknown_vcs_setting_works_as_auto_with_a_note() {
    let note = "rstat.vcs has the unknown value \"GitButler\". rstat uses auto. The values are \
                auto, gitbutler and git.";
    // The value of the setting, and the notes that rstat reports.
    let cases = [("auto", json!(null)), ("GitButler", json!([note]))];
    for (value, notes) in cases {
        let repo = a_gitbutler_workspace();
        repo.git(&["config", "rstat.vcs", value]);

        let status = status_json(repo.path());

        assert_eq!(
            (&status["workspace"], &status["notes"]),
            (&json!("gitbutler"), &notes),
            "{value}"
        );
    }
}

#[test]
fn the_nerd_font_setting_takes_the_boolean_forms_of_git() {
    // The value of the setting, and the prompt line.
    let cases = [
        ("true", NERD_FONT_LINE),
        ("yes", NERD_FONT_LINE),
        ("On", NERD_FONT_LINE),
        ("1", NERD_FONT_LINE),
        ("2", NERD_FONT_LINE),
        ("false", DEFAULT_LINE),
        ("no", DEFAULT_LINE),
        ("off", DEFAULT_LINE),
        ("0", DEFAULT_LINE),
        ("", DEFAULT_LINE),
    ];
    for (value, line) in cases {
        let repo = a_gitbutler_workspace();
        repo.git(&["config", "rstat.nerdfont", value]);

        assert_eq!(prompt_line(&mut rstat_in(repo.path())), line, "{value:?}");
    }
    // `git config` cannot write a key with no `=`, so the test adds it to the file.
    let repo = a_gitbutler_workspace();
    let mut config = std::fs::OpenOptions::new()
        .append(true)
        .open(repo.path().join(".git/config"))
        .unwrap();
    std::io::Write::write_all(&mut config, b"[rstat]\n\tnerdfont\n").unwrap();

    assert_eq!(
        prompt_line(&mut rstat_in(repo.path())),
        NERD_FONT_LINE,
        "a key with no ="
    );
}

#[test]
fn a_nerd_font_setting_that_is_not_a_boolean_works_as_false_with_a_note() {
    let note = "rstat.nerdfont has the value \"maybe\", which is not a boolean. rstat uses false.";
    let repo = a_gitbutler_workspace();
    repo.git(&["config", "rstat.nerdfont", "maybe"]);

    assert_eq!(
        (
            prompt_line(&mut rstat_in(repo.path())),
            &status_json(repo.path())["notes"]
        ),
        (DEFAULT_LINE.to_string(), &json!([note]))
    );
}

#[test]
fn rstat_starts_no_but_process_in_a_gitbutler_workspace() {
    let repo = with_a_lane()
        .gitbutler_project("refs/heads/main")
        .gitbutler_workspace("gitbutler/workspace", &["lane-a"]);
    let stubs = tempfile::tempdir().unwrap();
    let calls = failing_stub(stubs.path(), "but");
    let path = format!(
        "{}:{}",
        stubs.path().display(),
        std::env::var("PATH").unwrap()
    );

    for args in [&[][..], &["status", "--json"][..]] {
        rstat_in(repo.path())
            .args(args)
            .env("PATH", &path)
            .assert()
            .success();
    }

    let calls = std::fs::read_to_string(calls).unwrap_or_default();
    assert_eq!(calls, "", "rstat ran but");
}

#[test]
fn a_subfolder_reports_the_repository_that_holds_it() {
    let repo = Repo::init("topic").commit("README");
    let subfolder = repo.path().join("docs/notes");
    std::fs::create_dir_all(&subfolder).unwrap();

    assert_eq!(status_json(&subfolder)["branch"], "topic");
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

#[test]
fn an_untracked_file_sets_the_untracked_flag() {
    let repo = started();
    repo.write("new.txt", "new\n");

    assert_eq!(status_json(repo.path())["changes"], changes(&["untracked"]));
}

#[test]
fn an_untracked_folder_of_many_files_sets_the_untracked_flag() {
    let repo = started();
    for part in 0..20 {
        let folder = repo.path().join(format!("build/part{part}"));
        std::fs::create_dir_all(&folder).unwrap();
        for file in 0..50 {
            std::fs::write(folder.join(format!("{file}.o")), "").unwrap();
        }
    }

    assert_eq!(status_json(repo.path())["changes"], changes(&["untracked"]));
}

/// Each level of the untracked folder holds a file and the next folder. The last folder
/// holds a `.gitignore` that nobody can read, and gix fails on it. A walk that reads every
/// file of the folder always gets there. A walk that stops at the first untracked file
/// can skip it. It gets there only when all 20 levels list their folder first.
#[test]
fn the_first_untracked_file_ends_the_walk() {
    let repo = started();
    let mut folder = repo.path().join("untracked");
    for level in 0..20 {
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join(format!("file{level}.txt")), "").unwrap();
        folder.push(format!("folder{level}"));
    }
    std::fs::create_dir_all(&folder).unwrap();
    let unreadable = folder.join(".gitignore");
    std::fs::write(&unreadable, "*.log\n").unwrap();
    std::fs::set_permissions(&unreadable, std::fs::Permissions::from_mode(0o000)).unwrap();
    assert!(
        std::fs::read(&unreadable).is_err(),
        "the user can read a file of mode 000, so this test proves nothing"
    );

    assert_eq!(status_json(repo.path())["changes"], changes(&["untracked"]));
}

#[test]
fn an_ignored_folder_sets_no_flag() {
    let repo = started();
    repo.write(".git/info/exclude", "build/\n");
    std::fs::create_dir_all(repo.path().join("build")).unwrap();
    repo.write("build/out.o", "");

    assert_eq!(status_json(repo.path())["changes"], changes(&[]));
}

#[test]
fn show_untracked_files_set_to_no_clears_the_untracked_flag() {
    let repo = started();
    repo.git(&["config", "status.showUntrackedFiles", "no"]);
    repo.write("new.txt", "new\n");

    assert_eq!(status_json(repo.path())["changes"], changes(&[]));
}

#[test]
fn show_untracked_files_with_a_value_that_is_not_valid_keeps_the_untracked_flag() {
    let repo = started();
    repo.git(&["config", "status.showUntrackedFiles", "maybe"]);
    repo.write("new.txt", "new\n");

    assert_eq!(status_json(repo.path())["changes"], changes(&["untracked"]));
}

#[test]
fn a_changed_file_sets_the_changed_flag() {
    let repo = started();
    repo.write("kept.txt", "changed\n");

    assert_eq!(status_json(repo.path())["changes"], changes(&["changed"]));
}

#[test]
fn a_deleted_file_sets_the_deleted_flag() {
    let repo = started();
    repo.remove("gone.txt");

    assert_eq!(status_json(repo.path())["changes"], changes(&["deleted"]));
}

#[test]
fn a_submodule_with_a_new_commit_sets_the_changed_flag() {
    let inner = Repo::init("main").commit("inner.txt");
    let repo = started();
    let url = inner.path().to_str().unwrap();
    repo.git(&[
        "-c",
        "protocol.file.allow=always",
        "submodule",
        "--quiet",
        "add",
        url,
        "inner",
    ]);
    repo.git(&["commit", "--quiet", "--message", "Inner"]);
    let submodule = repo.path().join("inner");
    let submodule = submodule.to_str().unwrap();
    repo.git(&[
        "-C",
        submodule,
        "commit",
        "--quiet",
        "--allow-empty",
        "--message",
        "New",
    ]);

    assert_eq!(status_json(repo.path())["changes"], changes(&["changed"]));
}

#[test]
fn a_file_that_became_a_symlink_sets_the_changed_flag() {
    let repo = started();
    repo.remove("kept.txt");
    std::os::unix::fs::symlink("gone.txt", repo.path().join("kept.txt")).unwrap();

    assert_eq!(status_json(repo.path())["changes"], changes(&["changed"]));
}

#[test]
fn a_staged_change_sets_the_staged_flag() {
    let repo = started();
    repo.write("kept.txt", "changed\n");
    repo.git(&["add", "kept.txt"]);

    assert_eq!(status_json(repo.path())["changes"], changes(&["staged"]));
}

#[test]
fn a_conflict_where_both_sides_changed_the_file_sets_the_conflict_flag() {
    let repo = started();
    conflict_after(
        &repo,
        |side| side.write("kept.txt", "side\n"),
        |main| main.write("kept.txt", "main\n"),
    );

    assert_eq!(status_json(repo.path())["changes"], changes(&["conflict"]));
}

#[test]
fn a_conflict_where_the_other_side_deleted_the_file_sets_the_deleted_flag() {
    let repo = started();
    conflict_after(
        &repo,
        |side| side.remove("kept.txt"),
        |main| main.write("kept.txt", "main\n"),
    );

    assert_eq!(status_json(repo.path())["changes"], changes(&["deleted"]));
}

#[test]
fn a_conflict_where_both_sides_added_the_file_sets_the_staged_flag() {
    let repo = started();
    conflict_after(
        &repo,
        |side| side.write("new.txt", "side\n"),
        |main| main.write("new.txt", "main\n"),
    );

    assert_eq!(status_json(repo.path())["changes"], changes(&["staged"]));
}

#[test]
fn commits_ahead_of_the_upstream_show_in_the_upstream_counts() {
    let repo = started().track_upstream();
    repo.git(&["commit", "--quiet", "--allow-empty", "--message", "Ahead"]);

    assert_eq!(
        status_json(repo.path())["upstream"],
        json!({ "ahead": 1, "behind": 0 })
    );
}

#[test]
fn commits_behind_the_upstream_show_in_the_upstream_counts() {
    let repo = started().track_upstream();
    repo.push_from_another_clone();

    assert_eq!(
        status_json(repo.path())["upstream"],
        json!({ "ahead": 0, "behind": 1 })
    );
}

#[test]
fn a_detached_head_shows_the_commit_it_is_at() {
    let repo = started();
    repo.git(&["switch", "--quiet", "--detach", "HEAD~1"]);
    let commit = repo.git_output(&["rev-parse", "--short", "HEAD"]);

    assert_eq!(head_of(&repo), json!({ "detached": { "at": commit } }));
}

#[test]
fn a_detached_head_at_a_tag_shows_the_tag() {
    let repo = started();
    repo.git(&["tag", "v1"]);
    repo.git(&["commit", "--quiet", "--allow-empty", "--message", "Next"]);
    repo.git(&["switch", "--quiet", "--detach", "v1"]);

    assert_eq!(head_of(&repo), json!({ "detached": { "at": "v1" } }));
}

#[test]
fn a_detach_without_a_target_shows_the_commit() {
    let repo = started();
    repo.git(&["switch", "--quiet", "--detach"]);
    let commit = repo.git_output(&["rev-parse", "--short", "HEAD"]);

    assert_eq!(head_of(&repo), json!({ "detached": { "at": commit } }));
}

#[test]
fn a_detached_head_at_a_remote_branch_shows_the_remote_branch() {
    let repo = started().track_upstream();
    repo.git(&["switch", "--quiet", "--detach", "origin/main"]);

    assert_eq!(
        head_of(&repo),
        json!({ "detached": { "at": "origin/main" } })
    );
}

#[test]
fn a_detached_head_at_a_branch_shows_the_full_ref_as_git_does() {
    let repo = started();
    repo.git(&["branch", "side"]);
    repo.git(&["switch", "--quiet", "--detach", "side"]);

    assert_eq!(
        head_of(&repo),
        json!({ "detached": { "at": "refs/heads/side" } })
    );
}

#[test]
fn a_detached_head_with_no_checkout_in_the_reflog_shows_its_commit() {
    let repo = started();
    std::fs::remove_file(repo.path().join(".git/logs/HEAD")).unwrap();
    repo.git(&[
        "-c",
        "core.logAllRefUpdates=false",
        "switch",
        "--quiet",
        "--detach",
        "HEAD~1",
    ]);
    let commit = repo.git_output(&["rev-parse", "--short", "HEAD"]);

    assert_eq!(head_of(&repo), json!({ "detached": { "at": commit } }));
}

#[test]
fn a_detached_head_that_moved_on_shows_where_it_came_from() {
    let repo = started();
    repo.git(&["switch", "--quiet", "--detach", "HEAD~1"]);
    let commit = repo.git_output(&["rev-parse", "--short", "HEAD"]);
    repo.git(&["commit", "--quiet", "--allow-empty", "--message", "Moved"]);

    assert_eq!(head_of(&repo), json!({ "detached": { "from": commit } }));
}

#[test]
fn a_rebase_of_a_branch_shows_the_operation_and_the_branch() {
    let repo = diverged();
    repo.git(&["switch", "--quiet", "side"]);
    repo.stop_in(&["rebase", "main"]);

    assert_eq!(
        status_json(repo.path())["operation"],
        json!({ "kind": "rebase", "branch": "side" })
    );
}

#[test]
fn a_rebase_with_the_apply_backend_shows_the_operation_and_the_branch() {
    let repo = diverged();
    repo.git(&["switch", "--quiet", "side"]);
    repo.stop_in(&["rebase", "--apply", "main"]);

    assert_eq!(
        status_json(repo.path())["operation"],
        json!({ "kind": "rebase", "branch": "side" })
    );
}

#[test]
fn a_rebase_of_a_detached_head_shows_no_branch() {
    let repo = diverged();
    repo.git(&["switch", "--quiet", "--detach", "side"]);
    repo.stop_in(&["rebase", "main"]);

    assert_eq!(
        status_json(repo.path())["operation"],
        json!({ "kind": "rebase" })
    );
}

#[test]
fn a_bisect_shows_the_operation_and_the_branch_it_started_on() {
    let repo = diverged();
    repo.git(&["bisect", "start", "main", "main~2"]);

    assert_eq!(
        status_json(repo.path())["operation"],
        json!({ "kind": "bisect", "branch": "main" })
    );
}

#[test]
fn a_bisect_from_a_detached_head_shows_the_commit_it_started_on() {
    let repo = diverged();
    repo.git(&["switch", "--quiet", "--detach", "main"]);
    let commit = repo.git_output(&["rev-parse", "--short", "HEAD"]);
    repo.git(&["bisect", "start", "HEAD", "HEAD~2"]);

    assert_eq!(
        status_json(repo.path())["operation"],
        json!({ "kind": "bisect", "commit": commit })
    );
}

#[test]
fn a_merge_that_stopped_during_a_bisect_shows_the_bisect() {
    let repo = diverged();
    repo.git(&["bisect", "start"]);
    repo.merge_with_conflict("side");

    assert_eq!(
        status_json(repo.path())["operation"],
        json!({ "kind": "bisect", "branch": "main" })
    );
}

#[test]
fn an_am_that_stopped_shows_the_operation() {
    let repo = diverged();
    let patches = tempfile::tempdir().unwrap();
    let patch = repo.git_output(&[
        "format-patch",
        "--output-directory",
        patches.path().to_str().unwrap(),
        "-1",
        "side",
    ]);
    repo.stop_in(&["am", &patch]);

    assert_eq!(
        status_json(repo.path())["operation"],
        json!({ "kind": "am" })
    );
}

#[test]
fn a_merge_that_stopped_shows_the_operation() {
    let repo = diverged();
    repo.merge_with_conflict("side");

    assert_eq!(
        status_json(repo.path())["operation"],
        json!({ "kind": "merge" })
    );
}

#[test]
fn a_cherry_pick_that_stopped_shows_the_operation() {
    let repo = diverged();
    repo.stop_in(&["cherry-pick", "side"]);

    assert_eq!(
        status_json(repo.path())["operation"],
        json!({ "kind": "cherry-pick" })
    );
}

#[test]
fn a_revert_that_stopped_shows_the_operation() {
    let repo = diverged();
    repo.stop_in(&["revert", "--no-edit", "side"]);

    assert_eq!(
        status_json(repo.path())["operation"],
        json!({ "kind": "revert" })
    );
}

#[test]
fn a_repository_before_its_first_commit_gives_no_output() {
    let repo = Repo::init("main");

    rstat_in(repo.path())
        .args(["status", "--json"])
        .assert()
        .success()
        .stdout("");
}

#[test]
fn rstat_starts_no_git_process() {
    let repo = started();
    repo.write("new.txt", "new\n");
    let fake = tempfile::tempdir().unwrap();
    let calls = fake.path().join("calls");
    let git = fake.path().join("git");
    let script = format!("#!/bin/sh\necho \"$*\" >> '{}'\n", calls.display());
    std::fs::write(&git, script).unwrap();
    std::fs::set_permissions(&git, std::fs::Permissions::from_mode(0o755)).unwrap();

    rstat_in(repo.path())
        .env("PATH", fake.path())
        .env_remove("GIT_CONFIG_NOSYSTEM")
        .assert()
        .success();

    let calls = std::fs::read_to_string(calls).unwrap_or_default();
    assert_eq!(calls, "", "rstat ran git");
}

#[test]
fn bare_rstat_prints_each_mark_with_the_colors_of_the_zsh_prompt() {
    let repo = with_each_change();

    rstat_in(repo.path())
        .args(["--shell", "zsh"])
        .assert()
        .success()
        .stdout(concat!(
            "%{%{\x1b(B\x1b[m%}%}[%{%{\x1b(B\x1b[m%}%}",
            "%{%{\x1b(B\x1b[m%}%{\x1b[1m%}%}main%{%{\x1b(B\x1b[m%}%}",
            "%{%{\x1b(B\x1b[m%}%}]%{%{\x1b(B\x1b[m%}%}",
            "%{%{\x1b(B\x1b[m%}%}[%{%{\x1b(B\x1b[m%}%}",
            "%{%{\x1b[36m%}%}↑1%{%{\x1b(B\x1b[m%}%}",
            "%{%{\x1b[31m%}%}↓1%{%{\x1b(B\x1b[m%}%}",
            "%{%{\x1b[31m%}%}Ϟ%{%{\x1b(B\x1b[m%}%}",
            "%{%{\x1b[31m%}%}•%{%{\x1b(B\x1b[m%}%}",
            "%{%{\x1b[34m%}%}•%{%{\x1b(B\x1b[m%}%}",
            "%{%{\x1b[33m%}%}•%{%{\x1b(B\x1b[m%}%}",
            "%{%{\x1b[32m%}%}•%{%{\x1b(B\x1b[m%}%}",
            "%{%{\x1b(B\x1b[m%}%}]%{%{\x1b(B\x1b[m%}%}\n",
        ));
}

#[test]
fn the_no_color_option_prints_the_marks_without_color_codes() {
    let repo = with_each_change();

    rstat_in(repo.path())
        .arg("--no-color")
        .assert()
        .success()
        .stdout("[main][↑1↓1Ϟ••••]\n");
}

#[test]
fn the_ansi_shell_prints_each_mark_with_plain_color_codes_also_from_zsh() {
    let repo = with_each_change();

    zsh_in(repo.path(), r#"print -r -- "$($RSTAT --shell ansi)""#)
        .assert()
        .success()
        .stdout(concat!(
            "\x1b(B\x1b[m[\x1b(B\x1b[m",
            "\x1b(B\x1b[m\x1b[1mmain\x1b(B\x1b[m",
            "\x1b(B\x1b[m]\x1b(B\x1b[m",
            "\x1b(B\x1b[m[\x1b(B\x1b[m",
            "\x1b[36m↑1\x1b(B\x1b[m",
            "\x1b[31m↓1\x1b(B\x1b[m",
            "\x1b[31mϞ\x1b(B\x1b[m",
            "\x1b[31m•\x1b(B\x1b[m",
            "\x1b[34m•\x1b(B\x1b[m",
            "\x1b[33m•\x1b(B\x1b[m",
            "\x1b[32m•\x1b(B\x1b[m",
            "\x1b(B\x1b[m]\x1b(B\x1b[m\n",
        ));
}

#[test]
fn bare_rstat_in_a_pipe_from_a_program_that_is_not_zsh_prints_plain_color_codes() {
    let repo = started();

    rstat_in(repo.path()).assert().success().stdout(concat!(
        "\x1b(B\x1b[m[\x1b(B\x1b[m",
        "\x1b(B\x1b[m\x1b[1mmain\x1b(B\x1b[m",
        "\x1b(B\x1b[m]\x1b(B\x1b[m\n",
    ));
}

#[test]
fn bare_rstat_in_a_zsh_command_substitution_prints_the_zsh_markers() {
    let repo = started();

    zsh_in(repo.path(), r#"print -r -- "$($RSTAT)""#)
        .assert()
        .success()
        .stdout(concat!(
            "%{%{\x1b(B\x1b[m%}%}[%{%{\x1b(B\x1b[m%}%}",
            "%{%{\x1b(B\x1b[m%}%{\x1b[1m%}%}main%{%{\x1b(B\x1b[m%}%}",
            "%{%{\x1b(B\x1b[m%}%}]%{%{\x1b(B\x1b[m%}%}\n",
        ));
}

#[test]
fn bare_rstat_on_a_terminal_prints_plain_color_codes_also_from_zsh() {
    let repo = started();

    assert_eq!(
        zsh_in_terminal(repo.path(), "$RSTAT; :"),
        concat!(
            "\x1b(B\x1b[m[\x1b(B\x1b[m",
            "\x1b(B\x1b[m\x1b[1mmain\x1b(B\x1b[m",
            "\x1b(B\x1b[m]\x1b(B\x1b[m\r\n",
        )
    );
}

#[test]
fn bare_rstat_in_a_clean_repository_prints_only_the_branch() {
    let repo = started();

    rstat_in(repo.path())
        .args(["--shell", "zsh"])
        .assert()
        .success()
        .stdout(concat!(
            "%{%{\x1b(B\x1b[m%}%}[%{%{\x1b(B\x1b[m%}%}",
            "%{%{\x1b(B\x1b[m%}%{\x1b[1m%}%}main%{%{\x1b(B\x1b[m%}%}",
            "%{%{\x1b(B\x1b[m%}%}]%{%{\x1b(B\x1b[m%}%}\n",
        ));
}

#[test]
fn bare_rstat_shows_a_detached_head_in_yellow() {
    let repo = started();
    repo.git(&["switch", "--quiet", "--detach", "HEAD~1"]);
    let commit = repo.git_output(&["rev-parse", "--short", "HEAD"]);

    rstat_in(repo.path())
        .args(["--shell", "zsh"])
        .assert()
        .success()
        .stdout(format!(
            concat!(
                "%{{%{{\x1b(B\x1b[m%}}%}}[%{{%{{\x1b(B\x1b[m%}}%}}",
                "%{{%{{\x1b[33m%}}%}}HEAD detached at {}%{{%{{\x1b(B\x1b[m%}}%}}",
                "%{{%{{\x1b(B\x1b[m%}}%}}]%{{%{{\x1b(B\x1b[m%}}%}}\n",
            ),
            commit
        ));
}

#[test]
fn bare_rstat_shows_where_a_detached_head_that_moved_on_came_from() {
    let repo = started();
    repo.git(&["switch", "--quiet", "--detach", "HEAD~1"]);
    let commit = repo.git_output(&["rev-parse", "--short", "HEAD"]);
    repo.git(&["commit", "--quiet", "--allow-empty", "--message", "Moved"]);

    rstat_in(repo.path())
        .args(["--shell", "zsh"])
        .assert()
        .success()
        .stdout(format!(
            concat!(
                "%{{%{{\x1b(B\x1b[m%}}%}}[%{{%{{\x1b(B\x1b[m%}}%}}",
                "%{{%{{\x1b[33m%}}%}}HEAD detached from {}%{{%{{\x1b(B\x1b[m%}}%}}",
                "%{{%{{\x1b(B\x1b[m%}}%}}]%{{%{{\x1b(B\x1b[m%}}%}}\n",
            ),
            commit
        ));
}

#[test]
fn bare_rstat_shows_the_branch_that_a_rebase_rebases() {
    let repo = diverged();
    repo.git(&["switch", "--quiet", "side"]);
    repo.stop_in(&["rebase", "main"]);

    rstat_in(repo.path())
        .args(["--shell", "zsh"])
        .assert()
        .success()
        .stdout(concat!(
            "%{%{\x1b(B\x1b[m%}%}[%{%{\x1b(B\x1b[m%}%}",
            "%{%{\x1b[33m%}%}no branch, rebasing side%{%{\x1b(B\x1b[m%}%}",
            "%{%{\x1b(B\x1b[m%}%}]%{%{\x1b(B\x1b[m%}%}",
            "%{%{\x1b(B\x1b[m%}%}[%{%{\x1b(B\x1b[m%}%}",
            "%{%{\x1b[31m%}%}Ϟ%{%{\x1b(B\x1b[m%}%}",
            "%{%{\x1b(B\x1b[m%}%}]%{%{\x1b(B\x1b[m%}%}\n",
        ));
}

#[test]
fn bare_rstat_shows_the_detached_name_that_a_rebase_rebases() {
    let repo = diverged();
    repo.git(&["switch", "--quiet", "--detach", "side"]);
    repo.stop_in(&["rebase", "main"]);

    rstat_in(repo.path())
        .arg("--no-color")
        .assert()
        .success()
        .stdout("[no branch, rebasing detached HEAD refs/heads/side][Ϟ]\n");
}

#[test]
fn bare_rstat_shows_where_a_bisect_started() {
    let repo = diverged();
    repo.git(&["bisect", "start", "main", "main~2"]);

    rstat_in(repo.path())
        .arg("--no-color")
        .assert()
        .success()
        .stdout("[no branch, bisect started on main]\n");
}

#[test]
fn bare_rstat_shows_the_commit_where_a_bisect_from_a_detached_head_started() {
    let repo = diverged();
    repo.git(&["switch", "--quiet", "--detach", "main"]);
    let commit = repo.git_output(&["rev-parse", "--short", "HEAD"]);
    repo.git(&["bisect", "start", "HEAD", "HEAD~2"]);

    rstat_in(repo.path())
        .arg("--no-color")
        .assert()
        .success()
        .stdout(format!("[no branch, bisect started on {commit}]\n"));
}

#[test]
fn bare_rstat_before_the_first_commit_gives_no_output() {
    let repo = Repo::init("main");

    rstat_in(repo.path())
        .assert()
        .success()
        .stdout("")
        .stderr("");
}

#[test]
fn bare_rstat_outside_any_repository_gives_no_output() {
    let folder = tempfile::tempdir().unwrap();

    rstat_in(folder.path())
        .assert()
        .success()
        .stdout("")
        .stderr("");
}

#[test]
fn the_status_command_prints_json_without_the_json_flag() {
    let repo = Repo::init("main").commit("README");

    assert_eq!(
        json_from(repo.path(), &["status"]),
        status_json(repo.path())
    );
}

/// A repository with a commit on `main` and one on the branch `lane-a`. HEAD is on `lane-a`.
fn with_a_lane() -> Repo {
    Repo::init("main").commit("README").lane("lane-a", "a.txt")
}

/// The prompt line of `a_gitbutler_workspace` with no color, in the default style.
const DEFAULT_LINE: &str = "[⧓ ◎ main][⧉1 ⑂1 ↑1]\n";

/// The prompt line of `a_gitbutler_workspace` with no color, with the icons of a Nerd Font.
const NERD_FONT_LINE: &str = "[⧓ ◎ main][\u{ebd2} 1 \u{f418} 1 ↑1]\n";

/// Runs `rstat --no-color` and returns its output.
fn prompt_line(rstat: &mut assert_cmd::Command) -> String {
    let output = rstat.arg("--no-color").assert().success();
    String::from_utf8(output.get_output().stdout.clone()).unwrap()
}

/// A GitButler workspace with the target `main` and the lane `lane-a`.
fn a_gitbutler_workspace() -> Repo {
    with_a_lane()
        .gitbutler_project("refs/heads/main")
        .gitbutler_workspace("gitbutler/workspace", &["lane-a"])
}

/// The start of each case of the zsh prompt test: the branch `main`,
/// with the files `kept.txt` and `gone.txt` in its commits.
fn started() -> Repo {
    Repo::init("main").commit("kept.txt").commit("gone.txt")
}

/// A repository with one change of each kind: one commit ahead of the upstream,
/// one behind, a conflict, and a deleted, an untracked, a changed and a staged file.
fn with_each_change() -> Repo {
    let repo = started().commit("changed.txt").track_upstream();
    repo.push_from_another_clone();
    conflict_after(
        &repo,
        |side| side.write("kept.txt", "side\n"),
        |main| main.write("kept.txt", "main\n"),
    );
    repo.remove("gone.txt");
    repo.write("new.txt", "new\n");
    repo.write("changed.txt", "changed\n");
    repo.write("staged.txt", "staged\n");
    repo.git(&["add", "staged.txt"]);
    repo
}

/// A repository from `started`, where `side` and `main` each change `kept.txt`
/// in another way. HEAD is on `main`.
fn diverged() -> Repo {
    let repo = started();
    diverge(
        &repo,
        |side| side.write("kept.txt", "side\n"),
        |main| main.write("kept.txt", "main\n"),
    );
    repo
}

/// Diverges `side` from `main` as `diverge` does.
/// Then it merges `side` into `main`, which stops on a conflict.
fn conflict_after(repo: &Repo, on_side: impl FnOnce(&Repo), on_main: impl FnOnce(&Repo)) {
    diverge(repo, on_side, on_main);
    repo.merge_with_conflict("side");
}

/// Commits `on_side` on the new branch `side` and `on_main` on `main`, and stays on `main`.
fn diverge(repo: &Repo, on_side: impl FnOnce(&Repo), on_main: impl FnOnce(&Repo)) {
    repo.git(&["switch", "--quiet", "--create", "side"]);
    on_side(repo);
    repo.git(&["add", "--all"]);
    repo.git(&["commit", "--quiet", "--message", "Side"]);
    repo.git(&["switch", "--quiet", "main"]);
    on_main(repo);
    repo.git(&["add", "--all"]);
    repo.git(&["commit", "--quiet", "--message", "Main"]);
}

/// The `changes` of the JSON, with only the flags in `set` true.
fn changes(set: &[&str]) -> serde_json::Value {
    let flags = ["conflict", "deleted", "untracked", "changed", "staged"];
    flags
        .iter()
        .map(|flag| (flag.to_string(), json!(set.contains(flag))))
        .collect::<serde_json::Map<_, _>>()
        .into()
}

/// The fields `branch` and `detached` of the JSON, when they are present.
fn head_of(repo: &Repo) -> serde_json::Value {
    let mut status = status_json(repo.path());
    let status = status.as_object_mut().unwrap();
    status.retain(|field, _| field == "branch" || field == "detached");
    status.clone().into()
}

/// Runs `rstat status --json` in `dir` and reads its output.
fn status_json(dir: &Path) -> serde_json::Value {
    json_from(dir, &["status", "--json"])
}

/// Runs `rstat` with `args` in `dir` and reads its JSON output.
fn json_from(dir: &Path, args: &[&str]) -> serde_json::Value {
    json_of(rstat_in(dir).args(args))
}
