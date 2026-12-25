// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use std::ffi::OsString;
use std::io::{stderr, stdin, stdout};
use std::path::Path;
use std::process::ExitCode;

use ci_tools::release::{self, PYPI, System};

fn main() -> ExitCode {
    // The arguments only choose a table, a date, the components to release, or
    // the archive to wrap, its digests and where the wheel goes; each command checks them
    // before it acts.
    // nosemgrep: rust.lang.security.args.args, rust.lang.security.args-os.args-os
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    if let Some((command, rest)) = args.split_first()
        && command == "release-wheel"
    {
        return ExitCode::from(ci_tools::wheel::run(rest, &mut stdout(), &mut stderr()));
    }
    let args: Vec<String> = args
        .iter()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    ExitCode::from(dispatch(&args, &root))
}

/// Runs the command `args` name for the checkout at `root`; returns its exit code.
fn dispatch(args: &[String], root: &Path) -> u8 {
    let (out, err) = (&mut stdout(), &mut stderr());
    match args.split_first() {
        Some((command, rest)) if command == "app-ci" => {
            ci_tools::app_ci::run(root, rest, &ci_tools::app_ci::process_env, out, err)
        }
        Some((command, rest)) if command == "select-package" => {
            ci_tools::package::run(root, rest, &mut stdin(), out, err)
        }
        // Like the script it replaces, orphan-tests takes no arguments and ignores any given.
        Some((command, _)) if command == "orphan-tests" => ci_tools::orphans::run(root, out, err),
        Some((command, rest)) if command == "release" => {
            release::run(rest, &mut System { pypi: PYPI.into() }, out, err)
        }
        Some((command, rest)) if command == "sync-rates" => {
            ci_tools::sync_rates::run(root, rest, out, err)
        }
        Some((command, rest)) if command == "indexation-drift" => {
            let ctx = ci_tools::indexation_drift::DriftContext {
                default_today: chrono::Local::now().date_naive(),
                fetcher: &ci_tools::indexation_drift::LiveFetcher,
            };
            ci_tools::indexation_drift::run(root, rest, &ctx, out, err)
        }
        Some((command, rest)) if command == "portfolio-drift" => {
            let ctx = ci_tools::indexation_drift::DriftContext {
                default_today: chrono::Local::now().date_naive(),
                fetcher: &ci_tools::indexation_drift::LiveFetcher,
            };
            ci_tools::portfolio_drift::run(root, rest, &ctx, out, err)
        }
        _ => ci_tools::run(args, root, chrono::Local::now().date_naive(), out, err),
    }
}
