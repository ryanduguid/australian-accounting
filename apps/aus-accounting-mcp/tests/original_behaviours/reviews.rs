// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use super::*;

pub(super) fn check_rounding(csv: &str, single: &Value, group: &Value) {
    let mut reader = payday_super_checker::csv_io::DictReader::new(csv.as_bytes())
        .ok()
        .unwrap();
    let row = reader.next_row().ok().unwrap().unwrap();
    let field = |name| {
        let (_, cell) = row
            .iter()
            .find(|(key, _)| key.as_deref() == Some(name))
            .unwrap();
        let payday_super_checker::csv_io::Cell::Value(text) = cell else {
            panic!("missing CSV value")
        };
        text.as_str()
    };
    assert_eq!(
        (field("notional_earnings"), field("sgc_estimate_high")),
        ("1.56", "194.50")
    );
    let cents = Regex::new(r"^[0-9]+\.[0-9]{2}$").unwrap();
    for result in [&single["result"], &group["results"][0]] {
        for (path, column) in [
            ("/notional_earnings", "notional_earnings"),
            ("/experimental_sgc_low", "sgc_estimate_low"),
            ("/experimental_sgc_high", "sgc_estimate_high"),
            ("/uplift/clean_history/vds_within_30d", "uplift_best_case"),
            ("/uplift/prior_history/no_vds", "uplift_worst_case"),
        ] {
            assert_eq!(result.pointer(path).unwrap(), field(column), "{path}");
        }
        for key in [
            "notional_earnings",
            "experimental_sgc_low",
            "experimental_sgc_high",
        ] {
            assert!(cents.is_match(result[key].as_str().unwrap()));
        }
        for scenario in result["uplift"].as_object().unwrap().values() {
            for value in scenario.as_object().unwrap().values() {
                assert!(cents.is_match(value.as_str().unwrap()));
            }
        }
    }
}

pub(super) fn check_labour_inputs() {
    use ato_benchmark_compare::{decimal::Decimal, mapping::BUCKETS, ratios::compute};
    let mut totals: Vec<_> = BUCKETS
        .iter()
        .map(|(name, _)| (name.to_string(), Decimal::from_int(0)))
        .collect();
    let supplied: Vec<_> = totals.iter().map(|(name, _)| name.clone()).collect();
    fn set(totals: &mut [(String, Decimal)], name: &str, value: i64) {
        totals.iter_mut().find(|(key, _)| key == name).unwrap().1 = Decimal::from_int(value);
    }
    set(&mut totals, "turnover", 850000);
    set(&mut totals, "salary_wages", 1);
    let figures = compute(&totals, &supplied, Some(&Decimal::from_int(200000))).unwrap();
    let checks: Vec<_> = figures
        .warning_details
        .iter()
        .filter(|check| check.code == "w1_used_for_labour")
        .collect();
    assert_eq!(checks.len(), 1);
    let required: BTreeSet<_> = checks[0]
        .required_fields
        .iter()
        .map(String::as_str)
        .collect();
    assert_eq!(
        required,
        BTreeSet::from([
            "w1",
            "salary_wages",
            "cost_of_sales_labour",
            "associated_persons"
        ])
    );
    set(&mut totals, "salary_wages", 80000);
    set(&mut totals, "cost_of_sales_labour", 50000);
    for associates in [0, 50000] {
        set(&mut totals, "associated_persons", associates);
        assert_eq!(
            compute(&totals, &supplied, Some(&Decimal::from_int(50000)))
                .unwrap()
                .labour
                .to_string(),
            "130000"
        );
    }
}

pub(super) fn check_summary(tool: &str, mut arguments: Value) {
    arguments["response_detail"] = json!("summary");
    let summary = call(tool, arguments.clone());
    arguments["response_detail"] = json!("full");
    let full = call(tool, arguments);
    assert!(
        serde_json::to_vec(&summary).unwrap().len() * 2 < serde_json::to_vec(&full).unwrap().len()
    );
    for key in ["engine", "engine_version", "law_content_date"] {
        assert_eq!(summary[key], full[key]);
    }
    if tool == "review_div7a_loan" {
        assert_eq!(summary["gate"]["verdict"], "COMPLYING");
        assert_eq!(
            summary["minimum_yearly_repayment"]["myr_required"],
            "108770.00"
        );
        assert!(summary["gate"].get("statutory_trace").is_none());
        assert!(full["gate"]["statutory_trace"].is_array());
    } else {
        assert_eq!(summary["benchmark_rate"], "0.0837");
        assert_eq!(
            summary["source"]["verify_at"],
            full["provenance"]["verify_at"]
        );
        assert!(summary.get("provenance").is_none());
        assert!(summary.get("statutory_trace").is_none());
    }
}

pub(super) fn reconstruct_industries(search: Value) {
    let complete = call(
        "list_ato_benchmark_industries",
        json!({"search":search,"year":"2023-24"}),
    );
    let mut collected = Vec::new();
    let mut offset = 0;
    loop {
        let page = call(
            "list_ato_benchmark_industries",
            json!({"search":search,"year":"2023-24","limit":7,"offset":offset}),
        );
        let industries = page["industries"].as_array().unwrap();
        assert_eq!(page["count"], industries.len());
        assert!(industries.len() <= 7);
        assert_eq!(page["total_count"], complete["count"]);
        assert_eq!(page["offset"], offset);
        for key in [
            "engine",
            "engine_version",
            "benchmark_year",
            "source",
            "total_business_types",
        ] {
            assert_eq!(page[key], complete[key]);
        }
        collected.extend(industries.iter().cloned());
        if page["has_more"] == false {
            assert!(page["next_offset"].is_null());
            break;
        }
        let next = page["next_offset"].as_u64().unwrap();
        assert_eq!(next, offset + industries.len() as u64);
        assert!(next > offset);
        offset = next;
    }
    assert_eq!(collected, *complete["industries"].as_array().unwrap());
}
