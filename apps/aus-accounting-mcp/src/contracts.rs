// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Frozen discovery is metadata, never a replacement calculation or dataset.
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::LazyLock;

const WORKSHEET_COUNT_PLACEHOLDER: &str = "{worksheet_count}";
pub const BAS_GUIDANCE: &str = "\n- get_bas_preparation_checklist prepares a monthly or quarterly 2026-27 BAS checklist. Each result includes the source dates for its checks and due dates.\n";

pub static CATALOGUE: LazyLock<Value> = LazyLock::new(|| {
    let mut catalogue: Value = serde_json::from_str(include_str!("../data/catalogue.v1.json"))
        .expect("reviewed embedded catalogue must be JSON");
    let engine = australian_tax_calculators::api::evaluate("worksheet-catalogue", &json!({}))
        .expect("embedded worksheet catalogue");
    derive_worksheet_counts(&mut catalogue, engine.as_object().expect("catalogue map"));
    let tools = catalogue["tools"].as_array_mut().expect("tools");
    let dates = tools
        .iter()
        .find(|t| t["name"] == "get_lodgment_due_dates")
        .expect("lodgment dates tool");
    tools.push(bas_checklist_tool(dates));
    let instructions = &mut catalogue["initialize"]["instructions"];
    *instructions = json!(format!("{}{BAS_GUIDANCE}", instructions.as_str().unwrap()));
    catalogue
});

/// The native checklist and the calendar use the same entity, channel and fact vocabulary.
fn bas_checklist_tool(dates: &Value) -> Value {
    let input = &dates["inputSchema"];
    let props = &input["properties"];
    let mut facts = input["$defs"]["LodgmentFactsInput"].clone();
    // The native calendar also recognises this FBT fact. Only BAS facts affect BAS dates.
    facts["properties"]["on_fbt_client_list_by_21_may"] = json!({
        "type":["boolean","null"],"description":"FBT return fact. It has no effect on a BAS date."
    });
    json!({
        "name": "get_bas_preparation_checklist",
        "title": "Get BAS preparation checklist",
        "description": "Prepare a checklist for one monthly or quarterly 2026-27 BAS for a GST-registered business. Supply the established obligations and reporting choices. Returns checks, records, labels, cited sources and due dates, including UNKNOWN where facts are missing. It does not calculate amounts, choose a method, lodge or pay.",
        "annotations": dates["annotations"],
        "inputSchema": {
            "type":"object", "additionalProperties":false,
            "$defs":{"LodgmentFactsInput":facts},
            "properties":{
                "period_end":{"type":"string","format":"date","description":"Last day of the reporting month or quarter in 2026-27.",
                    "enum":["2026-07-31","2026-08-31","2026-09-30","2026-10-31","2026-11-30","2026-12-31",
                            "2027-01-31","2027-02-28","2027-03-31","2027-04-30","2027-05-31","2027-06-30"]},
                "reporting_cycle":{"type":"string","enum":["monthly","quarterly"]},
                "accounting_basis":{"type":"string","enum":["cash","accruals"]},
                "gst_reporting_method":{"type":"string","enum":["simpler_bas","full"]},
                "obligations":{"type":"array","uniqueItems":true,"items":{"enum":lodgment_calendar::api::OBLIGATIONS},"description":"Additional obligations supplied by the operator. Use an empty list for GST only."},
                "payg_instalment_method":{"enum":["amount","rate",null],"description":"Required when payg_instalments is selected. Otherwise omit or pass null."},
                "entity_type":props["entity_type"], "channel":props["channel"],
                "facts":{"anyOf":[{"$ref":"#/$defs/LodgmentFactsInput"},{"type":"null"}],
                    "description":"Shared calendar facts. Omit unknown facts. Only facts relevant to this BAS can affect its dates."}
            },
            "required":["period_end","reporting_cycle","accounting_basis","gst_reporting_method","obligations","entity_type","channel"],
            "allOf":[
                {
                    "if":{"properties":{"obligations":{"contains":{"const":"payg_instalments"}}}},
                    "then":{"required":["payg_instalment_method"],"properties":{"payg_instalment_method":{"enum":["amount","rate"]}}},
                    "else":{"properties":{"payg_instalment_method":{"type":"null"}}}
                },
                {
                    "if":{"properties":{"reporting_cycle":{"const":"quarterly"}}},
                    "then":{"properties":{"period_end":{"enum":["2026-09-30","2026-12-31","2027-03-31","2027-06-30"]}}},
                    "else":{"properties":{"obligations":{"items":{"not":{"enum":["payg_instalments","fbt_instalments"]}}}}}
                }
            ]
        },
        "outputSchema": {
            "type":"object",
            "$defs":{
                "LodgmentObligation":dates["outputSchema"]["$defs"]["LodgmentObligation"],
                "Source":{"type":"object","required":["url","section","page_updated","read"],"properties":{
                    "url":{"type":"string"},"section":{"type":"string"},"page_updated":{"type":"string"},"read":{"type":"string","format":"date"}
                }}
            },
            "properties":{
                "ok":{"const":true},"engine":{"const":"lodgment-calendar"},"engine_version":{"type":"string"},
                "calendar":{"const":"bas_preparation_checklist"},"schema":{"const":lodgment_calendar::api::SCHEMA},
                "request":{"type":"object"},"period":{"type":"string"},"facts_used":{"type":"object"},
                "due_dates":{"type":"array","items":{"$ref":"#/$defs/LodgmentObligation"}},
                "weekend_and_holiday_rule":{"type":"object","required":["text","sources"],"properties":{
                    "text":{"type":"string"},"sources":{"type":"array","items":{"$ref":"#/$defs/Source"}}
                }},
                "items":{"type":"array","items":{"type":"object","required":["id","obligation","step","labels","text","source"],"properties":{
                    "id":{"type":"string"},"obligation":{"type":"string"},"step":{"type":"string"},
                    "labels":{"type":"array","items":{"type":"string"}},"text":{"type":"string"},"source":{"$ref":"#/$defs/Source"}
                }}},
                "not_covered":{"type":"array","items":{"type":"string"}},"privacy":{"type":"string"},"warnings":{"type":"array","items":{"type":"string"}},
                "sources_read":{"type":"string","format":"date"}
            },
            "required":["ok","engine","engine_version","calendar","schema","request","period","facts_used","due_dates","weekend_and_holiday_rule","items","not_covered","privacy","warnings","sources_read"]
        }
    })
}

