// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use lodgment_calendar::api::{evaluate, to_ics};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

fn quarterly() -> Value {
    json!({
        "obligation": "bas", "entity_type": "company", "financial_year": "2026-27",
        "channel": "bas_agent", "reporting_cycle": "quarterly",
        "facts": {
            "consolidated_head_company": false, "lodges_electronically": true,
            "previous_statement_lodged_electronically": true,
            "includes_monthly_payg_obligation": false
        }
    })
}

fn export(result: &Value) -> Value {
    evaluate("to-ics", &json!({"result": result})).unwrap()
}

fn unfold(output: &Value) -> String {
    let text = output["ics"].as_str().unwrap();
    assert!(text.ends_with("\r\n"));
    assert!(
        text.split("\r\n")
            .all(|line| line.len() <= 75 && !line.contains(['\r', '\n']))
    );
    text.replace("\r\n ", "")
}

#[test]
fn python_020_calendars_match_byte_for_byte() {
    let result = evaluate("due-dates", &quarterly()).unwrap();
    // Preserve both original Python 0.2.0 exports alongside the refreshed source dates.
    let mut original = result.clone();
    for row in original["obligations"].as_array_mut().unwrap() {
        assert_eq!(row["source_checked"], "2026-12-23");
        row["source_checked"] = json!("2026-10-31");
    }
    for (scope, previous, current) in [
        (
            "",
            "4d4b7afca5bb432e1d4083e4aeefc48fa7351d683b5a1d863237861e0da1a174",
            "99fa48e5f16c12d30d0461bd1efa7708a6123ac8217a51d6ba6767a12cfb0acd",
        ),
        (
            "Lumbridge 🦀é\u{7f}\n\"\\",
            "08142fd9b0168d774e43d46807d2a3fa8a216cc784e90f96189cb3ed15912b65",
            "1cb903d5ac9d95f2ce468f035d15419d6d1b3a0b0264294a19cea943c51ec47b",
        ),
    ] {
        for (result, expected) in [(&original, previous), (&result, current)] {
            let input = json!({"result": result, "uid_scope": scope});
            let output = evaluate("to-ics", &input).unwrap();
            let bytes = output["ics"].as_str().unwrap().as_bytes();
            let digest: String = Sha256::digest(bytes)
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect();
            assert_eq!(digest, expected);
            assert!(!unfold(&output).contains("Lumbridge"));
            assert_eq!(output["unknown"], json!([result["obligations"][3]]));
        }
    }
}

#[test]
fn unresolved_dates_stay_out_and_rolled_events_span_one_day() {
    let mut request = quarterly();
    let result = evaluate("due-dates", &request).unwrap();
    let calendar = unfold(&export(&result));
    assert_eq!(calendar.matches("BEGIN:VEVENT").count(), 3);
    assert!(calendar.contains("UNKNOWN and not in this calendar: BAS quarter 4"));
    assert!(calendar.contains("DTSTART;VALUE=DATE:20270302\r\nDTEND;VALUE=DATE:20270303"));
    assert!(calendar.contains("before the next-business-day roll: 2027-02-28"));
    assert!(!calendar.contains("20270825"));
    request["facts"] = Value::Null;
    let unknown = evaluate("due-dates", &request).unwrap();
    assert_eq!(
        export(&unknown),
        json!({"ics": null, "unknown": unknown["obligations"]})
    );
}

