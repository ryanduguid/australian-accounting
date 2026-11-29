// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! `ci-tools release [--dry-run] <component>...` releases components one at a
//! time from the current `main` commit.
//!
//! Every component is checked before anything is tagged: it has a release
//! workflow, its pyproject name is the component, its RELEASE_NOTES.md starts
//! with its version, its tag exists neither locally nor on GitHub, neither GitHub
//! nor PyPI has a release of that version, and every job its release workflow
//! lists under `required-checks` succeeded in the push runs of `main` for that
//! commit. Release immutability must be enabled. Any refusal stops the whole run
//! before the first tag, because a pushed tag cannot be deleted and a tag whose
//! run fails burns its version.
//!
//! Components are then released in the order given. Each tag is annotated, made
//! on the `main` commit the checks ran against and pushed on its own: GitHub
//! creates no push event, so starts no workflow, for any tag when more than 3
//! arrive in one push. The next tag waits until this tag's release workflow has
//! concluded `success`. Every tag is made on the same commit, and Release
//! Policy's first job requires the tag commit to be `main`'s head, so `main` must
//! not move until the last run is under way; if it has moved before a tag is
//! pushed, nothing further is tagged. The first failure stops the run and names
//! the components left untagged.
//!
//! `--dry-run` runs every check and prints the plan without tagging. Run it with
//! `gh` authenticated with Administration read access. It runs only `git` and
//! `gh`, each with an argument vector, and reads PyPI's public JSON page.
//!
//! Exit codes: 0 when every component is released (or, with `--dry-run`, would
//! be), 1 on a refusal, 2 for a usage error. The command line is read as the
//! Python script's argparse read it; PORTING.md lists the differences.

use std::collections::HashMap;
use std::io::Write;
use std::process::{Command, Stdio};
use std::time::Duration;

use serde_json::Value;

pub const REPO: &str = "ryanduguid/australian-accounting";
const API_VERSION: &str = "X-GitHub-Api-Version: 2026-03-10";
const COMPONENT_ROOTS: [&str; 2] = ["packages", "apps"];
/// Runs that execute the workflow committed at the commit, as Release Policy counts them.
const TRUSTED_EVENTS: [&str; 2] = ["push", "workflow_dispatch"];
/// A run normally appears within seconds of the push.
pub const RUN_START_POLLS: u32 = 12;
pub const RUN_START_SECONDS: u64 = 5;
/// The release workflow's own jobs time out well inside an hour.
pub const RUN_END_POLLS: u32 = 180;
pub const RUN_END_SECONDS: u64 = 20;
/// PyPI's JSON pages; a release is `<PYPI>/<name>/<version>/json`.
pub const PYPI: &str = "https://pypi.org/pypi";

const USAGE: &str = "usage: ci-tools release [-h] [--dry-run] components [components ...]";
const HELP: &str = "\
usage: ci-tools release [-h] [--dry-run] components [components ...]

Release components one at a time from the current `main` commit.

positional arguments:
  components

options:
  -h, --help  show this help message and exit
  --dry-run
";

/// What a program printed and its exit code, with stdout and stderr decoded.
pub struct Output {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
}

/// The world the release touches: `git` and `gh`, PyPI and the clock.
pub trait Host {
    /// Runs `program` with `args`; `Err` when it cannot run or its output is not UTF-8.
    fn run(&mut self, program: &str, args: &[&str]) -> Result<Output, String>;
    /// HTTP status of PyPI's JSON page for one release: 200 published, 404 absent.
    fn pypi(&mut self, name: &str, version: &str) -> Result<u16, String>;
    fn sleep(&mut self, seconds: u64);
}

/// The real host. `pypi` is the base URL of PyPI's JSON pages, [`PYPI`].
pub struct System {
    pub pypi: String,
}

impl Host for System {
    fn run(&mut self, program: &str, args: &[&str]) -> Result<Output, String> {
        if program != "git" && program != "gh" {
            return Err(format!(
                "release runs only git and gh, not {}",
                repr(program)
            ));
        }
        // An argument vector, never a shell string; stdin stays the terminal's.
        let output = Command::new(program)
            .args(args)
            .stdin(Stdio::inherit())
            .output()
            .map_err(|error| format!("{program} could not run: {error}"))?;
        Ok(Output {
            code: output.status.code().unwrap_or(-1),
            stdout: text(program, output.stdout)?,
            stderr: text(program, output.stderr)?,
        })
    }

