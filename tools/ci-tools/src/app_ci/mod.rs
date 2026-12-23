// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! `ci-tools app-ci` selects application checks on pull requests and
//! validates their aggregate results, as `.github/ci/app_ci.py` did:
//!
//! - `select <app>` writes `run=true` or `run=false` for an application's or a
//!   path-filtered workflow's jobs, and for `crates` also ci.yml's crate matrix
//!   and parity lines;
//! - `gate <app> [<app> ...]` holds the jobs in `$RESULTS` to those selections;
//! - `mcp-python-matrix` writes the MCP application's Python test matrix.
//!
//! Exit codes: 0, 1 with one line on stderr, 2 with the usage line.

mod gate;
mod select;

use std::io::Write;
use std::path::Path;

use crate::crates::{Stop, json_object, report};
use crate::package::failed;

pub use gate::check_results;
pub use select::{
    CrateSelection, change_selects, changed_paths, crate_dependencies, path_selected,
    select_crates, should_run, trigger_paths,
};

/// Reads one environment variable.
pub type Env<'a> = &'a dyn Fn(&str) -> Option<String>;

/// The process's environment, with U+FFFD for each byte that is not UTF-8.
pub fn process_env(name: &str) -> Option<String> {
    std::env::var_os(name).map(|value| value.to_string_lossy().into_owned())
}

const USAGE: &str =
    "usage: ci-tools app-ci select <app> | gate <app> [<app> ...] | mcp-python-matrix";

pub const MCP: &str = "aus-accounting-mcp";
pub const CRATES: &str = "crates";

/// The engines each application links by path, which select its checks. Root
/// tests check these lists against the manifests; their required owner runs on
/// every change, including a skipped application.
pub const DEPENDENCIES: [(&str, &[&str]); 2] = [
    // The unreleased native server links these Rust engines by path. The
    // published Python server still takes div7a-loan-review,
    // ato-benchmark-compare, payday-super-checker and gst-review from PyPI, and
    // its tests run the australian-tax-calculators executable built from this
    // commit.
    (
        MCP,
        &[
            "ato-benchmark-compare",
            "australian-tax-calculators",
            "div7a-loan-review",
            "gst-review",
            "lodgment-calendar",
            "payday-super-checker",
        ],
    ),
    // The adapter's trials link these Rust engines by path.
    (
        "lodgeit-calculator-adapter",
        &["australian-tax-calculators", "div7a-loan-review"],
    ),
];
/// Every engine a change can be known to touch.
pub const PACKAGES: [&str; 9] = [
    "ato-benchmark-compare",
    "australian-tax-calculators",
    "div7a-loan-review",
    "gst-review",
    "lodgment-calendar",
    "payday-super-checker",
    "solomons-sword",
    "the-exchequer-tally",
    "the-wip-tally",
];
/// Workflows that select their pull requests' jobs by path (most once filtered
/// the trigger instead). Each one's changes job passes its push trigger paths
/// in CI_PATHS.
pub const PATH_JOBS: [&str; 5] = [
    "aus-accounting-connector",
    "calculators-npm",
    "devcontainer",
    "glama-badges",
    "readme-quick-start",
];
/// Every selection's jobs, by the name its select and gate commands take. The
/// adapter's one job calls ci-rust.yml; ci.yml's crates job selects the jobs
/// that check the crates it lists.
pub const SELECTED_JOBS: [(&str, &[&str]); 8] = [
    (MCP, &["dependency-audit", "lint", "test"]),
    ("lodgeit-calculator-adapter", &["rust"]),
    (
        "aus-accounting-connector",
        &["core", "dependency-audit", "worker"],
    ),
    ("calculators-npm", &["dependency-audit", "package"]),
    ("devcontainer", &["setup"]),
    ("glama-badges", &["check", "dependency-audit", "worker"]),
    ("readme-quick-start", &["server", "trial"]),
    (CRATES, &["rust", "umbrella-parity"]),
];

/// The jobs a selection runs or skips, if it is one.
pub fn jobs(selection: &str) -> Option<&'static [&'static str]> {
    SELECTED_JOBS
        .iter()
        .find(|(name, _)| *name == selection)
        .map(|(_, jobs)| *jobs)
}

/// The job whose outputs hold a selection.
pub fn selector(selection: &str) -> &'static str {
    if selection == CRATES {
        CRATES
    } else {
        "changes"
    }
}

/// The MCP application's rows: always Linux coverage, and for relevant
/// changes the full matrix, with macOS only on the schedule and main pushes.
pub fn mcp_python_matrix(
    event: &str,
    git_ref: &str,
    selected: bool,
) -> Vec<(&'static str, &'static str)> {
    let mut rows = vec![("ubuntu-latest", "3.14")];
    if !selected {
        return rows;
    }
    rows.extend([("ubuntu-latest", "3.15"), ("windows-latest", "3.14")]);
    if event == "schedule" || (event == "push" && git_ref == "refs/heads/main") {
        rows.push(("macos-latest", "3.14"));
    }
    rows
}

/// Runs one subcommand for the checkout at `root`; returns the exit code.
pub fn run(root: &Path, args: &[String], env: Env, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let event = env("GITHUB_EVENT_NAME").unwrap_or_default();
    let lines = match args {
        [command, apps @ ..]
            if command == "gate"
                && !apps.is_empty()
                && apps.iter().all(|app| jobs(app).is_some()) =>
        {
            gate::run(apps, &event, env)
        }
        [command, app] if command == "select" && jobs(app).is_some() => {
            select::run(root, app, &event, env)
        }
        [command] if command == "mcp-python-matrix" => Ok((String::new(), matrix(&event, env))),
        _ => {
            let _ = writeln!(err, "{USAGE}");
            return 2;
        }
    };
    let result = lines.and_then(|(note, lines)| {
        err.write_all(note.as_bytes()).map_err(failed("stderr"))?;
        out.write_all(lines.as_bytes()).map_err(failed("stdout"))
    });
    report(result, err)
}

fn matrix(event: &str, env: Env) -> String {
    let selected = env("CI_APP_SELECTED").as_deref() != Some("false");
    let git_ref = env("GITHUB_REF").unwrap_or_default();
    let rows: Vec<String> = mcp_python_matrix(event, &git_ref, selected)
        .into_iter()
        .map(|(os, python)| {
            json_object(&[("os".into(), os.into()), ("python".into(), python.into())])
        })
        .collect();
    format!("matrix={{\"include\":[{}]}}\n", rows.join(","))
}

/// A refusal printed as the script printed its ValueError.
fn refuse(why: &str) -> Stop {
    Stop::Exit(why.into())
}
