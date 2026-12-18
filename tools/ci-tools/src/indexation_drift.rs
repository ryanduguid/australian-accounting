// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Automated read-only ABS SDMX and statutory rate-record indexation drift check.
//!
//! Checks that bundled MCP rate records match canonical sources, flags dated
//! records in `packages/au-tax-rates-data/data/` whose `effective_to` falls
//! within [`crate::WARN_DAYS`], and compares the latest public ABS SDMX
//! `CPI`, `CPI_Q`, `WPI` and `AWE` observations against the newest review date.

use std::collections::BTreeMap;
use std::fmt::Display;
use std::fs;
use std::io::{Read, Write};
use std::path::Path;
use std::time::Duration;

use chrono::NaiveDate;
use serde_json::Value;

use crate::{WARN_DAYS, sync_rates};

const USAGE: &str = "usage: ci-tools indexation-drift [--offline] [--today YYYY-MM-DD]";
const MAX_BODY_BYTES: u64 = 2 * 1024 * 1024;
const TIMEOUT_SECS: u64 = 30;
const RATE_DATA_DIR: &str = "packages/au-tax-rates-data/data";

/// Public unauthenticated ABS Data API SDMX CSV endpoints (`lastNObservations=1`).
pub const ABS_SERIES: &[(&str, &str)] = &[
    (
        "CPI_M",
        "https://data.api.abs.gov.au/rest/data/ABS,CPI,2.0.0/1.10001.10.50.M?lastNObservations=1",
    ),
    (
        "CPI_Q",
        "https://data.api.abs.gov.au/rest/data/ABS,CPI,2.0.0/1.10001.10.50.Q?lastNObservations=1",
    ),
    (
        "WPI_Q",
        "https://data.api.abs.gov.au/rest/data/ABS,WPI,1.2.0/1.THRPEB.7.TOT.10.AUS.Q?lastNObservations=1",
    ),
    (
        "AWE_S",
        "https://data.api.abs.gov.au/rest/data/ABS,AWE,1.0.0/1.1.3.7.TOT.10.AUS.S?lastNObservations=1",
    ),
];

/// Transport abstraction so live ABS drift checks stay 100% testable offline.
pub trait HttpFetcher {
    fn fetch_csv(&self, url: &str) -> Result<String, String>;
}

/// Strict HTTPS-only ABS CSV fetcher (no redirects, 30 s timeout, 2 MiB cap).
pub struct LiveFetcher;

fn io_err<T, E: Display>(path: &Path, res: Result<T, E>) -> Result<T, String> {
    res.map_err(|err| format!("{}: {err}", path.display()))
}

fn read_bounded(reader: &mut dyn Read, url: &str, max_bytes: u64) -> Result<String, String> {
    let mut buf = Vec::new();
    reader
        .take(max_bytes.saturating_add(1))
        .read_to_end(&mut buf)
        .map_err(|err| format!("reading {url}: {err}"))?;
    if buf.len() as u64 > max_bytes {
        return Err(format!("{url} exceeded {max_bytes} bytes"));
    }
    String::from_utf8(buf).map_err(|err| format!("non-UTF-8 response from {url}: {err}"))
}

fn fetch_with_policy(url: &str, https_only: bool) -> Result<String, String> {
    if https_only && !url.starts_with("https://") {
        return Err(format!("refusing non-HTTPS URL: {url}"));
    }
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .https_only(https_only)
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(TIMEOUT_SECS)))
        .http_status_as_error(true)
        .build()
        .into();
    let response = agent
        .get(url)
        .header("Accept", "text/csv")
        .header("User-Agent", "australian-accounting ci-tools")
        .call()
        .map_err(|err| format!("GET {url}: {err}"))?;
    let mut reader = response.into_body().into_reader();
    read_bounded(&mut reader, url, MAX_BODY_BYTES)
}

impl HttpFetcher for LiveFetcher {
    fn fetch_csv(&self, url: &str) -> Result<String, String> {
        fetch_with_policy(url, true)
    }
}

