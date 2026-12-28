// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Remote file checks across the 5 sibling repositories that hold structured
//! tax-rate data.

use std::collections::BTreeSet;
use std::sync::LazyLock;

use regex::Regex;
use serde_json::Value;

use super::{CanonicalFacts, GIC_ID, GIC_QUARTER_START, json_decimal, norm_decimal, scale_100};
use crate::date;
use crate::indexation_drift::HttpFetcher;

const SG_AS_OF: &str = "2026-07-01";

pub const SKILLS_PENALTIES_URL: &str = "https://raw.githubusercontent.com/ryanduguid/australian-accounting-skills/main/.claude/skills/au-ato-penalties-interest/sources.json";
pub const SKILLS_CAPS_URL: &str = "https://raw.githubusercontent.com/ryanduguid/australian-accounting-skills/main/.claude/skills/au-super-contribution-caps/sources.json";
pub const SKILLS_CAR_URL: &str = "https://raw.githubusercontent.com/ryanduguid/australian-accounting-skills/main/.claude/skills/au-car-expenses/sources.json";
pub const SITE_RATES_URL: &str =
    "https://raw.githubusercontent.com/ryanduguid/ryanduguid.github.io/main/rates/rates.json";
pub const OZFPA_GIC_URL: &str =
    "https://raw.githubusercontent.com/ryanduguid/OzFPA/main/pyfpa/au/data/gic.yaml";
pub const OZFPA_SG_URL: &str =
    "https://raw.githubusercontent.com/ryanduguid/OzFPA/main/pyfpa/au/data/super_guarantee.yaml";
pub const OZFPA_GST_URL: &str =
    "https://raw.githubusercontent.com/ryanduguid/OzFPA/main/pyfpa/au/data/gst_bas.yaml";
pub const OZZIT_FINANCIAL_URL: &str =
    "https://raw.githubusercontent.com/ryanduguid/Ozzit/main/src/Financial.txt";
pub const ARP_PAYROLL_URL: &str = "https://raw.githubusercontent.com/ryanduguid/accounting-review-pipeline/main/packages/monthly-close-control-plane/src/payroll.rs";

fn re(pattern: &str) -> Regex {
    Regex::new(pattern).expect("valid static regex")
}

static RE_Q_PCT: LazyLock<Regex> =
    LazyLock::new(|| re(r"January to March 2027 ([0-9]+(?:\.[0-9]+)?)%"));
static RE_PENALTY: LazyLock<Regex> =
    LazyLock::new(|| re(r"\$([0-9,]+(?:\.[0-9]+)?) on or after 1 July 2026"));
static RE_CONC: LazyLock<Regex> =
    LazyLock::new(|| re(r"Concessional cap \$([0-9,]+) from 1 July 2026"));
static RE_NON_CONC: LazyLock<Regex> =
    LazyLock::new(|| re(r"Non-concessional cap \$([0-9,]+) for 2026-27"));
static RE_CPK: LazyLock<Regex> =
    LazyLock::new(|| re(r"([0-9]+(?:\.[0-9]+)?) cents per kilometre for 2026-27"));
static RE_OZZIT_FBT: LazyLock<Regex> =
    LazyLock::new(|| re(r"(?m)^\s*FBT,\s*([0-9]+(?:\.[0-9]+)?),"));
static RE_OZZIT_DIV7A: LazyLock<Regex> =
    LazyLock::new(|| re(r"(?m)^\s*Table,.*\{[^}]*\b2027,([0-9]+(?:\.[0-9]+)?)"));
static RE_OZZIT_MED: LazyLock<Regex> =
    LazyLock::new(|| re(r"TaxableIncome\s*\*\s*([0-9]+(?:\.[0-9]+)?)"));
