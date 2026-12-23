// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Root README, `llms.txt`, `justfile` and `CONTRIBUTING.md` consistency checks.
//!
//! Replaces `tests/test_root_docs.py`.

mod common;

use std::collections::BTreeSet;
use std::fs;
use std::io::ErrorKind;
use std::process::Command;

use regex::Regex;

#[test]
fn root_readme_install_command_matches_application_readme() {
    let re = Regex::new(concat!(
        r"claude mcp add --scope user aus-accounting -- ",
        r"uvx --from 'aus-accounting-mcp==[0-9.]+'",
        r#"(?: --with "australian-tax-calculators==[^"\n]+")? aus-accounting-mcp"#,
    ))
    .expect("valid install-command regex");
    let root_readme = common::read("README.md");
    let app_readme = common::read("apps/aus-accounting-mcp/README.md");
    let root_hits: Vec<&str> = re.find_iter(&root_readme).map(|m| m.as_str()).collect();
    let app_hits: Vec<&str> = re.find_iter(&app_readme).map(|m| m.as_str()).collect();
    assert!(!root_hits.is_empty());
    assert_eq!(root_hits, app_hits);
}

#[test]
fn root_docs_state_the_python_floor_the_package_requires() {
    let pyproject: toml::Table = common::read("apps/aus-accounting-mcp/pyproject.toml")
        .parse()
        .expect("parse apps/aus-accounting-mcp/pyproject.toml");
    let req = pyproject["project"]["requires-python"]
        .as_str()
        .expect("requires-python string");
    let cap = Regex::new(r"^>=(\d+\.\d+)$")
        .expect("valid floor regex")
        .captures(req)
        .expect("requires-python floor format");
    let floor = &cap[1];
    assert!(common::read("README.md").contains(&format!("Python {floor}+")));
    assert!(common::read("llms.txt").contains(&format!("Python {floor} or later")));
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "table-driven root documentation contract test"
)]
fn root_docs_do_not_call_rust_engines_python() {
    let packages: Vec<_> = fs::read_dir(common::repo().join("packages"))
        .expect("read packages dir")
        .map(|entry| entry.expect("packages dir entry").path())
        .collect();
    let both: BTreeSet<String> = packages
        .iter()
        .filter(|p| p.join("Cargo.toml").is_file() && p.join("pyproject.toml").is_file())
        .map(|p| {
            p.file_name()
                .expect("package dir name")
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    assert_eq!(both, BTreeSet::from(["lodgment-calendar".to_owned()]));
    let rust_engines = packages
        .iter()
        .filter(|p| {
            let name = p.file_name().expect("package dir name").to_string_lossy();
            p.join("Cargo.toml").is_file()
                && !matches!(name.as_ref(), "au-tax-rates-data" | "lodgment-calendar")
        })
        .count();
    let python_engines = packages
        .iter()
        .filter(|p| p.join("pyproject.toml").is_file())
        .count();
    assert_eq!((rust_engines, python_engines), (8, 1));
    for name in ["README.md", "llms.txt"] {
        let text = common::read(name)
            .replace("> ", "")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        assert!(
            text.contains("Nine engines (8 in Rust, 1 in Python)"),
            "{name}"
        );
        assert!(
            text.contains(
                "published Python releases of 5 of them and, from 0.10.0, the \
                 `australian-tax-calculators` executable"
            ),
            "{name}"
        );
        assert!(
            text.contains(
                "native build in this repository links the Rust crates of all 6 instead \
                 and is not released yet"
            ),
            "{name}"
        );
    }
}

#[test]
fn just_test_is_the_sum_of_parts_and_refuses_non_crate_dirs() {
    let justfile = common::read("justfile").replace("\r\n", "\n");
    assert!(
        Regex::new(r"(?m)^test: setup rust-test python-test\n\n")
            .expect("valid test target regex")
            .is_match(&justfile)
    );
    assert!(
        Regex::new(r"(?m)^python-test: setup\n")
            .expect("valid python-test target regex")
            .is_match(&justfile)
    );
    assert!(
        Regex::new(r"(?m)^rust-test \*crates:\n")
            .expect("valid rust-test target regex")
            .is_match(&justfile)
    );
    assert!(common::read("CONTRIBUTING.md").contains("just python-test"));

    let mut cmd = Command::new("just");
    cmd.args(["rust-test", "tests"]).current_dir(common::repo());
    #[cfg(windows)]
    if let Ok(where_git) = Command::new("where").arg("git").output()
        && where_git.status.success()
        && let Some(line) = String::from_utf8_lossy(&where_git.stdout).lines().next()
        && let Some(usr_bin) = std::path::Path::new(line.trim())
            .ancestors()
            .skip(1)
            .map(|p| p.join("usr/bin"))
            .find(|p| p.join("cygpath.exe").is_file())
    {
        let existing = std::env::var_os("PATH").unwrap_or_default();
        let mut combined = usr_bin.into_os_string();
        combined.push(";");
        combined.push(existing);
        cmd.env("PATH", combined);
    }
    match cmd.output() {
        Ok(output) => {
            assert!(!output.status.success());
            assert!(
                String::from_utf8_lossy(&output.stderr).contains("no Cargo.toml in tests"),
                "{}",
                String::from_utf8_lossy(&output.stderr)
            );
        }
        Err(err) if err.kind() == ErrorKind::NotFound => {}
        Err(err) => panic!("failed to run just: {err}"),
    }
}
