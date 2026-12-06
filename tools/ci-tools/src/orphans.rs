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
//!   --nocapture it runs part of the crate: nothing.
//! - cargo [+TOOLCHAIN] llvm-cov with --locked and --fail-under-lines N: that
//!   crate.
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
//!   --cov-branch and --cov-report=R; it takes no paths.
//! - python -m unittest [-v] FILE.py ...: those files.
//! - npm test or npm run NAME: that package.json script, which is one command
//!   in this list, as npm's shell carries on after a failing command; the
//!   package has no preNAME or postNAME script.
//! - node --test [--test-concurrency=N] FILE.test.js ...: those files.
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
//! `ci-tools rust-crates`' listing and app_ci.py; runs-on and a caller's with:
//! values may name a row's values.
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
/// The scheduled run's rows of the MCP application's test matrix, as app_ci.py's
/// mcp_python_matrix("schedule", "") gives them.
const PYTHON_ROWS: [(&str, &str); 4] = [
    ("ubuntu-latest", "3.14"),
    ("ubuntu-latest", "3.15"),
    ("windows-latest", "3.14"),
    ("macos-latest", "3.14"),
];
/// runner.os on the GitHub-hosted images main's workflows use.
const HOSTED: [(&str, &str); 3] = [
    ("ubuntu-latest", "Linux"),
    ("windows-latest", "Windows"),
    ("macos-latest", "macOS"),
];
/// The environment main's test steps have; another variable could change what a runner runs.
pub const ENVIRONMENT: [&str; 17] = [
    "ACTIONLINT_SHA256",
    "ACTIONLINT_VERSION",
    "AU_ACCOUNTING_PARITY_BIN",
    "AU_ACCOUNTING_PARITY_CAP",
    "AU_ACCOUNTING_PARITY_ENGINES",
    "BINARY",
    "CALCULATORS_CLI",
    "CARGO_BUILD_JOBS",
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

// Python's \s also takes the separators U+001C to U+001F.
const PLAIN: &str = r"[\w+=:./-]+";
const VARIABLE: &str = r#""(?:[\w+=:./-]|\$[A-Za-z_]\w*)+""#;
const CARGO: &str = r"cargo(?: \+[\w.-]+)?";
/// A path or name, which an option cannot pass for.
const NAME: &str = r"[\w.][\w./-]*";

fn whole(pattern: &str) -> Regex {
    Regex::new(&format!(r"\A(?:{pattern})\z")).expect("a valid pattern")
}

static EXPRESSION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\$\{\{[\s\x1C-\x1F]*(inputs|matrix)\.([\w-]+)[\s\x1C-\x1F]*\}\}")
        .expect("a valid pattern")
});
static WORDS: LazyLock<Regex> = LazyLock::new(|| whole(r"[\w.-]+"));
/// The step grammar. TESTS finds the steps that name a test runner.
static TESTS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"\bcargo[\s\x1C-\x1F]+(?:\+[^\s\x1C-\x1F]+[\s\x1C-\x1F]+)?(?:test|llvm-cov|fuzz)\b",
        r"|\bpytest\b|\bunittest\b|\bnpm[\s\x1C-\x1F]+(?:test|run)\b|\bnode\b.*--test\b",
    ))
    .expect("a valid pattern")
});
static CAPTURE: LazyLock<Regex> = LazyLock::new(|| {
    whole(&format!(
        r#"[a-z_]+="\$\(jq(?: {PLAIN}| {VARIABLE}| '[^']*')*\)""#
    ))
});
static OTHER: LazyLock<Regex> = LazyLock::new(|| {
    whole(&format!(
        r"(?:cargo (?:build|clippy|fmt|llvm-cov report)|rustup target add|node {PLAIN}\.mjs)(?: {PLAIN}| {VARIABLE})*"
    ))
});
static CARGO_TEST: LazyLock<Regex> = LazyLock::new(|| {
    whole(&format!(
        r"{CARGO} test(?: --locked| --release| --features {NAME}| --manifest-path (?P<manifest>{NAME}))*(?P<part> --test {NAME} -- --ignored --nocapture)?"
    ))
});
static LLVM_COV: LazyLock<Regex> = LazyLock::new(|| {
    whole(&format!(
        r#"{CARGO} llvm-cov(?: --locked| --fail-under-lines (?:\d+|"\$[a-z_]+"))*"#
    ))
});
static FUZZ: LazyLock<Regex> = LazyLock::new(|| {
    whole(&format!(
        r"{CARGO} fuzz run(?: --target {NAME})? {NAME}(?: {NAME})?(?: --(?: -\w+=\d+)+)?"
    ))
});
static PYTEST: LazyLock<Regex> = LazyLock::new(|| {
    whole(&format!(
        r"uv run(?: --locked| --extra {NAME}| --group {NAME})* pytest(?P<arguments>(?: {PLAIN})*)"
    ))
});
static PYTEST_OPTION: LazyLock<Regex> =
    LazyLock::new(|| whole(r"-q|--cov(?:=[\w.-]+)?|--cov-branch|--cov-report=[\w.:-]+"));
/// A comparison is true or false, so this yields the options or nothing.
static ADDOPTS: LazyLock<Regex> =
    LazyLock::new(|| whole(r"\$\{\{ (?:[\w.-]+ == '[^']*' && )+'(?P<options>[^']*)' \|\| '' \}\}"));
