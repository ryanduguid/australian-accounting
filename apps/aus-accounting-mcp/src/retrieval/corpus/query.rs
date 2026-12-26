// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use super::super::Context;
use super::super::index;
use super::super::page;
use super::super::parse_json;
use super::super::words;
use super::rank::Ranked;
use super::rank::priority;
use super::rank::retain;
use super::rank::tier;
use super::rows::CorpusFileIndex;
use super::rows::CorpusKind;
use super::rows::READ_ERROR;
use super::rows::bounded_size;
use super::rows::joined;
use super::rows::load_corpus_index;
use super::rows::policy;
use serde_json::Value;
use serde_json::json;
use std::collections::BinaryHeap;
use std::fs;
use std::path::Path;
use std::path::PathBuf;

/// How a search reads one kind of row: what it matches, ranks and returns.
pub(super) struct Kind<'a> {
    fields: &'a [&'a str],
    heading: &'a [&'a str],
    body: &'a [&'a str],
    cache_kind: CorpusKind,
}
const SECTION_FIELDS: &[&str] = &["act", "section", "heading", "container", "text"];
const RATE_FIELDS: &[&str] = &["act", "section", "heading", "topic", "content"];
pub(super) const SECTIONS: Kind = Kind {
    fields: SECTION_FIELDS,
    heading: &["heading"],
    body: &["text"],
    cache_kind: CorpusKind::Sections,
};
pub(super) const RATES: Kind = Kind {
    fields: RATE_FIELDS,
    heading: &["heading", "topic"],
    body: &["content"],
    cache_kind: CorpusKind::Rates,
};
pub(super) type Key = (usize, usize, usize);
type Assessed = Result<Option<(Key, Value)>, String>;

struct Bucket {
    best: BinaryHeap<Ranked<(Key, usize)>>,
    order: usize,
    cap: usize,
}

impl Bucket {
    fn new(cap: usize) -> Self {
        Self {
            best: BinaryHeap::new(),
            order: 0,
            cap,
        }
    }

    fn into_values(self) -> Vec<Value> {
        self.best
            .into_sorted_vec()
            .into_iter()
            .map(|ranked| ranked.value)
            .collect()
    }
}

fn scan_candidates(
    path: &Path,
    file_index: &CorpusFileIndex,
    handle: &mut fs::File,
    candidates: &[u32],
    bucket: &mut Bucket,
    buf: &mut Vec<u8>,
    assess: &mut dyn FnMut(&Path, &Value) -> Assessed,
) -> Result<(), String> {
    for &row_idx in candidates {
        let span = file_index.spans[row_idx as usize];
        let raw = index::read_span(handle, span, buf).map_err(|_| READ_ERROR)?;
        let row = parse_json(raw).map_err(|_| READ_ERROR)?;
        if let Some((key, value)) = assess(path, &row)? {
            retain(
                &mut bucket.best,
                Ranked {
                    key: (key, bucket.order),
                    value,
                },
                bucket.cap,
            );
            bucket.order += 1;
        }
    }
    Ok(())
}

/// The query's words and how a row is tested against them, as corpus.py's `_search`
/// and `_withheld_counts` read them.
pub(super) struct Query {
    terms: Vec<String>,
    pub(super) words: Vec<String>,
    opposites: Vec<(usize, String)>,
    pub(super) parts: Vec<String>,
}
impl Query {
    pub(super) fn new(terms: &[String]) -> Self {
        let words = words::search_words(terms);
        let opposites = words
            .iter()
            .enumerate()
            .filter(|(_, w)| words::is_modal(w.split(' ').next().unwrap()))
            .map(|(i, w)| (i, words::opposite(w)))
            .collect();
        let parts = words::parts(&words);
        Self {
            terms: terms.to_vec(),
            words,
            opposites,
            parts,
        }
    }
    pub(super) fn is_match(&self, row: &Value, kind: &Kind) -> bool {
        words::holds_all(&self.words, &joined(row, kind.fields))
    }
    /// Whether any row can be partly held: a shorter query cannot be, unless a row
    /// holds a modal word's opposite, and stop words alone name nothing.
    pub(super) fn has_partials(&self) -> bool {
        self.words.len() + usize::from(!self.opposites.is_empty()) > MIN_PARTIAL_WORDS
            && !words::is_stop(&self.words[0])
    }
    /// The sort key and matched words of a row whose heading and body hold at least
    /// MIN_PARTIAL_WORDS of the words, a modal word's opposite counting but reported as
    /// missing. Every word holding a digit must be there as well.
    pub(super) fn partial(
        &self,
        context: &Context,
        row: &Value,
        kind: &Kind,
    ) -> Option<(Key, Vec<bool>)> {
        let text = joined(row, &[kind.heading, kind.body].concat());
        let found: Vec<bool> = self.words.iter().map(|w| words::has(w, &text)).collect();
        let held = found.iter().filter(|f| **f).count();
        let opposed = self
            .opposites
            .iter()
            .filter(|(i, opposite)| !found[*i] && words::has(opposite, &text))
            .count();
        let numbers = self
            .words
            .iter()
            .zip(&found)
            .all(|(w, f)| *f || !words::has_digit(w));
        if held + opposed < MIN_PARTIAL_WORDS || !numbers {
            return None;
        }
        let title = joined(row, kind.heading);
        let titled = self.words.iter().filter(|w| words::has(w, &title)).count();
        Some((
            (
                usize::MAX - held,
                usize::MAX - titled,
                priority(context, row),
            ),
            found,
        ))
    }
}
pub(super) const MIN_PARTIAL_WORDS: usize = 2;

