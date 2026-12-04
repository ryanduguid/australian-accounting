// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use super::{
    Context, POLICY,
    corpus::{self, Ranked},
    linked, page, splitlines, terms, words,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::BinaryHeap,
    fs, io,
    path::{Component, Path, PathBuf},
};

const READ_ERROR: &str = "Cannot read that UTF-8 Markdown file in the configured library.";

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

fn decode(raw: &[u8], context: &Context) -> Result<(Vec<String>, String), String> {
    if raw.len() > context.limit("MAX_FILE_BYTES", 8_000_000) {
        return Err("Markdown file exceeds the 8 MB retrieval limit.".into());
    }
    let text = std::str::from_utf8(raw).map_err(|_| READ_ERROR)?;
    Ok((
        splitlines(text.strip_prefix('\u{feff}').unwrap_or(text)),
        Sha256::digest(raw)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect(),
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

/// A call for one document: its name, lines and digest.
type Visit<'a> = dyn FnMut(&str, &[String], &str) -> Result<(), String> + 'a;

/// Each readable Markdown file with its lines and digest, within the library's bounds,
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
        let raw = path(root, &name).and_then(|p| {
            context
                .read(
                    &p,
                    context
                        .limit("MAX_FILE_BYTES", 8_000_000)
                        .min(context.limit("MAX_LIBRARY_BYTES", 64_000_000) - *progress.size),
                )
                .map_err(|_| READ_ERROR.into())
        });
        let Ok(raw) = raw else {
            progress.skipped.push(name);
            continue;
        };
        *progress.size += raw.len();
        if *progress.size > context.limit("MAX_LIBRARY_BYTES", 64_000_000) {
            return Err("Library exceeds 64 MB; configure a smaller folder.".into());
        }
        let Ok((lines, digest)) = decode(&raw, context) else {
            progress.skipped.push(name);
            continue;
        };
        visit(&name, &lines, &digest)?;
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
    // shortcut: ranking scans the whole library on every search, as the Python server
    // does; add an index if a measured library query set needs one.
    let cap = offset + limit + 1;
    let mut best: BinaryHeap<Ranked<(usize, usize)>> = BinaryHeap::new();
    let (mut skipped, mut order) = (Vec::new(), 0);
    documents(context, &root, &mut skipped, &mut |name, lines, digest| {
        let (mut heading, mut pdf_page) = (None, Value::Null);
        for (index, line) in lines.iter().enumerate() {
            advance(line, &mut heading, &mut pdf_page);
            if !words::holds_all(&words, &payday_super_checker::py::casefold(line)) {
                continue;
            }
            let row = json!({"heading":heading,"line":line});
            let key = (
                corpus::tier(&words, &terms, &["heading"], &["line"], &row),
                order,
            );
            order += 1;
            if best.len() < cap || best.peek().is_some_and(|worst| key < worst.key) {
                // A line too long to excerpt still takes its rank, as null, so the
                // next offset lands after the last one this page consumed.
                let value = shape(name, digest, lines, index + 1, 3, heading, pdf_page.clone())
                    .unwrap_or(Value::Null);
                corpus::retain(&mut best, Ranked { key, value }, cap);
            }
        }
        Ok(())
    })?;
    Ok(search_page(
        best.into_sorted_vec(),
        offset,
        limit,
        skipped.len(),
        context.limit("MAX_OFFSET", 10000),
    ))
}

fn search_page(
    best: Vec<Ranked<(usize, usize)>>,
    offset: usize,
    limit: usize,
    skipped: usize,
    max_offset: usize,
) -> Value {
    let more = best.len() > offset + limit;
    let matches = best
        .into_iter()
        .skip(offset)
        .take(limit)
        .map(|ranked| ranked.value)
        .filter(|value| !value.is_null())
        .collect();
    let mut value = page(
        matches,
        offset + limit,
        more,
        POLICY["library"]["NOTICE"].as_str().unwrap(),
        max_offset,
    );
    value["skipped_files"] = json!(skipped);
    value
}

/// What the configured library holds, for `aus-accounting-mcp doctor`.
pub(super) fn census(context: &Context) -> Result<Value, String> {
    let root = context.root("AUS_ACCOUNTING_LIBRARY_ROOT", "Markdown folder", "")?;
    let (mut skipped, mut files, mut rows) = (Vec::new(), 0, 0);
    documents(context, &root, &mut skipped, &mut |_, lines, _| {
        files += 1;
        rows += lines.len();
        Ok(())
    })?;
    Ok(json!({"files":files,"rows":rows,"skipped":skipped}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    #[test]
    fn path_refuses_a_file_that_cannot_be_resolved() {
        let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join("scratch")
            .join(format!(
                "aus-accounting-mcp-lib-gone-{}",
                std::process::id()
            ));
        fs::create_dir_all(&base).unwrap();
        fs::write(base.join("doc.md"), "# Doc\n").unwrap();
        let err = path_with(&base, "doc.md", |_| Err(io::Error::other("gone"))).unwrap_err();
        let _ = fs::remove_dir_all(&base);
        assert_eq!(err, READ_ERROR);
    }

    #[test]
    fn path_refuses_file_whose_canonical_target_leaves_root() {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join("scratch")
            .join(format!(
                "aus-accounting-mcp-lib-escape-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
        let real = base.join("real");
        let alias = base.join("alias");
        fs::create_dir_all(&real).unwrap();
        fs::write(real.join("doc.md"), "# Doc\n").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(&real, &alias).unwrap();
        #[cfg(windows)]
        std::os::windows::fs::symlink_dir(&real, &alias).unwrap();
        let err = path(&alias, "doc.md").unwrap_err();
        let _ = fs::remove_dir_all(&base);
        assert_eq!(err, "The file must remain inside the configured library.");
    }
}
