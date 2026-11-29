// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! The checklist as plain text, for a person reading it at a terminal.
use serde_json::Value;

pub fn text(document: &Value) -> String {
    let mut out = header(&document["request"]);
    out += &due(document);
    out += "\nChecklist\n";
    for (n, item) in list(&document["items"]).iter().enumerate() {
        out += &item_line(n + 1, item);
    }
    out += "\nNot covered\n";
    for line in list(&document["not_covered"]) {
        out += &format!("- {}\n", str_of(line));
    }
    out + &format!("\n{}\n", str_of(&document["privacy"]))
}

fn header(request: &Value) -> String {
    let obligations: String = list(&request["obligations"])
        .iter()
        .map(|o| format!(", {}", str_of(o).replace('_', " ")))
        .collect();
    format!(
        "BAS preparation checklist: period ending {}, {} cycle, {} basis, {}\nObligations: GST{obligations}\n",
        str_of(&request["period_end"]),
        str_of(&request["reporting_cycle"]),
        str_of(&request["accounting_basis"]),
        str_of(&request["gst_reporting_method"]).replace('_', " "),
    )
}

fn due(document: &Value) -> String {
    let mut out = String::from("\nDue date\n");
    for row in list(&document["due_dates"]) {
        out += &format!(
            "- {}: {} {} (rule {}; {})\n",
            str_of(&row["obligation"]),
            str_of(&row["status"]),
            row["due_date"].as_str().unwrap_or("not determined"),
            str_of(&row["rule_id"]),
            str_of(&row["source_url"]),
        );
        for missing in list(&row["missing"]) {
            out += &format!("  needs: {}\n", str_of(missing));
        }
    }
    let rule = &document["weekend_and_holiday_rule"];
    out += &format!("  {}\n", str_of(&rule["text"]));
    for source in list(&rule["sources"]) {
        out += &format!("  {}\n", source_line(source));
    }
    out
}

fn item_line(number: usize, item: &Value) -> String {
    let labels: Vec<&str> = list(&item["labels"]).iter().map(str_of).collect();
    let labels = if labels.is_empty() {
        String::new()
    } else {
        format!(" [{}]", labels.join(", "))
    };
    format!(
        "{number}. {} ({}){labels}: {}\n   {}\n",
        str_of(&item["id"]),
        str_of(&item["step"]),
        str_of(&item["text"]),
        source_line(&item["source"]),
    )
}

fn list(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

fn str_of(value: &Value) -> &str {
    value.as_str().unwrap_or("")
}

fn source_line(source: &Value) -> String {
    format!(
        "Source: {}, {} (page updated {}; read {})",
        str_of(&source["url"]),
        str_of(&source["section"]),
        str_of(&source["page_updated"]),
        str_of(&source["read"]),
    )
}
