// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Offline integration tests for `ci-tools portfolio-drift`.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::Command;

use chrono::NaiveDate;
use ci_tools::indexation_drift::{DriftContext, HttpFetcher};
use ci_tools::portfolio_drift::{
    ANNUAL_EXCEPTIONS, ARP_PAYROLL_URL, NO_RATE_TABLE_REPOS, OZFPA_GIC_URL, OZFPA_GST_URL,
    OZFPA_SG_URL, OZZIT_FINANCIAL_URL, SITE_RATES_URL, SKILLS_CAPS_URL, SKILLS_CAR_URL,
    SKILLS_PENALTIES_URL, norm_decimal, run, scale_100,
};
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

const RATES_RS: &str = "pub(super) const GIC: [(&str, u32); 1] = [\n    (\"2027-01-01\", 1193),\n];\npub(super) const SIC: [(&str, u32); 1] = [\n    (\"2027-01-01\", 793),\n];\n";
const BD_OK: &str = r#"{"unresolved_days":[{"date":"2026-09-28"},{"date":"2026-11-03"},{"date":"2026-12-24"},{"date":"2026-12-31"}]}"#;
const RS_REL: &str =
    "packages/australian-tax-calculators/src/engine/ato_interest_penalties/rates.rs";
const BD_REL: &str = "packages/payday-super-checker/data/business_days.json";
const DATA_REL: &str = "packages/au-tax-rates-data/data";

const CANONICAL_RECORDS: &[(&str, &str)] = &[
    ("gic-annual-rate-jan-mar-2027", "11.93"),
    ("super-guarantee-rate-2026-27", "12"),
    ("sg-maximum-contribution-base-2026-27", "270830"),
    ("concessional-cap-2026-27", "32500"),
    ("non-concessional-cap-2026-27", "130000"),
    ("commonwealth-penalty-unit-2026-27", "364"),
    ("fbt-rate", "47"),
    ("fbt-type-1-gross-up-rate", "2.0802"),
    ("fbt-type-2-gross-up-rate", "1.8868"),
    ("div7a-benchmark-rate-2026-27", "8.77"),
    ("car-limit-2026-27", "69883"),
    ("cents-per-km-2026-27", "91"),
    ("medicare-levy-rate", "2"),
    ("gst-registration-threshold", "75000"),
    ("gst-registration-threshold-non-profit", "150000"),
];

const SITE_OK: &str = r#"{"tables":[
  {"table":"general-interest-charge","rows":[{"quarter_start":"2027-01-01","annual_rate_percent":"11.93"}]},
  {"table":"super-guarantee","rows":[{"period_start":"2025-07-01","general_sg_rate_percent":"12.00"}]},
  {"table":"maximum-contribution-base","rows":[{"income_year":"2026-27","maximum_contribution_base":"270830"}]},
  {"table":"fbt-rate","rows":[{"fbt_year_ending":"2027-03-31","fbt_rate_percent":"47","type_1_gross_up":"2.0802","type_2_gross_up":"1.8868"}]},
  {"table":"div7a-benchmark-rate","rows":[{"income_year":"2026-27","benchmark_rate_percent":"8.77"}]},
  {"table":"car-limit","rows":[{"income_year":"2026-27","car_limit":"69883"}]},
  {"table":"cents-per-kilometre","rows":[{"income_year":"2026-27","cents_per_km":"91"}]}
]}"#;

const SKILLS_PEN_OK: &str = r#"{"sources":[
  {"title":"ATO: General interest charge (GIC) rates","fact":"January to March 2027 11.93%"},
  {"title":"ATO: Shortfall interest charge (SIC) rates","fact":"January to March 2027 7.93%"},
  {"title":"ATO: Penalty units","fact":"$364 on or after 1 July 2026"}
]}"#;
const SKILLS_CAPS_OK: &str = r#"{"sources":[
  {"title":"ATO: Concessional contributions cap","fact":"Concessional cap $32,500 from 1 July 2026"},
  {"title":"ATO: Non-concessional contributions cap","fact":"Non-concessional cap $130,000 for 2026-27"}
]}"#;
const SKILLS_CAR_OK: &str = r#"{"sources":[{"title":"ATO: Cents per kilometre method","fact":"91 cents per kilometre for 2026-27"}]}"#;
const OZFPA_GIC_OK: &str = "schedule:\n  - from: 2026-10-01\n    rate: 0.1151\n  - from: 2027-01-01\n    rate: 0.1193 # Q1 2027\n";
const OZFPA_SG_OK: &str = r#"unresolved_business_days: # super calendar
  2026-09-28: pending
  2026-11-03: pending
  '2026-12-24': pending
  "2026-12-31": pending
