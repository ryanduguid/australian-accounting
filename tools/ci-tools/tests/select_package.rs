// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! `ci-tools select-package`, with the cases of the engine selection tests
//! that exercised `.github/ci/select_package.py`.

mod common;

use std::path::Path;
use std::process::{Command, Stdio};

use ci_tools::app_ci::PACKAGES;
use ci_tools::crates::Stop;
use ci_tools::package::{self, parse_changed_paths, project_version, release_pending, should_run};
use common::{Closed, git, write};
use tempfile::TempDir;

const OWN: &str = "packages/solomons-sword/module.py";
const OTHER: &str = "packages/the-wip-tally/module.py";

/// A repository with 2 engines, one of them versioned 1.2.3.
fn engines() -> TempDir {
    let scratch = TempDir::new().unwrap();
    let root = scratch.path();
    write(root, OWN, "synthetic\n");
    write(root, OTHER, "synthetic\n");
    write(
        root,
        "packages/solomons-sword/pyproject.toml",
        "[project]\nname = \"solomons-sword\"\nversion = \"1.2.3\"\n",
    );
    git(root, &["init", "-q"]);
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "-m", "base"]);
    scratch
}

/// Exit code, stdout and stderr of the command on `root`.
fn select_with(root: &Path, raw: &[u8], args: &[&str]) -> (u8, String, String) {
    let args: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = package::run(root, &args, &mut &raw[..], &mut out, &mut err);
    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

fn select(root: &Path, raw: &[u8], args: &[&str]) -> String {
    let (code, out, err) = select_with(root, raw, args);
    assert_eq!(code, 0, "{err}");
    out.trim().to_owned()
}

fn diff(root: &Path) -> Vec<u8> {
    git(root, &["add", "-A"]);
    git(
        root,
        &[
            "-c",
            "core.quotePath=true",
            "diff",
            "--name-only",
            "--no-renames",
            "-z",
            "HEAD",
            "--",
        ],
    )
}

#[test]
fn nul_parser_preserves_names_and_rejects_the_whole_malformed_stream() {
    let names = [
        "packages/solomons-sword/café.py",
        "packages/solomons-sword/a\nb\t.py",
        "packages/solomons-sword/ leading space .py",
        "packages/solomons-sword/-option.py",
    ];
    assert_eq!(
        parse_changed_paths(format!("{}\0", names.join("\0")).as_bytes()),
        names
    );
    let malformed: [&[u8]; 10] = [
        b"",
        b"unterminated",
        b"bad\xff\0",
        b"\0",
        b"a\0\0",
        b"/absolute/file\0",
        b"../file\0",
        b"packages//file\0",
        b"packages/./file\0",
        b"packages/solomons-sword/../file\0",
    ];
    let mut streams: Vec<Vec<u8>> = malformed.iter().map(|raw| raw.to_vec()).collect();
    streams.extend(
        malformed
            .iter()
            .filter(|raw| !raw.is_empty())
            .map(|raw| [&b"packages/solomons-sword/valid.py\0"[..], raw].concat()),
    );
    for stream in &streams {
        assert_eq!(
            parse_changed_paths(stream),
            Vec::<String>::new(),
            "{stream:?}"
        );
        for package in PACKAGES {
            assert!(
                should_run(package, &parse_changed_paths(stream)),
                "{stream:?}"
            );
        }
    }
}

#[test]
fn unicode_and_ascii_paths_select_only_the_owner() {
    let scratch = engines();
    let root = scratch.path();
    for name in ["plain.py", "café.py", " leading space .py", "-option.py"] {
        let path = format!("packages/solomons-sword/{name}");
        write(root, &path, "synthetic\n");
        let raw = diff(root);
        assert_eq!(select(root, &raw, &["solomons-sword"]), "run=true");
        assert_eq!(select(root, &raw, &["the-wip-tally"]), "run=false");
        assert_eq!(parse_changed_paths(&raw), std::slice::from_ref(&path));
        std::fs::remove_file(root.join(path)).unwrap();
    }
}

#[test]
fn cli_refuses_a_package_name_that_is_not_a_directory_name() {
    let scratch = engines();
    for name in [
        "--output=x",
        "-h",
        "../solomons-sword",
        "Solomons-Sword",
        "solomons-sword/",
        "",
        "a--b",
        "-a",
    ] {
        let (code, out, err) = select_with(scratch.path(), b"", &[name, "--on-main"]);
        assert_eq!((code, out.as_str()), (2, ""), "{name}");
        assert_eq!(
            err,
            "usage: ci-tools select-package <package> [--on-main]\n"
        );
    }
    // No package, or 2, is the same usage error.
    for args in [&[][..], &["--on-main"][..], &["a", "b"][..]] {
        assert_eq!(select_with(scratch.path(), b"", args).0, 2);
    }
}

#[test]
fn cli_selects_an_owner_after_an_unrelated_nul_record() {
    let scratch = engines();
    let raw = format!("apps/lodgeit-calculator-adapter/notes.md\0{OWN}\0");
    assert_eq!(
        select(scratch.path(), raw.as_bytes(), &["solomons-sword"]),
        "run=true"
    );
    assert_eq!(
        select(scratch.path(), raw.as_bytes(), &["the-wip-tally"]),
        "run=false"
    );
}

#[cfg(unix)]
#[test]
fn real_git_tab_and_newline_names_are_preserved() {
    let scratch = engines();
    let root = scratch.path();
    let names = [
        "packages/solomons-sword/line\nfile.py",
        "packages/solomons-sword/tab\tfile.py",
    ];
    for name in names {
        write(root, name, "synthetic\n");
    }
    let raw = diff(root);
    let mut found = parse_changed_paths(&raw);
    found.sort();
    assert_eq!(found, names);
    assert_eq!(select(root, &raw, &["solomons-sword"]), "run=true");
    assert_eq!(select(root, &raw, &["the-wip-tally"]), "run=false");
}

#[test]
fn real_cross_engine_move_selects_both_owners() {
    let scratch = engines();
    let root = scratch.path();
    let moved = "packages/the-wip-tally/moved.py";
    std::fs::rename(root.join(OWN), root.join(moved)).unwrap();
    let raw = diff(root);
    let mut found = parse_changed_paths(&raw);
    found.sort();
    assert_eq!(found, [OWN, moved]);
    assert_eq!(select(root, &raw, &["solomons-sword"]), "run=true");
    assert_eq!(select(root, &raw, &["the-wip-tally"]), "run=true");
}

#[test]
fn main_release_pending_and_malformed_input() {
    let scratch = engines();
    let root = scratch.path();
    let raw = format!("{OTHER}\0");
    assert_eq!(
        select(root, raw.as_bytes(), &["solomons-sword"]),
        "run=false"
    );
    assert_eq!(
        select(root, raw.as_bytes(), &["solomons-sword", "--on-main"]),
        "run=true"
    );
    git(
        root,
        &["-c", "tag.gpgSign=false", "tag", "solomons-sword/v1.2.3"],
    );
    assert_eq!(
        select(root, raw.as_bytes(), &["--on-main", "solomons-sword"]),
        "run=false"
    );
    for malformed in [&b""[..], b"unterminated", b"bad\xff\0", b"valid\0\0"] {
        assert_eq!(select(root, malformed, &["solomons-sword"]), "run=true");
        assert_eq!(
            select(root, malformed, &["solomons-sword", "--on-main"]),
            "run=true"
        );
    }
}

#[test]
fn a_version_is_read_from_the_project_or_a_crate_without_one() {
    let scratch = TempDir::new().unwrap();
    let root = scratch.path();
    for quoted in ["\"1.2.3\"", "'1.2.3'"] {
        write(
            root,
            "packages/demo/pyproject.toml",
            &format!(
                "[build-system]\r\nrequires = [\"setuptools\"]\r\n\r\n[project]\r\nname = \"demo\"\r\nversion = {quoted}\r\n"
            ),
        );
        assert_eq!(project_version("demo", root), Ok("1.2.3".into()));
    }
    // A crate with no pyproject.toml takes its [package] version.
    write(
        root,
        "packages/crate/Cargo.toml",
        "[package]\nname = \"crate\"\nversion = \"0.4.0\"\n\n[dependencies]\n",
    );
    assert_eq!(project_version("crate", root), Ok("0.4.0".into()));
    assert_eq!(
        release_pending("crate", &["crate/v0.4.0".into()], root),
        Ok(false)
    );
    assert_eq!(
        release_pending("crate", &["crate/v0.0.0".into()], root),
        Ok(true)
    );
    let none = Err(Stop::Failed("demo: no static package version".into()));
    for text in [
        "[project]\nname = \"demo\"\n[tool]\nversion = \"1\"\n",
        "[project]\nversion = \"1'\n",
        "[project]\nversion = 1\n",
        "[tool]\nversion = \"1\"\n",
        "[project]",
    ] {
        write(root, "packages/demo/pyproject.toml", text);
        assert_eq!(project_version("demo", root), none, "{text}");
    }
    let missing = project_version("absent", root).unwrap_err();
    assert!(
        matches!(missing, Stop::Failed(why) if why.starts_with("packages/absent/pyproject.toml: "))
    );
    assert!(release_pending("absent", &[], root).is_err());
}

#[test]
fn what_it_cannot_read_stops_it() {
    // Not a repository: git tag fails, so --on-main cannot tell.
    let scratch = TempDir::new().unwrap();
    let raw = format!("{OTHER}\0");
    let (code, out, err) = select_with(
        scratch.path(),
        raw.as_bytes(),
        &["solomons-sword", "--on-main"],
    );
    assert_eq!((code, out.as_str()), (1, ""));
    assert!(err.starts_with("ci-tools: git tag: "), "{err}");
    // A repository whose package has no version.
    let scratch = engines();
    write(
        scratch.path(),
        "packages/solomons-sword/pyproject.toml",
        "[project]\n",
    );
    let (code, _, err) = select_with(
        scratch.path(),
        raw.as_bytes(),
        &["solomons-sword", "--on-main"],
    );
    assert_eq!(
        (code, err.as_str()),
        (1, "ci-tools: solomons-sword: no static package version\n")
    );
    // A tag that is not UTF-8.
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        let name = std::ffi::OsStr::from_bytes(b"solomons-sword/v\xff");
        let done = Command::new("git")
            .arg("tag")
            .arg(name)
            .current_dir(scratch.path())
            .env("GIT_COMMITTER_NAME", "t")
            .env("GIT_COMMITTER_EMAIL", "t@example.invalid")
            .status()
            .unwrap();
        // Where the file system refuses the name, the missing version stops it.
        let (code, _, err) = select_with(
            scratch.path(),
            raw.as_bytes(),
            &["solomons-sword", "--on-main"],
        );
        let expected = if done.success() {
            "ci-tools: git tag: "
        } else {
            "ci-tools: solomons-sword: no static package version\n"
        };
        assert_eq!((code, err.starts_with(expected)), (1, true), "{err}");
    }
}

