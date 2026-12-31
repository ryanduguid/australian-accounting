// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Hosted worksheet years can be narrower than the linked calculator's years.
use aus_accounting_mcp_core::call;
use serde_json::{Value, json};

fn describe(kind: &str) -> Value {
    call("describe_tax_worksheet", &json!({"kind":kind}))["structuredContent"].take()
}

fn calculate(facts: &Value) -> Value {
    call("calculate_tax_worksheet", &json!({"facts":facts}))
}

#[test]
fn only_the_reviewed_years_are_advertised_and_calculable() {
    for (kind, amount, expected) in [
        ("gst", "gst", "100.00"),
        ("depreciation", "deduction", "120.00"),
        ("capital_gains", "net_capital_gain", "300.00"),
        ("fbt", "fbt_estimate", "1864.49"),
        ("medicare_levy", "medicare_levy", "198.90"),
    ] {
        let mut entry = describe(kind);
        let (field, years, before, after) = match kind {
            "fbt" => ("year_ended", json!([2026, 2027]), json!(2025), json!(2028)),
            "medicare_levy" => (
                "year",
                json!(["2024-25", "2025-26", "2026-27"]),
                json!("2023-24"),
                json!("2027-28"),
            ),
            _ => (
                "year",
                json!(["2025-26", "2026-27"]),
                json!("2024-25"),
                json!("2027-28"),
            ),
        };
        let periods = entry["supported_periods"].as_array().unwrap();
        let advertised: Vec<_> = periods.iter().map(|p| &p["arguments"][field]).collect();
        assert_eq!(json!(advertised), years, "{kind}");
        let mut facts = entry["example"]["facts"].take();
        facts[field] = years.as_array().unwrap().last().unwrap().clone();
        let reply = calculate(&facts);
        let result = &reply["structuredContent"];
        assert_eq!(result["ok"], true, "{kind}: {reply}");
        assert_eq!(result["amounts"][amount], expected, "{kind}");
        if kind == "fbt" {
            assert_eq!(result["period"], "year ended 31 March 2027");
            assert!(
                result["scope"]
                    .as_str()
                    .unwrap()
                    .contains("FBT return 2026 instructions")
            );
        } else {
            assert_eq!(result["period"], "2026-27");
        }
        for unsupported in [before, after] {
            facts[field] = unsupported;
            assert_eq!(calculate(&facts)["isError"], true, "{kind}: {facts}");
        }
    }
}

#[test]
fn the_single_levy_uses_the_enacted_limits_and_warns_of_later_changes() {
    let mut facts = describe("medicare_levy")["example"]["facts"].take();
    facts["year"] = json!("2026-27");
    for (income, levy) in [
        ("28011", "0.00"),
        ("28012", "0.10"),
        ("35013", "700.20"),
        ("35014", "700.28"),
    ] {
        facts["taxable_income"] = json!(income);
        let reply = calculate(&facts);
        let result = &reply["structuredContent"];
        assert_eq!(
            result["amounts"]["medicare_levy"], levy,
            "{income}: {reply}"
        );
        assert!(result["warnings"].to_string().contains("a later Act"));
    }
}

#[test]
fn missing_publications_are_explained_and_never_filled_from_the_previous_year() {
    for (kind, reason) in [
        ("excess_contributions", "April to June 2027"),
        ("invalid_carer_tax_offset", "annual and daily offset"),
        ("lodgment_required", "return lodgment instrument"),
    ] {
        let mut entry = describe(kind);
        let scope = entry["scope"].as_str().unwrap();
        assert!(
            scope.contains("2026-27") && scope.contains(reason),
            "{kind}: {scope}"
        );
        let periods = entry["supported_periods"].as_array().unwrap();
        assert_eq!(
            periods.iter().filter_map(|p| p["end"].as_str()).max(),
            Some("2026-06-30"),
            "{kind}"
        );
        let mut facts = entry["example"]["facts"].take();
        facts["year"] = json!("2026-27");
        let reply = calculate(&facts);
        assert_eq!(reply["isError"], true, "{kind}: {reply}");
        assert!(
            reply["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("2026-27"),
            "{kind}: {reply}"
        );
        assert!(reply.get("structuredContent").is_none());
    }
}
