// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Refusals of the public tools that no other test pins.
use aus_accounting_mcp::handler::AccountingServer;
use serde_json::json;

#[test]
fn a_depreciation_ratio_that_is_not_a_decimal_is_refused_with_the_decimal_error() {
    for (field, bad) in [("effective_life", "abc"), ("taxable_use", "5e")] {
        let mut facts = json!({"kind":"depreciation","scope_confirmed":true,"year":"2025-26","cost":"10000.00","effective_life":"5","days":365,"taxable_use":"0.375","method":"prime_cost"});
        facts[field] = json!(bad);
        let reply = AccountingServer.call("calculate_tax_worksheet", &json!({ "facts": facts }));
        assert_eq!(reply["isError"], true, "{field}");
        assert_eq!(
            reply["content"][0]["text"],
            "Error executing tool calculate_tax_worksheet: [<class 'decimal.ConversionSyntax'>]",
            "{field}"
        );
    }
}