static UNITTEST: LazyLock<Regex> = LazyLock::new(|| {
    whole(&format!(
        r"python -m unittest(?: -v)?(?P<files>(?: {NAME}\.py)+)"
    ))
});
static NODE: LazyLock<Regex> = LazyLock::new(|| {
    whole(&format!(
        r"node --test(?: --test-concurrency=\d+)?(?P<files>(?: {NAME}\.test\.[cm]?js)+)"
    ))
});
static NPM: LazyLock<Regex> = LazyLock::new(|| whole(r"npm (?:test|run (?P<script>[\w:-]+))"));
/// The condition grammar.
static BOUND: LazyLock<Regex> = LazyLock::new(|| {
    whole(
        r"(?P<name>inputs\.[\w-]+|runner\.os|needs\.[\w-]+\.result) (?P<op>==|!=) '(?P<value>[^']*)'",
    )
});
static OUTPUT: LazyLock<Regex> = LazyLock::new(|| {
    whole(r"(?P<name>needs\.(?P<job>[\w-]+)\.outputs\.[\w-]+) == '(?P<value>[^']*)'")
});
static CHOICE: LazyLock<Regex> = LazyLock::new(|| whole(r"\( ?(.*?) ?\)"));
/// A quoted literal, whose spaces count, or whitespace outside one.
static LITERAL_OR_SPACE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"('[^']*')|[\s\x1C-\x1F]+").expect("a valid pattern"));
static KEY: LazyLock<Regex> = LazyLock::new(|| {
    whole(r#"(?P<key>[\w-][\w.-]*|"[^"]*"|'[^']*'):(?:[ \t]+(?P<rest>[^ \t].*)?)?"#)
});
static QUOTED: LazyLock<Regex> =
    LazyLock::new(|| whole(r#"("(?:[^"\\]|\\.)*"|'(?:[^']|'')*')[ \t]*(?:#.*)?"#));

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

fn unreadable(why: String) -> Stop {
    Stop::Unreadable(why)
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
            .map_err(|why| unreadable(format!("{label}: {why}")))?;
        let Some(Node::Map(jobs)) = at(Some(&flow), &["jobs"]).cloned() else {
            return Err(unreadable(format!("{label}: no jobs mapping")));
        };
        found.push(Flow {
            name,
            node: flow,
            jobs,
        });
    }
    Ok(found)
}

/// Parse the block YAML workflows use into mappings, lists and strings, or say
/// which line is outside the grammar.
pub fn load_yaml(text: &str) -> Result<Node, String> {
    // YAML and bash treat only space, tab, LF and CR as whitespace; Python's str
    // methods, which the check was written with, also treat others as whitespace.
    if let Some((index, odd)) = text
        .char_indices()
        .find(|(_, c)| is_space(*c) && !matches!(c, ' ' | '\t' | '\n' | '\r'))
    {
        let line = text[..index].matches('\n').count() + 1;
        return Err(format!(
            "line {line}: {} is whitespace other than space and tab",
            repr(&odd.to_string())
        ));
    }
    let mut reader = Reader {
        lines: splitlines(text).into_iter().map(String::from).collect(),
        pos: 0,
        terminated: text.ends_with(['\n', '\r']),
    };
    match reader.peek() {
        Some((indent, _)) => reader.mapping(indent).map(Node::Map),
        None => Ok(Node::Map(Vec::new())),
    }
}

struct Reader {
    lines: Vec<String>,
    pos: usize,
    terminated: bool,
}

fn is_item(body: &str) -> bool {
    body == "-" || body.starts_with("- ")
}

fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

fn blank(line: &str) -> bool {
    strip(line).is_empty()
}

impl Reader {
    fn fail(&self, why: &str) -> String {
        format!("line {}: {why}", self.pos + 1)
    }

    /// The next line with content: its indentation and the rest.
    fn peek(&mut self) -> Option<(usize, String)> {
        while let Some(line) = self.lines.get(self.pos) {
            let body = line.trim_start_matches(' ');
            if !body.is_empty() && !body.starts_with('#') {
                return Some((line.len() - body.len(), body.to_owned()));
            }
            self.pos += 1;
        }
        None
    }

    /// A one-line scalar as YAML 1.2 reads it: between single quotes, '' is ';
    /// between double quotes, a backslash starts an escape, which this reader
    /// does not decode.
    fn unquote(&self, scalar: &str) -> Result<String, String> {
        if let Some(inner) = scalar.strip_prefix('\'') {
            return Ok(inner[..inner.len() - 1].replace("''", "'"));
        }
        if let Some(inner) = scalar.strip_prefix('"') {
            if scalar.contains('\\') {
                return Err(self.fail("an escape in a double-quoted scalar"));
            }
            return Ok(inner[..inner.len() - 1].to_owned());
        }
        Ok(scalar.to_owned())
    }

    fn mapping(&mut self, indent: usize) -> Result<Map, String> {
        let mut found = Map::new();
        let head = loop {
            let head = self.peek();
            let Some((at, body)) = &head else { break head };
            if *at != indent || is_item(body) {
                break head;
            }
            let found_key = KEY.captures(body).ok_or_else(|| self.fail("not a key"))?;
            let key = self.unquote(&found_key["key"])?;
            let rest = found_key
                .name("rest")
                .map_or("", |rest| rest.as_str())
                .to_owned();
            self.pos += 1;
            let value = self.value(indent, &rest)?;
            insert(&mut found, key, value);
        };
        if head.is_some_and(|(at, _)| at > indent) {
            return Err(self.fail("unexpected indentation"));
        }
        Ok(found)
    }

    fn sequence(&mut self, indent: usize) -> Result<Vec<Node>, String> {
        let mut found = Vec::new();
        let head = loop {
            let head = self.peek();
            let Some((at, body)) = &head else { break head };
            if *at != indent || !is_item(body) {
                break head;
            }
            let rest = body[1..].trim_start_matches(' ').to_owned();
            if KEY.is_match(&rest) {
                // "- key: value" starts a mapping at the key's column.
                let column = self.lines[self.pos].len() - rest.len();
                self.lines[self.pos] = format!("{}{rest}", " ".repeat(column));
                found.push(Node::Map(self.mapping(column)?));
            } else {
                self.pos += 1;
                found.push(self.value(indent, &rest)?);
            }
        };
        if head.is_some_and(|(at, _)| at > indent) {
            return Err(self.fail("unexpected indentation"));
        }
        Ok(found)
    }

    fn value(&mut self, indent: usize, rest: &str) -> Result<Node, String> {
        if rest.starts_with(['\'', '"']) {
            let quoted = QUOTED
                .captures(rest)
                .ok_or_else(|| self.fail("a quoted scalar over several lines"))?;
            return self.unquote(&quoted[1]).map(Node::Str);
        }
        let comment = [rest.find(" #"), rest.find("\t#")]
            .into_iter()
            .flatten()
            .min();
        let text = rest[..comment.unwrap_or(rest.len())].trim_end_matches(is_space);
        if text.starts_with(['&', '*', '!', '?', '%', '@', '`']) {
            return Err(self.fail("an anchor, alias, tag or reserved indicator"));
        }
        if text.starts_with(['|', '>']) {
            if !BLOCK_SCALARS.contains(&text) {
                return Err(self.fail("a block scalar indicator"));
            }
            let start = self.pos;
            while self
                .lines
                .get(self.pos)
                .is_some_and(|line| blank(line) || indent_of(line) > indent)
            {
                self.pos += 1;
            }
            let body = &self.lines[start..self.pos];
            // Without a line with content, every line is empty.
            let margin = body.iter().find(|line| !blank(line)).map_or_else(
                || body.iter().map(String::len).max().unwrap_or(0),
                |line| indent_of(line),
            );
            let broken = self.pos < self.lines.len() || self.terminated;
            let body: Vec<String> = body
                .iter()
                .map(|line| line.chars().skip(margin).collect())
                .collect();
            return Ok(Node::Str(block_scalar(&body, text, broken)));
        }
        if !text.is_empty() {
            return Ok(Node::Str(text.to_owned()));
        }
        match self.peek() {
            Some((at, body)) if at > indent || (at == indent && is_item(&body)) => {
                if is_item(&body) {
                    self.sequence(at).map(Node::List)
                } else {
                    self.mapping(at).map(Node::Map)
                }
            }
            _ => Ok(Node::Str(String::new())),
        }
    }
}

/// Python's `"" in " \t"` is true, so an empty line counts as starting blank.
fn starts_blank(line: &str) -> bool {
    line.is_empty() || line.starts_with([' ', '\t'])
}

/// A block scalar's value as YAML 1.2 gives it, from its lines without their
/// indentation; broken says whether the last line ends in a line break, as the
/// end of a file may not. Folded (>), the break between 2 lines that start with
/// no space is a space, or dropped when empty lines between them stay as
/// breaks; every other break stays, as in a literal (|) scalar. Then - drops
/// the breaks after the last line with content, + keeps them all and no sign
/// keeps its own, if any.
fn block_scalar(body: &[String], indicator: &str, broken: bool) -> String {
    let mut end = body.len();
    while end > 0 && body[end - 1].is_empty() {
        end -= 1;
    }
    let (mut value, mut previous, mut empty) = (String::new(), None::<&str>, 0);
    for line in &body[..end] {
        if line.is_empty() {
            empty += 1;
            continue;
        }
        match previous {
            None => value.push_str(&"\n".repeat(empty)),
            Some(before)
                if indicator.starts_with('>') && !starts_blank(before) && !starts_blank(line) =>
            {
                value.push_str(&if empty > 0 {
                    "\n".repeat(empty)
                } else {
                    " ".into()
                });
            }
            Some(_) => value.push_str(&"\n".repeat(empty + 1)),
        }
        value.push_str(line);
        (previous, empty) = (Some(line.as_str()), 0);
    }
    // The breaks after the last line with content: its own and each empty line's.
    let breaks =
        (body.len() - end + usize::from(previous.is_some())).saturating_sub(usize::from(!broken));
    match &indicator[1..] {
        "+" => value + &"\n".repeat(breaks),
        "" if previous.is_some() && breaks > 0 => value + "\n",
        _ => value,
    }
}

fn insert(map: &mut Map, key: String, value: Node) {
    match map.iter_mut().find(|(name, _)| *name == key) {
        Some(entry) => entry.1 = value,
        None => map.push((key, value)),
    }
}

fn at<'a>(node: Option<&'a Node>, keys: &[&str]) -> Option<&'a Node> {
    keys.iter().try_fold(node?, |node, key| match node {
        Node::Map(map) => map
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value),
        _ => None,
    })
}

