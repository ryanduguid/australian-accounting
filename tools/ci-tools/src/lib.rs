// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Checks the repository's workflows run.
//!
//! `ci-tools rate-expiry [--today YYYY-MM-DD]
//! [--table business-days|gic|holidays|alcohol-excise|fuel-tax-credits]`
//! warns before a dated table in payday-super-checker, lodgment-calendar or
//! australian-tax-calculators runs out. Past the GIC table's last quarter the
//! engine and the MCP withhold notional earnings and SG charge estimates
//! (src/rates.rs, the stale-GIC refusal). Past the business-day calendar's
//! verified_until, payday-super-checker leaves a line due later unassessed or
//! gives only maximum figures (src/assess.rs, past_horizon). Past the holiday
//! table's COVERS_TO, lodgment-calendar's roll() cannot show a weekday is a
//! business day, so due dates there stay UNKNOWN in the engine and the MCP.
//! Alcohol excise and fuel tax credit rates index by CPI each February and
//! August; alcohol excise periods end on 31 January or 31 July, and fuel tax
//! credit periods end on 31 January or 30 June (with road user charge updates
//! on 1 July) until updated. The ATO
//! publishes the next GIC quarter about four weeks ahead, and each table still
//! needs an update, a component release, an MCP pin bump and an MCP release.
//! The job runs weekly, so failing inside 28 days gives at least 21 days'
//! notice.
//!
//! No component is linked. The GIC table's end is the end of its last quarter,
//! as load_gic() reads it; the business-day calendar's end is its verified_until
//! key, not its last listed holiday; the holiday table's end is its top-level
//! `COVERS_TO = date(year, month, day)` line, read from the source; the alcohol
//! excise and fuel tax credit tables' ends are the latest `to` date in their
//! `periods` arrays.
//!
//! Exit codes: 0 when every table checked has 28 days or more left, 1 when one
//! has fewer or a table cannot be read, 2 for a usage error.
//!
//! `ci-tools release-wheel ARCHIVE SHA256SUMS OUT_DIR` wraps a release archive's
//! executable in a PyPI wheel (module [`wheel`]).
//!
//! `ci-tools orphan-tests` fails on a test file or crate that no workflow step
//! runs (module [`orphans`]). `ci-tools app-ci` selects and gates the
//! application and crate checks (module [`app_ci`]), and `ci-tools
//! select-package` selects an engine's gates (module [`package`]); both read
//! the crates as module [`crates`] lists them. `ci-tools sync-rates` verifies
//! or updates the MCP server's bundled rate copies (module [`sync_rates`]),
//! `ci-tools indexation-drift` checks statutory expiry horizons and live
//! ABS SDMX periods (module [`indexation_drift`]) and `ci-tools portfolio-drift`
//! checks canonical tax facts against sibling repositories (module
//! [`portfolio_drift`]).

pub mod wheel;

pub mod release;

pub mod crates;

pub mod orphans;

pub mod app_ci;

pub mod indexation_drift;

pub mod package;

pub mod portfolio_drift;

pub mod sync_rates;

use std::io::Write;
use std::path::Path;

use jiff::civil::Date;
use serde_json::Value;

/// A table fails the check when fewer days than this are left.
pub const WARN_DAYS: i64 = 28;

const USAGE: &str = concat!(
    "usage: ci-tools rate-expiry [--today YYYY-MM-DD] ",
    "[--table business-days|gic|holidays|alcohol-excise|fuel-tax-credits]",
);

struct Table {
    name: &'static str,
    path: &'static str,
    read_end: fn(&str) -> Result<Date, String>,
    label: &'static str,
    fix: &'static str,
}

/// Checked in this order when no --table is given.
const TABLES: [Table; 5] = [
    Table {
        name: "business-days",
        path: "packages/payday-super-checker/data/business_days.json",
        read_end: business_days_end,
        label: "The payday business-day calendar",
        fix: "Confirm the next whole-of-state public holidays from the official sources \
              {where} lists, add them and move verified_until, then release \
              payday-super-checker and the MCP.",
    },
    Table {
        name: "gic",
        path: "packages/payday-super-checker/data/gic_rates.json",
        read_end: last_known,
        label: "The GIC table",
        fix: "Add the next quarter from the ATO 'General interest charge rates' page to \
              {where}, then release payday-super-checker and the MCP.",
    },
    Table {
        name: "holidays",
        path: "packages/lodgment-calendar/lodgmentcalendar/holidays.py",
        read_end: holidays_end,
        label: "The lodgment calendar's holiday table",
        fix: "Add the next year's whole-of-state holidays from the ATO 'Lodgment and \
              payment dates on weekends or public holidays' page to {where} and move \
              COVERS_TO, then release lodgment-calendar and the MCP.",
    },
    Table {
        name: "alcohol-excise",
        path: "packages/australian-tax-calculators/data/alcohol-excise-rates.json",
        read_end: last_period_end,
        label: "The alcohol excise table",
        fix: "Add the next CPI-indexed excise notice from the ATO 'Excise duty rates for \
              alcohol' page to {where}, then release australian-tax-calculators and the MCP.",
    },
    Table {
        name: "fuel-tax-credits",
        path: "packages/australian-tax-calculators/data/fuel-tax-credit-rates.json",
        read_end: last_period_end,
        label: "The fuel tax credit table",
        fix: "Add the next CPI-indexed period from the ATO 'Fuel tax credit rates - \
              business' page to {where}, then release australian-tax-calculators and the MCP.",
    },
];

