// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Weekly cross-repo tax-fact drift check.
//!
//! Loads canonical facts from `packages/au-tax-rates-data/data/`,
//! `packages/australian-tax-calculators/src/engine/ato_interest_penalties/rates.rs`
//! and `packages/payday-super-checker/data/business_days.json`, verifies that
//! every `income_year` record family covers the current Australian income year
//! (apart from [`ANNUAL_EXCEPTIONS`] before their review date), and unless
//! `--offline` is set compares those facts against the 5 sibling repositories
//! holding structured rate data. [`NO_RATE_TABLE_REPOS`] lists the 2 portfolio
//! repositories that hold no structured rate tables.

mod remote;

use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;

use chrono::{Datelike, NaiveDate};
use serde_json::Value;

use crate::date;
use crate::indexation_drift::{DriftContext, ParsedArgs, family_key, parse_drift_args};
use crate::sync_rates::{list_json_paths, path_err, read_file_bytes};

pub use remote::{
    ARP_PAYROLL_URL, OZFPA_GIC_URL, OZFPA_GST_URL, OZFPA_HOLIDAYS_URL, OZFPA_SG_URL,
    OZZIT_FINANCIAL_URL, SITE_RATES_URL, SKILLS_CAPS_URL, SKILLS_CAR_URL, SKILLS_PENALTIES_URL,
};

const USAGE: &str = "usage: ci-tools portfolio-drift [--offline] [--today YYYY-MM-DD] [--help]";
const RATE_DATA_DIR: &str = "packages/au-tax-rates-data/data";
const RATES_RS_PATH: &str =
    "packages/australian-tax-calculators/src/engine/ato_interest_penalties/rates.rs";
const BUSINESS_DAYS_PATH: &str = "packages/payday-super-checker/data/business_days.json";
const GIC_ID: &str = "gic-annual-rate-jan-mar-2027";
const GIC_QUARTER_START: &str = "2027-01-01";

/// Portfolio repositories that hold no structured rate tables.
pub const NO_RATE_TABLE_REPOS: [&str; 2] = ["DrDebits", "PaulGoodman"];

/// A documented exception for an `income_year` family still on a prior year.
pub struct AnnualException {
    pub family: &'static str,
    pub reason: &'static str,
    pub review_by: &'static str,
}

/// The 4 `2025-26` families permitted until their scheduled review dates.
pub const ANNUAL_EXCEPTIONS: &[AnnualException] = &[
    AnnualException {
        family: "foreign-resident-tax-rates",
        reason: "ATO page listed no 2026-27 table at retrieval",
        review_by: "2027-07-01",
    },
    AnnualException {
        family: "help-indexation-rate",
        reason: "annual indexation applies 1 June each year (lower of CPI and WPI)",
        review_by: "2027-06-01",
    },
    AnnualException {
        family: "medicare-low-income-lower-threshold",
        reason: "Act No. 58 of 2026 sets threshold for 2025-26 and later years",
        review_by: "2027-05-15",
    },
    AnnualException {
        family: "medicare-low-income-upper-threshold",
        reason: "Act No. 58 of 2026 sets threshold for 2025-26 and later years",
        review_by: "2027-05-15",
    },
];

const REQUIRED_CANONICAL_IDS: &[&str] = &[
    GIC_ID,
    "super-guarantee-rate-2026-27",
    "sg-maximum-contribution-base-2026-27",
    "concessional-cap-2026-27",
    "non-concessional-cap-2026-27",
    "commonwealth-penalty-unit-2026-27",
    "fbt-rate",
    "fbt-type-1-gross-up-rate",
    "fbt-type-2-gross-up-rate",
    "div7a-benchmark-rate-2026-27",
    "car-limit-2026-27",
    "cents-per-km-2026-27",
    "medicare-levy-rate",
    "gst-registration-threshold",
    "gst-registration-threshold-non-profit",
];

pub(crate) struct CanonicalFacts {
    pub(crate) values: BTreeMap<String, String>,
    pub(crate) gic_pct: String,
    pub(crate) sic_pct: String,
    pub(crate) unresolved_days: Vec<String>,
}

impl CanonicalFacts {
    pub(crate) fn get(&self, id: &str) -> &str {
        self.values[id].as_str()
    }
}

/// Normalise an unsigned decimal literal without floating-point conversion.
#[must_use]
pub fn norm_decimal(raw: &str) -> Option<String> {
    let s = raw.trim();
    if s.is_empty() || s.starts_with('.') || s.ends_with('.') {
        return None;
    }
    let (whole, frac) = s.split_once('.').unwrap_or((s, ""));
    let whole_ok = if whole.contains(',') {
        let mut parts = whole.split(',');
        let first = parts.next().expect("split yields first");
        (1..=3).contains(&first.len())
            && first.bytes().all(|b| b.is_ascii_digit())
            && parts.all(|g| g.len() == 3 && g.bytes().all(|b| b.is_ascii_digit()))
    } else {
        !whole.is_empty() && whole.bytes().all(|b| b.is_ascii_digit())
    };
    if !whole_ok || !frac.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let cleaned = whole.replace(',', "");
    let whole = cleaned.trim_start_matches('0');
    let whole = if whole.is_empty() { "0" } else { whole };
    let frac = frac.trim_end_matches('0');
    if frac.is_empty() {
        Some(whole.to_owned())
    } else {
        Some(format!("{whole}.{frac}"))
    }
}