fn truthy(node: Option<&Node>) -> bool {
    match node {
        None => false,
        Some(Node::Str(text)) => !text.is_empty(),
        Some(Node::List(items)) => !items.is_empty(),
        Some(Node::Map(map)) => !map.is_empty(),
    }
}

/// Python's str() of a value.
fn py_str(node: &Node) -> String {
    match node {
        Node::Str(text) => text.clone(),
        other => repr_node(other),
    }
}

/// Python's repr() of a value.
fn repr_node(node: &Node) -> String {
    match node {
        Node::Str(text) => repr(text),
        Node::List(items) => format!(
            "[{}]",
            items.iter().map(repr_node).collect::<Vec<_>>().join(", ")
        ),
        Node::Map(map) => format!(
            "{{{}}}",
            map.iter()
                .map(|(key, value)| format!("{}: {}", repr(key), repr_node(value)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

fn substitute(text: &str, inputs: &Inputs, matrix: &[(String, String)]) -> String {
    EXPRESSION
        .replace_all(text, |found: &Captures| {
            let value = if &found[1] == "inputs" {
                inputs.get(&found[2])
            } else {
                matrix
                    .iter()
                    .find(|(key, _)| *key == found[2])
                    .map(|(_, value)| value)
            };
            value.map_or_else(|| found[0].to_owned(), Clone::clone)
        })
        .into_owned()
}

/// A sequence of plain values, in block or [a, b] form; None for anything else.
fn items(value: Option<&Node>) -> Option<Vec<String>> {
    match value? {
        Node::Str(text) if text.starts_with('[') && text.ends_with(']') && text.len() > 1 => {
            text[1..text.len() - 1].split(',').map(flow_item).collect()
        }
        Node::List(items) if !items.is_empty() => items
            .iter()
            .map(|item| match item {
                Node::Str(text) => Some(text.clone()),
                _ => None,
            })
            .collect(),
        _ => None,
    }
}

/// An item of a [a, b] list: a name, bare or between matching quotes.
fn flow_item(item: &str) -> Option<String> {
    let item = strip(item);
    let inner = match item.chars().next() {
        Some(quote @ ('"' | '\'')) if item.len() > 1 && item.ends_with(quote) => {
            &item[1..item.len() - 1]
        }
        _ => item,
    };
    WORDS.is_match(inner).then(|| inner.to_owned())
}

fn reusable(flow: &Node) -> bool {
    match at(Some(flow), &["on"]) {
        Some(Node::Str(text)) => text.contains("workflow_call"),
        Some(Node::List(items)) => items.contains(&Node::Str("workflow_call".into())),
        Some(Node::Map(map)) => map.iter().any(|(key, _)| key == "workflow_call"),
        None => false,
    }
}

fn needed(job: &Node, where_: &str) -> Result<Vec<String>, Stop> {
    match at(Some(job), &["needs"]) {
        None => Ok(Vec::new()),
        Some(Node::Str(need)) if !need.starts_with('[') => Ok(vec![need.clone()]),
        Some(needs) => items(Some(needs)).ok_or_else(|| {
            unreadable(format!(
                "{where_}: needs {} is outside the grammar",
                repr_node(needs)
            ))
        }),
    }
}

fn lookup<'a>(map: &'a Map, key: &str) -> Option<&'a Node> {
    map.iter()
        .find(|(name, _)| name == key)
        .map(|(_, value)| value)
}

/// The names a job's conditions can test: its call's string inputs;
/// needs.JOB.result for each job it needs, which is success, as a job with no
/// status function in its condition runs only when they succeed; and
/// needs.JOB.outputs.NAME for each output those jobs declare, with its
/// declared expression, as its value is not known.
fn context(inputs: &Inputs, job: &Node, jobs: &Map, where_: &str) -> Result<Names, Stop> {
    let mut names: Names = inputs
        .iter()
        .map(|(key, value)| (format!("inputs.{key}"), value.clone()))
        .collect();
    for need in needed(job, where_)? {
        let Some(needed_job) = lookup(jobs, &need) else {
            return Err(unreadable(format!(
                "{where_}: needs {}, which is not a job",
                repr(&need)
            )));
        };
        names.insert(format!("needs.{need}.result"), "success".into());
        if let Some(Node::Map(outputs)) = at(Some(needed_job), &["outputs"]) {
            for (output, expression) in outputs {
                names.insert(format!("needs.{need}.outputs.{output}"), py_str(expression));
            }
        }
    }
    Ok(names)
}

/// Whether a job's or step's condition can hold with the values in names,
/// given the needs outputs in free (None when it cannot run anyway): if so, free
/// with the needs outputs it requires added; if not, None. Either way the
/// condition must fit the grammar. A job runs only with the outputs its
/// condition requires, but a step's condition cannot set one: its job runs and
/// passes either way, so the step may test only an output that free sets.
fn holds(
    condition: Option<&Node>,
    where_: &str,
    flow: &str,
    names: &Names,
    free: Option<Needs>,
    step: bool,
) -> Result<Option<Needs>, Stop> {
    let Some(condition) = condition else {
        return Ok(free);
    };
    let text = condition_text(condition);
    let known = free.is_some();
    let (mut possible, mut free) = (known, free.unwrap_or_default());
    for term in text.split(" && ") {
        if let Some(output) = OUTPUT.captures(term) {
            if !names.contains_key(&format!("needs.{}.result", &output["job"])) {
                return Err(unreadable(format!(
                    "{where_}: {} names a job it does not need",
                    repr(term)
                )));
            }
            if !names.contains_key(&output["name"]) {
                return Err(unreadable(format!(
                    "{where_}: {} names an output its job does not declare",
                    repr(term)
                )));
            }
            let key = (flow.to_owned(), output["name"].to_owned());
            let value = casefold(&output["value"]);
            if step && known && !free.contains_key(&key) {
                return Err(unreadable(format!(
                    "{where_}: {} tests an output its job's condition leaves open",
                    repr(term)
                )));
            }
            possible &= *free.entry(key).or_insert_with(|| value.clone()) == value;
            continue;
        }
        possible &= decides(term, where_, names)?;
    }
    Ok(possible.then_some(free))
}

/// Whether a term other than an output test can hold, from the known names.
fn decides(term: &str, where_: &str, names: &Names) -> Result<bool, Stop> {
    let choice = CHOICE.captures(term);
    let parts: Vec<&str> = match &choice {
        Some(choice) => choice
            .get(1)
            .map_or("", |inner| inner.as_str())
            .split(" || ")
            .collect(),
        None => vec![term],
    };
    let tests: Vec<Captures> = parts
        .iter()
        .filter_map(|part| BOUND.captures(part))
        .collect();
    if tests.len() < parts.len() {
        return Err(unreadable(format!(
            "{where_}: {} is outside the condition grammar",
            repr(term)
        )));
    }
    for test in &tests {
        if names
            .get(&test["name"])
            .is_none_or(|value| value.contains("${{"))
        {
            return Err(unreadable(format!(
                "{where_}: cannot decide {} without a known {}",
                repr(term),
                &test["name"]
            )));
        }
    }
    Ok(tests.iter().any(|test| {
        (casefold(&names[&test["name"]]) == casefold(&test["value"])) == (&test["op"] == "==")
    }))
}

/// A condition's text with its literals kept, spaces collapsed and any
/// expression braces removed.
fn condition_text(condition: &Node) -> String {
    let condition = py_str(condition);
    let text = LITERAL_OR_SPACE.replace_all(&condition, |found: &Captures| {
        found
            .get(1)
            .map_or(" ", |literal| literal.as_str())
            .to_owned()
    });
    let text = strip(&text);
    if text.starts_with("${{") && text.ends_with("}}") {
        strip(&text[3..text.len() - 2]).to_owned()
    } else {
        text.to_owned()
    }
}

/// A step's run setting, else its job's default, else its workflow's.
fn setting<'a>(flow: &'a Node, job: &'a Node, step: &'a Node, key: &str) -> Option<&'a Node> {
    let options = [
        at(Some(step), &[key]),
        at(Some(job), &["defaults", "run", key]),
        at(Some(flow), &["defaults", "run", key]),
    ];
    options
        .into_iter()
        .find(|option| truthy(*option))
        .unwrap_or(options[2])
}

/// A test command a step runs.
enum Command {
    Cargo {
        manifest: Option<String>,
        part: bool,
    },
    Coverage,
    Fuzz,
    Pytest(String),
    Files(String),
    Npm(Option<String>),
}

fn as_command(line: &str) -> Option<Command> {
    if let Some(found) = CARGO_TEST.captures(line) {
        let manifest = found.name("manifest").map(|path| path.as_str().to_owned());
        return Some(Command::Cargo {
            manifest,
            part: found.name("part").is_some(),
        });
    }
    if LLVM_COV.is_match(line) {
        return Some(Command::Coverage);
    }
    if FUZZ.is_match(line) {
        return Some(Command::Fuzz);
    }
    if let Some(found) = PYTEST.captures(line) {
        return Some(Command::Pytest(found["arguments"].to_owned()));
    }
    if let Some(found) = UNITTEST.captures(line).or_else(|| NODE.captures(line)) {
        return Some(Command::Files(found["files"].to_owned()));
    }
    NPM.captures(line)
        .map(|found| Command::Npm(found.name("script").map(|name| name.as_str().to_owned())))
}

/// A script's test commands, read a line at a time once bash has deleted
/// each backslash-newline. Each line must fit the step grammar.
fn commands(where_: &str, script: &str) -> Result<Vec<Command>, Stop> {
    let mut found = Vec::new();
    for line in splitlines(&script.replace("\\\n", "")) {
        let line = py_split(line).join(" ");
        if line.is_empty()
            || line.starts_with('#')
            || CAPTURE.is_match(&line)
            || OTHER.is_match(&line)
        {
            continue;
        }
        let command = as_command(&line).ok_or_else(|| {
            unreadable(format!(
                "{where_}: {} is outside the step grammar",
                repr(&line)
            ))
        })?;
        found.push(command);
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

impl Check<'_> {
    fn jobs(&self, name: &str) -> &Map {
        &self
            .flows
            .iter()
            .find(|flow| flow.name == name)
            .expect("a workflow read")
            .jobs
    }

    /// A job's matrix rows: one empty row without a matrix, the computed matrix's
    /// rows, the include rows or the product of the axes.
    fn matrix_rows(&self, job: &Node, where_: &str) -> Result<Vec<Row>, Stop> {
        let rows = match at(Some(job), &["strategy", "matrix"]) {
            None => Some(vec![Vec::new()]),
            Some(Node::Str(matrix)) if matrix == CRATE_MATRIX => {
                return Ok(crates::crates(self.root, true)?);
            }
            Some(Node::Str(matrix)) if matrix == PYTHON_MATRIX => Some(
                PYTHON_ROWS
                    .iter()
                    .map(|(os, python)| {
                        vec![
                            ("os".into(), (*os).into()),
                            ("python".into(), (*python).into()),
                        ]
                    })
                    .collect(),
            ),
            Some(Node::Map(matrix)) if matrix.len() == 1 && matrix[0].0 == "include" => {
                include_rows(&matrix[0].1)
            }
            Some(Node::Map(matrix))
                if !matrix
                    .iter()
                    .any(|(key, _)| key == "include" || key == "exclude") =>
            {
                product_rows(matrix)
            }
            _ => None,
        };
        rows.ok_or_else(|| {
            unreadable(format!(
                "{where_}: the matrix is outside the matrix grammar"
            ))
        })
    }

    /// As holds, for a job in a call with these inputs: whether its condition
    /// can hold, and in turn that of each job it needs, as it runs only when they
    /// succeed. No such job may have continue-on-error.
    fn runnable(
        &self,
        name: &str,
        job_id: &str,
        inputs: &Inputs,
        free: Option<Needs>,
        depth: usize,
    ) -> Result<Option<Needs>, Stop> {
        let where_ = format!("{WORKFLOWS}/{name} job {job_id}");
        if depth > DEPTH {
            return Err(failed(format!("{where_}: its needs form a loop")));
        }
        let jobs = self.jobs(name);
        let job = lookup(jobs, job_id).expect("context() checked each need is a job");
        if at(Some(job), &["continue-on-error"]).is_some() {
            return Err(unreadable(format!(
                "{where_}: continue-on-error is outside the grammar"
            )));
        }
        let names = context(inputs, job, jobs, &where_)?;
        let mut free = free;
        for need in needed(job, &where_)? {
            free = self.runnable(name, &need, inputs, free, depth + 1)?;
        }
        holds(at(Some(job), &["if"]), &where_, name, &names, free, false)
    }

    /// The string inputs of each call of a reusable workflow, once for each row
    /// of the caller's matrix, with the needs outputs the caller requires to run,
    /// or None when it cannot. A caller must not be reusable itself.
    fn calls(&self, name: &str) -> Result<Vec<(Inputs, Option<Needs>)>, Stop> {
        let flow = self
            .flows
            .iter()
            .find(|flow| flow.name == name)
            .map(|flow| &flow.node);
        let defaults = input_defaults(flow);
        let uses = Node::Str(format!("./{WORKFLOWS}/{name}"));
        let mut found = Vec::new();
        for Flow {
            name: caller,
            node: flow,
            jobs,
        } in &self.flows
        {
            for (job_id, job) in jobs {
                if at(Some(job), &["uses"]) != Some(&uses) {
                    continue;
                }
                let where_ = format!("{WORKFLOWS}/{caller} job {job_id}");
                if reusable(flow) {
                    return Err(unreadable(format!(
                        "{where_}: a reusable workflow's call of another is outside the grammar"
                    )));
                }
                let free = self.runnable(caller, job_id, &Inputs::new(), Some(Needs::new()), 0)?;
                let given = match at(Some(job), &["with"]) {
                    Some(Node::Map(given)) => given.as_slice(),
                    _ => &[],
                };
                for row in self.matrix_rows(job, &where_)? {
                    let mut inputs = defaults.clone();
                    for (key, value) in given {
                        if defaults.contains_key(key) {
                            inputs.insert(
                                key.clone(),
                                substitute(&py_str(value), &Inputs::new(), &row),
                            );
                        }
                    }
                    found.push((inputs, free.clone()));
                }
            }
        }
        Ok(found)
    }

    /// Calls each with (where, working directory, commands, PYTEST_ADDOPTS,
    /// whether it can run) for each step that names a test runner, for each call
    /// and matrix row, whether or not it can run there.
    fn test_steps(&self, each: &mut Each) -> Result<(), Stop> {
        for Flow {
            name,
            node: flow,
            jobs,
        } in &self.flows
        {
            for (job_id, job) in jobs {
                let where_ = format!("{WORKFLOWS}/{name} job {job_id}");
                let steps = self.job_steps(flow, job, &where_)?;
                if steps.is_empty() {
                    continue;
                }
                let rows = self.matrix_rows(job, &where_)?;
                let calling = self.calling(flow, name)?;
                for (inputs, free) in calling {
                    let running = self.runnable(name, job_id, &inputs, free, 0)?;
                    let names = context(&inputs, job, jobs, &where_)?;
                    for row in &rows {
                        for step in &steps {
                            let names = step_names(&names, job, &inputs, row, step)?;
                            let reached = holds(
                                at(Some(step.step), &["if"]),
                                &step.here,
                                name,
                                &names,
                                running.clone(),
                                true,
                            )?;
                            let directory = substitute(&step.directory, &inputs, &[]);
                            each(
                                &step.here,
                                &directory,
                                &step.found,
                                &step.addopts,
                                reached.is_some(),
                            )?;
                        }
                    }
                }
            }
        }
        Ok(())
    }

    /// A job's steps that name a test runner.
    fn job_steps<'a>(
        &self,
        flow: &'a Node,
        job: &'a Node,
        where_: &str,
    ) -> Result<Vec<Step<'a>>, Stop> {
        let mut steps = Vec::new();
        let listed = match at(Some(job), &["steps"]) {
            Some(Node::List(steps)) => steps.as_slice(),
            _ => &[],
        };
        for (index, step) in listed.iter().enumerate() {
            let Some(Node::Str(script)) = at(Some(step), &["run"]) else {
                continue;
            };
            if !TESTS.is_match(&script.replace("\\\n", "")) {
                continue;
            }
            steps.push(self.read_step(
                flow,
                job,
                step,
                format!("{where_} step {}", index + 1),
                script,
            )?);
        }
        Ok(steps)
    }

    /// The inputs and needs outputs of each call of a workflow's jobs.
    fn calling(&self, flow: &Node, name: &str) -> Result<Vec<(Inputs, Option<Needs>)>, Stop> {
        let mut calling = if reusable(flow) {
            self.calls(name)?
        } else {
            vec![(Inputs::new(), Some(Needs::new()))]
        };
        // Without a call, its steps are read without inputs, in a run that cannot happen.
        if calling.is_empty() {
            calling.push((Inputs::new(), None));
        }
        Ok(calling)
    }

    fn read_step<'a>(
        &self,
        flow: &'a Node,
        job: &'a Node,
        step: &'a Node,
        here: String,
        script: &str,
    ) -> Result<Step<'a>, Stop> {
        if at(Some(step), &["continue-on-error"]).is_some() {
            return Err(unreadable(format!(
                "{here}: continue-on-error is outside the step grammar"
            )));
        }
        let shell = setting(flow, job, step, "shell");
        if shell.is_some_and(|shell| *shell != Node::Str("bash".into())) {
            return Err(unreadable(format!(
                "{here}: shell {} is outside the step grammar",
                repr_node(shell.expect("checked"))
            )));
        }
        let env = step_env(flow, job, step, &here)?;
        let directory = setting(flow, job, step, "working-directory")
            .filter(|directory| truthy(Some(directory)))
            .map_or_else(|| ".".into(), py_str);
        let addopts = lookup(&env, "PYTEST_ADDOPTS")
            .map(py_str)
            .unwrap_or_default();
        let several = shell.is_none() && splitlines(strip(script)).len() > 1;
        Ok(Step {
            found: commands(&here, script)?,
            here,
            step,
            directory,
            addopts,
            several,
        })
    }

    /// The pytest settings of the pyproject.toml in base, refused outside the grammar.
    fn pytest_config(&self, where_: &str, base: &str) -> Result<toml::Table, Stop> {
        let directory = self.root.join(base);
        let pyproject = directory.join("pyproject.toml");
        let mut table = None;
        if pyproject.is_file() {
            let label = format!("{base}/pyproject.toml");
            let text = read_text(&pyproject, &label)?;
            let data: toml::Table =
                toml::from_str(&text).map_err(|e| failed(format!("{label}: {}", e.message())))?;
            table = data
                .get("tool")
                .and_then(|tool| tool.get("pytest"))
                .cloned();
        }
        // pytest reads PYTEST_FIRST before pyproject.toml. Without them or a pytest
        // table (an empty [tool.pytest] counts as none), it reads tox.ini, setup.cfg
        // or a parent directory's settings.
        let first = PYTEST_FIRST
            .iter()
            .any(|name| directory.join(name).is_file());
        let table = match table {
            Some(Value::Table(table)) if !first && !table.is_empty() => table,
            _ => {
                return Err(unreadable(format!(
                    "{where_}: pytest in {base} must read its pyproject.toml's pytest table"
                )));
            }
        };
        let config = match table.get("ini_options") {
            Some(options) if table.len() == 1 => options.as_table().ok_or_else(|| {
                failed(format!(
                    "{where_}: pytest's ini_options in {base} is not a table"
                ))
            })?,
            _ => &table,
        }
        .clone();
        if let Some(unknown) = config
            .keys()
            .filter(|key| !PYTEST_SETTINGS.contains(&key.as_str()))
            .min()
        {
            return Err(unreadable(format!(
                "{where_}: pytest setting {} is outside the step grammar",
                repr(unknown)
            )));
        }
        Ok(config)
    }

    /// The files pytest collects from base: those under its testpaths that its
    /// python_files match and it reaches. It takes no paths, so every argument is
    /// an option.
    fn pytest_runs(
        &self,
        where_: &str,
        base: &str,
        arguments: &str,
        addopts: &str,
    ) -> Result<BTreeSet<String>, Stop> {
        let config = self.pytest_config(where_, base)?;
        let listed = |key: &str, default: &[&str]| -> Result<Vec<String>, Stop> {
            match config.get(key) {
                None => Ok(default.iter().map(|value| (*value).to_owned()).collect()),
                // The ini form separates entries with spaces.
                Some(Value::String(text)) => {
                    Ok(py_split(text).into_iter().map(String::from).collect())
                }
                Some(value) => value
                    .as_array()
                    .and_then(|values| {
                        values
                            .iter()
                            .map(|value| value.as_str().map(String::from))
                            .collect()
                    })
                    .ok_or_else(|| {
                        failed(format!(
                            "{where_}: pytest setting {key} in {base} is not text"
                        ))
                    }),
            }
        };
        let from_env = env_options(where_, addopts)?;
        let mut options: Vec<String> = py_split(arguments).into_iter().map(String::from).collect();
        options.extend(listed("addopts", &[])?);
        options.extend(from_env);
        check_options(where_, &options)?;
        let patterns = listed("python_files", &PYTEST_FILES)?;
        // pytest matches a pattern with a separator against the whole path.
        if let Some(pattern) = patterns
            .iter()
            .find(|pattern| pattern.contains(['/', '\\']))
        {
            return Err(unreadable(format!(
                "{where_}: python_files pattern {} is outside the step grammar",
                repr(pattern)
            )));
        }
        let roots: Vec<String> = listed("testpaths", &["."])?
            .iter()
            .map(|path| join(base, path))
            .collect();
        let tracked: BTreeSet<&str> = self.files.iter().map(String::as_str).collect();
        Ok(self
            .files
            .iter()
            .filter(|path| {
                roots.iter().any(|root| inside(path, root))
                    && patterns
                        .iter()
                        .any(|pattern| fnmatch(basename(path), pattern))
                    && collected(path, base, &tracked)
            })
            .cloned()
            .collect())
    }

    /// The targets a step's commands run from its working directory.
    fn runs(
        &self,
        where_: &str,
        directory: &str,
        found: &[Command],
        addopts: &str,
        depth: usize,
    ) -> Result<BTreeSet<String>, Stop> {
        if directory.contains("${{") {
            return Err(unreadable(format!(
                "{where_}: cannot resolve the working directory {}",
                repr(directory)
            )));
        }
        let base = normpath(directory);
        let mut run = BTreeSet::new();
        for command in found {
            match command {
                Command::Pytest(arguments) => {
                    run.extend(self.pytest_runs(where_, &base, arguments, addopts)?)
                }
                Command::Npm(script) => {
                    run.extend(self.npm_runs(
                        where_,
                        directory,
                        &base,
                        script.as_deref().unwrap_or("test"),
                        addopts,
                        depth,
                    )?);
                }
                other => run.extend(direct_runs(other, &base)),
            }
        }
        Ok(run)
    }

    /// The scripts of the package.json in base; none without one.
    fn npm_scripts(&self, base: &str) -> Result<serde_json::Map<String, serde_json::Value>, Stop> {
        let package = self.root.join(base).join("package.json");
        if !package.is_file() {
            return Ok(serde_json::Map::new());
        }
        let label = format!("{base}/package.json");
        let data: serde_json::Value = serde_json::from_str(&read_text(&package, &label)?)
            .map_err(|e| failed(format!("{label}: {e}")))?;
        let object = data
            .as_object()
            .ok_or_else(|| failed(format!("{label}: not an object")))?;
        object.get("scripts").map_or_else(
            || Ok(serde_json::Map::new()),
            |found| {
                found
                    .as_object()
                    .cloned()
                    .ok_or_else(|| failed(format!("{label}: scripts is not an object")))
            },
        )
    }

    fn npm_runs(
        &self,
        where_: &str,
        directory: &str,
        base: &str,
        name: &str,
        addopts: &str,
        depth: usize,
    ) -> Result<BTreeSet<String>, Stop> {
        let scripts = self.npm_scripts(base)?;
        // npm runs preNAME before NAME and postNAME after it.
        for hook in [format!("pre{name}"), format!("post{name}")] {
            if scripts.contains_key(&hook) {
                return Err(unreadable(format!(
                    "{where_}: npm script {} is outside the step grammar",
                    repr(&hook)
                )));
            }
        }
        let Some(script) = scripts.get(name).and_then(serde_json::Value::as_str) else {
            return Ok(BTreeSet::new());
        };
        if !TESTS.is_match(script) {
            return Ok(BTreeSet::new());
        }
        // npm's shell does not stop at a failing command, so a script is one command.
        let unsplit = script.chars().any(|c| is_space(c) && c != ' ' && c != '\t');
        let single = if unsplit {
            None
        } else {
            as_command(&py_split(script).join(" "))
        };
        let Some(single) = single else {
            return Err(unreadable(format!(
                "{where_}: npm script {} {} is outside the step grammar (one command)",
                repr(name),
                repr(script)
            )));
        };
        if depth >= DEPTH {
            return Err(failed(format!(
                "{where_}: npm script {} runs itself",
                repr(name)
            )));
        }
        self.runs(where_, directory, &[single], addopts, depth + 1)
    }
}

