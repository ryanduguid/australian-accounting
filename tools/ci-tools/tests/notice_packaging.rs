// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Verify every Python distribution declares its licence and notice files.
//!
//! Replaces `tests/test_release_checks.py`.

mod common;

use std::fs;
use std::path::PathBuf;

use regex::Regex;

fn component_dirs() -> Vec<PathBuf> {
    let root = common::repo();
    let mut dirs = Vec::new();
    for parent in ["packages", "apps"] {
        for entry in fs::read_dir(root.join(parent)).expect("read component parent dir") {
            let dir = entry.expect("component dir entry").path();
            if dir.is_dir() && dir.join("pyproject.toml").is_file() {
                dirs.push(dir);
            }
        }
    }
    dirs.sort();
    dirs
}

#[test]
fn every_component_declares_its_licence_files() {
    let list_re = Regex::new(r"(?m)^license-files\s*=\s*\[(.*?)\]").expect("valid list regex");
    let item_re = Regex::new(r#""([^"]+)""#).expect("valid item regex");
    let dirs = component_dirs();
    assert!(!dirs.is_empty());
    for component in dirs {
        let name = component
            .file_name()
            .expect("component dir name")
            .to_string_lossy();
        let text = fs::read_to_string(component.join("pyproject.toml"))
            .expect("read component pyproject.toml");
        let cap = list_re
            .captures(&text)
            .unwrap_or_else(|| panic!("{name}: no license-files"));
        let declared: Vec<String> = item_re
            .captures_iter(&cap[1])
            .map(|c| c[1].to_owned())
            .collect();
        assert!(declared.iter().any(|f| f == "LICENSE"), "{name}");
        for file in &declared {
            assert!(component.join(file).is_file(), "{name}: {file}");
        }
        if component.join("NOTICE").is_file() {
            assert!(
                declared.iter().any(|f| f == "NOTICE"),
                "{name}: NOTICE not packaged"
            );
            let manifest = component.join("MANIFEST.in");
            if manifest.is_file() {
                assert!(
                    fs::read_to_string(&manifest)
                        .expect("read component MANIFEST.in")
                        .contains("include NOTICE"),
                    "{name}: NOTICE missing from sdist"
                );
            }
        }
    }
}
