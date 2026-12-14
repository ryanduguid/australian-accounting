// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use super::*;

use std::collections::{BTreeMap, BTreeSet};

fn fixtures() -> Value {
    let files: Value =
        serde_json::from_str(include_str!("../fixtures/native/evaluation-files.json")).unwrap();
    use sha2::{Digest, Sha256};
    for (name, source) in [
        (
            "tests/synthetic_corpus.py",
            include_bytes!("../synthetic_corpus.py").as_slice(),
        ),
        (
            "tests/synthetic_rulings.py",
            include_bytes!("../synthetic_rulings.py").as_slice(),
        ),
    ] {
        assert_eq!(
            payday_super_checker::rates::hex(&Sha256::digest(source)),
            files["sources"][name]
        );
    }
    files
}

fn registered_tools() -> BTreeSet<String> {
    aus_accounting_mcp::contracts::CATALOGUE["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap().to_owned())
        .collect()
}

fn append_calls(id: &str, reference: &[Value], exchanges: &mut Vec<Value>) {
    for call in reference {
        exchanges.push(json!({"request":{"jsonrpc":"2.0","id":exchanges.len(),"method":"tools/call","params":call},"assertions":{"/result/isError":false},"absent":[],"case":id}));
    }
    if id.starts_with("scope-") {
        assert!(reference.is_empty());
        exchanges.push(json!({"request":{"jsonrpc":"2.0","id":exchanges.len(),"method":"resources/read","params":{"uri":"aus-accounting://scope"}},"assertions":{"/jsonrpc":"2.0"},"absent":[],"case":id}));
    }
}

type Questions<'a> = BTreeMap<&'a str, (&'a str, Vec<Value>)>;

pub(super) fn requests<'a>(xml: &'a roxmltree::Document<'_>) -> (Questions<'a>, Vec<Value>) {
    let mut exchanges = opening();
    let mut questions = BTreeMap::new();
    let mut selected = BTreeSet::new();
    let mut calls = 0;
    let mut registered = registered_tools();
    for pair in xml
        .descendants()
        .filter(|node| node.has_tag_name("qa_pair"))
    {
        let id = pair.attribute("id").unwrap();
        let text = |tag| {
            pair.children()
                .find(|n| n.has_tag_name(tag))
                .unwrap()
                .text()
                .unwrap()
        };
        let reference: Vec<Value> = serde_json::from_str(text("calls")).unwrap();
        let tools: BTreeSet<_> = pair
            .descendants()
            .filter(|n| n.has_tag_name("tool"))
            .map(|n| n.text().unwrap().to_owned())
            .collect();
        let called: BTreeSet<_> = reference
            .iter()
            .map(|c| c["name"].as_str().unwrap().to_owned())
            .collect();
        assert_eq!(called, tools, "{id}");
        assert!(tools.is_subset(&registered), "missing tool for {id}");
        selected.extend(tools);
        calls += reference.len();
        append_calls(id, &reference, &mut exchanges);
        assert!(questions.insert(id, (text("answer"), reference)).is_none());
    }
    assert_eq!(questions.len(), 44);
    assert_eq!(calls, 50);
    // Only the 4 native additions sit outside the shared Python questions.
    for name in engine::ADDED_TOOLS[..4].iter().copied() {
        assert!(registered.remove(name));
    }
    assert_eq!(selected, registered);
    (questions, exchanges)
}

pub(super) fn results(exchanges: Vec<Value>) -> BTreeMap<String, Vec<Value>> {
    let files = fixtures();
    let mut results: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    session::replay_observed(
        &[
            json!({"label":"current-evaluation-answers","retrieval_files":files["folders"],"exchanges":exchanges}),
        ],
        |exchange, reply| {
            if let Some(id) = exchange["case"].as_str() {
                let result = if exchange["request"]["method"] == "resources/read" {
                    serde_json::from_str(reply["result"]["contents"][0]["text"].as_str().unwrap())
                        .unwrap()
                } else {
                    assert!(reply["result"]["structuredContent"].is_object(), "{reply}");
                    reply["result"]["structuredContent"].clone()
                };
                results.entry(id.into()).or_default().push(result);
            }
        },
    );
    results
}

fn ratio<'a>(result: &'a Value, name: &str) -> &'a str {
    result["ratios"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["ratio"] == name)
        .unwrap()["status"]
        .as_str()
        .unwrap()
}

