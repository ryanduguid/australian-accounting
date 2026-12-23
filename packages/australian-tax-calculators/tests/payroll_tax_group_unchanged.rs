// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Working New South Wales, Tasmania and the Northern Territory's grouping
//! left every other jurisdiction's result as it was:
//! `tests/data/payroll_tax_group_unchanged.json` holds `payroll-tax-group`
//! results (or refusal codes) for Victoria, Queensland, Western Australia,
//! South Australia and the ACT as main gave them at 7f3c3eb1 before the
//! change. The engine version and the scope and source texts can differ.
//! On 30 November 2026 Victoria (Sch 1 cl 8), South Australia (Sch 1 cl 8)
//! and the ACT (Sch 1 s 1.8) were found to free a group with a designated
//! group employer under its threshold as New South Wales does: their results
//! gained `members_liable`, and the 6 cases that changed (groups of $700,000
//! and $900,000, refused before) left this file for
//! `tests/payroll_tax_group.rs`. On 24 December 2026 the 4 Queensland
//! deductions with cents were reworked without them (Payroll Tax Act 1971 (Qld)
//! s 95). Every person here is fabricated.
use australian_tax_calculators::api;
use serde_json::{Value, json};

/// The result without release metadata and reworded texts.
fn worked(mut result: Value) -> Value {
    if let Some(fields) = result.get_mut("ok").and_then(Value::as_object_mut) {
        fields.remove("engine_version");
        fields.remove("scope");
        fields.remove("sources");
    }
    result
}

#[test]
fn every_other_jurisdiction_keeps_its_group_result() {
    let text = include_str!("data/payroll_tax_group_unchanged.json");
    let cases: Vec<Value> = serde_json::from_str(text).unwrap();
    assert_eq!(cases.len(), 43);
    for case in &cases {
        // Since 30 November 2026 a member's omitted interstate wages are
        // refused; the stated nil gives the result main gave for the omission.
        let mut input = case["input"].clone();
        for person in input["persons"].as_array_mut().unwrap() {
            if person.get("interstate_wages").is_none() {
                person["interstate_wages"] = json!("0.00");
            }
        }
        let got = match api::evaluate_coded("payroll-tax-group", &input) {
            Ok(result) => json!({"ok": result}),
            Err(e) => json!({"err": e.code}),
        };
        assert_eq!(
            worked(got),
            worked(case["expected"].clone()),
            "{}",
            case["input"]
        );
    }
}
