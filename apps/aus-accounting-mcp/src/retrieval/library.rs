// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use super::Context;
use super::POLICY;
use super::corpus;
use super::corpus::Ranked;
use super::index;
use super::index::FileSig;
use super::linked;
use super::page;
use super::splitlines;
use super::terms;
use super::words;
use serde_json::Value;
use serde_json::json;
use sha2::Digest;
use sha2::Sha256;
use std::collections::BinaryHeap;
use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::Component;
use std::path::Path;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::LazyLock;
use std::sync::Mutex;

const READ_ERROR: &str = "Cannot read that UTF-8 Markdown file in the configured library.";
const LIBRARY_CACHE_MAX_BYTES: usize = 64 * 1024 * 1024;
const LIBRARY_CACHE_MAX_ROOTS: usize = 4;

fn path(root: &Path, name: &str) -> Result<PathBuf, String> {
    path_with(root, name, |candidate| fs::canonicalize(candidate))
}

/// `path`, resolving the checked file's real location with `canonical`.
fn path_with(
    root: &Path,
    name: &str,
    canonical: impl Fn(&Path) -> io::Result<PathBuf>,
) -> Result<PathBuf, String> {
    let relative = Path::new(name);
    if relative.is_absolute()
        || name.contains(':')
        || relative.components().any(|p| match p {
            Component::Normal(n) => n.to_string_lossy().starts_with('.'),
            Component::CurDir => false,
            _ => true,
        })
        || !relative
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("md"))
    {
        return Err("Use a relative .md path inside the configured library.".into());
    }
    // Python Path discards trailing separators and CurDir components before I/O.
    let candidate = root.join(relative.components().collect::<PathBuf>());
    for part in candidate.ancestors().take_while(|p| *p != root) {
        if linked(part).map_err(|_| READ_ERROR)? {
            return Err("Library links and junctions are not read.".into());
        }
    }
    if !canonical(&candidate)
        .map_err(|_| READ_ERROR)?
        .starts_with(root)
    {
        return Err("The file must remain inside the configured library.".into());
    }
    Ok(candidate)
}

fn decode_lines(raw: &[u8], context: &Context) -> Result<Vec<String>, String> {
    if raw.len() > context.limit("MAX_FILE_BYTES", 8_000_000) {
        return Err("Markdown file exceeds the 8 MB retrieval limit.".into());
    }
    let text = std::str::from_utf8(raw).map_err(|_| READ_ERROR)?;
    Ok(splitlines(text.strip_prefix('\u{feff}').unwrap_or(text)))
}

fn decode(raw: &[u8], context: &Context) -> Result<(Vec<String>, String), String> {
    Ok((
        decode_lines(raw, context)?,
        payday_super_checker::rates::hex(&Sha256::digest(raw)),
    ))
}

pub(super) fn excerpt(
    name: &str,
    lines: &[String],
    digest: &str,
    start: usize,
    count: usize,
) -> Result<Value, String> {
    if start < 1 {
        return Err("start_line must be at least 1.".into());
    }
    if start > lines.len() {
        return Err("start_line is beyond the end of the document.".into());
    }
    let (mut heading, mut pdf_page) = (None, Value::Null);
    for line in &lines[..start] {
        advance(line, &mut heading, &mut pdf_page);
    }
    shape(name, digest, lines, start, count, heading, pdf_page)
}

/// Moves the heading and PDF page in force before `line` to those in force after it.
/// The heading is kept whole so ranking sees every word; `shape` truncates it.
fn advance<'a>(line: &'a str, heading: &mut Option<&'a str>, pdf_page: &mut Value) {
    if line.starts_with('#') {
        *heading = Some(line);
    }
    for (index, _) in line.match_indices("<!-- PDF page ") {
        let after = &line[index + "<!-- PDF page ".len()..];
        let digits: String = after
            .chars()
            .map_while(payday_super_checker::py::decimal_value)
            .map(|d| char::from(b'0' + d as u8))
            .collect();
        if !digits.is_empty() {
            let number = digits.trim_start_matches('0');
            // Decimal digits are 0 to 9 (`decimal_value`) and a leading zero is trimmed, so this is
            // a JSON integer; `arbitrary_precision` keeps any length of one.
            *pdf_page = serde_json::from_str(if number.is_empty() { "0" } else { number })
                .expect("trimmed decimal digits are a JSON integer");
            break;
        }
    }
}