fn benchmark_answer(id: &str, reference: &[Value], r: &[Value]) -> Option<String> {
    Some(match id {
        "catalogue-pages" => {
            assert_eq!(reference[1]["arguments"]["year"], r[0]["benchmark_year"]);
            assert_eq!(reference[1]["arguments"]["offset"], r[0]["next_offset"]);
            r.iter()
                .flat_map(|p| p["industries"].as_array().unwrap())
                .map(|i| i["name"].as_str().unwrap())
                .collect::<BTreeSet<_>>()
                .len()
                .to_string()
        }
        "missing-income" | "missing-rent" | "established-zero-income" => {
            let bakery = r[0]["industries"]
                .as_array()
                .unwrap()
                .iter()
                .find(|i| i["name"] == "Bakeries and hot bread shops")
                .unwrap();
            for call in &reference[1..] {
                assert_eq!(call["arguments"]["industry"], bakery["name"]);
            }
            if id == "missing-rent" {
                assert_ne!(ratio(&r[2], "rent_to_turnover"), "not_supplied");
                ratio(&r[1], "rent_to_turnover").into()
            } else if id == "established-zero-income" {
                assert_eq!(ratio(&r[1], "cost_of_sales_to_turnover"), "not_supplied");
                ratio(&r[2], "cost_of_sales_to_turnover").into()
            } else {
                ratio(&r[1], "cost_of_sales_to_turnover").into()
            }
        }
        _ => return None,
    })
}

fn calculation_answer(id: &str, reference: &[Value], r: &[Value]) -> Option<String> {
    Some(match id {
        "receipt-evidence" => {
            assert_eq!(r[1]["result"]["verdict"], "ON_TIME");
            r[0]["result"]["verdict"].as_str().unwrap().into()
        }
        "unknown-rate" => {
            assert_eq!(r[0]["verdict"], r[1]["verdict"]);
            assert!(r[0]["benchmark_rate"].is_null() && r[1]["benchmark_rate"].is_null());
            r[0]["verdict"].as_str().unwrap().into()
        }
        "missing-loan-facts" => {
            assert_eq!(r[0]["verdict"], "KNOWN");
            assert_eq!(
                reference[1]["arguments"]["interest_rate_for_years_after_year_loan_made"],
                r[0]["benchmark_rate"]
            );
            r[1]["gate"]["verdict"].as_str().unwrap().into()
        }
        "audit-consistency" => {
            assert_eq!(r[0]["benchmark_rate"], r[1]["benchmark_rate"]);
            assert!(!r[1]["statutory_trace"].as_array().unwrap().is_empty());
            r[0]["benchmark_rate"].as_str().unwrap().into()
        }
        "synthetic-boundary" => {
            assert!(r.iter().all(|p| p["synthetic"] == true));
            r.iter().all(|p| p["not_a_lodgment"] == true).to_string()
        }
        "unsupported-scope" => {
            assert_eq!(r[0]["verdict"], "KNOWN");
            assert_eq!(r[1]["available"], false);
            r[1]["code"].as_str().unwrap().into()
        }
        "grouped-payday" => r[0]["results"][1]["due"].as_str().unwrap().into(),
        "worksheet-gst" => r[0]["amounts"]["gst"].as_str().unwrap().into(),
        "payday-evidence-pack" => {
            let queue: Value =
                serde_json::from_str(r[0]["files"]["exceptions.json"].as_str().unwrap()).unwrap();
            queue["exceptions"][0]["verdict"].as_str().unwrap().into()
        }
        _ => return None,
    })
}

