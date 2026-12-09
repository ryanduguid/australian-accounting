// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Deterministic PCG 2021/4 risk-zone scorer for an individual professional
//! practitioner (IPP), delegating statutory band and zone evaluation directly
//! to `australian-tax-calculators`'s `pcg-2021-4` engine.

use australian_tax_calculators::{api, engine};
use serde_json::{Map, Value, json};

const NOT_SAFE_HARBOUR_CAVEAT: &str = "Green zone is NOT a safe harbour: PCG 2021/4 is an ATO compliance risk-allocation guideline, not a binding ruling or protection against Part IVA, s 100A, Division 7A or PSI (PCG 2021/4 paras 36-37).";
const ANNUAL_SELF_ASSESSMENT_CAVEAT: &str = "Self-assessment under PCG 2021/4 must be performed annually per individual professional practitioner (IPP) and supported by contemporaneous evidence for Gateways 1 and 2 and any commercial remuneration benchmark used for Factor 3.";
const GATEWAY_FAILURE_SUMMARY: &str = "Arrangement fails Gateway 1 and/or Gateway 2 and is outside the PCG 2021/4 risk assessment framework (paras 10-12 and 31-48). No Green/Amber/Red risk zone applies; the arrangement carries high-risk ATO review and Part IVA exposure.";

fn require_bool(map: &Map<String, Value>, field: &str) -> Result<bool, String> {
    map.get(field)
        .and_then(Value::as_bool)
        .ok_or_else(|| format!("{field} must be an explicit boolean (true or false)"))
}

fn optional_income_year(map: &Map<String, Value>) -> Result<Option<String>, String> {
    let raw = match map.get("income_year") {
        None | Some(Value::Null) => return Ok(None),
        Some(Value::String(s)) => s.as_str(),
        Some(_) => return Err("income_year must be a string like '2025-26' or null".into()),
    };
    let bytes = raw.as_bytes();
    if bytes.len() == 7
        && bytes[4] == b'-'
        && bytes[..4].iter().chain(&bytes[5..]).all(u8::is_ascii_digit)
    {
        let start: u32 = raw[..4].parse().unwrap();
        let end: u32 = raw[5..].parse().unwrap();
        if start >= 1900 && end == (start + 1) % 100 {
            return Ok(Some(raw.to_owned()));
        }
    }
    Err(format!(
        "income_year '{raw}' must be consecutive calendar years like '2025-26'"
    ))
}

fn optional_pct(map: &Map<String, Value>, field: &str, max: f64) -> Result<Option<String>, String> {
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
            Ok(Some(text))
        }
        Some(_) => Err(format!("{field} must be a number between 0 and {max}")),
    }
}

fn require_pct(map: &Map<String, Value>, field: &str) -> Result<String, String> {
    optional_pct(map, field, 100.0)?
        .ok_or_else(|| format!("{field} is required when both gateways pass"))
}

fn gateway_failed_response(income_year: Option<String>, g1: bool, g2: bool) -> Value {
    let mut failed = Vec::new();
    if !g1 {
        failed.push("gateway_1");
    }
    if !g2 {
        failed.push("gateway_2");
    }
    json!({
        "ok": true,
        "engine": "australian-tax-calculators",
        "engine_version": engine::VERSION,
        "income_year": income_year,
        "status": "OUTSIDE_FRAMEWORK",
        "gateway_outcome": "GATEWAY_FAILED",
        "gateway_1_passed": g1,
        "gateway_2_passed": g2,
        "failed_gateways": failed,
        "scoring_scale": Value::Null,
        "risk_zone": Value::Null,
        "risk_level": Value::Null,
        "percentages": Value::Null,
        "scores": Value::Null,
        "steps": [],
        "summary": GATEWAY_FAILURE_SUMMARY,
        "caveats": [NOT_SAFE_HARBOUR_CAVEAT, ANNUAL_SELF_ASSESSMENT_CAVEAT],
    })
}

pub fn evaluate(input: &Value) -> Result<Value, String> {
    let map = input.as_object().expect("check_arguments verified object");
    let g1 = require_bool(map, "gateway_1_passed")?;
    let g2 = require_bool(map, "gateway_2_passed")?;
    let income_year = optional_income_year(map)?;
    let f3 = optional_pct(map, "benchmark_remuneration_pct", 10_000.0)?;
    if !g1 || !g2 {
        let _ = optional_pct(map, "ipp_profit_share_pct", 100.0)?;
        let _ = optional_pct(map, "effective_tax_rate_pct", 100.0)?;
        return Ok(gateway_failed_response(income_year, g1, g2));
    }
    let f1 = require_pct(map, "ipp_profit_share_pct")?;
    let f2 = require_pct(map, "effective_tax_rate_pct")?;
    let mut req = json!({
        "year": "2026-27",
        "scope_confirmed": true,
        "gateway_1": true,
        "gateway_2": true,
        "factor_3": f3.is_some(),
        "entitlement": "100",
        "returned": f1,
        "tax": f2,
    });
    if let Some(remuneration) = &f3 {
        req["remuneration"] = json!(remuneration);
        req["benchmark"] = json!("100");
    }
    let out = api::evaluate("pcg-2021-4", &req)?;
    let scale = if out["scores"]["aggregate"].is_null() {
        "paragraph_81_full_return"
    } else if f3.is_some() {
        "3_factor"
    } else {
        "2_factor"
    };
    Ok(json!({
        "ok": true, "engine": "australian-tax-calculators", "engine_version": engine::VERSION,
        "income_year": income_year, "status": "SCORED", "gateway_outcome": "PASSED",
        "gateway_1_passed": true, "gateway_2_passed": true, "failed_gateways": [],
        "scoring_scale": scale, "risk_zone": out["zone"], "risk_level": out["risk_level"],
        "percentages": out["percentages"], "scores": out["scores"], "steps": out["steps"],
        "summary": out["steps"].as_array().and_then(|s| s.last()).and_then(|s| s["working"].as_str()).unwrap_or(""),
        "caveats": [NOT_SAFE_HARBOUR_CAVEAT, ANNUAL_SELF_ASSESSMENT_CAVEAT],
    }))
}
