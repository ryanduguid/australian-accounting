// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Preserve the published guidance, including historical version references,
//! and classify prompts with `[READ-ONLY]` or `[PREPARE FOR APPROVAL]` tags.
use serde_json::{Map, Value, json};

pub const READ_ONLY_TAG: &str = "[READ-ONLY]";
pub const PREPARE_FOR_APPROVAL_TAG: &str = "[PREPARE FOR APPROVAL]";

/// Returns the safety classification tag for a known prompt.
pub fn safety_tag(name: &str) -> Option<&'static str> {
    match name {
        "compare_ato_benchmarks"
        | "review_payday_super_contribution"
        | "review_div7a_loan_terms" => Some(READ_ONLY_TAG),
        "prepare_bas_workpaper_for_approval" | "prepare_div7a_repayment_schedule_for_approval" => {
            Some(PREPARE_FOR_APPROVAL_TAG)
        }
        _ => None,
    }
}

pub fn get(name: &str, arguments: Option<&Map<String, Value>>) -> Result<Value, String> {
    if let Some(prompt) = approval_prompt(name, arguments)? {
        return Ok(prompt);
    }
    let key = match name {
        "compare_ato_benchmarks" => "industry",
        "review_payday_super_contribution" => "as_at",
        "review_div7a_loan_terms" => "year_of_income",
        _ => return Err(format!("Unknown prompt: {name}")),
    };
    if arguments.is_some_and(|a| {
        a.keys().any(|k| k != key) || a.get(key).is_some_and(|v| !v.is_null() && !v.is_string())
    }) {
        return Err(format!("Error rendering prompt {name}"));
    }
    let argument = arguments
        .and_then(|a| a.get(key))
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty());
    let templates = &crate::contracts::CATALOGUE["prompt_templates"][name];
    let mut result = templates[if argument.is_some() {
        "with_argument"
    } else {
        "default"
    }]
    .clone();
    result["resultType"] = json!("complete");
    if let Some(argument) = argument {
        let text = result["messages"][0]["content"]["text"]
            .as_str()
            .unwrap()
            .replace("synthetic example", argument);
        result["messages"][0]["content"]["text"] = json!(text);
    }
    Ok(result)
}

fn approval_prompt(
    name: &str,
    arguments: Option<&Map<String, Value>>,
) -> Result<Option<Value>, String> {
    let (key, default_subject, body) = match name {
        "prepare_bas_workpaper_for_approval" => (
            "period",
            "the 2026-27 quarterly BAS period",
            "Draft a BAS reconciliation workpaper for practitioner sign-off. Do not lodge, submit or post journals.",
        ),
        "prepare_div7a_repayment_schedule_for_approval" => (
            "year_of_income",
            "2026-27",
            "Draft a Division 7A minimum yearly repayment schedule for practitioner approval. Do not execute transfers or journals.",
        ),
        _ => return Ok(None),
    };
    if arguments.is_some_and(|a| {
        a.keys().any(|k| k != key) || a.get(key).is_some_and(|v| !v.is_null() && !v.is_string())
    }) {
        return Err(format!("Error rendering prompt {name}"));
    }
    let subject = arguments
        .and_then(|a| a.get(key))
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .unwrap_or(default_subject);
    Ok(Some(json!({
        "resultType": "complete",
        "description": format!("{PREPARE_FOR_APPROVAL_TAG} {body}"),
        "messages": [{
            "role": "user",
            "content": {
                "type": "text",
                "text": format!("{PREPARE_FOR_APPROVAL_TAG} Target: {subject}. {body}")
            }
        }]
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prompts_carry_explicit_read_only_and_prepare_for_approval_safety_tags() {
        assert_eq!(safety_tag("compare_ato_benchmarks"), Some(READ_ONLY_TAG));
        assert_eq!(
            safety_tag("review_payday_super_contribution"),
            Some(READ_ONLY_TAG)
        );
        assert_eq!(safety_tag("review_div7a_loan_terms"), Some(READ_ONLY_TAG));
        assert_eq!(
            safety_tag("prepare_bas_workpaper_for_approval"),
            Some(PREPARE_FOR_APPROVAL_TAG)
        );
        assert_eq!(
            safety_tag("prepare_div7a_repayment_schedule_for_approval"),
            Some(PREPARE_FOR_APPROVAL_TAG)
        );
        assert_eq!(safety_tag("unknown_prompt"), None);

        let bas = get("prepare_bas_workpaper_for_approval", None).unwrap();
        assert!(
            bas["messages"][0]["content"]["text"]
                .as_str()
                .unwrap()
                .starts_with(PREPARE_FOR_APPROVAL_TAG)
        );

        let args = json!({"year_of_income": "2026-27"});
        let div7a = get(
            "prepare_div7a_repayment_schedule_for_approval",
            args.as_object(),
        )
        .unwrap();
        assert!(
            div7a["messages"][0]["content"]["text"]
                .as_str()
                .unwrap()
                .contains("2026-27")
        );

        let bad = json!({"unexpected": "x"});
        assert!(get("prepare_bas_workpaper_for_approval", bad.as_object()).is_err());
    }
}
