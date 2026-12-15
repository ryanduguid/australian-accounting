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

static POLICY: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../data/resource-policy.v1.json")).unwrap()
});

pub const RETRIEVAL_FOLDERS: [&str; 3] = [
    "AUS_ACCOUNTING_LIBRARY_ROOT",
    "AUS_ACCOUNTING_CORPUS_ROOT",
    "AUS_ACCOUNTING_RULINGS_ROOT",
];

#[derive(Debug, PartialEq, Eq)]
pub enum ResourceError {
    InvalidUri(String),
    NotFound(String),
    Internal(String),
}

impl ResourceError {
    pub fn into_message(self) -> String {
        match self {
            Self::InvalidUri(message) | Self::NotFound(message) | Self::Internal(message) => {
                message
            }
        }
    }
}

enum ResourceKind {
    Policy(&'static str),
    RateIndex,
    WorksheetIndex,
    RateRecord(&'static str),
    WorksheetSchema(&'static str),
}

struct Descriptor {
    uri: String,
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
        let previous = map.insert(
            uri.to_owned(),
            Descriptor {
                uri: uri.to_owned(),
                mime_type,
                kind,
            },
        );
        assert!(previous.is_none(), "duplicate concrete resource {uri}");
    }
    for (id, uri, _) in crate::adapters::reviewed_rates::ENTRIES {
        let previous = map.insert(
            (*uri).to_owned(),
            Descriptor {
                uri: (*uri).to_owned(),
                mime_type: "application/json",
                kind: ResourceKind::RateRecord(id),
            },
        );
        assert!(previous.is_none(), "duplicate rate resource {uri}");
    }
    for kind in crate::adapters::tax::WORKSHEETS.as_object().unwrap().keys() {
        let uri = format!("aus-accounting://worksheets/{kind}/schema");
        let previous = map.insert(
            uri.clone(),
            Descriptor {
                uri,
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
        (_, None) => Ok(()),
        ("rates", Some(id)) if is_slug(id, false) => Ok(()),
        ("worksheets", Some(tail))
            if tail
                .strip_suffix("/schema")
                .is_some_and(|kind| is_slug(kind, true)) =>
        {
            Ok(())
        }
        _ => Err(ResourceError::InvalidUri(
            "Invalid resource URI path".into(),
        )),
    }
}

fn resolve(uri: &str) -> Result<(&'static Descriptor, Value), ResourceError> {
    validate_uri(uri)?;
    let descriptor = DESCRIPTORS
        .get(uri)
        .ok_or_else(|| ResourceError::NotFound(format!("Unknown resource: {uri}")))?;
    let value = render(descriptor)?;
    Ok((descriptor, value))
}

fn render(descriptor: &Descriptor) -> Result<Value, ResourceError> {
    match &descriptor.kind {
        ResourceKind::Policy(uri) => render_policy(uri),
        ResourceKind::RateIndex => Ok(rate_index()),
        ResourceKind::WorksheetIndex => Ok(worksheet_index()),
        ResourceKind::RateRecord(id) => Ok(rate_record(id, &descriptor.uri)),
        ResourceKind::WorksheetSchema(kind) => Ok(worksheet_schema(
            kind,
            &descriptor.uri,
            &crate::adapters::tax::WORKSHEETS[*kind],
        )),
    }
}

fn render_policy(uri: &str) -> Result<Value, ResourceError> {
    let mut value = POLICY[uri].clone();
    match uri {
        "aus-accounting://scope" => configure_scope(&mut value),
        "aus-accounting://disclaimer" => {
            value = disclaimer(value).map_err(ResourceError::Internal)?;
        }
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
        "aus-accounting://benchmark-dataset-years" => {
            benchmark_years(&mut value, &DataDir::Shipped).map_err(ResourceError::Internal)?;
        }
        "aus-accounting://payday-coverage" => {
            let calendar =
                calendar::load_calendar(None).map_err(|e| ResourceError::Internal(e.message()))?;
            let gic = rates::load_gic().map_err(|e| ResourceError::Internal(e.message()))?;
            value["engine_version"] = json!(payday_super_checker::VERSION);
            value["law_content_date"] = json!(payday_super_checker::LAW_CONTENT_DATE);
            value["calendar"] = json!({"verified_from":calendar.verified_from.isoformat(),"verified_until":calendar.verified_until.isoformat(),"coverage_until":calendar.coverage_until.isoformat()});
            value["gic"]["known_until"] = json!(gic.last_known().isoformat());
            value["gic"]["provenance"] = json!(gic.provenance());
        }
        _ => {}
    }
    Ok(value)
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

fn infer_property_type(desc: &str) -> Option<Value> {
    let nullable = desc.contains(" or null") || desc.contains(", or null");
    let base = if desc.starts_with("AUD")
        || desc.starts_with("YYYY-MM-DD")
        || desc.starts_with("decimal")
        || desc.starts_with("fraction")
        || desc.starts_with("per cent")
    {
        "string"
    } else if desc.starts_with("boolean") {
        "boolean"
    } else if desc.starts_with("integer") {
        "integer"
    } else if desc.starts_with("list") {
        "array"
    } else if desc.starts_with("object") {
        "object"
    } else {
        return None;
    };
    Some(if nullable {
        json!([base, "null"])
    } else {
        json!(base)
    })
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
        return json!({
            "type": ty,
            "enum": values,
            "description": desc,
        });
    }
    if name == "method" && !methods.is_empty() {
        return json!({
            "type": "string",
            "enum": methods,
            "description": desc,
        });
    }
    let mut prop = Map::new();
    if let Some(ty) = infer_property_type(desc) {
        prop.insert("type".into(), ty);
    }
    prop.insert("description".into(), json!(desc));
    Value::Object(prop)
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

pub fn read(uri: &str) -> Result<Value, String> {
    resolve(uri)
        .map(|(_, value)| value)
        .map_err(ResourceError::into_message)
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
    let (descriptor, value) = resolve(uri)?;
    let text = if let Value::String(text) = value {
        text
    } else {
        serde_json::to_string_pretty(&value).unwrap()
    };
    Ok(json!({
        "contents": [{
            "uri": descriptor.uri,
            "mimeType": descriptor.mime_type,
            "text": text,
        }]
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn disclaimer_requires_the_worksheet_placeholder() {
        assert_eq!(disclaimer(json!("missing")).unwrap_err(), "disclaimer");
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
        let error = benchmark_years(&mut json!({}), &DataDir::Path(&path)).unwrap_err();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(error.contains("benchmarks-2025-26.json"), "{error}");
        assert!(
            error.ends_with(": schema version None is not supported by this release (expected 1)"),
            "{error}"
        );
    }

    #[test]
    fn resource_templates_and_index_resources_cover_all_rates_and_worksheets() {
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

        let rates_res = result("aus-accounting://rates").unwrap();
        assert_eq!(rates_res["contents"][0]["uri"], "aus-accounting://rates");
        assert_eq!(rates_res["contents"][0]["mimeType"], "application/json");
        let rates_index: Value =
            serde_json::from_str(rates_res["contents"][0]["text"].as_str().unwrap()).unwrap();
        assert_eq!(rates_index["bundled_data"], true);
        assert_eq!(rates_index["live_lookup"], false);
        assert_eq!(rates_index["currency"], "NOT_ESTABLISHED");
        let entries = rates_index["rates"].as_array().unwrap();
        assert_eq!(
            entries.len(),
            crate::adapters::reviewed_rates::ENTRIES.len()
        );
        assert_eq!(rates_index["count"], entries.len());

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
            assert_eq!(payload["bundled_data"], true);
            assert_eq!(payload["live_lookup"], false);
            assert_eq!(payload["currency"], "NOT_ESTABLISHED");
            assert_eq!(
                payload["record"],
                crate::adapters::reviewed_rates::RECORDS[id]
            );
        }

        let ws_res = result("aus-accounting://worksheets").unwrap();
        assert_eq!(ws_res["contents"][0]["uri"], "aus-accounting://worksheets");
        assert_eq!(ws_res["contents"][0]["mimeType"], "application/json");
        let ws_index: Value =
            serde_json::from_str(ws_res["contents"][0]["text"].as_str().unwrap()).unwrap();
        assert_eq!(ws_index["engine"], "australian-tax-calculators");
        assert_eq!(ws_index["bundled_data"], true);
        assert_eq!(ws_index["live_lookup"], false);
        let ws_entries = ws_index["worksheets"].as_array().unwrap();
        let catalogue = crate::adapters::tax::WORKSHEETS.as_object().unwrap();
        assert_eq!(ws_entries.len(), catalogue.len());
        assert_eq!(ws_index["count"], catalogue.len());

        for entry in ws_entries {
            let kind = entry["kind"].as_str().unwrap();
            let uri = entry["uri"].as_str().unwrap();
            assert_eq!(uri, format!("aus-accounting://worksheets/{kind}/schema"));
            let item = result(uri).unwrap();
            assert_eq!(item["contents"][0]["uri"], uri);
            assert_eq!(item["contents"][0]["mimeType"], "application/schema+json");
            let schema_text = item["contents"][0]["text"].as_str().unwrap();
            assert!(
                !schema_text.contains("\"$ref\""),
                "{kind} schema must be self-contained"
            );
            let schema: Value = serde_json::from_str(schema_text).unwrap();
            assert_eq!(schema["$id"], uri);
            assert_eq!(schema["additionalProperties"], false);
            let example = &catalogue[kind]["example"]["facts"];
            assert_eq!(
                crate::contracts::validate_schema(&schema, example),
                Ok(()),
                "{kind}"
            );

            let mut extra = example.clone();
            extra["unexpected_field"] = json!(true);
            assert!(
                crate::contracts::validate_schema(&schema, &extra).is_err(),
                "{kind} accepted unexpected_field"
            );

            let mut wrong_scope = example.clone();
            wrong_scope["scope_confirmed"] = json!(false);
            assert!(
                crate::contracts::validate_schema(&schema, &wrong_scope).is_err(),
                "{kind} accepted scope_confirmed=false"
            );
        }
    }

    #[test]
    fn malicious_invalid_and_missing_resource_uris_are_rejected_without_panic() {
        let oversized = format!("aus-accounting://rates/{}", "a".repeat(MAX_URI_LEN));
        let invalid_uris = [
            oversized.as_str(),
            "",
            "http://example.com/rates",
            "https://duguid.com.au/mcp",
            "file:///etc/passwd",
            "AUS-ACCOUNTING://scope",
            "aus-accounting://",
            "aus-accounting://evil.example/rates",
            "aus-accounting://other/foo",
            "aus-accounting://scope/extra",
            "aus-accounting://rates/",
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
            let err = result(uri).unwrap_err();
            assert!(
                matches!(err, ResourceError::InvalidUri(_)),
                "expected InvalidUri for {uri:?}, got {err:?}"
            );
            assert!(read(uri).is_err(), "read() must reject {uri:?}");
        }

        for missing in [
            "aus-accounting://unknown",
            "aus-accounting://rates/no-such-rate",
            "aus-accounting://worksheets/no_such_kind/schema",
        ] {
            let err = result(missing).unwrap_err();
            assert_eq!(
                err,
                ResourceError::NotFound(format!("Unknown resource: {missing}"))
            );
            assert_eq!(
                read(missing).unwrap_err(),
                format!("Unknown resource: {missing}")
            );
        }

        let internal = ResourceError::Internal("boom".into());
        assert!(format!("{internal:?}").contains("boom"));
        assert_eq!(internal.into_message(), "boom");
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
}
