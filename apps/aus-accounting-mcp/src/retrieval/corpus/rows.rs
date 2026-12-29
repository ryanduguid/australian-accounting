// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use super::super::Context;
use super::super::Lines;
use super::super::POLICY;
use super::super::index;
use super::super::index::ByteCache;
use super::super::index::FileSig;
use super::super::index::LineSpan;
use super::super::linked;
use super::super::parse_json;
use super::super::read_all;
use super::super::terms;
use payday_super_checker::py;
use serde_json::Value;
use serde_json::json;
use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::Path;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::LazyLock;
use std::sync::Mutex;

pub(super) const READ_ERROR: &str = "Cannot read a UTF-8 JSONL index in the configured corpus.";
const CORPUS_CACHE_MAX_BYTES: usize = 128 * 1024 * 1024;
const CORPUS_CACHE_MAX_ENTRIES: usize = 5000;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum CorpusKind {
    Sections,
    Rates,
}

impl CorpusKind {
    fn fields(self) -> &'static [&'static str] {
        match self {
            Self::Sections => &["act", "section", "heading", "container", "text"],
            Self::Rates => &["act", "section", "heading", "topic", "content"],
        }
    }
}

pub(super) struct CorpusFileIndex {
    pub(super) spans: Vec<LineSpan>,
    pub(super) index: HashMap<String, Vec<u32>>,
    pub(super) first_row: Option<Value>,
}

static CORPUS_INDEXES: LazyLock<Mutex<ByteCache<(PathBuf, CorpusKind), CorpusFileIndex>>> =
    LazyLock::new(|| {
        Mutex::new(ByteCache::new(
            CORPUS_CACHE_MAX_BYTES,
            CORPUS_CACHE_MAX_ENTRIES,
        ))
    });

const FIRST_ROW_FIELDS: &[&str] = &[
    "register_id",
    "act",
    "compilation_date",
    "retrieved",
    "version_is_current",
    "superseded_from",
];

fn strip_first_row(row: &Value) -> Value {
    let mut map = serde_json::Map::with_capacity(FIRST_ROW_FIELDS.len());
    for &field in FIRST_ROW_FIELDS {
        if let Some(value) = row.get(field) {
            map.insert(field.to_owned(), value.clone());
        }
    }
    Value::Object(map)
}

fn build_corpus_index(
    file: fs::File,
    kind: CorpusKind,
) -> Result<(Arc<CorpusFileIndex>, usize, fs::File), String> {
    let mut spans = Vec::new();
    let mut index = HashMap::new();
    let mut first_row = None;
    let fields = kind.fields();
    let mut reader = Lines::from_file(file);
    while let Some(item) = reader.next_with_span() {
        let (span, raw) = item.map_err(|_| READ_ERROR)?;
        let row = match parse_json(&raw) {
            Ok(row) if row.is_object() => row,
            Err(error) if error == "JSON nesting exceeds 1000 containers." => {
                return Err(READ_ERROR.into());
            }
            _ => continue,
        };
        if first_row.is_none() {
            first_row = Some(strip_first_row(&row));
        }
        let row_idx = spans.len() as u32;
        let folded = joined(&row, fields);
        index::index_folded_doc(&mut index, &folded, row_idx);
        spans.push(span);
    }
    let first_bytes = first_row.as_ref().map_or(0, |v| v.to_string().len() + 64);
    let bytes = index::index_bytes(&index, spans.len())
        + spans.len() * std::mem::size_of::<LineSpan>()
        + first_bytes;
    Ok((
        Arc::new(CorpusFileIndex {
            spans,
            index,
            first_row,
        }),
        bytes,
        reader.into_file(),
    ))
}

pub(super) fn load_corpus_index(
    path: &Path,
    kind: CorpusKind,
) -> Result<(Arc<CorpusFileIndex>, fs::File), String> {
    let mut file = fs::File::open(path).map_err(|_| READ_ERROR)?;
    let open_sig = FileSig::of_content(&mut file).map_err(|_| READ_ERROR)?;
    let key = (path.to_path_buf(), kind);
    if let Some(hit) = CORPUS_INDEXES
        .lock()
        .expect("corpus index cache")
        .get_signed(&key, open_sig)
    {
        return Ok((hit, file));
    }
    let (built, bytes, file) = build_corpus_index(file, kind)?;
    CORPUS_INDEXES
        .lock()
        .expect("corpus index cache")
        .insert_signed(key, open_sig, bytes, Arc::clone(&built));
    Ok((built, file))
}

