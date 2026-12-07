// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Input raw-TFN and BSB leak refusal guard for free-text query tools.
//! Refuses queries containing suspected raw Australian TFNs or BSB numbers
//! without echoing the sensitive digits back in the error message.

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

static TFN_CANDIDATE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(?:tfn[\s:#-]*\d[\d\s-]{6,10}\d|\d{3}[\s-]\d{3}[\s-]\d{3}|\d{9})\b").unwrap()
});

static BSB_CANDIDATE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\bbsb[\s:#-]*\d{3}[\s-]?\d{3}\b").unwrap());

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
    if BSB_CANDIDATE.is_match(text) {
        return Err(format!(
            "{tool}: refused — query appears to contain a raw BSB number. Remove client bank details before querying."
        ));
    }
    for m in TFN_CANDIDATE.find_iter(text) {
        let raw = m.as_str();
        let explicit = raw.to_ascii_lowercase().starts_with("tfn");
        let digits: Vec<u32> = raw.chars().filter_map(|c| c.to_digit(10)).collect();
        if (explicit && (digits.len() == 8 || digits.len() == 9))
            || (digits.len() == 9 && tfn_checksum_passes(&digits))
        {
            return Err(format!(
                "{tool}: refused — query appears to contain a raw Australian Tax File Number (TFN). Remove TFNs before querying."
            ));
        }
    }
    Ok(())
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
    fn leak_guard_refuses_raw_tfn_and_bsb_without_echoing_digits() {
        // Construct synthetic test strings at runtime so no literal identifier
        // appears in tracked source files or git diffs.
        let synthetic_tfn = ["123", "456", "782"].join(" ");
        let err = check_query_arguments(
            "search_tax_legislation",
            &json!({"query": format!("client {synthetic_tfn} deduction")}),
        )
        .unwrap_err();
        assert!(err.contains("Tax File Number"));
        assert!(!err.contains(&synthetic_tfn));

        let explicit_digits = ["1234", "5678"].concat();
        let err_explicit = check_query_arguments(
            "search_ato_rulings",
            &json!({"query": format!("TFN: {explicit_digits}")}),
        )
        .unwrap_err();
        assert!(err_explicit.contains("Tax File Number"));
        assert!(!err_explicit.contains(&explicit_digits));

        let synthetic_bsb = ["062", "000"].join("-");
        let err_bsb = check_query_arguments(
            "search_accounting_library",
            &json!({"query": format!("refund to BSB {synthetic_bsb}")}),
        )
        .unwrap_err();
        assert!(err_bsb.contains("raw BSB"));
        assert!(!err_bsb.contains(&synthetic_bsb));
    }

    #[test]
    fn leak_guard_allows_ordinary_tax_queries_and_non_query_tools() {
        assert!(
            check_query_arguments(
                "search_tax_legislation",
                &json!({"query": "Division 7A s 109N 2026-27 benchmark rate"})
            )
            .is_ok()
        );
        // Non-query tools and non-object arguments are untouched.
        assert!(check_query_arguments("refuse_div7a", &json!({"x": "plain text"})).is_ok());
        assert!(check_query_arguments("search_tax_legislation", &json!(123)).is_ok());
        // 9-digit number failing mod-11 (not prefixed with TFN) is allowed.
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
