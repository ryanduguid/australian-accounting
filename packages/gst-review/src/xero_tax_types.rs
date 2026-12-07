// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Xero Australian `TaxType` validation and BAS placement review.
//!
//! Xero's 11 Australian `TaxType` codes do not map 1-to-1 to BAS labels:
//! transaction side, account classification (`revenue`, `expense`, `capital`,
//! `clearing`), GST amount consistency and separate `INPUTTAXED` treatment
//! govern placement. Lines that cannot be placed unambiguously are returned in
//! `unplaced_lines` with an explicit `reason` and optional `human_decision`.
//!
//! For `GSTONIMPORTS` and `GSTONCAPITALIMPORTS`, placement follows Xero's
//! GST-only customs bill pattern (`G11`+`1B` for non-capital imports,
//! `G10`+`1B` for capital imports), assuming the overseas supplier bill is
//! coded `BASEXCLUDED` to avoid double-counting.

use crate::{Result, VERSION, array, date, field, money, object, repr};
use serde_json::{Value, json};
use std::collections::BTreeSet;

/// Official Xero Australia `TaxType` codes.
pub const XERO_AU_TAX_TYPES: [&str; 11] = [
    "OUTPUT",
    "INPUT",
    "EXEMPTOUTPUT",
    "EXEMPTEXPENSES",
    "CAPITALEXINPUT",
    "EXEMPTCAPITAL",
    "EXEMPTEXPORT",
    "INPUTTAXED",
    "BASEXCLUDED",
    "GSTONIMPORTS",
    "GSTONCAPITALIMPORTS",
];

const ASSIGNABLE_LABELS: [&str; 8] = ["G1", "G2", "G3", "G10", "G11", "1A", "1B", "EXCLUDED"];
const ACCOUNT_CLASSES: [&str; 4] = ["revenue", "expense", "capital", "clearing"];

/// Validates Xero AU `TaxType` lines and classifies them into `placed_lines`
/// and `unplaced_lines` with explicit reasons and optional `human_decision`.
pub fn review(input: &Value) -> Result<Value> {
    object(input)?;
    let raw_lines = array(input, "lines")?;
    let mut seen = BTreeSet::new();
    let mut placed_lines = Vec::new();
    let mut unplaced_lines = Vec::new();

    for raw in raw_lines {
        process_line(raw, &mut seen, &mut placed_lines, &mut unplaced_lines)?;
    }

    Ok(json!({
        "ok": true,
        "engine": "gst-review",
        "engine_version": VERSION,
        "review": "xero_tax_type_bas_placement",
        "supported_tax_types": XERO_AU_TAX_TYPES,
        "placed_lines": placed_lines,
        "unplaced_lines": unplaced_lines,
        "warnings": [
            "Xero TaxType codes do not map 1-to-1 to BAS labels; account classification, transaction side, GST consistency and INPUTTAXED treatment govern placement.",
            "GSTONIMPORTS and GSTONCAPITALIMPORTS assume Xero's GST-only customs bill pattern with the overseas supplier bill coded BASEXCLUDED to avoid double-counting.",
            "Review aid only, not advice, an assessment or a lodgment. Obtain human review for all unplaced lines."
        ]
    }))
}

