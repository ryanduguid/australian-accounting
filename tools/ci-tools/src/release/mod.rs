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

use std::io::Write;
use std::process::{Command, Stdio};
use std::time::Duration;

use serde_json::Value;

mod args;
mod check;
pub(crate) mod python;

use args::{HELP, Parsed, USAGE, parse};
use python::{display, first, get, is_space, item, json, repr, strip};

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
