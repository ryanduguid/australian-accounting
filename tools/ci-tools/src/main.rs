// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use std::ffi::OsString;
use std::io::{stderr, stdout};
use std::path::Path;
use std::process::ExitCode;

use ci_tools::release::{self, PYPI, System};

fn main() -> ExitCode {
    // The arguments only choose a table, a date, the components to release, or
    // the archive to wrap and where the wheel goes; each command checks them
    // before it acts.
    // nosemgrep: rust.lang.security.args.args, rust.lang.security.args-os.args-os
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    if let Some((command, rest)) = args.split_first()
        && command == "calculators-wheel"
    {
        return ExitCode::from(ci_tools::wheel::run(rest, &mut stdout(), &mut stderr()));
    }
    let args: Vec<String> = args
        .iter()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    if let Some(("release", rest)) = args
        .split_first()
        .map(|(first, rest)| (first.as_str(), rest))
    {
        let mut host = System { pypi: PYPI.into() };
        return ExitCode::from(release::run(rest, &mut host, &mut stdout(), &mut stderr()));
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let today = chrono::Local::now().date_naive();
    ExitCode::from(ci_tools::run(
        &args,
        &root,
        today,
        &mut stdout(),
        &mut stderr(),
    ))
}
