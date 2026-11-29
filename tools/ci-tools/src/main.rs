// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use std::io::{stderr, stdout};
use std::path::Path;
use std::process::ExitCode;

fn main() -> ExitCode {
    // The arguments only choose a table and a date; nothing is authorised by them.
    // nosemgrep: rust.lang.security.args.args
    let args: Vec<String> = std::env::args().skip(1).collect();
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
