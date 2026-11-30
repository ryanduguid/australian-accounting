// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use std::io::{stderr, stdout};
use std::path::Path;
use std::process::ExitCode;

use ci_tools::release::{self, PYPI, System};

fn main() -> ExitCode {
    // The arguments only choose a table, a date or the components to release;
    // the release checks every one before it tags anything.
    // nosemgrep: rust.lang.security.args.args, rust.lang.security.args-os.args-os
    let args: Vec<String> = std::env::args_os()
        .skip(1)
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
