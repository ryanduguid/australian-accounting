// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Checks the repository's workflows run.
//!
//! `ci-tools rate-expiry [--today YYYY-MM-DD] [--table business-days|gic|holidays]`
//! warns before a dated table in payday-super-checker or lodgment-calendar runs
//! out. Past the GIC table's last quarter the engine and the MCP withhold notional
//! earnings and SG charge estimates (src/rates.rs, the stale-GIC refusal). Past the
//! business-day calendar's verified_until, payday-super-checker leaves a line due
//! later unassessed or gives only maximum figures (src/assess.rs, past_horizon).
//! Past the holiday table's COVERS_TO, lodgment-calendar's roll() cannot show a
//! weekday is a business day, so due dates there stay UNKNOWN in the engine and
//! the MCP. The ATO publishes the next GIC quarter about four weeks ahead, and
//! each table still needs an update, a component release, an MCP pin bump and an
//! MCP release. The job runs weekly, so failing inside 28 days gives at least 21
//! days' notice.
//!
//! No component is linked. The GIC table's end is the end of its last quarter,
//! as load_gic() reads it; the business-day calendar's end is its verified_until
//! key, not its last listed holiday; the holiday table's end is its top-level
//! `COVERS_TO = date(year, month, day)` line, read from the source.
//!
//! Exit codes: 0 when every table checked has 28 days or more left, 1 when one
//! has fewer or a table cannot be read, 2 for a usage error.

use std::io::Write;
use std::path::Path;

use chrono::NaiveDate;
use serde_json::Value;

/// A table fails the check when fewer days than this are left.
pub const WARN_DAYS: i64 = 28;

const USAGE: &str =
    "usage: ci-tools rate-expiry [--today YYYY-MM-DD] [--table business-days|gic|holidays]";

struct Table {
    name: &'static str,
    path: &'static str,
    read_end: fn(&str) -> Result<NaiveDate, String>,
    label: &'static str,
    fix: &'static str,
}

/// Checked in this order when no --table is given.
const TABLES: [Table; 3] = [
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
    today: NaiveDate,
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

fn parse(args: &[String]) -> Result<(Option<NaiveDate>, Option<&'static Table>), Stop> {
    let (mut today, mut only) = (None, None);
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-h" | "--help" => return Err(Stop::Help),
            "--today" => {
                let value = args
                    .next()
                    .ok_or_else(|| Stop::Usage("--today needs a date".into()))?;
                today = Some(date(value).map_err(Stop::Usage)?);
            }
            "--table" => {
                let value = args
                    .next()
                    .ok_or_else(|| Stop::Usage("--table needs a name".into()))?;
                only = Some(TABLES.iter().find(|t| t.name == value).ok_or_else(|| {
                    Stop::Usage(format!(
                        "--table: invalid choice: {value} (choose from business-days, gic, holidays)"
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
    today: NaiveDate,
    only: Option<&Table>,
    out: &mut dyn Write,
) -> Result<u8, Stop> {
    let mut status = 0;
    for table in only.map_or(&TABLES[..], std::slice::from_ref) {
        let text = std::fs::read_to_string(root.join(table.path))
            .map_err(|e| Stop::Failed(format!("{}: {e}", table.path)))?;
        let end =
            (table.read_end)(&text).map_err(|e| Stop::Failed(format!("{}: {e}", table.path)))?;
        let left = (end - today).num_days();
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

fn date(text: &str) -> Result<NaiveDate, String> {
    NaiveDate::parse_from_str(text, "%Y-%m-%d")
        .map_err(|e| format!("{text:?} is not a YYYY-MM-DD date: {e}"))
}

fn json(text: &str) -> Result<Value, String> {
    serde_json::from_str(text).map_err(|e| format!("not JSON: {e}"))
}

/// The end of the GIC table's last quarter.
fn last_known(text: &str) -> Result<NaiveDate, String> {
    let quarters = json(text)?["quarters"]
        .as_array()
        .ok_or("no \"quarters\" list")?
        .iter()
        .map(|quarter| {
            quarter["to"]
                .as_str()
                .ok_or("a quarter has no \"to\" date".into())
                .and_then(date)
        })
        .collect::<Result<Vec<_>, String>>()?;
    quarters
        .into_iter()
        .max()
        .ok_or_else(|| "\"quarters\" is empty".into())
}

/// The business-day calendar's verified_until, not its last listed holiday:
/// later rows are provisional and extend no deadline.
fn business_days_end(text: &str) -> Result<NaiveDate, String> {
    json(text)?["verified_until"]
        .as_str()
        .ok_or_else(|| "no \"verified_until\" date".to_string())
        .and_then(date)
}

/// The first top-level `COVERS_TO = date(...)` line with positional arguments,
/// which must then be a valid year, month and day.
fn holidays_end(text: &str) -> Result<NaiveDate, String> {
    let args = text
        .lines()
        .filter_map(covers_to_args)
        .find(|args| !args.contains('='))
        .ok_or("no 'COVERS_TO = date(year, month, day)' assignment")?;
    let parts: Vec<&str> = args.split(',').map(str::trim).collect();
    let ymd = match parts[..] {
        [year, month, day] => year
            .parse()
            .ok()
            .zip(month.parse().ok())
            .zip(day.parse().ok()),
        _ => None,
    };
    ymd.and_then(|((year, month), day)| NaiveDate::from_ymd_opt(year, month, day))
        .ok_or_else(|| format!("COVERS_TO = date({args}) is not a valid date"))
}

fn covers_to_args(line: &str) -> Option<&str> {
    let call = line
        .strip_prefix("COVERS_TO")?
        .trim_start()
        .strip_prefix('=')?
        .trim_start();
    let (args, rest) = call
        .strip_prefix("date")?
        .trim_start()
        .strip_prefix('(')?
        .split_once(')')?;
    let rest = rest.trim_start();
    (rest.is_empty() || rest.starts_with('#') || rest.starts_with(';')).then_some(args)
}
