// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! What a component must satisfy before it is tagged.

use std::collections::HashMap;

use serde_json::Value;

use super::python::{
    above, display, get, hashable, indent, item, list, python, repr, splitlines, strip, trusted,
    truthy,
};
use super::{COMPONENT_ROOTS, Plan, REPO, Releaser};

impl Releaser<'_> {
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
        let runs = trusted_runs(&listing, sha)?;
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
            let selector = format!("{component}: required check '{path}: {job_name}'");
            for run in matching {
                self.check_job(&selector, job_name, run, &mut jobs)?;
            }
        }
        Ok(())
    }

    /// The one job named `job_name` in `run` succeeded; `jobs` caches each run's jobs.
    fn check_job(
        &mut self,
        selector: &str,
        job_name: &str,
        run: &Value,
        jobs: &mut HashMap<String, Vec<Value>>,
    ) -> Result<(), String> {
        let id = item(run, "id")?;
        let key = hashable(id)?;
        if !jobs.contains_key(&key) {
            let endpoint = format!(
                "repos/{REPO}/actions/runs/{}/jobs?per_page=100",
                display(id)
            );
            let mut body = self.gh_json(&endpoint)?;
            let mut listed = Vec::new();
            for next in 2.. {
                let page = list(get(&body, "jobs")?)?;
                listed.extend(page.iter().copied().cloned());
                if page.len() < 100 {
                    break;
                }
                body = self.gh_json(&format!("{endpoint}&page={next}"))?;
            }
            jobs.insert(key.clone(), listed);
        }
        let mut named = Vec::new();
        for job in &jobs[&key] {
            if *item(job, "name")? == job_name {
                named.push(job);
            }
        }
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
        Ok(())
    }

    pub(super) fn check(&mut self, component: &str, sha: &str) -> Result<Plan, String> {
        if !crate::package::package_name(component) {
            return Err(format!("{} is not a component name", repr(component)));
        }
        let Some(workflow) =
            self.show(sha, &format!(".github/workflows/release-{component}.yml"))?
        else {
            return Err(format!(
                "{component}: no .github/workflows/release-{component}.yml on main"
            ));
        };
        let (directory, pyproject) = self.pyproject(component, sha)?;
        let plan = plan(component, &pyproject)?;
        self.check_notes(&directory, &plan, sha)?;
        self.check_unreleased(&plan)?;
        self.check_required(component, &workflow, sha)?;
        Ok(plan)
    }

    /// The component's directory and its parsed pyproject.toml.
    fn pyproject(&mut self, component: &str, sha: &str) -> Result<(String, Value), String> {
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
        let pyproject: toml::Value = toml::from_str(&pyproject).map_err(|error| {
            format!(
                "{component}: pyproject.toml is not TOML: {}",
                error.message()
            )
        })?;
        if beyond_python(&pyproject) {
            return Err(format!(
                "{component}: pyproject.toml is not TOML: it holds a date-time Python cannot hold"
            ));
        }
        let pyproject = serde_json::to_value(pyproject).unwrap_or_default(); // TOML always has a JSON form
        Ok((directory, pyproject))
    }

    fn check_notes(&mut self, directory: &str, plan: &Plan, sha: &str) -> Result<(), String> {
        let notes = self
            .show(sha, &format!("{directory}/RELEASE_NOTES.md"))?
            .unwrap_or_default();
        let heading = format!("# v{}", plan.version);
        if splitlines(&notes).first() != Some(&heading.as_str()) {
            return Err(format!(
                "{}: RELEASE_NOTES.md must start with '{heading}'",
                plan.component
            ));
        }
        Ok(())
    }

    /// Neither a tag, a GitHub release nor a PyPI release of the version exists.
    fn check_unreleased(&mut self, plan: &Plan) -> Result<(), String> {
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
        match self.host.pypi(&plan.component, &plan.version)? {
            200 => Err(format!(
                "{} {}: already on PyPI",
                plan.component, plan.version
            )),
            404 => Ok(()),
            status => Err(format!(
                "{} {}: PyPI answered HTTP {status}",
                plan.component, plan.version
            )),
        }
    }
}

/// A date-time `datetime` cannot hold: year 0000 or second 60, which TOML allows
/// and Python's `tomllib` refused.
fn beyond_python(value: &toml::Value) -> bool {
    match value {
        toml::Value::Datetime(at) => {
            at.date.is_some_and(|date| date.year == 0)
                || at.time.is_some_and(|time| time.second == Some(60))
        }
        toml::Value::Array(items) => items.iter().any(beyond_python),
        toml::Value::Table(table) => table.values().any(beyond_python),
        _ => false,
    }
}

/// The name and version a pyproject must hold for `component`.
fn plan(component: &str, pyproject: &Value) -> Result<Plan, String> {
    let project = item(pyproject, "project")?;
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
    Ok(Plan {
        tag: format!("{component}/v{version}"),
        component: component.to_owned(),
        version,
    })
}

/// The runs of `main` at `sha` that execute the workflow committed there.
fn trusted_runs<'v>(listing: &'v Value, sha: &str) -> Result<Vec<&'v Value>, String> {
    let mut runs = Vec::new();
    for run in list(get(listing, "workflow_runs")?)? {
        if *item(run, "head_sha")? == sha
            && trusted(item(run, "event")?)?
            && *item(run, "head_branch")? == "main"
        {
            runs.push(run);
        }
    }
    Ok(runs)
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