schedule:
  - from: 2025-07-01
    rate: 0.12
"#;
const OZFPA_GST_OK: &str = "reviewed_until: 2027-06-30\n  ignored: 999\nregistration_threshold: 75000\nregistration_threshold_nonprofit: 150000\n";
const OZZIT_OK: &str = "  CapYears, {2026; 2027},\n  CapAmounts, {30000; 32500},\n  Levy, TaxableIncome * 0.02,\n  FBT, 0.47,\n  Table, VSTACK(Given, {2026,0.0837;2027,0.0877}),\n";
const ARP_OK: &str = "const SG_PERCENT: &str = \"0.12\";\nconst MAXIMUM_BASE: &str = \"270830\";\n";

fn seed_local(root: &Path) {
    let data = root.join(DATA_REL);
    fs::create_dir_all(&data).expect("mkdir data");
    fs::create_dir_all(root.join(RS_REL).parent().expect("rs parent")).expect("mkdir rs");
    fs::create_dir_all(root.join(BD_REL).parent().expect("bd parent")).expect("mkdir bd");
    for &(id, value) in CANONICAL_RECORDS {
        fs::write(
            data.join(format!("{id}.json")),
            format!(r#"{{"id":"{id}","value":{value}}}"#),
        )
        .expect("write canonical");
    }
    for exc in ANNUAL_EXCEPTIONS {
        let id = format!("{}-2025-26", exc.family);
        fs::write(
            data.join(format!("{id}.json")),
            format!(r#"{{"id":"{id}","period":{{"income_year":"2025-26"}}}}"#),
        )
        .expect("write exception");
    }
    fs::write(
        data.join("car-limit-2026-27.json"),
        r#"{"id":"car-limit-2026-27","value":69883,"period":{"income_year":"2026-27"}}"#,
    )
    .expect("write current fy");
    fs::write(
        data.join("zz-car-limit-older.json"),
        r#"{"id":"car-limit-2025-26","value":69674,"period":{"income_year":"2025-26"}}"#,
    )
    .expect("write older fy");
    fs::write(root.join(RS_REL), RATES_RS).expect("write rates.rs");
    fs::write(root.join(BD_REL), BD_OK).expect("write business_days");
}

fn clean_remote() -> BTreeMap<String, Result<String, String>> {
    [
        (SKILLS_PENALTIES_URL, SKILLS_PEN_OK),
        (SKILLS_CAPS_URL, SKILLS_CAPS_OK),
        (SKILLS_CAR_URL, SKILLS_CAR_OK),
        (SITE_RATES_URL, SITE_OK),
        (OZFPA_GIC_URL, OZFPA_GIC_OK),
        (OZFPA_SG_URL, OZFPA_SG_OK),
        (OZFPA_GST_URL, OZFPA_GST_OK),
        (OZZIT_FINANCIAL_URL, OZZIT_OK),
        (ARP_PAYROLL_URL, ARP_OK),
    ]
    .into_iter()
    .map(|(url, body)| (url.to_owned(), Ok(body.to_owned())))
    .collect()
}

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).expect("valid date")
}

fn run_offline(root: &Path, args: &[&str], today: NaiveDate) -> (u8, String, String) {
    let fetcher = StubFetcher(clean_remote());
    let ctx = DriftContext {
        default_today: today,
        fetcher: &fetcher,
    };
    let args: Vec<String> = args.iter().map(|s| (*s).to_owned()).collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = run(root, &args, &ctx, &mut out, &mut err);
    (
        code,
        String::from_utf8_lossy(&out).into_owned(),
        String::from_utf8_lossy(&err).into_owned(),
    )
}