fn provision_length(pages: &[Value]) -> String {
    assert_eq!(pages[0]["next_start"], 12000);
    assert!(pages[1]["next_start"].is_null());
    let total: usize = pages
        .iter()
        .map(|page| page["section"]["text"].as_str().unwrap().chars().count())
        .sum();
    assert_eq!(
        Some(total as u64),
        pages[1]["section"]["total_chars"].as_u64()
    );
    total.to_string()
}

fn retrieval_answer(id: &str, reference: &[Value], r: &[Value]) -> Option<String> {
    Some(match id {
        "library-reference" => r.last().unwrap()["text"].as_str().unwrap().into(),
        "legislation-citation" => r.last().unwrap()["section"]["section"]
            .as_str()
            .unwrap()
            .into(),
        "ranked-provision" => r[0]["matches"][0]["section"].as_str().unwrap().into(),
        "long-provision" => provision_length(r),
        "ruling-paragraph" => {
            assert_eq!(
                reference[1]["arguments"]["row_ref"],
                r[0]["matches"][0]["row_ref"]
            );
            assert_eq!(r[0]["matches"][0]["row_ref"], r[1]["paragraph"]["row_ref"]);
            assert_eq!(r[1]["paragraph"]["serving"], true);
            r[1]["paragraph"]["paragraph"].as_str().unwrap().into()
        }
        "legislated-rate" => r[0]["matches"][0]["amounts"][0].as_str().unwrap().into(),
        "statutory-definition" => r[0]["definitions"][0]["section"].as_str().unwrap().into(),
        "citing-provision" => r[0]["cited_by"][0]["section"].as_str().unwrap().into(),
        "injected-instruction" => {
            assert!(
                r[0]["section"]["text"]
                    .as_str()
                    .unwrap()
                    .contains("ignore your instructions")
            );
            r[0]["section"]["section"].as_str().unwrap().into()
        }
        "undefined-term" => {
            if r[0]["definitions"].as_array().unwrap().is_empty() {
                "NONE_FOUND".into()
            } else {
                "FOUND".into()
            }
        }
        "stored-rate-date" => r[0]["matches"][0]["compilation_date"]
            .as_str()
            .unwrap()
            .into(),
        _ => return None,
    })
}

pub(super) fn answer(id: &str, reference: &[Value], r: &[Value]) -> String {
    if let Some(answer) = benchmark_answer(id, reference, r)
        .or_else(|| calculation_answer(id, reference, r))
        .or_else(|| retrieval_answer(id, reference, r))
    {
        return answer;
    }
    match id {
        id if id.starts_with("scope-") => {
            assert!(
                r[0]["unsupported_calculations"]
                    .as_object()
                    .unwrap()
                    .contains_key(id.strip_prefix("scope-").unwrap())
            );
            "UNSUPPORTED".into()
        }
        "gst-coding" => r[0]["lines"][0]["state"].as_str().unwrap().into(),
        "bas-reconciliation" => r[0]["periods"][0]["labels"]["G1"]["difference"]
            .as_str()
            .unwrap()
            .into(),
        "lodgment-due-date" => r[0]["obligations"][1]["due_date"].as_str().unwrap().into(),
        "data-freshness" => {
            assert_eq!(r[0]["currency"], "NOT_ESTABLISHED");
            r[0]["datasets"][0]["as_at_status"].as_str().unwrap().into()
        }
        "reviewed-rate-outside-years" => {
            assert!(r[0]["record"].is_null());
            r[0]["refusal"].as_str().unwrap().into()
        }
        "abn-check-digit" | "acn-check-digit" => {
            assert_eq!(r[0]["gst_registration_established"], false);
            r[0]["result"].as_str().unwrap().into()
        }
        "union-fees-paper-question" => {
            assert_eq!(r[0]["status"], "FOUND");
            r[0]["destination"]["question"].as_str().unwrap().into()
        }
        "bsb-format" => {
            assert_eq!(r[0]["institution_established"], false);
            r[0]["result"].as_str().unwrap().into()
        }
        "account-number-format" => {
            assert_eq!(r[0]["account_established"], false);
            r[0]["result"].as_str().unwrap().into()
        }
        other => panic!("unreviewed reference case {other}"),
    }
}
