// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Synchronise canonical `gic-annual-rate-*.json` records into
//! `packages/payday-super-checker/data/gic_rates.json` and
//! `packages/australian-tax-calculators/src/engine/ato_interest_penalties/rates.rs`.

use std::collections::BTreeMap;
use std::ops::Range;
use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;
use serde_json::{Map, Value};

use crate::date;
use crate::sync_rates::{PAYDAY_GIC_SRC, read_file_bytes, write_file_bytes};

const RATES_RS_PATH: &str =
    "packages/australian-tax-calculators/src/engine/ato_interest_penalties/rates.rs";
const GIC_PREFIX: &str = "gic-annual-rate-";
const SIC_SPREAD_BPS: u32 = 400;
const MIN_GIC_BPS: u32 = SIC_SPREAD_BPS + 1;
const MAX_GIC_BPS: u32 = 5000;

static TABLE_END_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?m)^pub\(in crate::engine\) const TABLE_END: &str = "([^"]+)";$"#)
        .expect("valid TABLE_END regex")
});
static ROW_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"^    \("(\d{4}-\d{2}-\d{2})",\s*(\d+)\),$"#).expect("valid row regex")
});

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct GicRecord {
    pub(crate) from: String,
    pub(crate) to: String,
    pub(crate) bps: u32,
    pub(crate) source: String,
    pub(crate) verify_at: String,
    pub(crate) seen: String,
}

impl GicRecord {
    pub(crate) fn annual_pct(&self) -> String {
        format!("{}.{:02}", self.bps / 100, self.bps % 100)
    }

    pub(crate) fn sic_bps(&self) -> u32 {
        self.bps - SIC_SPREAD_BPS
    }
}

struct RateArray {
    declared_len: usize,
    len_span: Range<usize>,
    body_span: Range<usize>,
    rows: Vec<(String, u32, String)>,
}

fn non_empty_str<'a>(obj: &'a Map<String, Value>, key: &str) -> Option<&'a str> {
    obj.get(key)
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
}

fn skip_json_string(bytes: &[u8], start: usize) -> usize {
    let mut i = start + 1;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 2,
            b'"' => return i + 1,
            _ => i += 1,
        }
    }
    bytes.len()
}

fn raw_top_level_number(text: &str, target: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let (mut i, mut depth) = (0usize, 0usize);
    while i < bytes.len() {
        match bytes[i] {
            b'{' | b'[' => {
                depth += 1;
                i += 1;
            }
            b'}' | b']' => {
                depth = depth.saturating_sub(1);
                i += 1;
            }
            b'"' => {
                let end = skip_json_string(bytes, i);
                let key = &text[i + 1..end - 1];
                i = end;
                if depth == 1 && key == target {
                    while bytes.get(i).is_some_and(u8::is_ascii_whitespace) {
                        i += 1;
                    }
                    if bytes.get(i) != Some(&b':') {
                        continue;
                    }
                    i += 1;
                    while bytes.get(i).is_some_and(u8::is_ascii_whitespace) {
                        i += 1;
                    }
                    let start = i;
                    while bytes.get(i).is_some_and(|b| {
                        !matches!(b, b',' | b'}' | b']' | b' ' | b'\t' | b'\r' | b'\n')
                    }) {
                        i += 1;
                    }
                    return Some(text[start..i].to_owned());
                }
            }
            _ => i += 1,
        }
    }
    None
}

