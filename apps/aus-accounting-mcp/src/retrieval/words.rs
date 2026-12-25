// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! How a query's words are compared with casefolded text, as the Python server's
//! corpus.py reads them: whole words, a modal verb and the "not" after it as one
//! word, and a plain question's stop words dropped.
use super::POLICY;
use payday_super_checker::pyre::{is_digit, is_space, is_word};
use std::collections::HashSet;
use std::sync::LazyLock;

static MODALS: LazyLock<HashSet<&'static str>> = LazyLock::new(|| {
    POLICY["corpus"]["MODALS"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| w.as_str().unwrap())
        .collect()
});

fn listed(name: &str, word: &str) -> bool {
    POLICY["corpus"][name]
        .as_array()
        .unwrap()
        .iter()
        .any(|w| w == word)
}

pub(super) fn is_stop(word: &str) -> bool {
    listed("STOP_WORDS", word)
}

pub(super) fn is_modal(word: &str) -> bool {
    MODALS.contains(word)
}

/// The distinct words of terms: a modal and the "not" after it are one word, as
/// "cannot" is, which is kept as "can not".
pub(super) fn query_words(terms: &[String]) -> Vec<String> {
    let mut words: Vec<String> = Vec::new();
    for term in terms {
        match words.last_mut() {
            Some(last) if term == "not" && is_modal(last) => last.push_str(" not"),
            _ if term == "cannot" => words.push("can not".into()),
            _ => words.push(term.clone()),
        }
    }
    let mut distinct: Vec<String> = Vec::new();
    for word in words {
        if !distinct.contains(&word) {
            distinct.push(word);
        }
    }
    distinct
}

/// query_words of a query without its stop words, unless it holds nothing else.
pub(super) fn search_words(terms: &[String]) -> Vec<String> {
    let kept: Vec<String> = terms.iter().filter(|t| !is_stop(t)).cloned().collect();
    query_words(if kept.is_empty() { terms } else { &kept })
}

/// What a raw line holds if its row holds words or their opposites.
pub(super) fn parts(words: &[String]) -> Vec<String> {
    words
        .iter()
        .flat_map(|w| w.split(' '))
        .map(str::to_owned)
        .collect()
}

/// The other form of a modal query word: "must" for "must not", and back.
pub(super) fn opposite(term: &str) -> String {
    match term.strip_suffix(" not") {
        Some(modal) => modal.into(),
        None => format!("{term} not"),
    }
}

pub(super) fn has_digit(term: &str) -> bool {
    term.chars().any(|c| is_digit(c as u32))
}

fn word_before(text: &str, at: usize) -> bool {
    text[..at]
        .chars()
        .next_back()
        .is_some_and(|c| is_word(c as u32))
}

fn word_after(text: &str, at: usize) -> bool {
    text[at..].chars().next().is_some_and(|c| is_word(c as u32))
}

/// `\s+not\b` immediately at byte offset `at`.
fn then_not(text: &str, at: usize) -> bool {
    let trimmed = text[at..].trim_start_matches(|c: char| is_space(c as u32));
    trimmed.len() < text.len() - at
        && trimmed
            .strip_prefix("not")
            .is_some_and(|rest| !word_after(rest, 0))
}

/// Scans `text` for any occurrence of `needle` (including overlaps) accepted by `accept`.
fn has_word(text: &str, needle: &str, mut accept: impl FnMut(usize) -> bool) -> bool {
    if needle.is_empty() {
        return false;
    }
    let mut from = 0;
    while let Some(rel) = text[from..].find(needle) {
        let at = from + rel;
        if accept(at) {
            return true;
        }
        from = at + text[at..].chars().next().unwrap().len_utf8();
    }
    false
}

/// corpus.py's `_has`: whether casefolded text holds term as `_pattern` reads it.
/// A modal alone refuses its negated form.
pub(super) fn has(term: &str, text: &str) -> bool {
    if term == "can not" {
        return has_word(text, "cannot", |at| {
            !word_before(text, at) && !word_after(text, at + 6)
        }) || has_word(text, "can", |at| {
            !word_before(text, at) && then_not(text, at + 3)
        });
    }
    if let Some(modal) = term.strip_suffix(" not") {
        return has_word(text, modal, |at| {
            !word_before(text, at) && then_not(text, at + modal.len())
        });
    }
    let modal = is_modal(term);
    has_word(text, term, |at| {
        let end = at + term.len();
        !word_before(text, at) && !word_after(text, end) && !(modal && then_not(text, end))
    })
}

/// Whether casefolded text holds every word of words.
pub(super) fn holds_all(words: &[String], text: &str) -> bool {
    words.iter().all(|word| has(word, text))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strings(words: &[&str]) -> Vec<String> {
        words.iter().map(|w| w.to_string()).collect()
    }

    #[test]
    fn a_modal_and_its_negation_are_different_words() {
        assert_eq!(
            query_words(&strings(&["must", "not", "lodge", "cannot", "must"])),
            strings(&["must not", "lodge", "can not", "must"])
        );
        assert_eq!(
            query_words(&strings(&["tax", "gst", "tax"])),
            strings(&["tax", "gst"])
        );
        assert!(has("must", "you must lodge"));
        assert!(!has("must", "you must not lodge"));
        assert!(has("must", "you must, not lodge"));
        assert!(has("must not", "you must \t not lodge"));
        assert!(!has("must not", "you must nothing"));
        assert!(has("can not", "it cannot"));
        assert!(has("can not", "it can not"));
        assert!(!has("can", "it cannot"));
        assert!(!has("car", "scar limit"));
        assert!(has("40", "s 40-230"));
        assert!(has("ba-ba", "xba-ba-ba"));
        assert!(has("must not", "you must\u{a0}not lodge"));
        assert!(!has("", ""));
        assert!(!has("a", ""));
    }

    #[test]
    fn stop_words_leave_a_question_unless_nothing_else_is_left() {
        assert_eq!(
            search_words(&strings(&["what", "is", "the", "car", "limit"])),
            strings(&["car", "limit"])
        );
        assert_eq!(
            search_words(&strings(&["what", "is"])),
            strings(&["what", "is"])
        );
        assert_eq!(
            parts(&strings(&["must not", "lodge"])),
            strings(&["must", "not", "lodge"])
        );
        assert_eq!(opposite("must"), "must not");
        assert_eq!(opposite("must not"), "must");
    }
}