/// Multiply an unsigned decimal literal by 100 exactly.
#[must_use]
pub fn scale_100(raw: &str) -> Option<String> {
    let norm = norm_decimal(raw)?;
    let (whole, frac) = norm.split_once('.').unwrap_or((&norm, ""));
    let mut chars = frac.chars();
    let d1 = chars.next().unwrap_or('0');
    let d2 = chars.next().unwrap_or('0');
    let rest: String = chars.collect();
    let shifted = if rest.is_empty() {
        format!("{whole}{d1}{d2}")
    } else {
        format!("{whole}{d1}{d2}.{rest}")
    };
    norm_decimal(&shifted)
}

pub(crate) fn json_decimal(val: &Value) -> Option<String> {
    match val {
        Value::String(s) => norm_decimal(s),
        Value::Number(n) => norm_decimal(&n.to_string()),
        _ => None,
    }
}

fn bp_to_pct(bp: u32) -> String {
    norm_decimal(&format!("{}.{:02}", bp / 100, bp % 100)).expect("valid bp decimal")
}

fn parse_income_year(raw: &str) -> Option<u32> {
    let (start_s, end_s) = raw.split_once('-')?;
    if start_s.len() != 4
        || end_s.len() != 2
        || !start_s.bytes().all(|b| b.is_ascii_digit())
        || !end_s.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let start: u32 = start_s.parse().expect("4 ASCII digits");
    let end: u32 = end_s.parse().expect("2 ASCII digits");
    (end == (start + 1) % 100).then_some(start)
}

fn fmt_income_year(start: u32) -> String {
    format!("{start:04}-{:02}", (start + 1) % 100)
}

/// Return the start year of the current Australian income year (July to June).
fn current_income_year_start(today: NaiveDate) -> u32 {
    let year = if today.month() >= 7 {
        today.year()
    } else {
        today.year() - 1
    };
    u32::try_from(year).expect("positive Gregorian year")
}

fn rates_rs_bp(text: &str, name: &str, quarter: &str) -> Result<u32, String> {
    let marker = format!("pub(super) const {name}:");
    let (_, after) = text
        .split_once(&marker)
        .ok_or_else(|| format!("{RATES_RS_PATH}: missing {name} table"))?;
    let body = after.split_once("];").map_or(after, |(b, _)| b);
    let needle = format!("(\"{quarter}\",");
    let (_, rest) = body
        .split_once(&needle)
        .ok_or_else(|| format!("{RATES_RS_PATH}: missing {name} quarter {quarter}"))?;
    let digits = rest
        .trim_start()
        .split_once(')')
        .map_or("", |(d, _)| d.trim());
    digits
        .parse::<u32>()
        .map_err(|_| format!("{RATES_RS_PATH}: invalid {name} bp value {digits:?}"))
}

fn load_unresolved_days(root: &Path) -> Result<Vec<String>, String> {
    let path = root.join(BUSINESS_DAYS_PATH);
    let bytes = read_file_bytes(&path)?;
    let val: Value = serde_json::from_slice(&bytes).map_err(|err| path_err(&path, &err))?;
    let items = val
        .get("unresolved_days")
        .and_then(Value::as_array)
        .ok_or_else(|| format!("{BUSINESS_DAYS_PATH}: missing unresolved_days array"))?;
    let mut days = Vec::with_capacity(items.len());
    for entry in items {
        let raw = entry
            .get("date")
            .and_then(Value::as_str)
            .ok_or_else(|| format!("{BUSINESS_DAYS_PATH}: unresolved_days entry missing date"))?;
        date(raw).map_err(|err| format!("{BUSINESS_DAYS_PATH}: {err}"))?;
        days.push(raw.to_owned());
    }
    if days.is_empty() {
        return Err(format!("{BUSINESS_DAYS_PATH}: unresolved_days is empty"));
    }
    Ok(days)
}

fn check_income_years(
    families: BTreeMap<String, u32>,
    today: NaiveDate,
    findings: &mut Vec<String>,
) {
    let current_fy = current_income_year_start(today);
    for (family, latest) in families {
        if latest >= current_fy {
            continue;
        }
        if let Some(exc) = ANNUAL_EXCEPTIONS.iter().find(|e| e.family == family) {
            let review_by = date(exc.review_by).expect("valid ANNUAL_EXCEPTIONS review_by date");
            if today > review_by {
                findings.push(format!(
                    "annual exception {family} ({}) past review date {}",
                    exc.reason, exc.review_by
                ));
            }
        } else {
            findings.push(format!(
                "income_year family {family} ends at {}, before {}",
                fmt_income_year(latest),
                fmt_income_year(current_fy)
            ));
        }
    }
}

