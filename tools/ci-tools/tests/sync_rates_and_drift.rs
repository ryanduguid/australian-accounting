// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Integration tests for `ci-tools sync-rates` and `ci-tools indexation-drift`.

mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::Command;

use chrono::NaiveDate;
use ci_tools::indexation_drift::{
    ABS_SERIES, DriftContext, HttpFetcher, abs_period_end, parse_latest_abs_csv, run as run_drift,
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

fn seed_fixture(root: &Path) {
    let data = root.join("packages/au-tax-rates-data/data");
    let dst = root.join("apps/aus-accounting-mcp/aus_accounting_mcp/rate_records");
    let gic_dir = root.join("packages/payday-super-checker/data");
    fs::create_dir_all(&data).expect("mkdir data");
    fs::create_dir_all(&dst).expect("mkdir dst");
    fs::create_dir_all(&gic_dir).expect("mkdir gic");
    let rec = concat!(
        r#"{"id":"fbt-rate-2027","period":{"effective_from":"2026-04-01","#,
        r#""effective_to":"2027-03-31"},"retrieved_at":"2026-12-18T10:00:00+11:00"}"#,
    );
    let old_iawo = concat!(
        r#"{"id":"iawo-threshold","period":{"effective_from":"2023-07-01","#,
        r#""effective_to":"2026-06-30"},"retrieved_at":"2026-09-28T10:00:00+10:00"}"#,
    );
    let open_iawo = concat!(
        r#"{"id":"iawo-threshold-from-2026-07-01","period":{"effective_from":"2026-07-01"},"#,
        r#""retrieved_at":"2026-11-04T10:00:00+11:00"}"#,
    );
    for (name, body) in [
        ("fbt-rate-2027.json", rec),
        ("iawo-threshold.json", old_iawo),
        ("iawo-threshold-from-2026-07-01.json", open_iawo),
    ] {
        fs::write(data.join(name), body).expect("write src");
        fs::write(dst.join(name), body).expect("write dst");
    }
    fs::write(data.join("README.txt"), "ignored").expect("write readme");
    fs::write(gic_dir.join("gic_rates.json"), "{\"rates\":[]}\n").expect("write gic");
    fs::write(
        root.join("apps/aus-accounting-mcp/aus_accounting_mcp/payday_gic_rates.json"),
        "{\"rates\":[]}\n",
    )
    .expect("write dst gic");
}

#[test]
fn real_repo_and_binary_cli_pass_sync_rates_and_offline_drift() {
    let exe = env!("CARGO_BIN_EXE_ci-tools");
    let sync = Command::new(exe)
        .args(["sync-rates", "--check"])
        .output()
        .expect("run sync-rates");
    assert!(
        sync.status.success(),
        "{}",
        String::from_utf8_lossy(&sync.stderr)
    );
    let drift = Command::new(exe)
        .args(["indexation-drift", "--offline", "--today", "2026-12-18"])
        .output()
        .expect("run indexation-drift");
    assert!(
        drift.status.success(),
        "{}",
        String::from_utf8_lossy(&drift.stderr)
    );
    let mut out = Vec::new();
    let mut err = Vec::new();
    assert_eq!(
        run_sync(&common::repo(), &["--help".into()], &mut out, &mut err),
        0
    );
    assert_eq!(run_sync(&common::repo(), &[], &mut out, &mut err), 0);
}

#[test]
fn sync_rates_refuses_symlinks_and_invalid_paths() {
    let mut out = Vec::new();
    let mut err = Vec::new();
    assert_eq!(run_sync(Path::new("bad\0path"), &[], &mut out, &mut err), 1);

    let link_root = TempDir::new().expect("link root");
    let real_target = link_root.path().join("real");
    fs::create_dir_all(&real_target).expect("mkdir real");
    let link_src = link_root.path().join("packages").join("au-tax-rates-data");
    fs::create_dir_all(&link_src).expect("mkdir link parent");
    let link_data = link_src.join("data");
    #[cfg(unix)]
    std::os::unix::fs::symlink(&real_target, &link_data).expect("unix symlink");
    #[cfg(windows)]
    {
        let status = Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(&link_data)
            .arg(&real_target)
            .status()
            .expect("mklink junction");
        assert!(status.success());
    }
    assert!(
        check_sync(link_root.path())
            .expect_err("symlink refused")
            .contains("refusing symlink")
    );
}

#[test]
fn sync_rates_detects_and_repairs_drift() {
    let dir = TempDir::new().expect("tempdir");
    seed_fixture(dir.path());
    assert!(check_sync(dir.path()).expect("synced").is_empty());

    let dst = dir
        .path()
        .join("apps/aus-accounting-mcp/aus_accounting_mcp/rate_records");
    fs::write(dst.join("fbt-rate-2027.json"), "{}").expect("corrupt");
    fs::write(dst.join("stale.json"), "{}").expect("stale");
    fs::write(
        dir.path()
            .join("packages/au-tax-rates-data/data/new-2026-27.json"),
        "{}",
    )
    .expect("new");
    let gic_dst = dir
        .path()
        .join("apps/aus-accounting-mcp/aus_accounting_mcp/payday_gic_rates.json");
    fs::remove_file(&gic_dst).expect("remove gic dst");

    let mut out = Vec::new();
    let mut err = Vec::new();
    assert_eq!(
        run_sync(dir.path(), &["--check".into()], &mut out, &mut err),
        1
    );
    assert_eq!(
        run_sync(dir.path(), &["--write".into()], &mut out, &mut err),
        0
    );
    assert_eq!(write_sync(dir.path()).expect("idempotent"), 0);
    fs::write(&gic_dst, "{}").expect("corrupt gic");
    assert_eq!(
        run_sync(dir.path(), &["--check".into()], &mut out, &mut err),
        1
    );
    assert!(String::from_utf8_lossy(&err).contains("payday_gic_rates.json"));
}

#[test]
fn sync_rates_reports_usage_and_io_errors() {
    let empty = TempDir::new().expect("empty");
    let mut out = Vec::new();
    let mut err = Vec::new();
    assert_eq!(
        run_sync(empty.path(), &["--bogus".into()], &mut out, &mut err),
        2
    );
    assert_eq!(
        run_sync(empty.path(), &["--check".into()], &mut out, &mut err),
        1
    );
    assert_eq!(
        run_sync(empty.path(), &["--write".into()], &mut out, &mut err),
        1
    );
    let dir = TempDir::new().expect("dir");
    seed_fixture(dir.path());
    let gic_dst = dir
        .path()
        .join("apps/aus-accounting-mcp/aus_accounting_mcp/payday_gic_rates.json");
    fs::remove_file(&gic_dst).expect("rm gic");
    fs::create_dir(&gic_dst).expect("mkdir conflict");
    assert_eq!(
        run_sync(dir.path(), &["--write".into()], &mut out, &mut err),
        1
    );
}

#[test]
fn abs_period_end_and_csv_parser_cover_formats_and_errors() {
    for (period, expected) in [
        ("2026-10", NaiveDate::from_ymd_opt(2026, 10, 31)),
        ("2026-12", NaiveDate::from_ymd_opt(2026, 12, 31)),
        ("2026-Q1", NaiveDate::from_ymd_opt(2026, 3, 31)),
        ("2026-Q2", NaiveDate::from_ymd_opt(2026, 6, 30)),
        ("2026-Q3", NaiveDate::from_ymd_opt(2026, 9, 30)),
        ("2026-Q4", NaiveDate::from_ymd_opt(2026, 12, 31)),
        ("2026-S1", NaiveDate::from_ymd_opt(2026, 5, 31)),
        ("2026-S2", NaiveDate::from_ymd_opt(2026, 11, 30)),
        ("2026-Q5", None),
        ("2026-S3", None),
        ("2026-13", None),
        ("2147483647-12", None),
        ("invalid", None),
    ] {
        assert_eq!(abs_period_end(period), expected, "{period}");
    }
    for bad in [
        "",
        "COL1,COL2\n1,2\n",
        "TIME_PERIOD,OTHER\n2026-Q3,1\n",
        "TIME_PERIOD,OBS_VALUE\n",
        "TIME_PERIOD,OBS_VALUE\n,103.64\n",
        "TIME_PERIOD,OBS_VALUE\n2026-Q3,\n",
    ] {
        assert!(parse_latest_abs_csv(bad).is_err(), "{bad:?}");
    }
}

#[test]
fn indexation_drift_compares_abs_baselines_and_expiry_horizons() {
    let dir = TempDir::new().expect("tempdir");
    seed_fixture(dir.path());
    let today = NaiveDate::from_ymd_opt(2026, 12, 18).expect("date");
    let mut map: BTreeMap<String, Result<String, String>> = ABS_SERIES
        .iter()
        .map(|&(_, url, baseline)| {
            (
                url.to_owned(),
                Ok(format!("TIME_PERIOD,OBS_VALUE\n{baseline},100.0\n")),
            )
        })
        .collect();
    let mut out = Vec::new();
    let mut err = Vec::new();
    let ctx = DriftContext {
        default_today: today,
        fetcher: &StubFetcher(map.clone()),
    };
    assert_eq!(run_drift(dir.path(), &[], &ctx, &mut out, &mut err), 0);

    // Newer Q4 CPI + unrecognised period on WPI + near-expiry FBT record.
    map.insert(
        ABS_SERIES[1].1.to_owned(),
        Ok("TIME_PERIOD,OBS_VALUE\n2026-Q4,105.0\n".into()),
    );
    map.insert(
        ABS_SERIES[2].1.to_owned(),
        Ok("TIME_PERIOD,OBS_VALUE\nBAD-PER,164.0\n".into()),
    );
    let ctx2 = DriftContext {
        default_today: NaiveDate::from_ymd_opt(2027, 3, 15).expect("near expiry"),
        fetcher: &StubFetcher(map),
    };
    err.clear();
    assert_eq!(run_drift(dir.path(), &[], &ctx2, &mut out, &mut err), 1);
    let err_text = String::from_utf8_lossy(&err);
    assert!(err_text.contains("ABS CPI_Q published 2026-Q4"));
    assert!(err_text.contains("unrecognised TIME_PERIOD"));
    assert!(err_text.contains("ends on 2027-03-31"));
}

#[test]
fn indexation_drift_reports_fetch_and_cli_errors() {
    let dir = TempDir::new().expect("tempdir");
    seed_fixture(dir.path());
    let today = NaiveDate::from_ymd_opt(2026, 12, 18).expect("date");
    let empty_fetcher = StubFetcher(BTreeMap::new());
    let ctx = DriftContext {
        default_today: today,
        fetcher: &empty_fetcher,
    };
    let mut out = Vec::new();
    let mut err = Vec::new();
    assert_eq!(
        run_drift(dir.path(), &["--help".into()], &ctx, &mut out, &mut err),
        0
    );
    assert_eq!(run_drift(dir.path(), &[], &ctx, &mut out, &mut err), 1);
    assert_eq!(
        run_drift(
            dir.path(),
            &["--today".into(), "2026-1-1".into()],
            &ctx,
            &mut out,
            &mut err
        ),
        2
    );
    assert_eq!(
        run_drift(dir.path(), &["--today".into()], &ctx, &mut out, &mut err),
        2
    );
    assert_eq!(
        run_drift(dir.path(), &["--unknown".into()], &ctx, &mut out, &mut err),
        2
    );
}

#[test]
fn indexation_drift_rejects_empty_dir_and_malformed_records() {
    let cases = [
        None,
        Some("{not valid json"),
        Some(r#"{"id":"x","retrieved_at":"bad"}"#),
        Some(r#"{"retrieved_at":"2026-07-01"}"#),
        Some(r#"{"id":"x","retrieved_at":"2026-07-01","period":{"effective_to":"bad"}}"#),
        Some(r#"{"id":"x","retrieved_at":"2026-07-01","period":{"effective_from":"bad"}}"#),
    ];
    let fetcher = StubFetcher(BTreeMap::new());
    let ctx = DriftContext {
        default_today: NaiveDate::from_ymd_opt(2026, 12, 18).expect("date"),
        fetcher: &fetcher,
    };
    for payload in cases {
        let dir = TempDir::new().expect("bad dir");
        let data = dir.path().join("packages/au-tax-rates-data/data");
        fs::create_dir_all(&data).expect("mkdir");
        if let Some(body) = payload {
            fs::write(data.join("bad.json"), body).expect("write");
        }
        let (mut out, mut err) = (Vec::new(), Vec::new());
        assert_eq!(
            run_drift(dir.path(), &["--offline".into()], &ctx, &mut out, &mut err),
            1
        );
    }
}
