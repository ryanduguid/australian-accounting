// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Fix the release's serve-until and GIC-until dates.
//! `CONNECTOR_SERVE_UNTIL` is the first day every tool call is refused: the
//! earliest of the day before the next 1 July after the build and the
//! business-day calendar's `verified_until`. `CONNECTOR_GIC_UNTIL` is the end
//! of the GIC table's last quarter, the first day `calc_payday_super_deadline`
//! is refused (inclusive, matching `CONNECTOR_SERVE_UNTIL`). Both payday
//! tables are watched by `.github/ci/check_rate_expiry.py`. The build date is
//! SOURCE_DATE_EPOCH when set, so a release build is reproducible.
//! AUS_ACCOUNTING_CONNECTOR_SERVE_UNTIL may bring `CONNECTOR_SERVE_UNTIL`
//! earlier, never later.
use jiff::{Timestamp, civil::Date, tz::TimeZone};
use std::{env, fs};

const DATA: &str = "../../packages/payday-super-checker/data";

fn table(name: &str) -> serde_json::Value {
    let path = format!("{DATA}/{name}");
    println!("cargo::rerun-if-changed={path}");
    serde_json::from_str(&fs::read_to_string(&path).expect(&path)).expect(&path)
}

/// A date written exactly as YYYY-MM-DD. The parser alone also takes forms such
/// as "2027-6-30", "+ 2027-06-30" and "-187-06-30", which chrono and jiff do not
/// agree on, so anything that does not write back to the same text is refused.
fn day(text: &str) -> Date {
    let date = Date::strptime("%Y-%m-%d", text).expect(text);
    assert_eq!(date.to_string(), text, "not a YYYY-MM-DD date");
    date
}

fn main() {
    for name in [
        "SOURCE_DATE_EPOCH",
        "AUS_ACCOUNTING_CONNECTOR_SERVE_UNTIL",
        "AUS_ACCOUNTING_CONNECTOR_COMMIT",
    ] {
        println!("cargo::rerun-if-env-changed={name}");
    }
    let instant = match env::var("SOURCE_DATE_EPOCH") {
        Ok(seconds) => Timestamp::from_second(seconds.parse().expect("SOURCE_DATE_EPOCH"))
            .expect("SOURCE_DATE_EPOCH"),
        Err(_) => Timestamp::now(),
    };
    let built = TimeZone::UTC.to_datetime(instant).date();
    let july = Date::new(built.year(), 7, 1).unwrap();
    let next_july = if built < july {
        july
    } else {
        Date::new(built.year() + 1, 7, 1).unwrap()
    };
    let gic_end = table("gic_rates.json")["quarters"]
        .as_array()
        .expect("quarters")
        .iter()
        .map(|quarter| day(quarter["to"].as_str().expect("to")))
        .max()
        .expect("a GIC quarter");
    let verified_until = day(table("business_days.json")["verified_until"]
        .as_str()
        .expect("verified_until"));
    let mut serve_until = next_july.yesterday().unwrap().min(verified_until);
    if let Ok(earlier) = env::var("AUS_ACCOUNTING_CONNECTOR_SERVE_UNTIL") {
        let earlier = day(&earlier);
        assert!(
            earlier <= serve_until,
            "the serve-until override can only bring the date earlier"
        );
        serve_until = earlier;
    }
    println!("cargo::rustc-env=CONNECTOR_SERVE_UNTIL={serve_until}");
    println!("cargo::rustc-env=CONNECTOR_GIC_UNTIL={gic_end}");
    let commit = env::var("AUS_ACCOUNTING_CONNECTOR_COMMIT").unwrap_or_else(|_| "unknown".into());
    println!("cargo::rustc-env=CONNECTOR_COMMIT={commit}");
}