pub(super) fn policy(name: &str) -> &'static str {
    POLICY["corpus"][name].as_str().unwrap()
}
pub(super) fn string<'a>(row: &'a Value, field: &str) -> Option<&'a str> {
    row[field].as_str()
}
pub(super) fn py_string(value: &Value) -> String {
    div7a_loan_review::raw::Raw::from_value(value).py_str()
}
pub(super) fn root(context: &Context) -> Result<PathBuf, String> {
    context.root(
        "AUS_ACCOUNTING_CORPUS_ROOT",
        "legislation corpus folder",
        policy("SETUP_ROUTES"),
    )
}
pub(super) fn query_terms(query: &str, field: &str) -> Result<Vec<String>, String> {
    let result = terms(query);
    if result.is_empty() {
        Err(format!("Supply at least one word in {field}."))
    } else {
        Ok(result)
    }
}
pub(super) fn optional_words(input: &Value, field: &str) -> Result<Vec<String>, String> {
    match input[field].as_str().filter(|s| !s.is_empty()) {
        Some(text) => query_terms(text, field),
        None => Ok(Vec::new()),
    }
}
pub(in crate::retrieval) fn joined(row: &Value, fields: &[&str]) -> String {
    py::casefold(
        &fields
            .iter()
            .filter_map(|f| string(row, f))
            .collect::<Vec<_>>()
            .join(" "),
    )
}
pub(in crate::retrieval) fn holds(row: &Value, fields: &[&str], words: &[String]) -> bool {
    let joined = joined(row, fields);
    words.iter().all(|w| joined.contains(w))
}

/// The entries of the corpus's `markdown` folder, sorted by name.
fn title_entries(root: &Path) -> Result<Vec<fs::DirEntry>, String> {
    let titles = root.join("markdown");
    if !titles.is_dir() || linked(&titles).unwrap_or(true) {
        return Err("The corpus folder must contain a markdown directory of title indexes.".into());
    }
    let mut entries = read_all(fs::read_dir(titles), READ_ERROR)?;
    entries.sort_by_key(|e| e.file_name().to_string_lossy().into_owned());
    Ok(entries)
}

pub(super) fn indexes(context: &Context, root: &Path) -> Result<Vec<PathBuf>, String> {
    index_files(context, &title_entries(root)?)
}

fn index_files(context: &Context, entries: &[fs::DirEntry]) -> Result<Vec<PathBuf>, String> {
    let files: Vec<_> = entries
        .iter()
        .filter_map(|e| {
            let directory = e.path();
            if e.file_name().to_string_lossy().starts_with('.')
                || linked(&directory).unwrap_or(true)
                || !directory.is_dir()
            {
                return None;
            }
            let index = directory.join("sections.jsonl");
            (index.is_file() && !linked(&index).unwrap_or(true)).then_some(index)
        })
        .collect();
    if files.is_empty() {
        return Err("No title indexes found under the configured corpus folder.".into());
    }
    let maximum = context.limit("MAX_INDEX_FILES", 5000);
    if files.len() > maximum {
        return Err(format!(
            "Corpus exceeds {maximum} title indexes; configure a smaller corpus."
        ));
    }
    Ok(files)
}

struct FilterMeta {
    ascii_mask: u128,
    all_ascii: bool,
    has_slash: bool,
}

impl FilterMeta {
    fn from_terms(terms: &[String]) -> Self {
        let mut ascii_mask = 0u128;
        let mut all_ascii = true;
        let mut has_slash = false;
        for term in terms {
            if term.contains('/') {
                has_slash = true;
            }
            for byte in term.bytes() {
                if byte < 128 {
                    ascii_mask |= 1u128 << byte.to_ascii_lowercase();
                } else {
                    all_ascii = false;
                }
            }
        }
        Self {
            ascii_mask,
            all_ascii,
            has_slash,
        }
    }

