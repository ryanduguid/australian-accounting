// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Export a completed due-dates result without guessing dates for UNKNOWN rows.
use crate::holidays::parse_date;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::fmt::Write;

pub(super) fn evaluate(input: &Value) -> Result<Value, String> {
    let fields = input.as_object().ok_or("expected a to-ics object")?;
    if fields
        .keys()
        .any(|key| !matches!(key.as_str(), "result" | "uid_scope"))
    {
        return Err("to-ics expects result and optional uid_scope".into());
    }
    let scope = match fields.get("uid_scope") {
        None => "",
        Some(value) => value.as_str().ok_or("uid_scope must be text")?,
    };
    Ok(json!(to_ics(&input["result"], scope)?))
}

/// A calendar can be absent. Unresolved rows borrow the original evidence.
#[derive(Debug, serde::Serialize)]
pub struct CalendarExport<'a> {
    pub ics: Option<String>,
    pub unknown: Vec<&'a Value>,
}

/// Return iCalendar text and the unresolved rows of a `due-dates` result.
/// Use a distinct, stable scope per calendar owner. Only its digest enters the file.
/// This formats an existing result. It does not verify or recalculate the dates.
pub fn to_ics<'a>(result: &'a Value, uid_scope: &str) -> Result<CalendarExport<'a>, String> {
    let rows = result["obligations"]
        .as_array()
        // At most 12 reporting periods, each with a lodgment and a separate payment.
        .filter(|rows| (1..=24).contains(&rows.len()))
        .ok_or("expected obligations from a due-dates result")?;
    let mut unknown = Vec::new();
    let mut names = Vec::new();
    let mut seen = HashSet::with_capacity(rows.len());
    let has_events = result["counts"]["DETERMINED"] != 0;
    for row in rows {
        let label = field(row, "obligation")?;
        let kind = super::choice(row, "kind", &["lodgment", "payment", "concession"])?;
        if !seen.insert((field(row, "period")?, kind)) {
            return Err("duplicate period and kind".into());
        }
        match row["status"].as_str() {
            Some("UNKNOWN") if row["due_date"].is_null() => {
                unknown.push(row);
                if has_events {
                    names.push(format!("{label} ({kind})"));
                }
            }
            Some("DETERMINED") => (),
            _ => return Err("expected DETERMINED or an undated UNKNOWN row".into()),
        }
    }
    if result["counts"]["DETERMINED"] != rows.len() - unknown.len()
        || result["counts"]["UNKNOWN"] != unknown.len()
    {
        return Err("obligation counts disagree with the rows".into());
    }
    let ics = if unknown.len() == rows.len() {
        None
    } else {
        Some(calendar(result, rows, &names, uid_scope)?)
    };
    Ok(CalendarExport { ics, unknown })
}

fn field<'a>(object: &'a Value, name: &str) -> Result<&'a str, String> {
    object[name]
        .as_str()
        .ok_or_else(|| format!("{name} must be text"))
}

fn calendar(
    result: &Value,
    rows: &[Value],
    names: &[String],
    scope: &str,
) -> Result<String, String> {
    let prefix = uid_prefix(&result["request"], scope)?;
    let warnings = result["warnings"].as_array().ok_or("expected warnings")?;
    let warning = warnings
        .first()
        .map(|v| v.as_str().ok_or("expected a text warning"))
        .transpose()?;
    let mut out = String::from(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Ryan Duguid//lodgment-calendar//EN\r\nCALSCALE:GREGORIAN\r\n",
    );
    if !names.is_empty() {
        let missing = format!("UNKNOWN and not in this calendar: {}", names.join("; "));
        text_line(&mut out, "DESCRIPTION:", &missing)?;
    }
    for row in rows.iter().filter(|r| r["status"] == "DETERMINED") {
        event(&mut out, row, warning, &prefix)?;
    }
    out.push_str("END:VCALENDAR\r\n");
    Ok(out)
}