/// The rows of a matrix's include list of string maps.
fn include_rows(include: &Node) -> Option<Vec<Row>> {
    match include {
        Node::List(rows) if !rows.is_empty() => rows
            .iter()
            .map(|row| match row {
                Node::Map(row) => row
                    .iter()
                    .map(|(key, value)| match value {
                        Node::Str(value) => Some((key.clone(), value.clone())),
                        _ => None,
                    })
                    .collect(),
                _ => None,
            })
            .collect(),
        _ => None,
    }
}

/// The product of a matrix's axes, in their order.
fn product_rows(matrix: &Map) -> Option<Vec<Row>> {
    matrix
        .iter()
        .map(|(_, values)| items(Some(values)))
        .collect::<Option<Vec<_>>>()
        .map(|axes| {
            axes.iter()
                .zip(matrix)
                .fold(vec![Vec::new()], |rows: Vec<Row>, (axis, (key, _))| {
                    rows.iter()
                        .flat_map(|row| {
                            axis.iter().map(move |value| {
                                let mut row = row.clone();
                                row.push((key.clone(), value.clone()));
                                row
                            })
                        })
                        .collect()
                })
        })
}

/// A reusable workflow's string inputs with their defaults.
fn input_defaults(flow: Option<&Node>) -> Inputs {
    let mut defaults = Inputs::new();
    if let Some(Node::Map(specs)) = at(flow, &["on", "workflow_call", "inputs"]) {
        for (key, spec) in specs {
            // Conditions compare strings; GitHub compares a boolean or number otherwise.
            if at(Some(spec), &["type"]) == Some(&Node::Str("string".into())) {
                let default = at(Some(spec), &["default"]).filter(|value| truthy(Some(value)));
                defaults.insert(key.clone(), default.map(py_str).unwrap_or_default());
            }
        }
    }
    defaults
}