static RE_ARP_SG: LazyLock<Regex> =
    LazyLock::new(|| re(r#"(?m)^const SG_PERCENT: &str = "([0-9]+(?:\.[0-9]+)?)";\r?$"#));
static RE_ARP_MAX: LazyLock<Regex> =
    LazyLock::new(|| re(r#"(?m)^const MAXIMUM_BASE: &str = "([0-9,]+(?:\.[0-9]+)?)";\r?$"#));

fn fetch(f: &dyn HttpFetcher, url: &str, accept: &str, out: &mut Vec<String>) -> Option<String> {
    match f.fetch_text(url, accept) {
        Ok(body) => Some(body),
        Err(err) => {
            out.push(format!("fetch {url}: {err}"));
            None
        }
    }
}

fn fetch_json(f: &dyn HttpFetcher, url: &str, out: &mut Vec<String>) -> Option<Value> {
    let body = fetch(f, url, "application/json", out)?;
    match serde_json::from_str::<Value>(&body) {
        Ok(doc) => Some(doc),
        Err(_) => {
            out.push(format!("{url}: invalid JSON"));
            None
        }
    }
}

fn check_eq(out: &mut Vec<String>, label: &str, got: Option<String>, want: &str) {
    match got {
        None => out.push(format!("{label}: missing or unparseable (expected {want})")),
        Some(actual) if actual != want => {
            out.push(format!("{label}: found {actual}, expected {want}"));
        }
        Some(_) => {}
    }
}

fn cap<'a>(text: &'a str, regex: &Regex) -> Option<&'a str> {
    regex
        .captures(text)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str())
}

fn check_skill(out: &mut Vec<String>, doc: &Value, spec: (&str, &str, &Regex), want: &str) {
    let got = doc
        .get("sources")
        .and_then(Value::as_array)
        .and_then(|arr| {
            arr.iter()
                .find(|e| e.get("title").and_then(Value::as_str) == Some(spec.1))
        })
        .and_then(|e| e.get("fact"))
        .and_then(Value::as_str)
        .and_then(|fact| cap(fact, spec.2))
        .and_then(norm_decimal);
    check_eq(out, spec.0, got, want);
}

fn check_skill_penalties(f: &dyn HttpFetcher, c: &CanonicalFacts, out: &mut Vec<String>) {
    let Some(d) = fetch_json(f, SKILLS_PENALTIES_URL, out) else {
        return;
    };
    check_skill(
        out,
        &d,
        (
            "australian-accounting-skills GIC Jan-Mar 2027",
            "ATO: General interest charge (GIC) rates",
            &RE_Q_PCT,
        ),
        &c.gic_pct,
    );
    check_skill(
        out,
        &d,
        (
            "australian-accounting-skills SIC Jan-Mar 2027",
            "ATO: Shortfall interest charge (SIC) rates",
            &RE_Q_PCT,
        ),
        &c.sic_pct,
    );
    check_skill(
        out,
        &d,
        (
            "australian-accounting-skills penalty unit",
            "ATO: Penalty units",
            &RE_PENALTY,
        ),
        c.get("commonwealth-penalty-unit-2026-27"),
    );
}

fn check_skills(f: &dyn HttpFetcher, c: &CanonicalFacts, out: &mut Vec<String>) {
    check_skill_penalties(f, c, out);
    if let Some(d) = fetch_json(f, SKILLS_CAPS_URL, out) {
        check_skill(
            out,
            &d,
            (
                "australian-accounting-skills concessional cap",
                "ATO: Concessional contributions cap",
                &RE_CONC,
            ),
            c.get("concessional-cap-2026-27"),
        );
        check_skill(
            out,
            &d,
            (
                "australian-accounting-skills non-concessional cap",
                "ATO: Non-concessional contributions cap",
                &RE_NON_CONC,
            ),
            c.get("non-concessional-cap-2026-27"),
        );
    }
    if let Some(d) = fetch_json(f, SKILLS_CAR_URL, out) {
        check_skill(
            out,
            &d,
            (
                "australian-accounting-skills cents per km",
                "ATO: Cents per kilometre method",
                &RE_CPK,
            ),
            c.get("cents-per-km-2026-27"),
        );
    }
}

fn unique_cap<'a>(text: &'a str, regex: &Regex) -> Option<&'a str> {
    let mut iter = regex.captures_iter(text);
    let first = iter.next()?.get(1)?.as_str();
    iter.next().is_none().then_some(first)
}