fn event(
    out: &mut String,
    row: &Value,
    warning: Option<&str>,
    prefix: &Sha256,
) -> Result<(), String> {
    let due = parse_date(&row["due_date"], "due_date")?;
    let end = due
        .tomorrow()
        .map_err(|_| "event end exceeds the calendar")?;
    let checked = parse_date(&row["source_checked"], "source_checked")?;
    out.push_str("BEGIN:VEVENT\r\n");
    fold(out, &uid(prefix.clone(), row));
    write!(
        out,
        "DTSTAMP:{}T000000Z\r\nDTSTART;VALUE=DATE:{}\r\nDTEND;VALUE=DATE:{}\r\n",
        checked.strftime("%Y%m%d"),
        due.strftime("%Y%m%d"),
        end.strftime("%Y%m%d")
    )
    .unwrap();
    let title = format!("{}: {}", field(row, "obligation")?, field(row, "kind")?);
    text_line(out, "SUMMARY:", &title)?;
    text_line(out, "DESCRIPTION:", &description(row, warning)?)?;
    out.push_str("END:VEVENT\r\n");
    Ok(())
}

fn description(row: &Value, warning: Option<&str>) -> Result<String, String> {
    let nominal = parse_date(&row["nominal_due_date"], "nominal_due_date")?;
    let mut details = format!(
        "{}\nRule: {}",
        field(row, "summary")?,
        field(row, "rule_id")?
    );
    if row["due_date"] != row["nominal_due_date"] {
        write!(
            details,
            "\nRule's date before the next-business-day roll: {nominal}"
        )
        .unwrap();
    }
    write!(
        details,
        "\nSource: {}, {}\nSource checked: {}",
        field(row, "source_provision")?,
        field(row, "source_url")?,
        field(row, "source_checked")?
    )
    .unwrap();
    if let Some(warning) = warning {
        details.push('\n');
        details.push_str(warning);
    }
    Ok(details)
}

// Python hashes json.dumps([scope, request, period, kind], sort_keys=True).
// Preserve its spaces and key order. Hash the common prefix once per export.
fn uid_prefix(request: &Value, scope: &str) -> Result<Sha256, String> {
    super::parse_request(request)?;
    let keys = [
        "channel",
        "entity_type",
        "financial_year",
        "obligation",
        "reporting_cycle",
    ];
    if request.as_object().unwrap().len() != keys.len() || request.get("reporting_cycle").is_none()
    {
        return Err("expected the request returned by due-dates".into());
    }
    let fields = keys
        .map(|key| format!("\"{key}\": {}", request[key]))
        .join(", ");
    let mut id = Sha256::new();
    hash_json(&mut id, &format!("[{}, {{{fields}}}, ", json!(scope)));
    Ok(id)
}

fn uid(mut prefix: Sha256, row: &Value) -> String {
    hash_json(&mut prefix, &format!("{}, {}]", row["period"], row["kind"]));
    let mut line = String::with_capacity(86);
    line.push_str("UID:");
    for byte in prefix.finalize() {
        write!(line, "{byte:02x}").unwrap();
    }
    line.push_str("@lodgment-calendar");
    line
}

// serde_json has already escaped quotes, backslashes and control characters.
// Python additionally quotes DEL and non-ASCII characters as UTF-16 escapes.
fn hash_json(hash: &mut Sha256, json: &str) {
    let mut rest = json;
    while let Some(i) = rest.find(|c: char| c >= '\u{7f}') {
        hash.update(&rest.as_bytes()[..i]);
        let c = rest[i..].chars().next().unwrap();
        for unit in c.encode_utf16(&mut [0; 2]) {
            hash.update(format!("\\u{unit:04x}"));
        }
        rest = &rest[i + c.len_utf8()..];
    }
    hash.update(rest);
}

// RFC 5545 sections 3.3.11 and 3.1. Escape TEXT before folding the full property.
fn text_line(out: &mut String, name: &str, value: &str) -> Result<(), String> {
    let mut line = String::from(name);
    let mut chars = value.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\r' => {
                chars.next_if_eq(&'\n');
                line.push_str("\\n");
            }
            '\n' => line.push_str("\\n"),
            c if c.is_ascii_control() && c != '\t' => {
                return Err("invalid control character in calendar text".into());
            }
            '\\' | ',' | ';' => {
                line.push('\\');
                line.push(c);
            }
            _ => line.push(c),
        }
    }
    fold(out, &line);
    Ok(())
}

fn fold(out: &mut String, mut line: &str) {
    let mut limit = 75;
    while line.len() > limit {
        let split = line.floor_char_boundary(limit);
        out.push_str(&line[..split]);
        out.push_str("\r\n ");
        line = &line[split..];
        limit = 74; // The continuation space counts towards the 75 octets.
    }
    out.push_str(line);
    out.push_str("\r\n");
}