fn process_line<'a>(
    raw: &'a Value,
    seen: &mut BTreeSet<&'a str>,
    placed_lines: &mut Vec<Value>,
    unplaced_lines: &mut Vec<Value>,
) -> Result<()> {
    object(raw)?;
    let id = require_unique_id(raw, seen)?;
    let tax_type = field(raw, "tax_type")
        .as_str()
        .ok_or_else(|| format!("Line {} needs a string tax_type.", repr(field(raw, "id"))))?;
    let side = field(raw, "side")
        .as_str()
        .filter(|s| ["sale", "purchase"].contains(s))
        .ok_or_else(|| format!("Line '{id}' needs a side of 'sale' or 'purchase'."))?;
    let account_class = field(raw, "account_class")
        .as_str()
        .filter(|c| ACCOUNT_CLASSES.contains(c))
        .ok_or_else(|| {
            format!("Line '{id}' needs account_class in revenue, expense, capital or clearing.")
        })?;
    let gst = money(field(raw, "gst")).ok_or_else(|| {
        format!("Line '{id}' gst must be a finite Decimal string with at most 2 decimal places.")
    })?;
    let decision = parse_human_decision(raw, id)?;

    match classify_line(tax_type, side, account_class, gst.is_zero()) {
        Ok((labels, treatment)) => placed_lines.push(json!({
            "id": id, "tax_type": tax_type, "side": side, "account_class": account_class,
            "labels": labels, "treatment": treatment, "human_decision": decision,
        })),
        Err(reason) => unplaced_lines.push(json!({
            "id": id, "tax_type": tax_type, "side": side, "account_class": account_class,
            "reason": reason, "human_decision": decision, "human_decision_recorded": decision.is_some(),
        })),
    }
    Ok(())
}

fn require_unique_id<'a>(raw: &'a Value, seen: &mut BTreeSet<&'a str>) -> Result<&'a str> {
    let id = field(raw, "id");
    id.as_str()
        .filter(|s| !s.is_empty() && seen.insert(*s))
        .ok_or_else(|| format!("Line ids must be unique non-empty strings: {}.", repr(id)))
}

fn parse_human_decision(raw: &Value, id: &str) -> Result<Option<Value>> {
    let value = field(raw, "human_decision");
    if value.is_null() {
        return Ok(None);
    }
    let obj = value
        .as_object()
        .ok_or_else(|| format!("Line '{id}' human_decision must be an object or null."))?;
    let decided_by = require_nonempty_str(obj.get("decided_by"), id, "decided_by")?;
    let decided_at = obj
        .get("decided_at")
        .filter(|v| date(v).is_some())
        .and_then(Value::as_str)
        .ok_or_else(|| {
            format!("Line '{id}' human_decision.decided_at must be a YYYY-MM-DD date.")
        })?;
    let assigned_label = obj
        .get("assigned_label")
        .and_then(Value::as_str)
        .filter(|l| ASSIGNABLE_LABELS.contains(l))
        .ok_or_else(|| {
            format!("Line '{id}' human_decision.assigned_label must be a valid BAS label.")
        })?;
    let rationale = require_nonempty_str(obj.get("rationale"), id, "rationale")?;
    Ok(Some(json!({
        "decided_by": decided_by,
        "decided_at": decided_at,
        "assigned_label": assigned_label,
        "rationale": rationale,
    })))
}

fn require_nonempty_str<'a>(value: Option<&'a Value>, id: &str, name: &str) -> Result<&'a str> {
    value
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("Line '{id}' human_decision.{name} must be a non-empty string."))
}

fn classify_line(
    tax_type: &str,
    side: &str,
    account_class: &str,
    gst_is_zero: bool,
) -> std::result::Result<(Vec<&'static str>, &'static str), String> {
    if !XERO_AU_TAX_TYPES.contains(&tax_type) {
        return Err(format!(
            "TaxType '{tax_type}' is not one of the 11 official Xero Australia TaxType codes."
        ));
    }
    if let Some(res) = classify_import(tax_type, side, account_class, gst_is_zero) {
        return res;
    }
    if let Some(res) = classify_taxable(tax_type, side, account_class, gst_is_zero) {
        return res;
    }
    if tax_type == "INPUTTAXED" {
        return place_input_taxed(side, account_class, gst_is_zero);
    }
    classify_zero_gst(tax_type, side, account_class, gst_is_zero)
}

