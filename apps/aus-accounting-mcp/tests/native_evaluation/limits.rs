// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use super::*;

#[test]
fn scoring_limits_the_depth_of_nested_arguments() {
    let temp = Temp::new();
    let record = temp.0.join("record.json");
    let path = record.to_str().unwrap();
    for depth in [600, 990, 1_001] {
        let text = format!(
            r#"{{"unknown-rate":{{"calls":[{{"name":"get_div7a_benchmark_rate","arguments":{{"value":{}1{}}}}}],"answer":"UNKNOWN"}}}}"#,
            "[".repeat(depth),
            "]".repeat(depth)
        );
        fs::write(&record, text).unwrap();
        let output = run(&["score", path]);
        if depth < 1_000 {
            assert!(
                output.status.success(),
                "depth {depth}: {:?}",
                output.stderr
            );
            assert!(
                String::from_utf8(output.stdout)
                    .unwrap()
                    .contains("calls differ (arguments, order or count)")
            );
            assert!(output.stderr.is_empty());
        } else {
            assert_eq!(output.status.code(), Some(2));
            assert!(output.stdout.is_empty());
            assert!(
                String::from_utf8(output.stderr)
                    .unwrap()
                    .contains("1,000 containers")
            );
        }
    }
}

#[test]
fn reference_refuses_document_type_declarations() {
    let temp = Temp::new();
    let record = temp.0.join("record.json");
    let path = record.to_str().unwrap();
    // Refuse entity amplification before parsing/expansion, independently of
    // roxmltree's per-entity recursion guards and regardless of scoring result.
    let reference = temp.0.join("expanded.xml");
    fs::write(&reference, format!("<!DOCTYPE questions [<!ENTITY a '{}'>]><questions><qa_pair id='x'><question>Q</question><calls>[]</calls><answer>{}</answer></qa_pair></questions>", "a".repeat(4_096), "&a;".repeat(4_096))).unwrap();
    fs::write(&record, "{}").unwrap();
    let output = run(&["--reference", reference.to_str().unwrap(), "score", path]);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8(output.stderr).unwrap().contains("DTD"));
}

#[test]
fn recording_errors_precede_missing_reference_errors() {
    let temp = Temp::new();
    let record = temp.0.join("record.json");
    let path = record.to_str().unwrap();
    // Bad recordings are rejected before an unavailable custom reference.
    fs::write(&record, "null").unwrap();
    let output = run(&[
        "--reference",
        temp.0.join("missing.xml").to_str().unwrap(),
        "score",
        path,
    ]);
    assert_eq!(
        String::from_utf8(output.stderr).unwrap(),
        "invalid recording: recording must be an object keyed by question id\n"
    );
    // A valid recording then fails on the unavailable custom reference, writing no score.
    fs::write(&record, "{}").unwrap();
    let output = run(&[
        "--reference",
        temp.0.join("missing.xml").to_str().unwrap(),
        "score",
        path,
    ]);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.starts_with("invalid recording: "), "{stderr}");
    assert!(!stderr.contains("recording must be"), "{stderr}");
}

#[test]
fn large_nested_values_use_borrowed_tokens_and_bounded_work() {
    let temp = Temp::new();
    let record = temp.0.join("record.json");
    for (depth, bytes, expected_exit) in [
        (800, 1_048_576, 0),
        (995, 1_048_576, 0),
        (600, 2_097_152, 2),
    ] {
        let text = format!(
            r#"{{"unknown-rate":{{"calls":[{{"name":"get_div7a_benchmark_rate","arguments":{{"value":{}"{}"{}}}}}],"answer":"UNKNOWN"}}}}"#,
            "[".repeat(depth),
            "a".repeat(bytes),
            "]".repeat(depth)
        );
        fs::write(&record, text).unwrap();
        let output = run(&["score", record.to_str().unwrap()]);
        assert_eq!(
            output.status.code(),
            Some(expected_exit),
            "depth {depth}: {:?}",
            output.stderr
        );
        if expected_exit == 0 {
            assert!(output.stderr.is_empty());
            assert!(
                String::from_utf8(output.stdout)
                    .unwrap()
                    .contains("calls differ (arguments, order or count)")
            );
        } else {
            assert!(output.stdout.is_empty());
            assert!(
                String::from_utf8(output.stderr)
                    .unwrap()
                    .contains("cumulative parsing work")
            );
        }
    }
}

