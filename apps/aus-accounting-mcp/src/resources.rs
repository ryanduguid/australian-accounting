// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Policy, reviewed rate records and worksheet schemas are embedded at build time;
//! mutable engine metadata comes from the linked engines with zero runtime filesystem
//! or network reads during resource resolution.
mod worksheet_schema;

use ato_benchmark_compare::{
    dataset::{self, DataDir},
    report,
};
use payday_super_checker::{calendar, rates};
use serde_json::{Value, json};
use std::{collections::BTreeMap, sync::LazyLock};

const MAX_URI_LEN: usize = 256;

const CONCRETE_AUTHORITIES: [&str; 9] = [
    "scope",
    "disclaimer",
    "div7a-scope",
    "benchmark-dataset-years",
    "component-versions",
    "payday-coverage",
    "rates",
    "worksheets",
    // Retained for frozen legacy-wire parity (`aus-accounting://unknown`).
    "unknown",
];

static POLICY: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../data/resource-policy.v1.json")).unwrap()
});

pub const RETRIEVAL_FOLDERS: [&str; 3] = [
    "AUS_ACCOUNTING_LIBRARY_ROOT",
    "AUS_ACCOUNTING_CORPUS_ROOT",
    "AUS_ACCOUNTING_RULINGS_ROOT",
];

#[derive(Debug)]
pub enum ResourceError {
    InvalidUri(String),
    NotFound(String),
    Internal(String),
}