fn shape(
    name: &str,
    digest: &str,
    lines: &[String],
    start: usize,
    count: usize,
    heading: Option<&str>,
    pdf_page: Value,
) -> Result<Value, String> {
    // Truncate only at a line boundary so citation ranges remain exact.
    let mut end = (start - 1).saturating_add(count).min(lines.len());
    let mut length = lines[start - 1..end]
        .iter()
        .map(|s| s.chars().count())
        .sum::<usize>()
        + (end - start);
    while length > 12000 && end > start {
        end -= 1;
        length -= 1 + lines[end].chars().count();
    }
    if length > 12000 {
        return Err("The selected line exceeds 12000 characters; select another line.".into());
    }
    let heading = heading.map(|h| h.chars().take(300).collect::<String>());
    Ok(
        json!({"path":name,"sha256":digest,"start_line":start,"end_line":end,"total_lines":lines.len(),"heading":heading,"pdf_page":pdf_page,"text":lines[start - 1..end].join("\n"),"notice":POLICY["library"]["NOTICE"]}),
    )
}

pub(super) fn read(
    context: &Context,
    name: &str,
    start: usize,
    count: usize,
) -> Result<Value, String> {
    let root = context.root("AUS_ACCOUNTING_LIBRARY_ROOT", "Markdown folder", "")?;
    let raw = context
        .read(
            &path(&root, name)?,
            context.limit("MAX_FILE_BYTES", 8_000_000),
        )
        .map_err(|_| READ_ERROR)?;
    let (lines, digest) = decode(&raw, context)?;
    excerpt(name, &lines, &digest, start, count)
}

/// A call for one document: its name, lines, raw bytes and open-handle signature.
type Visit<'a> = dyn FnMut(&str, &[String], &[u8], Option<FileSig>) -> Result<(), String> + 'a;

/// Each readable Markdown file with its lines, within the library's bounds,
/// in folder and name order. A file that cannot be read is named in `skipped` and left out.
fn documents(
    context: &Context,
    root: &Path,
    skipped: &mut Vec<String>,
    visit: &mut Visit<'_>,
) -> Result<(), String> {
    let (mut size, mut count) = (0, 0);
    let mut pending = vec![root.to_path_buf()];
    while let Some(directory) = pending.pop() {
        let Some((mut folders, mut files)) = listed(&directory)? else {
            continue;
        };
        folders.sort_by(|a, b| a.0.cmp(&b.0));
        pending.extend(folders.into_iter().rev().map(|(_, path)| path));
        files.sort_by(|a, b| a.0.cmp(&b.0));
        read_files(
            context,
            root,
            &mut Progress {
                size: &mut size,
                count: &mut count,
                skipped,
            },
            visit,
            files,
        )?;
    }
    Ok(())
}

type NamedPaths = Vec<(String, PathBuf)>;

fn listed(directory: &Path) -> Result<Option<(NamedPaths, NamedPaths)>, String> {
    let Ok(entries) = fs::read_dir(directory) else {
        return Ok(None);
    };
    let mut folders = Vec::new();
    let mut files = Vec::new();
    for entry in entries.flatten() {
        let filename = entry.file_name();
        if filename.as_encoded_bytes().first() == Some(&b'.') {
            continue;
        }
        let path = entry.path();
        if !path.is_dir()
            && !path
                .extension()
                .is_some_and(|s| s.eq_ignore_ascii_case("md"))
        {
            continue;
        }
        let name = filename
            .into_string()
            .map_err(|_| "Library paths must use Unicode names.")?;
        if path.is_dir() {
            if !linked(&path).unwrap_or(true) {
                folders.push((name, path));
            }
        } else {
            files.push((name, path));
        }
    }
    Ok(Some((folders, files)))
}

