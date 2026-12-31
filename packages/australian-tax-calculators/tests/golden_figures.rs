// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Golden-figure gate: a change to any file under `tests/data/`, and so to any
//! expected figure kept there, fails until the same change updates that file's
//! digest in `tests/golden_figures.snap`, so every such change is declared by
//! its exact path. Figures written inline in the test targets are not covered.
//! Accept a reviewed change with `cargo test --test golden_figures -- --ignored`.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use sha2::{Digest, Sha256};

const SNAPSHOT: &str = "tests/golden_figures.snap";

fn current_digests() -> BTreeMap<String, String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data");
    fs::read_dir(dir)
        .expect("read tests/data")
        .map(|entry| {
            let path = entry.expect("tests/data entry").path();
            let name = path
                .file_name()
                .and_then(|name| name.to_str())
                .expect("UTF-8 fixture name")
                .to_owned();
            let digest = Sha256::digest(fs::read(&path).expect("read fixture"));
            let hex = digest.iter().map(|byte| format!("{byte:02x}")).collect();
            (name, hex)
        })
        .collect()
}

fn digest_lines() -> Vec<String> {
    current_digests()
        .into_iter()
        .map(|(name, hex)| format!("{hex}  {name}"))
        .collect()
}

#[test]
fn fixture_digests_match_snapshot() {
    let snap = Path::new(env!("CARGO_MANIFEST_DIR")).join(SNAPSHOT);
    let expected: BTreeSet<String> = fs::read_to_string(&snap)
        .expect("read golden_figures.snap")
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(str::to_owned)
        .collect();
    let actual: BTreeSet<String> = digest_lines().into_iter().collect();
    let stale = expected.difference(&actual).map(|l| format!("- {l}"));
    let added = actual.difference(&expected).map(|l| format!("+ {l}"));
    let drift: Vec<String> = stale.chain(added).collect();
    assert!(
        drift.is_empty(),
        "fixture digests differ from {SNAPSHOT}; update it with \
         `cargo test --test golden_figures -- --ignored`:\n{}",
        drift.join("\n")
    );
}

#[test]
#[ignore = "writes tests/golden_figures.snap"]
fn write_the_golden_figures() {
    let snap = Path::new(env!("CARGO_MANIFEST_DIR")).join(SNAPSHOT);
    let text = digest_lines().join("\n") + "\n";
    fs::write(&snap, text).expect("write golden_figures.snap");
}