#[test]
fn a_holiday_moves_the_event_but_preserves_the_uid() {
    let mut request = quarterly();
    request["channel"] = json!("self");
    request["entity_type"] = json!("trust");
    request["holidays_complete_until"] = json!("2027-09-30");
    let before = unfold(&export(&evaluate("due-dates", &request).unwrap()));
    request["extra_holidays"] = json!({"2027-08-11": "Founders' Day"});
    let after = unfold(&export(&evaluate("due-dates", &request).unwrap()));
    assert!(before.contains("DTSTART;VALUE=DATE:20270811"));
    assert!(after.contains("DTSTART;VALUE=DATE:20270812"));
    assert!(!after.contains("UNKNOWN"));
    let uids = |text: &str| {
        text.lines()
            .filter(|line| line.starts_with("UID:"))
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    assert_eq!(uids(&before), uids(&after));
    assert_eq!(uids(&after).len(), 4);
}

#[test]
fn fold_utf8_after_escaping_text_and_normalising_newlines() {
    let mut result = evaluate("due-dates", &quarterly()).unwrap();
    let long = "–🎵".repeat(55);
    result["obligations"][0]["summary"] = json!(format!("a,b;c\\d\r\ne\rf\nBEGIN:VEVENT{long}"));
    let text = unfold(&export(&result));
    assert!(text.contains(&format!("a\\,b\\;c\\\\d\\ne\\nf\\nBEGIN:VEVENT{long}")));
    assert_eq!(text.matches("\r\nBEGIN:VEVENT\r\n").count(), 3);
}

#[test]
fn descriptions_include_only_the_first_warning_when_present() {
    let mut result = evaluate("due-dates", &quarterly()).unwrap();
    result["warnings"] = json!(["Check the dates", "Second warning"]);
    let text = unfold(&export(&result));
    assert_eq!(text.matches("\\nCheck the dates\r\nEND:VEVENT").count(), 3);
    assert!(!text.contains("Second warning"));
    result["warnings"] = json!([]);
    let without = unfold(&export(&result));
    assert_eq!(without, text.replace("\\nCheck the dates", ""));
}

#[test]
fn reject_forbidden_controls_only_in_calendar_text() {
    let mut result = evaluate("due-dates", &quarterly()).unwrap();
    for control in ['\0', '\u{000b}', '\u{001f}', '\u{007f}'] {
        result["obligations"][2]["summary"] = json!(format!("a{control}b"));
        let input = json!({"result": result});
        assert!(evaluate("to-ics", &input).is_err());
    }
    result["obligations"][2]["summary"] = json!("a\tb");
    assert!(unfold(&export(&result)).contains("a\tb"));
    result["obligations"][3]["obligation"] = json!("a\0b");
    assert!(to_ics(&result, "").is_err());
}

#[test]
fn export_rejects_invalid_arguments_instead_of_dropping_them() {
    let result = evaluate("due-dates", &quarterly()).unwrap();
    let calendar = to_ics(&result, "").unwrap();
    assert!(std::ptr::eq(calendar.unknown[0], &result["obligations"][3]));
    assert_eq!(json!(calendar), export(&result));
    for bad in [
        Value::Null,
        json!({}),
        json!({"result": result, "scope": "Lumbridge"}),
        json!({"result": result, "uid_scope": null}),
        json!({"result": result, "uid_scope": 1}),
        json!({"result": result, "uid_scope": ["Lumbridge"]}),
    ] {
        assert!(evaluate("to-ics", &bad).is_err());
    }
}

#[test]
fn malformed_results_cannot_silently_change_ids_or_create_partial_calendars() {
    let good = evaluate("due-dates", &quarterly()).unwrap();
    for (path, value) in [
        ("/obligations", json!([])),
        ("/obligations", json!(vec![&good["obligations"][0]; 25])),
        ("/obligations/2", good["obligations"][0].clone()),
        ("/obligations/2/status", json!("PENDING")),
        ("/obligations/3/due_date", json!("2027-08-25")),
        ("/obligations/2/due_date", json!("2027-04-31")),
        ("/obligations/2/due_date", json!("9999-12-31")),
        ("/obligations/2/nominal_due_date", json!(true)),
        (
            "/obligations/2/source_checked",
            json!("2026-10-31\r\nBEGIN:VEVENT"),
        ),
        ("/obligations/2/rule_id", Value::Null),
        ("/obligations/2/period", json!([])),
        ("/obligations/2/kind", json!("other")),
        ("/counts/UNKNOWN", json!(0)),
        ("/counts/DETERMINED", json!(1)),
        ("/request/channel", json!("other")),
        ("/warnings", json!(false)),
        ("/warnings/0", json!(false)),
    ] {
        let mut result = good.clone();
        *result.pointer_mut(path).unwrap() = value;
        assert!(to_ics(&result, "").is_err(), "{path}");
    }
    let mut result = good;
    result["request"]["facts"] = json!({});
    assert!(to_ics(&result, "").is_err());
}
