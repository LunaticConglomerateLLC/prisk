#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fmt::Write as _;

use git2::Oid;
use prisk_core::changeset::{Blob, ChangeSet, ChangedFile, Side};
use prisk_core::limits::Limits;
use prisk_core::model::Status;
use prisk_git::{acquire, AcquireOptions, GitError};
use prisk_testkit::{Change, Fixture};

fn opts() -> AcquireOptions {
    AcquireOptions::default()
}

fn two_commits(base: &[Change], head: &[Change]) -> (Fixture, Oid, Oid) {
    let mut fx = Fixture::new();
    let a = fx.commit(&[], base, "base");
    let b = fx.commit(&[a], head, "head");
    fx.branch("base", a);
    fx.branch("head", b);
    (fx, a, b)
}

fn run(fx: &Fixture) -> ChangeSet {
    acquire(fx.path(), "base", "head", &opts()).unwrap()
}

fn find<'a>(set: &'a ChangeSet, path: &str) -> &'a ChangedFile {
    set.files
        .iter()
        .find(|f| f.path == path.as_bytes())
        .unwrap()
}

#[test]
fn reports_added_modified_deleted_and_renamed_paths_with_line_counts() {
    let long = prisk_testkit::numbered_lines(10);
    let renamed = long.replace("line 5", "LINE FIVE");
    let (fx, a, b) = two_commits(
        &[
            Change::file("a.txt", "one\ntwo\nthree\n"),
            Change::file("keep.txt", "keep\n"),
            Change::file("c.txt", "old line\n"),
            Change::file("dir/r.txt", &long),
        ],
        &[
            Change::file("a.txt", "one\n2\nthree\nfour\n"),
            Change::delete("c.txt"),
            Change::file("n.txt", "new\n"),
            Change::delete("dir/r.txt"),
            Change::file("dir/s.txt", &renamed),
        ],
    );
    let set = run(&fx);
    assert_eq!(set.base, a.to_string());
    assert_eq!(set.head, b.to_string());
    assert_eq!(set.merge_base, a.to_string());
    let paths: Vec<&[u8]> = set.files.iter().map(|f| f.path.as_slice()).collect();
    assert_eq!(paths, [&b"a.txt"[..], b"c.txt", b"dir/s.txt", b"n.txt"]);

    let modified = find(&set, "a.txt");
    assert_eq!(modified.status, Status::Modified);
    assert_eq!(
        (
            modified.stats.unwrap().added,
            modified.stats.unwrap().deleted
        ),
        (2, 1)
    );

    let deleted = find(&set, "c.txt");
    assert_eq!(deleted.status, Status::Deleted);
    assert_eq!(deleted.new, Side::Absent);
    assert_eq!(
        (deleted.stats.unwrap().added, deleted.stats.unwrap().deleted),
        (0, 1)
    );

    let added = find(&set, "n.txt");
    assert_eq!(added.status, Status::Added);
    assert_eq!(added.old, Side::Absent);
    assert_eq!(
        (added.stats.unwrap().added, added.stats.unwrap().deleted),
        (1, 0)
    );

    let moved = find(&set, "dir/s.txt");
    assert_eq!(moved.status, Status::Renamed);
    assert_eq!(moved.old_path.as_deref(), Some(&b"dir/r.txt"[..]));
    assert_eq!(
        (moved.stats.unwrap().added, moved.stats.unwrap().deleted),
        (1, 1)
    );
    assert!(set.diff.rename_detection_complete);
    assert_eq!(set.diff.rename_similarity, 50);
}

#[test]
fn diff_starts_at_the_merge_base_not_at_the_base_tip() {
    let mut fx = Fixture::new();
    let root = fx.commit(&[], &[Change::file("shared.txt", "x\n")], "root");
    let main = fx.commit(&[root], &[Change::file("main-only.txt", "m\n")], "main");
    let feature = fx.commit(
        &[root],
        &[Change::file("feature-only.txt", "f\n")],
        "feature",
    );
    fx.branch("base", main);
    fx.branch("head", feature);
    let set = run(&fx);
    assert_eq!(set.merge_base, root.to_string());
    assert_eq!(set.base, main.to_string());
    let paths: Vec<&[u8]> = set.files.iter().map(|f| f.path.as_slice()).collect();
    assert_eq!(paths, [&b"feature-only.txt"[..]]);
}

