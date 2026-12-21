// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use lodgment_calendar::api::{OBLIGATIONS, READ, SCHEMA, checklist_text, evaluate};
use serde_json::{Value, json};
use std::io::Write;
use std::process::{Command, Stdio};

fn base() -> Value {
    json!({"period_end":"2026-09-30","reporting_cycle":"quarterly","accounting_basis":"cash",
        "gst_reporting_method":"simpler_bas","obligations":[],"entity_type":"company","channel":"self",
        "facts":{"consolidated_head_company":false,"lodges_electronically":true}})
}

fn with(changes: Value) -> Value {
    let mut request = base();
    for (key, value) in changes.as_object().unwrap() {
        request[key] = value.clone();
    }
    request
}

fn check(request: &Value) -> Value {
    evaluate("bas-checklist", request).unwrap()
}

fn ids(document: &Value) -> Vec<String> {
    document["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["id"].as_str().unwrap().to_owned())
        .collect()
}

fn refusal(request: &Value) -> String {
    evaluate("bas-checklist", request).unwrap_err()
}

#[test]
fn gst_only_checklist_has_the_simpler_bas_labels_checks_and_records() {
    assert_eq!(
        ids(&check(&base())),
        [
            "GST-LABELS-SIMPLER",
            "GST-BASIS-CASH",
            "GST-RECONCILE-1A",
            "GST-RECONCILE-1B",
            "GST-TAX-INVOICE",
            "GST-CHECK",
            "RECORDS",
            "LODGE-AND-PAY"
        ]
    );
}

#[test]
fn full_reporting_and_accruals_replace_the_simpler_and_cash_items() {
    let document = check(&with(
        json!({"gst_reporting_method":"full","accounting_basis":"accruals"}),
    ));
    let ids = ids(&document);
    assert_eq!(
        ids[..3],
        ["GST-LABELS-FULL", "GST-FULL-METHOD", "GST-BASIS-ACCRUALS"]
    );
    assert_eq!(
        document["items"][0]["labels"],
        json!(["G1", "G2", "G3", "G10", "G11", "1A", "1B"])
    );
    assert!(
        !ids.iter()
            .any(|i| i == "GST-LABELS-SIMPLER" || i == "GST-BASIS-CASH")
    );
}

#[test]
fn each_obligation_adds_only_its_own_items() {
    let expected: [(&str, &[&str]); 6] = [
        (
            "payg_withholding",
            &["PAYGW-LABELS", "PAYGW-RECONCILE-W1", "PAYGW-RECONCILE-W5"],
        ),
        ("payg_instalments", &["PAYGI-AMOUNT"]),
        ("fbt_instalments", &["FBT-LABELS", "FBT-VARY"]),
        ("fuel_tax_credits", &["FTC-LABELS", "FTC-TIMING-CASH"]),
        ("wine_equalisation_tax", &["WET-LABELS"]),
        ("luxury_car_tax", &["LCT-LABELS"]),
    ];
    let gst_only = ids(&check(&base()));
    for (name, added) in expected {
        let mut request = with(json!({ "obligations": [name] }));
        if name == "payg_instalments" {
            request["payg_instalment_method"] = json!("amount");
        }
        let document = check(&request);
        let got: Vec<String> = ids(&document)
            .into_iter()
            .filter(|i| !gst_only.contains(i))
            .collect();
        assert_eq!(got, added, "{name}");
        for item in document["items"].as_array().unwrap() {
            let owner = item["obligation"].as_str().unwrap();
            assert!(["gst", "all", name].contains(&owner), "{name}: {owner}");
        }
    }
}

#[test]
fn instalment_rate_option_and_accruals_fuel_timing() {
    let document = check(&with(
        json!({"obligations":["fuel_tax_credits","payg_instalments"],
        "payg_instalment_method":"rate","accounting_basis":"accruals"}),
    ));
    let ids = ids(&document);
    for id in ["PAYGI-RATE", "PAYGI-RECONCILE-T1", "FTC-TIMING-ACCRUALS"] {
        assert!(ids.iter().any(|i| i == id), "{id}");
    }
    assert!(
        !ids.iter()
            .any(|i| i == "PAYGI-AMOUNT" || i == "FTC-TIMING-CASH")
    );
    assert_eq!(
        document["request"]["obligations"],
        json!(["payg_instalments", "fuel_tax_credits"])
    );
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "cohesive table-driven checklist refusal test"
)]
fn refusals_name_what_is_not_covered_or_cannot_exist() {
    let cases = [
        (
            json!({"reporting_cycle":"annual"}),
            "annual GST reporting is not covered",
        ),
        (
            json!({"reporting_cycle":"weekly"}),
            "reporting_cycle must be one of monthly, quarterly",
        ),
        (
            json!({"accounting_basis":null}),
            "accounting_basis must be one of cash, accruals",
        ),
        (
            json!({"gst_reporting_method":"gst_instalments"}),
            "gst_reporting_method must be one of simpler_bas, full",
        ),
        (json!({"obligations":null}), "obligations must be a list"),
        (
            json!({"obligations":["gst"]}),
            "obligations may hold only payg_withholding",
        ),
        (
            json!({"obligations":["luxury_car_tax","luxury_car_tax"]}),
            "obligations lists luxury_car_tax twice",
        ),
        (
            json!({"obligations":["payg_instalments"]}),
            "payg_instalment_method must be one of amount, rate",
        ),
        (
            json!({"payg_instalment_method":"amount"}),
            "payg_instalment_method applies only with payg_instalments",
        ),
        (
            json!({"reporting_cycle":"monthly","period_end":"2026-08-31","obligations":["payg_instalments"],"payg_instalment_method":"rate"}),
            "PAYG and FBT instalments on a monthly BAS are not covered",
        ),
        (
            json!({"reporting_cycle":"monthly","period_end":"2026-08-31","obligations":["fbt_instalments"]}),
            "PAYG and FBT instalments on a monthly BAS are not covered",
        ),
        (
            json!({"period_end":"2026-09-29"}),
            "period_end must be the last day of a quarter",
        ),
        (
            json!({"period_end":"2026-10-31"}),
            "period_end must be the last day of a quarter",
        ),
        (json!({"period_end":"2026-06-30"}), "only year recorded"),
        (
            json!({"reporting_cycle":"monthly","period_end":"2027-07-31"}),
            "period_end must be the last day of a month",
        ),
        (
            json!({"period_end":"30/09/2026"}),
            "period_end must be a real date in YYYY-MM-DD form",
        ),
        (
            json!({"client_name":"Example Pty Ltd"}),
            "unknown request field: 'client_name'",
        ),
        (json!({"entity_type":null}), "entity_type must be one of"),
        (json!({"channel":"post"}), "channel must be one of"),
        (json!({"facts":{"abn":true}}), "unknown fact: 'abn'"),
    ];
    for (changes, message) in cases {
        let error = refusal(&with(changes.clone()));
        assert!(error.contains(message), "{changes}: {error}");
    }
    assert_eq!(refusal(&json!([])), "request must be one JSON object");
    assert_eq!(
        evaluate("bas-checklists", &base()).unwrap_err(),
        "unknown JSON command: 'bas-checklists'"
    );
}

