// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use lodgment_calendar::{api, holidays};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

#[test]
fn original_unusual_refusal_values_are_escaped_and_preserved() {
    let cases: Value = serde_json::from_str(include_str!("fixtures/refusals.json")).unwrap();
    for case in cases.as_array().unwrap() {
        assert_eq!(
            api::evaluate("due-dates", &case["request"]).unwrap_err(),
            case["error"].as_str().unwrap(),
            "{}",
            case["request"]
        );
    }
}

fn sorted(value: &Value) -> Value {
    match value {
        Value::Object(map) => serde_json::to_value(
            map.iter()
                .map(|(k, v)| (k, sorted(v)))
                .collect::<BTreeMap<_, _>>(),
        )
        .unwrap(),
        Value::Array(items) => items.iter().map(sorted).collect(),
        _ => value.clone(),
    }
}

/// Check both current metadata fields before replaying the original fixture.
const FROZEN: &str = "1.0.0";

fn freeze_check_date(row: &mut Value) {
    assert_eq!(row["source_checked"], "2026-12-23");
    row["source_checked"] = json!("2026-10-31");
}

fn frozen(mut output: Value) -> Value {
    if let Some(version) = output.get_mut("engine_version") {
        assert_eq!(*version, lodgment_calendar::VERSION);
        *version = json!(FROZEN);
        freeze_check_date(&mut output);
        for row in output["obligations"].as_array_mut().expect("obligations") {
            freeze_check_date(row);
        }
    }
    output
}

#[test]
fn original_targeted_contracts() {
    let fixtures: Value =
        serde_json::from_str(include_str!("fixtures/python-contracts.json")).unwrap();
    for (index, case) in fixtures["targeted"].as_array().unwrap().iter().enumerate() {
        let actual = if case["command"] == "roll" {
            holidays::roll(&case["request"])
        } else {
            api::evaluate(case["command"].as_str().unwrap(), &case["request"])
        };
        if let Some(error) = case["error"].as_str() {
            assert_eq!(actual.unwrap_err(), error, "case {index}");
        } else {
            assert_eq!(frozen(actual.unwrap()), case["output"], "case {index}");
        }
    }
}