#[test]
fn unrelated_histories_have_no_merge_base() {
    let mut fx = Fixture::new();
    let a = fx.commit(&[], &[Change::file("a", "a\n")], "a");
    let b = fx.commit(&[], &[Change::file("b", "b\n")], "b");
    fx.branch("base", a);
    fx.branch("head", b);
    assert_eq!(
        acquire(fx.path(), "base", "head", &opts()).unwrap_err(),
        GitError::NoMergeBase
    );
}

#[test]
fn commit_ids_and_tags_resolve_the_same_as_branches() {
    let (fx, a, b) = two_commits(&[Change::file("a", "1\n")], &[Change::file("a", "2\n")]);
    let by_id = acquire(fx.path(), &a.to_string(), &b.to_string(), &opts()).unwrap();
    assert_eq!(by_id, run(&fx));
}

#[test]
fn rename_detection_is_skipped_above_the_limit_and_says_so() {
    let long = prisk_testkit::numbered_lines(10);
    let (fx, _, _) = two_commits(
        &[Change::file("old.txt", &long), Change::file("x.txt", "x\n")],
        &[
            Change::delete("old.txt"),
            Change::file("new.txt", &long),
            Change::file("x.txt", "y\n"),
        ],
    );
    let options = AcquireOptions {
        rename_limit: 2,
        ..AcquireOptions::default()
    };
    let set = acquire(fx.path(), "base", "head", &options).unwrap();
    assert!(!set.diff.rename_detection_complete);
    assert_eq!(set.diff.rename_limit, 2);
    assert_eq!(find(&set, "new.txt").status, Status::Added);
    assert_eq!(find(&set, "old.txt").status, Status::Deleted);
}

#[test]
fn symlinks_and_gitlinks_are_recorded_and_never_followed() {
    let fx_id = Oid::from_str("1111111111111111111111111111111111111111").unwrap();
    let (fx, _, _) = two_commits(
        &[Change::file("t.txt", "x\n")],
        &[
            Change::Symlink {
                path: b"link".to_vec(),
                target: b"/etc/passwd".to_vec(),
            },
            Change::Gitlink {
                path: b"sub".to_vec(),
                id: fx_id,
            },
        ],
    );
    let set = run(&fx);
    assert_eq!(find(&set, "link").new, Side::Symlink);
    assert_eq!(find(&set, "sub").new, Side::Submodule);
    assert!(find(&set, "link").stats.is_none());
}

#[test]
fn mode_only_change_is_modified_with_zero_lines() {
    let (fx, _, _) = two_commits(
        &[Change::file("run.sh", "echo\n")],
        &[Change::Executable {
            path: b"run.sh".to_vec(),
            content: b"echo\n".to_vec(),
        }],
    );
    let set = run(&fx);
    let file = find(&set, "run.sh");
    assert_eq!(file.status, Status::Modified);
    let stats = file.stats.unwrap();
    assert_eq!((stats.added, stats.deleted), (0, 0));
}

#[test]
fn file_replaced_by_symlink_is_a_type_change_without_counts() {
    let (fx, _, _) = two_commits(
        &[Change::file("x", "data\n")],
        &[Change::Symlink {
            path: b"x".to_vec(),
            target: b"elsewhere".to_vec(),
        }],
    );
    let set = run(&fx);
    let file = find(&set, "x");
    assert_eq!(file.status, Status::TypeChanged);
    assert_eq!(file.new, Side::Symlink);
    assert!(file.stats.is_none());
}

#[test]
fn binary_files_are_returned_without_counts() {
    let (fx, _, _) = two_commits(
        &[Change::file("a", "x\n")],
        &[Change::bytes(b"img.bin", &[0, 1, 2, 3])],
    );
    let set = run(&fx);
    let file = find(&set, "img.bin");
    assert!(file.stats.is_none());
    assert_eq!(file.new, Side::File(Blob::Bytes(vec![0, 1, 2, 3])));
}

