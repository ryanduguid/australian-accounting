// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! `re.compile` and `re.search` against CPython 3.15.0: error texts and
//! positions, escapes, group names and references, conditional groups,
//! inline flags, ASCII and case-insensitive matching, sets, anchors and
//! greedy, lazy and possessive repeats. Each case is `(pattern, flags,
//! subject)` with CPython's answer: `str(re.error)` or `Class: message` when
//! compiling raises; then `groups N` with no subject, or `re.search`'s span
//! of every group (`-` where a group took no part) or `no match`.
//! `tests/data/cov_a4_sre.py` wrote `tests/data/cov_a4_sre.json`.

use super::*;
use crate::pyjson::{Json, loads_standard};

fn text(points: &[u32]) -> String {
    points
        .iter()
        .map(|&c| char::from_u32(c).unwrap_or(char::REPLACEMENT_CHARACTER))
        .collect()
}

/// The answer as the oracle printed it.
fn answer(pattern: &str, flags: u32, subject: Option<&str>) -> String {
    let compiled = match compile(&pts(pattern), flags) {
        Ok(compiled) => compiled,
        Err(CompileError::Pattern(message)) => return text(&message),
        Err(CompileError::Other(class, message)) => return format!("{class}: {message}"),
    };
    let Some(subject) = subject else {
        return format!("groups {}", compiled.groups);
    };
    let Some(found) = compiled.search(&pts(subject)) else {
        return String::from("no match");
    };
    let span = |i| match found.span(i) {
        Some((a, b)) => format!("{a}-{b}"),
        None => String::from("-"),
    };
    let spans: Vec<String> = (0..=compiled.groups).map(span).collect();
    spans.join(" ")
}

/// The oracle's cases as `(pattern, flags, subject, answer)`; a row of
/// another shape panics.
fn cases() -> Vec<(String, u32, Option<String>, String)> {
    let doc = loads_standard(CASES).expect("case file");
    assert_eq!(doc.at("python").as_str(), Some("3.15.0"));
    let text = |value: &Json| value.as_str().map(str::to_string);
    let all = doc.at("cases");
    let Json::Array(rows) = all else { panic!() };
    let mut cases = Vec::new();
    for case in rows {
        let Json::Array(r) = case else { panic!() };
        assert_eq!(r.len(), 4, "a case row has 4 fields");
        let Json::Int(flags) = &r[1] else { panic!() };
        let flags = u32::try_from(flags).expect("flags");
        cases.push((
            text(&r[0]).expect("pattern"),
            flags,
            text(&r[2]),
            text(&r[3]).expect("answer"),
        ));
    }
    cases
}

#[test]
fn compile_and_search_answer_as_cpython_does() {
    let (got, want): (Vec<String>, Vec<String>) = cases()
        .iter()
        .map(|(pattern, flags, subject, want)| {
            let case = format!("{pattern:?} {flags} {subject:?}");
            let got = answer(pattern, *flags, subject.as_deref());
            (format!("{case} {got}"), format!("{case} {want}"))
        })
        .unzip();
    assert_eq!(got.len(), 157);
    assert_eq!(got, want);
}

#[test]
fn empty_name_is_not_an_identifier() {
    assert!(!is_identifier(&[]));
}

#[test]
#[should_panic(expected = "pattern \"(\"")]
fn compile_str_panics_on_an_invalid_pattern() {
    let _ = compile_str("(", 0);
}

/// The patterns too long for the table, on the deep stack the matcher's
/// callers provide.
#[test]
fn long_patterns_answer_as_cpython_does() {
    std::thread::Builder::new()
        .stack_size(512 << 20)
        .spawn(long_patterns)
        .expect("spawn")
        .join()
        .expect("no panic");
}

fn long_patterns() {
    let digits = format!("a{{{}}}", "1".repeat(5000));
    let limit = "ValueError: Exceeds the limit (4300 digits) for integer string conversion: \
                 value has 5000 digits; use sys.set_int_max_str_digits() to increase the limit";
    assert_eq!(answer(&digits, 0, None), limit);
    let deep = "RecursionError: maximum recursion depth exceeded";
    let groups = format!("{}{}", "(".repeat(500), ")".repeat(500));
    assert_eq!(answer(&groups, 0, None), deep);
    let plain = format!("{}{}", "(?:".repeat(500), ")".repeat(500));
    assert_eq!(answer(&plain, 0, None), deep);
    let conds = format!("(a){}{}", "(?(1)".repeat(1050), ")".repeat(1050));
    assert_eq!(answer(&conds, 0, None), deep);
    let deepest = format!("[a]{}a{}", "(?:".repeat(479), ")".repeat(479));
    assert_eq!(answer(&deepest, 0, Some("aa")), "0-2");
}

#[test]
fn group_limit_and_no_else_conditional_match_cpython() {
    assert!(check_group_limit(MAXGROUPS, MAXGROUPS).is_ok());
    assert_eq!(
        check_group_limit(MAXGROUPS + 1, MAXGROUPS),
        Err(pts("too many groups"))
    );
    assert_eq!(answer("(a)?(?(1)b)", 0, Some("ab")), "0-2 0-1");
    assert_eq!(answer("(a)?(?(1)b)", 0, Some("x")), "0-0 -");
}

const CASES: &str = include_str!("../tests/data/cov_a4_sre.json");

#[test]
fn a_sigma_is_final_only_where_no_cased_letter_follows() {
    let lower = |s: &str| text(&str_lower(&pts(s)));
    assert_eq!(lower("\u{391}\u{3a3}\u{391}"), "\u{3b1}\u{3c3}\u{3b1}");
    assert_eq!(lower("\u{391}\u{3a3}"), "\u{3b1}\u{3c2}");
    assert_eq!(lower("\u{391}\u{3a3}.\u{391}"), "\u{3b1}\u{3c3}.\u{3b1}");
    assert_eq!(lower("\u{391}\u{3a3}."), "\u{3b1}\u{3c2}.");
}

#[test]
fn a_repeated_set_member_still_matches_and_a_nested_lookbehind_parses() {
    // `[aa]` matches the same with or without the dedupe: a no-crash pin only.
    assert_eq!(answer("[aa]", 0, Some("xa")), "1-2");
    assert_eq!(answer("(?<=(?<=a)b)c", 0, Some("abc")), "2-3");
    // The inner lookbehind keeps the outer floor, so `\1` is still refused.
    assert_eq!(
        answer(r"(?<=(a)(?<=b)\1)c", 0, None),
        "cannot refer to group defined in the same lookbehind subpattern at position 15"
    );
}