fn derive_worksheet_counts(catalogue: &mut Value, engine_kinds: &serde_json::Map<String, Value>) {
    let tool = catalogue["tools"]
        .as_array_mut()
        .and_then(|tools| {
            tools
                .iter_mut()
                .find(|t| t["name"] == "calculate_tax_worksheet")
        })
        .expect("calculate_tax_worksheet tool");
    let count = tool["inputSchema"]["properties"]["facts"]["discriminator"]["mapping"]
        .as_object()
        .expect("calculate_tax_worksheet discriminator mapping")
        .keys()
        .filter(|kind| engine_kinds.contains_key(*kind))
        .count()
        .to_string();
    substitute_count(&mut tool["description"], &count);
    substitute_count(&mut catalogue["initialize"]["instructions"], &count);
}

fn substitute_count(slot: &mut Value, count: &str) {
    let text = slot.as_str().expect("worksheet count text");
    debug_assert!(text.contains(WORKSHEET_COUNT_PLACEHOLDER));
    *slot = Value::String(text.replace(WORKSHEET_COUNT_PLACEHOLDER, count));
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
    static VALIDATORS: LazyLock<HashMap<String, jsonschema::Validator>> = LazyLock::new(|| {
        CATALOGUE["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|tool| {
                let validator = jsonschema::draft202012::options()
                    .should_validate_formats(true)
                    .build(&tool["outputSchema"])
                    .expect("reviewed embedded output schema");
                (tool["name"].as_str().unwrap().to_owned(), validator)
            })
            .collect()
    });
    let validator = VALIDATORS.get(name).ok_or("Unknown tool")?;
    validator
        .validate(result)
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
        let instructions = CATALOGUE["initialize"]["instructions"].as_str().unwrap();
        let description = tool("calculate_tax_worksheet").unwrap()["description"]
            .as_str()
            .unwrap();
        assert!(instructions.contains(&format!("covers {served} bounded worksheets")));
        assert!(description.contains(&format!(
            "Calculate one of {served} bounded tax and super worksheets"
        )));
        assert!(!instructions.contains("fourteen"));
        assert!(!description.contains("fourteen"));
        assert!(!instructions.contains(WORKSHEET_COUNT_PLACEHOLDER));
        assert!(!description.contains(WORKSHEET_COUNT_PLACEHOLDER));
    }

    #[test]
    fn derive_worksheet_counts_tracks_catalogue_changes() {
        let mut mapping = serde_json::Map::new();
        let mut engine_kinds = serde_json::Map::new();
        for i in 0..70 {
            let kind = format!("kind_{i}");
            mapping.insert(kind.clone(), json!(format!("#/$defs/Kind{i}")));
            engine_kinds.insert(kind, json!({}));
        }
        engine_kinds.insert("unadvertised_kind".into(), json!({}));
        let mut catalogue = json!({
            "initialize": {
                "instructions": "covers {worksheet_count} bounded worksheets"
            },
            "tools": [{
                "name": "calculate_tax_worksheet",
                "description": "Calculate one of {worksheet_count} bounded tax and super worksheets.",
                "inputSchema": {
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
            catalogue["initialize"]["instructions"],
            "covers 70 bounded worksheets"
        );
        assert_eq!(
            catalogue["tools"][0]["description"],
            "Calculate one of 70 bounded tax and super worksheets."
        );
    }
}
