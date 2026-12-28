// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use aus_accounting_connector::http_api::{HttpRoute, respond_http};
use aus_accounting_mcp_core::{adapters::tax, contracts};
use serde_json::{Value, json};

const NAME: &str = "calculate_tax_worksheet";

fn example(kind: &str) -> Value {
    let examples = tax::advertised_worksheets().unwrap();
    json!({"facts":examples[kind]["example"]["facts"],"file_note":true})
}

fn call(args: &Value, status: u16) -> Value {
    let route = HttpRoute::ApiPost(NAME.to_owned());
    let response = respond_http(&route, args.to_string().as_bytes(), "2026-12-27");
    let body = response.body.unwrap();
    assert_eq!(
        response.status,
        status,
        "{}",
        body.chars().take(200).collect::<String>()
    );
    let value = serde_json::from_str(&body).unwrap();
    if status == 200 {
        contracts::validate_output(NAME, &value).unwrap();
    }
    value
}

#[test]
fn every_page_reconstructs_the_native_agreement_including_journals_and_statement() {
    for kind in [
        "hire_purchase_schedule",
        "chattel_mortgage_schedule",
        "lessee_lease",
        "lease_remeasurement",
        "loan_transactions",
        "tofa_accruals",
    ] {
        let mut args = example(kind);
        let key = match kind {
            "lease_remeasurement" => "revised_schedule",
            "loan_transactions" => "statement_rows",
            "tofa_accruals" => "intervals",
            _ => "schedule",
        };
        match kind {
            "hire_purchase_schedule" => {
                args["facts"]["instalments"] = json!(84);
                args["facts"]["timing"] = json!("in_advance");
            }
            "chattel_mortgage_schedule" => args["facts"]["instalments"] = json!(180),
            "lease_remeasurement" => args["facts"]["payments"] = json!(20),
            "loan_transactions" => args["facts"]["end_date"] = json!("2027-09-30"),
            "tofa_accruals" => args["facts"]["interval_months"] = json!(1),
            _ => {}
        }
        let native = aus_accounting_mcp_core::call(NAME, &args);
        let original = &native["structuredContent"];
        let count = original[key].as_array().unwrap().len();
        let mut combined = call(&args, 200);
        assert_eq!(combined["row_count"], count);
        assert_eq!(combined["next_offset"], 0);
        assert!(combined.get(key).is_none() && combined.get("statement").is_none());
        for path in ["/journals/periods", "/journals/payments"] {
            assert!(combined.pointer(path).is_none());
        }
        args["response_detail"] = json!("summary");
        assert_eq!(call(&args, 200), combined);
        append_pages(&mut combined, &mut args, key, count);
        assert_eq!(&combined, original, "{kind}");
    }
}

fn append_pages(combined: &mut Value, args: &mut Value, key: &str, count: usize) {
    args["response_detail"] = json!("full");
    let mut rows = Vec::new();
    let mut periods = Vec::new();
    let mut payments = Vec::new();
    let mut statement = String::new();
    while rows.len() < count {
        args["offset"] = json!(rows.len());
        let page = call(args, 200);
        let slice = page[key].as_array().unwrap();
        assert!((1..=12).contains(&slice.len()));
        if let Some(table) = page["statement"].as_str() {
            assert_eq!(table.lines().count(), slice.len() + 2);
            let skip = if rows.is_empty() { 0 } else { 2 };
            statement.extend(table.split_inclusive('\n').skip(skip));
        }
        rows.extend_from_slice(slice);
        if let Some(journals) = page.get("journals") {
            periods.extend_from_slice(journals["periods"].as_array().unwrap());
            for payment in journals["payments"].as_array().unwrap() {
                let matches = |row: &Value| row["instalment"] == payment["instalment"];
                assert!(slice.iter().any(matches));
                payments.push(payment.clone());
            }
        }
        assert_eq!(page["row_count"], count);
        let next = (rows.len() < count).then_some(rows.len());
        assert_eq!(page["next_offset"], json!(next));
    }
    let fields = combined.as_object_mut().unwrap();
    fields.shift_remove("row_count");
    fields.shift_remove("next_offset");
    combined[key] = Value::Array(rows);
    if !statement.is_empty() {
        combined["statement"] = Value::String(statement);
    }
    if combined.get("journals").is_some() {
        combined["journals"]["periods"] = Value::Array(periods);
        combined["journals"]["payments"] = Value::Array(payments);
    }
}

#[test]
fn bad_page_requests_are_refused_and_calculation_errors_pass_through() {
    let mut args = example("hire_purchase_schedule");
    for bad in [
        json!({"response_detail":null}),
        json!({"response_detail":"rows"}),
        json!({"offset":0}),
        json!({"response_detail":"summary","offset":12}),
        json!({"response_detail":"full","offset":null}),
        json!({"response_detail":"full","offset":-1}),
        json!({"response_detail":"full","offset":1.5}),
        json!({"response_detail":"full","offset":60}),
        json!({"response_detail":"full","offset":u64::MAX}),
    ] {
        let mut request = args.clone();
        request
            .as_object_mut()
            .unwrap()
            .extend(bad.as_object().unwrap().clone());
        call(&request, 400);
    }
    args["facts"]["instalments"] = json!(0);
    let native = aus_accounting_mcp_core::call(NAME, &args);
    assert_eq!(call(&args, 400)["error"], native["content"][0]["text"]);
    let mut other = example("gst");
    other["response_detail"] = json!("full");
    call(&other, 400);
}
