// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Preserve original cross-source assertions that frozen payloads cannot prove.
use ato_benchmark_compare::dataset::{self, DataDir};
use aus_accounting_mcp::{contracts, handler::AccountingServer, prompts, resources};
use payday_super_checker::{calendar, csv_io, rates};
use serde_json::{Value, json};
use std::collections::BTreeSet;

fn normalise(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn length(tool: &str, argument: &str) -> usize {
    fn declared(schema: &Value) -> Option<u64> {
        schema["maxLength"]
            .as_u64()
            .or_else(|| schema["anyOf"].as_array()?.iter().find_map(declared))
    }
    declared(&contracts::tool(tool).unwrap()["inputSchema"]["properties"][argument])
        .expect("published string bound") as usize
}

#[test]
fn public_disclaimer_and_linked_worksheet_scopes_match_served_boundaries() {
    // test_resources.py: public disclaimer paragraphs and every engine boundary.
    let served = resources::read("aus-accounting://disclaimer").unwrap();
    let served = served.as_str().unwrap();
    let boundary = served
        .strip_prefix("# Boundary\n\n")
        .unwrap()
        .split_once("\n\n# ato-benchmark-compare")
        .unwrap()
        .0;
    let public = normalise(include_str!("../DISCLAIMER.md"));
    let paragraphs: Vec<_> = boundary.split("\n\n").collect();
    assert_eq!(paragraphs.len(), 6);
    for paragraph in paragraphs {
        assert!(public.contains(&normalise(paragraph)), "{paragraph}");
    }
    let scope = resources::read("aus-accounting://scope").unwrap();
    for (kind, entry) in scope["calculation_worksheets"].as_object().unwrap() {
        assert!(served.contains(entry["scope"].as_str().unwrap()), "{kind}");
    }
    for engine in resources::read("aus-accounting://component-versions").unwrap()["engines"]
        .as_array()
        .unwrap()
    {
        assert!(served.contains(engine["distribution"].as_str().unwrap()));
    }
}

#[test]
fn supported_tool_registry_and_standing_refusal_agree_with_scope() {
    // test_resources.py: scope distinguishes tools; refusal is the served text.
    let scope = resources::read("aus-accounting://scope").unwrap();
    let registered: BTreeSet<_> = contracts::CATALOGUE["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tool| tool["name"].as_str().unwrap())
        .filter(|name| *name != "generate_synthetic_sbr_fixture")
        .collect();
    let reviews: BTreeSet<_> = scope["review_tools"]
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(reviews, registered);
    assert_eq!(
        scope["synthetic_only_tools"],
        json!(["generate_synthetic_sbr_fixture"])
    );
    let refusal = AccountingServer.call("refuse_div7a", &json!({}));
    assert_eq!(refusal["isError"], false);
    assert_eq!(
        refusal["structuredContent"]["reason"],
        resources::read("aus-accounting://div7a-scope").unwrap()
    );
}

#[test]
fn advertised_worksheet_inputs_match_the_catalogue() {
    let scope = resources::read("aus-accounting://scope").unwrap();
    let catalogue = &scope["calculation_worksheets"];
    assert_eq!(
        *catalogue,
        australian_tax_calculators::engine::worksheet_catalogue()
    );
    let schema = &contracts::tool("calculate_tax_worksheet").unwrap()["inputSchema"];
    let facts = &schema["$defs"]["TaxFacts"];
    assert_eq!(
        facts["required"],
        serde_json::json!(["scope_confirmed", "kind"])
    );
    assert_eq!(facts["additionalProperties"], true);
    for (kind, entry) in catalogue.as_object().unwrap() {
        let example = &entry["example"]["facts"];
        let call = |facts: &Value| {
            AccountingServer.call("calculate_tax_worksheet", &json!({"facts":facts}))
        };
        let mut extra = example.clone();
        extra["not_an_input"] = json!(true);
        let refused = call(&extra);
        assert!(
            refused["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains(&format!("{kind} does not take not_an_input"))
        );
        for key in entry["required_inputs"].as_object().unwrap().keys() {
            let mut missing = example.clone();
            missing.as_object_mut().unwrap().shift_remove(key).unwrap();
            assert_eq!(call(&missing)["isError"], true, "{kind}.{key}");
        }
    }
}

#[test]
fn initialization_guidance_and_shared_public_identity_follow_discovery() {
    // Original stdio helpers require live tool/resource names and shared icons/site.
    // The public record's Python package versions remain historical release data.
    let info = serde_json::to_value(AccountingServer.get_info()).unwrap();
    let instructions = info["instructions"].as_str().unwrap();
    for (collection, key) in [("tools", "name"), ("resources", "uri")] {
        for item in contracts::CATALOGUE[collection].as_array().unwrap() {
            let name = item[key].as_str().unwrap();
            assert!(instructions.contains(name), "{name}");
        }
    }
    let record: Value = serde_json::from_str(include_str!("../server.json")).unwrap();
    for key in ["websiteUrl", "icons"] {
        assert_eq!(info["serverInfo"][key], record[key], "{key}");
    }
    assert_eq!(info["serverInfo"]["version"], aus_accounting_mcp::VERSION);
}

/// Some hosts keep only the first 4,096 characters of the instructions, and some only 512.
#[test]
fn the_instructions_and_freshness_report_stay_short() {
    let text = contracts::INSTRUCTIONS;
    assert!(text.chars().count() <= 4_096, "{}", text.chars().count());
    let (rules, _) = text.split_once("\n\n").unwrap();
    assert!(rules.chars().count() <= 512, "{}", rules.chars().count());
    for rule in [
        "Never invent",
        "Report UNKNOWN",
        "not a live lookup",
        "Have a person review",
    ] {
        assert!(rules.contains(rule), "{rule}");
    }
    let report = AccountingServer.call("get_data_freshness", &serde_json::json!({}));
    let size = report["content"][0]["text"].as_str().unwrap().len();
    assert!(size <= 30_000, "{size} bytes");
}

/// Every client loads the whole tool list into its model's context. Raise the limit only
/// for a new tool or fact that is worth the space.
#[test]
fn the_tool_list_stays_within_its_size_limit() {
    const LIMIT: usize = 220_802;
    let size = contracts::CATALOGUE["tools"].to_string().len();
    assert!(size <= LIMIT, "{size} bytes, over the limit of {LIMIT}");
    let paragraph = &contracts::tool("read_ato_ruling").unwrap()["outputSchema"]["$defs"]["RulingParagraph"]
        ["properties"];
    assert!(paragraph["title"].is_object());
}

#[test]
fn benchmark_prompt_names_current_required_inputs_and_expense_condition() {
    let prompt = prompts::get("compare_ato_benchmarks", None).unwrap();
    let text = prompt["messages"][0]["content"]["text"].as_str().unwrap();
    for required in contracts::tool("get_ato_benchmarks").unwrap()["inputSchema"]["required"]
        .as_array()
        .unwrap()
    {
        assert!(text.contains(required.as_str().unwrap()), "{required}");
    }
    assert!(text.contains("at least one expense bucket"));
    let refused = AccountingServer.call(
        "get_ato_benchmarks",
        &json!({
            "industry":"Bakeries and hot bread shops", "turnover":"850000.00", "other_income":"0"
        }),
    );
    assert_eq!(refused["isError"], true);
    assert!(
        refused["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("no expense figures were supplied")
    );
}

#[test]
fn resource_coverage_and_provenance_come_from_current_linked_tables() {
    // Native adaptation of monkeypatched Python loaders: compare the actual linked
    // tables directly, without adding a runtime injection interface.
    let served = resources::read("aus-accounting://payday-coverage").unwrap();
    let calendar = calendar::load_calendar(None).unwrap();
    let gic = rates::load_gic().unwrap();
    assert_eq!(
        served["calendar"],
        json!({
            "verified_from":calendar.verified_from.isoformat(),
            "verified_until":calendar.verified_until.isoformat(),
            "coverage_until":calendar.coverage_until.isoformat()
        })
    );
    assert_eq!(served["gic"]["known_until"], gic.last_known().isoformat());
    assert_eq!(served["gic"]["provenance"], gic.provenance());
    let served = resources::read("aus-accounting://benchmark-dataset-years").unwrap();
    let years = dataset::available_years(&DataDir::Shipped);
    assert!(!years.is_empty());
    assert_eq!(served["latest_benchmark_year"], json!(years.last()));
    let entries = served["datasets"].as_array().unwrap();
    assert_eq!(entries.len(), years.len());
    for (entry, year) in entries.iter().zip(&years) {
        let data = dataset::load(Some(year), &DataDir::Shipped).unwrap();
        assert_eq!(entry["benchmark_year"], *year);
        assert_eq!(entry["business_types"], data.business_types.len());
        assert_eq!(
            entry["source"],
            ato_benchmark_compare::report::raw_json(&data.source)
        );
    }
}

#[test]
fn discovery_year_and_industry_bounds_admit_every_shipped_dataset() {
    let bound = length("get_div7a_benchmark_rate", "year_of_income");
    for (tool, argument) in [
        ("list_ato_benchmark_industries", "year"),
        ("get_ato_benchmarks", "year"),
        ("review_div7a_loan", "year_of_income"),
        ("review_div7a_loan", "year_loan_made"),
    ] {
        assert_eq!(length(tool, argument), bound);
    }
    let year = div7a_loan_review::years::parse_year(
        &div7a_loan_review::raw::Raw::Str("2026-27".into()),
        "year",
    )
    .unwrap();
    assert_eq!(year.label().chars().count(), bound);
    let industry = length("get_ato_benchmarks", "industry");
    assert_eq!(length("list_ato_benchmark_industries", "search"), industry);
    let years = dataset::available_years(&DataDir::Shipped);
    assert!(!years.is_empty());
    let mut names = 0;
    for year in years {
        assert_eq!(year.chars().count(), bound, "{year}");
        for business in dataset::load(Some(&year), &DataDir::Shipped)
            .unwrap()
            .business_types
        {
            assert!(
                business.name.chars().count() <= industry,
                "{}",
                business.name
            );
            names += 1;
        }
    }
    assert!(names > 0);
}

/// The 2 notes on an unsettled payday row, with the hint cut down to its dates.
fn open_row_notes(paid: &str, received: Option<&str>) -> Vec<String> {
    let row = json!({
        "qe_day": paid, "received": received, "remitted": received.map(|_| paid),
        "sg_amount": "120.00", "first_to_fund": false, "out_of_cycle": false,
        "as_at": "2027-02-20",
    });
    let reply = AccountingServer.call("calc_payday_super_deadline", &row);
    let result = &reply["structuredContent"]["result"];
    assert_eq!(result["verdict"], "UNKNOWN", "{reply}");
    let caveats = result["caveats"].as_array().unwrap().iter();
    caveats
        .map(|c| c.as_str().unwrap())
        .filter(|c| c.contains("not the first to this fund") || c.contains("every reading;"))
        .map(|c| {
            c.rsplit_once(" (due ")
                .map_or(c, |(_, dates)| dates)
                .to_owned()
        })
        .collect()
}

/// Each expected ending is the one `aus-accounting-mcp` 0.17.2 gives for the same row.
#[test]
fn an_open_payday_due_date_says_when_the_row_is_late_on_every_reading() {
    let same = |verdict: &str| {
        format!(
            "on the facts supplied this row is {verdict} on every reading; only the due date, \
             days late and charge are open"
        )
    };
    for (paid, received, first) in [
        (
            "2026-09-16",
            "2026-10-12",
            Some("2026-10-16 to 2026-10-19, unresolved holiday window)"),
        ),
        (
            "2026-09-16",
            "2026-10-17",
            Some("2026-10-19) (this depends on whether 2026-09-28 is a public holiday)"),
        ),
        (
            "2026-12-15",
            "2027-01-16",
            Some(
                "2027-01-18 to 2027-01-19, unresolved holiday window) (this depends on whether \
                 2026-12-24 or 2026-12-31 is a public holiday)",
            ),
        ),
        // Too late even for a first contribution, so there is no hint to give.
        ("2026-09-19", "2026-10-22", None),
    ] {
        let mut expected: Vec<String> = first.map(str::to_owned).into_iter().collect();
        expected.push(same("LATE"));
        assert_eq!(
            open_row_notes(paid, Some(received)),
            expected,
            "{paid} {received}"
        );
    }
    assert_eq!(open_row_notes("2026-09-16", None), [same("UNPAID")]);
    // On time on 1 reading and late on another: neither note applies.
    assert!(open_row_notes("2026-09-17", Some("2026-09-29")).is_empty());
}

/// Other rows can decide whether a first contribution would have had longer. Here it
/// would on 1 reading of 3 November and not on the other, so there is no hint.
#[test]
fn an_open_payday_row_has_no_hint_that_only_some_readings_give() {
    let row = |paid: &str, received: Option<&str>, first: bool| {
        json!({
            "employee_id": "SYN1", "qe_day": paid, "received": received,
            "remitted": received.map(|_| paid), "sg_amount": "120.00",
            "first_to_fund": first, "out_of_cycle": false, "db_interest": false,
        })
    };
    let mut early = row("2026-11-02", Some("2026-12-01"), true);
    early["out_of_cycle"] = json!(true);
    early["next_standard_qe_day"] = json!("2026-11-08");
    let input = json!({"as_at": "2027-02-20", "contributions": [
        early,
        row("2026-11-17", Some("2026-12-05"), false),
        row("2026-11-07", None, false),
    ]});
    let reply = AccountingServer.call("review_payday_super_contributions", &input);
    let late = &reply["structuredContent"]["results"][1];
    assert_eq!(late["verdict"], "UNKNOWN", "{reply}");
    let caveats = late["caveats"].to_string();
    assert!(caveats.contains("LATE on every reading;"), "{caveats}");
    assert!(!caveats.contains("not the first to this fund"), "{caveats}");
}

/// The row's own due date is settled here, but a first contribution's is not.
#[test]
fn a_settled_payday_row_names_the_holidays_its_hint_turns_on() {
    let row = json!({
        "qe_day": "2026-12-13", "received": "2027-01-14", "remitted": "2026-12-13",
        "sg_amount": "120.00", "first_to_fund": false, "out_of_cycle": false,
        "as_at": "2027-02-20",
    });
    let reply = AccountingServer.call("calc_payday_super_deadline", &row);
    let result = &reply["structuredContent"]["result"];
    assert_eq!(result["verdict"], "LATE", "{reply}");
    let caveats = result["caveats"].to_string();
    let hint = "(due 2027-01-14 to 2027-01-15, unresolved holiday window) (this depends on \
                whether 2026-12-24 or 2026-12-31 is a public holiday)";
    assert!(caveats.contains(hint), "{caveats}");
}

#[test]
fn discovery_date_bounds_admit_every_linked_engine_format() {
    let bound = length("calc_payday_super_deadline", "qe_day");
    for (tool, argument) in [
        ("calc_payday_super_deadline", "as_at"),
        ("calc_payday_super_deadline", "remitted"),
        ("calc_payday_super_deadline", "received"),
        ("calc_payday_super_deadline", "next_standard_qe_day"),
        ("review_payday_super_contributions", "as_at"),
        ("build_payday_super_evidence_pack", "as_at"),
    ] {
        assert_eq!(length(tool, argument), bound);
    }
    // 2027-09-13 22:30:45.123456 written in every format the linked parser names.
    // %f is Python's six digits.
    let dates = [
        ("%Y-%m-%d", "2027-09-13"),
        ("%d/%m/%Y", "13/09/2027"),
        ("%d-%m-%Y", "13-09-2027"),
        ("%d/%m/%y", "13/09/27"),
        ("%d %b %Y", "13 Sep 2027"),
        ("%d %B %Y", "13 September 2027"),
    ];
    let times = [
        ("%H:%M", "22:30"),
        ("%H:%M:%S", "22:30:45"),
        ("%H:%M:%S.%f", "22:30:45.123456"),
        ("%I:%M %p", "10:30 PM"),
        ("%I:%M:%S %p", "10:30:45 PM"),
    ];
    assert_eq!(csv_io::DATE_FORMATS, dates.map(|item| item.0));
    assert_eq!(csv_io::TIME_FORMATS, times.map(|item| item.0));
    let mut shapes = vec!["2027-09-13T22:30:45.123456".to_string()];
    for (_, date) in dates {
        shapes.push(date.to_string());
        for (_, time) in times {
            shapes.push(format!("{date} {time}"));
        }
    }
    let expected = payday_super_checker::py::Date::new(2027, 9, 13).unwrap();
    for shape in shapes {
        assert_eq!(
            csv_io::parse_date_text(&shape).unwrap(),
            Some(expected),
            "{shape}"
        );
        assert!(shape.chars().count() <= bound, "{shape}");
    }
}

#[test]
fn rate_and_worksheet_schema_resources_match_live_tool_contracts() {
    let rate_reply = AccountingServer.call(
        "get_reviewed_rate",
        &json!({"record_id": "concessional-cap-2026-27", "as_at": "2026-08-01"}),
    );
    assert_eq!(rate_reply["isError"], false);
    assert_eq!(rate_reply["structuredContent"]["status"], "FOUND");
    let resource_rate = resources::read("aus-accounting://rates/concessional-cap-2026-27").unwrap();
    assert_eq!(
        resource_rate["record"],
        rate_reply["structuredContent"]["record"]
    );
    assert_eq!(
        resource_rate["statement"],
        rate_reply["structuredContent"]["statement"]
    );
    assert_eq!(
        resource_rate["covered_years"],
        rate_reply["structuredContent"]["covered_years"]
    );

    let cases: Vec<Value> =
        serde_json::from_str(include_str!("fixtures/native/adapter-contracts.json")).unwrap();
    let mut validated = 0usize;
    for case in cases {
        if case["request"]["name"] != "calculate_tax_worksheet" {
            continue;
        }
        let reply = AccountingServer.call("calculate_tax_worksheet", &case["request"]["arguments"]);
        if reply["isError"] == true {
            continue;
        }
        let facts = &case["request"]["arguments"]["facts"];
        let kind = facts["kind"].as_str().unwrap();
        let schema =
            resources::read(&format!("aus-accounting://worksheets/{kind}/schema")).unwrap();
        contracts::validate_schema(&schema, facts)
            .unwrap_or_else(|e| panic!("historical valid {kind} call failed schema: {e}\n{facts}"));
        validated += 1;
    }
    assert!(validated > 0);
}
