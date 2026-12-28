// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Embed the bundled reviewed rate records, the same files the Python server reads,
//! keyed by each record's canonical JSON `id` rather than its filename.
use std::{collections::BTreeMap, env, fs, path::Path};

#[path = "rate_id.rs"]
mod rate_id;

#[cfg(test)]
pub(super) use rate_id::extract_id;

pub(crate) fn embed(folder: &Path) {
    println!("cargo::rerun-if-changed={}", folder.display());
    let mut entries: BTreeMap<String, String> = BTreeMap::new();
    for entry in fs::read_dir(folder).expect("rate_records folder") {
        let name = entry
            .expect("rate record entry")
            .file_name()
            .into_string()
            .unwrap();
        if !name.ends_with(".json") {
            continue;
        }
        let path = folder.join(&name);
        println!("cargo::rerun-if-changed={}", path.display());
        let text = fs::read_to_string(&path).expect("readable UTF-8 rate record");
        let id = rate_id::extract_id(&text).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(
            entries.insert(id.clone(), name.clone()).is_none(),
            "duplicate canonical rate record id {id:?} in {name}"
        );
    }
    let root = env::var("CARGO_MANIFEST_DIR").unwrap().replace('\\', "/");
    let folder_display = folder.display().to_string().replace('\\', "/");
    let items: String = entries
        .iter()
        .map(|(id, name)| {
            format!(
                "    ({id:?}, \"aus-accounting://rates/{id}\", include_str!(\"{root}/{folder_display}/{name}\")),\n",
            )
        })
        .collect();
    let out = Path::new(&env::var("OUT_DIR").unwrap()).join("rate_records.rs");
    fs::write(out, format!("&[\n{items}]\n")).unwrap();
}
