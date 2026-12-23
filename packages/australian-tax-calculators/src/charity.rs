// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! `charity-check`: whether each ABN is on one week's copy of the ACNC
//! Register of Australian charities, with its registration date and subtypes.
//! The data is `data/acnc-register.jsonl`, built from the dataset by
//! `examples/acnc_register.rs`; its first line records the copy it came from.
//! Where that copy is more than `MAX_AGE_DAYS` older than the check date, the
//! answer gives its age and says the current position is not assessed.
use crate::api::{Refusal, refusal};
use crate::dates;
use crate::dgr::abn_digits;
use crate::engine;
use serde_json::{Value, json};
use std::sync::OnceLock;

const COMMAND: &str = "charity-check";
const MAX_ABNS: usize = 10_000;
/// The dataset is updated weekly (user notes para 4), so a copy older than
/// this has missed at least 4 updates.
const MAX_AGE_DAYS: i64 = 31;

/// The ACNC's own search of the current register, read on 24 December 2026.
const REGISTER: &str = "https://www.acnc.gov.au/charity";
const DATASET: &str = "https://data.gov.au/data/dataset/acnc-register";
const USER_NOTES: &str = "https://data.gov.au/data/dataset/b050b242-4487-4306-abf5-07ca073e5594/resource/8687e783-a9de-4431-a8fc-d677bc475c03/download/acnc-registered-charities-dataset-user-notes-dec-2024.pdf";
const ACNC_ACT: &str = "https://www.legislation.gov.au/C2012A00168/latest/text";
const LICENCE_URL: &str = "https://creativecommons.org/licenses/by/3.0/au/";
const SOURCES: [&str; 3] = [DATASET, USER_NOTES, ACNC_ACT];

/// ACNC Act 2012 s 25-5(5), items 1 to 14, in table order.
pub const SUBTYPES: [&str; 14] = [
    "advancing health",
    "advancing education",
    "advancing social or public welfare",
    "advancing religion",
    "advancing culture",
    "promoting reconciliation, mutual respect and tolerance",
    "promoting or protecting human rights",
    "advancing the security or safety of Australia or the Australian public",
    "preventing or relieving the suffering of animals",
    "advancing the natural environment",
    "purposes beneficial to the general public and analogous to the others",
    "advancing public debate",
    "promoting the prevention or control of diseases in human beings (health promotion charity)",
    "public benevolent institution",
];

const SCOPE: &str = "Whether each ABN is on one week's copy of the ACNC Register of Australian charities, with the legal name, registration date and subtypes (ACNC Act 2012 s 25-5(5)) the copy shows. It does not read the live register, settle income tax exemption or DGR status, or show a registration's history.";

/// What one copy of the data cannot show; every result carries these.
const LIMITS: [&str; 5] = [
    "The data is a copy of the ACNC's weekly dataset, which lists only charities registered on its date (user notes para 4): a registration revoked before then, or made after it, is not shown.",
    "An ABN not in the data is not shown as a registered charity on that date; that does not establish that the entity is not registered. A charity may have its ABN withheld from the dataset (para 7), and a withheld subtype shows as absent (para 32). The ACNC Charity Register shows the current position.",
    "Registration with the ACNC is one condition of the income tax exemption for a charity; ITAA 1997 Division 50 sets the others, so this result does not settle exemption.",
    "Registration is not DGR endorsement: use dgr-check for a recipient's DGR entries.",
    "The registration date records when ACNC registration took effect. It can differ from the founding date. Charities already registered for tax concessions when the ACNC began have 3 December 2012 recorded automatically (user notes paras 16 to 18).",
];

const WARNINGS: [&str; 2] = [
    "ACNC registration does not by itself settle income tax exemption or DGR status; this result never calls an entity exempt or eligible.",
    "Worksheet only, not advice, an assessment or a lodgment. Obtain human review.",
];

pub(crate) struct Register {
    header: Value,
    snapshot_date: String,
    entries: Vec<(String, String, Option<String>, Vec<usize>)>,
}

fn register() -> &'static Register {
    static REGISTER: OnceLock<Register> = OnceLock::new();
    REGISTER.get_or_init(|| parse_register(include_str!("../data/acnc-register.jsonl")))
}

