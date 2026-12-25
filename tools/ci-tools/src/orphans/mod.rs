// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! `ci-tools orphan-tests` fails when a test file or crate exists that no
//! workflow step runs, as `.github/ci/check_orphan_tests.py` did.
//!
//! The targets are the tracked crates (each directory with a Cargo.toml), Python
//! test files (test_*.py, *_test.py) and JavaScript test files (*.test.js, .mjs,
//! .cjs). A target is credited when a step of a workflow directly in
//! .github/workflows runs it. The check guarantees that a credited target runs in
//! any CI run in which the crediting job runs and passes. A failing step turns CI
//! red, which puts it outside that scope only when continue-on-error is absent,
//! so continue-on-error stops the check.
//!
//! The check reads the workflows in the small grammar below, which is what main's
//! workflows use. Every step that names a test runner (cargo test, llvm-cov or
//! fuzz, pytest, unittest, npm test or run, node --test) must fit it, with its
//! job and any caller of its workflow, whether or not its conditions can hold;
//! anything outside it stops the check, naming the file, job and step. Other
//! steps are ignored. The YAML reader takes block YAML and one-line quoted
//! scalars. It reads block scalars (| or >, with - or +) and '' between single
//! quotes as YAML 1.2 does, and stops on a double-quoted scalar with a
//! backslash, whose escapes it does not decode.
//!
//! Steps. The shell is bash: shell: bash, or unset on a Linux or macOS runner,
//! where GitHub runs bash -e. Unset on another runner it is PowerShell, where
//! GitHub fails a step on a terminating PowerShell error or a failing last native
//! command, but not on an earlier native command, so there the script is one
//! line. The step has no continue-on-error. The env of the step, its job and its
//! workflow sets only the variables in [`ENVIRONMENT`], which main's test steps
//! have. With each backslash-newline deleted, each line is blank, a comment,
//! ci-rust.yml's capture of its coverage floor (name="$(jq ...)") or one of the
//! commands below. A word is letters, digits and _+=:./-, or a double-quoted word
//! with $NAME in it; a path or name does not start with -. Each command runs:
//!
//! - cargo [+TOOLCHAIN] test with --locked, --release, --features F and
//!   --manifest-path P: that crate, or P's. With --test T -- --ignored
//!   --nocapture or --doc it runs part of the crate: nothing.
//! - cargo [+TOOLCHAIN] nextest run with --locked, --all-targets, --no-fail-fast,
//!   --features F and --manifest-path P: that crate, or P's.
//! - cargo [+TOOLCHAIN] llvm-cov [nextest] with --locked, --all-targets,
//!   --no-fail-fast and --fail-under-lines N: that crate.
//! - cargo [+TOOLCHAIN] fuzz run [--target T] TARGET [CORPUS] [-- -flag=N ...]:
//!   the crate in fuzz/.
//! - uv run [--locked] [--extra or --group G] pytest OPTIONS: the files under the
//!   testpaths of the pytest table in that directory's pyproject.toml whose names
//!   its python_files match, outside the directories pytest skips: those its
//!   default norecursedirs names (regardless of case), __pycache__ and virtual
//!   environments. No pytest.toml, .pytest.toml, pytest.ini or .pytest.ini is
//!   beside it, and the table sets only addopts, python_files, pythonpath and
//!   testpaths. Its options, addopts and PYTEST_ADDOPTS (literal, or
//!   ${{ TERMS && 'OPTIONS' || '' }} as ci.yml has it) are -q, --cov[=M],
//!   --cov-branch, --cov-report=R, --numprocesses=N and --dist=D; it takes no paths.
//! - python -m unittest [-v] FILE.py ...: those files.
//! - npm test or npm run NAME: that package.json script, which is one command
//!   in this list, as npm's shell carries on after a failing command; the
//!   package has no preNAME or postNAME script.
//! - node --test [--test-concurrency=N] [coverage options] FILE.test.js ...: those files.
//! - cargo build, clippy or fmt, cargo llvm-cov report (which reads the last run),
//!   rustup target add or node SCRIPT.mjs: nothing.
//!
//! Conditions. A job's or step's if: is a && of terms: NAME == 'value' or
//! NAME != 'value', or a parenthesised || of those, on a string input of a
//! reusable workflow, a step's runner.os (from runs-on ubuntu-latest,
//! windows-latest or macos-latest) or needs.JOB.result (success, as a job runs
//! only when the jobs it needs succeed); or needs.JOB.outputs.NAME == 'value' for
//! an output JOB declares. A job's or caller's output test fixes that value in
//! any run in which that job runs; a step's may test only a value fixed so, as
//! its job runs and passes whatever the output. JOB must be in the job's needs:.
//! Comparisons ignore case but not spaces, as GitHub's do. A job can run only if
//! its condition can hold and each job it needs can run in the same call; none of
//! them has continue-on-error.
//!
//! Matrices. Plain axes, include rows alone or the matrices ci.yml computes with
//! `ci-tools app-ci select crates` and `app-ci mcp-python-matrix`; runs-on and a caller's with:
//! values may name a row's values. An os axis may also be [`CHECK_OS`] or [`PARITY_OS`], read as
//! all 3 systems: a pull request runs fewer, so a test only macOS runs is credited by main's run.
//!
//! A reusable workflow's steps run for each call of it (a job of a workflow that
//! is not reusable itself, whose uses: names it and which can run), once for each
//! row of the caller's matrix, with its with: values. One that nothing calls is
//! read without inputs, so a step that needs one stops the check. The check does
//! not follow scripts, what earlier steps write (such as $GITHUB_ENV and
//! $GITHUB_PATH), configuration files (such as .cargo/config.toml and
//! conftest.py), cargo workspace members, ignored Rust tests or the tests inside
//! a file.
//!
//! Deliberate exceptions go in .github/ci/orphan_tests_allowed.txt, one
//! '<path> <reason>' per line. The check fails on an entry without a reason. It
//! also fails on an entry naming no target or one a step now runs.
//!
//! Exit codes: 0 when every target runs, 1 otherwise.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::Write;
use std::path::Path;
use std::sync::LazyLock;

