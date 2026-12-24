// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Inputs that `reconcile_bas` has beyond the Python server's: the statement's other labels,
//! the year to date and graded checks. The published schema and the validation rules are both
//! built here from the same labels. `gst-review` does the work.

use serde_json::Value;
use serde_json::json;

pub(crate) const WITHHOLDING: [&str; 6] = ["W1", "W2", "W4", "W3", "W5", "4"];
const PAYROLL: [&str; 4] = ["W1", "W2", "W3", "W4"];
/// The labels that 8A and 8B add, other than 1A, 1B and 4.
const SUPPLIED: [&str; 12] = [
    "1C", "1E", "5A", "6A", "7", "7A", "7C", "1D", "1F", "5B", "6B", "7D",
];
const TOTALS: [&str; 3] = ["8A", "8B", "9"];
const FLAGS: [(&str, &str); 3] = [
    (
        "large_withholder",
        "Whether the client is a large withholder, which leaves W2 to W5 and 4 blank.",
    ),
    (
        "single_touch_payroll",
        "Whether the client reports through Single Touch Payroll, which can fill W1 and W2.",
    ),
    (
        "summary_section",
        "Whether the statement has a summary section, which holds 4. Without one, W5 is the total.",
    ),
];
const DESCRIPTION: &str = "

It can also check the rest of the statement. payg_withholding in a period checks W1 to W5 and
4 against payroll totals. activity_summary checks 8A, 8B and 9 against the labels they add.
year_to_date checks every lodged period and a current draft against the ledger's totals for
the year. graded_checks lists each comparison as PASS, WARN, FAIL or INFORM with its reason,
for a preparer and a reviewer to complete. A missing figure is reported as not supplied, never
as nil. It does not sign off, lodge or say that a statement is ready.";

/// The labels, other than 4, that only the activity summary checks.
pub(crate) fn summary_labels() -> impl Iterator<Item = &'static str> {
    SUPPLIED.into_iter().chain(TOTALS)
}

fn extend(list: &mut Value, labels: impl Iterator<Item = &'static str>) {
    let list = list.as_array_mut().expect("a list of labels");
    list.extend(labels.map(Value::from));
}

/// An input that may be null or left out.
fn nullable(schema: Value, about: &str) -> Value {
    json!({"anyOf": [schema, {"type": "null"}], "default": null, "description": about})
}

/// An object of amounts by label.
fn figures(money: &Value, labels: &[&str]) -> Value {
    json!({
        "type": "object", "additionalProperties": money, "propertyNames": {"enum": labels}
    })
}

fn withholding_schema(money: &Value) -> Value {
    let payroll = nullable(
        figures(money, &PAYROLL),
        "Payroll totals to the cent. Give 0 for nil and leave out a total that is not known.",
    );
    let mut schema = json!({
        "type": "object",
        "additionalProperties": false,
        "description": "Payroll totals and facts for a period. Leave out a fact that is not known.",
        "properties": {"payroll": payroll}
    });
    for (flag, about) in FLAGS {
        schema["properties"][flag] = nullable(json!({"type": "boolean"}), about);
    }
    schema
}

fn year_schema(day: &Value, mut ledger: Value) -> Value {
    ledger["default"] = json!({});
    ledger["description"] = json!(
        "The ledger's totals for the year to the cent, by label. Leave out a total that is not known or is negative."
    );
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["start", "end"],
        "properties": {
            "start": day,
            "end": day,
            "draft": nullable(
                json!({"type": "string", "maxLength": 120}),
                "Label of the period whose figures are a draft and not yet lodged.",
            ),
            "ledger": ledger
        }
    })
}