/// The names a step's condition sees on its runner, refusing several lines
/// off Linux and macOS.
fn step_names(
    names: &Names,
    job: &Node,
    inputs: &Inputs,
    row: &Row,
    step: &Step,
) -> Result<Names, Stop> {
    let label = match at(Some(job), &["runs-on"]) {
        Some(Node::Str(label)) => substitute(label, inputs, row),
        _ => String::new(),
    };
    let mut names = names.clone();
    let os = HOSTED
        .iter()
        .find(|(image, _)| *image == label)
        .map(|(_, os)| *os);
    if let Some(os) = os {
        names.insert("runner.os".into(), os.into());
    }
    // Unset off Linux and macOS, the shell is PowerShell, where a failing
    // native command fails the step only if it is the last.
    if step.several && !matches!(os, Some("Linux" | "macOS")) {
        return Err(unreadable(format!(
            "{}: several lines on {} need shell: bash",
            step.here,
            repr(&label)
        )));
    }
    Ok(names)
}

/// A step's env over its job's over its workflow's, refused outside the grammar.
fn step_env(flow: &Node, job: &Node, step: &Node, here: &str) -> Result<Map, Stop> {
    // A step's env overrides its job's, which overrides its workflow's.
    let mut env = Map::new();
    for variables in [
        at(Some(flow), &["env"]),
        at(Some(job), &["env"]),
        at(Some(step), &["env"]),
    ] {
        let unknown = match variables {
            Some(Node::Map(map)) => {
                let mut unknown: Vec<Node> = map
                    .iter()
                    .filter(|(key, _)| !ENVIRONMENT.contains(&key.as_str()))
                    .map(|(key, _)| Node::Str(key.clone()))
                    .collect();
                unknown.sort_by_key(py_str);
                (!unknown.is_empty()).then_some(Node::List(unknown))
            }
            other => other.filter(|other| truthy(Some(other))).cloned(),
        };
        if let Some(unknown) = unknown {
            return Err(unreadable(format!(
                "{here}: env {} is outside the step grammar",
                repr_node(&unknown)
            )));
        }
        if let Some(Node::Map(map)) = variables {
            for (key, value) in map {
                insert(&mut env, key.clone(), value.clone());
            }
        }
    }
    Ok(env)
}