    fn may_hide_term(&self, line: &str) -> bool {
        let bytes = line.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] != b'\\' {
                i += 1;
                continue;
            }
            let Some(&next) = bytes.get(i + 1) else {
                return true;
            };
            match next {
                b'/' if self.has_slash => return true,
                b'u' => {
                    if self.unicode_escape_may_hide(&bytes[i + 2..]) {
                        return true;
                    }
                    i += 6;
                    continue;
                }
                _ => {}
            }
            i += 2;
        }
        false
    }

    fn unicode_escape_may_hide(&self, rest: &[u8]) -> bool {
        let Some(hex) = rest.get(..4) else {
            return true;
        };
        let mut code = 0u32;
        for &byte in hex {
            let Some(digit) = (byte as char).to_digit(16) else {
                return true;
            };
            code = (code << 4) | digit;
        }
        if (0xd800..=0xdfff).contains(&code) {
            return true;
        }
        if code < 128 {
            return self.ascii_mask & (1u128 << (code as u8).to_ascii_lowercase()) != 0;
        }
        if !self.all_ascii {
            return true;
        }
        let ch = char::from_u32(code).expect("non-surrogate BMP scalar");
        let mut buf = [0u8; 4];
        py::casefold(ch.encode_utf8(&mut buf))
            .bytes()
            .any(|b| b < 128 && self.ascii_mask & (1u128 << b) != 0)
    }
}

fn contains_ascii_ignore_case(haystack: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() {
        return true;
    }
    haystack
        .windows(needle.len())
        .any(|window| window.eq_ignore_ascii_case(needle))
}

fn line_holds_terms(line: &str, filter: &[String], meta: &FilterMeta, least: usize) -> bool {
    if line.is_ascii() && meta.all_ascii {
        let haystack = line.as_bytes();
        filter
            .iter()
            .filter(|t| contains_ascii_ignore_case(haystack, t.as_bytes()))
            .count()
            >= least
    } else {
        let folded = py::casefold(line);
        filter
            .iter()
            .filter(|t| folded.contains(t.as_str()))
            .count()
            >= least
    }
}

/// Stream universal-newline UTF-8 JSONL. Decode every scanned line, even when
/// a raw prefilter subsequently excludes it. Malformed JSON rows are skipped.
/// `least` asks a raw line for that many of the filter's terms, as a partial hit
/// needs; None asks for every term.
pub(super) struct Rows {
    lines: Lines,
    filter: Vec<String>,
    meta: FilterMeta,
    least: Option<usize>,
}
impl Rows {
    pub(super) fn prefix(path: &Path, remaining: u64) -> io::Result<Self> {
        let mut rows = Self::open(path, &[])?;
        // One extra byte distinguishes a complete final row from a truncated one.
        rows.lines
            .reader
            .get_mut()
            .set_limit(remaining.saturating_add(1));
        Ok(rows)
    }

    pub(super) fn consumed(&self) -> u64 {
        self.lines.offset as u64
    }

    pub(super) fn open(path: &Path, filter: &[String]) -> io::Result<Self> {
        Self::open_some(path, filter, None)
    }
    pub(super) fn open_some(
        path: &Path,
        filter: &[String],
        least: Option<usize>,
    ) -> io::Result<Self> {
        Ok(Self {
            lines: Lines::open(path)?,
            meta: FilterMeta::from_terms(filter),
            filter: filter.to_vec(),
            least,
        })
    }
}
impl Iterator for Rows {
    type Item = io::Result<Value>;
    fn next(&mut self) -> Option<Self::Item> {
        let required = self.least.unwrap_or(self.filter.len());
        loop {
            let line = match self.lines.next()? {
                Ok(line) => line,
                Err(e) => return Some(Err(e)),
            };
            if required > 0
                && !self.meta.may_hide_term(&line)
                && !line_holds_terms(&line, &self.filter, &self.meta, required)
            {
                continue;
            }
            match parse_json(&line) {
                Ok(row) if row.is_object() => return Some(Ok(row)),
                Err(error) if error == "JSON nesting exceeds 1000 containers." => {
                    return Some(Err(io::Error::new(io::ErrorKind::InvalidData, error)));
                }
                _ => {}
            }
        }
    }
}

