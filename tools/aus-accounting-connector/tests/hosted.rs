// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use aus_accounting_connector::http_api::{HttpRoute, respond_http, tools_manifest};
use aus_accounting_mcp_core::adapters::freshness;
use serde_json::{Value, json};

const NAME: &str = "get_data_freshness";

fn report(input: &Value, status: u16) -> Value {
    let route = HttpRoute::ApiPost(NAME.to_owned());
    let reply = respond_http(&route, input.to_string().as_bytes(), "2026-12-27");
    assert_eq!(reply.status, status, "{input}");
    let body = reply.body.unwrap();
    assert!(body.len() < 32 * 1024);
    serde_json::from_str(&body).unwrap()
}

#[test]
fn the_default_and_worksheet_reports_are_short() {
    for input in [
        json!({}),
        json!({"tool":"calculate_tax_worksheet"}),
        json!({"tool":null,"as_at":null,"response_detail":"summary"}),
    ] {
        let summary = report(&input, 200);
        assert!(summary.to_string().len() < 2048);
        assert_eq!(summary["currency"], "NOT_ESTABLISHED");
        assert_eq!(summary["live_lookup"], false);
        assert_eq!(summary["summary"]["worksheets"], 159);
        let dates = &summary["summary"]["worksheet_source_checks"];
        assert!(dates["earliest"].as_str().unwrap() <= dates["latest"].as_str().unwrap());
        assert_eq!(dates["unknown"], 0);
        assert!(summary["next_offset"].is_null());
        assert_eq!(summary["datasets"], json!([]));
        assert_eq!(summary["server"]["version"], env!("CARGO_PKG_VERSION"));
        assert!(!summary.to_string().contains("uvx"));
    }
}

#[test]
fn all_and_only_hosted_tools_have_filters() {
    let tools = tools_manifest()["tools"].take();
    let list = tools.as_array().unwrap();
    let names: Vec<_> = list.iter().map(|entry| &entry["name"]).collect();
    let spec = list.iter().find(|tool| tool["name"] == NAME).unwrap();
    assert!(!spec.to_string().to_lowercase().contains("installed"));
    assert_eq!(
        spec["inputSchema"]["properties"]["tool"]["anyOf"][0]["enum"],
        json!(names)
    );
    for name in names {
        let result = report(&json!({"tool":name}), 200);
        assert_eq!(&result["tool"], name);
    }
    for absent in [
        "Runs locally",
        "Local review aid",
        "aus-accounting://scope",
        "search_tax_rates",
        "Reads bundled data locally",
        "uvx",
    ] {
        assert!(!tools.to_string().contains(absent), "{absent}");
    }
    let calendar = report(
        &json!({"tool":"upcoming_super_deadlines","response_detail":"full"}),
        200,
    );
    assert_eq!(calendar["datasets"].as_array().unwrap().len(), 1);
    assert_eq!(
        calendar["datasets"][0]["dataset"],
        "payday_business_day_calendar"
    );
}

#[test]
fn each_new_filter_reports_its_own_sources_without_inventing_periods() {
    for (tool, dataset, count) in [
        ("get_lodgment_due_dates", "lodgment_program", 1),
        ("get_reviewed_rate", "reviewed_ato_rates", 1),
        ("validate_abn", "check_digit:ABN", 1),
        ("validate_acn", "check_digit:ACN", 1),
        (
            "list_ato_benchmark_industries",
            "ato_small_business_benchmarks:",
            2,
        ),
        ("get_ato_benchmarks", "ato_small_business_benchmarks:", 2),
    ] {
        let result = report(
            &json!({"tool":tool,"as_at":"2026-12-27","response_detail":"full"}),
            200,
        );
        let rows = result["datasets"].as_array().unwrap();
        assert_eq!(rows.len(), count, "{tool}");
        for row in rows {
            assert!(row["dataset"].as_str().unwrap().starts_with(dataset));
            assert!(
                row["sources"]
                    .as_array()
                    .is_some_and(|urls| !urls.is_empty()),
                "{tool}"
            );
            if dataset.starts_with("check_digit:") {
                assert_eq!(row["effective_periods"], "UNKNOWN");
                assert_eq!(row["as_at_status"], "UNKNOWN");
                assert_ne!(row["source_checked"], "UNKNOWN");
            }
        }
    }
}

