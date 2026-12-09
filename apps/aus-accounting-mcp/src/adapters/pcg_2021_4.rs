// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Deterministic PCG 2021/4 risk-zone scorer for an individual professional
//! practitioner (IPP), delegating statutory band and zone evaluation directly
//! to `australian-tax-calculators`'s `pcg-2021-4` engine.

use australian_tax_calculators::{api, engine};
use serde_json::{Map, Value, json};

const SUPPORTED_YEARS: [&str; 5] = ["2022-23", "2023-24", "2024-25", "2025-26", "2026-27"];
const NOT_SAFE_HARBOUR_CAVEAT: &str = "Green zone is NOT a safe harbour: PCG 2021/4 is an ATO compliance risk-allocation guideline, not a binding ruling or protection against Part IVA, s 100A, Division 7A or PSI (PCG 2021/4 paras 36-37).";
const ANNUAL_SELF_ASSESSMENT_CAVEAT: &str = "Self-assessment under PCG 2021/4 must be performed annually per individual professional practitioner (IPP) and supported by contemporaneous evidence for Gateways 1 and 2 and any commercial remuneration benchmark used for Factor 3.";
const GATEWAY_FAILURE_SUMMARY: &str = "Arrangement fails Gateway 1 (paras 39-46) and/or Gateway 2 (paras 47-59) and is outside the PCG 2021/4 risk assessment framework (paras 10-12). No Green/Amber/Red risk zone applies; the arrangement carries high-risk ATO review and Part IVA exposure.";
const SCOPE_UNCONFIRMED_SUMMARY: &str = "PCG 2021/4 paragraph 28 framework eligibility is not confirmed (scope_confirmed is false). Confirm all 4 non-gateway paragraph 28 conditions (which with Gateways 1 and 2 form the 6 paragraph 28 criteria) before scoring: (1) the IPP provides professional services to clients of the firm or is actively involved in managing the firm; (2) the IPP is an equity holder in the firm (directly or through an associated entity) with a legal or beneficial interest and entitlement to share in firm profits; (3) the firm's structure is legally effective; and (4) the income is not subject to the personal services income (PSI) rules under ITAA 1997 Part 2-42 (Divisions 85-86).";

fn require_bool(map: &Map<String, Value>, field: &str) -> Result<bool, String> {
    map.get(field)
        .and_then(Value::as_bool)
        .ok_or_else(|| format!("{field} must be an explicit boolean (true or false)"))
}

fn optional_income_year(map: &Map<String, Value>) -> Result<Option<String>, String> {
    match map.get("income_year") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) if SUPPORTED_YEARS.contains(&s.as_str()) => Ok(Some(s.clone())),
        Some(Value::String(other)) => Err(format!(
            "income_year '{other}' is unsupported; PCG 2021/4 applies from 2022-23 (supported years: 2022-23 to 2026-27)"
        )),
        Some(_) => Err("income_year must be a string in 2022-23 to 2026-27 or null".into()),
    }
}

fn optional_pct(
    map: &Map<String, Value>,
    field: &str,
    max: f64,
) -> Result<Option<(String, f64)>, String> {
    match map.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(n)) => {
            let v = n
                .as_f64()
                .filter(|x| x.is_finite() && *x >= 0.0 && *x <= max)
                .ok_or_else(|| format!("{field} must be a number between 0 and {max}"))?;
            let text = n.to_string();
            let dp = text.split_once('.').map_or(0, |(_, f)| f.len());
            if dp > 2 || text.contains(['e', 'E']) {
                return Err(format!(
                    "{field} ({v}) must be a plain decimal with at most 2 decimal places"
                ));
            }
            Ok(Some((text, v)))
        }
        Some(_) => Err(format!("{field} must be a number between 0 and {max}")),
    }
}