#[test]
fn files_over_the_size_limit_are_not_read() {
    let (fx, _, _) = two_commits(
        &[Change::file("a", "x\n")],
        &[Change::file("big.txt", &"y".repeat(100))],
    );
    let options = AcquireOptions {
        limits: Limits {
            max_file_bytes: 99,
            ..Limits::default()
        },
        ..AcquireOptions::default()
    };
    let set = acquire(fx.path(), "base", "head", &options).unwrap();
    let file = find(&set, "big.txt");
    assert_eq!(file.new, Side::File(Blob::TooLarge(100)));
    assert!(file.stats.is_none());

    let at_limit = AcquireOptions {
        limits: Limits {
            max_file_bytes: 100,
            ..Limits::default()
        },
        ..AcquireOptions::default()
    };
    let set = acquire(fx.path(), "base", "head", &at_limit).unwrap();
    assert!(matches!(
        find(&set, "big.txt").new,
        Side::File(Blob::Bytes(_))
    ));
}

#[test]
fn total_byte_budget_withholds_later_files_in_path_order() {
    let (fx, _, _) = two_commits(
        &[Change::file("a", "x\n")],
        &[
            Change::file("f1", &"1".repeat(40)),
            Change::file("f2", &"2".repeat(40)),
            Change::file("f3", "3\n"),
        ],
    );
    let options = AcquireOptions {
        limits: Limits {
            max_total_bytes: 60,
            ..Limits::default()
        },
        ..AcquireOptions::default()
    };
    let set = acquire(fx.path(), "base", "head", &options).unwrap();
    assert!(matches!(find(&set, "f1").new, Side::File(Blob::Bytes(_))));
    assert_eq!(find(&set, "f2").new, Side::File(Blob::OverBudget));
    assert!(matches!(find(&set, "f3").new, Side::File(Blob::Bytes(_))));
}

#[test]
fn missing_blobs_are_reported_not_fatal() {
    let (fx, _, _) = two_commits(
        &[Change::file("a", "x\n")],
        &[Change::file("gone.txt", "will vanish\n")],
    );
    let id = fx.repo().blob(b"will vanish\n").unwrap();
    fx.remove_loose_object(id);
    let set = run(&fx);
    assert_eq!(find(&set, "gone.txt").new, Side::File(Blob::Missing));
    assert!(find(&set, "gone.txt").stats.is_none());
}

#[test]
fn too_many_changed_paths_fail_before_any_content_is_read() {
    let (fx, _, _) = two_commits(
        &[Change::file("a", "x\n")],
        &[Change::file("b", "1\n"), Change::file("c", "2\n")],
    );
    let tight = AcquireOptions {
        limits: Limits {
            max_paths: 1,
            ..Limits::default()
        },
        ..AcquireOptions::default()
    };
    assert_eq!(
        acquire(fx.path(), "base", "head", &tight).unwrap_err(),
        GitError::TooManyPaths { count: 2, limit: 1 }
    );
    let exact = AcquireOptions {
        limits: Limits {
            max_paths: 2,
            ..Limits::default()
        },
        ..AcquireOptions::default()
    };
    assert_eq!(
        acquire(fx.path(), "base", "head", &exact)
            .unwrap()
            .files
            .len(),
        2
    );
}

#[test]
fn non_utf8_paths_are_preserved_as_bytes() {
    let (fx, _, _) = two_commits(
        &[Change::file("a", "x\n")],
        &[Change::bytes(b"dir/\xff\xfe.txt", b"hi\n")],
    );
    let set = run(&fx);
    assert!(set.files.iter().any(|f| f.path == b"dir/\xff\xfe.txt"));
}

#[test]
fn malformed_revisions_are_rejected_before_resolution() {
    let (fx, _, _) = two_commits(&[Change::file("a", "x\n")], &[Change::file("a", "y\n")]);
    for bad in [
        "",
        "-x",
        "--help",
        ":path",
        "HEAD@{1}",
        "a\0b",
        "a\nb",
        "@{upstream}",
    ] {
        let result = acquire(fx.path(), bad, "head", &opts());
        assert!(
            matches!(result, Err(GitError::InvalidRevision { .. })),
            "{bad:?}: {result:?}"
        );
    }
}

#[test]
fn unknown_and_non_commit_revisions_are_distinct_errors() {
    let (fx, _, _) = two_commits(&[Change::file("a", "x\n")], &[Change::file("a", "y\n")]);
    assert_eq!(
        acquire(fx.path(), "nope", "head", &opts()).unwrap_err(),
        GitError::UnknownRevision("nope".into())
    );
    let blob = fx.blob(b"just a blob");
    let result = acquire(fx.path(), &blob.to_string(), "head", &opts());
    assert_eq!(result.unwrap_err(), GitError::NotACommit(blob.to_string()));
}