    fn pypi(&mut self, name: &str, version: &str) -> Result<u16, String> {
        let agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .timeout_global(Some(Duration::from_secs(30)))
            .build()
            .new_agent();
        let url = format!("{}/{name}/{version}/json", self.pypi);
        agent
            .get(&url)
            .call()
            .map(|response| response.status().as_u16())
            .map_err(|error| format!("PyPI could not be reached: {error}"))
    }

    fn sleep(&mut self, seconds: u64) {
        std::thread::sleep(Duration::from_secs(seconds));
    }
}

/// UTF-8 with `\r\n` and `\r` read as `\n`, as Python's text mode read it.
fn text(program: &str, bytes: Vec<u8>) -> Result<String, String> {
    let text = String::from_utf8(bytes)
        .map_err(|_| format!("{program} printed text that is not UTF-8"))?;
    Ok(text.replace("\r\n", "\n").replace('\r', "\n"))
}

enum Parsed {
    Help,
    Release(Vec<String>, bool),
}

enum Token {
    Positional,
    /// The first `--`: what follows is positional.
    Dashes,
    DryRun {
        explicit: bool,
    },
    /// `-h`, `--help` or an abbreviation; argparse refused some forms with more after them.
    Help {
        valid: bool,
    },
    /// `--=…`, which could be either long option.
    Ambiguous,
    Unknown,
}

/// Runs `ci-tools release` with `args` (after the command name). Returns the exit code.
pub fn run(args: &[String], host: &mut dyn Host, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    // A closed stream has nowhere left to report to; the exit code still says it.
    match parse(args) {
        Ok(Parsed::Help) => {
            let _ = write!(out, "{HELP}");
            0
        }
        Err(why) => {
            let _ = writeln!(err, "{USAGE}\nci-tools release: error: {why}");
            2
        }
        Ok(Parsed::Release(components, dry_run)) => {
            match (Releaser { host, out }).release(&components, dry_run) {
                Ok(()) => 0,
                Err(why) => {
                    let _ = writeln!(err, "release: {why}");
                    1
                }
            }
        }
    }
}

/// argparse's reading of `components` (one or more) and `--dry-run`, with its
/// abbreviations, `--`, `=` forms and the order in which it reported errors.
fn parse(args: &[String]) -> Result<Parsed, String> {
    let mut dashes = false;
    let tokens: Vec<Token> = args
        .iter()
        .map(|arg| {
            if dashes {
                Token::Positional
            } else if arg == "--" {
                dashes = true;
                Token::Dashes
            } else {
                token(arg)
            }
        })
        .collect();
    let (mut components, mut extras, mut dry_run) = (None, Vec::new(), false);
    let mut index = 0;
    while index < args.len() {
        match tokens[index] {
            Token::Help { valid: true } => return Ok(Parsed::Help),
            Token::Help { valid: false } | Token::DryRun { explicit: true } => {
                return Err(format!("{}: ignored explicit argument", args[index]));
            }
            Token::Ambiguous => {
                return Err(format!(
                    "ambiguous option: {} could match --help, --dry-run",
                    args[index]
                ));
            }
            Token::DryRun { explicit: false } => dry_run = true,
            Token::Unknown => extras.push(args[index].as_str()),
            Token::Positional | Token::Dashes => {
                let end = (index..args.len())
                    .find(|&at| !matches!(tokens[at], Token::Positional | Token::Dashes))
                    .unwrap_or(args.len());
                let run = index..end;
                if components.is_none()
                    && run
                        .clone()
                        .any(|at| matches!(tokens[at], Token::Positional))
                {
                    components = Some(
                        run.filter(|&at| !matches!(tokens[at], Token::Dashes))
                            .map(|at| args[at].clone())
                            .collect::<Vec<_>>(),
                    );
                } else {
                    extras.extend(args[run].iter().map(String::as_str));
                }
                index = end;
                continue;
            }
        }
        index += 1;
    }
    let components = components.ok_or("the following arguments are required: components")?;
    if !extras.is_empty() {
        return Err(format!("unrecognized arguments: {}", extras.join(" ")));
    }
    Ok(Parsed::Release(components, dry_run))
}

