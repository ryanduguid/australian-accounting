// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! The branches the other suites leave untaken: the argparse port's
//! sub-command bookkeeping and tie-break, `Exc::traceback` with no message,
//! `datetime.fromisoformat` rolling 24:00 into a new year, a zero URL port,
//! lowercasing a sigma that is not final, the `re` port's duplicate class
//! members, nested lookbehinds and cased ranges, and drift comparison of
//! repeated or duplicated listings.
use std::sync::Once;

use lodgeit_calculator_adapter::argparse::{
    Action, Exit, Get, Kind, Namespace, Parser, Value, format_help,
};
use lodgeit_calculator_adapter::argtheme::PLAIN;
use lodgeit_calculator_adapter::contract::{self, Contract};
use lodgeit_calculator_adapter::pydatetime::datetime_fromisoformat;
use lodgeit_calculator_adapter::pyjson::{self, Json};
use lodgeit_calculator_adapter::pyops::Exc;
use lodgeit_calculator_adapter::pypath::PyPath;
use lodgeit_calculator_adapter::pyurl;
use lodgeit_calculator_adapter::sre;

fn setup() {
    static ONCE: Once = Once::new();
    // SAFETY: every test in this file sets the same values before reading any,
    // and std's environment functions hold a lock.
    ONCE.call_once(|| unsafe {
        std::env::set_var("PYTHON_COLORS", "0");
        std::env::set_var("COLUMNS", "80");
        std::env::set_var("LINES", "24");
    });
}

fn args(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| s.to_string()).collect()
}

fn parse(p: &Parser, items: &[&str]) -> Namespace {
    setup();
    match p.parse(&args(items)) {
        Ok(ns) => ns,
        Err(exit) => panic!("{items:?} was refused: {exit:?}"),
    }
}

fn pts(text: &str) -> Vec<u32> {
    text.chars().map(u32::from).collect()
}

fn text(points: &[u32]) -> String {
    points.iter().filter_map(|&cp| char::from_u32(cp)).collect()
}

#[test]
fn a_sub_command_added_to_a_parser_without_the_slot_is_kept_but_offers_no_choice() {
    let p = Parser::new("prog").sub("run", None, |s| s);
    assert!(p.actions.iter().all(|a| a.kind != Kind::Parsers));
    assert_eq!(p.subparsers.len(), 1);
    assert_eq!(p.subparsers[0].0, "run");
    assert_eq!(p.subparsers[0].2.prog, "prog run");
}

#[test]
fn a_sub_command_without_help_text_gets_no_row_of_its_own() {
    setup();
    let p = Parser::new("prog")
        .subcommands("command")
        .sub("run", None, |s| s)
        .sub("stop", Some("stop it"), |s| s);
    let help = format_help(&p, &PLAIN);
    assert!(help.contains("  {run,stop}"), "{help}");
    assert!(help.contains("    stop  "), "{help}");
    assert!(!help.contains("    run"), "{help}");
}

#[test]
fn an_append_option_given_several_values_keeps_only_single_strings() {
    // The port's `append` holds strings; Python would hold the list.
    let p = Parser::new("prog").arg(Action::append("--n", Value::None).one_or_more());
    let ns = parse(&p, &["--n", "1", "2"]);
    assert_eq!(ns.list("n"), Vec::<String>::new());
    assert!(ns.contains_key("n"));
}

#[test]
fn equally_close_choices_suggest_the_greater_name_not_the_later_one() {
    setup();
    let p = Parser::new("prog")
        .subcommands("command")
        .sub("abd", None, |s| s)
        .sub("abc", None, |s| s);
    let Err(Exit::Error(text)) = p.parse(&args(&["abe"])) else {
        panic!("an unknown sub-command is refused")
    };
    assert!(
        text.ends_with(
            "prog: error: argument command: invalid choice: 'abe', maybe you meant 'abd'? \
             (choose from 'abd', 'abc')\n"
        ),
        "{text}"
    );
}

#[test]
fn a_traceback_without_a_message_names_only_the_class() {
    let error = Exc {
        class: "KeyError",
        text: Vec::new(),
        notes: Vec::new(),
    };
    assert_eq!(
        error.traceback(),
        "Traceback (most recent call last):\nKeyError\n"
    );
}

