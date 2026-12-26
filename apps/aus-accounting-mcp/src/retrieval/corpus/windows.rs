// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Select one index per title using its rows' dates, never a folder's name.
use super::super::{Context, as_at, linked, read_all};
use super::dated::{First, first_in};
use super::rows::{READ_ERROR, Rows, bounded_size, indexes};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

struct Index {
    path: PathBuf,
    first: First,
    prefix: u64,
}

fn builds(root: &Path) -> Result<Vec<PathBuf>, String> {
    let folder = root.join("compilations");
    if !folder.is_dir() || linked(&folder).unwrap_or(true) {
        return Ok(Vec::new());
    }
    let mut builds = Vec::new();
    for entry in read_all(fs::read_dir(folder), READ_ERROR)? {
        let build = entry.path();
        if !entry.file_name().to_string_lossy().starts_with('.')
            && build.is_dir()
            && !linked(&build).unwrap_or(true)
        {
            builds.push(build);
        }
    }
    builds.sort();
    Ok(builds)
}

fn choose(mut versions: Vec<Index>) -> Result<Index, String> {
    versions.sort_by(|a, b| {
        a.first.1["compilation_date"]
            .as_str()
            .cmp(&b.first.1["compilation_date"].as_str())
    });
    for (earlier, later) in versions.iter().zip(versions.iter().skip(1)) {
        let (left, first) = &earlier.first;
        let (_, second) = &later.first;
        let start = second["compilation_date"].as_str();
        let end = first["superseded_from"].as_str();
        if end.is_none() || end > start {
            return Err(format!(
                "Compilations of {} overlap. Check the corpus before retrying.",
                as_at::register_id(left)
            ));
        }
    }
    // When there is no captured version, the newest index supplies the refusal.
    let index = versions
        .iter()
        .position(|entry| entry.first.1["status"] == as_at::CAPTURED)
        .unwrap_or(versions.len() - 1);
    Ok(versions.swap_remove(index))
}

fn edition_files(
    context: &Context,
    root: &Path,
    current: &[PathBuf],
) -> Result<Vec<PathBuf>, String> {
    let mut files = current.to_vec();
    let maximum = context.limit("MAX_INDEX_FILES", 5000);
    for build in builds(root)? {
        files.extend(indexes(context, &build)?);
        if files.len() > maximum {
            return Err(format!(
                "Corpus exceeds {maximum} title indexes; configure a smaller corpus."
            ));
        }
    }
    Ok(files)
}

pub(super) fn titles_for(
    context: &Context,
    root: &Path,
    current: &[PathBuf],
    on: &str,
    only: Option<&str>,
) -> Result<Vec<(PathBuf, First)>, String> {
    let mut groups = BTreeMap::<_, Vec<Index>>::new();
    let mut size = 0;
    let files = edition_files(context, root, current)?;
    // A single snapshot keeps its original per-index semantics. With history,
    // the directory binds every edition to the title a citation will open.
    let has_history = files.len() > current.len();
    for path in files {
        let id = path.parent().and_then(Path::file_name).ok_or(READ_ERROR)?;
        if only.is_some_and(|wanted| id != wanted) {
            continue;
        }
        // Before looking for a first usable row, allow for a wholly malformed
        // file. Charge every byte actually consumed, including skipped lines.
        let mut worst = size;
        bounded_size(context, &path, &mut worst)?;
        let mut rows = Rows::open(&path, &[]).map_err(|_| READ_ERROR)?;
        let first = first_in(&mut rows, on)?;
        let prefix = rows.consumed();
        size += prefix;
        if let Some(first) = first {
            if has_history
                && first.0["register_id"]
                    .as_str()
                    .is_none_or(|value| id != value)
            {
                return Err("The index register ID does not match its title directory.".into());
            }
            groups.entry(id.to_owned()).or_default().push(Index {
                path,
                first,
                prefix,
            });
        }
    }
    // The chosen files can be searched in full. Their prefixes already count.
    let mut titles = Vec::new();
    for versions in groups.into_values() {
        let Index {
            path,
            first,
            prefix,
        } = choose(versions)?;
        size -= prefix;
        bounded_size(context, &path, &mut size)?;
        titles.push((path, first));
    }
    Ok(titles)
}