/// The register from its JSONL text; panics on a malformed file, which the
/// tests read in full.
pub(crate) fn parse_register(text: &str) -> Register {
    let mut lines = text.lines();
    let header: Value = serde_json::from_str(lines.next().expect("a header")).expect("JSON header");
    let snapshot_date = header["snapshot_date"].as_str().expect("a snapshot date");
    assert!(
        dates::parse(snapshot_date).is_some(),
        "a YYYY-MM-DD snapshot date"
    );
    let mut entries: Vec<(String, String, Option<String>, Vec<usize>)> = Vec::new();
    for line in lines {
        let row: (String, String, Option<String>, Vec<usize>) =
            serde_json::from_str(line).expect("a register row");
        assert!(
            abn_digits(&row.0).as_deref() == Some(row.0.as_str()),
            "{}: an ABN",
            row.0
        );
        assert!(
            entries.last().is_none_or(|e| e.0 < row.0),
            "{}: sorted",
            row.0
        );
        assert!(
            row.2.as_deref().is_none_or(|d| dates::parse(d).is_some()),
            "{}: date",
            row.0
        );
        assert!(
            row.3.iter().all(|i| (1..=14).contains(i)),
            "{}: subtypes",
            row.0
        );
        assert!(row.3.is_sorted(), "{}: subtype order", row.0);
        entries.push(row);
    }
    assert_eq!(
        header["charities"].as_u64(),
        Some(entries.len() as u64),
        "charity count"
    );
    Register {
        snapshot_date: snapshot_date.to_string(),
        header,
        entries,
    }
}

/// The input's ABNs, checked, and its check date.
fn read_input(v: &Value) -> Result<(Vec<String>, String), Refusal> {
    if let Some(key) = v
        .as_object()
        .into_iter()
        .flat_map(|o| o.keys())
        .find(|k| *k != "abns" && *k != "as_at")
    {
        return refusal(
            "input.field_unknown",
            format!("{key} is not an input of {COMMAND}"),
        );
    }
    let Some(given) = v.get("abns") else {
        return refusal("input.missing_field", "abns is required");
    };
    let list = match given.as_array() {
        Some(list) if (1..=MAX_ABNS).contains(&list.len()) => list,
        _ => {
            return refusal(
                "charity_check.abns_invalid",
                format!("abns must be a list of 1 to {MAX_ABNS} ABNs"),
            );
        }
    };
    let mut abns = Vec::with_capacity(list.len());
    for (at, abn) in list.iter().enumerate() {
        match abn.as_str().and_then(abn_digits) {
            Some(digits) => abns.push(digits),
            None => {
                return refusal(
                    "input.abn_invalid",
                    format!(
                        "abns[{at}] {abn} is not 11 digits, optionally spaced, that pass the ABN check digit test ABN Lookup publishes"
                    ),
                );
            }
        }
    }
    let Some(as_at) = v.get("as_at") else {
        return refusal("input.missing_field", "as_at is required");
    };
    match as_at.as_str().filter(|d| dates::parse(d).is_some()) {
        Some(day) => Ok((abns, day.to_string())),
        None => refusal(
            "input.date_invalid",
            "as_at must be a YYYY-MM-DD date from 1900 to 2100",
        ),
    }
}

/// The last check date the copy answers for without a 'not assessed' note.
fn stale_after(register: &Register) -> String {
    dates::format(dates::parse(&register.snapshot_date).expect("a checked date") + MAX_AGE_DAYS)
}

/// The copy's age in days on `as_at`; a check date before the copy is refused.
fn age_on(register: &Register, as_at: &str) -> Result<i64, Refusal> {
    let snapshot = &register.snapshot_date;
    let day = |date: &str| dates::parse(date).expect("a checked date");
    let age = day(as_at) - day(snapshot);
    if age < 0 {
        return refusal(
            "charity_check.as_at_before_snapshot",
            format!(
                "as_at {as_at} is before the data date, {snapshot}: the copy shows the register on {snapshot} and cannot show it on an earlier date"
            ),
        );
    }
    Ok(age)
}

