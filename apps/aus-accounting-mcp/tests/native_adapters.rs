// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use aus_accounting_mcp::handler::AccountingServer;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

mod engine;
use engine::{native_pack, native_provenance, update_linked_version};
mod return_and_format;

/// The linked calculators crate, whose version its replies report.
const CALCULATORS: &str = australian_tax_calculators::engine::VERSION;
fn difference(left: &Value, right: &Value, path: &str) -> Option<String> {
    match (left, right) {
        (Value::Object(a), Value::Object(b)) => {
            if a.len() != b.len() {
                return Some(format!(
                    "{path}: object keys {:?} != {:?}",
                    a.keys().collect::<Vec<_>>(),
                    b.keys().collect::<Vec<_>>()
                ));
            }
            for (key, value) in a {
                if let Some(diff) = difference(value, &b[key], &format!("{path}/{key}")) {
                    return Some(diff);
                }
            }
            None
        }
        (Value::Array(a), Value::Array(b)) => {
            if a.len() != b.len() {
                return Some(format!("{path}: array lengths differ"));
            }
            for (i, (a, b)) in a.iter().zip(b).enumerate() {
                if let Some(diff) = difference(a, b, &format!("{path}/{i}")) {
                    return Some(diff);
                }
            }
            None
        }
        _ if left == right => None,
        (Value::String(a), Value::String(b)) => {
            let at = a.chars().zip(b.chars()).take_while(|(a, b)| a == b).count();
            let context = |s: &str| {
                s.chars()
                    .skip(at.saturating_sub(25))
                    .take(160)
                    .collect::<String>()
            };
            Some(format!(
                "{path}: char {at}: {:?} != {:?}",
                context(a),
                context(b)
            ))
        }
        _ => Some(format!("{path}: {left} != {right}")),
    }
}

fn check_medicare_source(reply: &mut Value) {
    const CURRENT: &str = "https://www.ato.gov.au/individuals-and-families/your-tax-return/\
        instructions-to-complete-your-tax-return/paper-tax-return-instructions/2026/\
        medicare-levy-questions-m1-m2-individual-tax-return-2026/\
        m1-medicare-levy-reduction-or-exemption-2026";
    const RELEASED: &str = "https://www.ato.gov.au/forms-and-instructions/\
        individual-tax-return-2026-instructions/\
        medicare-levy-questions-m1-m2-individual-tax-return-2026/\
        m1-medicare-levy-reduction-or-exemption-2026";
    assert_eq!(reply["sources"][11], CURRENT);
    reply["sources"][11] = json!(RELEASED);
    if let Some(note) = reply.get_mut("file_note") {
        let text = note.as_str().unwrap();
        assert_eq!(text.matches(CURRENT).count(), 1);
        *note = json!(text.replacen(CURRENT, RELEASED, 1));
    }
}

/// A 2026-27 result over the basic cap ends its warnings with the July 2026 relief.
fn check_july_2026_relief(reply: &mut Value) {
    let over = ["carry_forward_applied", "excess_concessional"]
        .iter()
        .any(|id| reply["amounts"][id] != "0.00");
    if reply["period"] != "2026-27" || !over {
        return;
    }
    let warnings = reply["warnings"].as_array_mut().unwrap();
    let last = warnings.pop().unwrap();
    let absent = "july_2026_transitional_contributions was not given";
    let last = last.as_str().unwrap();
    assert!(last.contains(absent), "{last}");
    if let Some(note) = reply.get_mut("file_note") {
        let text = note.as_str().unwrap();
        let line = format!("- {last}\n");
        assert_eq!(text.matches(&line).count(), 1);
        *note = json!(text.replacen(&line, "", 1));
    }
}

