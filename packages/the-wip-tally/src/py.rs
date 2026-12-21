//! The Python behaviours the original builder's output depended on.
//!
//! The builder was a Python program, and its findings quote Python's own
//! renderings: `repr` of values, `str` of paths and `OSError`s, the UTF-8
//! decoder's messages and `str` predicates such as `isspace`. Reproducing
//! them here keeps every status line byte-for-byte what a maintainer saw.

use std::fmt::Write as _;
use std::io;
use std::path::{Path, PathBuf};

use num_bigint::BigInt;

use crate::pyunicode as tables;

fn in_table(cp: u32, table: &[(u32, u32)]) -> bool {
    table
        .binary_search_by(|&(lo, hi)| {
            if hi < cp {
                std::cmp::Ordering::Less
            } else if lo > cp {
                std::cmp::Ordering::Greater
            } else {
                std::cmp::Ordering::Equal
            }
        })
        .is_ok()
}

/// `str.isspace` for one character.
pub fn is_space(c: char) -> bool {
    in_table(c as u32, tables::SPACE)
}

/// `str.isprintable` for one character.
pub fn is_printable(c: char) -> bool {
    !in_table(c as u32, tables::NOT_PRINTABLE)
}

/// `str.isdecimal` for one character: what `\d` matches in a `str` pattern.
pub fn is_decimal(c: char) -> bool {
    in_table(c as u32, tables::DECIMAL)
}

/// The value `int()` gives a decimal digit, ASCII or not.
pub fn decimal_value(c: char) -> Option<u32> {
    if !is_decimal(c) {
        return None;
    }
    let cp = c as u32;
    let index = tables::DECIMAL_ZERO.partition_point(|&zero| zero <= cp);
    let zero = tables::DECIMAL_ZERO[index.checked_sub(1)?];
    (cp - zero < 10).then_some(cp - zero)
}

/// `str.split()` with no separator.
pub fn split_whitespace(s: &str) -> Vec<&str> {
    s.split(is_space).filter(|part| !part.is_empty()).collect()
}

/// `str.casefold()`.
pub fn casefold(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        let cp = c as u32;
        match tables::CASEFOLD.binary_search_by_key(&cp, |&(k, _)| k) {
            Ok(i) => out.push_str(tables::CASEFOLD[i].1),
            Err(_) => out.push(c),
        }
    }
    out
}

/// The first `n` characters, as `s[:n]` takes them.
pub fn prefix_chars(s: &str, n: usize) -> &str {
    match s.char_indices().nth(n) {
        Some((i, _)) => &s[..i],
        None => s,
    }
}

/// `repr(s)` for a `str`.
pub fn repr_str(s: &str) -> String {
    let quote = if s.contains('\'') && !s.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut out = String::with_capacity(s.len() + 2);
    out.push(quote);
    for c in s.chars() {
        match c {
            _ if c == quote || c == '\\' => {
                out.push('\\');
                out.push(c);
            }
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            _ if (c as u32) < 0x20 || c as u32 == 0x7f => {
                let _ = write!(out, "\\x{:02x}", c as u32);
            }
            _ if (c as u32) < 0x7f => out.push(c),
            _ if is_printable(c) => out.push(c),
            _ if (c as u32) <= 0xff => {
                let _ = write!(out, "\\x{:02x}", c as u32);
            }
            _ if (c as u32) <= 0xffff => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            _ => {
                let _ = write!(out, "\\U{:08x}", c as u32);
            }
        }
    }
    out.push(quote);
    out
}

/// Python refuses to render an `int` of more than this many decimal digits.
pub const INT_MAX_STR_DIGITS: usize = 4300;

/// The `ValueError` Python raises for an over-long decimal `int`.
pub fn int_digits_error(digits: usize) -> String {
    format!(
        "Exceeds the limit ({INT_MAX_STR_DIGITS} digits) for integer string conversion: value has \
         {digits} digits; use sys.set_int_max_str_digits() to increase the limit"
    )
}