/// The targets a command runs that reads no file to know them.
fn direct_runs(command: &Command, base: &str) -> Vec<String> {
    match command {
        Command::Cargo {
            manifest,
            part: false,
        } => vec![manifest.as_ref().map_or_else(
            || base.to_owned(),
            |manifest| dirname(&join(base, manifest)),
        )],
        Command::Coverage => vec![base.to_owned()],
        Command::Fuzz => vec![join(base, "fuzz")],
        Command::Files(files) => py_split(files)
            .into_iter()
            .map(|path| join(base, path))
            .collect(),
        _ => Vec::new(),
    }
}

/// The arguments PYTEST_ADDOPTS gives, refused outside the grammar.
fn env_options(where_: &str, addopts: &str) -> Result<Vec<String>, Stop> {
    let mut addopts = addopts.to_owned();
    if addopts.contains("${{") {
        let joined = py_split(&addopts).join(" ");
        let expression = ADDOPTS.captures(&joined).ok_or_else(|| {
            unreadable(format!(
                "{where_}: PYTEST_ADDOPTS {} is outside the step grammar",
                repr(&addopts)
            ))
        })?;
        addopts = expression["options"].to_owned();
    }
    Ok(py_split(&addopts).into_iter().map(String::from).collect())
}

/// Refuse a pytest argument, from the step, the addopts setting or
/// PYTEST_ADDOPTS, outside the grammar.
fn check_options(where_: &str, options: &[String]) -> Result<(), Stop> {
    if let Some(argument) = options
        .iter()
        .find(|argument| !PYTEST_OPTION.is_match(argument))
    {
        return Err(unreadable(format!(
            "{where_}: pytest argument {} is outside the step grammar",
            repr(argument)
        )));
    }
    Ok(())
}