struct LoadedRates {
    values: BTreeMap<String, String>,
    families: BTreeMap<String, u32>,
}

fn record_income_year(
    path: &Path,
    id: &str,
    val: &Value,
    families: &mut BTreeMap<String, u32>,
) -> Result<(), String> {
    let Some(raw_iy) = val.pointer("/period/income_year") else {
        return Ok(());
    };
    let start = raw_iy
        .as_str()
        .and_then(parse_income_year)
        .ok_or_else(|| format!("{}: invalid income_year {raw_iy}", path.display()))?;
    let entry = families.entry(family_key(id)).or_default();
    if start > *entry {
        *entry = start;
    }
    Ok(())
}

fn load_rate_values(root: &Path) -> Result<LoadedRates, String> {
    let dir = root.join(RATE_DATA_DIR);
    let mut values = BTreeMap::new();
    let mut families = BTreeMap::new();
    for path in list_json_paths(&dir)? {
        let bytes = read_file_bytes(&path)?;
        let val: Value = serde_json::from_slice(&bytes).map_err(|err| path_err(&path, &err))?;
        let id = val
            .get("id")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| format!("{}: missing id", path.display()))?;
        if REQUIRED_CANONICAL_IDS.contains(&id) {
            let num = val
                .get("value")
                .and_then(json_decimal)
                .ok_or_else(|| format!("{}: invalid or missing value", path.display()))?;
            if values.insert(id.to_owned(), num).is_some() {
                return Err(format!("{}: duplicate canonical id {id}", path.display()));
            }
        }
        record_income_year(&path, id, &val, &mut families)?;
    }
    for &id in REQUIRED_CANONICAL_IDS {
        if !values.contains_key(id) {
            return Err(format!("missing canonical rate record {id}"));
        }
    }
    Ok(LoadedRates { values, families })
}

fn load_canonical(root: &Path, today: NaiveDate) -> Result<(CanonicalFacts, Vec<String>), String> {
    let loaded = load_rate_values(root)?;
    let mut findings = Vec::new();
    check_income_years(loaded.families, today, &mut findings);
    let rs_path = root.join(RATES_RS_PATH);
    let rs_bytes = read_file_bytes(&rs_path)?;
    let rs_text = String::from_utf8(rs_bytes).map_err(|err| path_err(&rs_path, &err))?;
    let gic_pct = bp_to_pct(rates_rs_bp(&rs_text, "GIC", GIC_QUARTER_START)?);
    let sic_pct = bp_to_pct(rates_rs_bp(&rs_text, "SIC", GIC_QUARTER_START)?);
    if gic_pct != loaded.values[GIC_ID] {
        findings.push(format!(
            "rates.rs GIC {GIC_QUARTER_START} is {gic_pct}, expected {}",
            loaded.values[GIC_ID]
        ));
    }
    let unresolved_days = load_unresolved_days(root)?;
    Ok((
        CanonicalFacts {
            values: loaded.values,
            gic_pct,
            sic_pct,
            unresolved_days,
        },
        findings,
    ))
}

/// Run the cross-repo portfolio drift check; returns 0 clean, 1 drift/error, 2 usage.
pub fn run(
    root: &Path,
    args: &[String],
    ctx: &DriftContext<'_>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> u8 {
    let (offline, today) = match parse_drift_args(args, ctx.default_today, USAGE) {
        Ok(ParsedArgs::Help) => {
            let _ = writeln!(out, "{USAGE}");
            return 0;
        }
        Ok(ParsedArgs::Run { offline, today }) => (offline, today),
        Err(msg) => {
            let _ = writeln!(err, "{msg}");
            return 2;
        }
    };
    let (canonical, mut findings) = match load_canonical(root, today) {
        Ok(loaded) => loaded,
        Err(msg) => {
            let _ = writeln!(err, "portfolio-drift: {msg}");
            return 1;
        }
    };
    let _ = writeln!(
        out,
        "portfolio-drift: loaded {} canonical facts and {} unresolved day(s) ({} repos without rate tables)",
        canonical.values.len(),
        canonical.unresolved_days.len(),
        NO_RATE_TABLE_REPOS.len()
    );
    if !offline {
        remote::check_all(ctx.fetcher, &canonical, &mut findings);
    }
    if findings.is_empty() {
        let _ = writeln!(out, "portfolio-drift: no portfolio tax-fact drift detected");
        0
    } else {
        for line in findings {
            let _ = writeln!(err, "portfolio-drift: {line}");
        }
        1
    }
}