pub(super) fn provenance(root: &Path) -> Value {
    let path = root.join("sources.json");
    let mut result = json!({});
    if !path.is_file() || linked(&path).unwrap_or(true) {
        return result;
    }
    let Ok(text) = fs::read_to_string(&path) else {
        return result;
    };
    let Ok(record) = parse_json(&text) else {
        return result;
    };
    for field in [
        "corpus",
        "source",
        "retrieved",
        "licence",
        "licence_url",
        "licence_note",
    ] {
        if let Some(value) = record[field].as_str() {
            result[field] = json!(value);
        }
    }
    if let Some(value) = record["attribution_markdown"].as_str() {
        result["attribution"] = json!(value);
    }
    result
}

pub(super) fn bounded_size(context: &Context, path: &Path, size: &mut u64) -> Result<(), String> {
    *size = size.saturating_add(fs::metadata(path).map_err(|_| READ_ERROR)?.len());
    check_size(context, *size)
}

pub(super) fn check_size(context: &Context, size: u64) -> Result<(), String> {
    let maximum = context.limit("MAX_CORPUS_BYTES", 320_000_000);
    if size > maximum as u64 {
        return Err(format!(
            "Corpus exceeds {} MB; configure a smaller corpus.",
            maximum / 1_000_000
        ));
    }
    Ok(())
}

/// How many lines are rows a search can return, and how many are not.
fn count_rows(path: &Path, required: &[&str]) -> Result<(usize, usize), String> {
    let (mut rows, mut unreadable) = (0, 0);
    for line in Lines::open(path).map_err(|e| e.to_string())? {
        let line = line.map_err(|e| e.to_string())?;
        let row = parse_json(&line).ok().filter(Value::is_object);
        if row.is_some_and(|row| required.iter().all(|key| row[*key].is_string())) {
            rows += 1;
        } else if !line.trim_matches(py::is_space).is_empty() {
            unreadable += 1;
        }
    }
    Ok((rows, unreadable))
}