fn inside(path: &str, directory: &str) -> bool {
    directory == "."
        || path == directory
        || path
            .strip_prefix(directory)
            .is_some_and(|rest| rest.starts_with('/'))
}

/// Whether pytest reaches a file from base: no directory on the way is one
/// that PYTEST_SKIPPED names (in any case, as on Windows) or a virtual
/// environment, which holds pyvenv.cfg or conda-meta/history.
fn collected(path: &str, base: &str, tracked: &BTreeSet<&str>) -> bool {
    let relative = relpath(path, base);
    let parts: Vec<&str> = relative.split('/').collect();
    for index in 1..parts.len() {
        let directory = join(base, &parts[..index].join("/"));
        let part = casefold(parts[index - 1]);
        if PYTEST_SKIPPED
            .iter()
            .any(|name| fnmatch(&part, &casefold(name)))
        {
            return false;
        }
        if tracked.contains(format!("{directory}/pyvenv.cfg").as_str())
            || tracked.contains(format!("{directory}/conda-meta/history").as_str())
        {
            return false;
        }
    }
    true
}

// Python's string and path helpers, as the script used them.

/// Python's str.split() with no arguments.
fn py_split(text: &str) -> Vec<&str> {
    text.split(is_space)
        .filter(|word| !word.is_empty())
        .collect()
}

/// Python's str.casefold(), as far as Rust's lowercase mapping goes.
fn casefold(text: &str) -> String {
    text.to_lowercase()
}

/// Python's repr() of a string.
pub fn repr(text: &str) -> String {
    let quote = if text.contains('\'') && !text.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut found = String::from(quote);
    for c in text.chars() {
        match c {
            '\\' => found.push_str("\\\\"),
            '\t' => found.push_str("\\t"),
            '\n' => found.push_str("\\n"),
            '\r' => found.push_str("\\r"),
            c if c == quote => {
                found.push('\\');
                found.push(c);
            }
            c if !printable(c) => {
                let code = u32::from(c);
                found.push_str(&match code {
                    0..0x100 => format!("\\x{code:02x}"),
                    0x100..0x10000 => format!("\\u{code:04x}"),
                    _ => format!("\\U{code:08x}"),
                });
            }
            c => found.push(c),
        }
    }
    found.push(quote);
    found
}

/// Python's str.isprintable() for one character: not a control, separator
/// (other than space), format or private-use character.
fn printable(c: char) -> bool {
    const HIDDEN: [(u32, u32); 24] = [
        (0xad, 0xad),
        (0x600, 0x605),
        (0x61c, 0x61c),
        (0x6dd, 0x6dd),
        (0x70f, 0x70f),
        (0x890, 0x891),
        (0x8e2, 0x8e2),
        (0x180e, 0x180e),
        (0x200b, 0x200f),
        (0x202a, 0x202e),
        (0x2060, 0x2064),
        (0x2066, 0x206f),
        (0xe000, 0xf8ff),
        (0xfeff, 0xfeff),
        (0xfff9, 0xfffb),
        (0x110bd, 0x110bd),
        (0x110cd, 0x110cd),
        (0x13430, 0x1343f),
        (0x1bca0, 0x1bca3),
        (0x1d173, 0x1d17a),
        (0xe0001, 0xe0001),
        (0xe0020, 0xe007f),
        (0xf0000, 0xffffd),
        (0x100000, 0x10fffd),
    ];
    let code = u32::from(c);
    !(c.is_control()
        || (c.is_whitespace() && c != ' ')
        || HIDDEN
            .iter()
            .any(|(low, high)| (*low..=*high).contains(&code)))
}

/// posixpath.normpath.
fn normpath(path: &str) -> String {
    if path.is_empty() {
        return ".".into();
    }
    let slashes = if path.starts_with("//") && !path.starts_with("///") {
        2
    } else {
        usize::from(path.starts_with('/'))
    };
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        if part.is_empty() || part == "." {
            continue;
        }
        if part != ".." || (slashes == 0 && parts.is_empty()) || parts.last() == Some(&"..") {
            parts.push(part);
        } else {
            parts.pop();
        }
    }
    let joined = format!("{}{}", "/".repeat(slashes), parts.join("/"));
    if joined.is_empty() {
        ".".into()
    } else {
        joined
    }
}

/// posixpath.normpath(posixpath.join(base, path)).
fn join(base: &str, path: &str) -> String {
    if path.starts_with('/') || base.is_empty() {
        return normpath(path);
    }
    let separator = if base.ends_with('/') { "" } else { "/" };
    normpath(&format!("{base}{separator}{path}"))
}

/// posixpath.dirname.
fn dirname(path: &str) -> String {
    let head = &path[..path.rfind('/').map_or(0, |index| index + 1)];
    if !head.is_empty() && head.chars().any(|c| c != '/') {
        head.trim_end_matches('/').to_owned()
    } else {
        head.to_owned()
    }
}

/// posixpath.basename.
fn basename(path: &str) -> &str {
    &path[path.rfind('/').map_or(0, |index| index + 1)..]
}

/// posixpath.relpath between 2 relative paths, which share the working directory.
fn relpath(path: &str, start: &str) -> String {
    let absolute = |path: &str| -> Vec<String> {
        join("/cwd", path)
            .split('/')
            .filter(|part| !part.is_empty())
            .map(String::from)
            .collect()
    };
    let (start, path) = (absolute(start), absolute(path));
    let common = start.iter().zip(&path).take_while(|(a, b)| a == b).count();
    let mut parts = vec!["..".to_owned(); start.len() - common];
    parts.extend_from_slice(&path[common..]);
    if parts.is_empty() {
        ".".into()
    } else {
        parts.join("/")
    }
}