/// One page of the rows holding every word of the query, then of those holding some.
/// A partial hit always ranks below every match and is never reported as one.
pub(super) struct Search<'a> {
    pub(super) context: &'a Context,
    pub(super) files: &'a [PathBuf],
    pub(super) query: &'a Query,
    pub(super) scope_terms: &'a [String],
    pub(super) scope: &'a dyn Fn(&Value) -> bool,
    pub(super) kind: &'a Kind<'static>,
    // The result for one row, given the index it came from.
    pub(super) build: &'a dyn Fn(&Path, &Value) -> Result<Value, String>,
    pub(super) limit: usize,
    pub(super) offset: usize,
    pub(super) corpus: Value,
}

pub(super) fn search_rows(search: Search<'_>) -> Result<Value, String> {
    Ok(search_rows_counted(search)?.0)
}

fn finish_buckets(
    full_bucket: Bucket,
    partial_bucket: Bucket,
    partial_err: Option<String>,
    end: usize,
) -> Result<(Vec<Value>, Vec<Value>), String> {
    let full = full_bucket.into_values();
    let partial = if full.len() > end {
        Vec::new()
    } else if let Some(err) = partial_err {
        return Err(err);
    } else {
        let mut items = partial_bucket.into_values();
        items.truncate(end + 1 - full.len());
        items
    };
    Ok((full, partial))
}

pub(super) fn search_rows_counted(search: Search<'_>) -> Result<(Value, bool), String> {
    let _ = search.scope_terms;
    let end = search.offset + search.limit;
    let mut size = 0u64;
    for path in search.files {
        bounded_size(search.context, path, &mut size)?;
    }
    let (mut full_bucket, mut partial_bucket) = (Bucket::new(end + 1), Bucket::new(end + 1));
    let (mut partial_err, mut buf) = (None, Vec::new());
    let want_partials = search.query.has_partials();
    for path in search.files {
        let (file_index, mut handle) = load_corpus_index(path, search.kind.cache_kind)?;
        let full_ids = index::all_candidates(&file_index.index, &search.query.words);
        scan_candidates(
            path,
            &file_index,
            &mut handle,
            &full_ids,
            &mut full_bucket,
            &mut buf,
            &mut |p, row| accept_match(&search, p, row),
        )?;
        if full_bucket.best.len() <= end && want_partials && partial_err.is_none() {
            let partial_ids = index::partial_candidates(
                &file_index.index,
                &search.query.words,
                MIN_PARTIAL_WORDS,
            );
            partial_err = scan_candidates(
                path,
                &file_index,
                &mut handle,
                &partial_ids,
                &mut partial_bucket,
                &mut buf,
                &mut |p, row| accept_partial(&search, p, row),
            )
            .err();
        }
    }
    let (full, partial) = finish_buckets(full_bucket, partial_bucket, partial_err, end)?;
    let no_rows = full.is_empty() && partial.is_empty();
    Ok((finish_search(search, full, partial, end), no_rows))
}

