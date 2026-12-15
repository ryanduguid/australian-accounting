// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Embed the bundled reviewed rate records, the same files the Python server reads,
//! keyed by each record's canonical JSON `id` rather than its filename.
use std::{collections::BTreeMap, env, fs, path::Path};

fn extract_id(text: &str, filename: &str) -> String {
    let mut rest = text;
    while let Some(pos) = rest.find("\"id\"") {
        let after_key = rest[pos + 4..].trim_start();
        if let Some(after_colon) = after_key.strip_prefix(':') {
            let after_ws = after_colon.trim_start();
            if let Some(after_quote) = after_ws.strip_prefix('"') {
                let end = after_quote
                    .find('"')
                    .unwrap_or_else(|| panic!("{filename}: unterminated id string"));
                let id = &after_quote[..end];
                assert!(
                    !id.is_empty()
                        && id
                            .bytes()
                            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
                        && !id.starts_with('-')
                        && !id.ends_with('-')
                        && !id.contains("--"),
                    "{filename}: invalid canonical rate record id {id:?}"
                );
                return id.to_owned();
            }
        }
        rest = &rest[pos + 4..];
    }
    panic!("{filename}: missing canonical rate record id");
}

fn main() {
    let folder = Path::new("aus_accounting_mcp/rate_records");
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
        let id = extract_id(&text, &name);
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