#[test]
fn real_repo_passes_offline_portfolio_drift() {
    assert_eq!(NO_RATE_TABLE_REPOS, ["DrDebits", "PaulGoodman"]);
    let out = Command::new(env!("CARGO_BIN_EXE_ci-tools"))
        .args(["portfolio-drift", "--offline", "--today", "2026-12-26"])
        .output()
        .expect("run portfolio-drift");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn clean_remote_fixtures_pass_and_three_drift_fixture_exits_one() {
    let dir = TempDir::new().expect("tempdir");
    seed_local(dir.path());
    let ctx = DriftContext {
        default_today: d(2026, 12, 26),
        fetcher: &StubFetcher(clean_remote()),
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    assert_eq!(run(dir.path(), &[], &ctx, &mut out, &mut err), 0);
    assert!(String::from_utf8_lossy(&out).contains("no portfolio tax-fact drift"));

    // Acceptance fixture: (a) missing 2027 GIC quarter, (b) changed concessional
    // cap, (c) 24 December missing from the super calendar.
    let mut drifted = clean_remote();
    drifted.insert(
        OZFPA_GIC_URL.to_owned(),
        Ok("schedule:\n  - from: 2026-10-01\n    rate: 0.1151\n  - other: true\n".into()),
    );
    drifted.insert(
        SKILLS_CAPS_URL.to_owned(),
        Ok(SKILLS_CAPS_OK.replace("$32,500", "$30,000")),
    );
    drifted.insert(
        OZFPA_SG_URL.to_owned(),
        Ok(OZFPA_SG_OK.replace(
            "'2026-12-24': pending",
            "notes:\n    2026-12-24: nested\n  # 2026-12-24: commented",
        ) + "holidays:\n  2026-12-24: Christmas Eve\n"),
    );
    let ctx2 = DriftContext {
        default_today: d(2026, 12, 26),
        fetcher: &StubFetcher(drifted),
    };
    err.clear();
    assert_eq!(run(dir.path(), &[], &ctx2, &mut out, &mut err), 1);
    let text = String::from_utf8_lossy(&err);
    assert_eq!(text.lines().count(), 3, "{text}");
    assert!(text.contains("OzFPA gic.yaml 2027-01-01"));
    assert!(text.contains("concessional cap: found 30000, expected 32500"));
    assert!(text.contains("unresolved day 2026-12-24 missing from unresolved_business_days"));
}

#[test]
fn missing_and_malformed_remote_files_fail_with_exit_one() {
    let dir = TempDir::new().expect("tempdir");
    seed_local(dir.path());
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let empty_ctx = DriftContext {
        default_today: d(2026, 12, 26),
        fetcher: &StubFetcher(BTreeMap::new()),
    };
    assert_eq!(run(dir.path(), &[], &empty_ctx, &mut out, &mut err), 1);
    assert_eq!(String::from_utf8_lossy(&err).lines().count(), 9);

    let mut bad = clean_remote();
    bad.insert(SKILLS_PENALTIES_URL.to_owned(), Ok("{bad".into()));
    bad.insert(SITE_RATES_URL.to_owned(), Ok("{}".into()));
    bad.insert(
        OZFPA_GST_URL.to_owned(),
        Ok("reviewed_until: 2027-06-30\n".into()),
    );
    bad.insert(
        OZFPA_SG_URL.to_owned(),
        Ok("schedule:\n\n  - from: 2025-07-01\n    to: 2026-06-30\n  - other: 1\n".into()),
    );
    bad.insert(
        OZFPA_GIC_URL.to_owned(),
        Ok("schedule:\n  - from: 2027-01-01\nother:\n  rate: 0.1193\n".into()),
    );
    bad.insert(OZZIT_FINANCIAL_URL.to_owned(), Ok("empty".into()));
    bad.insert(ARP_PAYROLL_URL.to_owned(), Ok("empty".into()));
    let bad_ctx = DriftContext {
        default_today: d(2026, 12, 26),
        fetcher: &StubFetcher(bad),
    };
    err.clear();
    assert_eq!(run(dir.path(), &[], &bad_ctx, &mut out, &mut err), 1);
    let text = String::from_utf8_lossy(&err);
    for needle in [
        "invalid JSON",
        "missing tables array",
        "missing unresolved_business_days",
        "OzFPA gic.yaml 2027-01-01",
        "gst_bas.yaml registration_threshold",
        "Ozzit Financial.txt",
        "MonthEndgame payroll.rs SG_PERCENT",
        "MonthEndgame payroll.rs MAXIMUM_BASE",
    ] {
        assert!(text.contains(needle), "{needle} in {text}");
    }
}

#[test]
fn malformed_unresolved_business_days_section_fails_with_exit_one() {
    let dir = TempDir::new().expect("tempdir");
    seed_local(dir.path());
    let mut bad = clean_remote();
    bad.insert(
        OZFPA_SG_URL.to_owned(),
        Ok("unresolved_business_days:\n  - 2026-12-24\n  note: x\n".into()),
    );
    let ctx = DriftContext {
        default_today: d(2026, 12, 26),
        fetcher: &StubFetcher(bad),
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    assert_eq!(run(dir.path(), &[], &ctx, &mut out, &mut err), 1);
    let text = String::from_utf8_lossy(&err);
    assert!(
        text.contains("missing unresolved_business_days"),
        "expected malformed unresolved_business_days error in:\n{text}"
    );
}

#[test]
fn superseding_sg_rows_are_detected_and_quoted_unresolved_days_match() {
    let dir = TempDir::new().expect("tempdir");
    seed_local(dir.path());
    let mut m = clean_remote();
    m.insert(
        SITE_RATES_URL.to_owned(),
        Ok(SITE_OK.replace(
            r#"{"period_start":"2025-07-01","general_sg_rate_percent":"12.00"}"#,
            r#"{"period_start":"2025-07-01","general_sg_rate_percent":"12.00"},{"period_start":"2026-07-01","general_sg_rate_percent":"12.50"},{"period_start":"2027-07-01","general_sg_rate_percent":"13.00"}"#,
        )),
    );
    m.insert(
        OZFPA_SG_URL.to_owned(),
        Ok(format!(
            "{OZFPA_SG_OK}  - from: 2026-07-01\n    rate: 0.125\n  - from: 2027-07-01\n    rate: 0.13\n"
        )),
    );
    let ctx = DriftContext {
        default_today: d(2026, 12, 26),
        fetcher: &StubFetcher(m),
    };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    assert_eq!(run(dir.path(), &[], &ctx, &mut out, &mut err), 1);
    let text = String::from_utf8_lossy(&err);
    assert_eq!(text.lines().count(), 2, "{text}");
    for needle in [
        "super-guarantee.general_sg_rate_percent: found 12.5, expected 12",
        "OzFPA super_guarantee.yaml 2026-07-01: found 12.5, expected 12",
    ] {
        assert!(text.contains(needle), "{needle} in {text}");
    }
}

#[test]
fn ozzit_malformed_lists_and_duplicates_return_exit_one() {
    let dir = TempDir::new().expect("tempdir");
    seed_local(dir.path());
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let dup_fbt = format!("{OZZIT_OK}  FBT, 0.47,\n");
    for bad_ozzit in [
        "CapYears, no-brace\n",
        "CapYears, {2027\n",
        "CapYears, {2026}\n",
        "CapYears, {2027}\n",
        "CapYears, {2026; 2027}\nCapAmounts, {30000}\n",
        dup_fbt.as_str(),
    ] {
        let mut m = clean_remote();
        m.insert(OZZIT_FINANCIAL_URL.to_owned(), Ok(bad_ozzit.into()));
        let ctx = DriftContext {
            default_today: d(2026, 12, 26),
            fetcher: &StubFetcher(m),
        };
        err.clear();
        assert_eq!(
            run(dir.path(), &[], &ctx, &mut out, &mut err),
            1,
            "{bad_ozzit}"
        );
    }
}

#[test]
fn income_year_exceptions_and_cli_args_work() {
    let dir = TempDir::new().expect("tempdir");
    seed_local(dir.path());
    assert_eq!(run_offline(dir.path(), &["--help"], d(2027, 1, 15)).0, 0);
    assert_eq!(run_offline(dir.path(), &["--bad"], d(2027, 1, 15)).0, 2);
    // Month < 7 still maps to 2026-27, so exceptions pass on 2027-01-15.
    assert_eq!(run_offline(dir.path(), &["--offline"], d(2027, 1, 15)).0, 0);
    let (code, _, err) = run_offline(
        dir.path(),
        &["--offline", "--today", "2027-05-16"],
        d(2027, 1, 15),
    );
    assert_eq!(code, 1);
    assert!(err.contains("medicare-low-income-lower-threshold"));
    fs::write(
        dir.path().join(DATA_REL).join("lapsed-item-0999-00.json"),
        r#"{"id":"lapsed-item-0999-00","period":{"income_year":"0999-00"}}"#,
    )
    .expect("write lapsed");
    let (code, _, err) = run_offline(dir.path(), &["--offline"], d(2027, 1, 15));
    assert_eq!(code, 1);
    assert!(err.contains("lapsed-item ends at 0999-00, before 2026-27"));
}

#[test]
fn decimal_helpers_normalise_and_scale() {
    for (raw, want) in [
        (" 32,500.00 ", Some("32500")),
        ("1,234,567", Some("1234567")),
        ("0.00", Some("0")),
        ("12.340", Some("12.34")),
        ("1,2", None),
        ("1,,000", None),
        (",500", None),
        ("5,", None),
        ("1234,567", None),
        ("0.12,34", None),
        ("", None),
        (".5", None),
        ("5.", None),
        ("1a", None),
        ("1.2b", None),
    ] {
        assert_eq!(norm_decimal(raw).as_deref(), want, "{raw:?}");
    }
    assert_eq!(scale_100("0.12").as_deref(), Some("12"));
    assert_eq!(scale_100("0.1193").as_deref(), Some("11.93"));
    assert_eq!(scale_100("bad"), None);
}

fn assert_local_errors(cases: &[(&str, &[u8])]) {
    for &(rel, bytes) in cases {
        let dir = TempDir::new().expect("case dir");
        seed_local(dir.path());
        fs::write(dir.path().join(rel), bytes).expect("write case");
        assert_eq!(
            run_offline(dir.path(), &["--offline"], d(2026, 12, 26)).0,
            1,
            "{rel}"
        );
    }
}

#[test]
fn local_rates_and_holiday_errors_return_exit_1() {
    let bad_gic = RATES_RS.replace("1193", "1150");
    assert_local_errors(&[
        (RS_REL, b"const NO_TABLE: u32 = 0;"),
        (RS_REL, b"pub(super) const GIC: [(&str, u32); 0] = [];"),
        (
            RS_REL,
            b"pub(super) const GIC: [(&str, u32); 1] = [(\"2027-01-01\", bad)];",
        ),
        (RS_REL, &[0xff, 0xfe]),
        (RS_REL, bad_gic.as_bytes()),
        (BD_REL, b"{bad"),
        (BD_REL, b"{}"),
        (BD_REL, br#"{"unresolved_days":[]}"#),
        (BD_REL, br#"{"unresolved_days":[{}]}"#),
        (BD_REL, br#"{"unresolved_days":[{"date":"bad"}]}"#),
    ]);
    let missing = TempDir::new().expect("missing");
    seed_local(missing.path());
    fs::remove_file(missing.path().join(DATA_REL).join("fbt-rate.json")).expect("rm");
    assert_eq!(
        run_offline(missing.path(), &["--offline"], d(2026, 12, 26)).0,
        1
    );
}

#[test]
fn local_income_year_and_duplicate_id_errors_return_exit_1() {
    assert_local_errors(&[
        ("packages/au-tax-rates-data/data/fbt-rate.json", b"{bad"),
        (
            "packages/au-tax-rates-data/data/fbt-rate.json",
            br#"{"value":47}"#,
        ),
        (
            "packages/au-tax-rates-data/data/fbt-rate.json",
            br#"{"id":"fbt-rate","value":true}"#,
        ),
        (
            "packages/au-tax-rates-data/data/dup-fbt.json",
            br#"{"id":"fbt-rate","value":47}"#,
        ),
        (
            "packages/au-tax-rates-data/data/bad-iy-type.json",
            br#"{"id":"bad-iy-type","period":{"income_year":2026}}"#,
        ),
        (
            "packages/au-tax-rates-data/data/bad-iy-span.json",
            br#"{"id":"bad-iy-span","period":{"income_year":"2025-27"}}"#,
        ),
        (
            "packages/au-tax-rates-data/data/bad-iy-short.json",
            br#"{"id":"bad-iy-short","period":{"income_year":"999-00"}}"#,
        ),
        (
            "packages/au-tax-rates-data/data/bad-iy-nodash.json",
            br#"{"id":"bad-iy-nodash","period":{"income_year":"202627"}}"#,
        ),
    ]);
}