fn site_sg_rate(tables: &[Value]) -> Option<String> {
    let as_of = date(SG_AS_OF).expect("valid SG_AS_OF");
    tables
        .iter()
        .find(|t| t.get("table").and_then(Value::as_str) == Some("super-guarantee"))
        .and_then(|t| t.get("rows"))
        .and_then(Value::as_array)?
        .iter()
        .filter_map(|r| {
            let start = r.get("period_start").and_then(Value::as_str)?;
            let parsed = date(start).ok()?;
            (parsed <= as_of).then_some((parsed, r.get("general_sg_rate_percent")?))
        })
        .max_by_key(|(parsed, _)| *parsed)
        .and_then(|(_, val)| json_decimal(val))
}

fn check_site_row(
    out: &mut Vec<String>,
    tables: &[Value],
    row_spec: (&str, &str, &str, &str),
    want: &str,
) {
    let (table, key, at, field) = row_spec;
    let got = tables
        .iter()
        .find(|t| t.get("table").and_then(Value::as_str) == Some(table))
        .and_then(|t| t.get("rows"))
        .and_then(Value::as_array)
        .and_then(|rs| {
            rs.iter()
                .find(|r| r.get(key).and_then(Value::as_str) == Some(at))
        })
        .and_then(|r| r.get(field))
        .and_then(json_decimal);
    check_eq(
        out,
        &format!("ryanduguid.github.io {table}.{field}"),
        got,
        want,
    );
}

const SITE_SPECS: &[(&str, &str, &str, &str, &str)] = &[
    (
        "general-interest-charge",
        "quarter_start",
        GIC_QUARTER_START,
        "annual_rate_percent",
        GIC_ID,
    ),
    (
        "maximum-contribution-base",
        "income_year",
        "2026-27",
        "maximum_contribution_base",
        "sg-maximum-contribution-base-2026-27",
    ),
    (
        "fbt-rate",
        "fbt_year_ending",
        "2027-03-31",
        "fbt_rate_percent",
        "fbt-rate",
    ),
    (
        "fbt-rate",
        "fbt_year_ending",
        "2027-03-31",
        "type_1_gross_up",
        "fbt-type-1-gross-up-rate",
    ),
    (
        "fbt-rate",
        "fbt_year_ending",
        "2027-03-31",
        "type_2_gross_up",
        "fbt-type-2-gross-up-rate",
    ),
    (
        "div7a-benchmark-rate",
        "income_year",
        "2026-27",
        "benchmark_rate_percent",
        "div7a-benchmark-rate-2026-27",
    ),
    (
        "car-limit",
        "income_year",
        "2026-27",
        "car_limit",
        "car-limit-2026-27",
    ),
    (
        "cents-per-kilometre",
        "income_year",
        "2026-27",
        "cents_per_km",
        "cents-per-km-2026-27",
    ),
];

fn check_site(f: &dyn HttpFetcher, c: &CanonicalFacts, out: &mut Vec<String>) {
    let Some(doc) = fetch_json(f, SITE_RATES_URL, out) else {
        return;
    };
    let Some(ts) = doc.get("tables").and_then(Value::as_array) else {
        out.push(format!("{SITE_RATES_URL}: missing tables array"));
        return;
    };
    for &(table, key, at, field, id) in SITE_SPECS {
        check_site_row(out, ts, (table, key, at, field), c.get(id));
    }
    check_eq(
        out,
        "ryanduguid.github.io super-guarantee.general_sg_rate_percent",
        site_sg_rate(ts),
        c.get("super-guarantee-rate-2026-27"),
    );
}

