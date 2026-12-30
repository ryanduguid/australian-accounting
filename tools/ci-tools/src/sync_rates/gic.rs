// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Synchronise canonical `gic-annual-rate-*.json` records into
//! `packages/payday-super-checker/data/gic_rates.json` and
//! `packages/australian-tax-calculators/src/engine/ato_interest_penalties/rates.rs`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use jiff::fmt::temporal::DateTimeParser;
use serde_json::{Map, Value};

use super::rates_rs::{RATES_RS_PATH, check_rates_rs, plan_rates_rs};
use crate::date;
use crate::sync_rates::{PAYDAY_GIC_SRC, read_file_bytes, write_file_bytes};

const GIC_PREFIX: &str = "gic-annual-rate-";
const SIC_SPREAD_BPS: u32 = 400;
/// Base interest rate is GIC less 7.00% (`rates.rs:GIC_UPLIFT = 700`).
const MIN_GIC_BPS: u32 = 700;
const MAX_GIC_BPS: u32 = 5000;

pub(super) struct GicRecord {
    pub(super) from: String,
    pub(super) to: String,
    pub(super) bps: u32,
    source: String,
    verify_at: String,
    seen: String,
}

impl GicRecord {
    fn annual_pct(&self) -> String {
        format!("{}.{:02}", self.bps / 100, self.bps % 100)
    }

    pub(super) fn sic_bps(&self) -> u32 {
        self.bps - SIC_SPREAD_BPS
    }
}

struct PaydayRow {
    from: String,
    to: String,
    annual_pct: String,
    raw: Value,
}

struct PaydayDoc {
    doc: Value,
    rows: Vec<PaydayRow>,
}

pub(crate) struct WritePlan {
    pub(crate) changed: usize,
    pub(crate) payday_bytes: Vec<u8>,
}

fn non_empty_str<'a>(obj: &'a Map<String, Value>, key: &str) -> Option<&'a str> {
    obj.get(key)
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
}

fn skip_json_string(bytes: &[u8], start: usize) -> usize {
    let mut i = start + 1;
    while bytes[i] != b'"' {
        i += if bytes[i] == b'\\' { 2 } else { 1 };
    }
    i + 1
}

fn raw_top_level_value(text: &str, name: &str) -> Result<String, String> {
    let bytes = text.as_bytes();
    let (mut i, mut depth, mut found) = (0usize, 0usize, None);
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
                let key: String =
                    serde_json::from_str(&text[i..end]).expect("validated JSON string key");
                i = end;
                if depth == 1 && key == "value" {
                    while bytes.get(i).is_some_and(u8::is_ascii_whitespace) {
                        i += 1;
                    }
                    if bytes.get(i) != Some(&b':') {
                        continue;
                    }
                    if found.is_some() {
                        return Err(format!("{name}: duplicate top-level \"value\" key"));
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
                    found = Some(text[start..i].to_owned());
                }
            }
            _ => i += 1,
        }
    }
    Ok(found.expect("validated JSON object has top-level value"))
}

fn parse_bps(token: &str, name: &str) -> Result<u32, String> {
    let (whole, frac) = token.split_once('.').unwrap_or((token, ""));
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
    let whole_val = whole
        .parse::<u32>()
        .ok()
        .filter(|&w| w <= 50)
        .ok_or_else(|| format!("{name}: GIC value {token} outside 7.00..=50.00%"))?;
    let bps = whole_val * 100 + frac_bps;
    if !(MIN_GIC_BPS..=MAX_GIC_BPS).contains(&bps) {
        return Err(format!("{name}: GIC value {token} outside 7.00..=50.00%"));
    }
    Ok(bps)
}

fn parse_period(obj: &Map<String, Value>, name: &str) -> Result<(String, String), String> {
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
    Ok((from.to_owned(), to.to_owned()))
}

fn parse_record(name: &str, bytes: &[u8]) -> Result<GicRecord, String> {
    let text = std::str::from_utf8(bytes).map_err(|e| format!("{name}: invalid UTF-8: {e}"))?;
    let val: Value =
        serde_json::from_str(text).map_err(|e| format!("{name}: invalid JSON: {e}"))?;
    let obj = val
        .as_object()
        .ok_or_else(|| format!("{name}: expected JSON object"))?;
    let (from, to) = parse_period(obj, name)?;
    if !obj.get("value").is_some_and(Value::is_number) {
        return Err(format!("{name}: value must be a JSON number"));
    }
    let token = raw_top_level_value(text, name)?;
    let bps = parse_bps(&token, name)?;
    let source = non_empty_str(obj, "notes")
        .or_else(|| non_empty_str(obj, "label"))
        .ok_or_else(|| format!("{name}: missing notes or label"))?;
    let verify_at =
        non_empty_str(obj, "source_url").ok_or_else(|| format!("{name}: missing source_url"))?;
    let retrieved = non_empty_str(obj, "retrieved_at")
        .ok_or_else(|| format!("{name}: missing retrieved_at"))?;
    let _: jiff::Timestamp = retrieved
        .parse()
        .map_err(|e| format!("{name}: invalid retrieved_at {retrieved:?}: {e}"))?;
    let seen = DateTimeParser::new()
        .parse_pieces(retrieved)
        .expect("validated RFC 3339 timestamp")
        .date()
        .to_string();
    Ok(GicRecord {
        from,
        to,
        bps,
        source: source.to_owned(),
        verify_at: verify_at.to_owned(),
        seen,
    })
}

