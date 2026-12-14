// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

#[path = "../ascii_json.rs"]
mod ascii_json;

use serde_json::{Value, json};

use std::sync::LazyLock;

#[path = "worksheet_input.rs"]
mod worksheet_input;

// One immutable engine catalogue drives dispatch, discovery, notes and freshness.
pub static WORKSHEETS: LazyLock<Value> =
    LazyLock::new(australian_tax_calculators::engine::worksheet_catalogue);

pub fn calculate(input: &Value) -> Result<Value, String> {
    let kind = input["facts"]["kind"].as_str().ok_or("worksheet kind")?;
    let entry = WORKSHEETS.get(kind).ok_or_else(|| format!(
        "kind {} is not a worksheet the australian-tax-calculators executable offers; calculation_worksheets in aus-accounting://scope lists them.",
        div7a_loan_review::raw::Raw::text(kind).py_repr()
    ))?;
    let mut facts = input["facts"].clone();
    let object = facts.as_object_mut().unwrap();
    object.shift_remove("kind");
    worksheet_input::check(kind, entry, object, "calculation_worksheets")?;
    let mut result = australian_tax_calculators::api::evaluate(&kind.replace('_', "-"), &facts)?;
    if input["file_note"] == true {
        result["file_note"] = json!(file_note(&input["facts"], &result, entry));
    }
    Ok(result)
}

/// A Python f-string's rendering of one supplied fact or result value.
fn shown(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Null => "None".into(),
        other => other.to_string(),
    }
}

fn table(heading: &str, values: &Value) -> Vec<String> {
    let values = values.as_object().into_iter().flatten();
    let rows: Vec<_> = values
        .map(|(name, value)| format!("| `{name}` | {} |", shown(value)))
        .collect();
    if rows.is_empty() {
        return rows;
    }
    [
        vec![format!("| {heading} | Value |"), "| --- | --- |".into()],
        rows,
        vec![String::new()],
    ]
    .concat()
}

/// Restate one worksheet result as a Markdown file note, as the Python server's
/// render_file_note does. Every figure, provision, date and caveat is the engine's or
/// the operator's; the note adds none.
fn file_note(facts: &Value, result: &Value, entry: &Value) -> String {
    let mut lines = note_heading(result, facts["kind"].as_str().unwrap());
    lines.extend(note_facts(facts, entry));
    lines.extend(note_calculation(result, &shown(&entry["source_passage"])));
    lines.extend(note_issues(result));
    lines.join("\n")
}

fn note_text(result: &Value, key: &str) -> String {
    shown(&result[key])
}

fn note_items(result: &Value, key: &str) -> Vec<String> {
    result[key]
        .as_array()
        .into_iter()
        .flatten()
        .map(shown)
        .collect()
}

fn note_heading(result: &Value, calculation: &str) -> Vec<String> {
    vec![
        format!(
            "# File note: {calculation} worksheet, {}",
            note_text(result, "period")
        ),
        String::new(),
        format!(
            "Drafted from the {} {} result, which it restates without adding any figure.",
            note_text(result, "engine"),
            note_text(result, "engine_version")
        ),
        String::new(),
    ]
}

// Python uses json.dumps for non-string facts, including nested lists and objects.
fn fact_json(value: &Value) -> String {
    match value {
        Value::Array(items) => format!(
            "[{}]",
            items.iter().map(fact_json).collect::<Vec<_>>().join(", ")
        ),
        Value::Object(items) => {
            let fields = items
                .iter()
                .map(|(k, v)| {
                    format!(
                        "{}: {}",
                        ascii_json::encode(&json!(k).to_string()),
                        fact_json(v)
                    )
                })
                .collect::<Vec<_>>();
            format!("{{{}}}", fields.join(", "))
        }
        _ => ascii_json::encode(&value.to_string()),
    }
}

fn note_facts(facts: &Value, entry: &Value) -> Vec<String> {
    let mut lines = vec![
        "## Facts relied on".into(),
        String::new(),
        "Established by the operator and not verified by this server.".into(),
        String::new(),
    ];
    let fields = ["required_inputs", "optional_inputs"]
        .into_iter()
        .filter_map(|key| entry[key].as_object())
        .flat_map(|fields| fields.keys().map(String::as_str))
        .filter(|name| !matches!(*name, "scope_confirmed" | "kind"));
    for name in ["scope_confirmed", "kind"].into_iter().chain(fields) {
        if let Some(value) = facts.get(name) {
            let text = value
                .as_str()
                .map(str::to_owned)
                .unwrap_or_else(|| fact_json(value));
            lines.push(format!("- `{name}`: {text}"));
        }
    }
    lines.extend([String::new(), "## Calculation".into(), String::new()]);
    lines
}

fn note_calculation(result: &Value, passage: &str) -> Vec<String> {
    let mut lines = table("Amount (AUD)", &result["amounts"]);
    lines.extend(table("Rate", &result["rates"]));
    lines.extend([
        "## Assumptions".into(),
        String::new(),
        "The operator confirmed this scope:".into(),
        String::new(),
        note_text(result, "scope"),
        String::new(),
        "## Provisions and sources".into(),
        String::new(),
        format!("The engine's source check covered: {passage}."),
        String::new(),
    ]);
    let checked = note_text(result, "source_checked");
    lines.extend(
        note_items(result, "sources")
            .into_iter()
            .map(|url| format!("- {url} (checked {checked})")),
    );
    lines.push(String::new());
    lines
}

fn note_issues(result: &Value) -> Vec<String> {
    let mut lines = vec!["## Open issues".into(), String::new()];
    lines.extend(
        note_items(result, "warnings")
            .into_iter()
            .map(|warning| format!("- {warning}")),
    );
    lines.push(String::new());
    lines
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    #[test]
    fn nested_facts_use_python_json_separators_and_ascii_escapes() {
        assert_eq!(
            super::fact_json(&json!([{"é":"a, b: 😀\u{7f}", "ok":true},null])),
            r#"[{"\u00e9": "a, b: \ud83d\ude00\u007f", "ok": true}, null]"#
        );
    }

    /// The file note's tables print each value as the Python server's f-string does:
    /// a JSON null is Python's `None`, a string is bare and anything else is its JSON.
    #[test]
    fn a_null_fact_reads_as_python_none_in_the_file_note_table() {
        assert_eq!(
            super::table(
                "Fact",
                &json!({"carry_forward": null, "label": "Lot 4", "units": 2})
            ),
            [
                "| Fact | Value |",
                "| --- | --- |",
                "| `carry_forward` | None |",
                "| `label` | Lot 4 |",
                "| `units` | 2 |",
                "",
            ]
        );
    }
}