/// Unicode digits to ASCII and Unicode spaces to ' ', as `int()` and `float()` first do.
fn number_text(s: &str) -> Option<String> {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if is_space(c) {
            out.push(' ');
        } else if let Some(d) = decimal_value(c) {
            out.push(char::from_digit(d, 10).expect("digit"));
        } else if c.is_ascii() {
            out.push(c);
        } else {
            return None;
        }
    }
    Some(out)
}

/// `int(s, base)`; the error is the `ValueError` message.
#[expect(
    clippy::too_many_lines,
    reason = "cohesive Python-compatible integer parser with exact error parity"
)]
pub fn parse_int(s: &str, base: u32) -> Result<BigInt, String> {
    // CPython takes the first 200 characters, then `%.200R` cuts their repr
    // to 200 characters, closing quote included.
    let invalid = || {
        format!(
            "invalid literal for int() with base {base}: {}",
            prefix_chars(&repr_str(prefix_chars(s, 200)), 200)
        )
    };
    let text = number_text(s).ok_or_else(invalid)?;
    let text =
        text.trim_matches(|c: char| c.is_ascii_whitespace() || ('\x1c'..='\x1f').contains(&c));
    let (negative, mut body) = match text.as_bytes().first() {
        Some(b'-') => (true, &text[1..]),
        Some(b'+') => (false, &text[1..]),
        _ => (false, text),
    };
    let prefix = match base {
        16 => Some(["0x", "0X"]),
        8 => Some(["0o", "0O"]),
        2 => Some(["0b", "0B"]),
        _ => None,
    };
    let mut after_prefix = false;
    if let Some(prefixes) = prefix {
        for p in prefixes {
            if let Some(rest) = body.strip_prefix(p) {
                body = rest;
                after_prefix = true;
                break;
            }
        }
    }
    // An underscore may follow a digit, or a base prefix, and must precede a digit.
    let mut digits = String::new();
    let mut previous_digit = false;
    let mut previous_underscore = false;
    for (i, c) in body.chars().enumerate() {
        if c == '_' {
            if previous_underscore || !(previous_digit || i == 0 && after_prefix) {
                return Err(invalid());
            }
            previous_underscore = true;
            previous_digit = false;
            continue;
        }
        if c.to_digit(base).is_none() {
            return Err(invalid());
        }
        digits.push(c);
        previous_digit = true;
        previous_underscore = false;
    }
    if digits.is_empty() || previous_underscore {
        return Err(invalid());
    }
    if base == 10 && digits.len() > INT_MAX_STR_DIGITS {
        return Err(int_digits_error(digits.len()));
    }
    let value = BigInt::parse_bytes(digits.as_bytes(), base).ok_or_else(invalid)?;
    Ok(if negative { -value } else { value })
}

/// A UTF-8 decoding failure, rendered as Python's `UnicodeDecodeError`.
#[derive(Debug, Clone)]
pub struct DecodeError {
    pub start: usize,
    pub end: usize,
    pub byte: u8,
    pub reason: &'static str,
}

impl std::fmt::Display for DecodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.end == self.start + 1 {
            write!(
                f,
                "'utf-8' codec can't decode byte 0x{:02x} in position {}: {}",
                self.byte, self.start, self.reason
            )
        } else {
            write!(
                f,
                "'utf-8' codec can't decode bytes in position {}-{}: {}",
                self.start,
                self.end - 1,
                self.reason
            )
        }
    }
}

/// Decode UTF-8 strictly, failing as `bytes.decode("utf-8")` does.
pub fn decode_utf8(bytes: &[u8]) -> Result<String, DecodeError> {
    match std::str::from_utf8(bytes) {
        Ok(text) => Ok(text.to_string()),
        Err(e) => {
            let start = e.valid_up_to();
            let byte = bytes[start];
            let (end, reason) = match e.error_len() {
                None => (bytes.len(), "unexpected end of data"),
                Some(n) if (0xc2..=0xf4).contains(&byte) => {
                    (start + n, "invalid continuation byte")
                }
                Some(n) => (start + n, "invalid start byte"),
            };
            Err(DecodeError {
                start,
                end,
                byte,
                reason,
            })
        }
    }
}

/// Text mode's universal newlines: `\r\n` and `\r` both read as `\n`.
pub fn universal_newlines(text: &str) -> String {
    if text.contains('\r') {
        text.replace("\r\n", "\n").replace('\r', "\n")
    } else {
        text.to_string()
    }
}