/// fnmatch.fnmatchcase: `*`, `?` and `[...]` classes as Python translates them.
fn fnmatch(name: &str, pattern: &str) -> bool {
    let name: Vec<char> = name.chars().collect();
    matches(&name, &compile(pattern))
}

enum Token {
    Star,
    Any,
    Char(char),
    Class {
        negate: bool,
        ranges: Vec<(char, char)>,
    },
}

fn compile(pattern: &str) -> Vec<Token> {
    let pat: Vec<char> = pattern.chars().collect();
    let (n, mut i, mut tokens) = (pat.len(), 0, Vec::new());
    while i < n {
        let c = pat[i];
        i += 1;
        match c {
            '*' => {
                if !matches!(tokens.last(), Some(Token::Star)) {
                    tokens.push(Token::Star);
                }
            }
            '?' => tokens.push(Token::Any),
            '[' => {
                let mut j = i;
                if j < n && pat[j] == '!' {
                    j += 1;
                }
                if j < n && pat[j] == ']' {
                    j += 1;
                }
                while j < n && pat[j] != ']' {
                    j += 1;
                }
                if j >= n {
                    tokens.push(Token::Char('['));
                    continue;
                }
                tokens.push(class(&pat[i..j]));
                i = j + 1;
            }
            c => tokens.push(Token::Char(c)),
        }
    }
    tokens
}

/// A bracket expression's contents as fnmatch.translate turns them into a
/// regular expression class, read back into ranges.
fn class(inner: &[char]) -> Token {
    let mut chunks: Vec<Vec<char>> = Vec::new();
    if inner.contains(&'-') {
        let (mut start, mut k) = (0, if inner[0] == '!' { 2 } else { 1 });
        while let Some(dash) = inner
            .get(k..)
            .and_then(|rest| rest.iter().position(|c| *c == '-'))
        {
            chunks.push(inner[start..k + dash].to_vec());
            start = k + dash + 1;
            k = start + 2;
        }
        let chunk = &inner[start..];
        if chunk.is_empty() {
            chunks.last_mut().expect("a dash ended a chunk").push('-');
        } else {
            chunks.push(chunk.to_vec());
        }
        // Remove empty ranges, as Python does.
        for k in (1..chunks.len()).rev() {
            if let (Some(last), Some(first)) = (chunks[k - 1].last(), chunks[k].first())
                && last > first
            {
                let tail = chunks.remove(k);
                chunks[k - 1].pop();
                chunks[k - 1].extend_from_slice(&tail[1..]);
            }
        }
    } else {
        chunks.push(inner.to_vec());
    }
    // Each chunk's own characters are literal; a range joins one chunk's last
    // character to the next one's first.
    let negate = chunks[0].first() == Some(&'!');
    if negate {
        chunks[0].remove(0);
    }
    let mut ranges = Vec::new();
    for (index, chunk) in chunks.iter().enumerate() {
        ranges.extend(chunk.iter().map(|c| (*c, *c)));
        let before = index
            .checked_sub(1)
            .and_then(|before| chunks[before].last());
        if let (Some(low), Some(high)) = (before, chunk.first()) {
            ranges.push((*low, *high));
        }
    }
    Token::Class { negate, ranges }
}

fn matches(name: &[char], tokens: &[Token]) -> bool {
    match tokens.split_first() {
        None => name.is_empty(),
        Some((Token::Star, rest)) => (0..=name.len()).any(|skip| matches(&name[skip..], rest)),
        Some((token, rest)) => name
            .split_first()
            .is_some_and(|(c, tail)| accepts(token, *c) && matches(tail, rest)),
    }
}

fn accepts(token: &Token, c: char) -> bool {
    match token {
        Token::Char(want) => c == *want,
        Token::Class { negate, ranges } => {
            ranges.iter().any(|(low, high)| (*low..=*high).contains(&c)) != *negate
        }
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `~` stands for a backslash, so the expected escapes read as Python prints them.
    fn esc(text: &str) -> String {
        text.replace('~', "\\")
    }

    #[test]
    fn repr_escapes_as_python_does() {
        for (text, wanted) in [
            ("\t\r'", "\"~t~r'\""),
            ("'\"", "'~'\"'"),
            ("\u{e0001}", "'~U000e0001'"),
            ("\u{2028}\u{a0}\u{85}", "'~u2028~xa0~x85'"),
            ("\u{1f600}", "'\u{1f600}'"),
            ("\u{600}\u{e000}", "'~u0600~ue000'"),
            ("\\\n", "'~~~n'"),
        ] {
            assert_eq!(repr(text), esc(wanted), "{text:?}");
        }
    }

    #[test]
    fn paths_follow_posixpath() {
        for (path, wanted) in [
            ("", "."),
            ("//a/b", "//a/b"),
            ("///a", "/a"),
            ("a/../..", ".."),
            ("/..", "/"),
            ("a/b/../c", "a/c"),
            ("./x/", "x"),
            ("../a", "../a"),
            ("a/..", "."),
        ] {
            assert_eq!(normpath(path), wanted, "{path}");
        }
        for (base, path, wanted) in [
            ("a", "/b", "/b"),
            ("", "b", "b"),
            ("a/", "b", "a/b"),
            (".", "x", "x"),
        ] {
            assert_eq!(join(base, path), wanted);
        }
        for (path, wanted) in [
            ("/x", "/"),
            ("a/b", "a"),
            ("b", ""),
            ("a//b", "a"),
            ("//", "//"),
            ("/", "/"),
        ] {
            assert_eq!(dirname(path), wanted, "{path}");
        }
        assert_eq!(relpath("a/b/c.py", "a"), "b/c.py");
        assert_eq!(relpath("a", "a"), ".");
    }

    #[test]
    fn fnmatch_follows_python() {
        let names = [
            "a", "b", "d", "-", "]", "^", "[", "~", "ax", "bx", "abc", "aXc", "x.py", "aXbYc", "/",
            ".", "e", "!",
        ];
        let cases: [(&str, &[&str]); 22] = [
            ("[abc]x", &["ax", "bx"]),
            ("[!a]x", &["bx"]),
            ("[a-c]", &["a", "b"]),
            (
                "[!a-c]",
                &["d", "-", "]", "^", "[", "~", "/", ".", "e", "!"],
            ),
            ("[]]", &["]"]),
            (
                "[!]]",
                &["a", "b", "d", "-", "^", "[", "~", "/", ".", "e", "!"],
            ),
            ("[-a]", &["a", "-"]),
            ("[a-]", &["a", "-"]),
            ("[b-a]", &[]),
            (
                "[!b-a]",
                &["a", "b", "d", "-", "]", "^", "[", "~", "/", ".", "e", "!"],
            ),
            ("[a-c-e]", &["a", "b", "-", "e"]),
            ("[", &["["]),
            ("[!", &[]),
            ("a?c", &["abc", "aXc"]),
            ("*.py", &["x.py"]),
            ("[~]", &["~"]),
            ("[^a]", &["a", "^"]),
            ("[[]", &["["]),
            ("a*b*c", &["abc", "aXbYc"]),
            ("a**c", &["abc", "aXc", "aXbYc"]),
            ("[a-c-a]", &["a", "b", "-"]),
            ("[--/]", &["-", "/", "."]),
        ];
        for (pattern, wanted) in cases {
            let found: Vec<String> = names
                .iter()
                .map(|name| esc(name))
                .filter(|name| fnmatch(name, &esc(pattern)))
                .collect();
            let wanted: Vec<String> = wanted.iter().map(|name| esc(name)).collect();
            assert_eq!(found, wanted, "{pattern}");
        }
    }
}
