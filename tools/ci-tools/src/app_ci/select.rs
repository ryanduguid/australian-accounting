// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! `app-ci select`: what a pull request changed, and the checks it selects.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};
use std::process::Command;

use toml::{Table, Value};

use super::{CRATES, DEPENDENCIES, Env, PACKAGES, PATH_JOBS, refuse};
use crate::crates::{Row, Stop, UMBRELLA, crates, json_object, linked, read_toml};
use crate::package::{clean, is_anneal_path, is_release_workflow, is_shared, parse_changed_paths};
use crate::release::python::{is_space, splitlines, strip};

/// Root Python tests and the tool workspaces, which none of the crates reads.
const CRATE_UNRELATED_PREFIXES: [&str; 2] = ["tests/", "tools/"];
/// Shared policy, listing and lock files that none of the crates reads.
const CRATE_UNRELATED_FILES: [&str; 9] = [
    "README.md",
    "CONTRIBUTING.md",
    "SECURITY.md",
    "AGENTS.md",
    "IMPORTS.md",
    "llms.txt",
    "server.json",
    "uv.lock",
    ".github/dependabot.yml",
];
const CRATE_UNRELATED_SHARED: [&str; 2] = [".github/assets/", ".github/mutation-score/"];
const DEP_SECTIONS: [&str; 3] = ["dependencies", "dev-dependencies", "build-dependencies"];

/// The crates and parity engines a pull request must check.
#[derive(Debug, PartialEq)]
pub struct CrateSelection {
    pub crates: Vec<Row>,
    pub run: bool,
    pub parity_run: bool,
    pub parity_engines: Vec<String>,
    pub all_parity: bool,
}

/// The stderr note and the `$GITHUB_OUTPUT` lines for one selection.
pub(super) fn run(root: &Path, app: &str, event: &str, env: Env) -> Result<(String, String), Stop> {
    let pull_request = event == "pull_request";
    let paths = if pull_request {
        changed_paths(root)
    } else {
        Vec::new()
    };
    if app == CRATES {
        return Ok(crate_lines(&select_crates(&paths, root)?));
    }
    let selected = if PATH_JOBS.contains(&app) {
        path_selected(&paths, &trigger_paths(env)?)
    } else {
        should_run(app, &paths)
    };
    let run = !pull_request || selected;
    let reason = if run {
        "relevant or unknown change"
    } else {
        "only known unrelated paths"
    };
    Ok((
        format!("Application checks: {reason}\n"),
        format!("run={run}\n"),
    ))
}

fn crate_lines(selection: &CrateSelection) -> (String, String) {
    let mut parity_names = Vec::new();
    if selection.parity_run {
        parity_names.extend(selection.parity_engines.iter().map(String::as_str));
        parity_names.push(umbrella_name());
    }
    let parity_glob = if parity_names.is_empty() {
        String::new()
    } else {
        format!("{{{}}}", parity_names.join(","))
    };
    let parity_env = if !selection.parity_run || selection.all_parity {
        String::new()
    } else {
        selection.parity_engines.join(",")
    };
    let names: Vec<&str> = selection
        .crates
        .iter()
        .map(|row| field(row, "package"))
        .collect();
    let reason = if selection.run {
        format!("selected {} crate(s): {}", names.len(), names.join(", "))
    } else {
        "only known unrelated paths".into()
    };
    let rows: Vec<String> = selection
        .crates
        .iter()
        .map(|row| json_object(row))
        .collect();
    let lines = format!(
        "run={}\nparity-run={}\nci-matrix={{\"include\":[{}]}}\nparity={parity_glob}\nparity-count={}\nparity-engines={parity_env}\n",
        selection.run,
        selection.parity_run,
        rows.join(","),
        parity_names.len()
    );
    (format!("Crate checks: {reason}\n"), lines)
}

fn umbrella_name() -> &'static str {
    UMBRELLA.rsplit('/').next().unwrap_or(UMBRELLA)
}