fn check_worksheet(index: usize, actual: &Value) {
    // Check the linked version, the July 2026 warning and current M1 address before
    // restoring their 2.0.0 values for the comparison with the released reference.
    let expected = &engine::WORKSHEETS["replies"][index.to_string()];
    let text = actual["content"][0]["text"].as_str().unwrap();
    let content = json!([{"type":"text","text":text}]);
    // The fixture stores either a complete refusal or a success digest.
    let refusal = expected
        .as_str()
        .unwrap()
        .starts_with("Error executing tool calculate_tax_worksheet: ");
    assert_eq!(actual["isError"], refusal, "worksheet outcome {index}");
    if refusal {
        assert_eq!(
            *actual,
            json!({"content":content,"isError":true,"resultType":"complete"})
        );
        assert_eq!(expected, text, "worksheet refusal {index}");
    } else {
        let mut decoded: Value = serde_json::from_str(text).unwrap();
        assert_eq!(
            *actual,
            json!({"content":content,"isError":false,"resultType":"complete","structuredContent":decoded})
        );
        assert_eq!(decoded["engine_version"], CALCULATORS);
        decoded["engine_version"] = json!("2.0.0");
        if let Some(note) = decoded.get_mut("file_note") {
            let current =
                format!("Drafted from the australian-tax-calculators {CALCULATORS} result");
            let text = note.as_str().unwrap();
            assert_eq!(text.matches(&current).count(), 1);
            *note = json!(text.replacen(
                &current,
                "Drafted from the australian-tax-calculators 2.0.0 result",
                1
            ));
        }
        if decoded["calculation"] == "medicare_levy" {
            check_medicare_source(&mut decoded);
        }
        if decoded["calculation"] == "contribution_caps" {
            check_july_2026_relief(&mut decoded);
        }
        decoded.sort_all_objects();
        let digest = payday_super_checker::rates::hex(&Sha256::digest(decoded.to_string()));
        assert_eq!(expected, &digest, "worksheet result {index}");
    }
}

fn calendar_review(record: &mut Value) {
    assert_eq!(record["source_checked"], "2026-10-31");
    record["source_checked"] = json!("2026-12-23");
}

fn calendar_result(result: &mut Value) {
    calendar_review(result);
    for row in result["obligations"].as_array_mut().expect("obligations") {
        calendar_review(row);
    }
}

const LODGED_LABELS: &str = "'1A', '1B', 'W1', 'W2', 'W4', 'W3', 'W5', '4', '1C', '1E', '5A', \
    '6A', '7', '7A', '7C', '1D', '1F', '5B', '6B', '7D', '8A', '8B' or '9' [";

fn adapter_result(name: &str, case: &Value) -> Value {
    if let Some(error) = case.get("error") {
        let mut message = error["message"].as_str().unwrap().to_owned();
        if name == "reconcile_bas" {
            // The refusal lists the labels, and the native tool takes 21 more.
            message = message.replace("'1A' or '1B' [", LODGED_LABELS);
        }
        aus_accounting_mcp::contracts::error(message)
    } else {
        let mut expected = case["result"].clone();
        if let Some(result) = expected.get_mut("structuredContent") {
            update_linked_version(result);
        }
        if name == "build_payday_super_evidence_pack" {
            native_pack(&mut expected["structuredContent"]["files"]);
        }
        if name == "calc_payday_super_deadline" {
            expected["structuredContent"]["not_covered"] =
                json!(aus_accounting_mcp::adapters::payday::SINGLE_NOT_COVERED);
        }
        if name == "review_payday_super_contributions" {
            expected["structuredContent"]["not_covered"] =
                json!(aus_accounting_mcp::adapters::payday::GROUP_NOT_COVERED);
        }
        if name.contains("payday_super") {
            engine::payday(&mut expected);
        }
        if name == "get_data_freshness" {
            native_freshness(&mut expected["structuredContent"]);
        }
        if name == "get_lodgment_due_dates" {
            calendar_result(&mut expected["structuredContent"]);
        }
        if name == "review_div7a_loan" {
            engine::div7a(
                &case["request"]["arguments"],
                &mut expected["structuredContent"],
            );
        }
        if name == "review_gst_coding" {
            engine::gst(&mut expected["structuredContent"]);
        }
        if name == "get_reviewed_rate" {
            engine::reviewed_rates(&mut expected["structuredContent"]);
        }
        native_provenance(&mut expected["structuredContent"]);
        expected
    }
}