#[test]
fn due_dates_on_boundary_periods() {
    let due = |request: Value| -> Value { check(&request)["due_dates"].clone() };
    // Quarter 1 lodged online by the business: the 2-week concession to 11 November.
    let q1 = due(base());
    assert_eq!(q1[0]["period"], "2026-27 Q1");
    assert_eq!(q1[0]["rule_id"], "AS-Q-ONLINE");
    assert_eq!(q1[0]["due_date"], "2026-11-11");
    // Quarter 2: 28 February 2027 is a Sunday and 1 March is Labour Day in WA.
    let q2 = due(with(json!({"period_end":"2026-12-31"})));
    assert_eq!(q2[0]["rule_id"], "AS-Q-28");
    assert_eq!(q2[0]["nominal_due_date"], "2027-02-28");
    assert_eq!(q2[0]["due_date"], "2027-03-02");
    // A monthly December BAS lodged by an agent: 21 February 2027 is a Sunday.
    let december = due(with(
        json!({"reporting_cycle":"monthly","period_end":"2026-12-31",
        "channel":"bas_agent","facts":{"annual_turnover_up_to_10m":true,"deferred_gst_registered":false,
        "lodges_electronically":true,"previous_statement_lodged_electronically":true}}),
    ));
    assert_eq!(december[0]["period"], "2026-12");
    assert_eq!(december[0]["rule_id"], "AS-M-DEC-AGENT");
    assert_eq!(december[0]["due_date"], "2027-02-22");
    // A missing fact leaves the date UNKNOWN and names the fact.
    let unknown = due(with(json!({"facts":{"consolidated_head_company":false}})));
    assert_eq!(unknown[0]["status"], "UNKNOWN");
    assert_eq!(unknown[0]["due_date"], Value::Null);
    assert_eq!(unknown[0]["missing"].as_array().unwrap().len(), 1);
    assert!(
        unknown[0]["missing"][0]
            .as_str()
            .unwrap()
            .starts_with("lodges_electronically: ")
    );
}