fn field<'a>(row: &'a Row, key: &str) -> &'a str {
    row.iter()
        .find(|(name, _)| name == key)
        .map_or("", |(_, value)| value.as_str())
}

/// The application's checks run unless every path is known and outside the
/// shared paths, its own folder, the root tests and the engines it links.
pub fn should_run(app: &str, paths: &[String]) -> bool {
    let dependencies = DEPENDENCIES
        .iter()
        .find(|(name, _)| *name == app)
        .map_or(&[][..], |(_, deps)| *deps);
    let mut relevant = vec![format!("apps/{app}/"), "tests/".into()];
    relevant.extend(dependencies.iter().map(|name| format!("packages/{name}/")));
    let mut known: Vec<String> = PACKAGES
        .iter()
        .map(|name| format!("packages/{name}/"))
        .collect();
    known.extend(DEPENDENCIES.iter().map(|(name, _)| format!("apps/{name}/")));
    known.push("verify/anneal/".into());
    if app == super::MCP {
        return change_selects(paths, &relevant, &known);
    }
    paths.is_empty()
        || paths.iter().any(|path| {
            !clean(path)
                || (!is_release_workflow(path)
                    && !is_anneal_path(path)
                    && (is_shared(path)
                        || starts_with_any(path, &relevant)
                        || !starts_with_any(path, &known)))
        })
}

fn starts_with_any(path: &str, prefixes: &[String]) -> bool {
    prefixes
        .iter()
        .any(|prefix| path.starts_with(prefix.as_str()))
}

/// True unless every path is known and outside the shared and relevant paths.
pub fn change_selects(paths: &[String], relevant: &[String], known: &[String]) -> bool {
    paths.is_empty()
        || paths.iter().any(|path| {
            !clean(path)
                || is_shared(path)
                || starts_with_any(path, relevant)
                || !starts_with_any(path, known)
        })
}

/// The CI_PATHS patterns, one per line; none is an error rather than a skip.
pub fn trigger_paths(env: Env) -> Result<Vec<String>, Stop> {
    let value = env("CI_PATHS").unwrap_or_default();
    let patterns: Vec<String> = splitlines(&value)
        .into_iter()
        .map(strip)
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect();
    if patterns.is_empty() {
        return Err(refuse("CI_PATHS names no paths"));
    }
    Ok(patterns)
}

/// True when a changed path matches a pattern, or what changed is unknown.
/// fnmatch's `*` also matches `/`, unlike GitHub's; CI_PATHS holds only literal
/// paths and a trailing `/**`, which select the same paths in both.
pub fn path_selected(paths: &[String], patterns: &[String]) -> bool {
    paths.is_empty()
        || paths.iter().any(|path| {
            patterns
                .iter()
                .any(|pattern| crate::orphans::fnmatch(path, pattern))
        })
}

/// Both sides of a pull request's merge commit; uncertainty (no merge commit,
/// a failed diff or unreadable output) gives no paths, which selects every check.
pub fn changed_paths(root: &Path) -> Vec<String> {
    let Some(commit) = git(root, &["cat-file", "-p", "HEAD"]) else {
        return Vec::new();
    };
    let header = commit.split(|&b| b == b'\n' || b == b'\r');
    let mut parents = 0;
    for line in header.take_while(|line| !line.is_empty()) {
        parents += usize::from(line.starts_with(b"parent "));
    }
    if parents != 2 {
        return Vec::new();
    }
    git(
        root,
        &[
            "diff",
            "--name-only",
            "--no-renames",
            "-z",
            "HEAD^1..HEAD",
            "--",
        ],
    )
    .map_or_else(Vec::new, |diff| parse_changed_paths(&diff))
}

fn git(root: &Path, args: &[&str]) -> Option<Vec<u8>> {
    let done = Command::new("git")
        .args(args)
        .current_dir(root)
        .output()
        .ok()?;
    done.status.success().then_some(done.stdout)
}