fn yaml_schedule_entries(text: &str) -> Vec<(String, String)> {
    let (mut in_sched, mut cur_from, mut rows) = (false, None, Vec::new());
    for raw in text.lines() {
        let line = raw.split_once('#').map_or(raw, |(l, _)| l);
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if !line.starts_with([' ', '\t']) {
            in_sched = trimmed == "schedule:";
            cur_from = None;
        } else if in_sched {
            if let Some(rest) = trimmed.strip_prefix("- from:") {
                cur_from = Some(rest.trim().to_owned());
            } else if let Some(rest) = trimmed.strip_prefix("rate:")
                && let Some(from) = cur_from.take()
            {
                rows.push((from, rest.trim().to_owned()));
            } else if trimmed.starts_with("- ") {
                cur_from = None;
            }
        }
    }
    rows
}

fn yaml_rate(text: &str, from: &str) -> Option<String> {
    yaml_schedule_entries(text)
        .into_iter()
        .find(|(d, _)| d == from)
        .and_then(|(_, r)| scale_100(&r))
}

fn yaml_sg_rate(text: &str, as_of: &str) -> Option<String> {
    let limit = date(as_of).expect("valid SG_AS_OF");
    yaml_schedule_entries(text)
        .into_iter()
        .filter_map(|(d, r)| {
            let parsed = date(&d).ok()?;
            (parsed <= limit).then_some((parsed, r))
        })
        .max_by_key(|(parsed, _)| *parsed)
        .and_then(|(_, r)| scale_100(&r))
}

fn yaml_scalar(text: &str, key: &str) -> Option<String> {
    let prefix = format!("{key}:");
    text.lines()
        .filter(|raw| !raw.starts_with([' ', '\t']))
        .map(|raw| raw.split_once('#').map_or(raw, |(l, _)| l).trim())
        .find_map(|line| line.strip_prefix(&prefix))
        .and_then(|rest| norm_decimal(rest.trim()))
}

fn strip_matching_quotes(s: &str) -> &str {
    if s.len() >= 2
        && ((s.starts_with('"') && s.ends_with('"')) || (s.starts_with('\'') && s.ends_with('\'')))
    {
        &s[1..s.len() - 1]
    } else {
        s
    }
}

fn yaml_unresolved_days(text: &str) -> Option<BTreeSet<&str>> {
    let (mut in_block, mut days) = (false, BTreeSet::new());
    let mut child_indent = None;
    for raw in text.lines() {
        let line = raw.split_once('#').map_or(raw, |(l, _)| l);
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let indent = line.len() - line.trim_start().len();
        if indent == 0 {
            in_block = trimmed == "unresolved_business_days:";
            child_indent = None;
        } else if in_block
            && indent == *child_indent.get_or_insert(indent)
            && !trimmed.starts_with('-')
            && let Some((key, _)) = trimmed.split_once(':')
        {
            let day = strip_matching_quotes(key.trim());
            if date(day).is_ok() {
                days.insert(day);
            }
        }
    }
    (!days.is_empty()).then_some(days)
}

fn check_ozfpa_unresolved_days(text: &str, c: &CanonicalFacts, out: &mut Vec<String>) {
    let Some(days) = yaml_unresolved_days(text) else {
        out.push(
            "OzFPA super_guarantee.yaml: missing unresolved_business_days or no valid dates".into(),
        );
        return;
    };
    for day in &c.unresolved_days {
        if !days.contains(day.as_str()) {
            out.push(format!(
                "OzFPA super_guarantee.yaml: unresolved day {day} missing from unresolved_business_days"
            ));
        }
    }
}