fn token(arg: &str) -> Token {
    if !arg.starts_with('-') || arg == "-" {
        return Token::Positional;
    }
    if !arg.starts_with("--") {
        // argparse read `-hh`, `-hx` and `-h x` as help (the rest as more short
        // options, ignored once help runs) and refused `-h=x` and `-h-x`.
        return match arg.strip_prefix("-h") {
            Some(rest) => Token::Help {
                valid: !rest.trim_start_matches('h').starts_with(['=', '-']),
            },
            None if looks_negative(arg) || arg.contains(' ') => Token::Positional,
            None => Token::Unknown,
        };
    }
    let (name, explicit) = match arg.split_once('=') {
        Some((name, _)) => (name, true),
        None => (arg, false),
    };
    let matches: Vec<&str> = ["--dry-run", "--help"]
        .into_iter()
        .filter(|option| option.starts_with(name))
        .collect();
    match matches[..] {
        [_, _] => Token::Ambiguous,
        ["--dry-run"] => Token::DryRun { explicit },
        [_] => Token::Help { valid: !explicit },
        _ if arg.contains(' ') => Token::Positional,
        _ => Token::Unknown,
    }
}

/// argparse's `-\.?\d` at the start: a negative number is a positional
/// argument. `\d` is a Unicode decimal digit there; here any numeric character.
fn looks_negative(arg: &str) -> bool {
    let number = &arg[1..];
    let number = number.strip_prefix('.').unwrap_or(number);
    number.chars().next().is_some_and(char::is_numeric)
}

struct Plan {
    component: String,
    version: String,
    tag: String,
}

struct Releaser<'a> {
    host: &'a mut dyn Host,
    out: &'a mut dyn Write,
}

