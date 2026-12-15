// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Policy, reviewed rate records and worksheet schemas are embedded at build time;
//! mutable engine metadata comes from the linked engines with zero runtime filesystem
//! or network reads during resource resolution.
use ato_benchmark_compare::{
    dataset::{self, DataDir},
    report,
};
use payday_super_checker::{calendar, rates};
use serde_json::{Map, Value, json};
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
        ResourceKind::WorksheetSchema(kind) => Ok(worksheet_schema(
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

fn period_argument_enums(entry: &Value) -> BTreeMap<String, Vec<Value>> {
    let mut enums: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    for period in entry["supported_periods"].as_array().unwrap() {
        for (key, val) in period["arguments"].as_object().unwrap() {
            let values = enums.entry(key.clone()).or_default();
            if !values.contains(val) {
                values.push(val.clone());
            }
        }
    }
    enums
}

fn parse_bound(token: &str) -> Option<i64> {
    let trimmed = token.trim_end_matches([',', ':', ';', '.', ')']);
    trimmed.replace(',', "").parse::<i64>().ok()
}

fn apply_integer_constraints(desc: &str, prop: &mut Map<String, Value>) {
    if desc.starts_with("integer 1, 2, 3, 5 or 6") {
        prop.insert("enum".into(), json!([1, 2, 3, 5, 6]));
        return;
    }
    let after_prefix = desc
        .strip_prefix("integer from ")
        .or_else(|| desc.strip_prefix("JSON integer from "))
        .or_else(|| desc.strip_prefix("whole number from "))
        .or_else(|| desc.strip_prefix("integer "));
    let Some(rest) = after_prefix else {
        return;
    };
    let mut words = rest.split_whitespace();
    let Some(lo) = words.next().and_then(parse_bound) else {
        return;
    };
    prop.insert("minimum".into(), json!(lo));
    if words.next() == Some("to")
        && !desc.contains(", or to ")
        && let Some(hi_token) = words.next()
        && let Some(hi) = parse_bound(hi_token)
        && (hi_token.ends_with([',', ':', ';', '.']) || words.next().is_none())
    {
        prop.insert("maximum".into(), json!(hi));
    }
}

fn apply_string_constraints(desc: &str, prop: &mut Map<String, Value>) {
    let is_date = (desc.starts_with("YYYY-MM-DD") && !desc.starts_with("YYYY-MM-DDTHH"))
        || desc.starts_with("date, YYYY-MM-DD")
        || desc.contains("(YYYY-MM-DD)");
    if is_date {
        prop.insert("format".into(), json!("date"));
    } else if desc.starts_with("weekly, fortnightly, monthly or quarterly") {
        prop.insert(
            "enum".into(),
            json!(["weekly", "fortnightly", "monthly", "quarterly"]),
        );
    } else if desc.starts_with("weekly, fortnightly or monthly") {
        prop.insert("enum".into(), json!(["weekly", "fortnightly", "monthly"]));
    } else if desc.starts_with("nsw, vic, qld, wa, sa, tas, act or nt") {
        prop.insert(
            "enum".into(),
            json!(["nsw", "vic", "qld", "wa", "sa", "tas", "act", "nt"]),
        );
    } else if desc.starts_with("resident or foreign_resident") {
        prop.insert("enum".into(), json!(["resident", "foreign_resident"]));
    }
}

fn type_source<'a>(name: &str, desc: &'a str) -> &'a str {
    if desc.contains("as for balancing_adjustment") && !desc.starts_with("AUD") {
        let base = &crate::adapters::tax::WORKSHEETS["balancing_adjustment"];
        base["required_inputs"][name]
            .as_str()
            .or_else(|| base["optional_inputs"][name].as_str())
            .unwrap()
    } else {
        desc
    }
}

fn is_nullable_description(source: &str) -> bool {
    source.contains(" or null")
        || source.contains(", or null")
        || source.starts_with("null, or ")
        || source.starts_with("null or ")
        || source.starts_with("null when ")
        || source.contains(": null when ")
}