fn classify_taxable(
    tax_type: &str,
    side: &str,
    account_class: &str,
    gst_is_zero: bool,
) -> Option<std::result::Result<(Vec<&'static str>, &'static str), String>> {
    let (expected_side, expected_class, labels, treatment) = match tax_type {
        "OUTPUT" => ("sale", "revenue", vec!["G1", "1A"], "taxable_sale"),
        "INPUT" => (
            "purchase",
            "expense",
            vec!["G11", "1B"],
            "non_capital_taxable_purchase",
        ),
        "CAPITALEXINPUT" => (
            "purchase",
            "capital",
            vec!["G10", "1B"],
            "capital_taxable_purchase",
        ),
        _ => return None,
    };
    if gst_is_zero {
        return Some(Err(format!(
            "Taxable TaxType '{tax_type}' has zero GST; verify GST consistency before BAS placement."
        )));
    }
    Some(place(
        expected_side,
        side,
        account_class,
        expected_class,
        labels,
        treatment,
    ))
}

fn classify_import(
    tax_type: &str,
    side: &str,
    account_class: &str,
    gst_is_zero: bool,
) -> Option<std::result::Result<(Vec<&'static str>, &'static str), String>> {
    match tax_type {
        "GSTONIMPORTS" => Some(place_gst_only_import(
            tax_type,
            side,
            account_class,
            "expense",
            gst_is_zero,
            vec!["G11", "1B"],
            "gst_only_non_capital_import_customs_bill",
        )),
        "GSTONCAPITALIMPORTS" => Some(place_gst_only_import(
            tax_type,
            side,
            account_class,
            "capital",
            gst_is_zero,
            vec!["G10", "1B"],
            "gst_only_capital_import_customs_bill",
        )),
        _ => None,
    }
}

fn classify_zero_gst(
    tax_type: &str,
    side: &str,
    account_class: &str,
    gst_is_zero: bool,
) -> std::result::Result<(Vec<&'static str>, &'static str), String> {
    require_zero_gst(tax_type, gst_is_zero)?;
    match tax_type {
        "EXEMPTOUTPUT" => place(
            "sale",
            side,
            account_class,
            "revenue",
            vec!["G1", "G3"],
            "gst_free_sale",
        ),
        "EXEMPTEXPORT" => place(
            "sale",
            side,
            account_class,
            "revenue",
            vec!["G1", "G2"],
            "gst_free_export",
        ),
        "EXEMPTEXPENSES" => place(
            "purchase",
            side,
            account_class,
            "expense",
            vec!["G11"],
            "non_capital_gst_free_purchase",
        ),
        "EXEMPTCAPITAL" => place(
            "purchase",
            side,
            account_class,
            "capital",
            vec!["G10"],
            "capital_gst_free_purchase",
        ),
        _ => Ok((vec![], "excluded_from_bas")),
    }
}

fn require_zero_gst(tax_type: &str, gst_is_zero: bool) -> std::result::Result<(), String> {
    if gst_is_zero {
        Ok(())
    } else {
        Err(format!(
            "{tax_type} carries no GST; non-zero GST requires human review."
        ))
    }
}

fn place(
    expected_side: &str,
    side: &str,
    account_class: &str,
    expected_class: &str,
    labels: Vec<&'static str>,
    treatment: &'static str,
) -> std::result::Result<(Vec<&'static str>, &'static str), String> {
    if side != expected_side {
        return Err(format!("Expected '{expected_side}' side, got '{side}'."));
    }
    if account_class != expected_class {
        return Err(format!(
            "Account class '{account_class}' conflicts with expected '{expected_class}' classification."
        ));
    }
    Ok((labels, treatment))
}

fn place_input_taxed(
    side: &str,
    account_class: &str,
    gst_is_zero: bool,
) -> std::result::Result<(Vec<&'static str>, &'static str), String> {
    require_zero_gst("INPUTTAXED", gst_is_zero)?;
    match (side, account_class) {
        ("sale", "revenue") => Ok((vec!["G1"], "input_taxed_sale_separate_treatment")),
        ("purchase", "expense") => Ok((vec!["G11"], "input_taxed_purchase_no_1b_credit")),
        ("purchase", "capital") => Err(
            "INPUTTAXED capital purchases require human review for G10 placement and creditable-purpose apportionment."
                .into(),
        ),
        _ => Err(format!(
            "INPUTTAXED on '{side}' with account class '{account_class}' requires human review."
        )),
    }
}