impl Releaser<'_> {
    fn say(&mut self, line: &str) {
        let _ = writeln!(self.out, "{line}");
    }

    fn ok(&mut self, program: &str, args: &[&str]) -> Result<String, String> {
        let result = self.host.run(program, args)?;
        if result.code != 0 {
            return Err(format!(
                "`{program} {}` failed: {}",
                args.join(" "),
                strip(&result.stderr)
            ));
        }
        Ok(strip(&result.stdout).to_owned())
    }

    /// GitHub API body, or `None` for 404; any other failure refuses.
    fn gh(&mut self, endpoint: &str) -> Result<Option<String>, String> {
        let result = self.host.run("gh", &["api", "-H", API_VERSION, endpoint])?;
        if result.code == 0 {
            return Ok(Some(result.stdout));
        }
        if result.stderr.contains("HTTP 404") {
            return Ok(None);
        }
        Err(format!(
            "gh api {endpoint} failed: {}",
            strip(&result.stderr)
        ))
    }

    /// The decoded body, with a 404 or an empty body read as `{}`.
    fn gh_json(&mut self, endpoint: &str) -> Result<Value, String> {
        let body = self.gh(endpoint)?.filter(|body| !body.is_empty());
        json(endpoint, body.as_deref().unwrap_or("{}"))
    }

    fn main_head(&mut self) -> Result<String, String> {
        let line = self.ok("git", &["ls-remote", "origin", "refs/heads/main"])?;
        match line.split(is_space).find(|word| !word.is_empty()) {
            Some(sha) => Ok(sha.to_owned()),
            None => Err("origin has no main branch".into()),
        }
    }

    fn show(&mut self, sha: &str, path: &str) -> Result<Option<String>, String> {
        let result = self.host.run("git", &["show", &format!("{sha}:{path}")])?;
        Ok((result.code == 0).then_some(result.stdout))
    }

    /// Every `required-checks` job succeeded in each trusted main run for `sha`.
    ///
    /// A preflight copy of Release Policy's required_checks.py, which still
    /// decides at release time: refusing here costs nothing, refusing there costs
    /// the version.
    fn check_required(&mut self, component: &str, workflow: &str, sha: &str) -> Result<(), String> {
        let selectors = required_checks(workflow);
        if selectors.is_empty() {
            return Err(format!(
                "{component}: its release workflow names no required-checks"
            ));
        }
        let listing = self.gh_json(&format!(
            "repos/{REPO}/actions/runs?head_sha={sha}&per_page=100"
        ))?;
        if above(get(&listing, "total_count")?, 100)? {
            return Err(format!(
                "{component}: more than 100 runs for {sha}; check them by hand"
            ));
        }
        let mut runs = Vec::new();
        for run in list(get(&listing, "workflow_runs")?)? {
            if *item(run, "head_sha")? == sha
                && trusted(item(run, "event")?)?
                && *item(run, "head_branch")? == "main"
            {
                runs.push(run);
            }
        }
        let mut jobs: HashMap<String, Vec<Value>> = HashMap::new();
        for (path, job_name) in &selectors {
            let mut matching = Vec::new();
            for run in &runs {
                if *item(run, "path")? == path.as_str() {
                    matching.push(*run);
                }
            }
            if matching.is_empty() {
                return Err(format!(
                    "{component}: no push run of {path} on main for {sha}"
                ));
            }
            for run in matching {
                let id = item(run, "id")?;
                let key = hashable(id)?;
                if !jobs.contains_key(&key) {
                    let endpoint = format!(
                        "repos/{REPO}/actions/runs/{}/jobs?per_page=100",
                        display(id)
                    );
                    let body = self.gh_json(&endpoint)?;
                    let listed = list(get(&body, "jobs")?)?.into_iter().cloned().collect();
                    jobs.insert(key.clone(), listed);
                }
                let mut named = Vec::new();
                for job in &jobs[&key] {
                    if *item(job, "name")? == job_name.as_str() {
                        named.push(job);
                    }
                }
                let selector = format!("{component}: required check '{path}: {job_name}'");
                let url = || item(run, "html_url").map(display);
                if named.len() != 1 {
                    return Err(format!(
                        "{selector} matches {} jobs in {}",
                        named.len(),
                        url()?
                    ));
                }
                let conclusion = get(named[0], "conclusion")?;
                if conclusion.is_none_or(|conclusion| *conclusion != "success") {
                    let state = match conclusion {
                        Some(state) if truthy(state) => Some(state),
                        _ => get(named[0], "status")?,
                    };
                    let state = state.map_or_else(|| "None".into(), display);
                    return Err(format!("{selector} is {state} in {}", url()?));
                }
            }
        }
        Ok(())
    }

    fn check(&mut self, component: &str, sha: &str) -> Result<Plan, String> {
        if !is_component(component) {
            return Err(format!("{} is not a component name", repr(component)));
        }
        let Some(workflow) =
            self.show(sha, &format!(".github/workflows/release-{component}.yml"))?
        else {
            return Err(format!(
                "{component}: no .github/workflows/release-{component}.yml on main"
            ));
        };
        let mut found = None;
        for root in COMPONENT_ROOTS {
            let directory = format!("{root}/{component}");
            if let Some(pyproject) = self.show(sha, &format!("{directory}/pyproject.toml"))? {
                found = Some((directory, pyproject));
                break;
            }
        }
        let Some((directory, pyproject)) = found else {
            return Err(format!(
                "{component}: no pyproject.toml under packages/ or apps/"
            ));
        };
        // Python's tomllib refused a byte order mark.
        if pyproject.starts_with('\u{feff}') {
            return Err(format!(
                "{component}: pyproject.toml is not TOML: it starts with a byte order mark"
            ));
        }
        let pyproject: Value = toml::from_str(&pyproject).map_err(|error| {
            format!(
                "{component}: pyproject.toml is not TOML: {}",
                error.message()
            )
        })?;
        let project = item(&pyproject, "project")?;
        let name = item(project, "name")?;
        if *name != component {
            return Err(format!("{component}: pyproject name is {}", python(name)));
        }
        let version = match item(project, "version")? {
            Value::String(version) => version.clone(),
            other => {
                return Err(format!(
                    "{component}: version {} is not a string",
                    python(other)
                ));
            }
        };
        if !is_version(&version) {
            return Err(format!(
                "{component}: version {} is not MAJOR.MINOR.PATCH",
                repr(&version)
            ));
        }
        let plan = Plan {
            tag: format!("{component}/v{version}"),
            component: component.to_owned(),
            version,
        };
        let notes = self
            .show(sha, &format!("{directory}/RELEASE_NOTES.md"))?
            .unwrap_or_default();
        let heading = format!("# v{}", plan.version);
        if splitlines(&notes).first() != Some(&heading.as_str()) {
            return Err(format!(
                "{component}: RELEASE_NOTES.md must start with '{heading}'"
            ));
        }
        let tag_ref = format!("refs/tags/{}", plan.tag);
        if !self
            .ok("git", &["ls-remote", "origin", &tag_ref])?
            .is_empty()
        {
            return Err(format!(
                "{}: already on GitHub. A pushed tag cannot be deleted or moved, \
                 so release this change under the next version",
                plan.tag
            ));
        }
        if self
            .host
            .run("git", &["rev-parse", "-q", "--verify", &tag_ref])?
            .code
            == 0
        {
            return Err(format!(
                "{}: a local tag that is not on GitHub; inspect it before releasing",
                plan.tag
            ));
        }
        if self
            .gh(&format!("repos/{REPO}/releases/tags/{}", plan.tag))?
            .is_some()
        {
            return Err(format!("{}: a GitHub release already exists", plan.tag));
        }
        match self.host.pypi(component, &plan.version)? {
            200 => return Err(format!("{component} {}: already on PyPI", plan.version)),
            404 => {}
            status => {
                return Err(format!(
                    "{component} {}: PyPI answered HTTP {status}",
                    plan.version
                ));
            }
        }
        self.check_required(component, &workflow, sha)?;
        Ok(plan)
    }

    fn preflight(&mut self, components: &[String]) -> Result<(String, Vec<Plan>), String> {
        let mut repeated: Vec<&str> = components
            .iter()
            .filter(|c| components.iter().filter(|other| other == c).count() > 1)
            .map(String::as_str)
            .collect();
        repeated.sort_unstable();
        repeated.dedup();
        if !repeated.is_empty() {
            return Err(format!("named more than once: {}", repeated.join(", ")));
        }
        let endpoint = format!("repos/{REPO}/immutable-releases");
        let enabled = match self.gh(&endpoint)? {
            Some(body) => get(&json(&endpoint, &body)?, "enabled")? == Some(&Value::Bool(true)),
            None => false,
        };
        if !enabled {
            return Err("release immutability is not enabled for this repository".into());
        }
        let sha = self.main_head()?;
        self.ok("git", &["fetch", "--quiet", "origin", &sha])?;
        let mut plans = Vec::new();
        for component in components {
            plans.push(self.check(component, &sha)?);
        }
        Ok((sha, plans))
    }

    fn wait_for_run(&mut self, plan: &Plan, sha: &str) -> Result<Value, String> {
        let workflow = format!("release-{}.yml", plan.component);
        let endpoint = format!(
            "repos/{REPO}/actions/workflows/{workflow}/runs?branch={}&event=push&per_page=1",
            plan.tag
        );
        for attempt in 0..RUN_START_POLLS {
            let listing = self.gh_json(&endpoint)?;
            if let Some(run) = first(get(&listing, "workflow_runs")?)?
                && *item(run, "head_sha")? == sha
            {
                return Ok(run.clone());
            }
            if attempt + 1 < RUN_START_POLLS {
                self.host.sleep(RUN_START_SECONDS);
            }
        }
        Err(format!(
            "{}: no {workflow} run after {} seconds. Pushing the same tag again changes no ref \
             and starts nothing",
            plan.tag,
            u64::from(RUN_START_POLLS) * RUN_START_SECONDS
        ))
    }

    fn wait_for_success(&mut self, plan: &Plan, run: &Value) -> Result<(), String> {
        for _ in 0..RUN_END_POLLS {
            let endpoint = format!("repos/{REPO}/actions/runs/{}", display(item(run, "id")?));
            let current = self.gh_json(&endpoint)?;
            if get(&current, "status")?.is_some_and(|status| *status == "completed") {
                let conclusion = get(&current, "conclusion")?;
                if conclusion.is_none_or(|conclusion| *conclusion != "success") {
                    let url = display(item(run, "html_url")?);
                    let conclusion = conclusion.map_or_else(|| "None".into(), display);
                    return Err(format!(
                        "{}: release run {url} concluded {conclusion}",
                        plan.tag
                    ));
                }
                return Ok(());
            }
            self.host.sleep(RUN_END_SECONDS);
        }
        let url = display(item(run, "html_url")?);
        Err(format!(
            "{}: release run {url} has not finished; check it",
            plan.tag
        ))
    }

    fn release(&mut self, components: &[String], dry_run: bool) -> Result<(), String> {
        let (sha, plans) = self.preflight(components)?;
        self.say(&format!("main {sha}"));
        for plan in &plans {
            self.say(&format!("  {}", plan.tag));
        }
        if dry_run {
            self.say("dry run: nothing tagged");
            return Ok(());
        }
        for (index, plan) in plans.iter().enumerate() {
            if let Err(error) = self.release_one(plan, &sha) {
                let rest: Vec<&str> = plans[index + 1..]
                    .iter()
                    .map(|plan| plan.tag.as_str())
                    .collect();
                let rest = if rest.is_empty() {
                    "none".into()
                } else {
                    rest.join(", ")
                };
                return Err(format!("{error}; not tagged: {rest}"));
            }
            self.say(&format!("{}: released", plan.tag));
        }
        Ok(())
    }

    fn release_one(&mut self, plan: &Plan, sha: &str) -> Result<(), String> {
        let head = self.main_head()?;
        if head != sha {
            return Err(format!(
                "main moved from {sha} to {head}, so {} was not tagged",
                plan.tag
            ));
        }
        let message = format!("{} v{}", plan.component, plan.version);
        self.ok("git", &["tag", "-a", &plan.tag, "-m", &message, sha])?;
        self.ok(
            "git",
            &["push", "origin", &format!("refs/tags/{}", plan.tag)],
        )?;
        let run = self.wait_for_run(plan, sha)?;
        let url = display(item(&run, "html_url")?);
        self.say(&format!(
            "{}: {url} (keep main frozen until it finishes)",
            plan.tag
        ));
        self.wait_for_success(plan, &run)
    }
}