#[test]
fn every_quarter_and_month_maps_to_its_due_dates_period() {
    for (end, period) in [
        ("2026-09-30", "2026-27 Q1"),
        ("2026-12-31", "2026-27 Q2"),
        ("2027-03-31", "2026-27 Q3"),
        ("2027-06-30", "2026-27 Q4"),
    ] {
        assert_eq!(check(&with(json!({ "period_end": end })))["period"], period);
    }
    for (end, period) in [
        ("2026-07-31", "2026-07"),
        ("2027-02-28", "2027-02"),
        ("2027-06-30", "2027-06"),
    ] {
        let document = check(&with(json!({"reporting_cycle":"monthly","period_end":end})));
        assert_eq!(document["period"], period);
        assert_eq!(document["due_dates"][0]["period"], period);
    }
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "cohesive JSON schema stability contract test"
)]
fn json_schema_is_stable() {
    let document = check(&with(json!({"obligations":["payg_withholding"]})));
    let keys = |v: &Value| -> Vec<String> { v.as_object().unwrap().keys().cloned().collect() };
    assert_eq!(
        keys(&document),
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
    );
    assert_eq!(document["schema"], SCHEMA);
    assert_eq!(
        keys(&document["request"]),
        [
            "period_end",
            "reporting_cycle",
            "accounting_basis",
            "gst_reporting_method",
            "obligations",
            "payg_instalment_method",
            "entity_type",
            "channel"
        ]
    );
    assert_eq!(
        keys(&document["items"][0]),
        ["id", "obligation", "step", "labels", "text", "source"]
    );
    assert_eq!(
        keys(&document["items"][0]["source"]),
        ["url", "section", "page_updated", "read"]
    );
    assert_eq!(
        keys(&document["weekend_and_holiday_rule"]),
        ["text", "sources"]
    );
    assert!(
        document["privacy"]
            .as_str()
            .unwrap()
            .contains("no client name, ABN")
    );
}

fn golden(name: &str) -> Value {
    let path = format!(
        "{}/tests/fixtures/bas-checklist/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// The parts of a checklist a reader acts on: period, due date and each
/// item's id, labels and source page.
fn outline(document: &Value) -> Value {
    let row = &document["due_dates"][0];
    json!({"request":document["request"],"period":document["period"],
        "due_date":{"status":row["status"],"rule_id":row["rule_id"],
            "nominal_due_date":row["nominal_due_date"],"due_date":row["due_date"]},
        "items":document["items"].as_array().unwrap().iter().map(|i| json!({"id":i["id"],
            "labels":i["labels"],"source":i["source"]["url"]})).collect::<Vec<_>>()})
}

#[test]
fn golden_checklists_for_3_invented_businesses() {
    for name in ["cafe-quarterly", "winery-monthly", "transport-quarterly"] {
        let document = check(&golden(&format!("{name}.input.json")));
        assert_eq!(
            outline(&document),
            golden(&format!("{name}.json")),
            "{name}"
        );
        assert_eq!(document["due_dates"].as_array().unwrap().len(), 1);
    }
}

/// Every request a caller could make for the recorded year, with each
/// obligation set, method and basis: deterministic, sourced and dated.
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "cohesive exhaustive checklist determinism and citation test"
)]
fn every_combination_is_deterministic_and_every_item_is_sourced_and_dated() {
    let mut checked = 0;
    for (cycle, ends) in [
        (
            "quarterly",
            vec!["2026-09-30", "2026-12-31", "2027-03-31", "2027-06-30"],
        ),
        ("monthly", vec!["2026-07-31", "2026-12-31", "2027-06-30"]),
    ] {
        for end in ends {
            for basis in ["cash", "accruals"] {
                for method in ["simpler_bas", "full"] {
                    for mask in 0..1 << OBLIGATIONS.len() {
                        for instalment in ["amount", "rate"] {
                            let names: Vec<&str> = (0..OBLIGATIONS.len())
                                .filter(|i| mask & (1 << i) != 0)
                                .map(|i| OBLIGATIONS[i])
                                .collect();
                            let instalments = names.contains(&"payg_instalments");
                            if !instalments && instalment == "rate" {
                                continue;
                            }
                            let method_value = instalments.then_some(instalment);
                            let request = with(json!({"reporting_cycle":cycle,"period_end":end,
                                "accounting_basis":basis,"gst_reporting_method":method,"obligations":names,
                                "payg_instalment_method":method_value}));
                            let result = evaluate("bas-checklist", &request);
                            if cycle == "monthly"
                                && (instalments || names.contains(&"fbt_instalments"))
                            {
                                assert!(result.is_err());
                                continue;
                            }
                            let document = result.unwrap();
                            let mut reversed = request.clone();
                            reversed["obligations"] = json!(names.iter().rev().collect::<Vec<_>>());
                            assert_eq!(evaluate("bas-checklist", &reversed).unwrap(), document);
                            assert_eq!(checklist_text(&document), checklist_text(&check(&request)));
                            let items = document["items"].as_array().unwrap();
                            let mut seen = std::collections::BTreeSet::new();
                            for item in items {
                                assert!(seen.insert(item["id"].as_str().unwrap()));
                                let source = &item["source"];
                                assert!(
                                    source["url"].as_str().unwrap().starts_with("https://www.")
                                );
                                assert!(!source["section"].as_str().unwrap().is_empty());
                                assert!(!source["page_updated"].as_str().unwrap().is_empty());
                                assert_eq!(source["read"], READ);
                            }
                            assert_eq!(document["due_dates"].as_array().unwrap().len(), 1);
                            checked += 1;
                        }
                    }
                }
            }
        }
    }
    assert!(checked > 1000, "{checked}");
}

