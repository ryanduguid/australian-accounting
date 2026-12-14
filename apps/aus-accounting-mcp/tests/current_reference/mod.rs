// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use super::{Temp, run};
use serde_json::{Value, json};
use std::{fs, process::Output};

const REFERENCE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/evaluation/questions.xml");
// SHA-256 of the exact 44-question Python reference, including its line endings.
const DIGEST: &str = "92f7590d5791e7cd480d92f9dbc7edb1daf433c4b14905decc2757e5c2f29ad8";

fn reference_data() -> (Vec<String>, Value, Value) {
    let xml = roxmltree::Document::parse(include_str!("../../evaluation/questions.xml")).unwrap();
    let mut questions = Vec::new();
    let mut selection = json!({});
    let mut answers = json!({});
    for pair in xml
        .root_element()
        .children()
        .filter(|n| n.has_tag_name("qa_pair"))
    {
        let id = pair.attribute("id").unwrap();
        let text = |name: &str| {
            pair.children()
                .find(|n| n.has_tag_name(name))
                .unwrap()
                .text()
                .unwrap()
        };
        let question = text("question")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        questions.push(format!("{id}: {question}"));
        let tools: Vec<_> = pair
            .descendants()
            .filter(|n| n.has_tag_name("tool"))
            .map(|n| n.text().unwrap())
            .collect();
        selection[id] = json!(tools);
        let calls: Value = serde_json::from_str(text("calls")).unwrap();
        answers[id] = json!({"calls":calls, "answer":text("answer")});
    }
    assert_eq!(questions.len(), 44);
    (questions, selection, answers)
}

#[test]
fn current_reference_keeps_questions_separate_from_the_answer_key() {
    let (questions, selection, _) = reference_data();
    let output = run(&["--reference", REFERENCE, "questions"]);
    assert!(output.status.success() && output.stderr.is_empty());
    let body = String::from_utf8(output.stdout).unwrap();
    assert_eq!(body, questions.join("\n") + "\n");
    for names in selection.as_object().unwrap().values() {
        for name in names.as_array().unwrap() {
            assert!(!body.contains(name.as_str().unwrap()));
        }
    }
}

fn score(value: &Value, digest: &str) -> Output {
    let temp = Temp::new();
    let record = temp.0.join("record.json");
    fs::write(&record, value.to_string()).unwrap();
    run(&[
        "--reference",
        REFERENCE,
        "score",
        record.to_str().unwrap(),
        "--reference-sha256",
        digest,
    ])
}

fn report(value: &Value, selected: u8, verified: u8) -> String {
    let output = score(value, DIGEST);
    assert!(output.status.success(), "{:?}", output.stderr);
    let result = String::from_utf8(output.stdout).unwrap();
    assert!(result.ends_with(&format!(
        "\nreference_sha256 {DIGEST}\n{selected} of 44 questions selected exactly the published tools.\n\
         {verified} of 44 recorded calls and answers match the reference.\n"
    )), "{result}");
    result
}

fn explains(result: &str, id: &str, reason: &str) {
    assert!(
        result
            .lines()
            .any(|line| { line.split_whitespace().next() == Some(id) && line.contains(reason) }),
        "{id}: {reason}"
    );
}

#[test]
fn scoring_distinguishes_tool_selection_from_verified_answers() {
    let (_, selection, answers) = reference_data();
    report(&selection, 44, 0);
    report(&answers, 44, 44);
    let mut extra = selection["unsupported-scope"].clone();
    extra
        .as_array_mut()
        .unwrap()
        .push(json!("review_div7a_loan"));
    let wrong = report(
        &json!({"catalogue-pages":["get_ato_benchmarks"],"unsupported-scope":extra}),
        0,
        0,
    );
    explains(
        &wrong,
        "catalogue-pages",
        "missed list_ato_benchmark_industries",
    );
    explains(&wrong, "unsupported-scope", "also called review_div7a_loan");
    explains(&wrong, "unknown-rate", "NOT ANSWERED");
}

#[test]
fn scoring_rejects_a_different_reference_digest() {
    let (_, _, answers) = reference_data();
    let one = json!({"unknown-rate":answers["unknown-rate"]});
    report(&one, 1, 1);
    let rejected = score(&one, &"0".repeat(64));
    assert_eq!(rejected.status.code(), Some(2));
    assert!(rejected.stdout.is_empty());
    assert!(
        String::from_utf8(rejected.stderr)
            .unwrap()
            .contains("reference digest differs")
    );
}

#[test]
fn scoring_detects_an_edited_answer_or_call() {
    let (_, _, answers) = reference_data();
    let one = json!({"unknown-rate":answers["unknown-rate"]});
    for change in ["answer", "argument", "repetition", "order", "invented zero"] {
        let mut value = one.clone();
        let calls = value["unknown-rate"]["calls"].as_array_mut().unwrap();
        match change {
            "answer" => value["unknown-rate"]["answer"] = json!("0.0837"),
            "argument" => calls[0]["arguments"]["year_of_income"] = json!("2025-26"),
            "repetition" => calls.push(calls[0].clone()),
            "order" => calls.reverse(),
            "invented zero" => {
                value = json!({"missing-income":answers["missing-income"]});
                let args = &mut value["missing-income"]["calls"][1]["arguments"];
                assert!(args.get("other_income").is_none());
                args["other_income"] = json!("0.00");
            }
            _ => unreachable!(),
        }
        let id = if change == "invented zero" {
            "missing-income"
        } else {
            "unknown-rate"
        };
        explains(
            &report(&value, 1, 0),
            id,
            if change == "answer" {
                "answer differs"
            } else {
                "calls differ"
            },
        );
    }
}