enum ResourceKind {
    Policy(&'static str),
    RateIndex,
    WorksheetIndex,
    RateRecord(&'static str),
    WorksheetSchema(&'static str),
}

struct Descriptor {
    mime_type: &'static str,
    kind: ResourceKind,
}

static DESCRIPTORS: LazyLock<BTreeMap<String, Descriptor>> = LazyLock::new(|| {
    let mut map = BTreeMap::new();
    for entry in crate::contracts::CATALOGUE["resources"].as_array().unwrap() {
        let uri = entry["uri"].as_str().unwrap();
        let mime_type = entry["mimeType"].as_str().unwrap();
        let kind = match uri {
            "aus-accounting://rates" => ResourceKind::RateIndex,
            "aus-accounting://worksheets" => ResourceKind::WorksheetIndex,
            other => {
                assert!(POLICY.get(other).is_some(), "missing policy for {other}");
                ResourceKind::Policy(other)
            }
        };
        let previous = map.insert(uri.to_owned(), Descriptor { mime_type, kind });
        assert!(previous.is_none(), "duplicate concrete resource {uri}");
    }
    for (id, uri, _) in crate::adapters::reviewed_rates::ENTRIES {
        let previous = map.insert(
            (*uri).to_owned(),
            Descriptor {
                mime_type: "application/json",
                kind: ResourceKind::RateRecord(id),
            },
        );
        assert!(previous.is_none(), "duplicate rate resource {uri}");
    }
    for kind in crate::adapters::tax::WORKSHEETS.as_object().unwrap().keys() {
        let uri = format!("aus-accounting://worksheets/{kind}/schema");
        let previous = map.insert(
            uri,
            Descriptor {
                mime_type: "application/schema+json",
                kind: ResourceKind::WorksheetSchema(kind.as_str()),
            },
        );
        assert!(previous.is_none(), "duplicate worksheet schema {kind}");
    }
    map
});

/// Resource templates advertised by `resources/templates/list`.
pub fn templates() -> Value {
    json!([
        {
            "name": "reviewed-rate-record",
            "title": "Reviewed ATO rate or threshold record",
            "uriTemplate": "aus-accounting://rates/{id}",
            "description": "Read one bundled, reviewed ATO rate or threshold record by canonical id from aus-accounting://rates, including value, unit, period, source URL, retrieval date, verbatim quote and point-in-time limitations.",
            "mimeType": "application/json"
        },
        {
            "name": "worksheet-schema",
            "title": "Tax and super worksheet facts JSON Schema",
            "uriTemplate": "aus-accounting://worksheets/{kind}/schema",
            "description": "Read the self-contained JSON Schema (Draft 2020-12) for one worksheet kind's facts object accepted by calculate_tax_worksheet, from aus-accounting://worksheets.",
            "mimeType": "application/schema+json"
        }
    ])
}

fn is_slug(text: &str, allow_underscore: bool) -> bool {
    !text.is_empty()
        && !text.starts_with('-')
        && !text.ends_with('-')
        && !text.contains("--")
        && text.bytes().all(|b| {
            b.is_ascii_lowercase()
                || b.is_ascii_digit()
                || b == b'-'
                || (allow_underscore && b == b'_')
        })
}

fn validate_uri(uri: &str) -> Result<(), ResourceError> {
    if uri.len() > MAX_URI_LEN {
        return Err(ResourceError::InvalidUri(
            "Resource URI exceeds maximum length".into(),
        ));
    }
    let Some(rest) = uri.strip_prefix("aus-accounting://") else {
        return Err(ResourceError::InvalidUri(
            "Unsupported resource URI scheme; expected aus-accounting://".into(),
        ));
    };
    if rest.contains(['?', '#', '\\', '%', '@', ':']) {
        return Err(ResourceError::InvalidUri(
            "Resource URI contains disallowed characters".into(),
        ));
    }
    let (authority, path) = match rest.split_once('/') {
        Some((authority, path)) => (authority, Some(path)),
        None => (rest, None),
    };
    if !is_slug(authority, false) {
        return Err(ResourceError::InvalidUri(
            "Invalid resource URI authority".into(),
        ));
    }
    match (authority, path) {
        (auth, None) if CONCRETE_AUTHORITIES.contains(&auth) => Ok(()),
        ("rates", Some(id)) if is_slug(id, false) => Ok(()),
        ("worksheets", Some(tail))
            if tail
                .strip_suffix("/schema")
                .is_some_and(|kind| is_slug(kind, true)) =>
        {
            Ok(())
        }
        _ => Err(ResourceError::InvalidUri(
            "Invalid resource URI authority or path".into(),
        )),
    }
}

fn resolve(uri: &str) -> Result<(&'static str, &'static Descriptor, Value), ResourceError> {
    validate_uri(uri)?;
    let (canonical_uri, descriptor) = DESCRIPTORS
        .get_key_value(uri)
        .ok_or_else(|| ResourceError::NotFound(format!("Unknown resource: {uri}")))?;
    render(canonical_uri, descriptor).map(|value| (canonical_uri.as_str(), descriptor, value))
}

fn render(uri: &str, descriptor: &Descriptor) -> Result<Value, ResourceError> {
    match &descriptor.kind {
        ResourceKind::Policy(policy_uri) => {
            render_policy(policy_uri).map_err(ResourceError::Internal)
        }
        ResourceKind::RateIndex => Ok(rate_index()),
        ResourceKind::WorksheetIndex => Ok(worksheet_index()),
        ResourceKind::RateRecord(id) => Ok(rate_record(id, uri)),
        ResourceKind::WorksheetSchema(kind) => Ok(worksheet_schema::build(
            kind,
            uri,
            &crate::adapters::tax::WORKSHEETS[*kind],
        )),
    }
}

fn render_policy(uri: &str) -> Result<Value, String> {
    render_policy_value(uri, POLICY[uri].clone(), &DataDir::Shipped, None)
}

fn render_policy_value(
    uri: &str,
    mut value: Value,
    benchmarks: &DataDir,
    calendar_path: Option<&str>,
) -> Result<Value, String> {
    match uri {
        "aus-accounting://scope" => configure_scope(&mut value),
        "aus-accounting://disclaimer" => value = disclaimer(value)?,
        "aus-accounting://component-versions" => {
            value["server"]["version"] = json!(crate::VERSION);
            value["engines"] = json!([
                {"distribution":"ato-benchmark-compare","version":ato_benchmark_compare::VERSION},
                {"distribution":"div7a-loan-review","version":div7a_loan_review::VERSION},
                {"distribution":"payday-super-checker","version":payday_super_checker::VERSION},
                {"distribution":"australian-tax-calculators","version":australian_tax_calculators::engine::VERSION},
                {"distribution":"gst-review","version":gst_review::VERSION},
                {"distribution":"lodgment-calendar","version":lodgment_calendar::VERSION}]);
        }
        "aus-accounting://benchmark-dataset-years" => benchmark_years(&mut value, benchmarks)?,
        "aus-accounting://payday-coverage" => payday_coverage(&mut value, calendar_path)?,
        _ => {}
    }
    Ok(value)
}

fn payday_coverage(value: &mut Value, calendar_path: Option<&str>) -> Result<(), String> {
    let calendar = calendar::load_calendar(calendar_path).map_err(|e| e.message())?;
    let gic = rates::load_gic().expect("embedded GIC table");
    value["engine_version"] = json!(payday_super_checker::VERSION);
    value["law_content_date"] = json!(payday_super_checker::LAW_CONTENT_DATE);
    value["calendar"] = json!({"verified_from":calendar.verified_from.isoformat(),"verified_until":calendar.verified_until.isoformat(),"coverage_until":calendar.coverage_until.isoformat()});
    value["gic"]["known_until"] = json!(gic.last_known().isoformat());
    value["gic"]["provenance"] = json!(gic.provenance());
    Ok(())
}

fn rate_index() -> Value {
    let rates: Vec<Value> = crate::adapters::reviewed_rates::ENTRIES
        .iter()
        .map(|(id, uri, _)| {
            let record = &crate::adapters::reviewed_rates::RECORDS[*id];
            json!({
                "id": id,
                "title": record["label"],
                "uri": uri,
                "unit": record["unit"],
                "period": record["period"],
                "source_url": record["source_url"],
                "retrieved_at": record["retrieved_at"],
            })
        })
        .collect();
    json!({
        "bundled_data": true,
        "live_lookup": false,
        "covered_years": crate::adapters::reviewed_rates::covered_years(),
        "currency": "NOT_ESTABLISHED",
        "statement": crate::adapters::reviewed_rates::STATEMENT,
        "count": rates.len(),
        "rates": rates,
    })
}

fn rate_record(id: &str, uri: &str) -> Value {
    json!({
        "uri": uri,
        "bundled_data": true,
        "live_lookup": false,
        "covered_years": crate::adapters::reviewed_rates::covered_years(),
        "currency": "NOT_ESTABLISHED",
        "statement": crate::adapters::reviewed_rates::STATEMENT,
        "record": crate::adapters::reviewed_rates::RECORDS[id].clone(),
    })
}

fn worksheet_index() -> Value {
    let worksheets: Vec<Value> = crate::adapters::tax::WORKSHEETS
        .as_object()
        .unwrap()
        .iter()
        .map(|(kind, entry)| {
            let periods: Vec<&str> = entry["supported_periods"]
                .as_array()
                .unwrap()
                .iter()
                .map(|p| p["id"].as_str().unwrap())
                .collect();
            json!({
                "kind": kind,
                "title": format!("{kind} worksheet"),
                "description": entry["scope"],
                "uri": format!("aus-accounting://worksheets/{kind}/schema"),
                "supported_periods": periods,
                "source_checked": entry["source_checked"],
            })
        })
        .collect();
    json!({
        "engine": "australian-tax-calculators",
        "engine_version": australian_tax_calculators::engine::VERSION,
        "bundled_data": true,
        "live_lookup": false,
        "tool": "calculate_tax_worksheet",
        "count": worksheets.len(),
        "worksheets": worksheets,
    })
}

fn error_message(error: ResourceError) -> String {
    match error {
        ResourceError::InvalidUri(m) | ResourceError::NotFound(m) | ResourceError::Internal(m) => m,
    }
}

pub fn read(uri: &str) -> Result<Value, String> {
    resolve(uri)
        .map(|(_, _, value)| value)
        .map_err(error_message)
}

fn configure_scope(value: &mut Value) {
    let reviews = &mut value["review_tools"];
    reviews["itr_label"] = json!(
        "Find a sourced individual return destination by income year, channel and item. Keep unmapped destinations open."
    );
    reviews["validate_bsb_format"] = json!(
        "Test a BSB's 6 digit format; proves no institution, branch or account, and holds no BSB directory."
    );
    reviews["validate_account_number_format"] = json!(
        "Test a bank account number against the 9 character BECS field; proves no account, payee or BSB match."
    );
    for name in [
        "get_bas_preparation_checklist",
        "calculate_business_days",
        "calculate_part_ivc_objection_deadline",
        "score_pcg_2021_4_risk",
    ] {
        reviews[name] = crate::contracts::tool(name).unwrap()["description"].clone();
    }
    value["calculation_worksheets"] = crate::adapters::tax::WORKSHEETS.clone();
    for name in RETRIEVAL_FOLDERS {
        let configured = std::env::var_os(name)
            .filter(|s| !s.is_empty())
            .is_some_and(|p| std::path::Path::new(&p).is_dir());
        value["retrieval_folders_configured"][name] = json!(configured);
    }
}

fn disclaimer(value: Value) -> Result<Value, String> {
    let (head, tail) = value
        .as_str()
        .unwrap()
        .split_once("{worksheet_scopes}")
        .ok_or("disclaimer")?;
    let scopes = crate::adapters::tax::WORKSHEETS
        .as_object()
        .unwrap()
        .iter()
        .map(|(kind, entry)| format!("{kind}: {}", entry["scope"].as_str().unwrap()))
        .collect::<Vec<_>>()
        .join("\n");
    Ok(json!(format!("{head}{scopes}{tail}")))
}

fn benchmark_years(value: &mut Value, dir: &DataDir) -> Result<(), String> {
    let years = dataset::available_years(dir);
    value["engine_version"] = json!(ato_benchmark_compare::VERSION);
    value["latest_benchmark_year"] = json!(years.last());
    value["datasets"] = Value::Array(
        years
            .iter()
            .map(|year| {
                let data = dataset::load(Some(year), dir).map_err(|e| e.to_string())?;
                Ok(json!({"benchmark_year":data.year,"business_types":data.business_types.len(),"source":report::raw_json(&data.source)}))
            })
            .collect::<Result<_, String>>()?,
    );
    Ok(())
}

pub fn result(uri: &str) -> Result<Value, ResourceError> {
    let (canonical_uri, descriptor, value) = resolve(uri)?;
    let text = if let Value::String(text) = value {
        text
    } else {
        serde_json::to_string_pretty(&value).unwrap()
    };
    Ok(json!({
        "contents": [{
            "uri": canonical_uri,
            "mimeType": descriptor.mime_type,
            "text": text,
        }]
    }))
}

#[cfg(test)]
#[path = "rate_records_build.rs"]
mod rate_records_build;
#[cfg(test)]
mod tests;
