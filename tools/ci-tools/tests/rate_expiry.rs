// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! `ci-tools rate-expiry`, with the cases of the Python check it replaced.

mod common;

use std::io::{self, Write};
use std::path::Path;
use std::process::Command;

use common::write;
use jiff::ToSpan;
use jiff::civil::Date;
use tempfile::TempDir;

const BUSINESS_DAYS: &str = "packages/payday-super-checker/data/business_days.json";
const GIC: &str = "packages/payday-super-checker/data/gic_rates.json";
const HOLIDAYS: &str = "packages/lodgment-calendar/lodgmentcalendar/holidays.py";
const ALCOHOL_EXCISE: &str = "packages/australian-tax-calculators/data/alcohol-excise-rates.json";
const FUEL_TAX_CREDITS: &str =
    "packages/australian-tax-calculators/data/fuel-tax-credit-rates.json";

fn day(text: &str) -> Date {
    text.parse().unwrap()
}

/// A checkout whose tables end on 2030-06-30 (business days), 2030-03-31 (GIC),
/// 2030-12-31 (holidays), 2030-07-31 (alcohol excise) and 2030-07-31 (fuel tax
/// credits).
fn checkout() -> TempDir {
    let root = tempfile::tempdir().unwrap();
    write(
        root.path(),
        BUSINESS_DAYS,
        r#"{"verified_until": "2030-06-30",
        "non_business_days": [{"date": "2030-12-25", "provisional": true}]}"#,
    );
    write(
        root.path(),
        GIC,
        r#"{"quarters": [{"from": "2030-01-01", "to": "2030-03-31"},
        {"from": "2029-10-01", "to": "2029-12-31"}]}"#,
    );
    write(
        root.path(),
        HOLIDAYS,
        "HOLIDAYS = {date(2030, 1, 1): 'x'}\nCOVERS_TO = date(2030, 12, 31)\n",
    );
    write(
        root.path(),
        ALCOHOL_EXCISE,
        r#"{"periods": [{"from": "2030-02-01", "to": "2030-07-31"},
        {"from": "2029-08-01", "to": "2030-01-31"}]}"#,
    );
    write(
        root.path(),
        FUEL_TAX_CREDITS,
        r#"{"periods": [{"from": "2030-02-01", "to": "2030-07-31"},
        {"from": "2029-08-01", "to": "2030-01-31"}]}"#,
    );
    root
}