fn check_depth(
    reference: &Path,
    path: &str,
    shape: (&str, &str, &str, usize),
    depth: usize,
    bounded: bool,
) {
    let (prefix, open, inner, _) = shape;
    let xml = format!(
        "<questions><qa_pair id='x'><question>Q{prefix}{}{inner}{}</question><calls>[]</calls><answer>A</answer></qa_pair></questions>",
        open.repeat(depth),
        "</a>".repeat(depth)
    );
    fs::write(reference, xml).unwrap();
    for (command, exit) in [("questions", 1), ("score", 2)] {
        let mut args = vec!["--reference", reference.to_str().unwrap()];
        args.push(command);
        if command == "score" {
            args.push(path);
        }
        let output = run(&args);
        if bounded {
            assert_eq!(
                output.status.code(),
                Some(exit),
                "{prefix}{open}{inner} depth {depth} {command}: {:?}",
                output.stderr
            );
            assert!(output.stdout.is_empty());
            assert!(
                String::from_utf8(output.stderr)
                    .unwrap()
                    .contains("1,000 nested elements"),
                "{prefix}{open}{inner} depth {depth} {command}"
            );
        } else {
            assert!(
                output.status.success(),
                "{prefix}{open}{inner} depth {depth} {command}: {:?}",
                output.stderr
            );
            assert!(output.stderr.is_empty());
        }
    }
}

#[test]
fn deeply_nested_reference_xml_is_bounded() {
    // roxmltree parses recursively per element; the reference scan must refuse
    // excessive nesting instead of exhausting the stack. Total nesting is the
    // questions/qa_pair/question wrappers plus the chain, so 3 + depth.
    let temp = Temp::new();
    let record = temp.0.join("record.json");
    fs::write(&record, "{}").unwrap();
    let path = record.to_str().unwrap();
    let reference = temp.0.join("deep.xml");
    // No construct may end earlier in the scan than in roxmltree and expose an
    // inner "</" or a false opener: a quoted "/>" or '>' in an attribute value,
    // a '>' inside a processing instruction (also hiding a fake CDATA opener),
    // or a comment opening with "<!-->". roxmltree enters an empty leaf too,
    // so it is one more level. Each shape is (prefix, opener, innermost, the
    // deepest accepted chain).
    let shapes = [
        ("", "<a>", "", 997),
        ("", "<a b=\"/>\">", "", 997),
        ("", "<a b='x>/'>", "", 997),
        ("", "<a><?p > </a>?>", "", 997),
        ("", "<a><!--> </a> -->", "", 997),
        ("<?p > <![CDATA[?>", "<a>", "<![CDATA[]]>", 997),
        ("", "<a>", "<leaf/>", 996),
    ];
    for shape in shapes {
        let deepest = shape.3;
        for (depth, bounded) in [
            (deepest, false),
            (deepest + 1, true),
            (2_000, true),
            (100_000, true),
        ] {
            check_depth(&reference, path, shape, depth, bounded);
        }
    }
}

#[test]
fn score_matches_the_python_integer_digit_limit() {
    let temp = Temp::new();
    // CPython's json.loads refuses an integer over 4,300 digits
    // (sys.int_info.default_max_str_digits); 4,300 digits still read.
    let record = temp.0.join("long.json");
    for (digits, refused) in [(4_300, false), (4_301, true)] {
        fs::write(&record, format!(r#"{{"x": {}}}"#, "1".repeat(digits))).unwrap();
        let output = run(&["score", record.to_str().unwrap()]);
        let error = String::from_utf8(output.stderr).unwrap();
        assert_eq!(
            error.contains("JSON integer exceeds 4,300 digits"),
            refused,
            "{error}"
        );
        if refused {
            assert_eq!(output.status.code(), Some(2), "{error}");
            assert!(output.stdout.is_empty());
        }
    }
}