fn check_payloads(name: &str, case: &Value, mut actual: Value) -> Option<String> {
    let mut expected = adapter_result(name, case);
    let compact = name == "build_payday_super_evidence_pack"
        && case["request"]["arguments"]["response_detail"] == "compact";
    // JSON order and indentation are incidental. Both channels retain the
    // complete payload. The exact identity/provenance allowances above and
    // below are documented in NATIVE.md; no figures are normalised.
    if actual["isError"] == false && !compact {
        let text: Value =
            serde_json::from_str(actual["content"][0]["text"].as_str().unwrap()).unwrap();
        assert_eq!(text, actual["structuredContent"]);
        actual["content"] = json!([]);
    }
    engine::validation_links(&mut expected);
    if expected["isError"] == false && !compact {
        expected["content"] = json!([]);
    }
    difference(&actual, &expected, "")
}

#[test]
fn frozen_effective_adapter_contracts() {
    let mut cases: Vec<Value> =
        serde_json::from_str(include_str!("fixtures/native/adapter-contracts.json")).unwrap();
    assert_eq!(cases.len(), 1583);
    let edges: Vec<Value> =
        serde_json::from_str(include_str!("fixtures/native/validation-edges.json")).unwrap();
    assert_eq!(edges.len(), 39);
    cases.extend(edges);
    let edges: Vec<Value> =
        serde_json::from_str(include_str!("fixtures/native/coverage-edges.json")).unwrap();
    assert_eq!(edges.len(), 22);
    cases.extend(edges);
    let followups: Value =
        serde_json::from_str(include_str!("fixtures/native/calvino-followups.json")).unwrap();
    let dates = followups["date_cases"].as_array().unwrap();
    assert_eq!(dates.len(), 9);
    cases.extend(dates.iter().cloned());
    let mut failures = vec![];
    let mut worksheets = 0;
    for (index, case) in cases.iter().enumerate() {
        let name = case["request"]["name"].as_str().unwrap();
        let actual = AccountingServer.call(name, &case["request"]["arguments"]);
        if name == "calculate_tax_worksheet" {
            worksheets += 1;
            check_worksheet(index, &actual);
        } else if let Some(diff) = check_payloads(name, case, actual) {
            failures.push(format!("case {index} {name}: {diff}"));
        }
    }
    assert_eq!(
        worksheets,
        engine::WORKSHEETS["replies"].as_object().unwrap().len()
    );
    assert!(
        failures.is_empty(),
        "{} mismatches:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// Reviewed native engine correction, afa19a4 (#474): the ATO moved this page.
/// Python 0.2.0 still cites the old address; no figure depends on it.
#[test]
fn unlinked_engines_keep_their_recorded_versions() {
    for original in [
        json!({"engine": "other", "engine_version": "0.7.3"}),
        json!({"distribution": "other", "version": "0.7.3"}),
        json!({"distribution": "gst-review"}),
        json!({"version": "0.7.3"}),
    ] {
        let mut record = original.clone();
        update_linked_version(&mut record);
        assert_eq!(record, original);
    }
}

#[test]
fn frozen_resource_contracts() {
    let resources: Value =
        serde_json::from_str(include_str!("fixtures/native/resource-contracts.json")).unwrap();
    assert_eq!(resources.as_object().unwrap().len(), 6);
    for (uri, expected) in resources.as_object().unwrap() {
        let mut expected = expected.clone();
        if uri == "aus-accounting://disclaimer" {
            expected = json!(engine::disclaimer(expected.as_str().unwrap()));
        }
        update_linked_version(&mut expected);
        if uri == "aus-accounting://component-versions" {
            expected["server"]["version"] = json!("1.0.2");
            for engine in expected["engines"].as_array_mut().unwrap() {
                update_linked_version(engine);
            }
        }
        if uri == "aus-accounting://scope" {
            engine::update_scope(&mut expected);
        }
        if uri == "aus-accounting://payday-coverage" {
            engine::payday_coverage(&mut expected);
        }
        let actual = aus_accounting_mcp::resources::read(uri).unwrap();
        assert_eq!(difference(&actual, &expected, ""), None, "{uri}");
    }
}

/// The Python report at the oracle base, with only the identities the native
/// server replaces: its versions, table paths and the reviewed engine corrections.
fn native_freshness(result: &mut Value) {
    if result["tool"].is_null() {
        let mut row = engine::label_dataset();
        if let Some(day) = result["as_at"].as_str() {
            row["as_at_status"] = json!(if ("2025-07-01"..="2026-06-30").contains(&day) {
                "INSIDE_RECORDED_PERIOD"
            } else {
                "OUTSIDE_RECORDED_PERIOD"
            });
        }
        result["datasets"].as_array_mut().unwrap().push(row);
    }
    result["server"]["version"] = json!("1.0.2");
    for row in result["datasets"].as_array_mut().unwrap() {
        engine::rate_records(row);
        if row["engine"] == "lodgment-calendar" {
            calendar_review(row);
        }
        update_linked_version(row);
        let provenance = &mut row["provenance"];
        if let Some(tables) = provenance.get_mut("tables") {
            for table in tables.as_array_mut().unwrap() {
                table["uri"] = json!("data/benchmark_rates.csv");
            }
        }
        if let Some(table) = provenance.get_mut("table") {
            table["uri"] = json!("data/gic_rates.json");
        }
    }
    engine::payday(result);
    let day = result["as_at"].as_str().map(str::to_owned);
    let rows = result["datasets"].as_array_mut().unwrap();
    if rows
        .iter()
        .any(|row| row["engine"] == "australian-tax-calculators")
    {
        rows.retain(|row| row["engine"] != "australian-tax-calculators");
        result["worksheets"] = worksheet_summary(day.as_deref());
    }
}

// Project the public engine catalogue independently of the server. Keep the
// frozen comparison for the other datasets, including their order and filters.
fn worksheet_rows(day: Option<&str>) -> Vec<Value> {
    let catalogue = australian_tax_calculators::engine::worksheet_catalogue();
    catalogue.as_object().unwrap().iter().map(|(kind, entry)| {
        let mut periods = entry["supported_periods"].clone();
        for p in periods.as_array_mut().unwrap() {
            p.as_object_mut().unwrap().retain(|k,_| matches!(k.as_str(),"id"|"basis"|"start"|"end"));
        }
        let mut row = json!({
            "dataset":format!("tax_worksheet:{kind}"),
            "description":format!("Rates and thresholds for the {kind} worksheet."),
            "tools":["calculate_tax_worksheet"], "engine":"australian-tax-calculators",
            "engine_version":CALCULATORS, "effective_periods":periods, "sources":entry["sources"],
            "retrieved":"UNKNOWN", "source_checked":entry["source_checked"],
            "provenance":{"source_passage":entry["source_passage"]}
        });
        if let Some(day) = day {
            let inside = periods.as_array().unwrap().iter().any(|p| (p["start"].as_str().unwrap()..=p["end"].as_str().unwrap()).contains(&day));
            row["as_at_status"] = json!(if inside {"INSIDE_RECORDED_PERIOD"} else {"OUTSIDE_RECORDED_PERIOD"});
        }
        row
    }).collect()
}

/// The recording lists every worksheet; the native report counts them instead.
fn worksheet_summary(day: Option<&str>) -> Value {
    let rows = worksheet_rows(day);
    let checked = || {
        rows.iter()
            .map(|row| row["source_checked"].as_str().unwrap())
    };
    let mut summary = json!({
        "count": rows.len(), "engine": "australian-tax-calculators", "engine_version": CALCULATORS,
        "earliest_source_checked": checked().min(), "latest_source_checked": checked().max(),
        "next_step": "Pass dataset as tax_worksheet:{kind} for one worksheet's periods and sources.",
        "kinds": rows.iter().map(|row| row["dataset"].as_str().unwrap().replace("tax_worksheet:", ""))
            .collect::<Vec<_>>()
    });
    if day.is_some() {
        let outside = rows
            .iter()
            .filter(|row| row["as_at_status"] == "OUTSIDE_RECORDED_PERIOD");
        summary["not_inside_recorded_period"] = outside.map(|row| row["dataset"].clone()).collect();
    }
    summary
}

#[test]
fn a_named_dataset_is_reported_in_full() {
    for row in worksheet_rows(Some("2026-10-28")) {
        let arguments = json!({"dataset": row["dataset"], "as_at": "2026-10-28"});
        let result = AccountingServer.call("get_data_freshness", &arguments);
        let report = &result["structuredContent"];
        assert_eq!(report["datasets"], json!([row]), "{arguments}");
        assert!(report.get("worksheets").is_none(), "{arguments}");
    }
    let rates = json!({"dataset": "div7a_benchmark_rates", "tool": "review_div7a_loan"});
    let result = AccountingServer.call("get_data_freshness", &rates);
    assert_eq!(
        result["structuredContent"]["datasets"][0]["dataset"],
        rates["dataset"]
    );
    for arguments in [
        json!({"dataset": "tax_worksheet:none"}),
        json!({"dataset": "tax_worksheet:gst", "tool": "reconcile_bas"}),
    ] {
        let result = AccountingServer.call("get_data_freshness", &arguments);
        assert_eq!(result["isError"], true, "{arguments}");
        let text = result["content"][0]["text"].as_str().unwrap();
        assert!(text.contains("no bundled dataset matches"), "{text}");
    }
}

#[test]
fn full_freshness_pages_reproduce_the_named_worksheets() {
    let call = |args: Value| AccountingServer.call("get_data_freshness", &args);
    let tool = "calculate_tax_worksheet";
    let day = "2026-10-28";
    let base = json!({"tool":tool, "as_at":day});
    let summary = call(base.clone());
    assert_eq!(
        call(json!({"tool":tool, "as_at":day, "response_detail":"summary"})),
        summary
    );
    let mut request = json!({"tool":tool, "as_at":day, "response_detail":"full"});
    let mut rows = Vec::new();
    loop {
        let result = call(request.clone());
        assert_eq!(result["isError"], false, "{result}");
        let report = &result["structuredContent"];
        let page = report["datasets"].as_array().expect("dataset page");
        assert!((1..=4).contains(&page.len()));
        rows.extend(page.iter().cloned());
        if report.get("next_offset") == Some(&Value::Null) {
            break;
        }
        assert_eq!(report["next_offset"], rows.len());
        request["offset"] = report["next_offset"].clone();
    }
    assert_eq!(rows, worksheet_rows(Some(day)));
    let named = call(json!({"dataset":"tax_worksheet:gst"}));
    let single = call(json!({"kind":"gst"}));
    assert_eq!(
        single["structuredContent"]["datasets"],
        named["structuredContent"]["datasets"]
    );
    assert_eq!(
        single["structuredContent"].get("next_offset"),
        Some(&Value::Null)
    );
    for bad in [
        json!({"offset":0}),
        json!({"kind":"gst", "dataset":"tax_worksheet:other"}),
        json!({"kind":""}),
        json!({"kind":"gst", "offset":1}),
        json!({"response_detail":"brief"}),
        json!({"response_detail":"full", "offset":-1}),
        json!({"response_detail":"full", "offset":1.5}),
        json!({"response_detail":"full", "offset":"0"}),
        json!({"response_detail":"full", "offset":999999}),
    ] {
        assert_eq!(call(bad.clone())["isError"], true, "{bad}");
    }
}

#[test]
fn every_full_freshness_offset_stays_within_the_text_limit() {
    let day = "2026-10-28";
    let summary = AccountingServer.call("get_data_freshness", &json!({"as_at":day}));
    let mut rows = summary["structuredContent"]["datasets"]
        .as_array()
        .unwrap()
        .clone();
    let first = rows
        .iter()
        .position(|row| row["dataset"] == "lodgment_program")
        .unwrap();
    rows.splice(first..first, worksheet_rows(Some(day)));
    let schema =
        &aus_accounting_mcp::contracts::tool("get_data_freshness").unwrap()["outputSchema"];
    assert_eq!(
        schema["properties"]["next_offset"]["anyOf"],
        json!([{"type":"integer"},{"type":"null"}])
    );
    for start in 0..rows.len() {
        let result = AccountingServer.call(
            "get_data_freshness",
            &json!({"response_detail":"full","as_at":day,"offset":start}),
        );
        assert_eq!(result["isError"], false, "{start}");
        let size = result["content"][0]["text"].as_str().unwrap().len();
        assert!(size <= 30_000, "offset {start}: {size} bytes");
        let report = &result["structuredContent"];
        let end = (start + 4).min(rows.len());
        assert_eq!(report["datasets"].as_array().unwrap(), &rows[start..end]);
        assert_eq!(
            report.get("next_offset"),
            Some(&json!((end < rows.len()).then_some(end)))
        );
    }
}

#[test]
fn frozen_freshness_contracts() {
    let cases: Vec<Value> =
        serde_json::from_str(include_str!("fixtures/native/freshness-contracts.json")).unwrap();
    assert_eq!(cases.len(), 31);
    for case in cases {
        let arguments = &case["request"]["arguments"];
        let actual = AccountingServer.call("get_data_freshness", arguments);
        let mut expected = case["result"].clone();
        engine::validation_links(&mut expected);
        if expected["isError"] == true {
            let text = expected["content"][0]["text"].as_str().unwrap();
            expected["content"][0]["text"] = json!(text.replace(
                "'reconcile_bas' or 'get_reviewed_rate'",
                "'reconcile_bas', 'get_reviewed_rate' or 'itr_label'",
            ));
            assert_eq!(actual["isError"], true, "{arguments}");
            assert_eq!(actual["content"], expected["content"], "{arguments}");
            continue;
        }
        native_freshness(&mut expected["structuredContent"]);
        assert_eq!(
            difference(
                &actual["structuredContent"],
                &expected["structuredContent"],
                ""
            ),
            None,
            "{arguments}"
        );
        let text: Value =
            serde_json::from_str(actual["content"][0]["text"].as_str().unwrap()).unwrap();
        assert_eq!(text, actual["structuredContent"]);
    }
}

#[test]
fn frozen_prompt_contracts() {
    let cases: Vec<Value> =
        serde_json::from_str(include_str!("fixtures/native/prompt-contracts.json")).unwrap();
    assert_eq!(cases.len(), 34);
    for case in cases {
        let actual = aus_accounting_mcp::prompts::get(
            case["name"].as_str().unwrap(),
            case["arguments"].as_object(),
        );
        if let Some(error) = case.get("error") {
            assert_eq!(actual.unwrap_err(), error["message"].as_str().unwrap());
        } else {
            let mut expected = case["result"].clone();
            if let Some(text) = expected
                .pointer("/messages/0/content/text")
                .and_then(Value::as_str)
                .map(str::to_owned)
            {
                *expected.pointer_mut("/messages/0/content/text").unwrap() = json!(format!(
                    "{} {text}",
                    aus_accounting_mcp::prompts::READ_ONLY_TAG
                ));
            }
            assert_eq!(
                difference(&actual.unwrap(), &expected, ""),
                None,
                "{}",
                case["name"]
            );
        }
    }
}

/// The public adapter entry point, called without the server's input validation.
#[test]
fn the_adapter_entry_point_checks_what_validation_would_have() {
    use aus_accounting_mcp::adapters::evaluate;
    assert_eq!(
        evaluate("no_such_tool", &json!({})).unwrap_err(),
        "no_such_tool: native migration is incomplete; use the existing Python server"
    );
    let loan = json!({"year_of_income": "2026-27", "year_loan_made": "2025-26", "written_agreement": true,
        "terms_in_place_before_lodgment_day": true, "maximum_term_years": "7",
        "secured_by_registered_mortgage_over_real_property": false, "security_coverage_at_first_made": null,
        "interest_rate_for_years_after_year_loan_made": "0.0837",
        "amalgamated_loan_unpaid_at_end_of_previous_year": "100000.00", "remaining_term_years": "1",
        "payments_applied_during_the_year": "108770.00", "response_detail": "summary"});
    let with = |key: &str, value: Value| {
        let mut input = loan.clone();
        input[key] = value;
        evaluate("review_div7a_loan", &input)
    };
    // Without a loan_id the review names the loan itself.
    let review = evaluate("review_div7a_loan", &loan).unwrap();
    assert_eq!(review["ok"], true);
    assert!(review.to_string().contains("mcp-div7a-1"));
    assert_eq!(
        with("response_detail", json!("brief")).unwrap_err(),
        "response_detail must be 'summary' or 'full'"
    );
    assert_eq!(
        with(
            "amalgamated_loan_unpaid_at_end_of_previous_year",
            json!(100000)
        )
        .unwrap_err(),
        "amalgamated_loan_unpaid_at_end_of_previous_year must be a string or null"
    );
    let error = with("remaining_term_years", json!("one")).unwrap_err();
    assert!(error.contains("remaining_term_years"), "{error}");
}
