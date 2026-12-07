// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Input raw-TFN and BSB leak refusal guard for free-text query tools.
//! Refuses queries containing suspected raw Australian TFNs or BSB numbers
//! without echoing the sensitive digits back in the error message, whilst
//! permitting statutory citations such as `s 295-550` or `section 118-110`.

use regex::Regex;
use serde_json::Value;
use std::sync::LazyLock;

const FREE_TEXT_QUERY_TOOLS: [&str; 5] = [
    "search_accounting_library",
    "search_tax_legislation",
    "define_tax_term",
    "search_tax_rates",
    "search_ato_rulings",
];

const TFN_WEIGHTS: [u32; 9] = [1, 4, 3, 7, 5, 8, 6, 9, 10];

const STATUTORY_PREFIXES: [&str; 17] = [
    "s",
    "s.",
    "sec",
    "sec.",
    "section",
    "sections",
    "subdiv",
    "subdivision",
    "div",
    "division",
    "item",
    "para",
    "paragraph",
    "itaa",
    "taa",
    "sgaa",
    "fbtaa",
];

static TFN_LABELLED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:\b|_)(?:tfns?|tax[ _-]?file[ _-]?(?:number|no\.?))(?:\b|_)[^0-9\n]{0,20}\d[\d\s-]{6,10}\d\b")
        .unwrap()
});

static TFN_UNLABELLED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b\d[\d\s-]{7,11}\d\b").unwrap());

static BSB_LABELLED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:\b|_)bsb(?:\b|_)[^0-9\n]{0,20}\d{3}[\s-]?\d{3}\b").unwrap()
});

static BSB_UNLABELLED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b\d{3}-\d{3}\b").unwrap());

/// Checks free-text query arguments for suspected raw TFN or BSB leaks.
pub fn check_query_arguments(tool: &str, arguments: &Value) -> Result<(), String> {
    if !FREE_TEXT_QUERY_TOOLS.contains(&tool) {
        return Ok(());
    }
    let Some(obj) = arguments.as_object() else {
        return Ok(());
    };
    for value in obj.values() {
        if let Some(text) = value.as_str() {
            check_text(tool, text)?;
        }
    }
    Ok(())
}

fn check_text(tool: &str, text: &str) -> Result<(), String> {
    if BSB_LABELLED.is_match(text) || has_unlabelled_bsb(text) {
        return Err(format!(
            "{tool}: refused — query appears to contain a raw BSB number. Remove client bank details before querying."
        ));
    }
    for m in TFN_LABELLED.find_iter(text) {
        let digits: Vec<u32> = m.as_str().chars().filter_map(|c| c.to_digit(10)).collect();
        if digits.len() == 8 || digits.len() == 9 {
            return Err(tfn_error(tool));
        }
    }
    for m in TFN_UNLABELLED.find_iter(text) {
        let digits: Vec<u32> = m.as_str().chars().filter_map(|c| c.to_digit(10)).collect();
        if digits.len() == 9 && tfn_checksum_passes(&digits) {
            return Err(tfn_error(tool));
        }
    }
    Ok(())
}

fn tfn_error(tool: &str) -> String {
    format!(
        "{tool}: refused — query appears to contain a raw Australian Tax File Number (TFN). Remove TFNs before querying."
    )
}

fn has_unlabelled_bsb(text: &str) -> bool {
    for m in BSB_UNLABELLED.find_iter(text) {
        let prefix = text[..m.start()].trim_end();
        let prev_word = prefix
            .split_whitespace()
            .next_back()
            .unwrap_or_default()
            .to_ascii_lowercase();
        if !STATUTORY_PREFIXES.contains(&prev_word.as_str()) {
            return true;
        }
    }
    false
}

fn tfn_checksum_passes(digits: &[u32]) -> bool {
    let total: u32 = digits.iter().zip(TFN_WEIGHTS).map(|(d, w)| d * w).sum();
    total > 0 && total.is_multiple_of(11)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn leak_guard_refuses_labelled_and_unlabelled_tfn_and_bsb() {
        let spaced = ["123", "456", "782"].join(" ");
        let grouped = ["1234", "56782"].join(" ");
        let eight = ["1234", "5678"].concat();
        for (tool, q, secret) in [
            (
                "search_tax_legislation",
                format!("client {spaced} deduction"),
                &spaced,
            ),
            (
                "search_tax_legislation",
                format!("ref {grouped} check"),
                &grouped,
            ),
            ("search_ato_rulings", format!("client_tfn: {eight}"), &eight),
            (
                "search_ato_rulings",
                format!("tax file number {eight}"),
                &eight,
            ),
        ] {
            let err = check_query_arguments(tool, &json!({"query": q})).unwrap_err();
            assert!(err.contains("Tax File Number"), "{q}");
            assert!(!err.contains(secret), "{q}");
        }

        let bsb = ["062", "000"].join("-");
        let bsb2 = ["082", "001"].join("-");
        for (q, secret) in [
            (format!("refund to BSB {bsb}"), &bsb),
            (format!("client_bsb = {bsb}"), &bsb),
            (format!("BSB is {bsb}"), &bsb),
            (bsb.clone(), &bsb),
            (format!("transfer to {bsb2}"), &bsb2),
        ] {
            let err = check_query_arguments("search_accounting_library", &json!({"query": q}))
                .unwrap_err();
            assert!(err.contains("raw BSB"), "{q}");
            assert!(!err.contains(secret), "{q}");
        }
    }

    #[test]
    fn leak_guard_allows_statutory_citations_ordinary_queries_and_non_query_tools() {
        for ok_query in [
            "Division 7A s 109N 2026-27 benchmark rate",
            "s 295-550 ITAA 1997",
            "section 118-110 main residence",
            "Subdivision 328-110 small business",
            "TFN reference 12345678901",
        ] {
            assert!(
                check_query_arguments("search_tax_legislation", &json!({"query": ok_query}))
                    .is_ok(),
                "{ok_query}"
            );
        }
        assert!(check_query_arguments("refuse_div7a", &json!({"x": "plain text"})).is_ok());
        assert!(check_query_arguments("search_tax_legislation", &json!(123)).is_ok());
        let non_tfn = ["12345", "6789"].concat();
        assert!(
            check_query_arguments(
                "define_tax_term",
                &json!({"term": format!("reference {non_tfn}")})
            )
            .is_ok()
        );
    }
}
