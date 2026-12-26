// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Golden-figure gate: a change to any file under `tests/data/`, and so to any
//! expected figure kept there, fails until the same change updates that file's
//! digest in `tests/snapshots/golden_figures__fixture_digests.snap`, so every
//! such change is declared by its exact path. Figures written inline in the test
//! targets are not covered. Accept a reviewed change with `cargo insta review`
//! or `INSTA_UPDATE=always cargo test --test golden_figures`.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use sha2::{Digest, Sha256};

#[test]
fn fixture_digests_match_snapshot() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data");
    let digests: BTreeMap<String, String> = fs::read_dir(dir)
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
        .collect();
    let table = digests
        .into_iter()
        .map(|(name, hex)| format!("{hex}  {name}"))
        .collect::<Vec<_>>()
        .join("\n");
    insta::assert_snapshot!("fixture_digests", table);
}