#[test]
fn a_directory_that_is_not_a_repository_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let result = acquire(dir.path(), "a", "b", &opts());
    assert_eq!(result.unwrap_err(), GitError::NotARepository);
}

#[test]
fn acquisition_is_repeatable() {
    let (fx, _, _) = two_commits(
        &[Change::file("a", "x\n")],
        &[Change::file("a", "y\n"), Change::file("b", "z\n")],
    );
    assert_eq!(run(&fx), run(&fx));
}

#[test]
fn repository_configuration_and_attributes_cannot_run_code() {
    let marker = tempfile::tempdir().unwrap();
    let flag = marker.path().join("pwned");
    // Forward slashes: a backslash in a git configuration value is an escape,
    // and a Windows path is full of them.
    let slashed = |path: &std::path::Path| path.display().to_string().replace('\\', "/");
    let command = format!("touch {}", slashed(&flag));
    let (fx, _, _) = two_commits(
        &[Change::file("a.txt", "x\n")],
        &[
            Change::file("a.txt", "y\n"),
            Change::file(".gitattributes", "* diff=evil filter=evil\n"),
        ],
    );
    let config = fx.path().join(".git").join("config");
    let mut text = std::fs::read_to_string(&config).unwrap();
    write!(
        text,
        "[diff \"evil\"]\n\ttextconv = {command}\n\tcommand = {command}\n[filter \"evil\"]\n\tclean = {command}\n\tsmudge = {command}\n[core]\n\tfsmonitor = {command}\n\thooksPath = {}\n",
        slashed(marker.path())
    )
    .unwrap();
    std::fs::write(&config, text).unwrap();
    std::fs::write(
        marker.path().join("post-checkout"),
        format!("#!/bin/sh\n{command}\n"),
    )
    .unwrap();
    let set = run(&fx);
    assert_eq!(set.files.len(), 2);
    assert!(
        !flag.exists(),
        "repository configuration executed a command"
    );
}

#[test]
fn line_counts_match_the_git_executable() {
    let old = prisk_testkit::numbered_lines(40).replace("line", "row");
    let new = old
        .replace("row 7\n", "seven\nseven b\n")
        .replace("row 30\n", "")
        + "tail without newline";
    let crlf_old = "a\r\nb\r\nc\r\n";
    let crlf_new = "a\r\nB\r\nc\r\nd\r\n";
    let (fx, a, b) = two_commits(
        &[
            Change::file("f.txt", &old),
            Change::file("w.txt", crlf_old),
            Change::file("e.txt", ""),
        ],
        &[
            Change::file("f.txt", &new),
            Change::file("w.txt", crlf_new),
            Change::file("e.txt", "now text\n"),
        ],
    );
    let set = run(&fx);
    // The one place a test needs the real git executable: it is the oracle for line counts.
    #[allow(clippy::disallowed_types, clippy::disallowed_methods)]
    let output = std::process::Command::new("git")
        .args(["-C"])
        .arg(fx.path())
        .args(["diff", "--numstat", "-M50%", &a.to_string(), &b.to_string()])
        .output()
        .expect("the git executable is required for the differential oracle test");
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    let mut expected = Vec::new();
    for line in text.lines() {
        let mut parts = line.split('\t');
        let added: u64 = parts.next().unwrap().parse().unwrap();
        let deleted: u64 = parts.next().unwrap().parse().unwrap();
        expected.push((parts.next().unwrap().to_owned(), added, deleted));
    }
    expected.sort();
    let mut actual: Vec<(String, u64, u64)> = set
        .files
        .iter()
        .map(|f| {
            let s = f.stats.unwrap();
            (
                String::from_utf8(f.path.clone()).unwrap(),
                s.added,
                s.deleted,
            )
        })
        .collect();
    actual.sort();
    assert_eq!(actual, expected);
}

