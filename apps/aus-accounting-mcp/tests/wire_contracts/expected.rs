// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use super::*;

fn update_instructions(expected: &mut Value) {
    for pointer in ["/result/instructions", "/result/serverInfo/instructions"] {
        if let Some(instructions) = expected
            .pointer(pointer)
            .and_then(Value::as_str)
            .map(str::to_owned)
        {
            *expected.pointer_mut(pointer).unwrap() = json!(
                engine::guidance(&instructions)
                    + aus_accounting_mcp::contracts::BAS_GUIDANCE
                    + aus_accounting_mcp::contracts::BUSINESS_DAYS_GUIDANCE
                    + aus_accounting_mcp::contracts::PART_IVC_GUIDANCE
                    + aus_accounting_mcp::contracts::PCG_2021_4_GUIDANCE
                    + aus_accounting_mcp::contracts::RETURN_AND_FORMAT_GUIDANCE
                    + aus_accounting_mcp::contracts::RESOURCE_CATALOGUE_GUIDANCE
            );
        }
    }
}

fn update_tools(expected: &mut Value) {
    if let Some(tools) = expected
        .pointer_mut("/result/tools")
        .and_then(Value::as_array_mut)
        && let Some(worksheet) = tools
            .iter_mut()
            .find(|t| t["name"] == "calculate_tax_worksheet")
    {
        *worksheet = engine::worksheet_tool();
        for name in engine::UPDATED_TOOLS {
            let slot = tools.iter_mut().find(|tool| tool["name"] == name).unwrap();
            *slot = aus_accounting_mcp::contracts::tool(name).unwrap().clone();
        }
        for [name, field, before, after] in engine::updated_descriptions() {
            let slot = tools.iter_mut().find(|tool| tool["name"] == name).unwrap();
            let description = &mut slot["inputSchema"]["properties"][field]["description"];
            assert_eq!(*description, before);
            *description = Value::String(after);
        }
        let freshness = tools
            .iter_mut()
            .find(|tool| tool["name"] == "get_data_freshness")
            .unwrap();
        freshness["inputSchema"]["properties"]["tool"]["anyOf"][0]["enum"]
            .as_array_mut()
            .unwrap()
            .push(json!("itr_label"));
        tools.extend(
            engine::ADDED_TOOLS
                .map(|name| aus_accounting_mcp::contracts::tool(name).unwrap().clone()),
        );
    }
}

fn update_prompts(request: &Value, expected: &mut Value) {
    if let Some(prompts) = expected
        .pointer_mut("/result/prompts")
        .and_then(Value::as_array_mut)
    {
        *prompts = aus_accounting_mcp::prompts::list()
            .as_array()
            .unwrap()
            .clone();
    }
    if request["method"] == "prompts/get"
        && let Some(text) = expected
            .pointer("/result/messages/0/content/text")
            .and_then(Value::as_str)
            .map(str::to_owned)
    {
        *expected
            .pointer_mut("/result/messages/0/content/text")
            .unwrap() = json!(format!(
            "{} {text}",
            aus_accounting_mcp::prompts::READ_ONLY_TAG
        ));
    }
}

fn extend_resource_catalogue(expected: &mut Value) {
    if let Some(resources) = expected
        .pointer_mut("/result/resources")
        .and_then(Value::as_array_mut)
    {
        let extra = aus_accounting_mcp::contracts::CATALOGUE["resources"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|item| {
                matches!(
                    item["uri"].as_str(),
                    Some("aus-accounting://rates" | "aus-accounting://worksheets")
                )
            })
            .cloned();
        resources.extend(extra);
    }
    if let Some(templates) = expected
        .pointer_mut("/result/resourceTemplates")
        .and_then(Value::as_array_mut)
    {
        assert!(templates.is_empty());
        templates.extend(
            aus_accounting_mcp::resources::templates()
                .as_array()
                .unwrap()
                .iter()
                .cloned(),
        );
    }
}

fn update_resources(request: &Value, expected: &mut Value) {
    extend_resource_catalogue(expected);
    if request["params"]["uri"] == "aus-accounting://scope"
        && let Some(scope) = expected.pointer_mut("/result/contents/0/text")
    {
        engine::update_scope(scope);
    }
    if request["params"]["uri"] == "aus-accounting://disclaimer" {
        let text = expected.pointer_mut("/result/contents/0/text").unwrap();
        *text = json!(engine::disclaimer(text.as_str().unwrap()));
    }
    if request["params"]["uri"] == "aus-accounting://payday-coverage"
        && let Some(coverage) = expected.pointer_mut("/result/contents/0/text")
    {
        engine::payday_coverage(coverage);
    }
    if let Some(engines) = expected
        .pointer_mut("/result/contents/0/text/engines")
        .and_then(Value::as_array_mut)
    {
        for engine in engines {
            if let Some(name) = engine["distribution"].as_str() {
                engine["version"] = json!(engine::engine_version(name));
            }
        }
    }
}