fn check_ozfpa(f: &dyn HttpFetcher, c: &CanonicalFacts, out: &mut Vec<String>) {
    const ACCEPT: &str = "text/yaml, text/plain";
    if let Some(b) = fetch(f, OZFPA_GIC_URL, ACCEPT, out) {
        check_eq(
            out,
            "OzFPA gic.yaml 2027-01-01",
            yaml_rate(&b, GIC_QUARTER_START),
            c.get(GIC_ID),
        );
    }
    if let Some(b) = fetch(f, OZFPA_SG_URL, ACCEPT, out) {
        check_eq(
            out,
            "OzFPA super_guarantee.yaml 2026-07-01",
            yaml_sg_rate(&b, SG_AS_OF),
            c.get("super-guarantee-rate-2026-27"),
        );
        check_ozfpa_unresolved_days(&b, c, out);
    }
    if let Some(b) = fetch(f, OZFPA_GST_URL, ACCEPT, out) {
        let r1 = yaml_scalar(&b, "registration_threshold");
        let r2 = yaml_scalar(&b, "registration_threshold_nonprofit");
        check_eq(
            out,
            "OzFPA gst_bas.yaml registration_threshold",
            r1,
            c.get("gst-registration-threshold"),
        );
        check_eq(
            out,
            "OzFPA gst_bas.yaml registration_threshold_nonprofit",
            r2,
            c.get("gst-registration-threshold-non-profit"),
        );
    }
}

fn ozzit_list(text: &str, name: &str) -> Option<Vec<String>> {
    let prefix = format!("{name},");
    let (_, after) = text
        .lines()
        .find(|l| l.trim_start().starts_with(&prefix))?
        .split_once('{')?;
    let (inner, _) = after.split_once('}')?;
    Some(inner.split(';').map(|s| s.trim().to_owned()).collect())
}

fn ozzit_cap(text: &str, year: &str) -> Option<String> {
    let years = ozzit_list(text, "CapYears")?;
    let amounts = ozzit_list(text, "CapAmounts")?;
    if years.len() != amounts.len() {
        return None;
    }
    let idx = years.iter().position(|y| y == year)?;
    norm_decimal(&amounts[idx])
}

fn check_ozzit(f: &dyn HttpFetcher, c: &CanonicalFacts, out: &mut Vec<String>) {
    let Some(b) = fetch(f, OZZIT_FINANCIAL_URL, "text/plain", out) else {
        return;
    };
    let cap_v = ozzit_cap(&b, "2027");
    check_eq(
        out,
        "Ozzit Financial.txt concessional cap 2027",
        cap_v,
        c.get("concessional-cap-2026-27"),
    );
    for (label, regex, id) in [
        ("Ozzit Financial.txt FBT rate", &*RE_OZZIT_FBT, "fbt-rate"),
        (
            "Ozzit Financial.txt Div7A 2027",
            &*RE_OZZIT_DIV7A,
            "div7a-benchmark-rate-2026-27",
        ),
        (
            "Ozzit Financial.txt Medicare levy",
            &*RE_OZZIT_MED,
            "medicare-levy-rate",
        ),
    ] {
        check_eq(
            out,
            label,
            unique_cap(&b, regex).and_then(scale_100),
            c.get(id),
        );
    }
}

fn check_arp(f: &dyn HttpFetcher, c: &CanonicalFacts, out: &mut Vec<String>) {
    let Some(b) = fetch(f, ARP_PAYROLL_URL, "text/plain", out) else {
        return;
    };
    let sg = cap(&b, &RE_ARP_SG).and_then(scale_100);
    let base = cap(&b, &RE_ARP_MAX).and_then(norm_decimal);
    check_eq(
        out,
        "accounting-review-pipeline payroll.rs SG_PERCENT",
        sg,
        c.get("super-guarantee-rate-2026-27"),
    );
    check_eq(
        out,
        "accounting-review-pipeline payroll.rs MAXIMUM_BASE",
        base,
        c.get("sg-maximum-contribution-base-2026-27"),
    );
}

pub(super) fn check_all(f: &dyn HttpFetcher, c: &CanonicalFacts, out: &mut Vec<String>) {
    check_skills(f, c, out);
    check_site(f, c, out);
    check_ozfpa(f, c, out);
    check_ozzit(f, c, out);
    check_arp(f, c, out);
}
