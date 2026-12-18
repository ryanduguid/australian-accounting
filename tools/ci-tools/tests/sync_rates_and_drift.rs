// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Integration tests for `ci-tools sync-rates` and `ci-tools indexation-drift`.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use chrono::NaiveDate;
use ci_tools::indexation_drift::{
    ABS_SERIES, HttpFetcher, abs_period_end, parse_latest_abs_csv, run as run_drift,
};
use ci_tools::sync_rates::{check_sync, run as run_sync, write_sync};
use tempfile::TempDir;

struct StubFetcher(BTreeMap<String, Result<String, String>>);

impl HttpFetcher for StubFetcher {
    fn fetch_csv(&self, url: &str) -> Result<String, String> {
        self.0
            .get(url)
            .cloned()
            .unwrap_or_else(|| Err(format!("unexpected URL {url}")))
    }
}

fn repo_root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("tools")
        .parent()
        .expect("repo root")
}

fn seed_fixture(root: &Path) {
    let data = root.join("packages/au-tax-rates-data/data");
    let dst = root.join("apps/aus-accounting-mcp/aus_accounting_mcp/rate_records");
    let gic_dir = root.join("packages/payday-super-checker/data");
    fs::create_dir_all(&data).expect("mkdir data");
    fs::create_dir_all(&dst).expect("mkdir dst");
    fs::create_dir_all(&gic_dir).expect("mkdir gic");
    let rec = r#"{"id":"fbt-rate-2027","period":{"effective_from":"2026-04-01","effective_to":"2027-03-31"},"retrieved_at":"2026-12-18T10:00:00+11:00"}"#;
    fs::write(data.join("fbt-rate-2027.json"), rec).expect("write rec");
    fs::write(data.join("README.txt"), "ignored").expect("write readme");
    fs::write(dst.join("fbt-rate-2027.json"), rec).expect("write dst rec");
    fs::write(gic_dir.join("gic_rates.json"), "{\"rates\":[]}\n").expect("write gic");
    fs::write(
        root.join("apps/aus-accounting-mcp/aus_accounting_mcp/payday_gic_rates.json"),
        "{\"rates\":[]}\n",
    )
    .expect("write dst gic");
}

#[test]
fn real_repo_passes_sync_rates_and_offline_drift() {
    let mut out = Vec::new();
    let mut err = Vec::new();
    assert_eq!(run_sync(repo_root(), &[], &mut out, &mut err), 0);
    assert!(err.is_empty());
    let today = NaiveDate::from_ymd_opt(2026, 12, 18).expect("date");
    let fetcher = StubFetcher(BTreeMap::new());
    let args = vec!["--offline".into(), "--today".into(), "2026-12-18".into()];
    assert_eq!(
        run_drift(repo_root(), &args, today, &fetcher, &mut out, &mut err),
        0,
        "stderr={}",
        String::from_utf8_lossy(&err)
    );
}

#[test]
fn sync_rates_detects_repairs_and_validates_cli() {
    let dir = TempDir::new().expect("tempdir");
    seed_fixture(dir.path());
    assert!(check_sync(dir.path()).expect("synced").is_empty());

    let dst = dir
        .path()
        .join("apps/aus-accounting-mcp/aus_accounting_mcp/rate_records");
    fs::write(dst.join("fbt-rate-2027.json"), "{}").expect("corrupt copy");
    fs::write(dst.join("stale.json"), "{}").expect("add stale");
    fs::write(
        dir.path()
            .join("packages/au-tax-rates-data/data/new-rate-2026-27.json"),
        "{}",
    )
    .expect("add new");
    fs::write(
        dir.path()
            .join("apps/aus-accounting-mcp/aus_accounting_mcp/payday_gic_rates.json"),
        "{}",
    )
    .expect("corrupt gic");

    let mut out = Vec::new();
    let mut err = Vec::new();
    assert_eq!(
        run_sync(dir.path(), &["--check".into()], &mut out, &mut err),
        1
    );
    let err_text = String::from_utf8_lossy(&err);
    assert!(err_text.contains("differs: fbt-rate-2027.json"));
    assert!(err_text.contains("missing bundled rate record: new-rate-2026-27.json"));
    assert!(err_text.contains("stale bundled rate record: stale.json"));
    assert!(err_text.contains("payday_gic_rates.json"));

    out.clear();
    err.clear();
    assert_eq!(
        run_sync(dir.path(), &["--write".into()], &mut out, &mut err),
        0
    );
    assert_eq!(write_sync(dir.path()).expect("idempotent"), 0);
    assert_eq!(
        run_sync(dir.path(), &["--bogus".into()], &mut out, &mut err),
        2
    );
    let empty = TempDir::new().expect("empty dir");
    assert_eq!(
        run_sync(empty.path(), &["--check".into()], &mut out, &mut err),
        1
    );
    assert_eq!(
        run_sync(empty.path(), &["--write".into()], &mut out, &mut err),
        1
    );
}