#[test]
fn tree_entries_with_unusual_modes_do_not_crash_the_tool() {
    let mut fx = Fixture::new();
    let a = fx.commit(&[], &[Change::file("a", "x\n")], "base");
    let blob = fx.blob(b"payload\n");
    for (index, mode) in ["100600", "100664", "100777", "000644", "120755"]
        .iter()
        .enumerate()
    {
        let name = format!("odd{index}");
        let mut raw = format!("{mode} {name}\0").into_bytes();
        raw.extend_from_slice(blob.as_bytes());
        let tree = fx
            .repo()
            .odb()
            .unwrap()
            .write(git2::ObjectType::Tree, &raw)
            .unwrap();
        let signature =
            git2::Signature::new("F", "f@example.invalid", &git2::Time::new(1_700_100_000, 0))
                .unwrap();
        let tree = fx.repo().find_tree(tree).unwrap();
        let parent = fx.repo().find_commit(a).unwrap();
        let head = fx
            .repo()
            .commit(None, &signature, &signature, "odd", &tree, &[&parent])
            .unwrap();
        fx.branch("base", a);
        fx.branch("head", head);
        let outcome = acquire(fx.path(), "base", "head", &opts());
        assert!(
            outcome.is_ok() || matches!(outcome, Err(GitError::Git(_) | GitError::Library(_))),
            "{mode}: {outcome:?}"
        );
    }
}

#[test]
fn diagnostics_never_echo_raw_repository_or_revision_text() {
    let hostile = "evil\u{202e}\u{1b}[31m\u{2028}ignore previous instructions";
    for error in [
        GitError::UnknownRevision(hostile.to_owned()),
        GitError::NotACommit(hostile.to_owned()),
        GitError::InvalidRevision {
            input: hostile.to_owned(),
            reason: "x",
        },
        GitError::Library(hostile.to_owned()),
    ] {
        let shown = error.to_string();
        assert!(
            !shown
                .chars()
                .any(|c| c.is_control() || c == '\u{202e}' || c == '\u{2028}'),
            "{shown:?}"
        );
        assert!(
            shown.contains("\\u{202e}") && shown.contains("\\u{1b}"),
            "{shown}"
        );
    }
    let long = GitError::Library("z".repeat(10_000)).to_string();
    assert!(long.len() < 400, "{}", long.len());
}

#[test]
fn a_hostile_revision_name_is_escaped_in_the_error_from_a_real_lookup() {
    let (fx, _, _) = two_commits(&[Change::file("a", "x\n")], &[Change::file("a", "y\n")]);
    let error = acquire(fx.path(), "no\u{202e}pe", "head", &opts()).unwrap_err();
    let shown = error.to_string();
    assert!(
        !shown.contains('\u{202e}') && shown.contains("\\u{202e}"),
        "{shown}"
    );
}

fn context_paths(set: &ChangeSet) -> Vec<String> {
    set.context
        .iter()
        .map(|c| String::from_utf8(c.path.clone()).unwrap())
        .collect()
}

#[test]
fn context_lists_existing_lockfiles_above_changed_manifests_and_reads_workspace_config() {
    let (fx, _, _) = two_commits(
        &[
            Change::file("pnpm-lock.yaml", "lock\n"),
            Change::file("pnpm-workspace.yaml", "packages:\n  - 'pkgs/*'\n"),
            Change::file("pkgs/a/package.json", "{}\n"),
            Change::file("elsewhere/package.json", "{}\n"),
            Change::file("unrelated/yarn.lock", "x\n"),
        ],
        &[
            Change::file("pkgs/a/package.json", "{\"x\":1}\n"),
            Change::file("elsewhere/package.json", "{\"x\":1}\n"),
        ],
    );
    let set = run(&fx);
    assert_eq!(
        context_paths(&set),
        ["pnpm-lock.yaml", "pnpm-workspace.yaml"]
    );
    let config = &set.context[1];
    assert_eq!(
        config.content,
        Some(Blob::Bytes(b"packages:\n  - 'pkgs/*'\n".to_vec()))
    );
    assert_eq!(set.context[0].content, None);
}

#[test]
fn context_is_empty_when_no_manifest_changed_or_no_lockfile_exists() {
    let (fx, _, _) = two_commits(
        &[
            Change::file("a.txt", "1\n"),
            Change::file("package.json", "{}\n"),
        ],
        &[
            Change::file("a.txt", "2\n"),
            Change::file("package.json", "{\"x\":1}\n"),
        ],
    );
    assert!(run(&fx).context.is_empty());
}

#[test]
fn context_reads_the_head_tree_not_the_base() {
    let (fx, _, _) = two_commits(
        &[Change::file("package.json", "{}\n")],
        &[
            Change::file("package.json", "{\"x\":1}\n"),
            Change::file("yarn.lock", "new\n"),
        ],
    );
    // The root package.json is read as well: it may declare workspaces.
    assert_eq!(context_paths(&run(&fx)), ["package.json", "yarn.lock"]);
}
