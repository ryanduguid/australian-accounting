// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Embed the bundled reviewed rate records, the same files the Python server reads,
//! keyed by each record's canonical JSON `id` rather than its filename.
use std::{collections::BTreeMap, env, fs, path::Path};

fn read_json_string(bytes: &[u8], start: usize, filename: &str) -> (String, usize) {
    assert_eq!(bytes[start], b'"', "{filename}: expected JSON string");
    let mut i = start + 1;
    let mut out = String::new();
    while i < bytes.len() {
        match bytes[i] {
            b'"' => return (out, i + 1),
            b'\\' => {
                i += 1;
                assert!(i < bytes.len(), "{filename}: unterminated escape");
                out.push(bytes[i] as char);
                i += 1;
            }
            b => {
                out.push(b as char);
                i += 1;
            }
        }
    }
    panic!("{filename}: unterminated JSON string");
}

fn validate_id(id: &str, filename: &str) {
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
}

fn extract_id(text: &str, filename: &str) -> String {
    let bytes = text.as_bytes();
    let mut i = 0usize;
    let mut depth = 0usize;
    while i < bytes.len() {
        match bytes[i] {
            b'{' => {
                depth += 1;
                i += 1;
            }
            b'}' => {
                depth -= 1;
                i += 1;
            }
            b'"' => {
                let (token, next) = read_json_string(bytes, i, filename);
                i = next;
                if depth == 1 && token == "id" {
                    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                        i += 1;
                    }
                    if i < bytes.len() && bytes[i] == b':' {
                        i += 1;
                        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                            i += 1;
                        }
                        let (id, _) = read_json_string(bytes, i, filename);
                        validate_id(&id, filename);
                        return id;
                    }
                }
            }
            _ => i += 1,
        }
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
