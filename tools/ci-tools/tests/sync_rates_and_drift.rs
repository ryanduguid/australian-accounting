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
    fn fetch_text(&self, url: &str, _accept: &str) -> Result<String, String> {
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

const GIC_JSON_PATH: &str = "packages/payday-super-checker/data/gic_rates.json";
const PAYDAY_GIC_DST_PATH: &str =
    "apps/aus-accounting-mcp/aus_accounting_mcp/payday_gic_rates.json";
const RATES_RS_PATH: &str =
    "packages/australian-tax-calculators/src/engine/ato_interest_penalties/rates.rs";

fn gic_record_json(from: &str, to: &str, value_raw: &str, notes: &str) -> String {
    format!(
        concat!(
            "{{\n",
            "  \"id\": \"gic-annual-rate-{from}\",\n",
            "  \"label\": \"General interest charge (GIC) annual rate\",\n",
            "  \"value\": {value_raw},\n",
            "  \"unit\": \"percent\",\n",
            "  \"period\": {{\"effective_from\": \"{from}\", \"effective_to\": \"{to}\"}},\n",
            "  \"source_url\": \"https://www.ato.gov.au/tax-rates-and-codes/general-interest-charge-rates\",\n",
            "  \"retrieved_at\": \"2026-12-11T19:40:00+11:00\",\n",
            "  \"notes\": \"{notes}\"\n",
            "}}\n"
        ),
        from = from,
        to = to,
        value_raw = value_raw,
        notes = notes,
    )
}

const GIC_FIXTURE_JSON: &str = concat!(
    "{\n",
    "  \"_comment\": \"Keep me\",\n",
    "  \"quarters\": [\n",
    "    {\n",
    "      \"from\": \"2026-01-01\",\n",
    "      \"to\": \"2026-03-31\",\n",
    "      \"annual_pct\": \"10.65\",\n",
    "      \"source\": \"Keep historical\",\n",
    "      \"verify_at\": \"https://www.ato.gov.au/old\",\n",
    "      \"seen\": \"2026-01-02\"\n",
    "    },\n",
    "    {\n",
    "      \"from\": \"2027-01-01\",\n",
    "      \"to\": \"2027-03-31\",\n",
    "      \"annual_pct\": \"11.93\",\n",
    "      \"source\": \"Keep existing source\",\n",
    "      \"verify_at\": \"https://www.ato.gov.au/existing\",\n",
    "      \"seen\": \"2026-12-01\"\n",
    "    }\n",
    "  ]\n",
    "}\n"
);

const RATES_RS_FIXTURE: &str = concat!(
    "// Header comment.\n",
    "pub(in crate::engine) const TABLE_END: &str = \"2027-03-31\";\n",
    "\n",
    "// GIC comment.\n",
    "pub(super) const GIC: [(&str, u32); 2] = [\n",
    "    (\"2026-01-01\", 1065),\n",
    "    (\"2027-01-01\", 1193),\n",
    "];\n",
    "\n",
    "// SIC comment.\n",
    "pub(super) const SIC: [(&str, u32); 2] = [\n",
    "    (\"2026-01-01\", 665),\n",
    "    (\"2027-01-01\", 793),\n",
    "];\n"
);

fn seed_gic_fixture(root: &Path, extra_record: Option<(&str, String)>) {
    seed_fixture(root);
    let data = root.join("packages/au-tax-rates-data/data");
    let dst = root.join("apps/aus-accounting-mcp/aus_accounting_mcp/rate_records");
    let rec = gic_record_json("2027-01-01", "2027-03-31", "11.93", "ATO note");
    fs::write(data.join("gic-annual-rate-jan-mar-2027.json"), &rec).expect("write gic rec");
    fs::write(dst.join("gic-annual-rate-jan-mar-2027.json"), &rec).expect("write dst rec");
    if let Some((name, body)) = extra_record {
        fs::write(data.join(name), &body).expect("write extra src");
        fs::write(dst.join(name), &body).expect("write extra dst");
    }
    fs::write(root.join(GIC_JSON_PATH), GIC_FIXTURE_JSON).expect("write gic_rates.json");
    fs::write(root.join(PAYDAY_GIC_DST_PATH), GIC_FIXTURE_JSON)
        .expect("write payday_gic_rates.json");
    let rs_path = root.join(RATES_RS_PATH);
    fs::create_dir_all(rs_path.parent().expect("rates parent")).expect("mkdir rates");
    fs::write(rs_path, RATES_RS_FIXTURE).expect("write rates.rs");
}

#[test]
fn gic_sync_matching_fixture_is_noop_and_preserves_metadata() {
    let dir = TempDir::new().expect("tempdir");
    seed_gic_fixture(dir.path(), None);
    let before_json = fs::read_to_string(dir.path().join(GIC_JSON_PATH)).expect("read gic");
    let before_rs = fs::read_to_string(dir.path().join(RATES_RS_PATH)).expect("read rs");
    assert!(check_sync(dir.path()).expect("check ok").is_empty());
    assert_eq!(write_sync(dir.path()).expect("write ok"), 0);
    assert_eq!(
        fs::read_to_string(dir.path().join(GIC_JSON_PATH)).expect("after gic"),
        before_json
    );
    assert_eq!(
        fs::read_to_string(dir.path().join(RATES_RS_PATH)).expect("after rs"),
        before_rs
    );
}

fn assert_drift_contains(drift: &[String], expected: &[&str]) {
    for needle in expected {
        assert!(
            drift.iter().any(|l| l.contains(needle)),
            "missing drift line containing {needle:?} in {drift:?}"
        );
    }
}

fn assert_repaired_targets(root: &Path) {
    let after_json = fs::read_to_string(root.join(GIC_JSON_PATH)).expect("read after gic");
    for needle in [
        "\"_comment\": \"Keep me\"",
        "\"source\": \"Keep historical\"",
        "\"annual_pct\": \"11.93\"",
        "\"source\": \"ATO note\"",
        "\"annual_pct\": \"12.05\"",
        "\"source\": \"New Q2 note\"",
        "\"seen\": \"2026-12-11\"",
    ] {
        assert!(after_json.contains(needle), "missing {needle}");
    }
    assert!(after_json.ends_with('\n'));
    assert_eq!(
        after_json,
        fs::read_to_string(root.join(PAYDAY_GIC_DST_PATH)).expect("read payday copy")
    );
    let after_rs = fs::read_to_string(root.join(RATES_RS_PATH)).expect("read after rs");
    for needle in [
        "// Header comment.\n",
        "pub(in crate::engine) const TABLE_END: &str = \"2027-06-30\";\n",
        "pub(super) const GIC: [(&str, u32); 3] = [\n",
        "    (\"2026-01-01\", 1065),\n",
        "    (\"2027-01-01\", 1193),\n",
        "    (\"2027-04-01\", 1205),\n",
        "pub(super) const SIC: [(&str, u32); 3] = [\n",
        "    (\"2026-01-01\", 665),\n",
        "    (\"2027-01-01\", 793),\n",
        "    (\"2027-04-01\", 805),\n",
    ] {
        assert!(after_rs.contains(needle), "missing {needle}");
    }
    assert!(!after_rs.contains('\r'));
}

#[test]
fn gic_sync_repairs_drift_and_inserts_new_quarter_in_one_pass() {
    let dir = TempDir::new().expect("tempdir");
    let new_q = gic_record_json("2027-04-01", "2027-06-30", "12.05", "New Q2 note");
    seed_gic_fixture(
        dir.path(),
        Some(("gic-annual-rate-apr-jun-2027.json", new_q)),
    );
    let gic_path = dir.path().join(GIC_JSON_PATH);
    let drifted_json = fs::read_to_string(&gic_path)
        .expect("read gic")
        .replace("\"11.93\"", "\"11.50\"");
    fs::write(&gic_path, drifted_json).expect("write drifted gic");
    let rs_path = dir.path().join(RATES_RS_PATH);
    let drifted_rs = fs::read_to_string(&rs_path)
        .expect("read rs")
        .replace("1193", "1150")
        .replace("793", "750");
    fs::write(&rs_path, drifted_rs).expect("write drifted rs");

    let drift = check_sync(dir.path()).expect("check drift");
    assert_drift_contains(
        &drift,
        &[
            "gic_rates.json quarter 2027-01-01 differs",
            "gic_rates.json missing quarter 2027-04-01",
            "TABLE_END is 2027-03-31, expected >= 2027-06-30",
            "rates.rs GIC quarter 2027-01-01 differs",
            "rates.rs GIC missing quarter 2027-04-01",
            "rates.rs SIC quarter 2027-01-01 differs",
            "rates.rs SIC missing quarter 2027-04-01",
        ],
    );
    let (mut out, mut err) = (Vec::new(), Vec::new());
    assert_eq!(
        run_sync(dir.path(), &["--write".into()], &mut out, &mut err),
        0
    );
    assert!(
        check_sync(dir.path())
            .expect("clean after write")
            .is_empty()
    );
    assert_eq!(write_sync(dir.path()).expect("idempotent"), 0);
    assert_repaired_targets(dir.path());
}

#[test]
fn gic_sync_rejects_invalid_canonical_records() {
    let cases = [
        ("low_699", gic_record_json("2027-04-01", "2027-06-30", "6.99", "n")),
        ("high", gic_record_json("2027-04-01", "2027-06-30", "50.01", "n")),
        ("huge_whole", gic_record_json("2027-04-01", "2027-06-30", "51.00", "n")),
        ("3dp", gic_record_json("2027-04-01", "2027-06-30", "11.935", "n")),
        ("3dp_zero", gic_record_json("2027-04-01", "2027-06-30", "11.930", "n")),
        ("neg", gic_record_json("2027-04-01", "2027-06-30", "-11.93", "n")),
        ("sci", gic_record_json("2027-04-01", "2027-06-30", "1.1e1", "n")),
        ("str_val", gic_record_json("2027-04-01", "2027-06-30", "\"11.93\"", "n")),
        ("bad_date", gic_record_json("2027-13-01", "2027-06-30", "11.93", "n")),
        ("bad_to", gic_record_json("2027-04-01", "bad-date", "11.93", "n")),
        ("reversed", gic_record_json("2027-06-30", "2027-04-01", "11.93", "n")),
        ("dup_from", gic_record_json("2027-01-01", "2027-03-31", "11.93", "n")),
        ("overlap", gic_record_json("2027-03-31", "2027-06-30", "11.93", "n")),
        (
            "dup_val",
            r#"{"label":"GIC","source_url":"https://ato.gov.au","retrieved_at":"2027-03-01T00:00:00Z","period":{"effective_from":"2027-04-01","effective_to":"2027-06-30"},"value":11.93,"value":12.00}"#.to_owned(),
        ),
        ("bad_json", "{not json".to_owned()),
        ("not_obj", "[]".to_owned()),
        ("no_period", r#"{"value":11.93}"#.to_owned()),
        ("no_from", r#"{"period":{"effective_to":"2027-06-30"},"value":11.93}"#.to_owned()),
        ("no_to", r#"{"period":{"effective_from":"2027-04-01"},"value":11.93}"#.to_owned()),
        ("no_src", r#"{"period":{"effective_from":"2027-04-01","effective_to":"2027-06-30"},"value":11.93}"#.to_owned()),
        ("no_url", r#"{"label":"GIC","period":{"effective_from":"2027-04-01","effective_to":"2027-06-30"},"value":11.93}"#.to_owned()),
        ("no_seen", r#"{"label":"GIC","source_url":"https://ato.gov.au","period":{"effective_from":"2027-04-01","effective_to":"2027-06-30"},"value":11.93}"#.to_owned()),
        ("bad_seen", r#"{"label":"GIC","source_url":"https://ato.gov.au","retrieved_at":"2027-03-01xyz","period":{"effective_from":"2027-04-01","effective_to":"2027-06-30"},"value":11.93}"#.to_owned()),
    ];
    for (label, body) in cases {
        let dir = TempDir::new().expect("tempdir");
        seed_gic_fixture(dir.path(), Some(("gic-annual-rate-bad.json", body)));
        assert!(check_sync(dir.path()).is_err(), "check {label}");
        assert!(write_sync(dir.path()).is_err(), "write {label}");
    }
    let dir = TempDir::new().expect("tempdir");
    seed_gic_fixture(dir.path(), None);
    let utf8 = dir
        .path()
        .join("packages/au-tax-rates-data/data/gic-annual-rate-utf8.json");
    fs::write(utf8, [0xffu8, 0xfe]).expect("write bad utf8");
    assert!(check_sync(dir.path()).is_err());
}

#[test]
fn gic_sync_flags_and_fixes_mismatched_array_len_and_bad_json() {
    let dir = TempDir::new().expect("tempdir");
    seed_gic_fixture(dir.path(), None);
    let rs_path = dir.path().join(RATES_RS_PATH);
    let bad_len = fs::read_to_string(&rs_path)
        .expect("read rs")
        .replace("[(&str, u32); 2]", "[(&str, u32); 9]");
    fs::write(&rs_path, bad_len).expect("write bad len");
    let drift = check_sync(dir.path()).expect("drift for len mismatch");
    assert_drift_contains(
        &drift,
        &[
            "GIC length literal is 9, actual row count is 2",
            "SIC length literal is 9, actual row count is 2",
        ],
    );
    assert_eq!(write_sync(dir.path()).expect("fix len"), 1);
    assert!(check_sync(dir.path()).expect("clean after fix").is_empty());

    for bad_json in [
        "{bad",
        r#"{"other":[]}"#,
        r#"{"quarters":["bad"]}"#,
        r#"{"quarters":[{"to":"2027-03-31","annual_pct":"11.93"}]}"#,
        r#"{"quarters":[{"from":"2027-01-01","annual_pct":"11.93"}]}"#,
        r#"{"quarters":[{"from":"2027-01-01","to":"2027-03-31"}]}"#,
        r#"{"quarters":[{"from":"2027-01-01","to":"2027-03-31","annual_pct":"11.93"},{"from":"2027-01-01","to":"2027-03-31","annual_pct":"11.93"}]}"#,
        r#"{"quarters":[{"from":"2027-04-01","to":"2027-06-30","annual_pct":"12.00"},{"from":"2027-01-01","to":"2027-03-31","annual_pct":"11.93"}]}"#,
    ] {
        let d = TempDir::new().expect("tempdir");
        seed_gic_fixture(d.path(), None);
        fs::write(d.path().join(GIC_JSON_PATH), bad_json).expect("write bad gic");
        assert!(check_sync(d.path()).is_err(), "{bad_json}");
    }
}

#[test]
fn gic_sync_rejects_malformed_rates_rs() {
    for bad_rs in [
        "pub(super) const GIC: [(&str, u32); 0] = [\n];\n",
        "pub(in crate::engine) const TABLE_END: &str = \"2027-99-99\";\n",
        "pub(in crate::engine) const TABLE_END: &str = \"2027-03-31\";\npub(super) const GIC: [(&str, u32); 1] = [\n    (\"2027-01-01\", 1193),\n];\n",
        "pub(in crate::engine) const TABLE_END: &str = \"2027-03-31\";\npub(super) const GIC: [(&str, u32); 999999999999999999999999] = [\n    (\"2027-01-01\", 1193),\n];\n",
        "pub(in crate::engine) const TABLE_END: &str = \"2027-03-31\";\npub(super) const GIC: [(&str, u32); 1] = [\n    BAD ROW\n];\npub(super) const SIC: [(&str, u32); 1] = [\n    (\"2027-01-01\", 793),\n];\n",
        "pub(in crate::engine) const TABLE_END: &str = \"2027-03-31\";\npub(super) const GIC: [(&str, u32); 1] = [\n    (\"2027-99-01\", 1193),\n];\npub(super) const SIC: [(&str, u32); 1] = [\n    (\"2027-01-01\", 793),\n];\n",
        "pub(in crate::engine) const TABLE_END: &str = \"2027-03-31\";\npub(super) const GIC: [(&str, u32); 1] = [\n    (\"2027-01-01\", 999999999999999),\n];\npub(super) const SIC: [(&str, u32); 1] = [\n    (\"2027-01-01\", 793),\n];\n",
        "pub(in crate::engine) const TABLE_END: &str = \"2027-03-31\";\npub(super) const GIC: [(&str, u32); 2] = [\n    (\"2027-01-01\", 1193),\n    (\"2027-01-01\", 1193),\n];\npub(super) const SIC: [(&str, u32); 1] = [\n    (\"2027-01-01\", 793),\n];\n",
        "pub(in crate::engine) const TABLE_END: &str = \"2027-03-31\";\npub(super) const GIC: [(&str, u32); 2] = [\n    (\"2027-04-01\", 1200),\n    (\"2027-01-01\", 1193),\n];\npub(super) const SIC: [(&str, u32); 1] = [\n    (\"2027-01-01\", 793),\n];\n",
    ] {
        let d = TempDir::new().expect("tempdir");
        seed_gic_fixture(d.path(), None);
        fs::write(d.path().join(RATES_RS_PATH), bad_rs).expect("write bad rs");
        assert!(check_sync(d.path()).is_err(), "{bad_rs}");
    }
    let d_utf8 = TempDir::new().expect("tempdir");
    seed_gic_fixture(d_utf8.path(), None);
    fs::write(d_utf8.path().join(RATES_RS_PATH), [0xffu8, 0xfe]).expect("bad utf8");
    assert!(check_sync(d_utf8.path()).is_err());
    assert!(write_sync(d_utf8.path()).is_err());
}

#[test]
fn gic_sync_preserves_metadata_handles_escapes_and_bounds() {
    let dir = TempDir::new().expect("tempdir");
    let escaped = concat!(
        "{\n",
        "  \"notes\": \"a \\\"value\\\": 99\",\n",
        "  \"nested\": {\"value\": 1},\n",
        "  \"label\": \"value\",\n",
        "  \"\\u0076alue\" : 12.1,\n",
        "  \"period\": {\"effective_from\": \"2027-04-01\", \"effective_to\": \"2027-06-30\"},\n",
        "  \"source_url\": \"https://www.ato.gov.au/fallback\",\n",
        "  \"retrieved_at\": \"2027-03-01T00:00:00+11:00\"\n",
        "}\n"
    )
    .to_owned();
    seed_gic_fixture(
        dir.path(),
        Some(("gic-annual-rate-apr-jun-2027.json", escaped)),
    );
    let data = dir.path().join("packages/au-tax-rates-data/data");
    fs::write(
        data.join("gic-annual-rate-jul-sep-2027.json"),
        gic_record_json("2027-07-01", "2027-09-30", "7.00", "min"),
    )
    .expect("min");
    fs::write(
        data.join("gic-annual-rate-oct-dec-2027.json"),
        gic_record_json("2027-10-01", "2027-12-31", "10", ""),
    )
    .expect("int");
    assert_eq!(write_sync(dir.path()).expect("write"), 5);
    let after_json = fs::read_to_string(dir.path().join(GIC_JSON_PATH)).expect("read gic");
    for needle in [
        "\"source\": \"Keep existing source\"",
        "\"source\": \"General interest charge (GIC) annual rate\"",
        "\"annual_pct\": \"12.10\"",
        "\"annual_pct\": \"7.00\"",
        "\"annual_pct\": \"10.00\"",
        "\"seen\": \"2027-03-01\"",
    ] {
        assert!(after_json.contains(needle), "missing {needle}");
    }
}

#[test]
fn gic_sync_is_atomic_on_bad_rates_rs_and_preserves_crlf() {
    let dir = TempDir::new().expect("tempdir");
    let new_q = gic_record_json("2027-04-01", "2027-06-30", "50.00", "max");
    seed_gic_fixture(
        dir.path(),
        Some(("gic-annual-rate-apr-jun-2027.json", new_q.clone())),
    );
    let gic_before = fs::read_to_string(dir.path().join(GIC_JSON_PATH)).expect("before gic");
    fs::write(dir.path().join(RATES_RS_PATH), "broken").expect("break rs");
    assert!(write_sync(dir.path()).is_err());
    assert_eq!(
        fs::read_to_string(dir.path().join(GIC_JSON_PATH)).expect("after gic"),
        gic_before
    );

    let crlf_dir = TempDir::new().expect("crlf dir");
    seed_gic_fixture(
        crlf_dir.path(),
        Some(("gic-annual-rate-apr-jun-2027.json", new_q)),
    );
    let rs_path = crlf_dir.path().join(RATES_RS_PATH);
    fs::write(&rs_path, RATES_RS_FIXTURE.replace('\n', "\r\n")).expect("write crlf rs");
    assert_eq!(write_sync(crlf_dir.path()).expect("write crlf"), 3);
    let after_rs = fs::read_to_string(&rs_path).expect("read after crlf rs");
    assert!(after_rs.contains("TABLE_END: &str = \"2027-06-30\";\r\n"));
    assert!(after_rs.contains("    (\"2027-04-01\", 5000),\r\n"));
    assert!(after_rs.contains("    (\"2027-04-01\", 4600),\r\n"));
    assert!(!after_rs.replace("\r\n", "").contains('\n'));
    assert!(check_sync(crlf_dir.path()).expect("clean crlf").is_empty());
}
