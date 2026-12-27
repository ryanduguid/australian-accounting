// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use super::*;

#[cfg(all(unix, not(target_os = "macos")))]
use std::os::unix::ffi::OsStringExt;

// APFS refuses a file name that is not UTF-8 (EILSEQ), so macOS cannot hold the names.
#[cfg(all(unix, not(target_os = "macos")))]
#[test]
fn invalid_filename_bytes_cannot_alias_a_unicode_citation() {
    let tree = Tree(scratch("native-mcp-filename"));
    assert!(!tree.0.exists());
    fs::create_dir(&tree.0).unwrap();
    let context = edge_context(tree.0.clone());
    fs::write(tree.0.join("safe.md"), "GST safe").unwrap();
    fs::write(
        tree.0
            .join(std::ffi::OsString::from_vec(b"\xff.txt".to_vec())),
        "Unrelated file",
    )
    .unwrap();
    assert_eq!(
        library::search(&context, "GST", 5, 0).unwrap()["matches"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    fs::write(tree.0.join("\u{fffd}.md"), "GST Unicode name").unwrap();
    fs::write(
        tree.0
            .join(std::ffi::OsString::from_vec(b"\xff.md".to_vec())),
        "GST invalid byte name",
    )
    .unwrap();
    assert_eq!(
        library::search(&context, "GST", 5, 0).unwrap_err(),
        "Library paths must use Unicode names."
    );
    assert_eq!(
        library::census(&context).unwrap_err(),
        "Library paths must use Unicode names."
    );
}

#[test]
fn a_library_excerpt_keeps_the_whole_line_or_refuses_it() {
    let text = "é".repeat(12_000);
    let lines = [text.clone(), format!("{text}x")];
    let first = library::excerpt("act.md", &lines, "digest", 1, 2).unwrap();
    assert_eq!(first["text"], text);
    assert_eq!(first["end_line"], 1);
    let error = library::excerpt("act.md", &lines, "digest", 2, 1).unwrap_err();
    assert!(error.contains("exceeds 12000 characters"));
}

/// CPython 3.15's texts for these lines (B-1 receipts, utf8_messages.py), read from one file.
#[test]
fn a_line_that_is_not_utf8_reports_pythons_decode_error() {
    let tree = Tree(scratch("native-mcp-utf8"));
    fs::create_dir(&tree.0).unwrap();
    let first = |raw: &[u8]| {
        let path = tree.0.join("lines.jsonl");
        fs::write(&path, raw).unwrap();
        Lines::open(&path)
            .unwrap()
            .find_map(Result::err)
            .unwrap()
            .to_string()
    };
    for (raw, text) in broken_utf8() {
        assert_eq!(
            first(raw),
            format!("'utf-8' codec can't decode {text}"),
            "{raw:?}"
        );
    }
}

fn broken_utf8() -> Vec<(&'static [u8], &'static str)> {
    vec![
        (
            &b"\xff\n"[..],
            "byte 0xff in position 0: invalid start byte",
        ),
        (
            b"ok\xe2\x82A\n",
            "bytes in position 2-3: invalid continuation byte",
        ),
        (
            b"\xe2A\n",
            "byte 0xe2 in position 0: invalid continuation byte",
        ),
        (
            b"\xf0\x80\n",
            "byte 0xf0 in position 0: invalid continuation byte",
        ),
        (b"\xc0\n", "byte 0xc0 in position 0: invalid start byte"),
        (
            b"\xe2\x82\n",
            "bytes in position 0-1: invalid continuation byte",
        ),
        (
            b"ab\xe2\x82",
            "bytes in position 0-1: unexpected end of data",
        ),
        (
            b"\xed\xa0\x80\n",
            "byte 0xed in position 0: invalid continuation byte",
        ),
        (
            b"a\r\nb\rc\n\xff\n",
            "byte 0xff in position 7: invalid start byte",
        ),
    ]
}