fn load_records(src_map: &BTreeMap<String, Vec<u8>>) -> Result<Vec<GicRecord>, String> {
    let mut by_from: BTreeMap<String, GicRecord> = BTreeMap::new();
    for (name, bytes) in src_map {
        if !name.starts_with(GIC_PREFIX) || !name.ends_with(".json") {
            continue;
        }
        let rec = parse_record(name, bytes)?;
        let from = rec.from.clone();
        if by_from.insert(from.clone(), rec).is_some() {
            return Err(format!("{name}: duplicate effective_from {from}"));
        }
    }
    let records: Vec<GicRecord> = by_from.into_values().collect();
    for pair in records.windows(2) {
        if pair[0].to >= pair[1].from {
            return Err(format!(
                "overlapping GIC periods: {}..={} and {}..={}",
                pair[0].from, pair[0].to, pair[1].from, pair[1].to
            ));
        }
    }
    Ok(records)
}

fn parse_payday_doc(bytes: &[u8]) -> Result<PaydayDoc, String> {
    let doc: Value = serde_json::from_slice(bytes)
        .map_err(|e| format!("{PAYDAY_GIC_SRC}: invalid JSON: {e}"))?;
    let quarters = doc
        .as_object()
        .and_then(|o| o.get("quarters"))
        .and_then(Value::as_array)
        .ok_or_else(|| format!("{PAYDAY_GIC_SRC}: missing quarters array"))?;
    let mut rows = Vec::with_capacity(quarters.len());
    let mut seen = BTreeSet::new();
    let mut prev: Option<String> = None;
    for entry in quarters {
        let obj = entry
            .as_object()
            .ok_or_else(|| format!("{PAYDAY_GIC_SRC}: quarter entry must be an object"))?;
        let from = non_empty_str(obj, "from")
            .ok_or_else(|| format!("{PAYDAY_GIC_SRC}: quarter missing string \"from\""))?;
        let to = non_empty_str(obj, "to")
            .ok_or_else(|| format!("{PAYDAY_GIC_SRC}: quarter missing string \"to\""))?;
        let pct = non_empty_str(obj, "annual_pct")
            .ok_or_else(|| format!("{PAYDAY_GIC_SRC}: quarter missing string \"annual_pct\""))?;
        if !seen.insert(from.to_owned()) {
            return Err(format!("{PAYDAY_GIC_SRC}: duplicate quarter {from}"));
        }
        if prev.as_deref().is_some_and(|p| p > from) {
            return Err(format!("{PAYDAY_GIC_SRC}: out-of-order quarter {from}"));
        }
        prev = Some(from.to_owned());
        rows.push(PaydayRow {
            from: from.to_owned(),
            to: to.to_owned(),
            annual_pct: pct.to_owned(),
            raw: entry.clone(),
        });
    }
    Ok(PaydayDoc { doc, rows })
}

fn check_payday_gic(bytes: &[u8], records: &[GicRecord]) -> Result<Vec<String>, String> {
    let parsed = parse_payday_doc(bytes)?;
    let existing: BTreeMap<&str, (&str, &str)> = parsed
        .rows
        .iter()
        .map(|r| (r.from.as_str(), (r.to.as_str(), r.annual_pct.as_str())))
        .collect();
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

fn plan_payday_gic(root: &Path, records: &[GicRecord]) -> Result<(Vec<u8>, bool), String> {
    let orig = read_file_bytes(&root.join(PAYDAY_GIC_SRC))?;
    let mut parsed = parse_payday_doc(&orig)?;
    let mut merged: BTreeMap<String, Value> =
        parsed.rows.into_iter().map(|r| (r.from, r.raw)).collect();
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
    parsed.doc["quarters"] = Value::Array(merged.into_values().collect());
    let mut rendered =
        serde_json::to_string_pretty(&parsed.doc).expect("in-memory Value serialises");
    rendered.push('\n');
    let next = rendered.into_bytes();
    let dirty = next != orig;
    Ok((next, dirty))
}

/// Check `gic_rates.json` and `rates.rs` against canonical GIC records.
pub(crate) fn check_targets(
    root: &Path,
    src_map: &BTreeMap<String, Vec<u8>>,
    payday_gic_bytes: &[u8],
) -> Result<Vec<String>, String> {
    let records = load_records(src_map)?;
    if records.is_empty() {
        return Ok(Vec::new());
    }
    let mut drift = check_payday_gic(payday_gic_bytes, &records)?;
    drift.extend(check_rates_rs(root, &records)?);
    Ok(drift)
}

/// Plan and atomically validate both targets before writing either.
pub(crate) fn write_targets(
    root: &Path,
    src_map: &BTreeMap<String, Vec<u8>>,
) -> Result<Option<WritePlan>, String> {
    let records = load_records(src_map)?;
    if records.is_empty() {
        return Ok(None);
    }
    let (payday_bytes, payday_dirty) = plan_payday_gic(root, &records)?;
    let rates_next = plan_rates_rs(root, &records)?;
    let mut changed = 0usize;
    if payday_dirty {
        write_file_bytes(&root.join(PAYDAY_GIC_SRC), &payday_bytes)?;
        changed += 1;
    }
    if let Some(bytes) = rates_next {
        write_file_bytes(&root.join(RATES_RS_PATH), &bytes)?;
        changed += 1;
    }
    Ok(Some(WritePlan {
        changed,
        payday_bytes,
    }))
}
