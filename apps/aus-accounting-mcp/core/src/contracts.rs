// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Frozen discovery is metadata, never a replacement calculation or dataset.
pub use crate::schema::validate_schema;
use serde_json::{Value, json};
use std::sync::LazyLock;

const WORKSHEET_COUNT_PLACEHOLDER: &str = "{worksheet_count}";

pub static CATALOGUE: LazyLock<Value> = LazyLock::new(|| {
    let mut catalogue: Value = serde_json::from_str(include_str!("../data/catalogue.v1.json"))
        .expect("reviewed embedded catalogue must be JSON");
    let worksheets = catalogue["tools"]
        .as_array_mut()
        .and_then(|tools| {
            tools
                .iter_mut()
                .find(|t| t["name"] == "calculate_tax_worksheet")
        })
        .expect("calculate_tax_worksheet tool");
    crate::adapters::tax::open_other_kinds(&mut worksheets["inputSchema"]);
    let kinds: Vec<&str> = crate::adapters::tax::kinds().collect();
    derive_worksheet_counts(&mut catalogue, &kinds);
    let tools = catalogue["tools"].as_array_mut().expect("catalogue tools");
    let payday_annotations = tools
        .iter()
        .find(|t| t["name"] == "calc_payday_super_deadline")
        .expect("calc_payday_super_deadline tool")["annotations"]
        .clone();
    tools.push(upcoming_super_deadlines_tool(&payday_annotations));
    catalogue
});

fn upcoming_super_deadlines_output_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "ok": {"const": true},
            "engine": {"const": "payday-super-checker"},
            "engine_version": {"type": "string"},
            "law_content_date": {"type": "string", "format": "date"},
            "as_of_date": {"type": "string", "format": "date"},
            "schedule_mode": {"type": "string", "enum": ["recurrence", "explicit_pay_dates"]},
            "frequency": {"enum": ["weekly", "fortnightly", "four_weekly", null]},
            "anchor_date": {"type": ["string", "null"], "format": "date"},
            "forecast_scope": {"const": "standard_pathway_forecast"},
            "pathway": {"const": "USUAL_7BD"},
            "calendar_coverage": {
                "type": "object",
                "required": ["verified_from", "verified_until", "coverage_until"],
                "properties": {
                    "verified_from": {"type": "string", "format": "date"},
                    "verified_until": {"type": "string", "format": "date"},
                    "coverage_until": {"type": "string", "format": "date"}
                }
            },
            "deadlines": {
                "type": "array",
                "items": {
                    "type": "object",
                    "required": [
                        "pay_date",
                        "due_date",
                        "status",
                        "pathway",
                        "forecast_kind",
                        "possible_due_dates",
                        "holidays_skipped",
                        "unresolved_days",
                        "due_date_note"
                    ],
                    "properties": {
                        "pay_date": {"type": "string", "format": "date"},
                        "due_date": {"type": ["string", "null"], "format": "date"},
                        "status": {"type": "string", "enum": ["SETTLED", "UNRESOLVED"]},
                        "pathway": {"const": "USUAL_7BD"},
                        "forecast_kind": {"const": "standard_pathway_forecast"},
                        "possible_due_dates": {"type": "array", "items": {"type": "string", "format": "date"}},
                        "holidays_skipped": {
                            "type": "array",
                            "items": {
                                "type": "object",
                                "required": ["date", "name", "jurisdictions"],
                                "properties": {
                                    "date": {"type": "string", "format": "date"},
                                    "name": {"type": "string"},
                                    "jurisdictions": {"type": "array", "items": {"type": "string"}}
                                }
                            }
                        },
                        "unresolved_days": {
                            "type": "array",
                            "items": {
                                "type": "object",
                                "required": ["date", "name", "jurisdictions", "reason"],
                                "properties": {
                                    "date": {"type": "string", "format": "date"},
                                    "name": {"type": "string"},
                                    "jurisdictions": {"type": "array", "items": {"type": "string"}},
                                    "reason": {"type": "string"}
                                }
                            }
                        },
                        "due_date_note": {"type": ["string", "null"]}
                    }
                }
            },
            "excluded_before_as_of_count": {"type": "integer", "minimum": 0},
            "disclaimer": {"type": "string"},
            "caveats": {"type": "array", "items": {"type": "string"}}
        },
        "required": [
            "ok",
            "engine",
            "engine_version",
            "law_content_date",
            "as_of_date",
            "schedule_mode",
            "frequency",
            "anchor_date",
            "forecast_scope",
            "pathway",
            "calendar_coverage",
            "deadlines",
            "excluded_before_as_of_count",
            "disclaimer",
            "caveats"
        ]
    })
}