pub(crate) fn parse_bps(token: &str, name: &str) -> Result<u32, String> {
    let (whole, frac) = match token.split_once('.') {
        Some((w, f)) if !f.is_empty() => (w, f),
        Some(_) => return Err(format!("{name}: invalid GIC value {token:?}")),
        None => (token, ""),
    };
    if whole.is_empty()
        || !whole.bytes().all(|b| b.is_ascii_digit())
        || !frac.bytes().all(|b| b.is_ascii_digit())
    {
        return Err(format!("{name}: invalid GIC value {token:?}"));
    }
    let frac_bps = match frac.as_bytes() {
        [] => 0,
        [d] => u32::from(d - b'0') * 10,
        [d1, d2] => u32::from(d1 - b'0') * 10 + u32::from(d2 - b'0'),
        _ => {
            return Err(format!(
                "{name}: GIC value {token:?} exceeds 2 decimal places"
            ));
        }
    };
    whole
        .parse::<u32>()
        .ok()
        .and_then(|w| w.checked_mul(100))
        .and_then(|v| v.checked_add(frac_bps))
        .filter(|v| (MIN_GIC_BPS..=MAX_GIC_BPS).contains(v))
        .ok_or_else(|| format!("{name}: GIC value {token} outside 4.01..=50.00%"))
}

fn parse_record(name: &str, bytes: &[u8]) -> Result<GicRecord, String> {
    let text = std::str::from_utf8(bytes).map_err(|e| format!("{name}: invalid UTF-8: {e}"))?;
    let val: Value =
        serde_json::from_str(text).map_err(|e| format!("{name}: invalid JSON: {e}"))?;
    let obj = val
        .as_object()
        .ok_or_else(|| format!("{name}: expected JSON object"))?;
    let period = obj
        .get("period")
        .and_then(Value::as_object)
        .ok_or_else(|| format!("{name}: missing period object"))?;
    let from = non_empty_str(period, "effective_from")
        .ok_or_else(|| format!("{name}: missing period.effective_from"))?;
    let to = non_empty_str(period, "effective_to")
        .ok_or_else(|| format!("{name}: missing period.effective_to"))?;
    let from_date = date(from).map_err(|e| format!("{name}: {e}"))?;
    let to_date = date(to).map_err(|e| format!("{name}: {e}"))?;
    if from_date >= to_date {
        return Err(format!(
            "{name}: effective_from ({from}) must precede effective_to ({to})"
        ));
    }
    if !obj.get("value").is_some_and(Value::is_number) {
        return Err(format!("{name}: value must be a JSON number"));
    }
    let token = raw_top_level_number(text, "value")
        .ok_or_else(|| format!("{name}: missing top-level numeric value"))?;
    let bps = parse_bps(&token, name)?;
    let source = non_empty_str(obj, "notes")
        .or_else(|| non_empty_str(obj, "label"))
        .ok_or_else(|| format!("{name}: missing notes or label"))?;
    let verify_at =
        non_empty_str(obj, "source_url").ok_or_else(|| format!("{name}: missing source_url"))?;
    let retrieved = non_empty_str(obj, "retrieved_at")
        .filter(|s| s.len() >= 10 && s.is_char_boundary(10))
        .ok_or_else(|| format!("{name}: missing retrieved_at"))?;
    let seen = &retrieved[..10];
    date(seen).map_err(|e| format!("{name}: retrieved_at {e}"))?;
    Ok(GicRecord {
        from: from.to_owned(),
        to: to.to_owned(),
        bps,
        source: source.to_owned(),
        verify_at: verify_at.to_owned(),
        seen: seen.to_owned(),
    })
}

/// Load and strictly validate canonical `gic-annual-rate-*.json` records.
pub(crate) fn load_records(src_map: &BTreeMap<String, Vec<u8>>) -> Result<Vec<GicRecord>, String> {
    let mut by_from: BTreeMap<String, GicRecord> = BTreeMap::new();
    for (name, bytes) in src_map {
        if !name.starts_with(GIC_PREFIX) || !name.ends_with(".json") {
            continue;
        }
        let rec = parse_record(name, bytes)?;
        if by_from.contains_key(&rec.from) {
            return Err(format!("{name}: duplicate effective_from {}", rec.from));
        }
        by_from.insert(rec.from.clone(), rec);
    }
    Ok(by_from.into_values().collect())
}