fn extend_input(input: &mut Value) {
    let period = &mut input["$defs"]["BasPeriodInput"]["properties"];
    let day = period["start"].clone();
    let lodged = &mut period["lodged"]["anyOf"][0];
    let money = lodged["additionalProperties"].clone();
    let mut ledger = lodged.clone();
    let labels = &mut lodged["propertyNames"]["enum"];
    extend(labels, WITHHOLDING.into_iter().chain(summary_labels()));
    let labels = &mut ledger["propertyNames"]["enum"];
    extend(labels, PAYROLL.into_iter().chain(SUPPLIED));

    period["payg_withholding"] = nullable(
        json!({"$ref": "#/$defs/PaygWithholdingInput"}),
        "Payroll totals to check W1 to W5 and 4 against.",
    );
    period["activity_summary"] = nullable(
        figures(&json!({"anyOf": [money, {"type": "null"}]}), &SUPPLIED),
        "Amounts for the other labels that 8A and 8B add, to the cent. Null marks an amount that is not known.",
    );
    input["$defs"]["PaygWithholdingInput"] = withholding_schema(&money);
    input["$defs"]["YearToDateInput"] = year_schema(&day, ledger);
    input["properties"]["year_to_date"] = nullable(
        json!({"$ref": "#/$defs/YearToDateInput"}),
        "Check the year from start to end, which the periods must cover with no gap.",
    );
    input["properties"]["graded_checks"] = json!({
        "type": "boolean", "default": false,
        "description": "Whether to list every comparison with a grade."
    });
}

fn extend_output(output: &mut Value) {
    let section = |about: &str| json!({"type": "object", "description": about});
    let period = &mut output["$defs"]["BasPeriodReconciliation"]["properties"];
    period["payg_withholding"] =
        section("W1 to W5 and 4 by label, and whether W5 and 4 add up. Present if checked.");
    period["activity_summary"] =
        section("8A, 8B, 9 and the labels they add, and whether they add up. Present if checked.");
    output["properties"]["year_to_date"] = section(
        "Each label's lodged figures for the year against the ledger. Present if asked for.",
    );
    output["properties"]["graded_checks"] =
        section("Counts by grade, and checks with their reason and figures. Present if asked for.");
}

/// Add the inputs and results to the published `reconcile_bas` tool.
pub(crate) fn extend_tool(tool: &mut Value) {
    let text = tool["description"].as_str().expect("a description");
    tool["description"] = json!(format!("{}{DESCRIPTION}", text.trim_end()));
    extend_input(&mut tool["inputSchema"]);
    extend_output(&mut tool["outputSchema"]);
}

fn optional(schema: Value) -> Value {
    json!({
        "type": "model-field",
        "schema": {
            "type": "default", "default": null, "schema": {"type": "nullable", "schema": schema}
        }
    })
}

fn model(name: &str, config: &Value, fields: Value) -> Value {
    let mut config = config.clone();
    config["title"] = json!(name);
    json!({
        "type": "model", "name": name, "config": config,
        "schema": {"type": "model-fields", "fields": fields}
    })
}

/// Add the same inputs to the rules that check a `reconcile_bas` call.
pub(crate) fn extend_rules(rules: &mut Value) {
    let fields = &mut rules["schema"]["fields"];
    let item = &mut fields["periods"]["schema"]["items_schema"];
    let config = item["config"].clone();
    let period = &mut item["schema"]["fields"];
    let day = period["start"].clone();
    let figures = &mut period["lodged"]["schema"]["schema"]["schema"];
    let mut ledger = figures.clone();
    let mut payroll = figures.clone();
    let mut summary = figures.clone();
    let labels = &mut figures["keys_schema"]["expected"];
    extend(labels, WITHHOLDING.into_iter().chain(summary_labels()));
    let labels = &mut ledger["keys_schema"]["expected"];
    extend(labels, PAYROLL.into_iter().chain(SUPPLIED));
    payroll["keys_schema"]["expected"] = json!(PAYROLL);
    summary["keys_schema"]["expected"] = json!(SUPPLIED);
    summary["values_schema"] = json!({"type": "nullable", "schema": summary["values_schema"]});

    let mut facts = json!({"payroll": optional(payroll)});
    for (flag, _) in FLAGS {
        facts[flag] = optional(json!({"type": "bool"}));
    }
    period["payg_withholding"] = optional(model("PaygWithholdingInput", &config, facts));
    period["activity_summary"] = optional(summary);
    let year = json!({
        "start": day,
        "end": day,
        "draft": optional(json!({"type": "str", "max_length": 120})),
        "ledger": {
            "type": "model-field",
            "schema": {"type": "default", "default": {}, "schema": ledger}
        }
    });
    fields["year_to_date"] = optional(model("YearToDateInput", &config, year));
    fields["graded_checks"] = json!({
        "type": "model-field",
        "schema": {"type": "default", "default": false, "schema": {"type": "bool", "strict": true}}
    });
}