fn upcoming_super_deadlines_tool(annotations: &Value) -> Value {
    json!({
        "name": "upcoming_super_deadlines",
        "title": "Forecast upcoming Payday Super deadlines",
        "description": "Project standard 7-business-day Payday Super due dates (SGAA 1992 s 18C usual period) for upcoming pay dates on or after an explicit as_of_date, using payday-super-checker's verified national public-holiday calendar. Accepts either a recurrence schedule (frequency: weekly, fortnightly or four_weekly; anchor_date; count 1..=26) or an explicit pay_dates array (1..=26 dates). Withholds a fixed due_date when an unresolved s 6(1) part-day or locally substituted holiday affects a deadline, and refuses dates outside the verified holiday calendar range rather than extrapolating. Standard-pathway forecast only: does not model new-employee 20-business-day, out-of-cycle, item 4 or clearing-house transitional exceptions.",
        "annotations": annotations,
        "inputSchema": {
            "type": "object",
            "additionalProperties": false,
            "properties": {
                "as_of_date": {
                    "type": "string",
                    "format": "date",
                    "maxLength": 10,
                    "description": "Explicit reference date in YYYY-MM-DD format; only pay dates on or after this date are projected."
                },
                "frequency": {
                    "enum": ["weekly", "fortnightly", "four_weekly", null],
                    "description": "Payroll recurrence frequency. Supply with anchor_date and count; omit or pass null when supplying pay_dates."
                },
                "anchor_date": {
                    "type": ["string", "null"],
                    "format": "date",
                    "maxLength": 10,
                    "description": "Explicit anchor payday in YYYY-MM-DD format for recurrence mode; omit or pass null when supplying pay_dates."
                },
                "count": {
                    "type": ["integer", "null"],
                    "minimum": 1,
                    "maximum": 26,
                    "description": "Number of recurring paydays to project (1 to 26); omit or pass null when supplying pay_dates."
                },
                "pay_dates": {
                    "type": ["array", "null"],
                    "minItems": 1,
                    "maxItems": 26,
                    "items": {"type": "string", "format": "date", "maxLength": 10},
                    "description": "Explicit list of 1 to 26 pay dates in YYYY-MM-DD format; omit or pass null when supplying a recurrence schedule."
                }
            },
            "required": ["as_of_date"],
            "oneOf": [
                {
                    "required": ["frequency", "anchor_date", "count"],
                    "properties": {
                        "frequency": {"type": "string", "enum": ["weekly", "fortnightly", "four_weekly"]},
                        "anchor_date": {"type": "string", "format": "date", "maxLength": 10},
                        "count": {"type": "integer", "minimum": 1, "maximum": 26},
                        "pay_dates": {"type": "null"}
                    }
                },
                {
                    "required": ["pay_dates"],
                    "properties": {
                        "pay_dates": {
                            "type": "array",
                            "minItems": 1,
                            "maxItems": 26,
                            "items": {"type": "string", "format": "date", "maxLength": 10}
                        },
                        "frequency": {"type": "null"},
                        "anchor_date": {"type": "null"},
                        "count": {"type": "null"}
                    }
                }
            ]
        },
        "outputSchema": upcoming_super_deadlines_output_schema()
    })
}