fn parse_payday_doc(bytes: &[u8]) -> Result<Value, String> {
    let val: Value = serde_json::from_slice(bytes)
        .map_err(|e| format!("{PAYDAY_GIC_SRC}: invalid JSON: {e}"))?;
    let quarters = val
        .as_object()
        .and_then(|o| o.get("quarters"))
        .and_then(Value::as_array)
        .ok_or_else(|| format!("{PAYDAY_GIC_SRC}: missing quarters array"))?;
    for entry in quarters {
        let obj = entry
            .as_object()
            .ok_or_else(|| format!("{PAYDAY_GIC_SRC}: quarter entry must be an object"))?;
        for key in ["from", "to", "annual_pct"] {
            non_empty_str(obj, key)
                .ok_or_else(|| format!("{PAYDAY_GIC_SRC}: quarter missing string \"{key}\""))?;
        }
    }
    Ok(val)
}

fn check_payday_gic(root: &Path, records: &[GicRecord]) -> Result<Vec<String>, String> {
    let bytes = read_file_bytes(&root.join(PAYDAY_GIC_SRC))?;
    let doc = parse_payday_doc(&bytes)?;
    let mut existing: BTreeMap<&str, (&str, &str)> = BTreeMap::new();
    for entry in doc["quarters"].as_array().expect("validated array") {
        let from = entry["from"].as_str().expect("validated from");
        let to = entry["to"].as_str().expect("validated to");
        let pct = entry["annual_pct"].as_str().expect("validated annual_pct");
        existing.insert(from, (to, pct));
    }
    let mut drift = Vec::new();
    for rec in records {
        let expected_pct = rec.annual_pct();
        match existing.get(rec.from.as_str()) {
            None => drift.push(format!("gic_rates.json missing quarter {}", rec.from)),
            Some(&(to, pct)) if to != rec.to || pct != expected_pct => drift.push(format!(
                "gic_rates.json quarter {} differs (found {to} {pct}%, expected {} {expected_pct}%)",
                rec.from, rec.to
            )),
            Some(_) => {}
        }
    }
    Ok(drift)
}

fn quarter_value(rec: &GicRecord) -> Value {
    let mut obj = Map::new();
    obj.insert("from".into(), Value::String(rec.from.clone()));
    obj.insert("to".into(), Value::String(rec.to.clone()));
    obj.insert("annual_pct".into(), Value::String(rec.annual_pct()));
    obj.insert("source".into(), Value::String(rec.source.clone()));
    obj.insert("verify_at".into(), Value::String(rec.verify_at.clone()));
    obj.insert("seen".into(), Value::String(rec.seen.clone()));
    Value::Object(obj)
}

fn write_payday_gic(root: &Path, records: &[GicRecord]) -> Result<bool, String> {
    let path = root.join(PAYDAY_GIC_SRC);
    let orig = read_file_bytes(&path)?;
    let mut doc = parse_payday_doc(&orig)?;
    let quarters = doc["quarters"].as_array().expect("validated array");
    let mut merged: BTreeMap<String, Value> = BTreeMap::new();
    for entry in quarters {
        let from = entry["from"].as_str().expect("validated from").to_owned();
        merged.insert(from, entry.clone());
    }
    for rec in records {
        let expected_pct = rec.annual_pct();
        let matches = merged.get(&rec.from).is_some_and(|e| {
            e["to"].as_str() == Some(rec.to.as_str())
                && e["annual_pct"].as_str() == Some(expected_pct.as_str())
        });
        if !matches {
            merged.insert(rec.from.clone(), quarter_value(rec));
        }
    }
    doc["quarters"] = Value::Array(merged.into_values().collect());
    let mut rendered = serde_json::to_string_pretty(&doc)
        .map_err(|e| format!("{PAYDAY_GIC_SRC}: serialise failed: {e}"))?;
    rendered.push('\n');
    let next = rendered.into_bytes();
    if next == orig {
        return Ok(false);
    }
    write_file_bytes(&path, &next)?;
    Ok(true)
}

fn parse_table_end(text: &str) -> Result<(String, Range<usize>), String> {
    let caps = TABLE_END_RE
        .captures(text)
        .ok_or_else(|| format!("{RATES_RS_PATH}: missing TABLE_END constant"))?;
    let m = caps.get(1).expect("capture group 1");
    date(m.as_str()).map_err(|e| format!("{RATES_RS_PATH}: invalid TABLE_END: {e}"))?;
    Ok((m.as_str().to_owned(), m.range()))
}