fn accept_match(search: &Search<'_>, path: &Path, row: &Value) -> Assessed {
    if !(search.scope)(row) || !search.query.is_match(row, search.kind) {
        return Ok(None);
    }
    let tier = tier(
        &search.query.words,
        &search.query.terms,
        search.kind.heading,
        search.kind.body,
        row,
    );
    Ok(Some((
        (tier, priority(search.context, row), 0),
        (search.build)(path, row)?,
    )))
}

fn accept_partial(search: &Search<'_>, path: &Path, row: &Value) -> Assessed {
    let Some((key, found)) = search.query.partial(search.context, row, search.kind) else {
        return Ok(None);
    };
    if search.query.is_match(row, search.kind) || !(search.scope)(row) {
        return Ok(None);
    }
    let mut value = (search.build)(path, row)?;
    value["match"] = json!("partial");
    value["matched_words"] = json!(listed(&search.query.words, &found, true));
    value["missing_words"] = json!(listed(&search.query.words, &found, false));
    Ok(Some((key, value)))
}

fn listed<'a>(words: &'a [String], found: &[bool], held: bool) -> Vec<&'a String> {
    words
        .iter()
        .zip(found)
        .filter(|(_, flag)| **flag == held)
        .map(|(word, _)| word)
        .collect()
}

fn finish_search(search: Search<'_>, full: Vec<Value>, partial: Vec<Value>, end: usize) -> Value {
    let (matched, more) = (full.len(), full.len() + partial.len() > end);
    let mut hits: Vec<Value> = full
        .into_iter()
        .chain(partial)
        .skip(search.offset)
        .take(search.limit)
        .collect();
    let partial_hits = hits.split_off(matched.saturating_sub(search.offset).min(hits.len()));
    let mut result = page(
        hits,
        end,
        more,
        policy("NOTICE"),
        search.context.limit("MAX_OFFSET", 10000),
    );
    result["corpus"] = search.corpus;
    let mut dropped: Vec<&String> = Vec::new();
    for term in &search.query.terms {
        if words::is_stop(term) && !search.query.parts.contains(term) && !dropped.contains(&term) {
            dropped.push(term);
        }
    }
    if !partial_hits.is_empty() {
        result["notice"] = json!(format!(
            "{} {}",
            result["notice"].as_str().unwrap(),
            policy("PARTIAL_NOTICE")
        ));
    }
    result["partial_hits"] = json!(partial_hits);
    result["dropped_words"] = json!(dropped);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::retrieval::tests::{Tree, scratch};

    fn test_context() -> Context {
        Context {
            root: None,
            limits: Default::default(),
            denied: false,
            principal_acts: None,
            fault: None,
        }
    }

    fn run_counted(
        ctx: &Context,
        path: &Path,
        query: &Query,
        build: &dyn Fn(&Path, &Value) -> Result<Value, String>,
    ) -> Result<(Value, bool), String> {
        search_rows_counted(Search {
            context: ctx,
            files: &[path.to_path_buf()],
            query,
            scope_terms: &[],
            scope: &|_| true,
            kind: &SECTIONS,
            build,
            limit: 5,
            offset: 10,
            corpus: json!({}),
        })
    }

    #[test]
    fn search_rows_counted_reports_empty_without_rescan() {
        let dir = Tree(scratch("aus-accounting-mcp-query-counted"));
        fs::create_dir_all(&dir.0).unwrap();
        let path = dir.0.join("sections.jsonl");
        let rows = [
            json!({"act":"Act A","section":"1","heading":"Levy","text":"levy receipt rule"}),
            json!({"act":"Act A","section":"2","heading":"Note","text":"levy receipt only"}),
        ];
        fs::write(&path, format!("{}\n{}\n", rows[0], rows[1])).unwrap();
        let ctx = test_context();
        let build = |_: &Path, row: &Value| Ok(row.clone());
        let q = Query::new(&["levy".into(), "receipt".into(), "missing".into()]);
        let (page, no_rows) = run_counted(&ctx, &path, &q, &build).unwrap();
        assert!(!no_rows);
        assert_eq!(page["partial_hits"].as_array().unwrap().len(), 0);
        let absent = Query::new(&["nonexistent".into()]);
        assert!(run_counted(&ctx, &path, &absent, &build).unwrap().1);
        let err = run_counted(&ctx, &path, &q, &|_, _| Err("boom".into())).unwrap_err();
        assert_eq!(err, "boom");
    }
}