use regex::{Captures, Regex};
use toml::Value;

use crate::crates::{self, Row};
use crate::release::python::{is_space, splitlines, strip};

mod check;
mod context;
mod grammar;
mod python;
mod runs;
mod yaml;

use context::*;
use grammar::*;
use python::*;
pub use yaml::load_yaml;
use yaml::*;

pub(crate) use python::fnmatch;

/// The allow list, from the repository root.
pub const ALLOWED: &str = ".github/ci/orphan_tests_allowed.txt";
const ALLOWED_NAME: &str = "orphan_tests_allowed.txt";
const WORKFLOWS: &str = ".github/workflows";
const TEST_FILES: [&str; 5] = [
    "test_*.py",
    "*_test.py",
    "*.test.js",
    "*.test.mjs",
    "*.test.cjs",
];
const PYTEST_FILES: [&str; 2] = ["test_*.py", "*_test.py"];
/// The pytest settings main uses; the others can change what pytest collects.
const PYTEST_SETTINGS: [&str; 4] = ["addopts", "python_files", "pythonpath", "testpaths"];
/// The directories pytest does not collect from: its default norecursedirs, and __pycache__.
const PYTEST_SKIPPED: [&str; 10] = [
    "*.egg",
    ".*",
    "_darcs",
    "build",
    "CVS",
    "dist",
    "node_modules",
    "venv",
    "{arch}",
    "__pycache__",
];
/// Config files that pytest reads before pyproject.toml.
const PYTEST_FIRST: [&str; 4] = ["pytest.toml", ".pytest.toml", "pytest.ini", ".pytest.ini"];
const CRATE_MATRIX: &str = "${{ fromJSON(needs.crates.outputs.ci-matrix) }}";
const PYTHON_MATRIX: &str = "${{ fromJSON(needs.changes.outputs.python-matrix) }}";
/// ci-rust.yml's systems: a pull request leaves macOS to main.
pub const CHECK_OS: &str = r#"${{ fromJSON(github.event_name == 'pull_request' && '["ubuntu-latest", "windows-latest"]' || '["ubuntu-latest", "windows-latest", "macos-latest"]') }}"#;
/// The parity job's systems: a pull request leaves Windows and macOS to main.
pub const PARITY_OS: &str = r#"${{ fromJSON(github.event_name == 'pull_request' && '["ubuntu-latest"]' || '["ubuntu-latest", "windows-latest", "macos-latest"]') }}"#;
/// runner.os on the GitHub-hosted images main's workflows use.
const HOSTED: [(&str, &str); 3] = [
    ("ubuntu-latest", "Linux"),
    ("windows-latest", "Windows"),
    ("macos-latest", "macOS"),
];
/// The environment main's test steps have; another variable could change what a runner runs.
pub const ENVIRONMENT: [&str; 19] = [
    "ACTIONLINT_SHA256",
    "ACTIONLINT_VERSION",
    "AU_ACCOUNTING_PARITY_BIN",
    "AU_ACCOUNTING_PARITY_CAP",
    "AU_ACCOUNTING_PARITY_ENGINES",
    "BINARY",
    "CALCULATORS_CLI",
    "CARGO_BUILD_JOBS",
    "CARGO_PROFILE_RELEASE_CODEGEN_UNITS",
    "CARGO_PROFILE_RELEASE_LTO",
    "CRATE",
    "ENGINE",
    "PYTEST_ADDOPTS",
    "REQUIRE_STRACE",
    "SHELLCHECK_SHA256",
    "SHELLCHECK_VERSION",
    "UV_PYTHON",
    "UV_VERSION",
    "WRANGLER_SEND_METRICS",
];
const BLOCK_SCALARS: [&str; 6] = ["|", "|-", "|+", ">", ">-", ">+"];
/// How deep job needs and npm scripts may nest before the check calls it a loop.
const DEPTH: usize = 100;