/// Why a text read failed.
#[derive(Debug)]
pub enum ReadError {
    Os(io::Error),
    Decode(DecodeError),
}

/// `Path.read_text(encoding="utf-8")`.
pub fn read_text(path: &Path) -> Result<String, ReadError> {
    let bytes = std::fs::read(path).map_err(ReadError::Os)?;
    let text = decode_utf8(&bytes).map_err(ReadError::Decode)?;
    Ok(universal_newlines(&text))
}

/// How the platform reported an `OSError`, which decides how Python renders it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OsStyle {
    /// `open()` and friends: the C runtime's errno, on every platform.
    Errno,
    /// Directory and metadata calls, which on Windows report a Win32 error.
    Native,
}

fn strip_os_suffix(message: &str) -> &str {
    match message.rfind(" (os error ") {
        Some(i) => &message[..i],
        None => message,
    }
}

#[cfg(windows)]
fn crt_errno(winerror: i32) -> (i32, &'static str) {
    match winerror {
        2 | 3 | 15 | 206 => (2, "No such file or directory"),
        4 => (24, "Too many open files"),
        5 | 32 | 33 | 1920 => (13, "Permission denied"),
        6 => (9, "Bad file descriptor"),
        8 => (12, "Not enough space"),
        80 | 183 => (17, "File exists"),
        _ => (22, "Invalid argument"),
    }
}

/// `str(OSError)` for an operation on `filename` (already rendered as `str(path)`).
pub fn oserror_str(error: &io::Error, filename: &str, style: OsStyle) -> String {
    let text = oserror_bare(error, style);
    match error.raw_os_error() {
        Some(_) => format!("{text}: {}", repr_str(filename)),
        None => text,
    }
}

/// `str(exc)` for an `OSError` that names no file, as `os.getcwd()` raises.
pub fn oserror_bare(error: &io::Error, style: OsStyle) -> String {
    let Some(code) = error.raw_os_error() else {
        return error.to_string();
    };
    let message = error.to_string();
    #[cfg(windows)]
    {
        if style == OsStyle::Errno {
            let (errno, text) = crt_errno(code);
            return format!("[Errno {errno}] {text}");
        }
        let text = strip_os_suffix(&message).trim_end_matches(|c: char| c == '.' || c <= ' ');
        format!("[WinError {code}] {text}")
    }
    #[cfg(not(windows))]
    {
        let _ = style;
        format!("[Errno {code}] {}", strip_os_suffix(&message))
    }
}

/// A path as `pathlib` holds and prints it.
///
/// `pathlib` drops `.` components and repeated separators and prints with
/// the platform separator; a finding that names a file shows that form, so
/// paths are carried in it alongside the real filesystem path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PyPath {
    anchor: String,
    parts: Vec<String>,
}

#[cfg(windows)]
const SEP: &str = "\\";
#[cfg(not(windows))]
const SEP: &str = "/";

fn is_sep(c: char) -> bool {
    c == '/' || cfg!(windows) && c == '\\'
}

impl PyPath {
    pub fn new(text: &str) -> Self {
        let (anchor, rest) = Self::split_anchor(text);
        let mut path = PyPath {
            anchor,
            parts: Vec::new(),
        };
        path.push_parts(rest);
        path
    }

    #[cfg(windows)]
    fn split_anchor(text: &str) -> (String, &str) {
        let bytes = text.as_bytes();
        let sep = |i: usize| bytes.get(i).is_some_and(|b| *b == b'/' || *b == b'\\');
        if sep(0) && sep(1) {
            // \\server\share\ : a UNC anchor.
            let rest = &text[2..];
            let mut pieces = rest.splitn(3, ['/', '\\']);
            let server = pieces.next().unwrap_or("");
            let share = pieces.next().unwrap_or("");
            let tail = pieces.next().unwrap_or("");
            if !server.is_empty() && !share.is_empty() {
                return (format!("\\\\{server}\\{share}\\"), tail);
            }
            return ("\\".into(), rest);
        }
        if bytes.len() >= 2 && bytes[1] == b':' && bytes[0].is_ascii_alphabetic() {
            let drive = &text[..2];
            if sep(2) {
                return (format!("{drive}\\"), &text[3..]);
            }
            return (drive.to_string(), &text[2..]);
        }
        if sep(0) {
            return ("\\".into(), &text[1..]);
        }
        (String::new(), text)
    }

