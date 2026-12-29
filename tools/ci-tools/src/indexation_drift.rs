// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Automated read-only ABS SDMX and statutory rate-record indexation drift check.
//!
//! Checks that bundled MCP rate records match canonical sources, flags dated
//! records in `packages/au-tax-rates-data/data/` whose `effective_to` falls
//! within [`crate::WARN_DAYS`] without an open-ended successor, and compares
//! live public ABS SDMX `CPI_M`, `CPI_Q`, `WPI_Q` and `AWE_S` periods against
//! the last reviewed ABS periods.

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::Path;
use std::time::Duration;

use chrono::NaiveDate;
use serde_json::Value;

use crate::WARN_DAYS;
use crate::sync_rates::{self, list_json_paths, path_err, read_file_bytes};

const USAGE: &str = "usage: ci-tools indexation-drift [--offline] [--today YYYY-MM-DD] [--help]";
const MAX_BODY_BYTES: u64 = 2 * 1024 * 1024;
const TIMEOUT_SECS: u64 = 30;
const RATE_DATA_DIR: &str = "packages/au-tax-rates-data/data";

/// Public unauthenticated ABS Data API SDMX CSV endpoints and last reviewed periods.
pub const ABS_SERIES: &[(&str, &str, &str)] = &[
    (
        "CPI_M",
        concat!(
            "https://data.api.abs.gov.au/rest/data/",
            "ABS,CPI,2.0.0/1.10001.10.50.M?lastNObservations=1",
        ),
        "2026-10",
    ),
    (
        "CPI_Q",
        concat!(
            "https://data.api.abs.gov.au/rest/data/",
            "ABS,CPI,2.0.0/1.10001.10.50.Q?lastNObservations=1",
        ),
        "2026-Q3",
    ),
    (
        "WPI_Q",
        concat!(
            "https://data.api.abs.gov.au/rest/data/",
            "ABS,WPI,1.2.0/1.THRPEB.7.TOT.10.AUS.Q?lastNObservations=1",
        ),
        "2026-Q3",
    ),
    (
        "AWE_S",
        concat!(
            "https://data.api.abs.gov.au/rest/data/",
            "ABS,AWE,1.0.0/1.1.3.7.TOT.10.AUS.S?lastNObservations=1",
        ),
        "2026-S1",
    ),
];

/// Transport abstraction so live drift checks stay 100% testable offline.
pub trait HttpFetcher {
    fn fetch_text(&self, url: &str, accept: &str) -> Result<String, String>;

    fn fetch_csv(&self, url: &str) -> Result<String, String> {
        self.fetch_text(url, "text/csv")
    }
}

/// Strict HTTPS-only fetcher (no redirects, 30 s timeout, 2 MiB cap).
pub struct LiveFetcher;

/// Context passed into [`run`] (`<= 5` parameters).
pub struct DriftContext<'a> {
    pub default_today: NaiveDate,
    pub fetcher: &'a dyn HttpFetcher,
}

#[derive(PartialEq, Eq)]
enum TlsPolicy {
    HttpsOnly,
    #[cfg(test)]
    LoopbackHttp,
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

fn fetch_with_policy(url: &str, accept: &str, policy: TlsPolicy) -> Result<String, String> {
    let https_only = policy == TlsPolicy::HttpsOnly;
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
    let request = || {
        agent
            .get(url)
            .header("Accept", accept)
            .header("User-Agent", "australian-accounting ci-tools")
            .call()
    };
    let response = match request() {
        Err(ureq::Error::StatusCode(500 | 502 | 503 | 504)) => request(),
        result => result,
    }
    .map_err(|err| format!("GET {url}: {err}"))?;
    let mut reader = response.into_body().into_reader();
    read_bounded(&mut reader, url, MAX_BODY_BYTES)
}

impl HttpFetcher for LiveFetcher {
    fn fetch_text(&self, url: &str, accept: &str) -> Result<String, String> {
        fetch_with_policy(url, accept, TlsPolicy::HttpsOnly)
    }
}

fn strict_iso_date(raw: &str) -> Option<NaiveDate> {
    if raw.len() != 10
        || raw.as_bytes()[4] != b'-'
        || raw.as_bytes()[7] != b'-'
        || !raw
            .bytes()
            .enumerate()
            .all(|(i, b)| matches!(i, 4 | 7) || b.is_ascii_digit())
    {
        return None;
    }
    NaiveDate::parse_from_str(raw, "%Y-%m-%d").ok()
}

/// Convert an ABS `TIME_PERIOD` (`YYYY-MM`, `YYYY-Qn`, `YYYY-Sn`) to its end date.
#[must_use]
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
    if !(1..=12).contains(&month) {
        return None;
    }
    let (ny, nm) = if month == 12 {
        (year.checked_add(1)?, 1)
    } else {
        (year, month + 1)
    };
    NaiveDate::from_ymd_opt(ny, nm, 1)?.pred_opt()
}

