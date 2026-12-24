// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Cases worked in ATO publications, for the tools that the Python server never had. Each
//! source was read on 24 December 2026. `calculate_business_days` has its ATO case in
//! `tests/business_days.rs`.

use aus_accounting_mcp::handler::AccountingServer;
use serde_json::{Value, json};

fn call(name: &str, arguments: Value) -> Value {
    let reply = AccountingServer.call(name, &arguments);
    assert_eq!(reply["isError"], false, "{reply}");
    reply["structuredContent"].clone()
}

/// TR 2011/5 Example 1, paragraphs 123 to 128: Skye's and Bill's amended assessments.
/// <https://www.ato.gov.au/law/view/document?docid=TXR/TR20115/NAT/ATO/00001>
#[test]
fn objection_deadlines_match_taxation_ruling_tr_2011_5() {
    for (amended, last_day) in [("2011-05-20", "2012-08-01"), ("2012-07-01", "2012-08-30")] {
        let result = call(
            "calculate_part_ivc_objection_deadline",
            json!({
                "assessment_type": "amended_income_tax",
                "income_year": "2009-10",
                "notice_given_date": amended,
                "original_notice_given_date": "2010-08-01",
                "amended_before": false,
                "review_period_years": 2,
                "taxpayer_classification": "individual",
            }),
        );
        assert_eq!(result["last_day_to_lodge"], last_day);
    }
}

/// PCG 2021/4 case studies 7, 10 and 11: Jacinta, Astrid and Yan. Jacinta's $360,000 is
/// 102.86% of her $350,000 benchmark; the others use the first 2 factors only.
/// <https://www.ato.gov.au/law/view/document?docid=COG/PCG20214/NAT/ATO/00001>
#[test]
fn risk_zones_match_the_case_studies_in_pcg_2021_4() {
    for (share, tax, benchmark, aggregate, zone) in [
        (60.0, 33.32, json!(102.86), 10, "green"),
        (50.0, 28.56, Value::Null, 8, "amber"),
        (75.0, 32.92, Value::Null, 6, "green"),
    ] {
        let result = call(
            "score_pcg_2021_4_risk",
            json!({
                "scope_confirmed": true,
                "gateway_1_passed": true,
                "gateway_2_passed": true,
                "ipp_profit_share_pct": share,
                "effective_tax_rate_pct": tax,
                "benchmark_remuneration_pct": benchmark,
            }),
        );
        assert_eq!(result["scores"]["aggregate"], aggregate);
        assert_eq!(result["risk_zone"], zone);
    }
}

/// 'Due dates for lodging and paying your BAS' (last updated 17 September 2026): 'a July
/// monthly BAS is due on 21 August', and quarters 1 and 3 on 28 October and 28 April.
/// <https://www.ato.gov.au/businesses-and-organisations/preparing-lodging-and-paying/business-activity-statements-bas/due-dates-for-lodging-and-paying-your-bas>
///
/// 'GST reporting methods' (last updated 15 April 2021): Simpler BAS reports G1, 1A and 1B.
/// Full reporting adds G2, G3, G10 and G11.
/// <https://www.ato.gov.au/businesses-and-organisations/preparing-lodging-and-paying/business-activity-statements-bas/goods-and-services-tax-gst/gst-reporting-methods>
#[test]
fn bas_checklists_match_the_atos_due_dates_and_labels() {
    let simpler = json!(["G1", "1A", "1B"]);
    let full = json!(["G1", "G2", "G3", "G10", "G11", "1A", "1B"]);
    for (cycle, method, period_end, due, labels) in [
        ("monthly", "full", "2026-07-31", "2026-08-21", &full),
        (
            "quarterly",
            "simpler_bas",
            "2026-09-30",
            "2026-10-28",
            &simpler,
        ),
        (
            "quarterly",
            "simpler_bas",
            "2027-03-31",
            "2027-04-28",
            &simpler,
        ),
    ] {
        let result = call(
            "get_bas_preparation_checklist",
            json!({
                "period_end": period_end,
                "reporting_cycle": cycle,
                "accounting_basis": "cash",
                "gst_reporting_method": method,
                "obligations": [],
                "entity_type": "company",
                "channel": "self",
                "facts": {"consolidated_head_company": false, "lodges_electronically": false},
            }),
        );
        assert_eq!(result["due_dates"][0]["due_date"], due);
        assert_eq!(result["items"][0]["labels"], *labels);
    }
}
