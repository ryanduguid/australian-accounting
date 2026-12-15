// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Use the same recorded destinations as the Python package.
use serde_json::{Value, json};
use std::sync::LazyLock;

pub(super) static LABELS: LazyLock<Vec<Value>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../aus_accounting_mcp/return_labels.json"))
        .expect("bundled individual return destinations")
});

pub(super) fn lookup(input: &Value) -> Value {
    let destination = LABELS
        .iter()
        .find(|entry| {
            ["year", "channel", "item"]
                .iter()
                .all(|key| entry[*key] == input[*key])
        })
        .map(|entry| &entry["destination"]);
    let (status, note) = if destination.is_some() {
        (
            "FOUND",
            "Confirm the destination against the cited instructions. Check substantiation, eligibility and any pre-filled amount separately.",
        )
    } else {
        (
            "UNVERIFIED",
            "Leave the destination open until the ATO instructions establish it for this year, channel and item.",
        )
    };
    json!({
        "year":input["year"], "channel":input["channel"], "item":input["item"],
        "status":status, "destination":destination, "review_note":note
    })
}
