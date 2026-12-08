// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Unicode 17 case-folding helpers matching CPython 3.15 (`str.lower()`,
//! `_sre.unicode_tolower`, `sre_upper_unicode`, and ASCII-letter `re.IGNORECASE`).

use crate::pycase;

fn in_ranges(cp: u32, table: &[(u32, u32)]) -> bool {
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

fn mapped(cp: u32, table: &[(u32, u32)]) -> u32 {
    match table.binary_search_by_key(&cp, |&(k, _)| k) {
        Ok(i) => table[i].1,
        Err(_) => cp,
    }
}

/// `_sre.unicode_tolower`.
pub fn lower(cp: u32) -> u32 {
    mapped(cp, pycase::SRE_LOWER)
}

/// `sre_upper_unicode`.
pub fn upper(cp: u32) -> u32 {
    mapped(cp, pycase::SRE_UPPER)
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

/// `str.lower()`, with the final-sigma rule.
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
    let ignorable = |c: u32| in_ranges(c, pycase::CASE_IGNORABLE);
    let cased = |c: u32| in_ranges(c, pycase::CASED);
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
        assert_eq!(upper(u32::from('a')), u32::from('A'));
        assert_eq!(upper(u32::from('1')), u32::from('1'));
        assert!(eq_ignorecase_ascii(u32::from('A'), b'a'));
        assert!(eq_ignorecase_ascii(0x0130, b'i'));
        assert!(eq_ignorecase_ascii(0x017F, b's'));
        assert!(!eq_ignorecase_ascii(u32::from('z'), b'a'));
        // Multi-code-point lowercasing (U+0130 -> i + combining dot above).
        assert_eq!(str_lower(&[0x0130]), vec![u32::from('i'), 0x0307]);
        // Lone Sigma with no preceding cased letter lowers to medial sigma (U+03C3).
        assert_eq!(str_lower(&[0x03A3]), vec![0x03C3]);
    }
}