#[test]
fn closed_streams_fail() {
    let scratch = engines();
    let args = ["solomons-sword".to_owned()];
    let mut err = Vec::new();
    assert_eq!(
        package::run(
            scratch.path(),
            &args,
            &mut Closed,
            &mut Vec::new(),
            &mut err
        ),
        1
    );
    assert_eq!(String::from_utf8(err).unwrap(), "ci-tools: stdin: closed\n");
    let mut err = Vec::new();
    assert_eq!(
        package::run(scratch.path(), &args, &mut &b""[..], &mut Closed, &mut err),
        1
    );
    assert_eq!(
        String::from_utf8(err).unwrap(),
        "ci-tools: stdout: closed\n"
    );
}

#[test]
fn the_repository_selects_through_the_command() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_ci-tools"))
        .args(["select-package", "solomons-sword"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    std::io::Write::write_all(child.stdin.as_mut().unwrap(), b"README.md\0").unwrap();
    let done = child.wait_with_output().unwrap();
    assert_eq!(
        (done.status.code(), done.stdout.as_slice()),
        (Some(0), &b"run=true\n"[..])
    );
}

/// Written out rather than read from `SHARED_PATHS`, so dropping a root policy
/// file from that list fails here: a change to it alone would skip every gate.
#[test]
fn root_policy_changes_run_every_engine() {
    let shared = [
        "AGENTS.md",
        "CONTRIBUTING.md",
        "README.md",
        "SECURITY.md",
        "IMPORTS.md",
        ".editorconfig",
        ".gitignore",
        ".mailmap",
        ".gitattributes",
        ".github/workflows/ci.yml",
        "pyproject.toml",
        "uv.lock",
        "justfile",
    ];
    for package in PACKAGES {
        for path in shared {
            assert!(should_run(package, &[path.to_owned()]), "{package} {path}");
        }
    }
}

#[test]
fn release_workflows_skip_package_gates_whilst_non_release_workflows_run() {
    let wf = ".github/workflows/release-gst-review.yml".to_owned();
    assert!(!should_run("lodgment-calendar", std::slice::from_ref(&wf)));
    assert!(should_run(
        "lodgment-calendar",
        &[".github/workflows/release-lodgment-calendar.yml".to_owned()]
    ));
    assert!(should_run(
        "lodgment-calendar",
        &[".github/workflows/release-.yml".to_owned()]
    ));
    assert!(should_run(
        "lodgment-calendar",
        &[".github/workflows/release-foo/bar.yml".to_owned()]
    ));
    assert!(should_run(
        "lodgment-calendar",
        &[".github/workflows/release-foo.yaml".to_owned()]
    ));
    assert!(should_run(
        "lodgment-calendar",
        &[".github/workflows/release-a/../ci.yml".to_owned()]
    ));
    assert!(should_run(
        "lodgment-calendar",
        &[wf, "packages/lodgment-calendar/pyproject.toml".to_owned()]
    ));
    assert!(should_run(
        "lodgment-calendar",
        &[".github/workflows/ci.yml".to_owned()]
    ));
}

/// The release check over the repository's own engines: each version reads,
/// and only its own tag ends the wait.
#[test]
fn an_untagged_version_runs_on_every_main_push() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let semver = regex::Regex::new(r"^\d+\.\d+\.\d+").unwrap();
    for package in PACKAGES {
        let version = project_version(package, &root).unwrap();
        assert!(semver.is_match(&version), "{package} {version}");
        let pending = |tag: &str| release_pending(package, &[tag.to_owned()], &root).unwrap();
        assert!(release_pending(package, &[], &root).unwrap(), "{package}");
        assert!(pending(&format!("{package}/v0.0.0")), "{package}");
        assert!(!pending(&format!("{package}/v{version}")), "{package}");
    }
}

