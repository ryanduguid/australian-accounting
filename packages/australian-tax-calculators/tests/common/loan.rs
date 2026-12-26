// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

/// A loan wholly used to produce income, changed by `overrides`.
fn loan(overrides: Value) -> Value {
    let mut loan = json!({
        "borrowing_expenses": "1600.00", "loan_start": "2020-07-03",
        "loan_term_end": "2045-07-02", "repaid_on": null, "income_use": "1",
        "section_26_50_applies": false,
    });
    for (k, v) in overrides.as_object().unwrap() {
        loan[k] = v.clone();
    }
    loan
}
