// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Command runs the frozen corpus cannot replay: those that read the machine's
//! clock, which differs on every replay, and those that name a directory or a
//! symlink, which a frozen file set cannot hold.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const ROOT: &str = env!("CARGO_MANIFEST_DIR");
const HEADER: &str = "employee_id,payment_date,sg_amount,remitted_date,fund_received_date,\
                      first_contribution_to_fund,out_of_cycle,next_standard_payday,defined_benefit\n";

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("payday-cli-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn run(dir: &Path, args: &[&str]) -> (i32, String, String) {
    let out: Output = Command::new(env!("CARGO_BIN_EXE_payday-super-check"))
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    (
        out.status.code().unwrap(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

fn write(dir: &Path, name: &str, rows: &str) -> String {
    let path = dir.join(name);
    std::fs::write(&path, format!("{HEADER}{rows}")).unwrap();
    path.to_string_lossy().into_owned()
}

#[test]
fn a_receipt_in_january_2027_is_priced_at_that_quarters_rate() {
    // Due 10 December 2026: 21 days at 11.51% a year, then 15 at 11.93%, compounding daily.
    let dir = scratch("january");
    let header = HEADER.replace('\n', ",matched_amount\n");
    let row = "E1,2026-12-01,1200.00,2027-01-14,2027-01-15,no,no,,no,1200.00\n";
    std::fs::write(dir.join("pay.csv"), header + row).unwrap();
    let (code, out, err) = run(
        &dir,
        &["pay.csv", "--as-at", "2027-01-20", "-o", "report.csv"],
    );
    assert_eq!((code, err.as_str()), (2, ""));
    let daily = |rate: f64, days: i32| (1.0 + rate / 100.0 / 365.0).powi(days);
    let interest = 1200.0 * (daily(11.51, 21) * daily(11.93, 15) - 1.0);
    assert_eq!(format!("{interest:.2}"), "13.91");
    assert!(
        out.contains("notional earnings $13.91  experimental SG charge estimate $13.91 - $22.25"),
        "{out}"
    );
}

#[test]
fn a_may_2027_payday_past_the_last_gic_rate_shows_no_charge_total() {
    let dir = scratch("may-2027");
    write(&dir, "pay.csv", "E1,2027-05-06,1200.00,,,no,no,,no\n");
    // No rate can be published yet for a line unpaid at this date.
    let as_at = ["--as-at", "2028-12-01"];
    let (code, out, err) = run(&dir, &["pay.csv", as_at[0], as_at[1], "-o", "report.csv"]);
    assert_eq!((code, err.as_str()), (2, ""));
    let total = "Total across 1 line(s): shortfall $1200.00; \
                 notional earnings and SG charge estimate not assessed.";
    assert!(out.contains(total), "{out}");
    assert!(!out.contains("$0.00"), "{out}");
}

/// The review pack's and the evidence pack's sentence on the SG-charge range.
fn pack_ranges(name: &str, rows: &str) -> [String; 2] {
    let dir = scratch(name);
    let header = HEADER.replace('\n', ",matched_amount\n");
    std::fs::write(dir.join("pay.csv"), header + rows).unwrap();
    // No rate can be published yet for a line unpaid at this date.
    let as_at = ["--as-at", "2028-12-01"];
    let check = ["pay.csv", as_at[0], as_at[1], "-o", "report.csv"];
    run(&dir, &check);
    run(&dir, &["review-pack", "report.csv", "-o", "review.md"]);
    let evidence = ["evidence-pack", "pay.csv", as_at[0], as_at[1], "-o", "pack"];
    run(&dir, &evidence);
    ["review.md", "pack/practitioner-review.md"].map(|file| {
        let text = std::fs::read_to_string(dir.join(file)).unwrap();
        let line = text
            .lines()
            .find(|l| l.contains("SG-charge range"))
            .unwrap();
        line.to_owned()
    })
}

#[test]
fn a_pack_never_shows_an_unassessed_charge_as_nil() {
    let unpaid = "E1,2027-01-05,1200.00,,,no,no,,no,\n";
    let late = "E2,2027-01-05,500.00,2027-01-22,2027-01-25,no,no,,no,500.00\n";
    let on_time = "E3,2027-01-05,500.00,2027-01-06,2027-01-07,no,no,,no,500.00\n";
    for text in pack_ranges("range-none", &format!("{unpaid}{on_time}")) {
        assert!(text.contains("is **not assessed**: no such row"), "{text}");
        assert!(!text.contains('$'), "{text}");
    }
    for text in pack_ranges("range-some", &format!("{unpaid}{late}")) {
        assert!(text.contains("is **$1.80 to $2.88**."), "{text}");
        let outside = "1 of those row(s) carry no estimate and are outside the range.";
        assert!(text.contains(outside), "{text}");
    }
    for text in pack_ranges("range-all", late) {
        assert!(text.contains("is **$1.80 to $2.88**."), "{text}");
        assert!(text.ends_with("it is not an ATO assessment."), "{text}");
    }
    let unknown = "E4,2026-09-16,500.00,,2026-09-29,no,no,,no,500.00\n";
    for text in pack_ranges("range-unknown", &format!("{unknown}{on_time}")) {
        assert_eq!(
            text,
            "There are no LATE or UNPAID rows, so no experimental SG-charge range is shown. \
             1 UNKNOWN row(s) remain unresolved."
        );
    }
    for text in pack_ranges("range-nil", on_time) {
        assert!(text.contains("is **$0.00 to $0.00**."), "{text}");
        assert!(text.ends_with("it is not an ATO assessment."), "{text}");
    }
}

#[test]
fn an_input_that_cannot_be_read_is_named() {
    let dir = scratch("unreadable");
    let folder = dir.join("pay.csv");
    std::fs::create_dir(&folder).unwrap();
    let shown = folder.to_string_lossy().into_owned();
    let (code, _, err) = run(&dir, &[&shown, "-o", "report.csv", "--as-at", "2026-08-10"]);
    assert_eq!(code, 1);
    assert!(
        err.starts_with(&format!("error: cannot read {shown}: ")),
        "{err}"
    );

    std::fs::create_dir(dir.join("folder.csv")).unwrap();
    let (code, _, err) = run(&dir, &["review-pack", "folder.csv", "-o", "pack.md"]);
    assert_eq!(code, 1);
    assert!(err.starts_with("error: cannot read "), "{err}");

    let super_file = write(&dir, "super.csv", "");
    let (code, _, err) = run(
        &dir,
        &[
            "import",
            "--payroll",
            &shown,
            "--super",
            &super_file,
            "-o",
            "out.csv",
        ],
    );
    assert_eq!(code, 1);
    assert!(
        err.starts_with("error: cannot read ") && err.contains(&shown),
        "{err}"
    );
    assert!(!err.contains("Traceback"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn runs_without_an_as_at_date_keep_their_refusals() {
    let dir = scratch("clock");
    let target = write(&dir, "pay.csv", "E1,2026-07-09,600.00,,,no,no,,no\n");
    let (code, _, err) = run(&dir, &[&target, "-o", &target]);
    assert_eq!(code, 1);
    assert!(err.contains("overwrite the input"), "{err}");
    assert!(
        std::fs::read_to_string(&target)
            .unwrap()
            .starts_with("employee_id,payment_date")
    );

    let (code, _, err) = run(&dir, &["nope.csv"]);
    assert_eq!(code, 1);
    assert!(err.contains("error:"), "{err}");

    let old = write(&dir, "old.csv", "E1,2026-06-30,600.00,,,no,no,,no\n");
    let (code, _, err) = run(&dir, &[&old, "-o", "r.csv"]);
    assert_eq!(code, 1);
    assert!(err.contains("old quarterly SG law"), "{err}");

    let sentinel = write(
        &dir,
        "sentinel.csv",
        "E9,2026-07-09,100.00,,9999-12-31,no,no,,no\n",
    );
    let (code, _, err) = run(&dir, &[&sentinel, "-o", "r.csv"]);
    assert_eq!(code, 1);
    assert!(err.contains("not a real date"), "{err}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_defaulted_as_at_is_named_in_a_notice() {
    let dir = scratch("as-at");
    let input = write(
        &dir,
        "contributions.csv",
        "E1,2026-08-06,600.00,2026-08-07,2026-08-10,no,no,,no\n",
    );
    let before = jiff::ZonedDateTime::now().date().to_string();
    let (code, _, err) = run(&dir, &[&input, "-o", "report.csv"]);
    let after = jiff::ZonedDateTime::now().date().to_string();
    assert!(code == 0 || code == 2, "{code}: {err}");
    assert!(
        err.contains("note: --as-at not supplied; assuming"),
        "{err}"
    );
    assert!(err.contains(&before) || err.contains(&after), "{err}");
    assert!(err.contains("machine's clock"), "{err}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The defaulted as-at is the calendar date in the machine's time zone: at UTC+14
/// and at UTC-12 it is the UTC clock's date moved by that offset, which differs
/// from the UTC date for at least one of them at any moment. `TZ` sets the zone
/// on every platform, Windows included, as a POSIX rule or an IANA name; a `TZ`
/// that names no zone gives UTC's date.
#[test]
fn a_defaulted_as_at_is_the_date_in_the_local_time_zone() {
    let dir = scratch("as-at-zone");
    let input = write(
        &dir,
        "contributions.csv",
        "E1,2026-08-06,600.00,2026-08-07,2026-08-10,no,no,,no\n",
    );
    for (tz, hours) in [
        ("XYZ-14", 14),
        ("XYZ+12", -12),
        ("Pacific/Kiritimati", 14),
        ("Etc/GMT+12", -12),
        ("Not/A_Zone", 0),
    ] {
        let zone = jiff::tz::TimeZone::fixed(jiff::tz::offset(hours));
        let today = || {
            jiff::Timestamp::now()
                .to_zoned_datetime(zone.clone())
                .date()
        };
        let before = today();
        let out = Command::new(env!("CARGO_BIN_EXE_payday-super-check"))
            .args([&input, "-o", "report.csv"])
            .current_dir(&dir)
            .env("TZ", tz)
            .output()
            .unwrap();
        let after = today();
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            [before, after]
                .iter()
                .any(|day| err.contains(&format!("assuming {day} from"))),
            "{tz}: {err}"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_existing_evidence_pack_directory_is_preserved() {
    let dir = scratch("pack");
    let output = dir.join("pack");
    std::fs::create_dir(&output).unwrap();
    let sentinel = output.join("decision-log.md");
    std::fs::write(&sentinel, "previous human decisions").unwrap();
    let fixture = Path::new(ROOT)
        .join("evaluation/payday_super_evidence/fixtures/timely_remittance_no_receipt.csv");
    let (code, _, err) = run(
        &dir,
        &[
            "evidence-pack",
            &fixture.to_string_lossy(),
            "--as-at",
            "2026-08-10",
            "-o",
            "pack",
        ],
    );
    assert_eq!(code, 1);
    assert!(err.contains("already exists"), "{err}");
    assert_eq!(
        std::fs::read_to_string(&sentinel).unwrap(),
        "previous human decisions"
    );
    assert_eq!(std::fs::read_dir(&output).unwrap().count(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_practitioner_pack_replaces_a_symlink_rather_than_its_target() {
    let dir = scratch("link");
    let report = run(
        &dir,
        &[
            &Path::new(ROOT)
                .join("examples/sample_payrun_no_transition.csv")
                .to_string_lossy(),
            "--as-at",
            "2026-08-10",
            "-o",
            "report.csv",
        ],
    );
    assert!(report.0 == 0 || report.0 == 2, "{report:?}");
    let target = dir.join("elsewhere.md");
    std::fs::write(&target, "leave me").unwrap();
    let output = dir.join("practitioner-review.md");
    #[cfg(unix)]
    let linked = std::os::unix::fs::symlink(&target, &output);
    #[cfg(windows)]
    let linked = std::os::windows::fs::symlink_file(&target, &output);
    if linked.is_err() {
        // Creating a symlink needs a privilege Windows does not always grant.
        let _ = std::fs::remove_dir_all(&dir);
        return;
    }
    let (code, _, err) = run(
        &dir,
        &["review-pack", "report.csv", "-o", "practitioner-review.md"],
    );
    assert!(code == 0 || code == 2, "{code}: {err}");
    let meta = std::fs::symlink_metadata(&output).unwrap();
    assert!(meta.is_file() && !meta.file_type().is_symlink());
    assert!(
        std::fs::read_to_string(&output)
            .unwrap()
            .contains("# Payday Super Practitioner Review Pack")
    );
    assert_eq!(std::fs::read_to_string(&target).unwrap(), "leave me");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_flag_given_twice_is_read_once() {
    let dir = scratch("twice");
    let target = write(&dir, "pay.csv", "E1,2026-07-09,600.00,,,no,no,,no\n");
    let (code, _, err) = run(
        &dir,
        &[
            &target,
            "-o",
            "report.csv",
            "--as-at",
            "2026-08-10",
            "--allow-stale-gic",
            "--allow-stale-gic",
        ],
    );
    assert!(!err.contains("unrecognized"), "{err}");
    assert_eq!(code, 2, "{err}");
}