/// `PACKAGES` is every folder under packages/ but the rates dataset, so the
/// cases that walk it reach every engine, as the root tests' list did.
#[test]
fn the_engine_list_follows_the_packages_folder() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages");
    let mut found: Vec<String> = std::fs::read_dir(root)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| name != "au-tax-rates-data")
        .collect();
    found.sort();
    assert_eq!(found, PACKAGES);
}

/// A change inside one engine runs that engine alone, and a change to an
/// application alone runs none, since no engine depends on one.
#[test]
fn a_change_to_one_engine_does_not_run_another() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let apps: Vec<String> = std::fs::read_dir(root.join("apps"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    for package in PACKAGES {
        let siblings: Vec<String> = PACKAGES
            .iter()
            .filter(|other| **other != package)
            .map(|other| format!("packages/{other}/engine.py"))
            .collect();
        assert!(should_run(
            package,
            &[format!("packages/{package}/engine.py")]
        ));
        assert!(!should_run(package, &siblings), "{package}");
        for app in &apps {
            assert!(
                !should_run(package, &[format!("apps/{app}/module.py")]),
                "{package} {app}"
            );
        }
    }
}

/// A dispatch, a new branch and a force push give no list of changed paths:
/// selection fails open rather than skip a gate.
#[test]
fn an_unknown_comparison_point_runs_every_gate() {
    for package in PACKAGES {
        assert!(should_run(package, &[]), "{package}");
    }
}

/// Each Rust engine's release version is the one its Cargo.toml declares.
#[test]
fn component_and_root_routing_takes_the_cargo_version() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for package in PACKAGES {
        let directory = root.join("packages").join(package);
        if directory.join("pyproject.toml").is_file() {
            continue;
        }
        let text = std::fs::read_to_string(directory.join("Cargo.toml")).unwrap();
        let cargo: toml::Table = toml::from_str(&text).unwrap();
        assert_eq!(
            project_version(package, &root).unwrap(),
            cargo["package"]["version"].as_str().unwrap(),
            "{package}"
        );
    }
}

#[test]
fn anneal_paths_skip_package_gates_and_fail_closed_on_traversal() {
    for package in PACKAGES {
        assert!(
            !should_run(
                package,
                &[
                    ".github/workflows/anneal.yml".into(),
                    "verify/anneal/run-anneal.sh".into(),
                ]
            ),
            "{package}"
        );
        assert!(
            should_run(package, &[".github/workflows/anneal.yml/../ci.yml".into()]),
            "{package}"
        );
        assert!(
            should_run(
                package,
                &[format!("verify/anneal/../packages/{package}/src/lib.rs")]
            ),
            "{package}"
        );
        for fail_closed in [
            ".github/workflows/anneal.yaml",
            ".github/workflows/anneal.yml.bak",
            "verify/anneal/./Proof.lean",
        ] {
            assert!(
                should_run(package, &[fail_closed.into()]),
                "{package}: {fail_closed}"
            );
        }
        assert!(
            should_run(
                package,
                &[
                    ".github/workflows/anneal.yml".into(),
                    format!("packages/{package}/src/lib.rs"),
                ]
            ),
            "{package}"
        );
    }
}
