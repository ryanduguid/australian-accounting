// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! `app-ci gate`: selected jobs must succeed and unselected ones must skip.

use std::collections::HashMap;

use serde_json::{Map, Value};

use super::{CRATES, Env, MCP, jobs, refuse, selector};
use crate::crates::Stop;

const INVALID: &str = "Invalid application selection";

pub(super) fn run(apps: &[String], event: &str, env: Env) -> Result<(String, String), Stop> {
    let raw = env("RESULTS").unwrap_or_default();
    let results: Value = serde_json::from_str(&raw).map_err(|error| refuse(&error.to_string()))?;
    check_results(&results, event, apps)?;
    Ok((String::new(), String::new()))
}

fn text<'a>(object: Option<&'a Map<String, Value>>, key: &str) -> Option<&'a str> {
    object
        .and_then(|object| object.get(key))
        .and_then(Value::as_str)
}

/// Holds `results` (the gate job's `toJSON(needs)`) to each selection in
/// `apps`: its jobs succeed when it ran them and skip when it did not, and
/// every other job succeeds.
pub fn check_results(results: &Value, event: &str, apps: &[String]) -> Result<(), Stop> {
    let results = results
        .as_object()
        .ok_or_else(|| refuse("Job results must be an object"))?;
    let mut expected: HashMap<&str, &str> = HashMap::new();
    for app in apps {
        expect(results, event, app, &mut expected)?;
    }
    let failed: Vec<&str> = results
        .iter()
        .filter(|(name, job)| {
            let wanted = expected.get(name.as_str()).copied().unwrap_or("success");
            job.get("result").and_then(Value::as_str) != Some(wanted)
        })
        .map(|(name, _)| name.as_str())
        .collect();
    if failed.is_empty() {
        return Ok(());
    }
    Err(Stop::Exit(format!(
        "Jobs did not satisfy application selection: {}",
        failed.join(", ")
    )))
}

/// Records what one selection expects of its jobs, once its own outputs hold.
fn expect<'a>(
    results: &Map<String, Value>,
    event: &str,
    app: &str,
    expected: &mut HashMap<&'a str, &'a str>,
) -> Result<(), Stop> {
    let changes = results.get(selector(app)).and_then(Value::as_object);
    if text(changes, "result") != Some("success") {
        return Err(refuse("Application selection did not succeed"));
    }
    let outputs = changes
        .and_then(|changes| changes.get("outputs"))
        .and_then(Value::as_object);
    let run = selection(text(outputs, "run"), event)?;
    let app_jobs = jobs(app).unwrap_or_default();
    if !app_jobs.iter().all(|job| results.contains_key(*job)) {
        return Err(refuse("Missing application job results"));
    }
    expected.extend(app_jobs.iter().map(|job| (*job, outcome(run))));
    if app == MCP {
        expected.insert("test", "success");
    } else if app == CRATES {
        let parity_run = selection(text(outputs, "parity-run"), event)?;
        if !run && parity_run {
            return Err(refuse(INVALID));
        }
        expected.insert("umbrella-parity", outcome(parity_run));
    }
    Ok(())
}

/// A `run` output: "true" or "false", and only "true" off a pull request.
fn selection(value: Option<&str>, event: &str) -> Result<bool, Stop> {
    match value {
        Some("true") => Ok(true),
        Some("false") if event == "pull_request" => Ok(false),
        _ => Err(refuse(INVALID)),
    }
}

fn outcome(run: bool) -> &'static str {
    if run { "success" } else { "skipped" }
}