fn outside_framework_response(
    income_year: Option<String>,
    scope_confirmed: bool,
    g1: bool,
    g2: bool,
) -> Value {
    let mut failed = Vec::new();
    if !g1 {
        failed.push("gateway_1");
    }
    if !g2 {
        failed.push("gateway_2");
    }
    let (outcome, summary) = if !scope_confirmed {
        ("SCOPE_NOT_CONFIRMED", SCOPE_UNCONFIRMED_SUMMARY)
    } else {
        ("GATEWAY_FAILED", GATEWAY_FAILURE_SUMMARY)
    };
    json!({
        "ok": true, "engine": "australian-tax-calculators", "engine_version": engine::VERSION,
        "income_year": income_year, "status": "OUTSIDE_FRAMEWORK",
        "scope_confirmed": scope_confirmed, "gateway_outcome": outcome,
        "gateway_1_passed": g1, "gateway_2_passed": g2, "failed_gateways": failed,
        "scoring_scale": Value::Null, "risk_zone": Value::Null, "risk_level": Value::Null,
        "percentages": Value::Null, "scores": Value::Null, "steps": [],
        "summary": summary,
        "caveats": [NOT_SAFE_HARBOUR_CAVEAT, ANNUAL_SELF_ASSESSMENT_CAVEAT],
    })
}

fn scored_response(income_year: Option<String>, out: Value, has_f3: bool) -> Value {
    let scale = if out["scores"]["aggregate"].is_null() {
        "paragraph_81_full_return"
    } else if has_f3 {
        "3_factor"
    } else {
        "2_factor"
    };
    let summary = out["steps"]
        .as_array()
        .and_then(|s| s.last())
        .and_then(|s| s["working"].as_str())
        .unwrap_or("");
    json!({
        "ok": true, "engine": "australian-tax-calculators", "engine_version": engine::VERSION,
        "income_year": income_year, "status": "SCORED", "scope_confirmed": true,
        "gateway_outcome": "PASSED", "gateway_1_passed": true, "gateway_2_passed": true,
        "failed_gateways": [], "scoring_scale": scale, "risk_zone": out["zone"],
        "risk_level": out["risk_level"], "percentages": out["percentages"],
        "scores": out["scores"], "steps": out["steps"], "summary": summary,
        "caveats": [NOT_SAFE_HARBOUR_CAVEAT, ANNUAL_SELF_ASSESSMENT_CAVEAT],
    })
}

pub fn evaluate(input: &Value) -> Result<Value, String> {
    let map = input.as_object().expect("check_arguments verified object");
    let scope_confirmed = require_bool(map, "scope_confirmed")?;
    let g1 = require_bool(map, "gateway_1_passed")?;
    let g2 = require_bool(map, "gateway_2_passed")?;
    let income_year = optional_income_year(map)?;
    let f1 = optional_pct(map, "ipp_profit_share_pct", 100.0)?;
    let f2 = optional_pct(map, "effective_tax_rate_pct", 100.0)?;
    let f3 = optional_pct(map, "benchmark_remuneration_pct", 10_000.0)?;
    if !scope_confirmed || !g1 || !g2 {
        return Ok(outside_framework_response(
            income_year,
            scope_confirmed,
            g1,
            g2,
        ));
    }
    let (f1_text, f1_val) =
        f1.ok_or("ipp_profit_share_pct is required when scope and gateways pass")?;
    let f2_text = match f2 {
        Some((t, _)) => t,
        None if f1_val == 100.0 => "0".into(),
        None => return Err(
            "effective_tax_rate_pct is required unless ipp_profit_share_pct is 100 (paragraph 81)"
                .into(),
        ),
    };
    let mut req = json!({
        "year": income_year.as_deref().unwrap_or("2026-27"),
        "scope_confirmed": true, "gateway_1": true, "gateway_2": true,
        "factor_3": f3.is_some(), "entitlement": "100", "returned": f1_text, "tax": f2_text,
    });
    if let Some((remuneration, _)) = &f3 {
        req["remuneration"] = json!(remuneration);
        req["benchmark"] = json!("100");
    }
    let out = api::evaluate("pcg-2021-4", &req)?;
    Ok(scored_response(income_year, out, f3.is_some()))
}
