// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Canonical rate-record identifier extraction shared between `build.rs` and tests.

pub(crate) fn is_slug(value: &str) -> bool {
    !value.is_empty()
        && value
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && !value.starts_with('-')
        && !value.ends_with('-')
        && !value.contains("--")
}

pub(crate) fn extract_id(text: &str) -> Result<String, String> {
    let parsed: serde_json::Value =
        serde_json::from_str(text).map_err(|e| format!("invalid JSON: {e}"))?;
    let id = parsed
        .as_object()
        .and_then(|obj| obj.get("id"))
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| "missing string canonical rate record id".to_owned())?;
    if !is_slug(id) {
        return Err(format!("invalid canonical rate record id {id:?}"));
    }
    Ok(id.to_owned())
}