fn record_calendar(actual: &Value, calendars: &mut Sha256, index: usize) {
    let export = api::to_ics(actual, "").expect("calendar export");
    let unknown: Vec<_> = actual["obligations"]
        .as_array()
        .expect("obligations")
        .iter()
        .filter(|row| row["status"] == "UNKNOWN")
        .collect();
    assert_eq!(export.unknown, unknown, "matrix {index}");
    assert_eq!(export.ics.is_none(), actual["counts"]["DETERMINED"] == 0);
    let bytes = export.ics.as_deref().unwrap_or_default().as_bytes();
    calendars.update((bytes.len() as u64).to_be_bytes());
    calendars.update(bytes);
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[test]
fn original_seeded_and_targeted_fact_calendar_matrix() {
    let fixtures: Value =
        serde_json::from_str(include_str!("fixtures/python-contracts.json")).unwrap();
    assert_eq!(fixtures["matrix"].as_array().unwrap().len(), 17006);
    let mut calendars = Sha256::new();
    let mut current = Sha256::new();
    for (index, case) in fixtures["matrix"].as_array().unwrap().iter().enumerate() {
        let mut request = fixtures["requests"][case[0].as_u64().unwrap() as usize].clone();
        request["facts"] = fixtures["fact_sets"][case[1].as_u64().unwrap() as usize].clone();
        let actual = api::evaluate("due-dates", &request).expect("valid matrix request");
        record_calendar(&actual, &mut current, index);
        let actual = frozen(actual);
        let digest = hex(&Sha256::digest(
            serde_json::to_vec(&sorted(&actual)).unwrap(),
        ));
        assert_eq!(
            digest,
            case[2].as_str().unwrap(),
            "matrix {index}: {request}\nactual: {actual}"
        );
        record_calendar(&actual, &mut calendars, index);
    }
    // From Python 0.2.0. See tests/fixtures/README.md for the framing.
    assert_eq!(
        hex(&calendars.finalize()),
        "1c9e5a5fd43c68dbb3727d45ee9f6f4721be9fb3c8a10a4883501ba5f0a5b8af"
    );
    assert_eq!(
        hex(&current.finalize()),
        "a8d21d20b42524f81a7582f37a52dda773d9991e8dd84c6377417b06378694df"
    );
}

fn request() -> Value {
    json!({"obligation":"bas","entity_type":"trust","financial_year":"2026-27","channel":"self","reporting_cycle":"quarterly"})
}

#[test]
fn json_boundary_rejects_unknown_fields_and_non_boolean_facts() {
    for bad in [json!([]), json!("yes"), json!(1), json!(true)] {
        let mut r = request();
        r["facts"] = bad;
        assert!(
            api::evaluate("due-dates", &r)
                .unwrap_err()
                .contains("facts must be an object")
        );
    }
    for bad in [json!(0), json!(1), json!("false"), json!([]), json!({})] {
        let mut r = request();
        r["facts"] = json!({"lodges_electronically":bad});
        assert!(
            api::evaluate("due-dates", &r)
                .unwrap_err()
                .starts_with("facts.lodges_electronically must be true, false or null")
        );
    }
    let mut r = request();
    r["typo"] = json!(false);
    assert!(
        api::evaluate("due-dates", &r)
            .unwrap_err()
            .contains("unknown request field")
    );
    let mut r = request();
    r["facts"] = json!({"typo":false});
    assert!(
        api::evaluate("due-dates", &r)
            .unwrap_err()
            .contains("unknown fact")
    );
    assert!(api::evaluate("due-dates", &Value::Null).is_err());
    assert!(api::evaluate("wrong", &request()).is_err());
}

#[test]
fn canonical_real_dates_and_holiday_names_are_required() {
    for day in [
        "2027-7-28",
        "2027-02-29",
        "2027-07-28T00:00:00",
        "0000-01-01",
        "+2027-07-28",
        "２０２７-07-28",
    ] {
        let mut r = request();
        r["extra_holidays"] = json!({day:"Fabricated holiday"});
        assert!(api::evaluate("due-dates", &r).is_err(), "{day}");
        let mut r = request();
        r["holidays_complete_until"] = json!(day);
        assert!(api::evaluate("due-dates", &r).is_err(), "{day}");
    }
    for name in [
        "",
        " ",
        "Synthetic\nHoliday",
        "Synthetic\u{202e}Holiday",
        "Synthetic\u{a0}Holiday",
    ] {
        let mut r = request();
        r["extra_holidays"] = json!({"2027-07-28":name});
        assert!(api::evaluate("due-dates", &r).is_err());
    }
    let mut r = request();
    r["extra_holidays"] = json!({"2027-07-28":"  Fabricated holiday  "});
    let actual = api::evaluate("due-dates", &r).unwrap();
    assert_eq!(
        actual["holiday_calendar"]["caller_holidays"]["2027-07-28"],
        "Fabricated holiday (caller-supplied)"
    );
    assert_eq!(actual["holiday_calendar"]["covers_to"], "2027-06-30");
}

#[test]
fn supplied_facts_never_become_missing_and_unknown_rows_never_gain_a_due_date() {
    for facts in [
        json!({}),
        json!({"lodges_electronically":false}),
        json!({"lodges_electronically":true}),
    ] {
        let mut r = request();
        r["facts"] = facts.clone();
        let output = api::evaluate("due-dates", &r).unwrap();
        for row in output["obligations"].as_array().unwrap() {
            if row["status"] == "UNKNOWN" {
                assert!(row["due_date"].is_null());
                assert!(!row["missing"].as_array().unwrap().is_empty());
            }
            for missing in row["missing"].as_array().unwrap() {
                let name = missing.as_str().unwrap().split(':').next().unwrap();
                assert!(facts[name].is_null());
            }
        }
    }
}

#[test]
fn command_names_are_quoted_with_their_control_characters_escaped() {
    assert_eq!(
        api::evaluate("a\\b\nc\rd\te", &json!({})).unwrap_err(),
        r"unknown JSON command: 'a\\b\nc\rd\te'"
    );
}

#[test]
fn a_caller_holiday_mapping_replaces_the_built_in_holidays() {
    let built_in = holidays::roll(&json!({"day": "2026-12-25"})).unwrap();
    assert_eq!(built_in[0], "2026-12-29");
    let caller = holidays::roll(&json!({
        "day": "2026-12-25",
        "holidays": {"2026-12-25": "Caller holiday"},
        "covers_to": "2027-06-30"
    }))
    .unwrap();
    assert_eq!(caller[0], "2026-12-28");
}

#[test]
fn malformed_roll_requests_are_refused() {
    for (request, error) in [
        (
            json!({"day": "2026-12-25", "when": 1}),
            "unknown roll field: \"when\"",
        ),
        (
            json!({"day": "2026-12-25", "holidays": []}),
            "holidays must be an object",
        ),
        (
            json!({"day": "2026-12-25", "holidays": {"2026-12-25": 1}}),
            "holiday name must be text",
        ),
    ] {
        assert_eq!(holidays::roll(&request).unwrap_err(), error);
    }
}

#[test]
fn fact_descriptions_cover_every_fact_returned_by_the_calendar() {
    let dates = api::evaluate("due-dates", &request()).unwrap();
    let facts = dates["facts_used"].as_object().unwrap();
    let meanings: BTreeMap<_, _> = lodgment_calendar::fact_meanings().collect();
    assert_eq!(meanings.len(), facts.len());
    for name in facts.keys() {
        assert!(!meanings[name.as_str()].trim().is_empty(), "{name}");
    }
    assert!(meanings["on_fbt_client_list_by_21_may"].contains("21 May"));
}

#[test]
fn provenance_names_the_program_period_and_its_sources() {
    let value = lodgment_calendar::provenance();
    assert_eq!(value["program_year"], "2026-27");
    assert_eq!(value["covers_from"], "2026-07-01");
    assert_eq!(value["covers_to"], "2027-06-30");
    assert_eq!(value["source_checked"], "2026-12-23");
    assert!(value["sources"].is_array() || value["sources"].is_object());
    assert!(!value["holiday_provision"].is_null());
}

#[test]
fn os_text_and_output_bytes_round_trip() {
    use lodgment_calendar::cli;
    let text = cli::decode_os(std::ffi::OsStr::new("due-dates é"));
    assert_eq!(text, "due-dates é");
    assert_eq!(cli::output_bytes(&text), "due-dates é".as_bytes());
}

/// The longest roll a caller can cause: 50 supplied weekdays straight after a recorded
/// due date. It still ends on a business day, which is why the due-date rows treat a
/// holiday roll as infallible. Expected values are from the Python original.
#[test]
fn fifty_caller_holidays_after_a_due_date_roll_it_to_the_next_business_day() {
    let table = [
        "2027-03-01",
        "2027-03-08",
        "2027-03-26",
        "2027-03-29",
        "2027-04-26",
        "2027-05-03",
    ];
    let mut extra = serde_json::Map::new();
    let mut day = jiff::civil::date(2027, 2, 28);
    while extra.len() < 50 {
        let key = day.to_string();
        if day.weekday().to_monday_zero_offset() < 5 && !table.contains(&key.as_str()) {
            extra.insert(key, json!("Synthetic holiday"));
        }
        day = day.tomorrow().unwrap();
    }
    let mut r = request();
    r["extra_holidays"] = Value::Object(extra);
    let actual = api::evaluate("due-dates", &r).unwrap();
    let row = actual["obligations"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["nominal_due_date"] == "2027-02-28")
        .unwrap();
    assert_eq!(row["status"], "DETERMINED");
    assert_eq!(row["due_date"], "2027-05-18");
    let skipped = row["holiday_roll"]["skipped"].as_array().unwrap();
    assert_eq!(skipped.len(), 79);
    assert_eq!(skipped[0], json!({"date":"2027-02-28","reason":"Sunday"}));
    assert_eq!(
        skipped[78],
        json!({"date":"2027-05-17","reason":"Synthetic holiday (caller-supplied)"})
    );
}
