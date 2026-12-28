// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Embed the bundled reviewed rate records, the same files the Python server reads,
//! keyed by each record's canonical JSON `id` rather than its filename.
#[path = "src/rate_records_build.rs"]
mod rate_records_build;

fn main() {
    rate_records_build::embed(std::path::Path::new("aus_accounting_mcp/rate_records"));
}
