// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

fn log_book(changes: Value) -> Value {
    with(
        json!({
            "method": "car_log_book", "reimbursed": false, "allowance_received": false,
            "owned_or_leased": true, "business_kilometres": "69", "total_kilometres": "100",
            "car_expenses": "17275.33", "log_book_year": "2025-26", "log_book_weeks": 12,
            "log_book_representative": true,
            "year": "2025-26", "scope_confirmed": true,
        }),
        changes,
    )
}