/// Convert an ABS `TIME_PERIOD` (`YYYY-MM`, `YYYY-Qn`, `YYYY-Sn`) to its end date.
pub fn abs_period_end(period: &str) -> Option<NaiveDate> {
    let (y, m) = period.trim().split_once('-')?;
    let year: i32 = y.parse().ok()?;
    if let Some(q) = m.strip_prefix('Q').and_then(|n| n.parse::<u32>().ok()) {
        return match q {
            1 => NaiveDate::from_ymd_opt(year, 3, 31),
            2 => NaiveDate::from_ymd_opt(year, 6, 30),
            3 => NaiveDate::from_ymd_opt(year, 9, 30),
            4 => NaiveDate::from_ymd_opt(year, 12, 31),
            _ => None,
        };
    }
    if let Some(s) = m.strip_prefix('S').and_then(|n| n.parse::<u32>().ok()) {
        return match s {
            1 => NaiveDate::from_ymd_opt(year, 5, 31),
            2 => NaiveDate::from_ymd_opt(year, 11, 30),
            _ => None,
        };
    }
    let month: u32 = m.parse().ok()?;
    let (ny, nm) = if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };
    NaiveDate::from_ymd_opt(ny, nm, 1)?.pred_opt()
}

/// Extract the latest `(TIME_PERIOD, OBS_VALUE)` from an ABS SDMX CSV response.
pub fn parse_latest_abs_csv(csv: &str) -> Result<(String, String), String> {
    let mut lines = csv.lines().map(str::trim).filter(|l| !l.is_empty());
    let header = lines
        .next()
        .ok_or_else(|| "empty ABS CSV response".to_owned())?;
    let cols: Vec<&str> = header.split(',').collect();
    let period_idx = cols
        .iter()
        .position(|c| *c == "TIME_PERIOD")
        .ok_or_else(|| "ABS CSV missing TIME_PERIOD column".to_owned())?;
    let val_idx = cols
        .iter()
        .position(|c| *c == "OBS_VALUE")
        .ok_or_else(|| "ABS CSV missing OBS_VALUE column".to_owned())?;
    let row = lines
        .next_back()
        .ok_or_else(|| "ABS CSV contained no data rows".to_owned())?;
    let fields: Vec<&str> = row.split(',').collect();
    let period = fields
        .get(period_idx)
        .copied()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "ABS CSV row missing TIME_PERIOD".to_owned())?;
    let value = fields
        .get(val_idx)
        .copied()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "ABS CSV row missing OBS_VALUE".to_owned())?;
    Ok((period.to_owned(), value.to_owned()))
}

fn family_key(id: &str) -> String {
    let parts: Vec<&str> = id.split('-').collect();
    let n = parts.len();
    if n >= 3 && parts[n - 2].len() == 4 && parts[n - 2].bytes().all(|b| b.is_ascii_digit()) {
        return parts[..n - 2].join("-");
    }
    if n >= 4
        && parts[n - 1].len() == 4
        && parts[n - 1].bytes().all(|b| b.is_ascii_digit())
        && matches!(parts[n - 2], "mar" | "jun" | "sep" | "dec" | "year")
    {
        return parts[..n - 3].join("-");
    }
    id.to_owned()
}

fn inspect_rate_records(root: &Path, today: NaiveDate) -> Result<(NaiveDate, Vec<String>), String> {
    let dir = root.join(RATE_DATA_DIR);
    let mut latest_review: Option<NaiveDate> = None;
    let mut latest_end_by_family: BTreeMap<String, (String, NaiveDate)> = BTreeMap::new();
    for entry in io_err(&dir, fs::read_dir(&dir))? {
        let path = io_err(&dir, entry)?.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let text = io_err(&path, fs::read_to_string(&path))?;
        let val: Value = io_err(&path, serde_json::from_str(&text))?;
        if let Some(date) = val
            .get("retrieved_at")
            .and_then(Value::as_str)
            .and_then(|s| s.get(..10))
            .and_then(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok())
        {
            latest_review = Some(latest_review.map_or(date, |prev| prev.max(date)));
        }
        let id = val.get("id").and_then(Value::as_str).unwrap_or("");
        if let Some(end) = val
            .pointer("/period/effective_to")
            .and_then(Value::as_str)
            .and_then(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok())
        {
            let key = family_key(id);
            if latest_end_by_family
                .get(&key)
                .is_none_or(|(_, existing)| end > *existing)
            {
                latest_end_by_family.insert(key, (id.to_owned(), end));
            }
        }
    }
    let newest =
        latest_review.ok_or_else(|| "no retrieved_at dates found in rate data".to_owned())?;
    let mut warnings = Vec::new();
    for (family, (id, end)) in latest_end_by_family {
        if family == "instant-asset-write-off-threshold" {
            continue;
        }
        let days_left = (end - today).num_days();
        if days_left < WARN_DAYS {
            warnings.push(format!(
                "rate record family {family} ({id}) ends on {end} ({days_left} days left)"
            ));
        }
    }
    Ok((newest, warnings))
}

