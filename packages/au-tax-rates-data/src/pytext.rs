//! CPython text rules argparse formatting depends on: `str.isspace`, `str.strip`,
//! decimal digit values and `repr()` of a string.

use crate::py;
use crate::pycase;

fn in_ranges(table: &[(u32, u32)], cp: u32) -> bool {
    table
        .binary_search_by(|&(low, high)| {
            if high < cp {
                std::cmp::Ordering::Less
            } else if low > cp {
                std::cmp::Ordering::Greater
            } else {
                std::cmp::Ordering::Equal
            }
        })
        .is_ok()
}

/// The code points of text. Command-line arguments reach the parsers through
/// `to_string_lossy`, so text never carries a lone surrogate here.
pub fn code_points(text: &str) -> impl Iterator<Item = u32> + '_ {
    text.chars().map(u32::from)
}

/// `len(text)` in Python: code points.
pub fn py_len(text: &str) -> usize {
    py::char_len(text)
}

pub fn is_space(cp: u32) -> bool {
    char::from_u32(cp).is_some_and(py::is_space)
}

/// `str.strip()` with no argument.
pub fn strip(text: &str) -> &str {
    py::strip(text)
}

/// The digit value of a Unicode decimal digit (category Nd), as `unicodedata.decimal`.
pub fn decimal_value(cp: u32) -> Option<u32> {
    char::from_u32(cp).and_then(py::decimal_value)
}

fn mapped(cp: u32, table: &[(u32, u32)]) -> u32 {
    match table.binary_search_by_key(&cp, |&(k, _)| k) {
        Ok(i) => table[i].1,
        Err(_) => cp,
    }
}

/// CPython Unicode 17 single-code-point lowercase mapping (`_sre.unicode_tolower`).
pub fn lower(cp: u32) -> u32 {
    mapped(cp, pycase::SRE_LOWER)
}

fn extra_cases(cp: u32) -> Option<&'static [u32]> {
    pycase::EXTRA_CASES
        .binary_search_by_key(&cp, |&(k, _)| k)
        .ok()
        .map(|i| pycase::EXTRA_CASES[i].1)
}

/// Whether `cp` matches lowercase ASCII byte `ascii_lower` under CPython `re.IGNORECASE`.
pub fn eq_ignorecase_ascii(cp: u32, ascii_lower: u8) -> bool {
    let target = u32::from(ascii_lower);
    lower(cp) == target || extra_cases(target).is_some_and(|xs| xs.contains(&cp))
}

/// `str.lower()`, with the Unicode 17 final-sigma rule.
pub fn str_lower(points: &[u32]) -> Vec<u32> {
    let mut out = Vec::with_capacity(points.len());
    for (i, &cp) in points.iter().enumerate() {
        if cp == 0x3A3 {
            out.push(if final_sigma(points, i) { 0x3C2 } else { 0x3C3 });
            continue;
        }
        match pycase::LOWER_MULTI.binary_search_by_key(&cp, |&(k, _)| k) {
            Ok(j) => out.extend_from_slice(pycase::LOWER_MULTI[j].1),
            Err(_) => out.push(lower(cp)),
        }
    }
    out
}

fn final_sigma(points: &[u32], i: usize) -> bool {
    let ignorable = |c: u32| in_ranges(pycase::CASE_IGNORABLE, c);
    let cased = |c: u32| in_ranges(pycase::CASED, c);
    let before = points[..i].iter().rev().find(|&&c| !ignorable(c));
    if !before.is_some_and(|&c| cased(c)) {
        return false;
    }
    !points[i + 1..]
        .iter()
        .find(|&&c| !ignorable(c))
        .is_some_and(|&c| cased(c))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn case_helpers_match_cpython_unicode_17() {
        assert_eq!(lower(u32::from('A')), u32::from('a'));
        assert_eq!(lower(u32::from('1')), u32::from('1'));
        assert_eq!(lower(0xD800), 0xD800);

        assert!(eq_ignorecase_ascii(u32::from('A'), b'a'));
        assert!(eq_ignorecase_ascii(0x0130, b'i'));
        assert!(eq_ignorecase_ascii(0x017F, b's'));
        assert!(eq_ignorecase_ascii(0x212A, b'k'));
        assert!(!eq_ignorecase_ascii(u32::from('z'), b'a'));

        assert_eq!(str_lower(&[]), Vec::<u32>::new());
        let crlf: Vec<u32> = "AbC \t\r\nXyZ".chars().map(u32::from).collect();
        let crlf_expected: Vec<u32> = "abc \t\r\nxyz".chars().map(u32::from).collect();
        assert_eq!(str_lower(&crlf), crlf_expected);
        assert_eq!(str_lower(&[0xD800]), vec![0xD800]);
        let large: Vec<u32> = std::iter::repeat_n(u32::from('A'), 4096).collect();
        assert_eq!(
            str_lower(&large),
            std::iter::repeat_n(u32::from('a'), 4096).collect::<Vec<_>>()
        );
        assert_eq!(str_lower(&[0x0130]), vec![u32::from('i'), 0x0307]);
        assert_eq!(str_lower(&[0x03A3]), vec![0x03C3]);
        assert_eq!(
            str_lower(&[0x0391, 0x03A3, 0x0391]),
            vec![0x03B1, 0x03C3, 0x03B1]
        );
        assert_eq!(str_lower(&[0x0391, 0x03A3]), vec![0x03B1, 0x03C2]);
        assert_eq!(
            str_lower(&[0x0391, 0x0301, 0x03A3, 0x0301]),
            vec![0x03B1, 0x0301, 0x03C2, 0x0301]
        );
    }

    #[test]
    fn strip_uses_python_whitespace() {
        assert_eq!(strip("\u{1c} a \u{1f}"), "a");
        assert_eq!(strip("\u{a0}a\u{3000}"), "a");
        assert_eq!(strip("\u{200b}a"), "\u{200b}a");
    }

    #[test]
    fn decimal_values_cover_unicode_digits() {
        assert_eq!(decimal_value('7' as u32), Some(7));
        assert_eq!(decimal_value(0x0663), Some(3));
        assert_eq!(decimal_value(0xFF12), Some(2));
        assert_eq!(decimal_value(0x1D7CF), Some(1));
        assert_eq!(decimal_value('a' as u32), None);
        assert_eq!(decimal_value(0x00B2), None);
    }

    #[test]
    fn repr_matches_python() {
        // Plane 16 private-use code points print as escapes, from a file or an argument.
        let pair = "\u{10F7FF}\u{10F800}";
        assert_eq!(py::repr_str(pair), r"'\U0010f7ff\U0010f800'");
        assert_eq!(py::repr_str("200"), "'200'");
        assert_eq!(py::repr_str("it's"), "\"it's\"");
        assert_eq!(py::repr_str("a'b\"c"), "'a\\'b\"c'");
        assert_eq!(
            py::repr_str("x\u{85}y\u{a0}z\u{200b}"),
            "'x\\x85y\\xa0z\\u200b'"
        );
        assert_eq!(py::repr_str("caf\u{e9}"), "'caf\u{e9}'");
        assert_eq!(py::repr_str("\u{e0001}"), "'\\U000e0001'");
    }
}

#[cfg(test)]
#[path = "cov_a_pytext.rs"]
mod cov_a_tests;