#[test]
fn detail_pages_preserve_every_engine_row_and_source() {
    let day = "2026-12-27";
    let expected = freshness::report(&json!({"as_at":day})).unwrap();
    let expected = expected["datasets"].as_array().unwrap();
    assert_eq!(expected.len(), 169);
    let mut rows = Vec::new();
    let mut offset = 0;
    loop {
        let page = report(
            &json!({"response_detail":"full","offset":offset,"as_at":day}),
            200,
        );
        let records = page["datasets"].as_array().unwrap();
        assert!((1..=4).contains(&records.len()));
        let counts = page["summary"]["as_at_counts"].as_object().unwrap();
        assert_eq!(
            counts.values().map(|n| n.as_u64().unwrap()).sum::<u64>(),
            expected.len() as u64
        );
        rows.extend(records.iter().cloned());
        let Some(next) = page["next_offset"].as_u64() else {
            break;
        };
        assert_eq!(next as usize, rows.len());
        assert!(next > offset);
        offset = next;
    }
    assert_eq!(rows.len(), expected.len());
    for (row, source) in rows.iter_mut().zip(expected) {
        for tool in row["tools"].as_array().unwrap() {
            assert!(aus_accounting_mcp_core::contracts::tool(tool.as_str().unwrap()).is_some());
        }
        row["tools"] = source["tools"].clone();
        assert_eq!(row, source);
    }
    let one = report(&json!({"kind":"gst","as_at":day}), 200);
    assert_eq!(one["datasets"].as_array().unwrap().len(), 1);
    assert_eq!(one["datasets"][0]["dataset"], "tax_worksheet:gst");
    assert!(one["datasets"][0]["as_at_status"].is_string());
    assert_eq!(
        one["summary"]["worksheet_source_checks"]["earliest"],
        one["datasets"][0]["source_checked"]
    );
    assert_eq!(
        one,
        report(
            &json!({"kind":"gst","as_at":day,"response_detail":"summary"}),
            200
        )
    );
}

#[test]
fn page_offsets_accept_exact_integers_in_any_json_number_notation() {
    let page = |number: &str, status| {
        let offset: Value = serde_json::from_str(number).unwrap();
        report(&json!({"response_detail":"full","offset":offset}), status)
    };
    let expected = page("4", 200);
    for number in ["4.0", "4e0", "0.04e+2", "400e-2"] {
        assert_eq!(page(number, 200), expected, "{number}");
    }
    assert_eq!(page("-0.0", 200), page("0e200", 200));
    for number in [
        "4.0000000000000001",
        "1e-400",
        "-4e0",
        "1e999",
        "1e99999999999",
        "\"4\"",
    ] {
        assert_eq!(page(number, 400)["ok"], false, "{number}");
    }
}

#[test]
fn invalid_filters_never_expand_to_the_entire_catalogue() {
    for input in [
        json!({"tool":"search_tax_rates"}),
        json!({"kind":""}),
        json!({"kind":"a".repeat(81)}),
        json!({"offset":1.5,"response_detail":"full"}),
        json!({"tool":false}),
        json!({"as_at":1}),
        json!({"as_at":"2026-02-30"}),
        json!({"kind":true}),
        json!({"kind":"unknown"}),
        json!({"kind":"gst","tool":"calc_payday_super_deadline"}),
        json!({"unknown":true}),
        json!({"response_detail":"everything"}),
        json!({"offset":1}),
        json!({"offset":-1,"response_detail":"full"}),
        json!({"offset":500,"response_detail":"full"}),
    ] {
        assert_eq!(report(&input, 400)["ok"], false);
    }
}