/// The Rust crates and parity engines a pull request must check.
pub fn select_crates(paths: &[String], root: &Path) -> Result<CrateSelection, Stop> {
    let all_crates = crates(root, false)?;
    let ci_crates = crates(root, true)?;
    let linked_engines = linked(root)?;
    let deps = if paths.is_empty() {
        None
    } else {
        crate_dependencies(root)?
    };
    let direct = deps
        .as_ref()
        .and_then(|_| direct_crates(paths, &all_crates, &ci_crates));
    let (Some(deps), Some(direct)) = (deps, direct) else {
        return Ok(CrateSelection {
            crates: ci_crates,
            run: true,
            parity_run: true,
            parity_engines: linked_engines,
            all_parity: true,
        });
    };
    if direct.is_empty() {
        return Ok(CrateSelection {
            crates: Vec::new(),
            run: false,
            parity_run: false,
            parity_engines: Vec::new(),
            all_parity: false,
        });
    }
    let mut selected = reverse_closure(&direct, &deps);
    let (parity_run, parity_engines, all_parity) =
        parity_scope(&direct, &mut selected, &linked_engines);
    Ok(CrateSelection {
        crates: ci_crates
            .into_iter()
            .filter(|row| selected.contains(field(row, "package")))
            .collect(),
        run: true,
        parity_run,
        parity_engines,
        all_parity,
    })
}

fn prefix(row: &Row) -> String {
    format!("{}/{}/", field(row, "root"), field(row, "package"))
}

/// Directly changed crate names, or None when the paths fail closed: a path
/// outside ci.yml's crates must be in a crate with its own workflow, the root
/// tests or the tools, or be a shared file known to affect no crate.
fn direct_crates(
    paths: &[String],
    all_crates: &[Row],
    ci_crates: &[Row],
) -> Option<BTreeSet<String>> {
    let names: BTreeSet<&str> = ci_crates.iter().map(|row| field(row, "package")).collect();
    let mut unrelated: Vec<String> = all_crates
        .iter()
        .filter(|row| !names.contains(field(row, "package")))
        .map(prefix)
        .collect();
    unrelated.extend(CRATE_UNRELATED_PREFIXES.map(String::from));
    let mut direct = BTreeSet::new();
    for path in paths {
        if !clean(path) {
            return None;
        }
        if CRATE_UNRELATED_FILES.contains(&path.as_str())
            || CRATE_UNRELATED_SHARED
                .iter()
                .any(|prefix| path.starts_with(prefix))
            || is_release_workflow(path)
            || is_anneal_path(path)
        {
            continue;
        }
        if is_shared(path) {
            return None;
        }
        match ci_crates.iter().find(|row| path.starts_with(&prefix(row))) {
            Some(row) => {
                direct.insert(field(row, "package").to_owned());
            }
            None if !starts_with_any(path, &unrelated) => return None,
            None => {}
        }
    }
    Some(direct)
}

/// The directly changed crates and every crate that links them, transitively.
fn reverse_closure(
    direct: &BTreeSet<String>,
    deps: &BTreeMap<String, BTreeSet<String>>,
) -> BTreeSet<String> {
    let mut reverse: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for (name, links) in deps {
        for dep in links {
            reverse
                .entry(dep.as_str())
                .or_default()
                .insert(name.as_str());
        }
    }
    let mut selected = direct.clone();
    let mut queue: Vec<String> = direct.iter().cloned().collect();
    while let Some(name) = queue.pop() {
        for dependent in reverse.get(name.as_str()).into_iter().flatten() {
            if selected.insert((*dependent).to_owned()) {
                queue.push((*dependent).to_owned());
            }
        }
    }
    selected
}

/// Whether parity runs, on which engines, and whether that is all of them.
fn parity_scope(
    direct: &BTreeSet<String>,
    selected: &mut BTreeSet<String>,
    linked_engines: &[String],
) -> (bool, Vec<String>, bool) {
    if direct.contains(umbrella_name()) {
        // au-accounting itself changed: rebuild and parity-test every linked engine.
        selected.extend(linked_engines.iter().cloned());
        return (true, linked_engines.to_vec(), true);
    }
    let affected: Vec<String> = linked_engines
        .iter()
        .filter(|name| selected.contains(*name))
        .cloned()
        .collect();
    let all = affected.len() == linked_engines.len();
    (
        !affected.is_empty(),
        affected.clone(),
        !affected.is_empty() && all,
    )
}