#[test]
fn hour_24_on_a_month_end_rolls_into_the_next_month_and_a_year_end_into_the_next_year() {
    for (given, expected) in [
        ("2026-10-31T24:00", "2026-11-01"),
        ("2026-12-31T24:00", "2027-01-01"),
    ] {
        let parsed = datetime_fromisoformat(&pts(given)).expect("hour 24 is allowed");
        assert_eq!(parsed.date.isoformat(), expected, "{given}");
    }
}

#[test]
fn a_url_port_of_only_zeros_is_port_zero() {
    assert_eq!(pyurl::port("host:0"), Ok(Some(0)));
    assert_eq!(pyurl::port("host:000"), Ok(Some(0)));
}

#[test]
fn a_sigma_before_more_text_is_lowercased_to_the_medial_form() {
    // Final sigma needs no cased letter after it; here one follows.
    assert_eq!(
        text(&sre::str_lower(&pts("\u{391}\u{3a3}\u{391}"))),
        "\u{3b1}\u{3c3}\u{3b1}"
    );
    assert_eq!(
        text(&sre::str_lower(&pts("\u{391}\u{3a3}"))),
        "\u{3b1}\u{3c2}"
    );
}

#[test]
fn a_class_naming_a_member_twice_matches_as_with_it_once() {
    let p = sre::compile_str("[aa]b", 0);
    assert_eq!(
        p.fullmatch(&pts("ab")).map(|m| m.span(0)),
        Some(Some((0, 2)))
    );
    assert!(p.fullmatch(&pts("bb")).is_none());
}

#[test]
fn a_lookbehind_inside_a_lookbehind_is_allowed() {
    let p = sre::compile_str("(?<=(?<=a)b)c", 0);
    assert_eq!(p.search(&pts("abc")).map(|m| m.span(0)), Some(Some((2, 3))));
    assert!(p.search(&pts("xbc")).is_none());
}

#[test]
fn an_ignore_case_range_after_a_cased_literal_still_matches_both_cases() {
    // IGNORECASE is 2.
    let p = sre::compile_str("[xa-c]", 2);
    for found in ["x", "X", "b", "B"] {
        assert!(p.fullmatch(&pts(found)).is_some(), "{found}");
    }
    assert!(p.fullmatch(&pts("d")).is_none());
}

fn drift_contract(calculators: &str) -> Contract {
    Contract {
        provider: Json::str("p"),
        snapshot_id: Json::str("s1"),
        read_at: Json::str("t"),
        read_by: Json::str("r"),
        calculators: pyjson::loads_standard(calculators).expect("valid JSON"),
        response_contract: Json::Object(Vec::new()),
        openapi_input_schemas: None,
        notes: Vec::new(),
        sha256: String::new(),
        path: PyPath::new("x.json"),
    }
}

fn compare(contract: &Contract, listing: &str) -> Vec<String> {
    let Json::Array(entries) = pyjson::loads_standard(listing).expect("valid JSON") else {
        panic!("a listing is an array")
    };
    contract::compare(contract, &entries)
        .expect("a comparison")
        .iter()
        .map(|finding| text(finding))
        .collect()
}

#[test]
fn a_calc_uri_listed_three_times_is_reported_at_each_repeat() {
    let contract = drift_contract(r#"{"c": {"supported_periods": ["p1"]}}"#);
    let found = compare(
        &contract,
        r#"[{"calc_uri": "c", "supported_periods": ["p1"]},
            {"calc_uri": "c", "supported_periods": ["p1"]},
            {"calc_uri": "c", "supported_periods": ["p1"]}]"#,
    );
    let repeats: Vec<&String> = found
        .iter()
        .filter(|finding| finding.contains("more than once"))
        .collect();
    assert_eq!(repeats.len(), 2, "{found:?}");
    assert!(repeats[0].contains("again at entry 1"), "{found:?}");
    assert!(repeats[1].contains("again at entry 2"), "{found:?}");
}

#[test]
fn a_period_listed_twice_counts_once() {
    let contract = drift_contract(r#"{"c": {"supported_periods": ["p1", "p1"]}}"#);
    assert_eq!(
        compare(
            &contract,
            r#"[{"calc_uri": "c", "supported_periods": ["p1", "p1"]}]"#
        ),
        Vec::<String>::new()
    );
}
