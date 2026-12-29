// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! ABN and ACN check digits and BECS field formats. None performs a lookup.
#[path = "business_identifiers.rs"]
mod business;
pub use business::{check_abn, check_acn};
use serde_json::{Value, json};

const BECS: &str = "https://auspaynet.com.au/sites/default/files/2026-10/BECS%20Procedures%20-%20Version%20E072%20-%20Effective%201%20October%202026%20-%20public_0.pdf";

pub fn check_bsb(value: &str) -> Value {
    let mut compact = value.replace(' ', "");
    if compact.as_bytes().get(3) == Some(&b'-') {
        compact.remove(3);
    }
    let valid = compact.len() == 6 && compact.bytes().all(|b| b.is_ascii_digit());
    let formatted = valid.then(|| format!("{}-{}", &compact[..3], &compact[3..]));
    let reason = if valid {
        "The 6 digits fit AusPayNet's published BSB format, written XXX-XXX as formatted shows. No institution or branch was looked up."
    } else {
        "A BSB is 6 ASCII digits, written XXX-XXX or without the hyphen, optionally separated by spaces."
    };
    let result = if valid { "FORMAT_VALID" } else { "MALFORMED" };
    json!({
        "ok":true, "identifier":"BSB", "result":result, "formatted":formatted,
        "reason":reason, "institution_established":false,
        "not_established":"A BSB in the published format shows only that it is 6 digits written XXX-XXX. It proves neither that its first 2 or 3 digits are an Institution Identifier AusPayNet issued, nor that the BSB exists, is open or accepts payments, nor anything about an account. AusPayNet's BSB Lookup (https://bsb.auspaynet.com.au) shows a BSB's institution and branch.",
        "source_url":BECS,
        "source_provision":"AusPayNet BECS Procedures version 072 (effective 1 October 2026), Annexure C.1 DE File User Item Specifications, Record Type 1, BSB Number in character positions 2 to 8: 'Must be numeric with a hyphen in character position 5'",
        "source_checked":"2026-11-15"
    })
}

pub fn check_account_number(value: &str) -> Value {
    let mut text = value.trim_matches(' ').to_owned();
    if text.len() > 9 {
        text.retain(|c| c != '-');
    }
    let valid = text.len() <= 9
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b' ' | b'-'))
        && text.bytes().any(|b| !matches!(b, b'0' | b' ' | b'-'));
    let formatted = valid.then_some(text);
    let reason = if valid {
        "The account number fits the account number field AusPayNet publishes, as formatted shows. No institution or account was looked up."
    } else {
        "An account number is up to 9 ASCII letters, digits, hyphens or spaces, its hyphens removed when it is longer, and not all zeros or blanks."
    };
    let result = if valid { "FORMAT_VALID" } else { "MALFORMED" };
    json!({
        "ok":true, "identifier":"account number", "result":result, "formatted":formatted,
        "reason":reason, "account_established":false,
        "not_established":"An account number in the published format shows only that it fits the 9 character account number field of AusPayNet's BECS Procedures. It proves neither that the account exists, is open or belongs to the payee, nor that it matches a BSB, nor that it carries the leading zeros its institution's numbering needs. Confirm bank details with the account holder by a separate, trusted channel.",
        "source_url":BECS,
        "source_provision":"AusPayNet BECS Procedures version 072 (effective 1 October 2026), Annexure C.1 DE File User Item Specifications, Record Type 1, Account Number to be Credited/Debited in character positions 9 to 17: 'Alpha (26 letters of the alphabet), numeric, hyphens & blanks only are valid. Must not contain all blanks or all zeros. ... Edit out hyphens where account number exceeds nine characters. Right justified. Blank filled.'",
        "source_checked":"2026-11-16"
    })
}