fn split_csv_row(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    let mut chars = line.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '"' if in_quotes && chars.peek() == Some(&'"') => {
                chars.next();
                current.push('"');
            }
            '"' => in_quotes = !in_quotes,
            ',' if !in_quotes => fields.push(std::mem::take(&mut current)),
            other => current.push(other),
        }
    }
    fields.push(current);
    fields
}

/// Extract the latest `(TIME_PERIOD, OBS_VALUE)` from an ABS SDMX CSV response.
pub fn parse_latest_abs_csv(csv: &str) -> Result<(String, String), String> {
    let mut lines = csv.lines().map(str::trim).filter(|l| !l.is_empty());
    let header = lines
        .next()
        .ok_or_else(|| "empty ABS CSV response".to_owned())?;
    let cols = split_csv_row(header);
    let period_idx = cols
        .iter()
        .position(|c| c == "TIME_PERIOD")
        .ok_or_else(|| "ABS CSV missing TIME_PERIOD column".to_owned())?;
    let val_idx = cols
        .iter()
        .position(|c| c == "OBS_VALUE")
        .ok_or_else(|| "ABS CSV missing OBS_VALUE column".to_owned())?;
    let row = lines
        .next_back()
        .ok_or_else(|| "ABS CSV contained no data rows".to_owned())?;
    let fields = split_csv_row(row);
    let period = fields
        .get(period_idx)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "ABS CSV row missing TIME_PERIOD".to_owned())?;
    let value = fields
        .get(val_idx)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "ABS CSV row missing OBS_VALUE".to_owned())?;
    Ok((period.clone(), value.clone()))
}

fn is_digits(s: &str, len: usize) -> bool {
    s.len() == len && s.bytes().all(|b| b.is_ascii_digit())
}

pub(crate) fn family_key(id: &str) -> String {
    let p: Vec<&str> = id.split('-').collect();
    let n = p.len();
    if n >= 5
        && p[n - 4] == "from"
        && is_digits(p[n - 3], 4)
        && is_digits(p[n - 2], 2)
        && is_digits(p[n - 1], 2)
    {
        return p[..n - 4].join("-");
    }
    if n >= 4 && p[n - 3] == "fbt" && p[n - 2] == "year" && is_digits(p[n - 1], 4) {
        return p[..n - 3].join("-");
    }
    if n >= 4
        && is_digits(p[n - 1], 4)
        && matches!(p[n - 3], "jan" | "apr" | "jul" | "oct")
        && matches!(p[n - 2], "mar" | "jun" | "sep" | "dec")
    {
        return p[..n - 3].join("-");
    }
    if n >= 3 && is_digits(p[n - 2], 4) && is_digits(p[n - 1], 2) {
        return p[..n - 2].join("-");
    }
    if n >= 2 && is_digits(p[n - 1], 4) {
        return p[..n - 1].join("-");
    }
    id.to_owned()
}

struct FamilyState {
    latest_dated: Option<(String, NaiveDate)>,
    latest_open_from: Option<NaiveDate>,
}