/// Why the check stopped: input outside the grammar, or the listing's own stop.
#[derive(Debug, PartialEq)]
pub enum Stop {
    Unreadable(String),
    Other(crates::Stop),
}

impl From<crates::Stop> for Stop {
    fn from(stop: crates::Stop) -> Self {
        Stop::Other(stop)
    }
}

fn failed(why: String) -> Stop {
    Stop::Other(crates::Stop::Failed(why))
}

/// A YAML value as the reader gives it: a string, a list or a mapping in order.
#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    Str(String),
    List(Vec<Node>),
    Map(Vec<(String, Node)>),
}

type Map = Vec<(String, Node)>;
type Names = HashMap<String, String>;
type Inputs = BTreeMap<String, String>;
/// The needs outputs a run requires, by workflow and name.
type Needs = HashMap<(String, String), String>;

/// Checks the checkout at `root`; returns the exit code.
pub fn run(root: &Path, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let result = (|| {
        let listing = std::process::Command::new("git")
            .args(["ls-files", "-z"])
            .current_dir(root)
            .output()
            .map_err(|e| failed(format!("git ls-files: {e}")))?;
        if !listing.status.success() {
            return Err(failed(format!("git ls-files: {}", listing.status)));
        }
        let listing = String::from_utf8(listing.stdout)
            .map_err(|_| failed("git ls-files: a path is not UTF-8".into()))?;
        let files: Vec<String> = listing
            .split('\0')
            .filter(|path| !path.is_empty())
            .map(String::from)
            .collect();
        let allowed = load_allowed(&root.join(ALLOWED))?;
        problems(root, &files, &allowed)
    })();
    let result = match result {
        Ok(found) if found.is_empty() => {
            writeln!(out, "Every test file and crate runs in a workflow step.")
                .map_err(|e| crates::Stop::Failed(format!("stdout: {e}")))
        }
        Ok(found) => Err(crates::Stop::Exit(format!(
            "{}\nRun each in a workflow step, or list it in {ALLOWED} with a reason.",
            found.join("\n")
        ))),
        Err(Stop::Unreadable(why)) => Err(crates::Stop::Exit(format!(
            "{why}; the orphan test check needs updating"
        ))),
        Err(Stop::Other(stop)) => Err(stop),
    };
    crates::report(result, err)
}