/// `[a-z0-9]+(?:-[a-z0-9]+)*`.
fn is_component(name: &str) -> bool {
    name.split('-').all(|part| {
        !part.is_empty()
            && part
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
    })
}

/// `(?:0|[1-9][0-9]*)(?:\.(?:0|[1-9][0-9]*)){2}`.
fn is_version(version: &str) -> bool {
    let parts: Vec<&str> = version.split('.').collect();
    parts.len() == 3
        && parts.iter().all(|part| {
            !part.is_empty()
                && part.bytes().all(|b| b.is_ascii_digit())
                && (part.len() == 1 || !part.starts_with('0'))
        })
}

/// Python's truth value of a decoded JSON value.
fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(flag) => *flag,
        Value::Number(number) => number.as_f64() != Some(0.0),
        Value::String(text) => !text.is_empty(),
        Value::Array(items) => !items.is_empty(),
        Value::Object(map) => !map.is_empty(),
    }
}

/// Python's `runs and runs[0]` for `listing.get("workflow_runs", [])`.
fn first(value: Option<&Value>) -> Result<Option<&Value>, String> {
    match value {
        Some(Value::Array(items)) => Ok(items.first()),
        Some(other) if truthy(other) => {
            Err(format!("an answer has {other} where a list was expected"))
        }
        _ => Ok(None),
    }
}