fn derive_worksheet_counts(catalogue: &mut Value, engine_kinds: &[&str]) {
    let tool = catalogue["tools"]
        .as_array_mut()
        .and_then(|tools| {
            tools
                .iter_mut()
                .find(|t| t["name"] == "calculate_tax_worksheet")
        })
        .expect("calculate_tax_worksheet tool");
    let schema = &tool["inputSchema"];
    let typed = schema["properties"]["facts"]["discriminator"]["mapping"]
        .as_object()
        .expect("calculate_tax_worksheet discriminator mapping")
        .keys()
        .map(String::as_str);
    let other = crate::adapters::tax::other_kinds(schema);
    let count = typed
        .chain(other)
        .filter(|kind| engine_kinds.contains(kind))
        .count()
        .to_string();
    let description = tool["description"]
        .as_str()
        .expect("calculate_tax_worksheet description");
    debug_assert!(description.contains(WORKSHEET_COUNT_PLACEHOLDER));
    tool["description"] = Value::String(description.replace(WORKSHEET_COUNT_PLACEHOLDER, &count));
}

pub fn tool(name: &str) -> Option<&'static Value> {
    CATALOGUE["tools"]
        .as_array()?
        .iter()
        .find(|t| t["name"] == name)
}

pub fn check_arguments(name: &str, args: &Value) -> Result<(), String> {
    let spec = tool(name).ok_or_else(|| format!("Unknown tool: {name}"))?;
    let properties = spec["inputSchema"]["properties"].as_object().unwrap();
    let args = args.as_object().ok_or("arguments must be an object")?;
    let mut unknown: Vec<_> = args
        .keys()
        .filter(|k| !properties.contains_key(*k))
        .cloned()
        .collect();
    unknown.sort();
    if !unknown.is_empty() {
        return Err(format!(
            "{name}: unsupported arguments: {}",
            unknown.join(", ")
        ));
    }
    Ok(())
}

/// Output models permit additional engine fields but validate declared values.
pub fn validate_output(name: &str, result: &Value) -> Result<(), String> {
    let spec = tool(name).ok_or("Unknown tool")?;
    validate_schema(&spec["outputSchema"], result)
        .map_err(|e| format!("Invalid output for {name}: {e}"))
}

pub fn success(result: Value) -> Value {
    json!({"content":[{"type":"text","text":serde_json::to_string_pretty(&result).unwrap()}],
           "structuredContent":result,"isError":false,"resultType":"complete"})
}

pub fn error(message: String) -> Value {
    json!({"content":[{"type":"text","text":message}],"isError":true,"resultType":"complete"})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worksheet_count_is_derived_from_advertised_catalogue() {
        let served = crate::adapters::tax::advertised_worksheets()
            .unwrap()
            .as_object()
            .unwrap()
            .len();
        let description = tool("calculate_tax_worksheet").unwrap()["description"]
            .as_str()
            .unwrap();
        assert!(description.contains(&format!(
            "Calculate one of {served} bounded tax and super worksheets"
        )));
        assert!(!description.contains("fourteen"));
        assert!(!description.contains(WORKSHEET_COUNT_PLACEHOLDER));
    }

    #[test]
    fn derive_worksheet_counts_tracks_catalogue_changes() {
        let mut mapping = serde_json::Map::new();
        let names: Vec<String> = (0..70).map(|i| format!("kind_{i}")).collect();
        for (i, kind) in names.iter().enumerate() {
            mapping.insert(kind.clone(), json!(format!("#/$defs/Kind{i}")));
        }
        let mut engine_kinds: Vec<&str> = names.iter().map(String::as_str).collect();
        engine_kinds.extend(["unadvertised_kind", "other_kind"]);
        let mut catalogue = json!({
            "tools": [{
                "name": "calculate_tax_worksheet",
                "description": "Calculate one of {worksheet_count} bounded tax and super worksheets.",
                "inputSchema": {
                    "$defs": {"WorksheetFacts": {"properties": {"kind": {"enum": ["other_kind"]}}}},
                    "properties": {
                        "facts": {
                            "discriminator": {
                                "mapping": mapping
                            }
                        }
                    }
                }
            }]
        });
        derive_worksheet_counts(&mut catalogue, &engine_kinds);
        assert_eq!(
            catalogue["tools"][0]["description"],
            "Calculate one of 71 bounded tax and super worksheets."
        );
    }
}