fn infer_property_schema(name: &str, desc: &str) -> Map<String, Value> {
    let source = type_source(name, desc);
    let mut prop = Map::new();
    let mut types: Vec<&str> = if source.starts_with("list")
        || source.starts_with("JSON list")
        || source.contains("optional list of")
    {
        vec!["array"]
    } else if source.contains("give an object with ") {
        vec!["string", "object"]
    } else if source.starts_with("object")
        || source.contains("or an object")
        || (source.starts_with("null, or ") && source.contains('{'))
    {
        vec!["object"]
    } else if source.starts_with("boolean") {
        vec!["boolean"]
    } else if source.starts_with("integer")
        || source.starts_with("JSON integer")
        || source.starts_with("whole number")
    {
        apply_integer_constraints(source, &mut prop);
        vec!["integer"]
    } else {
        apply_string_constraints(source, &mut prop);
        vec!["string"]
    };
    if types != ["array"] && is_nullable_description(source) {
        types.push("null");
    }
    let ty = if types.len() == 1 {
        json!(types[0])
    } else {
        json!(types)
    };
    prop.insert("type".into(), ty);
    prop.insert("description".into(), json!(desc));
    prop
}

fn property_schema(
    kind: &str,
    name: &str,
    desc: &str,
    period_enums: &BTreeMap<String, Vec<Value>>,
    methods: &[Value],
) -> Value {
    if name == "kind" {
        return json!({
            "type": "string",
            "const": kind,
            "description": format!("Worksheet kind identifier ({kind})."),
        });
    }
    if name == "scope_confirmed" {
        return json!({
            "type": "boolean",
            "const": true,
            "description": desc,
        });
    }
    if let Some(values) = period_enums.get(name) {
        let ty = if values[0].is_i64() {
            "integer"
        } else {
            "string"
        };
        return json!({"type": ty, "enum": values, "description": desc});
    }
    if name == "method" && !methods.is_empty() {
        return json!({"type": "string", "enum": methods, "description": desc});
    }
    Value::Object(infer_property_schema(name, desc))
}