struct Progress<'a> {
    size: &'a mut usize,
    count: &'a mut usize,
    skipped: &'a mut Vec<String>,
}

fn read_files(
    context: &Context,
    root: &Path,
    progress: &mut Progress<'_>,
    visit: &mut Visit<'_>,
    files: Vec<(String, PathBuf)>,
) -> Result<(), String> {
    // `listed` passes only non-folders whose extension is `md` in any ASCII case.
    for (_, candidate) in files {
        *progress.count += 1;
        if *progress.count > context.limit("MAX_FILES", 1000) {
            return Err("Library exceeds 1000 Markdown files; configure a smaller folder.".into());
        }
        let name = library_name(root, &candidate);
        let read = path(root, &name).and_then(|p| {
            context
                .read_with_sig(
                    &p,
                    context
                        .limit("MAX_FILE_BYTES", 8_000_000)
                        .min(context.limit("MAX_LIBRARY_BYTES", 64_000_000) - *progress.size),
                )
                .map_err(|_| READ_ERROR.into())
        });
        let Ok((raw, sig)) = read else {
            progress.skipped.push(name);
            continue;
        };
        *progress.size += raw.len();
        if *progress.size > context.limit("MAX_LIBRARY_BYTES", 64_000_000) {
            return Err("Library exceeds 64 MB; configure a smaller folder.".into());
        }
        let Ok(lines) = decode_lines(&raw, context) else {
            progress.skipped.push(name);
            continue;
        };
        visit(&name, &lines, &raw, sig)?;
    }
    Ok(())
}