fn record_family_dates(
    path: &Path,
    val: &Value,
    families: &mut BTreeMap<String, FamilyState>,
) -> Result<NaiveDate, String> {
    let id = val
        .get("id")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("{}: missing id", path.display()))?;
    let reviewed = val
        .get("retrieved_at")
        .and_then(Value::as_str)
        .and_then(|s| s.get(..10))
        .and_then(strict_iso_date)
        .ok_or_else(|| format!("{}: invalid or missing retrieved_at", path.display()))?;
    let key = family_key(id);
    let state = families.entry(key).or_insert(FamilyState {
        latest_dated: None,
        latest_open_from: None,
    });
    if let Some(raw_end) = val.pointer("/period/effective_to") {
        let end = raw_end
            .as_str()
            .and_then(strict_iso_date)
            .ok_or_else(|| format!("{}: invalid effective_to", path.display()))?;
        if state
            .latest_dated
            .as_ref()
            .is_none_or(|(_, prev)| end > *prev)
        {
            state.latest_dated = Some((id.to_owned(), end));
        }
    } else if let Some(raw_from) = val.pointer("/period/effective_from") {
        let from = raw_from
            .as_str()
            .and_then(strict_iso_date)
            .ok_or_else(|| format!("{}: invalid effective_from", path.display()))?;
        state.latest_open_from = state.latest_open_from.max(Some(from));
    }
    Ok(reviewed)
}

