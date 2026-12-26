// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! `ci-tools select-package <package> [--on-main]` decides whether one
//! engine's CI gates run for a set of changed paths, as
//! `.github/ci/select_package.py` did.
//!
//! `ci.yml` calls `ci-package.yml` once per engine, unconditionally, so that
//! every gate keeps a stable check name. The path filter therefore lives here
//! instead of on the workflow trigger: a change under `packages/<name>/` runs
//! that engine, a change to a root policy file or to anything under `.github/`
//! every engine, except non-`lodgment-calendar` top-level `release-*.yml`
//! callers and `.github/workflows/anneal.yml`, and anything else runs none of
//! them.
//!
//! It reads NUL-delimited Git paths from standard input and writes the GitHub
//! Actions output line to standard output:
//!
//! ```text
//! git diff --name-only --no-renames -z "$BASE" "$HEAD" -- | ci-tools select-package wiptally
//! ```
//!
//! Empty input means the caller could not work out what changed, so every gate
//! runs rather than one being skipped by accident.
//!
//! On a push to `main` the caller adds `--on-main`. A package whose version has
//! no `<package>/v<version>` tag yet then runs as well, whatever changed, so its
//! release can be tagged on whichever commit is `main`'s head: the release gate
//! needs this package's push checks on that exact commit. Once every version is
//! tagged this adds nothing.
//!
//! Exit codes: 0 with `run=true` or `run=false`, 1 with one line on stderr, 2
//! with the usage line.

use std::fmt::Display;
use std::io::{Read, Write};
use std::path::Path;
use std::process::Command;
use std::sync::LazyLock;

use regex::Regex;

use crate::crates::{Stop, report};
use crate::release::python::is_space;

const USAGE: &str = "usage: ci-tools select-package <package> [--on-main]";

/// A change to any of these runs every engine, because they govern all of them.
pub const SHARED_PATHS: [&str; 12] = [
    "AGENTS.md",
    "CONTRIBUTING.md",
    "README.md",
    "SECURITY.md",
    "IMPORTS.md",
    ".editorconfig",
    ".gitignore",
    ".gitattributes",
    ".mailmap",
    // The root workspace files: the root uv.lock is what `uv run --locked`
    // validates from inside every component directory, so a change to it
    // changes what every engine resolves.
    "pyproject.toml",
    "uv.lock",
    "justfile",
];
const SHARED_PREFIX: &str = ".github/";
const PACKAGE_ROOT: &str = "packages/";