/// A `required-checks: |` block of a release caller, as (workflow path, job name).
fn required_checks(workflow: &str) -> Vec<(String, String)> {
    let lines = splitlines(workflow);
    let Some((start, depth)) = lines
        .iter()
        .enumerate()
        .find(|(_, line)| strip(line) == "required-checks: |")
        .map(|(at, line)| (at, indent(line)))
    else {
        return Vec::new();
    };
    let mut selectors = Vec::new();
    for line in &lines[start + 1..] {
        let selector = strip(line);
        if !selector.is_empty() && indent(line) <= depth {
            break;
        }
        if !selector.is_empty() {
            let (path, job) = selector.split_once(": ").unwrap_or((selector, ""));
            selectors.push((path.to_owned(), job.to_owned()));
        }
    }
    selectors
}

fn json(endpoint: &str, body: &str) -> Result<Value, String> {
    serde_json::from_str(body)
        .map_err(|error| format!("gh api {endpoint} answered something that is not JSON: {error}"))
}

/// Python's `value[key]` on a decoded JSON object.
fn item<'v>(value: &'v Value, key: &str) -> Result<&'v Value, String> {
    get(value, key)?.ok_or_else(|| format!("an answer has no {}", repr(key)))
}

/// Python's `value.get(key)` on a decoded JSON object.
fn get<'v>(value: &'v Value, key: &str) -> Result<Option<&'v Value>, String> {
    match value {
        Value::Object(map) => Ok(map.get(key)),
        _ => Err(format!(
            "an answer is not an object where {} was expected",
            repr(key)
        )),
    }
}

