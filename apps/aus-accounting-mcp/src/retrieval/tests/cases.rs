// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use super::super::*;
use super::{Tree, scratch};

/// A variable no test sets: the folder is unconfigured and the doctor's census
/// of the rulings folder says how to set it.
#[test]
fn an_unset_folder_variable_is_unconfigured_for_the_census() {
    let variable = "AUS_ACCOUNTING_COVERAGE_NEVER_SET_ROOT";
    let context = Context::from_env(variable);
    assert!(context.root.is_none());
    assert!(context.limits.is_empty() && !context.denied);
    assert!(context.principal_acts.is_none() && context.fault.is_none());
    let error = census(variable).unwrap_err();
    assert!(
        error.starts_with("Set AUS_ACCOUNTING_RULINGS_ROOT to an authorised "),
        "{error}"
    );
    assert!(error.ends_with(NOT_CONFIGURED), "{error}");
}

#[test]
fn a_tool_outside_retrieval_is_refused_by_name() {
    assert_eq!(
        evaluate("get_div7a_benchmark_rate", &json!({})).unwrap_err(),
        "get_div7a_benchmark_rate: native migration is incomplete; use the existing Python server"
    );
}

#[test]
#[should_panic(expected = "validated corpus tool")]
fn the_corpus_dispatch_takes_only_corpus_tools() {
    let _ = corpus::evaluate(
        &Context::from_env("AUS_ACCOUNTING_COVERAGE_NEVER_SET_ROOT"),
        "read_ato_ruling",
        &json!({}),
    );
}

/// Python's library search reads `*.md` files only: a text file with the same words is not a match.
#[test]
fn library_search_skips_files_that_are_not_markdown() {
    let tree = Tree(scratch("native-mcp-not-markdown"));
    fs::create_dir(&tree.0).unwrap();
    fs::write(tree.0.join("gst.md"), "GST registration").unwrap();
    fs::write(tree.0.join("gst.txt"), "GST registration").unwrap();
    let context = Context {
        root: Some(tree.0.clone()),
        limits: Default::default(),
        denied: false,
        principal_acts: None,
        fault: None,
    };
    let found = library::search(&context, "GST", 5, 0).unwrap();
    let matches = found["matches"].as_array().unwrap();
    assert_eq!(matches.len(), 1, "{found}");
    assert!(matches[0].to_string().contains("gst.md"), "{found}");
}

/// CPython 3.14's `f"{row.get('register_id')!s:.32}"` for each value.
#[test]
fn a_register_id_reads_as_python_formats_it() {
    for (id, expected) in [
        (json!(null), "None".to_owned()),
        (json!(12345), "12345".to_owned()),
        (json!(true), "True".to_owned()),
        (json!([1, "a"]), "[1, 'a']".to_owned()),
        (json!({"k": null}), "{'k': None}".to_owned()),
        (json!("x".repeat(40)), "x".repeat(32)),
    ] {
        assert_eq!(
            as_at::register_id(&json!({"register_id": id})),
            expected,
            "{id}"
        );
    }
    assert_eq!(as_at::register_id(&json!({})), "None");
}

/// Ranking compares keys only, so two hits with one score are equal whatever they hold.
#[test]
fn ranked_hits_with_one_key_are_equal() {
    let first = corpus::Ranked {
        key: 3,
        value: json!({"row_id": "a"}),
    };
    let second = corpus::Ranked {
        key: 3,
        value: json!({"row_id": "b"}),
    };
    assert!(first == second);
    assert!(
        first
            != corpus::Ranked {
                key: 4,
                value: json!({"row_id": "a"})
            }
    );
}