enum Stop {
    Help,
    Usage(String),
    Failed(String),
}

/// Runs the command line `args` (without the program name) against the
/// checkout at `root`, using `today` unless --today overrides it. Returns the
/// exit code.
pub fn run(
    args: &[String],
    root: &Path,
    today: Date,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> u8 {
    let result = match args.split_first() {
        Some((command, rest)) if command == "rate-expiry" => {
            parse(rest).and_then(|(when, only)| rate_expiry(root, when.unwrap_or(today), only, out))
        }
        Some((flag, _)) if flag == "-h" || flag == "--help" => Err(Stop::Help),
        Some((command, _)) => Err(Stop::Usage(format!("unknown command: {command}"))),
        None => Err(Stop::Usage("a command is required".into())),
    };
    // A closed stream has nowhere left to report to; the exit code still says it.
    match result {
        Ok(status) => status,
        Err(Stop::Help) => {
            let _ = writeln!(out, "{USAGE}");
            0
        }
        Err(Stop::Usage(why)) => {
            let _ = writeln!(err, "{USAGE}\nci-tools: error: {why}");
            2
        }
        Err(Stop::Failed(why)) => {
            let _ = writeln!(err, "ci-tools: {why}");
            1
        }
    }
}

fn parse(args: &[String]) -> Result<(Option<Date>, Option<&'static Table>), Stop> {
    let (mut today, mut only) = (None, None);
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        // argparse also took `--today=VALUE` and `--table=VALUE`.
        let (flag, inline) = match arg.split_once('=') {
            Some((flag, value)) if flag == "--today" || flag == "--table" => (flag, Some(value)),
            _ => (arg.as_str(), None),
        };
        let mut value = |why: &str| {
            inline
                .or_else(|| args.next().map(String::as_str))
                .ok_or_else(|| Stop::Usage(why.into()))
        };
        match flag {
            "-h" | "--help" => return Err(Stop::Help),
            "--today" => {
                today = Some(date(value("--today needs a date")?).map_err(Stop::Usage)?);
            }
            "--table" => {
                let value = value("--table needs a name")?;
                only = Some(TABLES.iter().find(|t| t.name == value).ok_or_else(|| {
                    Stop::Usage(format!(
                        concat!(
                            "--table: invalid choice: {} ",
                            "(choose from business-days, gic, holidays, ",
                            "alcohol-excise, fuel-tax-credits)",
                        ),
                        value
                    ))
                })?);
            }
            other => return Err(Stop::Usage(format!("unrecognised argument: {other}"))),
        }
    }
    Ok((today, only))
}

fn rate_expiry(
    root: &Path,
    today: Date,
    only: Option<&Table>,
    out: &mut dyn Write,
) -> Result<u8, Stop> {
    let mut status = 0;
    for table in only.map_or(&TABLES[..], std::slice::from_ref) {
        let text = std::fs::read_to_string(root.join(table.path))
            .map_err(|e| Stop::Failed(format!("{}: {e}", table.path)))?;
        let end =
            (table.read_end)(&text).map_err(|e| Stop::Failed(format!("{}: {e}", table.path)))?;
        let left = i64::from(
            today
                .until(end)
                .expect("civil date span fits in days")
                .get_days(),
        );
        let line = if left < WARN_DAYS {
            status = 1;
            format!(
                "::error file={where}::{} ends {end}, {left} day(s) after {today}. {}",
                table.label,
                table.fix.replace("{where}", table.path),
                where = table.path,
            )
        } else {
            format!(
                "{} in {} ends {end}: {left} days left.",
                table.label, table.path
            )
        };
        writeln!(out, "{line}").map_err(|e| Stop::Failed(format!("stdout: {e}")))?;
    }
    Ok(status)
}

/// Exactly 4 digits, '-', 2 digits, '-', 2 digits, as a Python `date`
/// (years 1 to 9999).
pub(crate) fn date(text: &str) -> Result<Date, String> {
    let shaped = text.len() == 10
        && text.bytes().enumerate().all(|(i, b)| match i {
            4 | 7 => b == b'-',
            _ => b.is_ascii_digit(),
        });
    shaped
        .then(|| text.parse::<Date>().ok())
        .flatten()
        .and_then(python_date)
        .ok_or_else(|| format!("{text:?} is not a YYYY-MM-DD date"))
}