/// The items Python iterated for `value.get(key, [])`; an empty string or
/// object iterates nothing, and anything else that is not a list failed there.
fn list(value: Option<&Value>) -> Result<Vec<&Value>, String> {
    match value {
        None => Ok(Vec::new()),
        Some(Value::Array(items)) => Ok(items.iter().collect()),
        Some(Value::String(text)) if text.is_empty() => Ok(Vec::new()),
        Some(Value::Object(map)) if map.is_empty() => Ok(Vec::new()),
        Some(other) => Err(format!("an answer has {other} where a list was expected")),
    }
}

/// Python's `value > limit` for `listing.get("total_count", 0)`.
fn above(value: Option<&Value>, limit: u64) -> Result<bool, String> {
    match value {
        None => Ok(false),
        Some(Value::Number(number)) => Ok(number.as_f64().is_some_and(|n| n > limit as f64)),
        Some(Value::Bool(_)) => Ok(false),
        Some(other) => Err(format!("an answer has {other} where a count was expected")),
    }
}

/// Python's `event in TRUSTED_EVENTS`: a list or object cannot be looked up.
fn trusted(event: &Value) -> Result<bool, String> {
    match event {
        Value::String(name) => Ok(TRUSTED_EVENTS.contains(&name.as_str())),
        Value::Array(_) | Value::Object(_) => {
            Err(format!("an answer has {event} where an event was expected"))
        }
        _ => Ok(false),
    }
}

/// A run id as a dictionary key; a list or object cannot be one.
fn hashable(id: &Value) -> Result<String, String> {
    match id {
        Value::Array(_) | Value::Object(_) => {
            Err(format!("an answer has {id} where a run id was expected"))
        }
        _ => Ok(id.to_string()),
    }
}

/// Python's `str()` of a decoded JSON value.
fn display(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        other => python(other),
    }
}

/// Python's `repr()` of a decoded JSON value.
fn python(value: &Value) -> String {
    match value {
        Value::Null => "None".into(),
        Value::Bool(true) => "True".into(),
        Value::Bool(false) => "False".into(),
        Value::Number(number) => number.to_string(),
        Value::String(text) => repr(text),
        Value::Array(items) => format!(
            "[{}]",
            items.iter().map(python).collect::<Vec<_>>().join(", ")
        ),
        Value::Object(map) => format!(
            "{{{}}}",
            map.iter()
                .map(|(key, value)| format!("{}: {}", repr(key), python(value)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

/// Python's `repr()` of a string, for the characters an ASCII or Latin-1 name holds.
fn repr(text: &str) -> String {
    let quote = if text.contains('\'') && !text.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut out = String::from(quote);
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c == quote => {
                out.push('\\');
                out.push(c);
            }
            '\0'..='\x1f' | '\x7f'..='\u{a0}' | '\u{ad}' => {
                out.push_str(&format!("\\x{:02x}", c as u32))
            }
            c => out.push(c),
        }
    }
    out.push(quote);
    out
}

/// Python's `str.isspace()`.
fn is_space(c: char) -> bool {
    c.is_whitespace() || ('\x1c'..='\x1f').contains(&c)
}

/// Python's `str.strip()`.
fn strip(text: &str) -> &str {
    text.trim_matches(is_space)
}

/// The width of a line's leading whitespace in characters, as Python counted it.
fn indent(line: &str) -> usize {
    line.chars().count() - line.trim_start_matches(is_space).chars().count()
}

/// Python's `str.splitlines()`.
fn splitlines(text: &str) -> Vec<&str> {
    let mut lines = Vec::new();
    let mut start = 0;
    let mut chars = text.char_indices().peekable();
    while let Some((at, c)) = chars.next() {
        if matches!(
            c,
            '\n' | '\r'
                | '\x0b'
                | '\x0c'
                | '\x1c'
                | '\x1d'
                | '\x1e'
                | '\u{85}'
                | '\u{2028}'
                | '\u{2029}'
        ) {
            lines.push(&text[start..at]);
            start = at + c.len_utf8();
            if c == '\r' && chars.next_if(|&(_, next)| next == '\n').is_some() {
                start += 1;
            }
        }
    }
    if start < text.len() {
        lines.push(&text[start..]);
    }
    lines
}