/// The allow list's entries and their reasons.
pub fn load_allowed(path: &Path) -> Result<BTreeMap<String, String>, Stop> {
    let mut allowed = BTreeMap::new();
    for line in splitlines(&read_text(path, ALLOWED)?) {
        let line = strip(line);
        if !line.is_empty() && !line.starts_with('#') {
            let (entry, reason) = line.split_once(' ').unwrap_or((line, ""));
            allowed.insert(entry.to_owned(), strip(reason).to_owned());
        }
    }
    Ok(allowed)
}

/// Name each orphan and each allow-list entry that no longer applies.
pub fn problems(
    root: &Path,
    files: &[String],
    allowed: &BTreeMap<String, String>,
) -> Result<Vec<String>, Stop> {
    let wanted = targets(files);
    let check = Check {
        root,
        files,
        flows: workflows(root)?,
    };
    let mut run = BTreeSet::new();
    check.test_steps(&mut |where_, directory, found, addopts, can_run| {
        // Every step is read, so a condition cannot hide one outside the grammar.
        let ran = check.runs(where_, directory, found, addopts, 0)?;
        if can_run {
            run.extend(ran);
        }
        Ok(())
    })?;
    let mut found: Vec<String> = wanted
        .iter()
        .filter(|path| !run.contains(*path) && !allowed.contains_key(*path))
        .map(|path| {
            let kind = if files.contains(path) {
                "test file"
            } else {
                "crate"
            };
            format!("{path}: no workflow step runs this {kind}")
        })
        .collect();
    for (path, reason) in allowed {
        if reason.is_empty() {
            found.push(format!("{ALLOWED_NAME}: give {path} a reason"));
        } else if !wanted.contains(path) {
            found.push(format!(
                "{ALLOWED_NAME}: {path} is not a test file or crate"
            ));
        } else if run.contains(path) {
            found.push(format!(
                "{ALLOWED_NAME}: a workflow step runs {path} now; remove its entry"
            ));
        }
    }
    Ok(found)
}

fn targets(files: &[String]) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    for path in files {
        let name = basename(path);
        if name == "Cargo.toml" {
            let directory = dirname(path);
            found.insert(if directory.is_empty() {
                ".".into()
            } else {
                directory
            });
        } else if TEST_FILES.iter().any(|pattern| fnmatch(name, pattern)) {
            found.insert(path.clone());
        }
    }
    found
}

/// A file's text as Python's read_text gave it: UTF-8, with universal newlines.
fn read_text(path: &Path, label: &str) -> Result<String, Stop> {
    let text = std::fs::read_to_string(path).map_err(|e| failed(format!("{label}: {e}")))?;
    Ok(text.replace("\r\n", "\n").replace('\r', "\n"))
}

fn workflows(root: &Path) -> Result<Vec<Flow>, Stop> {
    let directory = root.join(WORKFLOWS);
    let mut paths: Vec<_> = std::fs::read_dir(&directory)
        .map_err(|e| failed(format!("{WORKFLOWS}: {e}")))?
        .flatten()
        .map(|entry| entry.path())
        .collect();
    paths.sort();
    let mut found = Vec::new();
    for path in paths {
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let yaml = path
            .extension()
            .is_some_and(|suffix| suffix == "yml" || suffix == "yaml");
        if !path.is_file() || !yaml {
            continue;
        }
        let label = format!("{WORKFLOWS}/{name}");
        let flow = load_yaml(&read_text(&path, &label)?)
            .map_err(|why| Stop::Unreadable(format!("{label}: {why}")))?;
        let Some(Node::Map(jobs)) = at(Some(&flow), &["jobs"]).cloned() else {
            return Err(Stop::Unreadable(format!("{label}: no jobs mapping")));
        };
        found.push(Flow {
            name,
            node: flow,
            jobs,
        });
    }
    Ok(found)
}

/// One test step, as test_steps reads it before its calls and rows.
struct Step<'a> {
    here: String,
    step: &'a Node,
    found: Vec<Command>,
    directory: String,
    addopts: String,
    several: bool,
}

type Each<'b> = dyn FnMut(&str, &str, &[Command], &str, bool) -> Result<(), Stop> + 'b;

struct Check<'a> {
    root: &'a Path,
    files: &'a [String],
    flows: Vec<Flow>,
}

/// A workflow: its file name, its YAML and its jobs.
struct Flow {
    name: String,
    node: Node,
    jobs: Map,
}