fn worksheet_schema(kind: &str, uri: &str, entry: &Value) -> Value {
    let period_enums = period_argument_enums(entry);
    let methods = entry["methods"].as_array().unwrap();
    let required_inputs = entry["required_inputs"].as_object().unwrap();
    let required: Vec<Value> = required_inputs.keys().map(|k| json!(k)).collect();
    let mut properties = Map::new();
    for (name, desc) in required_inputs {
        properties.insert(
            name.clone(),
            property_schema(kind, name, desc.as_str().unwrap(), &period_enums, methods),
        );
    }
    if let Some(optional_inputs) = entry.get("optional_inputs").and_then(Value::as_object) {
        for (name, desc) in optional_inputs {
            properties.insert(
                name.clone(),
                property_schema(kind, name, desc.as_str().unwrap(), &period_enums, methods),
            );
        }
    }
    json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "$id": uri,
        "title": format!("{kind} worksheet facts"),
        "description": entry["scope"],
        "$comment": format!(
            "Facts schema for calculate_tax_worksheet (kind={kind}, australian-tax-calculators {}). Money format: {} Source checked: {}.",
            australian_tax_calculators::engine::VERSION,
            entry["money_format"].as_str().unwrap(),
            entry["source_checked"].as_str().unwrap(),
        ),
        "type": "object",
        "additionalProperties": false,
        "required": required,
        "properties": Value::Object(properties),
        "examples": [entry["example"]["facts"].clone()],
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
#[path = "rate_id.rs"]
mod rate_id;

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn disclaimer_requires_the_worksheet_placeholder() {
        assert_eq!(
            render_policy_value(
                "aus-accounting://disclaimer",
                json!("missing"),
                &DataDir::Shipped,
                None,
            )
            .unwrap_err(),
            "disclaimer"
        );
    }

    #[test]
    fn a_benchmark_file_that_does_not_load_fails_the_years_resource() {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join("scratch")
            .join(format!("resources-benchmarks-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("benchmarks-2025-26.json"), "{}").unwrap();
        let path = ato_benchmark_compare::py::PyPath::new(dir.to_str().unwrap());
        let error = render_policy_value(
            "aus-accounting://benchmark-dataset-years",
            json!({}),
            &DataDir::Path(&path),
            None,
        )
        .unwrap_err();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(error.contains("benchmarks-2025-26.json"), "{error}");
        assert!(
            error.ends_with(": schema version None is not supported by this release (expected 1)"),
            "{error}"
        );
    }

    #[test]
    fn a_missing_calendar_override_fails_payday_coverage() {
        let err = render_policy_value(
            "aus-accounting://payday-coverage",
            json!({}),
            &DataDir::Shipped,
            Some("nonexistent-calendar.json"),
        )
        .unwrap_err();
        assert!(!err.is_empty());
    }

    #[test]
    fn all_policy_resources_resolve_with_declared_mime_types() {
        for (uri, mime) in [
            ("aus-accounting://scope", "application/json"),
            ("aus-accounting://disclaimer", "text/markdown"),
            ("aus-accounting://div7a-scope", "text/markdown"),
            (
                "aus-accounting://benchmark-dataset-years",
                "application/json",
            ),
            ("aus-accounting://component-versions", "application/json"),
            ("aus-accounting://payday-coverage", "application/json"),
        ] {
            let payload = result(uri).unwrap();
            assert_eq!(payload["contents"][0]["uri"], uri);
            assert_eq!(payload["contents"][0]["mimeType"], mime);
            assert!(!payload["contents"][0]["text"].as_str().unwrap().is_empty());
        }
    }

    #[test]
    fn resource_templates_advertise_rate_and_worksheet_schema_uris() {
        let listed_templates = templates();
        let listed = listed_templates.as_array().unwrap();
        assert_eq!(listed.len(), 2);
        assert_eq!(listed[0]["uriTemplate"], "aus-accounting://rates/{id}");
        assert_eq!(listed[0]["mimeType"], "application/json");
        assert_eq!(
            listed[1]["uriTemplate"],
            "aus-accounting://worksheets/{kind}/schema"
        );
        assert_eq!(listed[1]["mimeType"], "application/schema+json");
    }

    #[test]
    fn rate_index_and_every_rate_record_resource_match_bundled_records() {
        let rates_res = result("aus-accounting://rates").unwrap();
        assert_eq!(rates_res["contents"][0]["uri"], "aus-accounting://rates");
        assert_eq!(rates_res["contents"][0]["mimeType"], "application/json");
        let index: Value =
            serde_json::from_str(rates_res["contents"][0]["text"].as_str().unwrap()).unwrap();
        assert_eq!(index["bundled_data"], true);
        assert_eq!(index["live_lookup"], false);
        assert_eq!(index["currency"], "NOT_ESTABLISHED");
        let entries = index["rates"].as_array().unwrap();
        assert_eq!(
            entries.len(),
            crate::adapters::reviewed_rates::ENTRIES.len()
        );
        assert_eq!(index["count"], entries.len());

        for entry in entries {
            let id = entry["id"].as_str().unwrap();
            let uri = entry["uri"].as_str().unwrap();
            assert_eq!(uri, format!("aus-accounting://rates/{id}"));
            let item = result(uri).unwrap();
            assert_eq!(item["contents"][0]["uri"], uri);
            assert_eq!(item["contents"][0]["mimeType"], "application/json");
            let payload: Value =
                serde_json::from_str(item["contents"][0]["text"].as_str().unwrap()).unwrap();
            assert_eq!(payload["uri"], uri);
            assert_eq!(
                payload["record"],
                crate::adapters::reviewed_rates::RECORDS[id]
            );
        }
    }

    #[test]
    fn worksheet_index_and_every_schema_are_typed_and_validate_examples() {
        let ws_res = result("aus-accounting://worksheets").unwrap();
        assert_eq!(ws_res["contents"][0]["uri"], "aus-accounting://worksheets");
        assert_eq!(ws_res["contents"][0]["mimeType"], "application/json");
        let index: Value =
            serde_json::from_str(ws_res["contents"][0]["text"].as_str().unwrap()).unwrap();
        assert_eq!(index["engine"], "australian-tax-calculators");
        let entries = index["worksheets"].as_array().unwrap();
        let catalogue = crate::adapters::tax::WORKSHEETS.as_object().unwrap();
        assert_eq!(entries.len(), catalogue.len());
        assert_eq!(index["count"], catalogue.len());

        for entry in entries {
            let kind = entry["kind"].as_str().unwrap();
            let uri = entry["uri"].as_str().unwrap();
            assert_eq!(uri, format!("aus-accounting://worksheets/{kind}/schema"));
            let item = result(uri).unwrap();
            assert_eq!(item["contents"][0]["mimeType"], "application/schema+json");
            let text = item["contents"][0]["text"].as_str().unwrap();
            assert!(!text.contains("\"$ref\""), "{kind} must be self-contained");
            let schema: Value = serde_json::from_str(text).unwrap();
            assert_eq!(schema["$id"], uri);
            assert_eq!(schema["additionalProperties"], false);
            for (field, prop) in schema["properties"].as_object().unwrap() {
                assert!(prop.get("type").is_some(), "{kind}.{field} missing type");
            }
            let example = &catalogue[kind]["example"]["facts"];
            assert_eq!(
                crate::contracts::validate_schema(&schema, example),
                Ok(()),
                "{kind}"
            );
        }
    }

    #[test]
    fn worksheet_schemas_reject_wrong_types_and_out_of_range_values() {
        let check_err = |kind: &str, key: &str, val: Value| -> String {
            let schema = read(&format!("aus-accounting://worksheets/{kind}/schema")).unwrap();
            let mut facts = crate::adapters::tax::WORKSHEETS[kind]["example"]["facts"].clone();
            facts[key] = val;
            crate::contracts::validate_schema(&schema, &facts)
                .expect_err(&format!("{kind}.{key} must reject invalid value"))
        };
        check_err("gst", "unexpected_field", json!(true));
        check_err("gst", "scope_confirmed", json!(false));
        check_err("depreciation", "effective_life", json!(4));
        check_err(
            "residential_vacancy_fee",
            "residentially_occupied_days",
            json!("180"),
        );
        check_err("payg_withholding", "scale", json!(7));
        check_err("payg_withholding", "pay_period", json!("annual"));
        check_err("study_loan_withholding", "scale", json!(4));
        check_err("quarterly_sg", "quarter", json!(5));
        check_err("fbt_instalment", "quarter", json!(0));
        let date_err = check_err(
            "residential_vacancy_fee",
            "vacancy_year_start",
            json!("not-a-date"),
        );
        assert!(
            date_err.contains("date"),
            "expected date-format error, got: {date_err}"
        );
        check_err("payroll_tax", "jurisdiction", json!("nz"));
    }

    #[test]
    fn nullable_worksheet_properties_and_period_dedup_match_engine_contracts() {
        let nsw = read("aus-accounting://worksheets/non_resident_withholding/schema").unwrap();
        assert_eq!(
            nsw["properties"]["treaty_rate"]["type"],
            json!(["string", "null"])
        );
        let franking = read("aus-accounting://worksheets/franking_account/schema").unwrap();
        assert_eq!(
            franking["properties"]["last_benchmark"]["type"],
            json!(["object", "null"])
        );
        assert_eq!(
            period_argument_enums(&json!({
                "supported_periods": [
                    {"arguments": {"year": "2026-27"}},
                    {"arguments": {"year": "2026-27"}}
                ]
            }))["year"],
            vec![json!("2026-27")]
        );
    }

    #[test]
    fn malicious_and_invalid_resource_uris_are_rejected_without_panic() {
        let oversized = format!("aus-accounting://rates/{}", "a".repeat(MAX_URI_LEN));
        let invalid_uris = [
            oversized.as_str(),
            "",
            "http://example.com/rates",
            "https://duguid.com.au/mcp",
            "file:///etc/passwd",
            "AUS-ACCOUNTING://scope",
            "aus-accounting://",
            "aus-accounting://evil-authority",
            "aus-accounting://evil.example/rates",
            "aus-accounting://other/foo",
            "aus-accounting://scope/extra",
            "aus-accounting://rates/",
            "aus-accounting://rates/--",
            "aus-accounting://rates/-bad",
            "aus-accounting://rates/bad-",
            "aus-accounting://rates/bad--id",
            "aus-accounting://rates/..",
            "aus-accounting://rates/../scope",
            "aus-accounting://rates/%2e%2e/scope",
            "aus-accounting://rates/concessional-cap-2026-27%00",
            "aus-accounting://rates\\concessional-cap-2026-27",
            "aus-accounting://user@rates/concessional-cap-2026-27",
            "aus-accounting://rates:443/concessional-cap-2026-27",
            "aus-accounting://rates/concessional-cap-2026-27#frag",
            "aus-accounting://rates/concessional-cap-2026-27?as_at=2026-07-01",
            "aus-accounting://rates/concessional-cap-2026-27/extra",
            "aus-accounting://rates//concessional-cap-2026-27",
            "aus-accounting://worksheets/gst",
            "aus-accounting://worksheets/gst/other",
            "aus-accounting://worksheets/gst/schema/extra",
            "aus-accounting://worksheets/../gst/schema",
            "aus-accounting://worksheets//schema",
        ];
        for uri in invalid_uris {
            assert!(
                matches!(result(uri), Err(ResourceError::InvalidUri(_))),
                "expected InvalidUri for {uri:?}"
            );
            assert!(read(uri).is_err(), "read() must reject {uri:?}");
        }
    }

    #[test]
    fn missing_well_formed_resource_uris_return_not_found() {
        for missing in [
            "aus-accounting://unknown",
            "aus-accounting://rates/no-such-rate",
            "aus-accounting://worksheets/no_such_kind/schema",
        ] {
            let expected = format!("Unknown resource: {missing}");
            assert!(matches!(
                result(missing),
                Err(ResourceError::NotFound(msg)) if msg == expected
            ));
            assert_eq!(read(missing).unwrap_err(), expected);
        }
        for (err, msg) in [
            (ResourceError::InvalidUri("a".into()), "a"),
            (ResourceError::NotFound("b".into()), "b"),
            (ResourceError::Internal("c".into()), "c"),
        ] {
            assert!(!format!("{err:?}").is_empty());
            assert_eq!(error_message(err), msg);
        }
    }

    #[test]
    fn rate_id_extractor_decodes_json_escapes_and_rejects_bad_ids() {
        assert_eq!(
            rate_id::extract_id(r#"{"id":"a\u002db"}"#).as_deref(),
            Ok("a-b")
        );
        assert_eq!(
            rate_id::extract_id(r#"{"nested":{"id":"ignored"},"id":"top-level"}"#).as_deref(),
            Ok("top-level")
        );
        for bad in [
            "{not json",
            r#"{"nested":{"id":"only-nested"}}"#,
            r#"{"id":123}"#,
            r#"{"id":""}"#,
            r#"{"id":"-lead"}"#,
            r#"{"id":"trail-"}"#,
            r#"{"id":"double--dash"}"#,
            r#"{"id":"Upper"}"#,
        ] {
            assert!(rate_id::extract_id(bad).is_err(), "must reject {bad}");
        }
    }
}
