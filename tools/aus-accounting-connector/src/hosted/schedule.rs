// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Page the engine's completed schedule. Never recalculate a shorter agreement.
use serde_json::{Value, json};

const PAGE: usize = 12;

pub(super) fn rows(kind: &Value) -> Option<&'static str> {
    match kind.as_str()? {
        "hire_purchase_schedule" | "chattel_mortgage_schedule" | "lessee_lease" => Some("schedule"),
        "lease_remeasurement" => Some("revised_schedule"),
        "loan_transactions" => Some("statement_rows"),
        "tofa_accruals" => Some("intervals"),
        _ => None,
    }
}

pub(super) fn describe(entry: &mut Value) {
    let fields = &mut entry["inputSchema"]["properties"];
    fields["response_detail"] = json!({"type":"string","enum":["summary","full"],
        "description":"Only for hire_purchase_schedule, chattel_mortgage_schedule, loan_transactions, lessee_lease, lease_remeasurement and tofa_accruals. Full adds up to 12 rows to the summary."});
    fields["offset"] = json!({"type":"integer","minimum":0,
        "description":"First row of a full page, starting at 0. Use next_offset to continue."});
    let output = &mut entry["outputSchema"]["properties"];
    output["row_count"] = json!({"type":"integer","description":"Rows in the entire schedule."});
    output["next_offset"] = json!({"anyOf":[{"type":"integer"},{"type":"null"}],
        "description":"First unread schedule row, or null when none remain."});
}

pub(super) fn call(name: &str, input: &Value, key: &str) -> Result<Value, String> {
    let (full, offset) = super::detail(input, false)?;
    let mut args = input.clone();
    let fields = args.as_object_mut().ok_or("arguments must be an object")?;
    fields.shift_remove("response_detail");
    fields.shift_remove("offset");
    let mut reply = aus_accounting_mcp_core::call(name, &args);
    if reply["structuredContent"]["ok"] == true {
        let result = &mut reply["structuredContent"];
        page(result, key, full, offset)?;
        reply["content"][0]["text"] = Value::String(result.to_string());
    }
    Ok(reply)
}

fn page(result: &mut Value, key: &str, full: bool, offset: usize) -> Result<(), String> {
    let count = result[key].as_array().ok_or("missing schedule")?.len();
    if offset != 0 && offset >= count {
        return Err("offset is outside the schedule".into());
    }
    let end = if full { (offset + PAGE).min(count) } else { 0 };
    result["row_count"] = json!(count);
    result["next_offset"] = json!((end < count).then_some(end));
    let fields = result.as_object_mut().ok_or("missing result")?;
    if !full {
        fields.shift_remove(key);
        fields.shift_remove("statement");
        if let Some(journals) = fields.get_mut("journals").and_then(Value::as_object_mut) {
            journals.shift_remove("periods");
            journals.shift_remove("payments");
        }
        return Ok(());
    }
    let rows = result[key].as_array_mut().ok_or("missing schedule")?;
    rows.truncate(end);
    rows.drain(..offset);
    if let Some(statement) = result["statement"].as_str() {
        // Two Markdown header lines, then one line per instalment.
        let mut lines = statement.split_inclusive('\n');
        let mut table: String = lines.by_ref().take(2).collect();
        table.extend(lines.skip(offset).take(end - offset));
        result["statement"] = Value::String(table);
    }
    if let Some(journals) = result.get_mut("journals") {
        // A period can have no payment or both an instalment and a balloon.
        for field in ["periods", "payments"] {
            let entries = journals[field]
                .as_array_mut()
                .ok_or("missing journal entries")?;
            entries.retain(|entry| {
                entry["instalment"]
                    .as_u64()
                    .is_some_and(|n| n > offset as u64 && n <= end as u64)
            });
        }
    }
    Ok(())
}