    #[cfg(not(windows))]
    fn split_anchor(text: &str) -> (String, &str) {
        if text.starts_with("//") && !text.starts_with("///") {
            ("//".into(), &text[2..])
        } else if text.starts_with('/') {
            ("/".into(), text.trim_start_matches('/'))
        } else {
            (String::new(), text)
        }
    }

    fn push_parts(&mut self, rest: &str) {
        for part in rest.split(is_sep) {
            if !part.is_empty() && part != "." {
                self.parts.push(part.to_string());
            }
        }
    }

    /// `self / part`, where `part` is a relative path that may hold separators.
    pub fn join(&self, part: &str) -> Self {
        let other = PyPath::new(part);
        if !other.anchor.is_empty() {
            return other;
        }
        let mut out = self.clone();
        out.parts.extend(other.parts);
        out
    }

    /// `str(path)`.
    pub fn display(&self) -> String {
        if self.anchor.is_empty() && self.parts.is_empty() {
            return ".".into();
        }
        format!("{}{}", self.anchor, self.parts.join(SEP))
    }

    /// The filesystem path to operate on.
    pub fn fs(&self) -> PathBuf {
        PathBuf::from(self.display())
    }

    /// `path.name`.
    pub fn name(&self) -> &str {
        self.parts.last().map_or("", String::as_str)
    }

    /// `path.parent`.
    pub fn parent(&self) -> Self {
        let mut out = self.clone();
        out.parts.pop();
        out
    }
}

impl std::fmt::Display for PyPath {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.display())
    }
}

/// `str(Path(path).resolve())`: symlinks resolved through the longest existing
/// prefix, the rest normalised lexically, as `os.path.realpath` does. A relative
/// path fails as `os.getcwd()` does when the working directory has been deleted.
pub fn resolve_text(path: &Path) -> io::Result<String> {
    let absolute = std::path::absolute(path)?;
    let components: Vec<_> = absolute.components().collect();
    for split in (2..=components.len()).rev() {
        let prefix: PathBuf = components[..split].iter().collect();
        if let Ok(resolved) = std::fs::canonicalize(&prefix) {
            return Ok(with_tail(resolved, &components[split..]));
        }
    }
    from_root(&absolute, &components)
}