fn parse_rate_array(text: &str, name: &str) -> Result<RateArray, String> {
    let pattern =
        format!(r"(?ms)^pub\(super\) const {name}: \[\(&str, u32\); (\d+)\] = \[\n(.*?)^\];");
    let re = Regex::new(&pattern).expect("valid array regex");
    let caps = re
        .captures(text)
        .ok_or_else(|| format!("{RATES_RS_PATH}: missing {name} array"))?;
    let len_match = caps.get(1).expect("len group");
    let body_match = caps.get(2).expect("body group");
    let declared_len: usize = len_match
        .as_str()
        .parse()
        .map_err(|_| format!("{RATES_RS_PATH}: invalid {name} array length"))?;
    let mut rows = Vec::new();
    for line in body_match.as_str().lines() {
        let rc = ROW_RE
            .captures(line)
            .ok_or_else(|| format!("{RATES_RS_PATH}: malformed {name} row: {line}"))?;
        let d = rc.get(1).expect("date group").as_str().to_owned();
        date(&d).map_err(|e| format!("{RATES_RS_PATH}: invalid {name} row date: {e}"))?;
        let val: u32 = rc
            .get(2)
            .expect("value group")
            .as_str()
            .parse()
            .map_err(|_| format!("{RATES_RS_PATH}: invalid {name} row value: {line}"))?;
        rows.push((d, val, line.to_owned()));
    }
    Ok(RateArray {
        declared_len,
        len_span: len_match.range(),
        body_span: body_match.range(),
        rows,
    })
}

fn check_rate_array(
    text: &str,
    name: &str,
    records: &[GicRecord],
    expected: fn(&GicRecord) -> u32,
) -> Result<Vec<String>, String> {
    let arr = parse_rate_array(text, name)?;
    let mut drift = Vec::new();
    if arr.declared_len != arr.rows.len() {
        drift.push(format!(
            "rates.rs {name} length literal is {}, actual row count is {}",
            arr.declared_len,
            arr.rows.len()
        ));
    }
    let map: BTreeMap<&str, u32> = arr.rows.iter().map(|(d, v, _)| (d.as_str(), *v)).collect();
    for rec in records {
        let want = expected(rec);
        match map.get(rec.from.as_str()) {
            None => drift.push(format!("rates.rs {name} missing quarter {}", rec.from)),
            Some(&got) if got != want => drift.push(format!(
                "rates.rs {name} quarter {} differs (found {got}, expected {want})",
                rec.from
            )),
            Some(_) => {}
        }
    }
    Ok(drift)
}

fn apply_rate_array(
    text: &mut String,
    name: &str,
    records: &[GicRecord],
    expected: fn(&GicRecord) -> u32,
) -> Result<(), String> {
    let arr = parse_rate_array(text, name)?;
    let mut merged: BTreeMap<String, (u32, String)> = arr
        .rows
        .into_iter()
        .map(|(d, v, line)| (d, (v, line)))
        .collect();
    for rec in records {
        let want = expected(rec);
        let unchanged = merged.get(&rec.from).is_some_and(|(v, _)| *v == want);
        if !unchanged {
            let line = format!("    (\"{}\", {want}),", rec.from);
            merged.insert(rec.from.clone(), (want, line));
        }
    }
    let new_len = merged.len().to_string();
    let mut new_body = String::new();
    for (_, line) in merged.into_values() {
        new_body.push_str(&line);
        new_body.push('\n');
    }
    // Replace body first because it sits after the length literal.
    text.replace_range(arr.body_span, &new_body);
    text.replace_range(arr.len_span, &new_len);
    Ok(())
}