#[test]
fn abs_period_end_and_csv_parser_cover_all_formats_and_errors() {
    assert_eq!(
        abs_period_end("2026-10"),
        NaiveDate::from_ymd_opt(2026, 10, 31)
    );
    assert_eq!(
        abs_period_end("2026-12"),
        NaiveDate::from_ymd_opt(2026, 12, 31)
    );
    assert_eq!(
        abs_period_end("2026-Q1"),
        NaiveDate::from_ymd_opt(2026, 3, 31)
    );
    assert_eq!(
        abs_period_end("2026-Q2"),
        NaiveDate::from_ymd_opt(2026, 6, 30)
    );
    assert_eq!(
        abs_period_end("2026-Q3"),
        NaiveDate::from_ymd_opt(2026, 9, 30)
    );
    assert_eq!(
        abs_period_end("2026-Q4"),
        NaiveDate::from_ymd_opt(2026, 12, 31)
    );
    assert_eq!(
        abs_period_end("2026-S1"),
        NaiveDate::from_ymd_opt(2026, 5, 31)
    );
    assert_eq!(
        abs_period_end("2026-S2"),
        NaiveDate::from_ymd_opt(2026, 11, 30)
    );
    assert_eq!(abs_period_end("2026-Q5"), None);
    assert_eq!(abs_period_end("2026-S3"), None);
    assert_eq!(abs_period_end("2026-13"), None);
    assert_eq!(abs_period_end("invalid"), None);

    assert!(parse_latest_abs_csv("").is_err());
    assert!(parse_latest_abs_csv("COL1,COL2\n1,2\n").is_err());
    assert!(parse_latest_abs_csv("TIME_PERIOD,OTHER\n2026-Q3,1\n").is_err());
    assert!(parse_latest_abs_csv("TIME_PERIOD,OBS_VALUE\n").is_err());
    assert!(parse_latest_abs_csv("TIME_PERIOD,OBS_VALUE\n,103.64\n").is_err());
    assert!(parse_latest_abs_csv("TIME_PERIOD,OBS_VALUE\n2026-Q3,\n").is_err());
    assert_eq!(
        parse_latest_abs_csv("TIME_PERIOD,OBS_VALUE\n2026-Q3,103.64\n").expect("csv"),
        ("2026-Q3".into(), "103.64".into())
    );
}

#[test]
fn indexation_drift_flags_new_abs_release_and_expiring_record() {
    let dir = TempDir::new().expect("tempdir");
    seed_fixture(dir.path());
    let today = NaiveDate::from_ymd_opt(2026, 12, 18).expect("date");
    let mut map = BTreeMap::new();
    for &(name, url) in ABS_SERIES {
        let period = match name {
            "CPI_M" => "2026-10",
            "CPI_Q" => "2026-Q3",
            "WPI_Q" => "2026-Q3",
            _ => "2026-S1",
        };
        map.insert(
            url.to_owned(),
            Ok(format!("TIME_PERIOD,OBS_VALUE\n{period},100.0\n")),
        );
    }
    let mut out = Vec::new();
    let mut err = Vec::new();
    assert_eq!(
        run_drift(
            dir.path(),
            &[],
            today,
            &StubFetcher(map.clone()),
            &mut out,
            &mut err
        ),
        0
    );

    // Newer CPI quarter published after 2026-12-18 + date inside 28-day expiry window.
    map.insert(
        ABS_SERIES[1].1.to_owned(),
        Ok("TIME_PERIOD,OBS_VALUE\n2026-Q4,105.0\n".into()),
    );
    let near_expiry = NaiveDate::from_ymd_opt(2027, 3, 15).expect("near expiry");
    err.clear();
    assert_eq!(
        run_drift(
            dir.path(),
            &[],
            near_expiry,
            &StubFetcher(map),
            &mut out,
            &mut err
        ),
        1
    );
    let err_text = String::from_utf8_lossy(&err);
    assert!(err_text.contains("ABS CPI_Q published 2026-Q4"));
    assert!(err_text.contains("ends on 2027-03-31"));
}

#[test]
fn indexation_drift_reports_fetch_empty_dir_and_cli_errors() {
    let dir = TempDir::new().expect("tempdir");
    seed_fixture(dir.path());
    let today = NaiveDate::from_ymd_opt(2026, 12, 18).expect("date");
    let mut out = Vec::new();
    let mut err = Vec::new();
    assert_eq!(
        run_drift(
            dir.path(),
            &[],
            today,
            &StubFetcher(BTreeMap::new()),
            &mut out,
            &mut err,
        ),
        1
    );
    let empty = TempDir::new().expect("empty dir");
    let no_date_data = empty.path().join("packages/au-tax-rates-data/data");
    fs::create_dir_all(&no_date_data).expect("mkdir");
    fs::write(no_date_data.join("no-date.json"), r#"{"id":"no-date"}"#).expect("write");
    assert_eq!(
        run_drift(
            empty.path(),
            &["--offline".into()],
            today,
            &StubFetcher(BTreeMap::new()),
            &mut out,
            &mut err,
        ),
        1
    );
    assert_eq!(
        run_drift(
            dir.path(),
            &["--today".into(), "bad".into()],
            today,
            &StubFetcher(BTreeMap::new()),
            &mut out,
            &mut err,
        ),
        2
    );
    assert_eq!(
        run_drift(
            dir.path(),
            &["--unknown".into()],
            today,
            &StubFetcher(BTreeMap::new()),
            &mut out,
            &mut err,
        ),
        2
    );
}