/// The resolved prefix with the missing tail applied lexically.
fn with_tail(mut resolved: PathBuf, tail: &[std::path::Component<'_>]) -> String {
    for component in tail {
        match component {
            std::path::Component::ParentDir => {
                resolved.pop();
            }
            // Windows verbatim paths (`\\?\...`) keep `.` components through `std::path::absolute`.
            std::path::Component::CurDir => {}
            other => resolved.push(other.as_os_str()),
        }
    }
    without_verbatim(resolved.to_string_lossy().into_owned())
}

/// Nothing below `/` exists: the rest applies to `/` itself, which always
/// canonicalises, so its error is the OS's own and cannot arise for `/`.
#[cfg(not(windows))]
fn from_root(_: &Path, components: &[std::path::Component<'_>]) -> io::Result<String> {
    let root = std::fs::canonicalize(components[0])?;
    Ok(with_tail(root, &components[1..]))
}

/// No drive or share root exists (a drive letter not mapped): `realpath`
/// returns the normalised path, which `std::path::absolute` already is.
#[cfg(windows)]
fn from_root(absolute: &Path, _: &[std::path::Component<'_>]) -> io::Result<String> {
    Ok(absolute.to_string_lossy().into_owned())
}

/// `canonicalize` gives Windows verbatim paths; `realpath` does not.
#[cfg(windows)]
fn without_verbatim(text: String) -> String {
    match text.strip_prefix("\\\\?\\UNC\\") {
        Some(rest) => format!("\\\\{rest}"),
        None => text.strip_prefix("\\\\?\\").unwrap_or(&text).to_string(),
    }
}

#[cfg(not(windows))]
fn without_verbatim(text: String) -> String {
    text
}

/// `Path.__eq__` between resolved paths: case-insensitive on Windows.
#[cfg(windows)]
pub fn same_resolved(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// `Path.__eq__` between resolved paths.
#[cfg(not(windows))]
pub fn same_resolved(a: &str, b: &str) -> bool {
    a == b
}

/// A `datetime.date`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Date {
    pub year: i32,
    pub month: u32,
    pub day: u32,
}

pub const MAX_DATE: Date = Date {
    year: 9999,
    month: 12,
    day: 31,
};

fn is_leap(year: i32) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ if is_leap(year) => 29,
        _ => 28,
    }
}

fn days_before_year(year: i32) -> i64 {
    let y = i64::from(year) - 1;
    y * 365 + y / 4 - y / 100 + y / 400
}

fn days_before_month(year: i32, month: u32) -> i64 {
    (1..month).map(|m| i64::from(days_in_month(year, m))).sum()
}

impl Date {
    /// `datetime.date(year, month, day)`; the error is the `ValueError` message.
    pub fn new(year: i64, month: i64, day: i64) -> Result<Date, String> {
        if !(1..=9999).contains(&year) {
            return Err(format!("year must be in 1..9999, not {year}"));
        }
        if !(1..=12).contains(&month) {
            return Err("month must be in 1..12".into());
        }
        let dim = i64::from(days_in_month(year as i32, month as u32));
        if !(1..=dim).contains(&day) {
            return Err(format!(
                "day {day} must be in range 1..{dim} for month {month} in year {year}"
            ));
        }
        Ok(Date {
            year: year as i32,
            month: month as u32,
            day: day as u32,
        })
    }

    /// The proleptic Gregorian ordinal, 1 for 0001-01-01.
    pub fn ordinal(&self) -> i64 {
        days_before_year(self.year) + days_before_month(self.year, self.month) + i64::from(self.day)
    }

    pub fn from_ordinal(ordinal: i64) -> Option<Date> {
        if !(1..=MAX_DATE.ordinal()).contains(&ordinal) {
            return None;
        }
        // Estimate the year, then correct it.
        let mut year = ((ordinal - 1) * 400 / 146_097 + 1) as i32;
        while days_before_year(year + 1) < ordinal {
            year += 1;
        }
        // The estimate never overshoots: (year - 1) * 365.2425 <= ordinal - 1, and
        // the leap days before a year exceed 0.2425 a year by less than one, so
        // days_before_year(year) < ordinal already.
        let mut rest = ordinal - days_before_year(year);
        let mut month = 1;
        while rest > i64::from(days_in_month(year, month)) {
            rest -= i64::from(days_in_month(year, month));
            month += 1;
        }
        Some(Date {
            year,
            month,
            day: rest as u32,
        })
    }

    /// `date.isoformat()`.
    pub fn isoformat(&self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }

    /// `date.fromisoformat(s)`, following CPython's C implementation.
    pub fn fromisoformat(s: &str) -> Option<Date> {
        let b = s.as_bytes();
        if !matches!(b.len(), 7 | 8 | 10) {
            return None;
        }
        // The C parser reads a NUL-terminated buffer.
        let at = |i: usize| b.get(i).copied().unwrap_or(0);
        let digits = |p: &mut usize, n: usize| -> Option<i64> {
            let mut value = 0i64;
            for _ in 0..n {
                let c = at(*p);
                if !c.is_ascii_digit() {
                    return None;
                }
                value = value * 10 + i64::from(c - b'0');
                *p += 1;
            }
            Some(value)
        };
        let mut p = 0;
        let year = digits(&mut p, 4)?;
        let separator = at(p) == b'-';
        if separator {
            p += 1;
        }
        if at(p) == b'W' {
            p += 1;
            let week = digits(&mut p, 2)?;
            let weekday = if p < b.len() {
                if separator {
                    if at(p) != b'-' {
                        return None;
                    }
                    p += 1;
                }
                digits(&mut p, 1)?
            } else {
                1
            };
            return Date::from_iso_week(year, week, weekday);
        }
        let month = digits(&mut p, 2)?;
        if separator {
            if at(p) != b'-' {
                return None;
            }
            p += 1;
        }
        let day = digits(&mut p, 2)?;
        Date::new(year, month, day).ok()
    }

    fn from_iso_week(year: i64, week: i64, weekday: i64) -> Option<Date> {
        if !(1..=9999).contains(&year) {
            return None;
        }
        let year = year as i32;
        let first = Date {
            year,
            month: 1,
            day: 1,
        }
        .ordinal();
        let first_weekday = (first + 6) % 7;
        if week <= 0 || week >= 53 {
            let long_year = first_weekday == 3 || first_weekday == 2 && is_leap(year);
            if !(week == 53 && long_year) {
                return None;
            }
        }
        if !(1..=7).contains(&weekday) {
            return None;
        }
        let mut monday = first - first_weekday;
        if first_weekday > 3 {
            monday += 7;
        }
        Date::from_ordinal(monday + (week - 1) * 7 + weekday - 1)
    }

    /// `date.today()`, in the machine's local time zone.
    pub fn today() -> Date {
        let now = jiff::ZonedDateTime::now();
        Date {
            year: i32::from(now.year()),
            month: now.month() as u32,
            day: now.day() as u32,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repr_matches_python() {
        assert_eq!(repr_str("a'b"), "\"a'b\"");
        assert_eq!(repr_str("a'\"b"), "'a\\'\"b'");
        assert_eq!(
            repr_str("\t\u{0}\u{7f}é\u{a0}\u{2028}\u{1F600}"),
            "'\\t\\x00\\x7fé\\xa0\\u2028\u{1F600}'"
        );
    }

    #[test]
    fn fromisoformat_follows_cpython() {
        let ok = |s: &str| Date::fromisoformat(s).map(|d| d.isoformat());
        assert_eq!(ok("20261017ab").as_deref(), Some("2026-10-17"));
        assert_eq!(ok("2026W011xx").as_deref(), Some("2025-12-29"));
        assert_eq!(ok("2026-W01").as_deref(), Some("2025-12-29"));
        assert_eq!(ok("20261017\u{e9}").as_deref(), Some("2026-10-17"));
        assert_eq!(ok("2026-W53").as_deref(), Some("2026-12-28"));
        assert_eq!(ok("2020-W53-7").as_deref(), Some("2021-01-03"));
        for bad in [
            "2026-1017",
            "202610-17",
            "2026-10-1x",
            "0000-01-01",
            "9999-W52-6",
            "+202-10-17",
            " 2026-1-1",
            "2026-W01-1x",
            "2026W01-1",
            "2026-02-30",
        ] {
            assert_eq!(ok(bad), None, "{bad}");
        }
    }

    #[test]
    fn decode_errors_match_python() {
        let e = decode_utf8(b"ab\xff").unwrap_err();
        assert_eq!(
            e.to_string(),
            "'utf-8' codec can't decode byte 0xff in position 2: invalid start byte"
        );
        let e = decode_utf8(b"\xe2\x82(").unwrap_err();
        assert_eq!(
            e.to_string(),
            "'utf-8' codec can't decode bytes in position 0-1: invalid continuation byte"
        );
        let e = decode_utf8(b"a\xe2\x82").unwrap_err();
        assert_eq!(
            e.to_string(),
            "'utf-8' codec can't decode bytes in position 1-2: unexpected end of data"
        );
    }

    #[test]
    fn string_predicates_match_python() {
        assert_eq!(split_whitespace("\x1c x \u{3000}y "), vec!["x", "y"]);
        assert_eq!(casefold("Straße ΣΑΣ"), "strasse σασ");
        assert_eq!(decimal_value('\u{0663}'), Some(3));
        assert_eq!(parse_int(" 1\u{0661}", 10).unwrap(), BigInt::from(11));
        assert_eq!(parse_int("0b101", 2).unwrap(), BigInt::from(5));
        assert!(parse_int("1__0", 10).is_err());
    }

    #[test]
    fn pyath_prints_like_pathlib() {
        assert_eq!(
            PyPath::new(".").join("src/data").display(),
            format!("src{SEP}data")
        );
        assert_eq!(PyPath::new("./a//b/.").display(), format!("a{SEP}b"));
        assert_eq!(PyPath::new("").display(), ".");
        // Joining an anchored path replaces the base, as `PurePath / "/x"` does.
        assert_eq!(
            PyPath::new("a").join("/etc/x").to_string(),
            format!("{SEP}etc{SEP}x")
        );
    }

    #[cfg(unix)]
    #[test]
    fn two_leading_slashes_stay_an_anchor_on_posix() {
        assert_eq!(PyPath::new("//srv/x").display(), "//srv/x");
        assert_eq!(PyPath::new("///srv/x").display(), "/srv/x");
    }

    // Each value and message below is what CPython's repr() and int() give.
    #[test]
    fn repr_escapes_newlines_and_unprintable_astral_characters() {
        assert_eq!(repr_str("a\nb\rc"), "'a\\nb\\rc'");
        assert_eq!(repr_str("\u{e0001}"), "'\\U000e0001'");
    }

    #[test]
    fn int_reads_signs_prefixes_and_unicode_digits() {
        for (text, base, want) in [
            ("-12", 10, -12),
            ("+7", 10, 7),
            ("0xff", 16, 255),
            ("0o17", 8, 15),
            ("0X_1f", 16, 31),
            ("ff", 16, 255),
            ("1_000", 10, 1000),
            ("\u{661}\u{662}", 10, 12),
        ] {
            assert_eq!(parse_int(text, base), Ok(BigInt::from(want)), "{text}");
        }
    }

    #[test]
    fn int_refusals_read_as_python_words_them() {
        for (text, shown) in [
            ("1__0", "'1__0'"),
            ("1_", "'1_'"),
            ("_1", "'_1'"),
            ("12a", "'12a'"),
            ("", "''"),
            ("1\u{20ac}", "'1\u{20ac}'"),
        ] {
            assert_eq!(
                parse_int(text, 10).unwrap_err(),
                format!("invalid literal for int() with base 10: {shown}"),
                "{text}"
            );
        }
        // `%.200R` cuts the representation, so the closing quote goes.
        assert_eq!(
            parse_int(&"x".repeat(250), 10).unwrap_err(),
            format!(
                "invalid literal for int() with base 10: '{}",
                "x".repeat(199)
            )
        );
        assert_eq!(
            parse_int(&"1".repeat(4301), 10).unwrap_err(),
            "Exceeds the limit (4300 digits) for integer string conversion: value has 4301 \
             digits; use sys.set_int_max_str_digits() to increase the limit"
        );
    }

    #[test]
    fn an_error_without_an_os_code_prints_its_own_message() {
        let error = io::Error::other("no code here");
        assert_eq!(oserror_str(&error, "f.csv", OsStyle::Errno), "no code here");
        assert_eq!(strip_os_suffix("plain message"), "plain message");
    }

    #[test]
    fn a_missing_tail_is_normalised_lexically_after_the_existing_prefix() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join(format!("wip-resolve-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let real = resolve_text(&root).unwrap();
        // os.path.realpath drops `missing/..` once no prefix beyond `root` exists.
        assert_eq!(
            resolve_text(&root.join("missing").join("..").join("x.csv")).unwrap(),
            resolve_text(&root.join("x.csv")).unwrap()
        );
        assert_eq!(
            resolve_text(&root.join("x.csv")).unwrap(),
            format!("{real}{SEP}x.csv")
        );
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// Windows verbatim paths keep `.` components after `std::path::absolute`;
    /// `with_tail` drops them just as `ntpath.realpath` does.
    #[test]
    fn with_tail_skips_curdir_components() {
        let tail = [
            std::path::Component::Normal(std::ffi::OsStr::new("missing")),
            std::path::Component::CurDir,
            std::path::Component::Normal(std::ffi::OsStr::new("c.csv")),
        ];
        let base = PathBuf::from(format!("{SEP}base"));
        assert_eq!(
            with_tail(base, &tail),
            format!("{SEP}base{SEP}missing{SEP}c.csv")
        );
    }

    /// CPython 3.14: `str(Path('/<missing>/a/../b.csv').resolve())`.
    #[cfg(not(windows))]
    #[test]
    fn a_path_under_a_missing_top_level_folder_resolves_from_the_root() {
        let top = (0u32..)
            .map(|n| format!("/wip-tally-missing-{}-{n}", std::process::id()))
            .find(|p| std::fs::symlink_metadata(p).is_err())
            .expect("an absent top-level name");
        let path = format!("{top}/a/../b.csv");
        assert_eq!(
            resolve_text(Path::new(&path)).unwrap(),
            format!("{top}/b.csv")
        );
        assert_eq!(resolve_text(Path::new("/")).unwrap(), "/");
    }

    /// CPython 3.14 on Windows: `Path(r'\\?\C:\<missing>\.\c.csv').resolve()`
    /// matches `Path(r'\\?\C:\<missing>\c.csv').resolve()`.
    #[cfg(windows)]
    #[test]
    fn a_verbatim_path_with_a_dot_in_a_missing_tail_normalises_it() {
        let drive = (b'C'..=b'Z')
            .map(char::from)
            .find(|d| Path::new(&format!("{d}:\\")).exists())
            .expect("a mapped drive letter");
        let missing = (0u32..)
            .map(|n| format!("wip-tally-missing-{}-{n}", std::process::id()))
            .find(|name| std::fs::symlink_metadata(format!("{drive}:\\{name}")).is_err())
            .expect("an absent top-level name");
        let root = resolve_text(Path::new(&format!("{drive}:\\"))).unwrap();
        let with_dot = format!("\\\\?\\{drive}:\\{missing}\\.\\c.csv");
        let plain = format!("\\\\?\\{drive}:\\{missing}\\c.csv");
        assert_eq!(
            resolve_text(Path::new(&with_dot)).unwrap(),
            resolve_text(Path::new(&plain)).unwrap()
        );
        assert_eq!(
            resolve_text(Path::new(&with_dot)).unwrap(),
            PathBuf::from(&root)
                .join(&missing)
                .join("c.csv")
                .to_string_lossy()
        );
    }

    /// CPython 3.15 on Windows, drive Q: unmapped: `Path('Q:/x/../y.csv').resolve()`
    /// is `Q:\y.csv` and `Path('Q:/a/./b/../c.md').resolve()` is `Q:\a\c.md`.
    #[cfg(windows)]
    #[test]
    fn a_path_on_an_unmapped_drive_is_only_normalised() {
        let drive = (b'D'..=b'Z')
            .map(char::from)
            .find(|d| !Path::new(&format!("{d}:\\")).exists())
            .expect("an unmapped drive letter");
        assert_eq!(
            resolve_text(Path::new(&format!("{drive}:/x/../y.csv"))).unwrap(),
            format!("{drive}:\\y.csv")
        );
        assert_eq!(
            resolve_text(Path::new(&format!("{drive}:/a/./b/../c.md"))).unwrap(),
            format!("{drive}:\\a\\c.md")
        );
    }

    #[test]
    fn malformed_iso_dates_and_weeks_are_refused_as_cpython_does() {
        for bad in [
            "2026-W01x1",
            "2026-10x17",
            "0000-W01-1",
            "2025-W53",
            "2026-W00",
            "2026-W01-0",
            "2026-W01-8",
        ] {
            assert_eq!(Date::fromisoformat(bad), None, "{bad}");
        }
    }

    #[test]
    fn ordinals_convert_as_date_fromordinal_does() {
        for (ordinal, want) in [
            (365, "0001-12-31"),
            (366, "0002-01-01"),
            (730, "0002-12-31"),
            (1461, "0004-12-31"),
            (36524, "0100-12-31"),
            (36525, "0101-01-01"),
            (146_096, "0400-12-30"),
            (146_097, "0400-12-31"),
            (146_098, "0401-01-01"),
            (3_652_059, "9999-12-31"),
        ] {
            let date = Date::from_ordinal(ordinal).unwrap();
            assert_eq!(date.isoformat(), want, "{ordinal}");
            assert_eq!(date.ordinal(), ordinal);
        }
        // The year estimate is corrected both ways: every year's first and last day round-trips.
        for year in 1..=9999 {
            for (month, day) in [(1, 1), (12, 31)] {
                let date = Date::new(year, month, day).unwrap();
                assert_eq!(Date::from_ordinal(date.ordinal()), Some(date), "{year}");
            }
        }
    }
}