fn place_gst_only_import(
    tax_type: &str,
    side: &str,
    account_class: &str,
    expected_class: &str,
    gst_is_zero: bool,
    labels: Vec<&'static str>,
    treatment: &'static str,
) -> std::result::Result<(Vec<&'static str>, &'static str), String> {
    if side != "purchase" {
        return Err(format!("{tax_type} applies only to import purchase lines."));
    }
    if gst_is_zero {
        return Err(format!("{tax_type} requires a non-zero GST amount."));
    }
    if account_class != expected_class {
        return Err(format!(
            "{tax_type} requires '{expected_class}' account classification, not '{account_class}'."
        ));
    }
    Ok((labels, treatment))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_eleven_xero_au_tax_types_place_accurately_with_account_class() {
        let input = json!({
            "lines": [
                {"id": "l1", "tax_type": "OUTPUT", "side": "sale", "account_class": "revenue", "gst": "10.00"},
                {"id": "l2", "tax_type": "INPUT", "side": "purchase", "account_class": "expense", "gst": "10.00"},
                {"id": "l3", "tax_type": "EXEMPTOUTPUT", "side": "sale", "account_class": "revenue", "gst": "0.00"},
                {"id": "l4", "tax_type": "EXEMPTEXPENSES", "side": "purchase", "account_class": "expense", "gst": "0.00"},
                {"id": "l5", "tax_type": "CAPITALEXINPUT", "side": "purchase", "account_class": "capital", "gst": "100.00"},
                {"id": "l6", "tax_type": "EXEMPTCAPITAL", "side": "purchase", "account_class": "capital", "gst": "0.00"},
                {"id": "l7", "tax_type": "EXEMPTEXPORT", "side": "sale", "account_class": "revenue", "gst": "0.00"},
                {"id": "l8", "tax_type": "INPUTTAXED", "side": "sale", "account_class": "revenue", "gst": "0.00"},
                {"id": "l9", "tax_type": "INPUTTAXED", "side": "purchase", "account_class": "expense", "gst": "0.00"},
                {"id": "l10", "tax_type": "BASEXCLUDED", "side": "purchase", "account_class": "clearing", "gst": "0.00"},
                {"id": "l11", "tax_type": "GSTONIMPORTS", "side": "purchase", "account_class": "expense", "gst": "50.00"},
                {"id": "l12", "tax_type": "GSTONCAPITALIMPORTS", "side": "purchase", "account_class": "capital", "gst": "200.00"}
            ]
        });
        let out = review(&input).unwrap();
        assert_eq!(out["placed_lines"].as_array().unwrap().len(), 12);
        assert!(out["unplaced_lines"].as_array().unwrap().is_empty());
        assert_eq!(out["placed_lines"][4]["labels"], json!(["G10", "1B"]));
        assert_eq!(out["placed_lines"][8]["labels"], json!(["G11"]));
        assert_eq!(
            out["placed_lines"][8]["treatment"],
            "input_taxed_purchase_no_1b_credit"
        );
        assert_eq!(out["placed_lines"][10]["labels"], json!(["G11", "1B"]));
        assert_eq!(out["placed_lines"][11]["labels"], json!(["G10", "1B"]));
    }

    #[test]
    fn ambiguous_mismatched_zero_gst_and_input_taxed_lines_go_to_unplaced() {
        let input = json!({
            "lines": [
                {"id": "u1", "tax_type": "UNKNOWN", "side": "sale", "account_class": "revenue", "gst": "0.00"},
                {"id": "u2", "tax_type": "OUTPUT", "side": "purchase", "account_class": "revenue", "gst": "10.00"},
                {"id": "u3", "tax_type": "OUTPUT", "side": "sale", "account_class": "expense", "gst": "10.00"},
                {"id": "u4", "tax_type": "OUTPUT", "side": "sale", "account_class": "revenue", "gst": "0.00"},
                {"id": "u5", "tax_type": "CAPITALEXINPUT", "side": "purchase", "account_class": "expense", "gst": "10.00",
                 "human_decision": {
                     "decided_by": "reviewer@practice.example",
                     "decided_at": "2026-12-07",
                     "assigned_label": "G10",
                     "rationale": "Confirmed capital equipment purchase misposted to repairs."
                 }},
                {"id": "u6", "tax_type": "BASEXCLUDED", "side": "purchase", "account_class": "clearing", "gst": "5.00"},
                {"id": "u7", "tax_type": "GSTONIMPORTS", "side": "sale", "account_class": "expense", "gst": "50.00"},
                {"id": "u8", "tax_type": "GSTONIMPORTS", "side": "purchase", "account_class": "expense", "gst": "0.00"},
                {"id": "u9", "tax_type": "GSTONCAPITALIMPORTS", "side": "purchase", "account_class": "expense", "gst": "50.00"},
                {"id": "u10", "tax_type": "INPUTTAXED", "side": "purchase", "account_class": "capital", "gst": "0.00"},
                {"id": "u11", "tax_type": "INPUTTAXED", "side": "sale", "account_class": "clearing", "gst": "0.00"}
            ]
        });
        let out = review(&input).unwrap();
        assert!(out["placed_lines"].as_array().unwrap().is_empty());
        let unplaced = out["unplaced_lines"].as_array().unwrap();
        assert_eq!(unplaced.len(), 11);
        assert_eq!(unplaced[4]["human_decision_recorded"], true);
        assert_eq!(unplaced[4]["human_decision"]["assigned_label"], "G10");
        assert_eq!(unplaced[0]["human_decision_recorded"], false);
    }

    #[test]
    fn malformed_inputs_and_human_decisions_are_rejected() {
        for bad in [
            json!({"lines": [{"id": "", "tax_type": "OUTPUT", "side": "sale", "account_class": "revenue", "gst": "0.00"}]}),
            json!({"lines": [{"id": "a", "tax_type": 1, "side": "sale", "account_class": "revenue", "gst": "0.00"}]}),
            json!({"lines": [{"id": "a", "tax_type": "OUTPUT", "side": "other", "account_class": "revenue", "gst": "0.00"}]}),
            json!({"lines": [{"id": "a", "tax_type": "OUTPUT", "side": "sale", "account_class": "bad", "gst": "0.00"}]}),
            json!({"lines": [{"id": "a", "tax_type": "OUTPUT", "side": "sale", "account_class": "revenue", "gst": "bad"}]}),
            json!({"lines": [{"id": "a", "tax_type": "OUTPUT", "side": "sale", "account_class": "revenue", "gst": "0.00", "human_decision": "bad"}]}),
            json!({"lines": [{"id": "a", "tax_type": "OUTPUT", "side": "sale", "account_class": "revenue", "gst": "0.00", "human_decision": {"decided_by": "", "decided_at": "2026-12-07", "assigned_label": "G1", "rationale": "r"}}]}),
            json!({"lines": [{"id": "a", "tax_type": "OUTPUT", "side": "sale", "account_class": "revenue", "gst": "0.00", "human_decision": {"decided_by": "u", "decided_at": "bad-date", "assigned_label": "G1", "rationale": "r"}}]}),
            json!({"lines": [{"id": "a", "tax_type": "OUTPUT", "side": "sale", "account_class": "revenue", "gst": "0.00", "human_decision": {"decided_by": "u", "decided_at": "2026-12-07", "assigned_label": "Z9", "rationale": "r"}}]}),
        ] {
            assert!(review(&bad).is_err(), "{bad}");
        }
    }
}