/// What the configured corpus holds, for `aus-accounting-mcp doctor`.
pub(in crate::retrieval) fn census(context: &Context) -> Result<Value, String> {
    let root = root(context)?;
    let entries = title_entries(&root)?;
    let files = index_files(context, &entries)?;
    let (mut rows, mut unreadable, mut size) = (0, 0, 0);
    for path in &files {
        bounded_size(context, path, &mut size)?;
        let (held, bad) = count_rows(path, &["row_id", "text"])?;
        rows += held;
        unreadable += bad;
    }
    let path = root.join("rates/rates.jsonl");
    let mut rates = Value::Null;
    if path.is_file()
        && !linked(&path).unwrap_or(true)
        && !linked(path.parent().unwrap()).unwrap_or(true)
    {
        let (held, bad) = count_rows(&path, &["rate_id", "content"])?;
        rates = json!(held);
        unreadable += bad;
    }
    let entries = entries
        .iter()
        .filter(|e| !e.file_name().to_string_lossy().starts_with('.'))
        .count();
    Ok(
        json!({"indexes":files.len(),"rows":rows,"rate_rows":rates,"unreadable":unreadable,
        "skipped_entries":entries - files.len()}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::retrieval::tests::{Tree, scratch};

    #[test]
    fn filter_meta_is_sound_for_unicode_and_slash_escapes() {
        let ascii = FilterMeta::from_terms(&["gst".into()]);
        assert!(!ascii.may_hide_term(r#"{"text":"hello\/world"}"#));
        assert!(!ascii.may_hide_term(r#"{"text":"s 40\u2013230 Commissioner\u2019s"}"#));
        assert!(!ascii.may_hide_term(r#"{"text":"letter \u0041"}"#));
        assert!(!ascii.may_hide_term(r#"{"text":"escaped \\u0067"}"#));
        assert!(ascii.may_hide_term(r#"{"text":"\u0067st"}"#));
        assert!(ascii.may_hide_term(r#"{"text":"g\u017ft"}"#));
        assert!(ascii.may_hide_term(r#"{"text":"\ud83d\ude00"}"#));
        assert!(ascii.may_hide_term(r#"{"text":"\u12"}"#));
        assert!(ascii.may_hide_term(r"\u12"));
        assert!(ascii.may_hide_term(r#"{"text":"bad\uZZZZ"}"#));
        assert!(ascii.may_hide_term("{\"text\":\"trailing\\"));

        let slash = FilterMeta::from_terms(&["2026/1".into()]);
        assert!(slash.may_hide_term(r#"{"id":"2026\/1"}"#));

        let non_ascii = FilterMeta::from_terms(&["café".into()]);
        assert!(non_ascii.may_hide_term(r#"{"text":"\u00a0"}"#));
        assert!(!non_ascii.may_hide_term(r#"{"text":"plain"}"#));
        assert!(contains_ascii_ignore_case(b"GST", b""));
        assert!(contains_ascii_ignore_case(b"Hello GST", b"gst"));
        assert!(!contains_ascii_ignore_case(b"hi", b"gst"));
    }

    #[test]
    fn rows_prefilter_handles_escapes_and_non_ascii_folding() {
        let dir = Tree(scratch("aus-accounting-mcp-rows-prefilter"));
        fs::create_dir_all(&dir.0).unwrap();
        let path = dir.0.join("sections.jsonl");
        let lines = [
            r#"{"text":"plain unrelated\u2019s row"}"#,
            r#"{"text":"g\u017ft credit"}"#,
            r#"{"text":"literal gſt credit"}"#,
            r#"{"text":"slash 2026\/1"}"#,
            "not json",
            "[1,2]",
        ];
        fs::write(&path, lines.join("\n")).unwrap();
        let found: Vec<Value> = Rows::open(&path, &["gst".into()])
            .unwrap()
            .map(Result::unwrap)
            .collect();
        assert_eq!(found.len(), 2);
        let slash: Vec<Value> = Rows::open(&path, &["2026/1".into()])
            .unwrap()
            .map(Result::unwrap)
            .collect();
        assert_eq!(slash.len(), 1);
        let all: Vec<Value> = Rows::open(&path, &[])
            .unwrap()
            .map(Result::unwrap)
            .collect();
        assert_eq!(all.len(), 4);
    }

    #[test]
    fn corpus_index_caches_invalidates_and_rejects_deep_nesting() {
        let dir = Tree(scratch("aus-accounting-mcp-corpus-cache"));
        fs::create_dir_all(&dir.0).unwrap();
        let path = dir.0.join("sections.jsonl");
        fs::write(&path, "not json\n{\"act\":\"A\",\"text\":\"first levy\"}\n").unwrap();
        let (first, _) = load_corpus_index(&path, CorpusKind::Sections).unwrap();
        assert_eq!(first.spans.len(), 1);
        assert!(first.index.contains_key("levy"));
        assert!(
            !first
                .first_row
                .as_ref()
                .unwrap()
                .as_object()
                .unwrap()
                .contains_key("text")
        );
        // Repeat hits cache.
        let (second, _) = load_corpus_index(&path, CorpusKind::Sections).unwrap();
        assert!(Arc::ptr_eq(&first, &second));
        // Edit invalidates cache.
        fs::write(
            &path,
            "{\"act\":\"A\",\"text\":\"second receipt rule updated\"}\n",
        )
        .unwrap();
        let (third, _) = load_corpus_index(&path, CorpusKind::Sections).unwrap();
        assert!(!Arc::ptr_eq(&first, &third));
        assert!(third.index.contains_key("receipt"));
        // Deep nesting (> 1000) fails cleanly without caching.
        let deep = format!("{}{}", "[".repeat(1005), "]".repeat(1005));
        fs::write(&path, format!("{deep}\n")).unwrap();
        assert_eq!(
            load_corpus_index(&path, CorpusKind::Sections)
                .err()
                .as_deref(),
            Some(READ_ERROR)
        );
    }
}