fn library_name(root: &Path, candidate: &Path) -> String {
    candidate
        .strip_prefix(root)
        .unwrap()
        .components()
        .map(|c| c.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct Posting {
    doc: u32,
    line: u32,
}

#[derive(PartialEq, Eq)]
enum FpEntry {
    Dir {
        rel: String,
        readable: bool,
        linked: bool,
    },
    File {
        rel: String,
        sig: Option<FileSig>,
        linked: bool,
    },
}

#[derive(PartialEq, Eq)]
struct TreeFingerprint {
    entries: Vec<FpEntry>,
}

struct LibraryDoc {
    name: String,
    lines: Vec<String>,
    headings: Vec<usize>,
    pdf_pages: Vec<(usize, Value)>,
    digest: String,
}

impl LibraryDoc {
    fn from_raw(name: String, lines: Vec<String>, raw: &[u8]) -> Self {
        let mut headings = Vec::new();
        let mut pdf_pages = Vec::new();
        let (mut heading, mut pdf_page) = (None, Value::Null);
        for (idx, line) in lines.iter().enumerate() {
            let before_page = pdf_page.clone();
            advance(line, &mut heading, &mut pdf_page);
            if line.starts_with('#') {
                headings.push(idx);
            }
            if pdf_page != before_page {
                pdf_pages.push((idx, pdf_page.clone()));
            }
        }
        Self {
            name,
            lines,
            headings,
            pdf_pages,
            digest: payday_super_checker::rates::hex(&Sha256::digest(raw)),
        }
    }

    fn heading_at(&self, index: usize) -> Option<&str> {
        let pos = self
            .headings
            .partition_point(|&h| h <= index)
            .checked_sub(1)?;
        Some(self.lines[self.headings[pos]].as_str())
    }

    fn pdf_page_at(&self, index: usize) -> Value {
        self.pdf_pages
            .partition_point(|&(p, _)| p <= index)
            .checked_sub(1)
            .map_or(Value::Null, |pos| self.pdf_pages[pos].1.clone())
    }
}

fn doc_bytes(doc: &LibraryDoc) -> usize {
    let line_bytes: usize = doc.lines.iter().map(String::len).sum();
    line_bytes
        + doc.lines.len() * std::mem::size_of::<String>()
        + doc.headings.len() * std::mem::size_of::<usize>()
        + doc.pdf_pages.len() * (std::mem::size_of::<usize>() + std::mem::size_of::<Value>())
        + doc.digest.len()
        + doc.name.len()
        + std::mem::size_of::<LibraryDoc>()
}

struct LibrarySnapshot {
    docs: Vec<LibraryDoc>,
    skipped: usize,
    index: HashMap<String, Vec<Posting>>,
}

type LibraryCacheKey = (PathBuf, usize, usize, usize);

struct CachedLibrary {
    fingerprint: TreeFingerprint,
    bytes: usize,
    tick: u64,
    snapshot: Arc<LibrarySnapshot>,
}

struct LibraryCache {
    entries: HashMap<LibraryCacheKey, CachedLibrary>,
    total_bytes: usize,
    tick: u64,
}

impl LibraryCache {
    fn new() -> Self {
        Self {
            entries: HashMap::new(),
            total_bytes: 0,
            tick: 0,
        }
    }

    fn get(
        &mut self,
        key: &LibraryCacheKey,
        fingerprint: &TreeFingerprint,
    ) -> Option<Arc<LibrarySnapshot>> {
        let matches = self
            .entries
            .get(key)
            .is_some_and(|entry| entry.fingerprint == *fingerprint);
        if !matches {
            if let Some(stale) = self.entries.remove(key) {
                self.total_bytes = self.total_bytes.saturating_sub(stale.bytes);
            }
            return None;
        }
        self.tick += 1;
        let entry = self.entries.get_mut(key).expect("verified library key");
        entry.tick = self.tick;
        Some(Arc::clone(&entry.snapshot))
    }

    fn insert_if(
        &mut self,
        cacheable: bool,
        key: LibraryCacheKey,
        fingerprint: TreeFingerprint,
        bytes: usize,
        snapshot: Arc<LibrarySnapshot>,
    ) {
        if cacheable {
            self.insert(key, fingerprint, bytes, snapshot);
        }
    }

    fn insert(
        &mut self,
        key: LibraryCacheKey,
        fingerprint: TreeFingerprint,
        bytes: usize,
        snapshot: Arc<LibrarySnapshot>,
    ) {
        if let Some(old) = self.entries.remove(&key) {
            self.total_bytes = self.total_bytes.saturating_sub(old.bytes);
        }
        if bytes > LIBRARY_CACHE_MAX_BYTES {
            return;
        }
        while self.entries.len() >= LIBRARY_CACHE_MAX_ROOTS
            || self.total_bytes.saturating_add(bytes) > LIBRARY_CACHE_MAX_BYTES
        {
            let oldest = self
                .entries
                .iter()
                .min_by_key(|(_, entry)| entry.tick)
                .map(|(k, _)| k.clone())
                .expect("non-empty library cache");
            let evicted = self.entries.remove(&oldest).expect("oldest library entry");
            self.total_bytes = self.total_bytes.saturating_sub(evicted.bytes);
        }
        self.tick += 1;
        self.total_bytes += bytes;
        self.entries.insert(
            key,
            CachedLibrary {
                fingerprint,
                bytes,
                tick: self.tick,
                snapshot,
            },
        );
    }
}

static LIBRARY_CACHE: LazyLock<Mutex<LibraryCache>> =
    LazyLock::new(|| Mutex::new(LibraryCache::new()));

fn decode_entry_name(filename: std::ffi::OsString) -> Result<String, String> {
    filename
        .into_string()
        .map_err(|_| "Library paths must use Unicode names.".into())
}

fn collect_dir_entries(directory: &Path) -> Result<Option<(NamedPaths, NamedPaths)>, String> {
    let Ok(dir_entries) = fs::read_dir(directory) else {
        return Ok(None);
    };
    let (mut folders, mut files) = (Vec::new(), Vec::new());
    for entry in dir_entries.flatten() {
        let filename = entry.file_name();
        if filename.as_encoded_bytes().first() == Some(&b'.') {
            continue;
        }
        let entry_path = entry.path();
        let is_dir = entry_path.is_dir();
        if !is_dir
            && !entry_path
                .extension()
                .is_some_and(|s| s.eq_ignore_ascii_case("md"))
        {
            continue;
        }
        let name = decode_entry_name(filename)?;
        if is_dir {
            folders.push((name, entry_path));
        } else {
            files.push((name, entry_path));
        }
    }
    folders.sort_by(|a, b| a.0.cmp(&b.0));
    files.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(Some((folders, files)))
}

fn fingerprint_tree(root: &Path) -> Result<TreeFingerprint, String> {
    let mut entries = Vec::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(directory) = pending.pop() {
        let Some((folders, files)) = collect_dir_entries(&directory)? else {
            entries.push(FpEntry::Dir {
                rel: library_name(root, &directory),
                readable: false,
                linked: false,
            });
            continue;
        };
        for (_, folder) in folders.iter().rev() {
            let is_link = linked(folder).unwrap_or(true);
            entries.push(FpEntry::Dir {
                rel: library_name(root, folder),
                readable: !is_link,
                linked: is_link,
            });
            if !is_link {
                pending.push(folder.clone());
            }
        }
        for (_, file) in files {
            let is_link = linked(&file).unwrap_or(true);
            let sig = if is_link {
                FileSig::of(&file).ok().flatten()
            } else {
                fs::File::open(&file)
                    .ok()
                    .and_then(|mut f| FileSig::of_sampled_file(&mut f).ok().flatten())
            };
            entries.push(FpEntry::File {
                rel: library_name(root, &file),
                sig,
                linked: is_link,
            });
        }
    }
    Ok(TreeFingerprint { entries })
}

fn build_snapshot(
    context: &Context,
    root: &Path,
) -> Result<(Arc<LibrarySnapshot>, usize, bool), String> {
    let (mut docs, mut index, mut skipped) = (Vec::new(), HashMap::new(), Vec::new());
    let mut cacheable = true;
    documents(context, root, &mut skipped, &mut |name, lines, raw, sig| {
        cacheable &= sig.is_some();
        let doc_id = docs.len() as u32;
        for (line_idx, line) in lines.iter().enumerate() {
            let folded = payday_super_checker::py::casefold(line);
            index::index_folded_doc(
                &mut index,
                &folded,
                Posting {
                    doc: doc_id,
                    line: line_idx as u32,
                },
            );
        }
        docs.push(LibraryDoc::from_raw(name.to_owned(), lines.to_vec(), raw));
        Ok(())
    })?;
    let bytes = docs.iter().map(doc_bytes).sum::<usize>() + index::index_bytes(&index, docs.len());
    Ok((
        Arc::new(LibrarySnapshot {
            docs,
            skipped: skipped.len(),
            index,
        }),
        bytes,
        cacheable,
    ))
}

fn load_snapshot(context: &Context, root: &Path) -> Result<Arc<LibrarySnapshot>, String> {
    #[cfg(test)]
    if context.denied {
        return Ok(build_snapshot(context, root)?.0);
    }
    let key = (
        root.to_path_buf(),
        context.limit("MAX_FILE_BYTES", 8_000_000),
        context.limit("MAX_LIBRARY_BYTES", 64_000_000),
        context.limit("MAX_FILES", 1000),
    );
    let fingerprint = fingerprint_tree(root)?;
    let fp_cacheable = fingerprint
        .entries
        .iter()
        .all(|e| !matches!(e, FpEntry::File { sig: None, .. }));
    if fp_cacheable
        && let Some(hit) = LIBRARY_CACHE
            .lock()
            .expect("library cache lock")
            .get(&key, &fingerprint)
    {
        return Ok(hit);
    }
    let (snapshot, bytes, docs_cacheable) = build_snapshot(context, root)?;
    LIBRARY_CACHE.lock().expect("library cache lock").insert_if(
        fp_cacheable && docs_cacheable,
        key,
        fingerprint,
        bytes,
        Arc::clone(&snapshot),
    );
    Ok(snapshot)
}

fn rank_candidates(
    snapshot: &LibrarySnapshot,
    words: &[String],
    terms: &[String],
    cap: usize,
) -> BinaryHeap<Ranked<(usize, usize)>> {
    let candidates = index::all_candidates(&snapshot.index, words);
    let mut best: BinaryHeap<Ranked<(usize, usize)>> = BinaryHeap::new();
    let mut order = 0;
    for posting in candidates {
        let doc_idx = posting.doc as usize;
        let line_idx = posting.line as usize;
        let doc = &snapshot.docs[doc_idx];
        let line = &doc.lines[line_idx];
        if !words::holds_all(words, &payday_super_checker::py::casefold(line)) {
            continue;
        }
        let heading = doc.heading_at(line_idx);
        let row = json!({"heading": heading, "line": line});
        let key = (
            corpus::tier(words, terms, &["heading"], &["line"], &row),
            order,
        );
        order += 1;
        if best.len() < cap || best.peek().is_some_and(|worst| key < worst.key) {
            // A line too long to excerpt still takes its rank, as null, so the
            // next offset lands after the last one this page consumed.
            let value = if line.chars().count() > 12000 {
                Value::Null
            } else {
                json!([doc_idx, line_idx])
            };
            corpus::retain(&mut best, Ranked { key, value }, cap);
        }
    }
    best
}

fn resolve_page(
    context: &Context,
    snapshot: &LibrarySnapshot,
    best: Vec<Ranked<(usize, usize)>>,
    offset: usize,
    limit: usize,
) -> Result<Value, String> {
    let more = best.len() > offset + limit;
    let mut matches = Vec::new();
    for ranked in best.into_iter().skip(offset).take(limit) {
        if ranked.value.is_null() {
            continue;
        }
        let pair = ranked.value.as_array().expect("doc/line pair");
        let doc_idx = pair[0].as_u64().expect("doc index") as usize;
        let line_idx = pair[1].as_u64().expect("line index") as usize;
        let doc = &snapshot.docs[doc_idx];
        matches.push(shape(
            &doc.name,
            &doc.digest,
            &doc.lines,
            line_idx + 1,
            3,
            doc.heading_at(line_idx),
            doc.pdf_page_at(line_idx),
        )?);
    }
    let mut value = page(
        matches,
        offset + limit,
        more,
        POLICY["library"]["NOTICE"].as_str().unwrap(),
        context.limit("MAX_OFFSET", 10000),
    );
    value["skipped_files"] = json!(snapshot.skipped);
    Ok(value)
}

/// Every line holding all the query words, best first. Each word counts, stop words
/// too, and is compared whole; a modal and the "not" after it are one word.
pub(super) fn search(
    context: &Context,
    query: &str,
    limit: usize,
    offset: usize,
) -> Result<Value, String> {
    let terms = terms(query);
    if terms.is_empty() {
        return Err("Supply at least one word to search for.".into());
    }
    let root = context.root("AUS_ACCOUNTING_LIBRARY_ROOT", "Markdown folder", "")?;
    let words = words::query_words(&terms);
    let snapshot = load_snapshot(context, &root)?;
    let best = rank_candidates(&snapshot, &words, &terms, offset + limit + 1);
    resolve_page(context, &snapshot, best.into_sorted_vec(), offset, limit)
}

/// What the configured library holds, for `aus-accounting-mcp doctor`.
pub(super) fn census(context: &Context) -> Result<Value, String> {
    let root = context.root("AUS_ACCOUNTING_LIBRARY_ROOT", "Markdown folder", "")?;
    let (mut skipped, mut files, mut rows) = (Vec::new(), 0, 0);
    documents(context, &root, &mut skipped, &mut |_, lines, _, _| {
        files += 1;
        rows += lines.len();
        Ok(())
    })?;
    Ok(json!({"files":files,"rows":rows,"skipped":skipped}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::retrieval::tests::{Tree, scratch};

    #[test]
    fn path_refuses_a_file_that_cannot_be_resolved() {
        let tree = Tree(scratch("aus-accounting-mcp-lib-gone"));
        let base = &tree.0;
        fs::create_dir_all(base).unwrap();
        fs::write(base.join("doc.md"), "# Doc\n").unwrap();
        let err = path_with(base, "doc.md", |_| Err(io::Error::other("gone"))).unwrap_err();
        assert_eq!(err, READ_ERROR);
    }

    #[test]
    fn path_refuses_file_whose_canonical_target_leaves_root() {
        let tree = Tree(scratch("aus-accounting-mcp-lib-escape"));
        let base = &tree.0;
        let real = base.join("real");
        let alias = base.join("alias");
        fs::create_dir_all(&real).unwrap();
        fs::write(real.join("doc.md"), "# Doc\n").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(&real, &alias).unwrap();
        #[cfg(windows)]
        std::os::windows::fs::symlink_dir(&real, &alias).unwrap();
        let err = path(&alias, "doc.md").unwrap_err();
        assert_eq!(err, "The file must remain inside the configured library.");
    }

    fn test_context(root: PathBuf) -> Context {
        Context {
            root: Some(root),
            limits: Default::default(),
            denied: false,
            principal_acts: None,
            fault: None,
        }
    }

    #[test]
    fn search_cache_invalidates_on_edit_add_delete_and_preserves_sha256() {
        let tree = Tree(scratch("aus-accounting-mcp-lib-cache"));
        let root = &tree.0;
        fs::create_dir_all(root).unwrap();
        let first = "# Heading\n<!-- PDF page 7 -->\nGST credit claim\n";
        fs::write(root.join("a.md"), first).unwrap();
        let ctx = test_context(root.clone());

        let hit1 = search(&ctx, "gst credit", 10, 0).unwrap();
        assert_eq!(hit1["matches"].as_array().unwrap().len(), 1);
        assert_eq!(
            hit1["matches"][0]["sha256"],
            payday_super_checker::rates::hex(&Sha256::digest(first.as_bytes()))
        );
        assert_eq!(hit1["matches"][0]["pdf_page"], 7);
        assert_eq!(hit1["matches"][0]["heading"], "# Heading");
        // Second call serves from cache with identical output.
        assert_eq!(search(&ctx, "gst credit", 10, 0).unwrap(), hit1);

        // Editing a file invalidates the cache and updates digest.
        let edited = "# Updated\n<!-- PDF page 9 -->\nGST credit claim updated\n";
        fs::write(root.join("a.md"), edited).unwrap();
        let hit2 = search(&ctx, "claim updated", 10, 0).unwrap();
        assert_eq!(hit2["matches"].as_array().unwrap().len(), 1);
        assert_eq!(
            hit2["matches"][0]["sha256"],
            payday_super_checker::rates::hex(&Sha256::digest(edited.as_bytes()))
        );
        assert_eq!(hit2["matches"][0]["pdf_page"], 9);

        // Adding a second file invalidates and includes it.
        fs::write(root.join("b.md"), "Bonus gst credit line\n").unwrap();
        let hit3 = search(&ctx, "gst credit", 10, 0).unwrap();
        assert_eq!(hit3["matches"].as_array().unwrap().len(), 2);

        // Deleting the added file invalidates and removes it.
        fs::remove_file(root.join("b.md")).unwrap();
        let hit4 = search(&ctx, "gst credit", 10, 0).unwrap();
        assert_eq!(hit4["matches"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn search_cache_skips_symlinks_and_respects_long_line_rank() {
        let tree = Tree(scratch("aus-accounting-mcp-lib-cache-edges"));
        let root = &tree.0.join("lib");
        let outside = &tree.0.join("outside");
        fs::create_dir_all(root).unwrap();
        fs::create_dir_all(outside).unwrap();
        fs::write(outside.join("secret.md"), "token secret\n").unwrap();
        let link = root.join("link.md");
        #[cfg(unix)]
        std::os::unix::fs::symlink(outside.join("secret.md"), &link).unwrap();
        #[cfg(windows)]
        std::os::windows::fs::symlink_file(outside.join("secret.md"), &link).unwrap();
        let long = format!("token {}", "x".repeat(12010));
        fs::write(root.join("a.md"), format!("{long}\ntoken valid\n")).unwrap();
        let ctx = test_context(root.clone());

        let page1 = search(&ctx, "token", 1, 0).unwrap();
        assert_eq!(page1["skipped_files"], 1);
        assert_eq!(page1["matches"].as_array().unwrap().len(), 0);
        assert_eq!(page1["has_more"], true);
        let page2 = search(&ctx, "token", 1, 1).unwrap();
        assert_eq!(page2["matches"][0]["text"], "token valid");
        assert_eq!(page2["has_more"], false);
    }

    #[test]
    fn fingerprint_handles_linked_and_missing_dirs_and_non_unicode_names() {
        let tree = Tree(scratch("aus-accounting-mcp-lib-fp"));
        let root = &tree.0;
        fs::create_dir_all(root).unwrap();
        let sub = root.join("sub");
        let outside = root.join("outside-dir");
        fs::create_dir_all(&outside).unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(&outside, &sub).unwrap();
        #[cfg(windows)]
        std::os::windows::fs::symlink_dir(&outside, &sub).unwrap();
        let fp = fingerprint_tree(root).unwrap();
        assert!(
            fp.entries
                .iter()
                .any(|e| matches!(e, FpEntry::Dir { linked: true, .. }))
        );
        let missing_fp = fingerprint_tree(&root.join("missing")).unwrap();
        assert!(matches!(
            missing_fp.entries.first(),
            Some(FpEntry::Dir {
                readable: false,
                ..
            })
        ));
        #[cfg(windows)]
        let bad = {
            use std::os::windows::ffi::OsStringExt;
            std::ffi::OsString::from_wide(&[0xd800])
        };
        #[cfg(unix)]
        let bad = {
            use std::os::unix::ffi::OsStringExt;
            std::ffi::OsString::from_vec(vec![0xff])
        };
        assert_eq!(
            decode_entry_name(bad).unwrap_err(),
            "Library paths must use Unicode names."
        );
    }

    #[test]
    fn library_same_size_edit_invalidates_snapshot_and_keeps_digest_consistent() {
        let tree = Tree(scratch("aus-accounting-mcp-lib-same-size"));
        let root = &tree.0;
        fs::create_dir_all(root).unwrap();
        let file = root.join("doc.md");
        let v1 = "alpha token value\n";
        let v2 = "bravo token value\n";
        assert_eq!(v1.len(), v2.len());
        fs::write(&file, v1).unwrap();
        let ctx = test_context(root.clone());
        let r1 = search(&ctx, "alpha", 5, 0).unwrap();
        assert_eq!(
            r1["matches"][0]["sha256"],
            payday_super_checker::rates::hex(&Sha256::digest(v1.as_bytes()))
        );
        fs::write(&file, v2).unwrap();
        assert_eq!(search(&ctx, "alpha", 5, 0).unwrap()["matches"], json!([]));
        let r2 = search(&ctx, "bravo", 5, 0).unwrap();
        assert_eq!(r2["matches"][0]["text"], "bravo token value");
        assert_eq!(
            r2["matches"][0]["sha256"],
            payday_super_checker::rates::hex(&Sha256::digest(v2.as_bytes()))
        );
    }

    #[test]
    fn library_cache_replace_and_oversize() {
        let root = scratch("aus-accounting-mcp-lib-cache-ops");
        let mut cache = LibraryCache::new();
        let key = (root, 8_000_000, 64_000_000, 1000);
        let fp = || TreeFingerprint {
            entries: Vec::new(),
        };
        let snap = Arc::new(LibrarySnapshot {
            docs: Vec::new(),
            skipped: 0,
            index: HashMap::new(),
        });
        cache.insert_if(false, key.clone(), fp(), 10, Arc::clone(&snap));
        cache.insert_if(true, key.clone(), fp(), 10, Arc::clone(&snap));
        cache.insert(key.clone(), fp(), 20, Arc::clone(&snap));
        cache.insert(key, fp(), LIBRARY_CACHE_MAX_BYTES + 1, snap);
    }
}