fn subtypes(items: &[usize]) -> Value {
    items
        .iter()
        .map(|&item| json!({"item": item, "subtype": SUBTYPES[item - 1]}))
        .collect()
}

/// One ABN's reading of the copy; `old` is its age where that is over
/// `MAX_AGE_DAYS`, with the check date.
fn lookup(register: &Register, at: usize, abn: &str, old: Option<(i64, &str)>) -> Value {
    let date = &register.snapshot_date;
    let (verb, when, now, absent) = match old {
        Some((age, as_at)) => {
            let now = format!(
                " The current position is not assessed: check the ACNC Charity Register, {REGISTER}."
            );
            let absent = format!(".{now}");
            (
                "was",
                format!("{date}, {age} days before {as_at}"),
                now,
                absent,
            )
        }
        None => {
            let absent = ": check the ACNC Charity Register.".to_string();
            ("is", date.clone(), String::new(), absent)
        }
    };
    let spaced = format!("{} {} {} {}", &abn[..2], &abn[2..5], &abn[5..8], &abn[8..]);
    let mut out = match register.entries.binary_search_by(|e| e.0.as_str().cmp(abn)) {
        Ok(found) => {
            let (_, name, registered, items) = &register.entries[found];
            json!({
                "on_register_snapshot": true,
                "finding": format!("ABN {spaced} ({name}) {verb} on the ACNC register in the data of {when}.{now}"),
                "legal_name": name,
                "registration_date": registered,
                "subtypes": subtypes(items),
            })
        }
        Err(_) => json!({
            "on_register_snapshot": false,
            "finding": format!("ABN {spaced} {verb} not on the ACNC register in the data of {when}. That does not establish that the entity is not a registered charity{absent}"),
        }),
    };
    let object = out.as_object_mut().expect("an object");
    object.insert("index".into(), json!(at));
    object.insert("abn".into(), json!(abn));
    object.insert("snapshot_date".into(), json!(date));
    object.insert("limits".into(), json!(LIMITS));
    if let Some((age, _)) = old {
        object.insert("copy_age_days".into(), json!(age));
        object.insert("current_position".into(), json!("not assessed"));
        object.insert("register_url".into(), json!(REGISTER));
    }
    out
}

/// `charity-check`: `{"abns": [...], "as_at": "YYYY-MM-DD"}` gives each ABN's
/// reading of the register copy, in order.
pub fn check(v: &Value) -> Result<Value, Refusal> {
    check_with(register(), v)
}

pub(crate) fn check_with(register: &Register, v: &Value) -> Result<Value, Refusal> {
    let (abns, as_at) = read_input(v)?;
    let age = age_on(register, &as_at)?;
    let old = (age > MAX_AGE_DAYS).then_some((age, as_at.as_str()));
    let results: Vec<Value> = abns
        .iter()
        .enumerate()
        .map(|(at, abn)| lookup(register, at, abn, old))
        .collect();
    let header = &register.header;
    let snapshot = &register.snapshot_date;
    let mut warnings: Vec<String> = Vec::from(WARNINGS.map(String::from));
    if old.is_some() {
        warnings.insert(0, format!("The register copy is of {snapshot}, {age} days before as_at {as_at}. It shows that date only; the current position is not assessed. Check the ACNC Charity Register, {REGISTER}."));
    }
    Ok(json!({
        "ok": true,
        "engine": "australian-tax-calculators",
        "engine_version": engine::VERSION,
        "calculation": "charity_check",
        "as_at": as_at,
        "data": {
            "source": header["source"],
            "source_url": DATASET,
            "resource_url": header["resource_url"],
            "last_modified": header["last_modified"],
            "snapshot_date": snapshot,
            "answers_until": stale_after(register),
            "csv_sha256": header["csv_sha256"],
            "charities": register.entries.len(),
            "licence": header["licence"],
            "licence_url": LICENCE_URL,
            "copyright": header["copyright"],
            "attribution": header["attribution"],
            "changes": header["changes"],
        },
        "charities": results,
        "scope": SCOPE,
        "limits": LIMITS,
        "sources": SOURCES,
        "source_checked": "2026-11-24",
        "warnings": warnings,
    }))
}

#[cfg(test)]
mod tests;