// A TOML basic ("...") or literal ('...') string after `version =`. `\s` is
// widened to the separators Python's `\s` also matched.
static PROJECT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?m)^\[project\][\s\x1C-\x1F]*$").expect("a valid pattern"));
static PACKAGE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?m)^\[package\][\s\x1C-\x1F]*$").expect("a valid pattern"));
static VERSION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?m)^version[\s\x1C-\x1F]*=[\s\x1C-\x1F]*(?:"([^"'\n]+)"|'([^"'\n]+)')"#)
        .expect("a valid pattern")
});

/// Reads the changed paths from `input` and writes `run=true` or `run=false`.
pub fn run(
    root: &Path,
    args: &[String],
    input: &mut dyn Read,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> u8 {
    let names: Vec<&String> = args.iter().filter(|arg| *arg != "--on-main").collect();
    // A distribution directory name under packages/. Anything else, such as a
    // value starting with "-" or holding "/", could reach git as an option or
    // leave packages/.
    if names.len() != 1 || !package_name(names[0]) {
        let _ = writeln!(err, "{USAGE}");
        return 2;
    }
    let on_main = names.len() < args.len();
    let result = select(root, names[0], on_main, input)
        .and_then(|run| writeln!(out, "run={run}").map_err(failed("stdout")));
    report(result, err)
}

fn select(root: &Path, package: &str, on_main: bool, input: &mut dyn Read) -> Result<bool, Stop> {
    let mut raw = Vec::new();
    input.read_to_end(&mut raw).map_err(failed("stdin"))?;
    let run = should_run(package, &parse_changed_paths(&raw));
    if run || !on_main {
        return Ok(run);
    }
    release_pending(package, &tags(root, package)?, root)
}

/// `[a-z0-9]+(?:-[a-z0-9]+)*`.
pub(crate) fn package_name(name: &str) -> bool {
    name.split('-').all(|part| {
        !part.is_empty()
            && part
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
    })
}

/// The package's release tags. The name is checked first, and "--" ends git's
/// options; no shell runs.
fn tags(root: &Path, package: &str) -> Result<Vec<String>, Stop> {
    let done = Command::new("git")
        .args(["tag", "--list", "--", &format!("{package}/v*")])
        .current_dir(root)
        .output()
        .map_err(failed("git tag"))?;
    if !done.status.success() {
        return Err(Stop::Failed(format!("git tag: {}", done.status)));
    }
    let text = String::from_utf8(done.stdout).map_err(failed("git tag"))?;
    Ok(text
        .split(is_space)
        .filter(|tag| !tag.is_empty())
        .map(str::to_owned)
        .collect())
}

/// A failure the script met with a traceback, as one line.
pub(crate) fn failed<E: Display>(what: &str) -> impl FnOnce(E) -> Stop + '_ {
    move |error| Stop::Failed(format!("{what}: {error}"))
}

/// The release workflow `.github/ci/audit_locks.sh` reads for the pinned
/// `osv-scanner` and `release-policy` tools used by every lock audit.
const AUDIT_LOCKS_WORKFLOW: &str = ".github/workflows/release-lodgment-calendar.yml";

/// True for a top-level `.github/workflows/release-*.yml` caller workflow that
/// no engine crate, `lodgeit-calculator-adapter` or Python package reads.
///
/// `release-lodgment-calendar.yml` is excluded because `.github/ci/audit_locks.sh`
/// reads its `release-python.yml` pin for every `dependency-audit` job.
/// `boundaries.yml` runs `ci-tools` unconditionally and tests every release
/// caller, whilst `aus-accounting-mcp` still runs its Python workflow tests.
#[must_use]
pub fn is_release_workflow(path: &str) -> bool {
    path != AUDIT_LOCKS_WORKFLOW
        && clean(path)
        && path
            .strip_prefix(".github/workflows/release-")
            .and_then(|rest| rest.strip_suffix(".yml"))
            .is_some_and(|stem| !stem.is_empty() && !stem.contains('/'))
}

/// True for the standalone Anneal formal verification workflow and its proof
/// units under `verify/anneal/`, which no shipped crate, Python package or
/// application reads.
///
/// `boundaries.yml` runs `ci-tools` unconditionally and tests workflow rules,
/// whilst `aus-accounting-mcp` still runs its Python workflow tests when
/// `.github/workflows/anneal.yml` changes.
#[must_use]
pub fn is_anneal_path(path: &str) -> bool {
    clean(path) && (path == ".github/workflows/anneal.yml" || path.starts_with("verify/anneal/"))
}

/// True when `path` governs every engine rather than one of them.
pub fn is_shared(path: &str) -> bool {
    SHARED_PATHS.contains(&path) || path.starts_with(SHARED_PREFIX)
}

/// A path with no empty, `.` or `..` part.
pub(crate) fn clean(path: &str) -> bool {
    path.split('/').all(|part| !matches!(part, "" | "." | ".."))
}

/// Parses Git `-z` output without stripping filenames; uncertainty (no
/// terminating NUL, a name that is not UTF-8, or an unclean path) gives no
/// paths, which runs everything.
pub fn parse_changed_paths(raw: &[u8]) -> Vec<String> {
    let Some(text) = raw
        .strip_suffix(b"\0")
        .and_then(|body| std::str::from_utf8(body).ok())
    else {
        return Vec::new();
    };
    let paths: Vec<String> = text.split('\0').map(str::to_owned).collect();
    if paths.iter().all(|path| clean(path)) {
        paths
    } else {
        Vec::new()
    }
}

/// True when `package` must run its gates for this set of changed paths.
pub fn should_run(package: &str, changed_paths: &[String]) -> bool {
    let prefix = format!("{PACKAGE_ROOT}{package}/");
    changed_paths.is_empty()
        || changed_paths.iter().any(|path| {
            !clean(path)
                || (is_shared(path) && !is_release_workflow(path) && !is_anneal_path(path))
                || path.starts_with(&prefix)
        })
}

/// The static `version` in the package's `[project]` table, or its
/// `[package]` table for a crate with no pyproject.toml. A staged native
/// candidate can coexist with an unreleased Python engine whilst its existing
/// MCP consumer still imports it; release routing stays with Python until that
/// interface is retired explicitly.
pub fn project_version(package: &str, root: &Path) -> Result<String, Stop> {
    let directory = root.join(PACKAGE_ROOT).join(package);
    let cargo =
        !directory.join("pyproject.toml").is_file() && directory.join("Cargo.toml").is_file();
    let (header, file) = if cargo {
        (&*PACKAGE, "Cargo.toml")
    } else {
        (&*PROJECT, "pyproject.toml")
    };
    let path = format!("{PACKAGE_ROOT}{package}/{file}");
    let text = std::fs::read_to_string(directory.join(file)).map_err(failed(&path))?;
    // Python read the file with universal newlines.
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    header
        .find(&text)
        .and_then(|found| {
            let start = found.end();
            let end = text[start..]
                .find("\n[")
                .map_or(text.len(), |at| start + at + 1);
            VERSION.captures(&text[start..end])
        })
        .and_then(|version| version.get(1).or_else(|| version.get(2)))
        .map(|version| version.as_str().to_owned())
        .ok_or_else(|| Stop::Failed(format!("{package}: no static package version")))
}

/// True when this commit's version of `package` has no release tag yet.
pub fn release_pending(package: &str, tags: &[String], root: &Path) -> Result<bool, Stop> {
    let tag = format!("{package}/v{}", project_version(package, root)?);
    Ok(!tags.contains(&tag))
}
