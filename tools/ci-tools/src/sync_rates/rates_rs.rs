// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Check and update `TABLE_END`, `GIC`, and `SIC` in
//! `packages/australian-tax-calculators/src/engine/ato_interest_penalties/rates.rs`.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;

use super::gic::GicRecord;
use crate::date;
use crate::sync_rates::read_file_bytes;

pub(super) const RATES_RS_PATH: &str =
    "packages/australian-tax-calculators/src/engine/ato_interest_penalties/rates.rs";

static TABLE_END_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?m)^pub\(in crate::engine\) const TABLE_END: &str = "([^"]+)";\r?$"#)
        .expect("valid TABLE_END regex")
});
static GIC_ARRAY_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?ms)^pub\(super\) const GIC: \[\(&str, u32\); (\d+)\] = \[\r?\n(.*?)^\];")
        .expect("valid GIC regex")
});
static SIC_ARRAY_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?ms)^pub\(super\) const SIC: \[\(&str, u32\); (\d+)\] = \[\r?\n(.*?)^\];")
        .expect("valid SIC regex")
});
static ROW_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"^    \("(\d{4}-\d{2}-\d{2})",\s*(\d+)\),\r?$"#).expect("valid row regex")
});

struct RateRow {
    date: String,
    value: u32,
    raw_line: String,
}

struct RateArray {
    declared_len: usize,
    len_span: Range<usize>,
    body_span: Range<usize>,
    rows: Vec<RateRow>,
}

fn parse_table_end(text: &str) -> Result<(String, Range<usize>), String> {
    let caps = TABLE_END_RE
        .captures(text)
        .ok_or_else(|| format!("{RATES_RS_PATH}: missing TABLE_END constant"))?;
    let m = caps.get(1).expect("capture group 1");
    date(m.as_str()).map_err(|e| format!("{RATES_RS_PATH}: invalid TABLE_END: {e}"))?;
    Ok((m.as_str().to_owned(), m.range()))
}

fn parse_rate_array(text: &str, name: &str, re: &Regex) -> Result<RateArray, String> {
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
    let mut seen = BTreeSet::new();
    let mut prev: Option<String> = None;
    for line in body_match.as_str().lines() {
        let rc = ROW_RE
            .captures(line)
            .ok_or_else(|| format!("{RATES_RS_PATH}: malformed {name} row: {line}"))?;
        let d = rc.get(1).expect("date group").as_str().to_owned();
        date(&d).map_err(|e| format!("{RATES_RS_PATH}: invalid {name} row date: {e}"))?;
        let value: u32 = rc
            .get(2)
            .expect("value group")
            .as_str()
            .parse()
            .map_err(|_| format!("{RATES_RS_PATH}: invalid {name} row value: {line}"))?;
        if !seen.insert(d.clone()) {
            return Err(format!("{RATES_RS_PATH}: duplicate {name} quarter {d}"));
        }
        if prev.as_deref().is_some_and(|p| p > d.as_str()) {
            return Err(format!("{RATES_RS_PATH}: out-of-order {name} quarter {d}"));
        }
        prev = Some(d.clone());
        rows.push(RateRow {
            date: d,
            value,
            raw_line: line.trim_end_matches('\r').to_owned(),
        });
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
    re: &Regex,
    records: &[GicRecord],
    expected: fn(&GicRecord) -> u32,
) -> Result<Vec<String>, String> {
    let arr = parse_rate_array(text, name, re)?;
    let mut drift = Vec::new();
    if arr.declared_len != arr.rows.len() {
        drift.push(format!(
            "rates.rs {name} length literal is {}, actual row count is {}",
            arr.declared_len,
            arr.rows.len()
        ));
    }
    let map: BTreeMap<&str, u32> = arr
        .rows
        .iter()
        .map(|r| (r.date.as_str(), r.value))
        .collect();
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
    re: &Regex,
    records: &[GicRecord],
    expected: fn(&GicRecord) -> u32,
    eol: &str,
) -> Result<(), String> {
    let arr = parse_rate_array(text, name, re)?;
    let mut merged: BTreeMap<String, (u32, String)> = arr
        .rows
        .into_iter()
        .map(|r| (r.date, (r.value, r.raw_line)))
        .collect();
    for rec in records {
        let want = expected(rec);
        if !merged.get(&rec.from).is_some_and(|(v, _)| *v == want) {
            merged.insert(
                rec.from.clone(),
                (want, format!("    (\"{}\", {want}),", rec.from)),
            );
        }
    }
    let new_len = merged.len().to_string();
    let mut new_body = String::new();
    for (_, line) in merged.into_values() {
        new_body.push_str(&line);
        new_body.push_str(eol);
    }
    text.replace_range(arr.body_span, &new_body);
    text.replace_range(arr.len_span, &new_len);
    Ok(())
}

pub(super) fn check_rates_rs(root: &Path, records: &[GicRecord]) -> Result<Vec<String>, String> {
    let bytes = read_file_bytes(&root.join(RATES_RS_PATH))?;
    let text =
        std::str::from_utf8(&bytes).map_err(|e| format!("{RATES_RS_PATH}: invalid UTF-8: {e}"))?;
    let (table_end, _) = parse_table_end(text)?;
    let mut drift = Vec::new();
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
    drift.extend(check_rate_array(
        text,
        "GIC",
        &GIC_ARRAY_RE,
        records,
        |r| r.bps,
    )?);
    drift.extend(check_rate_array(
        text,
        "SIC",
        &SIC_ARRAY_RE,
        records,
        GicRecord::sic_bps,
    )?);
    Ok(drift)
}

pub(super) fn plan_rates_rs(root: &Path, records: &[GicRecord]) -> Result<Option<Vec<u8>>, String> {
    let orig = read_file_bytes(&root.join(RATES_RS_PATH))?;
    let mut text = String::from_utf8(orig.clone())
        .map_err(|e| format!("{RATES_RS_PATH}: invalid UTF-8: {e}"))?;
    let eol = if text.contains("\r\n") { "\r\n" } else { "\n" };
    apply_rate_array(&mut text, "GIC", &GIC_ARRAY_RE, records, |r| r.bps, eol)?;
    apply_rate_array(
        &mut text,
        "SIC",
        &SIC_ARRAY_RE,
        records,
        GicRecord::sic_bps,
        eol,
    )?;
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
    Ok((next != orig).then_some(next))
}