fn update_results(request: &Value, expected: &mut Value) {
    for pointer in [
        "/result/contents/0/text",
        "/result/content/0/text",
        "/result/structuredContent",
    ] {
        if let Some(result) = expected.pointer_mut(pointer)
            && result.get("engine_version").is_some()
            && let Some(name) = result["engine"].as_str()
        {
            result["engine_version"] = json!(engine::engine_version(name));
        }
    }
    for pointer in ["/result/content/0/text", "/result/structuredContent"] {
        if let Some(result) = expected.pointer_mut(pointer) {
            if result.get("minimum_yearly_repayment").is_some() {
                engine::div7a(&request["params"]["arguments"], result);
            }
            if request["params"]["name"] == "calc_payday_super_deadline" && result["ok"] == true {
                result["not_covered"] =
                    json!(aus_accounting_mcp::adapters::payday::SINGLE_NOT_COVERED);
                engine::payday(result);
            }
            if request["params"]["name"] == "review_payday_super_contributions"
                && result["ok"] == true
            {
                result["not_covered"] =
                    json!(aus_accounting_mcp::adapters::payday::GROUP_NOT_COVERED);
                engine::payday(result);
            }
            if request["params"]["name"] == "build_payday_super_evidence_pack"
                && result["ok"] == true
            {
                if let Some(files) = result.get_mut("files") {
                    engine::native_pack(files);
                }
                engine::payday(result);
            }
        }
    }
}

/// A frozen Python resource reply as the linked engine gives it (tests/engine/mod.rs).
fn linked(request: &Value, mut expected: Value) -> Value {
    if let Some(result) = expected.get_mut("result") {
        engine::validation_links(result);
    }
    update_instructions(&mut expected);
    update_tools(&mut expected);
    update_prompts(request, &mut expected);
    update_resources(request, &mut expected);
    update_results(request, &mut expected);
    expected
}

fn canonical(value: &mut Value) {
    match value {
        Value::Object(object) => {
            for value in object.values_mut() {
                canonical(value);
            }
            if (object.get("type").is_some_and(|v| v == "text")
                || object
                    .get("mimeType")
                    .is_some_and(|v| v == "application/json"))
                && let Some(Value::String(text)) = object.get("text")
                && let Ok(mut json) = serde_json::from_str(text)
            {
                canonical(&mut json);
                object.insert("text".into(), json);
            }
        }
        Value::Array(items) => {
            for item in items {
                canonical(item);
            }
        }
        _ => {}
    }
}
fn difference(a: &Value, b: &Value, path: &str) -> Option<String> {
    match (a, b) {
        (Value::Object(a), Value::Object(b)) => {
            if a.len() != b.len() {
                return Some(format!(
                    "{path}: keys {:?} != {:?}",
                    a.keys().collect::<Vec<_>>(),
                    b.keys().collect::<Vec<_>>()
                ));
            }
            for (key, value) in a {
                let Some(expected) = b.get(key) else {
                    return Some(format!("{path}/{key}: unexpected key"));
                };
                if let Some(found) = difference(value, expected, &format!("{path}/{key}")) {
                    return Some(found);
                }
            }
            None
        }
        (Value::Array(a), Value::Array(b)) => {
            if a.len() != b.len() {
                return Some(format!("{path}: lengths {} != {}", a.len(), b.len()));
            }
            for (i, (a, b)) in a.iter().zip(b).enumerate() {
                if let Some(found) = difference(a, b, &format!("{path}/{i}")) {
                    return Some(found);
                }
            }
            None
        }
        _ if a == b => None,
        _ => Some(format!(
            "{path}: {:?} != {:?}",
            a.to_string().chars().take(150).collect::<String>(),
            b.to_string().chars().take(150).collect::<String>()
        )),
    }
}

pub(super) fn check(label: &Value, exchange: &Value, mut actual: Value) {
    if let Some(expected) = exchange.get("expected") {
        canonical(&mut actual);
        let expected = linked(&exchange["request"], expected.clone());
        assert_eq!(
            difference(&actual, &expected, ""),
            None,
            "{} {}",
            label,
            exchange["request"]["method"]
        );
    }
}
