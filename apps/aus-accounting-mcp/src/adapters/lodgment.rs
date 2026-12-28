// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! The same conversion from typed holidays to the engine's holiday map on both transports.
use super::valid_day;
use serde_json::{Value, json};

pub(super) fn evaluate(input: &Value) -> Result<Value, String> {
    let mut input = input.clone();
    // Native engine expects the established holiday map, not MCP's typed list.
    let mut holidays = serde_json::Map::new();
    if let Some(items) = input["extra_holidays"].as_array() {
        for item in items {
            let day = item["date"]
                .as_str()
                .ok_or("extra_holidays.date must be a string")?;
            valid_day(day, "extra_holidays.date")?;
            let name = item["name"]
                .as_str()
                .ok_or("extra_holidays.name must be a string")?;
            if holidays.insert(day.into(), json!(name.trim())).is_some() {
                return Err(format!("extra_holidays: {day} appears more than once"));
            }
        }
    }
    input
        .as_object_mut()
        .unwrap()
        .insert("extra_holidays".into(), Value::Object(holidays));
    if let Some(day) = input["holidays_complete_until"].as_str() {
        valid_day(day, "holidays_complete_until")?;
    }
    let mut result = lodgment_calendar::api::evaluate("due-dates", &input)?;
    result["disclaimer"] = json!(
        "Preparation aid, not a lodgement or a determination of any due date. The operator supplies the facts, and none of them is verified. The ATO calls its program list a guide only: confirm each client's dates in Online services for agents, the practitioner lodgment service or on the statement before acting."
    );
    Ok(result)
}