fn parse_args(args: &[String], default_today: NaiveDate) -> Result<(bool, NaiveDate), String> {
    let mut offline = false;
    let mut today = default_today;
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        if arg == "--offline" {
            offline = true;
        } else if arg == "--today" {
            let raw = iter.next().ok_or_else(|| USAGE.to_owned())?;
            today = NaiveDate::parse_from_str(raw, "%Y-%m-%d")
                .map_err(|_| format!("invalid --today date: {raw}"))?;
        } else {
            return Err(USAGE.to_owned());
        }
    }
    Ok((offline, today))
}

fn check_abs_series(
    newest_review: NaiveDate,
    fetcher: &dyn HttpFetcher,
    out: &mut dyn Write,
    failures: &mut Vec<String>,
) {
    for &(name, url) in ABS_SERIES {
        match fetcher
            .fetch_csv(url)
            .and_then(|csv| parse_latest_abs_csv(&csv))
        {
            Ok((period, value)) => {
                let _ = writeln!(
                    out,
                    "indexation-drift: ABS {name} latest={period} ({value})"
                );
                if let Some(end) = abs_period_end(&period)
                    && end > newest_review
                {
                    failures.push(format!(
                        "ABS {name} published {period} (ends {end}) after latest rate review {newest_review}"
                    ));
                }
            }
            Err(msg) => failures.push(format!("ABS {name}: {msg}")),
        }
    }
}

/// Run the indexation drift check; returns 0 when current, 1 on drift/error, 2 on usage.
pub fn run(
    root: &Path,
    args: &[String],
    default_today: NaiveDate,
    fetcher: &dyn HttpFetcher,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> u8 {
    let (offline, today) = match parse_args(args, default_today) {
        Ok(parsed) => parsed,
        Err(msg) => {
            let _ = writeln!(err, "{msg}");
            return 2;
        }
    };
    let mut failures = match sync_rates::check_sync(root) {
        Ok(drift) => drift,
        Err(msg) => vec![msg],
    };
    let newest_review = match inspect_rate_records(root, today) {
        Ok((newest, warnings)) => {
            failures.extend(warnings);
            newest
        }
        Err(msg) => {
            let _ = writeln!(err, "indexation-drift: {msg}");
            return 1;
        }
    };
    let _ = writeln!(
        out,
        "indexation-drift: newest au-tax-rates-data review date is {newest_review}"
    );
    if !offline {
        check_abs_series(newest_review, fetcher, out, &mut failures);
    }
    if failures.is_empty() {
        let _ = writeln!(out, "indexation-drift: no indexation drift detected");
        0
    } else {
        for line in failures {
            let _ = writeln!(err, "indexation-drift: {line}");
        }
        1
    }
}

#[cfg(test)]
mod unit_tests {
    use super::*;
    use std::io;
    use std::net::TcpListener;
    use std::thread;

    struct FailingReader;
    impl Read for FailingReader {
        fn read(&mut self, _buf: &mut [u8]) -> io::Result<usize> {
            Err(io::Error::other("read boom"))
        }
    }

    #[test]
    fn live_fetcher_and_bounded_reader_cover_https_error_and_loopback() {
        let err = LiveFetcher
            .fetch_csv("http://example.invalid/data.csv")
            .expect_err("non-https rejected");
        assert!(err.contains("non-HTTPS"));
        assert!(read_bounded(&mut FailingReader, "https://example.invalid", 10).is_err());
        let mut cursor = io::Cursor::new(b"123456".as_slice());
        assert_eq!(
            read_bounded(&mut cursor, "https://example.invalid", 6).expect("at limit"),
            "123456"
        );
        let mut over = io::Cursor::new(b"1234567".as_slice());
        assert!(read_bounded(&mut over, "https://example.invalid", 6).is_err());

        let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback");
        let addr = listener.local_addr().expect("addr");
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept");
            let mut req = [0u8; 512];
            let _ = stream.read(&mut req);
            let body = "TIME_PERIOD,OBS_VALUE\n2026-Q3,103.64\n";
            let resp = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = stream.write_all(resp.as_bytes());
        });
        let csv = fetch_with_policy(&format!("http://{addr}/csv"), false).expect("loopback fetch");
        server.join().expect("server join");
        assert_eq!(
            parse_latest_abs_csv(&csv).expect("parse"),
            ("2026-Q3".into(), "103.64".into())
        );
        assert!(fetch_with_policy(&format!("http://{addr}/closed"), false).is_err());
    }
}