fn check_rates_rs(root: &Path, records: &[GicRecord]) -> Result<Vec<String>, String> {
    let bytes = read_file_bytes(&root.join(RATES_RS_PATH))?;
    let text =
        std::str::from_utf8(&bytes).map_err(|e| format!("{RATES_RS_PATH}: invalid UTF-8: {e}"))?;
    let mut drift = Vec::new();
    let (table_end, _) = parse_table_end(text)?;
    let max_to = records
        .iter()
        .map(|r| r.to.as_str())
        .max()
        .expect("non-empty");
    if table_end.as_str() < max_to {
        drift.push(format!(
            "rates.rs TABLE_END is {table_end}, expected >= {max_to}"
        ));
    }
    drift.extend(check_rate_array(text, "GIC", records, |r| r.bps)?);
    drift.extend(check_rate_array(text, "SIC", records, GicRecord::sic_bps)?);
    Ok(drift)
}

fn write_rates_rs(root: &Path, records: &[GicRecord]) -> Result<bool, String> {
    let path = root.join(RATES_RS_PATH);
    let orig = read_file_bytes(&path)?;
    let mut text = String::from_utf8(orig.clone())
        .map_err(|e| format!("{RATES_RS_PATH}: invalid UTF-8: {e}"))?;
    apply_rate_array(&mut text, "GIC", records, |r| r.bps)?;
    apply_rate_array(&mut text, "SIC", records, GicRecord::sic_bps)?;
    let (table_end, end_span) = parse_table_end(&text)?;
    let max_to = records
        .iter()
        .map(|r| r.to.as_str())
        .max()
        .expect("non-empty");
    if table_end.as_str() < max_to {
        text.replace_range(end_span, max_to);
    }
    let next = text.into_bytes();
    if next == orig {
        return Ok(false);
    }
    write_file_bytes(&path, &next)?;
    Ok(true)
}

/// Check `gic_rates.json` and `rates.rs` against canonical GIC records.
pub(crate) fn check_targets(
    root: &Path,
    src_map: &BTreeMap<String, Vec<u8>>,
) -> Result<Vec<String>, String> {
    let records = load_records(src_map)?;
    if records.is_empty() {
        return Ok(Vec::new());
    }
    let mut drift = check_payday_gic(root, &records)?;
    drift.extend(check_rates_rs(root, &records)?);
    Ok(drift)
}

/// Update `gic_rates.json` and `rates.rs` from canonical GIC records.
/// Runs before `payday_gic_rates.json` is copied from `gic_rates.json`.
pub(crate) fn write_targets(
    root: &Path,
    src_map: &BTreeMap<String, Vec<u8>>,
) -> Result<usize, String> {
    let records = load_records(src_map)?;
    if records.is_empty() {
        return Ok(0);
    }
    let mut changed = 0usize;
    if write_payday_gic(root, &records)? {
        changed += 1;
    }
    if write_rates_rs(root, &records)? {
        changed += 1;
    }
    Ok(changed)
}

#[cfg(test)]
mod unit_tests {
    use super::*;

    #[test]
    fn parse_bps_handles_bounds_and_rejections() {
        assert_eq!(parse_bps("10", "t").expect("integer"), 1000);
        assert_eq!(parse_bps("10.5", "t").expect("1dp"), 1050);
        assert_eq!(parse_bps("4.01", "t").expect("min"), 401);
        assert_eq!(parse_bps("50.00", "t").expect("max"), 5000);
        for bad in [
            "4.00", "50.01", "10.965", "10.960", "-10.96", "10.", "1e1", "abc",
        ] {
            assert!(parse_bps(bad, "t").is_err(), "{bad}");
        }
    }

    #[test]
    fn raw_top_level_number_ignores_nested_and_string_values() {
        let json =
            r#"{"notes":"a \"value\": 99","nested":{"value":1},"label":"value","value":11.93}"#;
        assert_eq!(
            raw_top_level_number(json, "value").as_deref(),
            Some("11.93")
        );
        assert_eq!(raw_top_level_number(r#"{"a":1}"#, "value"), None);
    }

    #[test]
    fn skip_json_string_handles_unterminated_input() {
        assert_eq!(skip_json_string(br#""abc"#, 0), 4);
    }
}