fn inspect_rate_records(root: &Path, today: NaiveDate) -> Result<(NaiveDate, Vec<String>), String> {
    let dir = root.join(RATE_DATA_DIR);
    let mut latest_review: Option<NaiveDate> = None;
    let mut families: BTreeMap<String, FamilyState> = BTreeMap::new();
    for path in list_json_paths(&dir)? {
        let bytes = read_file_bytes(&path)?;
        let val: Value = match serde_json::from_slice(&bytes) {
            Ok(v) => v,
            Err(err) => return Err(path_err(&path, &err)),
        };
        let reviewed = record_family_dates(&path, &val, &mut families)?;
        latest_review = latest_review.max(Some(reviewed));
    }
    let newest =
        latest_review.ok_or_else(|| "no rate records found in au-tax-rates-data".to_owned())?;
    let mut warnings = Vec::new();
    for (family, state) in families {
        let Some((id, end)) = state.latest_dated else {
            continue;
        };
        if state.latest_open_from.is_some_and(|open| open > end) {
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

pub(crate) enum ParsedArgs {
    Help,
    Run { offline: bool, today: NaiveDate },
}

pub(crate) fn parse_drift_args(
    args: &[String],
    default_today: NaiveDate,
    usage: &str,
) -> Result<ParsedArgs, String> {
    let mut offline = false;
    let mut today = default_today;
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        if arg == "--help" || arg == "-h" {
            return Ok(ParsedArgs::Help);
        } else if arg == "--offline" {
            offline = true;
        } else if arg == "--today" {
            let raw = iter.next().ok_or_else(|| usage.to_owned())?;
            today = strict_iso_date(raw)
                .ok_or_else(|| format!("invalid --today date: {raw}\n{usage}"))?;
        } else {
            return Err(usage.to_owned());
        }
    }
    Ok(ParsedArgs::Run { offline, today })
}

fn check_abs_series(fetcher: &dyn HttpFetcher, out: &mut dyn Write, failures: &mut Vec<String>) {
    for &(name, url, reviewed_period) in ABS_SERIES {
        match fetcher
            .fetch_csv(url)
            .and_then(|csv| parse_latest_abs_csv(&csv))
        {
            Ok((period, value)) => {
                let _ = writeln!(
                    out,
                    "indexation-drift: ABS {name} latest={period} ({value})"
                );
                let Some(live_end) = abs_period_end(&period) else {
                    failures.push(format!("ABS {name}: unrecognised TIME_PERIOD {period:?}"));
                    continue;
                };
                let reviewed_end = abs_period_end(reviewed_period)
                    .expect("reviewed ABS_SERIES baseline period is valid");
                if live_end > reviewed_end {
                    failures.push(format!(
                        "ABS {name} published {period} after reviewed baseline {reviewed_period}"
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
    ctx: &DriftContext<'_>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> u8 {
    let (offline, today) = match parse_drift_args(args, ctx.default_today, USAGE) {
        Ok(ParsedArgs::Help) => {
            let _ = writeln!(out, "{USAGE}");
            return 0;
        }
        Ok(ParsedArgs::Run { offline, today }) => (offline, today),
        Err(msg) => {
            let _ = writeln!(err, "{msg}");
            return 2;
        }
    };
    let mut failures = match sync_rates::check_sync(root) {
        Ok(drift) => drift,
        Err(msg) => vec![msg],
    };
    match inspect_rate_records(root, today) {
        Ok((newest, warnings)) => {
            let _ = writeln!(
                out,
                "indexation-drift: newest au-tax-rates-data review date is {newest}"
            );
            failures.extend(warnings);
        }
        Err(msg) => failures.push(msg),
    }
    if !offline {
        check_abs_series(ctx.fetcher, out, &mut failures);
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
    fn live_fetcher_and_bounded_reader_cover_https_utf8_and_loopback() {
        let err = LiveFetcher
            .fetch_csv("http://example.invalid/data.csv")
            .expect_err("non-https rejected");
        assert!(err.contains("non-HTTPS"));
        assert!(read_bounded(&mut FailingReader, "https://example.invalid", 10).is_err());
        let mut bad_utf8 = io::Cursor::new([0xff_u8, 0xfe].as_slice());
        assert!(read_bounded(&mut bad_utf8, "https://example.invalid", 10).is_err());
        let mut over = io::Cursor::new(b"1234567".as_slice());
        assert!(read_bounded(&mut over, "https://example.invalid", 6).is_err());

        let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback");
        let addr = listener.local_addr().expect("addr");
        let server = thread::spawn(move || {
            let body = "LABEL,TIME_PERIOD,OBS_VALUE\n\"CPI, All groups\",2026-Q3,103.64\n";
            for status in [503, 200, 404, 501, 503, 502] {
                let (mut stream, _) = listener.accept().expect("accept");
                let mut req = [0u8; 512];
                let _ = stream.read(&mut req);
                let resp = format!(
                    "HTTP/1.1 {status} Test\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(resp.as_bytes());
            }
        });
        let url = format!("http://{addr}/csv");
        let fetch = || fetch_with_policy(&url, "text/csv", TlsPolicy::LoopbackHttp);
        let csv = fetch().expect("retry after 503");
        assert!(fetch().expect_err("do not retry 404").contains("404"));
        assert!(fetch().expect_err("do not retry 501").contains("501"));
        assert!(fetch().expect_err("stop after one retry").contains("502"));
        server.join().expect("server join");
        assert_eq!(
            parse_latest_abs_csv(&csv).expect("parse quoted csv"),
            ("2026-Q3".into(), "103.64".into())
        );
        assert!(
            fetch_with_policy(
                &format!("http://{addr}/closed"),
                "text/csv",
                TlsPolicy::LoopbackHttp
            )
            .is_err()
        );
    }

    #[test]
    fn family_key_groups_all_suffix_conventions() {
        assert_eq!(
            family_key("instant-asset-write-off-threshold-from-2026-07-01"),
            "instant-asset-write-off-threshold"
        );
        assert_eq!(
            family_key("fbt-car-parking-threshold-fbt-year-2027"),
            "fbt-car-parking-threshold"
        );
        assert_eq!(
            family_key("gic-annual-rate-jan-mar-2027"),
            "gic-annual-rate"
        );
        assert_eq!(family_key("car-limit-2026-27"), "car-limit");
        assert_eq!(family_key("fbt-rate-2027"), "fbt-rate");
        assert_eq!(family_key("fbt-rate"), "fbt-rate");
        assert_eq!(split_csv_row(r#""a""b",c"#), vec![r#"a"b"#, "c"]);
    }
}
