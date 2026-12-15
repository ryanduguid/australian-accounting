// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use super::*;

const TOOL: &str = "get_bas_preparation_checklist";

fn check_required_fields(output: &Value) {
    let required: std::collections::BTreeSet<_> = output["required"]
        .as_array()
        .unwrap()
        .iter()
        .map(|key| key.as_str().unwrap())
        .collect();
    assert_eq!(
        required,
        [
            "ok",
            "engine",
            "engine_version",
            "calendar",
            "schema",
            "request",
            "period",
            "facts_used",
            "due_dates",
            "weekend_and_holiday_rule",
            "items",
            "not_covered",
            "privacy",
            "warnings",
            "sources_read"
        ]
        .into_iter()
        .collect()
    );
}

fn check_requests(exchanges: &mut Vec<Value>, input_schema: &Value, output: &Value) -> Value {
    let mut requests: Vec<Value> =
        serde_json::from_str(include_str!("../fixtures/native/bas-checklist-inputs.json")).unwrap();
    assert_eq!(requests.len(), 3);
    let mut unknown = requests[0].clone();
    unknown.as_object_mut().unwrap().remove("facts");
    let base = unknown.clone();
    let mut irrelevant = base.clone();
    irrelevant["facts"] = json!({"on_fbt_client_list_by_21_may":true});
    requests.extend([unknown, irrelevant]);
    for args in &requests {
        assert!(aus_accounting_mcp::contracts::validate_schema(input_schema, args).is_ok());
        let result = lodgment_calendar::api::evaluate("bas-checklist", args).unwrap();
        assert!(aus_accounting_mcp::contracts::validate_schema(output, &result).is_ok());
        if args["facts"]["lodges_electronically"].is_null() && args["channel"] == "self" {
            assert!(
                result["due_dates"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|row| row["status"] == "UNKNOWN")
            );
        }
        let id = exchanges.len() + 1;
        exchanges.push(json!({"request":{"jsonrpc":"2.0","id":id,"method":"tools/call","params":{"name":TOOL,"arguments":args}},
            "assertions":{"/result/isError":false,"/result/structuredContent":result},"absent":["/error"]}));
    }
    base
}

fn check_refusals(exchanges: &mut Vec<Value>, input_schema: &Value, base: &Value) {
    for (key, value) in [
        ("facts", json!({"missing_fact":true})),
        ("facts", json!({"lodges_electronically":"true"})),
        ("reporting_cycle", json!("annual")),
        ("extra_holidays", json!([])),
    ] {
        let mut args = base.clone();
        args[key] = value;
        assert!(aus_accounting_mcp::contracts::validate_schema(input_schema, &args).is_err());
        let id = exchanges.len() + 1;
        exchanges.push(json!({"request":{"jsonrpc":"2.0","id":id,"method":"tools/call","params":{"name":TOOL,"arguments":args}},
            "assertions":{"/result/isError":true},"absent":["/result/structuredContent","/error"]}));
    }
}

fn check_obligations(input_schema: &Value, base: &Value) {
    let quarter = ("quarterly", "2026-09-30");
    let month = ("monthly", "2026-09-30");
    let payg = "payg_instalments";
    for (obligation, method, (cycle, end), allowed) in [
        (None, None, ("monthly", "2026-07-31"), true),
        (None, Some(Value::Null), quarter, true),
        (None, Some(json!("rate")), quarter, false),
        (Some(payg), None, quarter, false),
        (Some(payg), Some(Value::Null), quarter, false),
        (Some(payg), Some(json!("rate")), quarter, true),
        (Some(payg), Some(json!("amount")), month, false),
        (Some("fbt_instalments"), None, month, false),
        (None, None, ("quarterly", "2026-07-31"), false),
        (None, None, ("monthly", "2027-02-27"), false),
    ] {
        let mut args = base.clone();
        args["obligations"] = match obligation {
            Some(name) => json!([name]),
            None => json!([]),
        };
        args["reporting_cycle"] = json!(cycle);
        args["period_end"] = json!(end);
        args.as_object_mut()
            .unwrap()
            .remove("payg_instalment_method");
        if let Some(method) = method {
            args["payg_instalment_method"] = method;
        }
        assert_eq!(
            aus_accounting_mcp::contracts::validate_schema(input_schema, &args).is_ok(),
            allowed,
            "{args}"
        );
        assert_eq!(
            lodgment_calendar::api::evaluate("bas-checklist", &args).is_ok(),
            allowed,
            "{args}"
        );
    }
}

#[test]
fn native_bas_checklist_preserves_engine_results_and_refusals_over_stdio() {
    let mut exchanges = opening();
    let definition = aus_accounting_mcp::contracts::tool(TOOL).unwrap();
    let input_schema = &definition["inputSchema"];
    let output = &definition["outputSchema"];
    check_required_fields(output);
    let base = check_requests(&mut exchanges, input_schema, output);
    check_refusals(&mut exchanges, input_schema, &base);
    replay(&[json!({"label":"native BAS checklist","exchanges":exchanges})]);
    check_obligations(input_schema, &base);
}
