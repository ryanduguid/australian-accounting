// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Working New South Wales's monthly returns and reconciliation left every
//! other result as it was: `tests/data/payroll_tax_unchanged.json` holds
//! `payroll-tax-monthly` and `payroll-tax` results (or refusal codes) for each
//! other jurisdiction, and New South Wales's annual results, as main gave them
//! at 4df634bb before the change. The engine version, scope, sources and
//! reconciliation warning can differ.
//! On 24 December 2026 the Victorian and Queensland amounts whose deductions or
//! levy thresholds had cents were reworked without them (Payroll Tax Act 2007
//! (Vic) Sch 2 cl 23, Payroll Tax Act 1971 (Qld) s 95).
//! Every employer here is fabricated.
use australian_tax_calculators::api;
use serde_json::{Value, json};

const RECONCILED: &str = "With periodic_tax";

/// The result without release metadata and reworded texts.
fn worked(mut result: Value) -> Value {
    if let Some(fields) = result.get_mut("ok").and_then(Value::as_object_mut) {
        fields.remove("engine_version");
        fields.remove("scope");
        fields.remove("sources");
        if let Some(Value::Array(warnings)) = fields.get_mut("warnings") {
            warnings.retain(|w| !w.as_str().unwrap().starts_with(RECONCILED));
        }
    }
    result
}

#[test]
fn every_other_jurisdiction_keeps_its_result() {
    let text = include_str!("data/payroll_tax_unchanged.json");
    let cases: Vec<Value> = serde_json::from_str(text).unwrap();
    assert_eq!(cases.len(), 43);
    for case in &cases {
        let command = case["command"].as_str().unwrap();
        let got = match api::evaluate_coded(command, &case["input"]) {
            Ok(result) => json!({"ok": result}),
            Err(e) => json!({"err": e.code}),
        };
        let expected = worked(case["expected"].clone());
        assert_eq!(worked(got), expected, "{command} {}", case["input"]);
    }
}
