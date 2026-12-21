//! `datetime.strptime(text, "%d %B %Y").date()` in the C locale, as CPython
//! 3.15's `_strptime` reads it: `%d %B %Y` matched case-insensitively from the
//! start, then the month looked up by `str.lower()` and the date checked by
//! `datetime.date`.
use crate::py::Date;
use crate::pytext;
use crate::pyvalue::repr_points;

const FORMAT: &str = "%d %B %Y";

const MONTHS: [&str; 12] = [
    "january",
    "february",
    "march",
    "april",
    "may",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
];

fn points(text: &str) -> Vec<u32> {
    text.chars().map(u32::from).collect()
}

fn is_dec(cp: u32) -> bool {
    char::from_u32(cp).is_some_and(crate::py::is_decimal)
}

fn is_sp(cp: u32) -> bool {
    char::from_u32(cp).is_some_and(crate::py::is_space)
}

struct MatchedDate<'a> {
    day: &'a [u32],
    month: &'a [u32],
    year: &'a [u32],
    end: usize,
}

fn skip_spaces(text: &[u32], start: usize) -> Option<usize> {
    let mut pos = start;
    while pos < text.len() && is_sp(text[pos]) {
        pos += 1;
    }
    (pos > start).then_some(pos)
}

/// Matches `(?P<d>3[0-1]|[1-2]\d|0[1-9]|[1-9]| [1-9])\s+(?P<B>month)\s+(?P<Y>\d\d\d\d)`
/// case-insensitively from the start of `text`.
fn match_d_b_y(text: &[u32]) -> Option<MatchedDate<'_>> {
    let day_len = match text {
        [0x33, 0x30..=0x31, ..] | [0x30 | 0x20, 0x31..=0x39, ..] => 2,
        [0x31..=0x32, d, ..] if is_dec(*d) => 2,
        [0x31..=0x39, ..] => 1,
        _ => return None,
    };
    let pos = skip_spaces(text, day_len)?;
    let month_len = MONTHS.iter().find_map(|m| {
        let len = m.len();
        (text.len() >= pos + len
            && m.bytes()
                .zip(&text[pos..pos + len])
                .all(|(b, &cp)| pytext::eq_ignorecase_ascii(cp, b)))
        .then_some(len)
    })?;
    let year_start = skip_spaces(text, pos + month_len)?;
    let year = text.get(year_start..year_start + 4)?;
    year.iter().all(|&cp| is_dec(cp)).then_some(MatchedDate {
        day: &text[..day_len],
        month: &text[pos..pos + month_len],
        year,
        end: year_start + 4,
    })
}

/// `int()` of the digits a group matched: any Unicode decimal digits, with
/// the one leading space `%d` allows.
fn int(digits: &[u32]) -> i64 {
    digits
        .iter()
        .filter_map(|&cp| char::from_u32(cp).and_then(crate::py::decimal_value))
        .fold(0, |n, d| n * 10 + i64::from(d))
}

/// The date, or the `ValueError` message as code points.
pub fn date(text: &[u32]) -> Result<Date, Vec<u32>> {
    let Some(matched) = match_d_b_y(text) else {
        return Err(points(&format!(
            "time data {} does not match format {}",
            repr_points(text),
            crate::py::repr_str(FORMAT)
        )));
    };
    if matched.end != text.len() {
        let mut message = points("unconverted data remains: ");
        message.extend_from_slice(&text[matched.end..]);
        return Err(message);
    }
    let day = int(matched.day);
    let name = pytext::str_lower(matched.month);
    let month = MONTHS
        .iter()
        .position(|m| m.chars().map(u32::from).eq(name.iter().copied()))
        .ok_or_else(|| points("list.index(x): x not in list"))?;
    let year = int(matched.year);
    Date::new(year, month as i64 + 1, day).map_err(|e| points(&e))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(text: &str) -> Result<String, String> {
        date(&points(text))
            .map(|d| d.isoformat())
            .map_err(|e| e.into_iter().filter_map(char::from_u32).collect())
    }

    #[test]
    #[expect(clippy::too_many_lines, reason = "table-driven strptime parity test")]
    fn reads_dates_as_cpython_does() {
        assert_eq!(run("1 July 2026").unwrap(), "2026-07-01");
        assert_eq!(run("01 JULY 2026").unwrap(), "2026-07-01");
        assert_eq!(run(" 5 May 2026").unwrap(), "2026-05-05");
        assert_eq!(run("1\u{0665}\u{2003}May 2026").unwrap(), "2026-05-15");
        assert_eq!(run("31 March 2026").unwrap(), "2026-03-31");
        assert_eq!(
            run("1August 2026").unwrap_err(),
            "time data '1August 2026' does not match format '%d %B %Y'"
        );
        assert_eq!(
            run("1 August").unwrap_err(),
            "time data '1 August' does not match format '%d %B %Y'"
        );
        assert_eq!(
            run("1 August 202x").unwrap_err(),
            "time data '1 August 202x' does not match format '%d %B %Y'"
        );
        assert_eq!(
            run("1 Foo 2026").unwrap_err(),
            "time data '1 Foo 2026' does not match format '%d %B %Y'"
        );
        assert_eq!(
            run("bad").unwrap_err(),
            "time data 'bad' does not match format '%d %B %Y'"
        );
        assert_eq!(
            run("").unwrap_err(),
            "time data '' does not match format '%d %B %Y'"
        );
        assert_eq!(
            run("31 February 2026").unwrap_err(),
            "day 31 must be in range 1..28 for month 2 in year 2026"
        );
        assert_eq!(
            run("1 Aprİl 2026").unwrap_err(),
            "list.index(x): x not in list"
        );
        assert_eq!(
            run("1 Auguſt 2026").unwrap_err(),
            "list.index(x): x not in list"
        );
        assert_eq!(
            run("1 August 2026x").unwrap_err(),
            "unconverted data remains: x"
        );
        assert_eq!(
            run("1 August 0000").unwrap_err(),
            "year must be in 1..9999, not 0"
        );
        assert_eq!(run("1\r\nJuly\t2026").unwrap(), "2026-07-01");
        assert_eq!(
            run("1 July 2026\r\n").unwrap_err(),
            "unconverted data remains: \r\n"
        );
        let wide_ws = format!("1{}July{}2026", " ".repeat(2048), "\t".repeat(2048));
        assert_eq!(run(&wide_ws).unwrap(), "2026-07-01");
    }
}