/// Each crate's local crates, linked by path or named in candidate-files; None
/// when a path dependency or candidate file escapes the listed crates, so
/// callers fail closed and run every crate.
pub fn crate_dependencies(root: &Path) -> Result<Option<BTreeMap<String, BTreeSet<String>>>, Stop> {
    let listed = crates(root, true)?;
    let mut dirs = Vec::new();
    let mut prefixes = Vec::new();
    for row in &listed {
        let (parent, name) = (field(row, "root"), field(row, "package"));
        dirs.push((name, resolve(&root.join(parent).join(name))));
        prefixes.push((format!("{parent}/{name}/"), name));
    }
    // The manifests found are resolved, so their paths are shown from the
    // resolved root.
    let real_root = resolve(root);
    let mut deps: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (row, (name, own_dir)) in listed.iter().zip(&dirs) {
        let links = deps.entry((*name).to_owned()).or_default();
        for manifest in manifests(own_dir) {
            for target in manifest_path_deps(&manifest, &real_root)? {
                if target.starts_with(own_dir) {
                    continue;
                }
                let Some((owner, _)) = dirs.iter().find(|(_, dir)| target.starts_with(dir)) else {
                    return Ok(None);
                };
                links.insert((*owner).to_owned());
            }
        }
        for candidate in field(row, "candidate-files")
            .split(is_space)
            .filter(|part| !part.is_empty())
        {
            let Some((_, owner)) = prefixes
                .iter()
                .find(|(prefix, _)| candidate.starts_with(prefix.as_str()))
            else {
                return Ok(None);
            };
            if owner != name {
                links.insert((*owner).to_owned());
            }
        }
    }
    Ok(Some(deps))
}

/// Every Cargo.toml under a crate's folder outside `target` folders, sorted.
fn manifests(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut pending = vec![dir.to_path_buf()];
    while let Some(folder) = pending.pop() {
        for entry in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
            let path = entry.path();
            // As pathlib's rglob, a linked folder is not entered.
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) && entry.file_name() != "target" {
                pending.push(path);
            } else if entry.file_name() == "Cargo.toml" && path.is_file() {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

/// The resolved folders a manifest's path dependencies name, in every
/// dependency table, target-specific ones included.
fn manifest_path_deps(manifest: &Path, root: &Path) -> Result<Vec<PathBuf>, Stop> {
    let where_ = manifest
        .strip_prefix(root)
        .unwrap_or(manifest)
        .to_string_lossy()
        .replace('\\', "/");
    let data = read_toml(manifest, &where_)?;
    let mut tables: Vec<Option<&Value>> = DEP_SECTIONS
        .iter()
        .map(|section| data.get(*section))
        .collect();
    for target in data
        .get("target")
        .and_then(Value::as_table)
        .into_iter()
        .flat_map(Table::values)
    {
        tables.extend(
            DEP_SECTIONS
                .iter()
                .map(|section| target.as_table().and_then(|t| t.get(*section))),
        );
    }
    let base = manifest.parent().unwrap_or(root);
    Ok(tables
        .into_iter()
        .flatten()
        .filter_map(Value::as_table)
        .flat_map(Table::values)
        .filter_map(|spec| spec.get("path").and_then(Value::as_str))
        .map(|path| resolve(&base.join(path)))
        .collect())
}

/// pathlib's `resolve()` of an absolute path: symbolic links followed where
/// the path exists, and `..` applied to what does not (`components()` has
/// already dropped each inner `.`).
fn resolve(path: &Path) -> PathBuf {
    let mut found = PathBuf::new();
    for part in path.components() {
        match part {
            Component::ParentDir => {
                found.pop();
            }
            part => {
                found.push(part);
                if let Ok(real) = found.canonicalize() {
                    found = real;
                }
            }
        }
    }
    found
}