fn run(args: &[&str], input: &[u8]) -> std::process::Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_lodgment-calendar"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(input).unwrap();
    child.wait_with_output().unwrap()
}

#[test]
fn command_writes_json_or_text_and_refuses_on_stderr() {
    let input = std::fs::read(format!(
        "{}/tests/fixtures/bas-checklist/transport-quarterly.input.json",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap();
    let json_output = run(&["bas-checklist"], &input);
    assert!(json_output.status.success());
    let value: Value = serde_json::from_slice(&json_output.stdout).unwrap();
    assert_eq!(outline(&value), golden("transport-quarterly.json"));
    let text = run(&["bas-checklist", "--text"], &input);
    assert!(text.status.success());
    let text = String::from_utf8(text.stdout).unwrap();
    assert_eq!(text, checklist_text(&value));
    for line in [
        "BAS preparation checklist: period ending 2026-12-31, quarterly cycle, accruals basis, full\n",
        "Obligations: GST, payg withholding, payg instalments, fbt instalments, fuel tax credits, luxury car tax\n",
        ": DETERMINED 2027-03-02 (rule AS-Q-28; https://www.ato.gov.au/",
        "1. GST-LABELS-FULL (labels) [G1, G2, G3, G10, G11, 1A, 1B]: Full reporting",
        "   Source: https://www.ato.gov.au/businesses-and-organisations/preparing-lodging-and-paying/business-activity-statements-bas/goods-and-services-tax-gst/gst-reporting-methods, Simpler BAS; Full reporting method ($10 million or more) (page updated 15 April 2021; read 2026-11-30)\n",
        "  Source: https://www.ato.gov.au/law/view/document?docid=PAC/19530001/Sch1-388-52, Taxation Administration Act 1953, Schedule 1, section 388-52 (page updated not shown; read 2026-11-30)
",
        "\nNot covered\n- Figures: it takes, computes and checks no amount.\n",
    ] {
        assert!(text.contains(line), "{line}\n{text}");
    }
    assert!(text.ends_with("and contacts no service.\n"));
    let refused = run(
        &["bas-checklist", "--text"],
        br#"{"reporting_cycle":"annual"}"#,
    );
    assert_eq!(refused.status.code(), Some(2));
    assert!(refused.stdout.is_empty());
    assert!(
        String::from_utf8_lossy(&refused.stderr).contains("annual GST reporting is not covered")
    );
    let api_help = run(&["--api-help"], b"");
    assert!(String::from_utf8_lossy(&api_help.stdout).contains("bas-checklist"));
    let help = run(&["--help"], b"");
    assert!(String::from_utf8_lossy(&help.stdout).contains("no client name, ABN, TFN or figure"));
}

#[test]
fn text_shows_an_undetermined_date_and_the_missing_fact() {
    let text = checklist_text(&check(&with(json!({"facts":null}))));
    assert!(
        text.contains(": UNKNOWN not determined (rule BAS-SELF;"),
        "{text}"
    );
    assert!(text.contains("  needs: lodges_electronically: "), "{text}");
    assert!(text.contains("7. RECORDS (records): Keep a copy"), "{text}");
}

fn item<'a>(document: &'a Value, id: &str) -> &'a Value {
    document["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["id"] == id)
        .unwrap_or_else(|| panic!("{id}"))
}

fn item_text<'a>(document: &'a Value, id: &str) -> &'a str {
    item(document, id)["text"].as_str().unwrap()
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "cohesive source-alignment checklist verification test"
)]
fn labels_conditions_and_the_business_day_rule_follow_their_sources() {
    let document = check(&with(
        json!({"gst_reporting_method":"full","obligations":["payg_withholding",
        "payg_instalments","fbt_instalments","fuel_tax_credits"],"payg_instalment_method":"rate"}),
    ));
    let rule = &document["weekend_and_holiday_rule"];
    let urls: Vec<&str> = rule["sources"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["url"].as_str().unwrap())
        .collect();
    assert_eq!(
        urls[1..],
        [
            "https://www.ato.gov.au/law/view/document?docid=PAC/19530001/Sch1-388-52",
            "https://www.ato.gov.au/law/view/document?docid=PAC/19530001/8AAZMB",
            "https://www.ato.gov.au/law/view/document?docid=PAC/19970038/995-1"
        ]
    );
    assert_eq!(
        rule["sources"][3]["section"],
        "Income Tax Assessment Act 1997, section 995-1(1), 'business day'"
    );
    let text = rule["text"].as_str().unwrap();
    assert!(text.contains("a public holiday for the whole of any state, the Australian Capital Territory or the Northern Territory"));
    assert!(!text.contains("Acts Interpretation"));
    assert!(
        item_text(&document, "PAYGW-RECONCILE-W1")
            .ends_with("only the amount withheld goes at W4.")
    );
    let w5 = item(&document, "PAYGW-RECONCILE-W5");
    assert_eq!(w5["labels"], json!(["W2", "W3", "W4", "W5", "4"]));
    assert!(
        w5["text"]
            .as_str()
            .unwrap()
            .ends_with("then copy W5 to 4 in the summary.")
    );
    let check_text = item_text(&document, "GST-CHECK");
    assert!(
        check_text.contains("mark under G1 whether amounts are GST-exclusive or GST-inclusive")
    );
    assert!(check_text.ends_with("work out whether a payment is due or a refund is owed."));
    assert!(
        item_text(&document, "GST-FULL-METHOD")
            .ends_with("requires the Yes box (amounts include GST).")
    );
    let invoice = item(&document, "GST-TAX-INVOICE");
    assert_eq!(invoice["labels"], json!(["1B"]));
    assert_eq!(
        invoice["text"],
        "Claim at 1B a GST credit on a purchase of more than $82.50 (including GST) only if you hold a tax invoice for it when you lodge. Without one, the credit belongs to the first BAS lodged once you hold it, unless the Commissioner has determined that no tax invoice is needed."
    );
    assert!(
        invoice["text"]
            .as_str()
            .unwrap()
            .contains("more than $82.50 (including GST)")
    );
    assert_eq!(
        invoice["source"]["url"],
        "https://www.ato.gov.au/law/view/document?docid=PAC/19990055/29-10"
    );
    assert_eq!(
        invoice["source"]["section"],
        "A New Tax System (Goods and Services Tax) Act 1999, sections 29-10(3) and 29-80(1)"
    );
    let rate = item(&document, "PAYGI-RATE");
    assert_eq!(
        rate["labels"],
        json!(["T1", "T2", "T3", "T4", "T11", "5A", "5B"])
    );
    assert!(
        rate["text"]
            .as_str()
            .unwrap()
            .ends_with("which may be claimed at 5B.")
    );
    assert!(
        item_text(&document, "FBT-VARY")
            .contains("F3 the varied amount for the quarter (0 if nil or negative)")
    );
    assert!(
        item_text(&document, "FTC-LABELS")
            .ends_with("Enter 0 at 7D and 7C if there is nothing to report.")
    );
    assert!(item_text(&document, "LODGE-AND-PAY").ends_with("by the due date above."));
    assert!(document["not_covered"].as_array().unwrap().contains(&json!(
        "Deferred GST on imports: the amount pre-filled at 7A and its credit at 1B."
    )));
}
