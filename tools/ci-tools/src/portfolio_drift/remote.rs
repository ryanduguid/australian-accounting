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
use crate::indexation_drift::HttpFetcher;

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
pub const OZFPA_HOLIDAYS_URL: &str =
    "https://raw.githubusercontent.com/ryanduguid/OzFPA/main/pyfpa/au/data/public_holidays.yaml";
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
        "super-guarantee",
        "period_start",
        "2025-07-01",
        "general_sg_rate_percent",
        "super-guarantee-rate-2026-27",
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
}

fn yaml_rate(text: &str, from: &str) -> Option<String> {
    let mut matched = false;
    for raw in text.lines() {
        let line = raw.split_once('#').map_or(raw, |(l, _)| l).trim();
        if let Some(rest) = line.strip_prefix("- from:") {
            matched = rest.trim() == from;
        } else if matched && let Some(rest) = line.strip_prefix("rate:") {
            return scale_100(rest.trim());
        } else if line.starts_with("- ") {
            matched = false;
        }
    }
    None
}

fn yaml_scalar(text: &str, key: &str) -> Option<String> {
    let prefix = format!("{key}:");
    text.lines()
        .filter(|raw| !raw.starts_with([' ', '\t']))
        .map(|raw| raw.split_once('#').map_or(raw, |(l, _)| l).trim())
        .find_map(|line| line.strip_prefix(&prefix))
        .and_then(|rest| norm_decimal(rest.trim()))
}

fn yaml_holidays(text: &str) -> Option<BTreeSet<String>> {
    let (mut found, mut in_block, mut days) = (false, false, BTreeSet::new());
    for raw in text.lines() {
        let line = raw.split_once('#').map_or(raw, |(l, _)| l);
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if !line.starts_with([' ', '\t']) {
            in_block = trimmed == "holidays:";
            found |= in_block;
        } else if in_block && let Some((day, _)) = trimmed.split_once(':') {
            days.insert(day.trim().to_owned());
        }
    }
    found.then_some(days)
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
        let sg = yaml_rate(&b, "2025-07-01");
        check_eq(
            out,
            "OzFPA super_guarantee.yaml 2025-07-01",
            sg,
            c.get("super-guarantee-rate-2026-27"),
        );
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
    if let Some(b) = fetch(f, OZFPA_HOLIDAYS_URL, ACCEPT, out) {
        let Some(days) = yaml_holidays(&b) else {
            out.push("OzFPA public_holidays.yaml: missing holidays section".into());
            return;
        };
        for day in &c.unresolved_days {
            if days.contains(day) {
                out.push(format!(
                    "OzFPA public_holidays.yaml lists unresolved day {day}"
                ));
            }
        }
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
    let idx = ozzit_list(text, "CapYears")?
        .iter()
        .position(|y| y == year)?;
    ozzit_list(text, "CapAmounts")?
        .get(idx)
        .and_then(|v| norm_decimal(v))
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
        check_eq(out, label, cap(&b, regex).and_then(scale_100), c.get(id));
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