fn python_date(date: Date) -> Option<Date> {
    (1..=9999).contains(&date.year()).then_some(date)
}

fn json(text: &str) -> Result<Value, String> {
    serde_json::from_str(text).map_err(|e| format!("not JSON: {e}"))
}

/// The latest `to` date in a JSON object's `key` array.
fn last_to(text: &str, key: &str, item: &str) -> Result<Date, String> {
    json(text)?[key]
        .as_array()
        .ok_or_else(|| format!("no \"{key}\" list"))?
        .iter()
        .try_fold(None::<Date>, |latest, entry| {
            let end = entry["to"]
                .as_str()
                .ok_or_else(|| format!("{item} has no \"to\" date"))
                .and_then(date)?;
            Ok::<_, String>(Some(latest.map_or(end, |prev| prev.max(end))))
        })?
        .ok_or_else(|| format!("\"{key}\" is empty"))
}

/// The end of the GIC table's last quarter.
fn last_known(text: &str) -> Result<Date, String> {
    last_to(text, "quarters", "a quarter")
}

/// The end of the latest indexed period in a dated JSON rate table.
fn last_period_end(text: &str) -> Result<Date, String> {
    last_to(text, "periods", "a period")
}

/// The business-day calendar's verified_until, not its last listed holiday:
/// later rows are provisional and extend no deadline.
fn business_days_end(text: &str) -> Result<Date, String> {
    json(text)?["verified_until"]
        .as_str()
        .ok_or_else(|| "no \"verified_until\" date".to_string())
        .and_then(date)
}

/// The first top-level `COVERS_TO = date(...)` line without keyword arguments,
/// which must then be a valid year, month and day written as decimal literals.
fn holidays_end(text: &str) -> Result<Date, String> {
    let args = text
        .lines()
        .filter_map(covers_to_args)
        .find(|args| !top_level(args).any(is_keyword))
        .ok_or("no 'COVERS_TO = date(year, month, day)' assignment")?;
    let inner = args.trim_end();
    let parts: Vec<&str> = top_level(inner.strip_suffix(',').unwrap_or(inner)).collect();
    let ymd = match parts[..] {
        [year, month, day] => int(year)
            .and_then(|year| i16::try_from(year).ok())
            .zip(int(month).and_then(|month| i8::try_from(month).ok()))
            .zip(int(day).and_then(|day| i8::try_from(day).ok())),
        _ => None,
    };
    ymd.and_then(|((year, month), day)| Date::new(year, month, day).ok())
        .and_then(python_date)
        .ok_or_else(|| format!("COVERS_TO = date({args}) is not a valid date"))
}

/// The arguments of `COVERS_TO = date(...)` up to the matching ')', when only
/// a comment or `;` follows it.
fn covers_to_args(line: &str) -> Option<&str> {
    let call = line
        .strip_prefix("COVERS_TO")?
        .trim_start()
        .strip_prefix('=')?
        .trim_start()
        .strip_prefix("date")?
        .trim_start()
        .strip_prefix('(')?;
    let mut depth = 0;
    let end = call.find(|c| {
        match c {
            '(' => depth += 1,
            ')' if depth == 0 => return true,
            ')' => depth -= 1,
            _ => {}
        }
        false
    })?;
    let rest = call[end + 1..].trim_start();
    (rest.is_empty() || rest.starts_with('#') || rest.starts_with(';')).then_some(&call[..end])
}

/// `args` split at the commas outside brackets, each part trimmed.
fn top_level(args: &str) -> impl Iterator<Item = &str> {
    let mut depth = 0;
    args.split(move |c| {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            ',' => return depth == 0,
            _ => {}
        }
        false
    })
    .map(str::trim)
}

/// `name=value`, which Python's check skipped; `==` is a comparison.
fn is_keyword(arg: &str) -> bool {
    let rest = arg.trim_start_matches(|c: char| c.is_alphanumeric() || c == '_');
    rest.len() < arg.len()
        && rest
            .trim_start()
            .strip_prefix('=')
            .is_some_and(|value| !value.starts_with('='))
}

/// A Python decimal integer literal: digits with single underscores between
/// them and no leading zero unless every digit is zero.
fn int(literal: &str) -> Option<u32> {
    let digits = literal.replace('_', "");
    let well_formed = literal
        .split('_')
        .all(|group| !group.is_empty() && group.bytes().all(|b| b.is_ascii_digit()))
        && (!digits.starts_with('0') || digits.bytes().all(|b| b == b'0'));
    well_formed.then(|| digits.parse().ok()).flatten()
}