/// Exit code, stdout and stderr of `ci-tools ARGS` on `root`, today being 2030-01-01.
fn run(root: &Path, args: &[&str]) -> (u8, String, String) {
    let args: Vec<String> = args.iter().map(ToString::to_string).collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = ci_tools::run(&args, root, day("2030-01-01"), &mut out, &mut err);
    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

fn warns_inside_28_days_only(table: &str, end: &str, file: &str) {
    let root = checkout();
    for (days_before, code) in [(95, 0), (28, 0), (27, 1), (16, 1)] {
        let today = day(end)
            .checked_sub(i64::from(days_before).days())
            .unwrap()
            .to_string();
        let (got, out, _) = run(
            root.path(),
            &["rate-expiry", "--today", &today, "--table", table],
        );
        assert_eq!(got, code, "{table} {days_before} days before");
        assert_eq!(out.lines().count(), 1);
        assert!(out.contains(file), "{out}");
        assert_eq!(out.starts_with("::error "), code == 1);
    }
}

#[test]
fn the_gic_warning_fires_inside_28_days_only() {
    warns_inside_28_days_only("gic", "2030-03-31", "gic_rates.json");
}

#[test]
fn the_business_day_warning_fires_inside_28_days_only() {
    warns_inside_28_days_only("business-days", "2030-06-30", "business_days.json");
}

#[test]
fn the_holiday_warning_fires_inside_28_days_only() {
    warns_inside_28_days_only("holidays", "2030-12-31", "holidays.py");
}

#[test]
fn the_alcohol_excise_warning_fires_inside_28_days_only() {
    warns_inside_28_days_only("alcohol-excise", "2030-07-31", "alcohol-excise-rates.json");
}

#[test]
fn the_fuel_tax_credit_warning_fires_inside_28_days_only() {
    warns_inside_28_days_only(
        "fuel-tax-credits",
        "2030-07-31",
        "fuel-tax-credit-rates.json",
    );
}

#[test]
fn the_lines_match_the_python_check_word_for_word() {
    let root = checkout();
    let (code, out, err) = run(
        root.path(),
        &["rate-expiry", "--today", "2030-03-21", "--table", "gic"],
    );
    assert_eq!((code, err.as_str()), (1, ""));
    assert_eq!(
        out,
        "::error file=packages/payday-super-checker/data/gic_rates.json::The GIC table ends \
         2030-03-31, 10 day(s) after 2030-03-21. Add the next quarter from the ATO 'General \
         interest charge rates' page to packages/payday-super-checker/data/gic_rates.json, then \
         release payday-super-checker and the MCP.\n"
    );
    let (code, out, _) = run(root.path(), &["rate-expiry", "--table", "business-days"]);
    assert_eq!(code, 0);
    assert_eq!(
        out,
        "The payday business-day calendar in packages/payday-super-checker/data/business_days.json \
         ends 2030-06-30: 180 days left.\n"
    );
    // Past the end, the days left are negative.
    let (code, out, _) = run(
        root.path(),
        &[
            "rate-expiry",
            "--today",
            "2031-01-02",
            "--table",
            "holidays",
        ],
    );
    assert_eq!(code, 1);
    assert!(
        out.contains(" ends 2030-12-31, -2 day(s) after 2031-01-02. "),
        "{out}"
    );
}

#[test]
fn every_table_is_checked_by_default_in_order() {
    // A table that starts expiring fails the scheduled run, which passes no --table.
    let root = checkout();
    let (code, out, _) = run(root.path(), &["rate-expiry", "--today", "2030-12-30"]);
    assert_eq!(code, 1);
    let files: Vec<&str> = out
        .lines()
        .map(|line| line.split(".json").next().unwrap())
        .collect();
    assert_eq!(files.len(), 5);
    assert!(
        files[0].contains("business_days")
            && files[1].contains("gic_rates")
            && files[3].contains("alcohol-excise-rates")
            && files[4].contains("fuel-tax-credit-rates"),
        "{out}"
    );
    assert!(out.lines().nth(2).unwrap().contains("holidays.py"));
    let (code, out, _) = run(root.path(), &["rate-expiry"]);
    assert_eq!((code, out.lines().count()), (0, 5));
}

#[test]
fn the_last_option_given_wins() {
    let root = checkout();
    let args = [
        "rate-expiry",
        "--today",
        "2030-03-30",
        "--today",
        "2030-01-01",
        "--table",
        "holidays",
        "--table",
        "gic",
    ];
    let (code, out, _) = run(root.path(), &args);
    assert_eq!(code, 0);
    assert!(
        out.contains("gic_rates.json ends 2030-03-31: 89 days left."),
        "{out}"
    );
}

#[test]
fn the_equals_forms_are_read_as_argparse_read_them() {
    let root = checkout();
    let (code, out, _) = run(
        root.path(),
        &["rate-expiry", "--today=2030-03-30", "--table=gic"],
    );
    assert_eq!(code, 1);
    assert!(
        out.contains("2030-03-31, 1 day(s) after 2030-03-30."),
        "{out}"
    );
}

#[test]
fn the_business_day_end_is_verified_until() {
    // verified_until, not the last listed holiday: later rows are provisional.
    let root = checkout();
    let (_, out, _) = run(root.path(), &["rate-expiry", "--table", "business-days"]);
    assert!(out.contains("ends 2030-06-30"), "{out}");
}

#[test]
fn the_gic_end_is_the_latest_quarter_in_any_order() {
    let root = checkout();
    let (_, out, _) = run(root.path(), &["rate-expiry", "--table", "gic"]);
    assert!(out.contains("ends 2030-03-31"), "{out}");
}

#[test]
fn the_holiday_end_is_the_first_matching_covers_to() {
    let root = checkout();
    for (source, end) in [
        (
            "COVERS_TO = max(HOLIDAYS)\nCOVERS_TO=date (2031, 6, 30)  # comment\n",
            "2031-06-30",
        ),
        (
            "    COVERS_TO = date(2029, 1, 1)\nCOVERS_TO = date(2030, 6, 30)\n",
            "2030-06-30",
        ),
        (
            "COVERS_TO_X = date(2029, 1, 1)\nCOVERS_TO = date(2030, 5, 31)\n",
            "2030-05-31",
        ),
        (
            "COVERS_TO = date(year=2029, month=1, day=1)\nCOVERS_TO = date(2030, 3, 31)\n",
            "2030-03-31",
        ),
        (
            "COVERS_TO = date(2031, 1, 1); X = 1\nCOVERS_TO = date(2030, 2, 28)\n",
            "2031-01-01",
        ),
        (
            "COVERS_TO = date(2030, 4, 30) + ZERO\nCOVERS_TO = date(2030, 4, 29)\n",
            "2030-04-29",
        ),
        (
            "COVERS_TO == date(2029, 1, 1)\nCOVERS_TO = date(2030, 1, 31)\n",
            "2030-01-31",
        ),
        // Python's literal_eval read a trailing comma and underscores in a number.
        ("COVERS_TO = date(2030, 12, 31,)\n", "2030-12-31"),
        (
            "COVERS_TO = date(2_030, 11, 30)  # to (Nov)\n",
            "2030-11-30",
        ),
        // A keyword at the top level skips the call, as Python skipped it.
        (
            "COVERS_TO = date(2029, month=1, day=1)\nCOVERS_TO = date(2030, 1, 30)\n",
            "2030-01-30",
        ),
        // A syntax error elsewhere in holidays.py is not seen (PORTING.md).
        (
            "HOLIDAYS = {\nCOVERS_TO = date(2030, 12, 31)\n",
            "2030-12-31",
        ),
    ] {
        write(root.path(), HOLIDAYS, source);
        let (code, out, err) = run(root.path(), &["rate-expiry", "--table", "holidays"]);
        assert_eq!((code, err.as_str()), (0, ""), "{source}");
        assert!(out.contains(&format!("ends {end}:")), "{source}: {out}");
    }
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "table-driven unreadable rate table test"
)]
fn an_unreadable_table_fails_and_names_it() {
    for (path, text, why) in [
        (
            HOLIDAYS,
            "COVERS_TO = max(HOLIDAYS)\n",
            "no 'COVERS_TO = date(year, month, day)' assignment",
        ),
        (
            HOLIDAYS,
            "COVERS_TO = date(2030, 2, 30)\n",
            "COVERS_TO = date(2030, 2, 30) is not a valid date",
        ),
        (
            HOLIDAYS,
            "COVERS_TO = date(2030, 2)\n",
            "COVERS_TO = date(2030, 2) is not a valid date",
        ),
        (
            HOLIDAYS,
            "COVERS_TO = date(YEAR, 2, 1)\n",
            "COVERS_TO = date(YEAR, 2, 1) is not a valid date",
        ),
        // The first call without keywords is taken, as Python took it, even
        // when a nested call or a comparison makes it unreadable.
        (
            HOLIDAYS,
            "COVERS_TO = date(int(\"2030\"), 12, 31)\nCOVERS_TO = date(2030, 6, 30)\n",
            "COVERS_TO = date(int(\"2030\"), 12, 31) is not a valid date",
        ),
        (
            HOLIDAYS,
            "COVERS_TO = date(2030 == 1, 1, 1)\nCOVERS_TO = date(2030, 6, 30)\n",
            "COVERS_TO = date(2030 == 1, 1, 1) is not a valid date",
        ),
        (
            HOLIDAYS,
            "COVERS_TO = date(2030, 06, 30)\n",
            "COVERS_TO = date(2030, 06, 30) is not a valid date",
        ),
        (
            HOLIDAYS,
            "COVERS_TO = date(2030, 1_2, 3__1)\n",
            "is not a valid date",
        ),
        (
            HOLIDAYS,
            "COVERS_TO = date(0, 1, 1)\n",
            "is not a valid date",
        ),
        (
            HOLIDAYS,
            "COVERS_TO = date(10000, 1, 1)\n",
            "is not a valid date",
        ),
        (
            HOLIDAYS,
            "COVERS_TO = date(+2030, 1, 1)\n",
            "is not a valid date",
        ),
        // Python read these; the line reader refuses them (PORTING.md).
        (
            HOLIDAYS,
            "COVERS_TO = (date(2030, 12, 31))\n",
            "no 'COVERS_TO = date(year, month, day)' assignment",
        ),
        (
            HOLIDAYS,
            "COVERS_TO = date(\n    2030, 12, 31)\n",
            "no 'COVERS_TO = date(year, month, day)' assignment",
        ),
        (GIC, "{", "not JSON"),
        (GIC, "{}", "no \"quarters\" list"),
        (GIC, r#"{"quarters": []}"#, "\"quarters\" is empty"),
        (
            GIC,
            r#"{"quarters": [{"from": "2030-01-01"}]}"#,
            "a quarter has no \"to\" date",
        ),
        (
            GIC,
            r#"{"quarters": [{"to": "31/03/2030"}]}"#,
            "\"31/03/2030\" is not a YYYY-MM-DD date",
        ),
        // Exactly YYYY-MM-DD: permissive parsers can accept non-padded or spaced forms.
        (
            GIC,
            r#"{"quarters": [{"to": "2030-3-31"}]}"#,
            "\"2030-3-31\" is not a YYYY-MM-DD date",
        ),
        (
            BUSINESS_DAYS,
            r#"{"verified_until": " 2030-06-30"}"#,
            "is not a YYYY-MM-DD date",
        ),
        (
            GIC,
            r#"{"quarters": [{"to": "20300331"}]}"#,
            "is not a YYYY-MM-DD date",
        ),
        (
            GIC,
            r#"{"quarters": [{"to": "2030-W13-7"}]}"#,
            "is not a YYYY-MM-DD date",
        ),
        (BUSINESS_DAYS, "{}", "no \"verified_until\" date"),
        (
            BUSINESS_DAYS,
            r#"{"verified_until": 2030}"#,
            "no \"verified_until\" date",
        ),
        (ALCOHOL_EXCISE, "{}", "no \"periods\" list"),
        (ALCOHOL_EXCISE, r#"{"periods": []}"#, "\"periods\" is empty"),
        (
            FUEL_TAX_CREDITS,
            r#"{"periods": [{"from": "2030-02-01"}]}"#,
            "a period has no \"to\" date",
        ),
    ] {
        let root = checkout();
        write(root.path(), path, text);
        let (code, out, err) = run(root.path(), &["rate-expiry"]);
        assert_eq!(code, 1, "{text}");
        assert!(
            err.starts_with(&format!("ci-tools: {path}: ")) && err.contains(why),
            "{err}"
        );
        // Tables before the broken one were still reported.
        let before = match path {
            BUSINESS_DAYS => 0,
            GIC => 1,
            HOLIDAYS => 2,
            ALCOHOL_EXCISE => 3,
            _ => 4,
        };
        assert_eq!(out.lines().count(), before, "{out}");
    }
}

#[test]
fn a_missing_table_fails_and_names_it() {
    let root = checkout();
    std::fs::remove_file(root.path().join(GIC)).unwrap();
    let (code, _, err) = run(root.path(), &["rate-expiry", "--table", "gic"]);
    assert_eq!(code, 1);
    assert!(err.starts_with(&format!("ci-tools: {GIC}: ")), "{err}");
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "table-driven rate-expiry CLI usage test"
)]
fn a_usage_error_exits_2() {
    let root = checkout();
    for (args, why) in [
        (&[][..], "a command is required"),
        (&["expiry"][..], "unknown command: expiry"),
        (
            &["rate-expiry", "--tables", "gic"][..],
            "unrecognised argument: --tables",
        ),
        (&["rate-expiry", "--today"][..], "--today needs a date"),
        (
            &["rate-expiry", "--today", "2030-02-30"][..],
            "\"2030-02-30\" is not a YYYY-MM-DD date",
        ),
        (
            &["rate-expiry", "--today", "2030-3-1"][..],
            "\"2030-3-1\" is not a YYYY-MM-DD date",
        ),
        (
            &["rate-expiry", "--today", " 2030-03-01"][..],
            "\" 2030-03-01\" is not a YYYY-MM-DD date",
        ),
        (
            &["rate-expiry", "--today", "+2030-03-01"][..],
            "\"+2030-03-01\" is not a YYYY-MM-DD date",
        ),
        (
            &["rate-expiry", "--today", "20300301"][..],
            "\"20300301\" is not a YYYY-MM-DD date",
        ),
        (
            &["rate-expiry", "--today", "0000-01-01"][..],
            "\"0000-01-01\" is not a YYYY-MM-DD date",
        ),
        (
            &["rate-expiry", "--today=2030-3-1"][..],
            "\"2030-3-1\" is not a YYYY-MM-DD date",
        ),
        (
            &["rate-expiry", "--table="][..],
            "--table: invalid choice:  (choose",
        ),
        (
            &["rate-expiry", "--tables=gic"][..],
            "unrecognised argument: --tables=gic",
        ),
        (
            &["rate-expiry", "--help=x"][..],
            "unrecognised argument: --help=x",
        ),
        (&["rate-expiry", "--table"][..], "--table needs a name"),
        (
            &["rate-expiry", "--table", "rates"][..],
            concat!(
                "--table: invalid choice: rates ",
                "(choose from business-days, gic, holidays, alcohol-excise, fuel-tax-credits)",
            ),
        ),
    ] {
        let (code, out, err) = run(root.path(), args);
        assert_eq!((code, out.as_str()), (2, ""), "{args:?}");
        assert!(
            err.starts_with("usage: ci-tools rate-expiry ")
                && err.contains(&format!("ci-tools: error: {why}")),
            "{err}"
        );
    }
}

#[test]
fn help_exits_0() {
    let root = checkout();
    for args in [
        &["--help"][..],
        &["-h"][..],
        &["rate-expiry", "--today", "2030-01-01", "-h"][..],
    ] {
        let (code, out, err) = run(root.path(), args);
        assert_eq!((code, err.as_str()), (0, ""));
        assert!(
            out.starts_with("usage: ci-tools rate-expiry [--today YYYY-MM-DD]"),
            "{out}"
        );
    }
}

struct Closed;

impl Write for Closed {
    fn write(&mut self, _: &[u8]) -> io::Result<usize> {
        Err(io::Error::from(io::ErrorKind::BrokenPipe))
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn a_closed_stdout_fails() {
    let root = checkout();
    let args = ["rate-expiry".to_string()];
    assert_eq!(
        ci_tools::run(
            &args,
            root.path(),
            day("2030-01-01"),
            &mut Closed,
            &mut Closed
        ),
        1
    );
    assert_eq!(
        ci_tools::run(
            &[],
            root.path(),
            day("2030-01-01"),
            &mut Closed,
            &mut Closed
        ),
        2
    );
}

#[test]
fn the_command_reads_this_checkouts_tables() {
    // The built command finds the repository's own tables from its manifest
    // directory, today by default; its exit code depends on the date.
    let out = Command::new(env!("CARGO_BIN_EXE_ci-tools"))
        .arg("rate-expiry")
        .output()
        .unwrap();
    assert!(matches!(out.status.code(), Some(0 | 1)), "{out:?}");
    let stdout = String::from_utf8(out.stdout).unwrap();
    for file in [
        "business_days.json",
        "gic_rates.json",
        "holidays.py",
        "alcohol-excise-rates.json",
        "fuel-tax-credit-rates.json",
    ] {
        assert!(stdout.contains(file), "{stdout}");
    }
    let out = Command::new(env!("CARGO_BIN_EXE_ci-tools"))
        .arg("--today")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn malformed_periods_entries_fail_with_code_1() {
    for (body, expected) in [
        (r#"{"periods": [123]}"#, "a period has no \"to\" date"),
        (
            r#"{"periods": [{"to": "2030-13-01"}]}"#,
            "\"2030-13-01\" is not a YYYY-MM-DD date",
        ),
        (r#"{"periods": []}"#, "\"periods\" is empty"),
    ] {
        let root = checkout();
        std::fs::write(
            root.path()
                .join("packages/australian-tax-calculators/data/alcohol-excise-rates.json"),
            body,
        )
        .unwrap();
        let (code, out, err) = run(
            root.path(),
            &[
                "rate-expiry",
                "--table",
                "alcohol-excise",
                "--today",
                "2030-01-01",
            ],
        );
        assert_eq!((code, out.as_str()), (1, ""), "{body}");
        assert!(err.contains(expected), "{body}: {err}");
    }
}
