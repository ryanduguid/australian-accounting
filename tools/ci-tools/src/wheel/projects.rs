// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! The projects whose released executables go to PyPI, and each one's page there.

const REPOSITORY: &str = "https://github.com/ryanduguid/australian-accounting";

pub(super) struct Project {
    /// The release tag's prefix, the archives' prefix and the PyPI project.
    pub name: &'static str,
    /// The executable in the archives, which is the command the wheel installs.
    pub binary: &'static str,
    summary: &'static str,
    homepage: &'static str,
    /// What the page says after the command: the program's use and what became
    /// of the Python package.
    notes: &'static str,
    /// The last Python version on PyPI, for a project that PyPI gets no more of.
    retired: Option<&'static str>,
}

pub(super) const PROJECTS: [Project; 9] = [
    Project {
        name: "australian-tax-calculators",
        binary: "australian-tax-calculators",
        summary: "Bounded Australian tax calculation worksheets with explicit scope and sources",
        homepage: "https://duguid.com.au/tools/australian-tax-ai-agents/",
        notes: "Each worksheet is a subcommand that reads one JSON object on stdin and writes one
JSON result on stdout, with its amounts, scope exclusions, official source URLs and
engine version. It makes no network calls and writes no files.

Versions 0.2.0 and earlier were a Python package with an `austaxcalc` import API.",
        retired: None,
    },
    Project {
        name: "payday-super-checker",
        binary: "payday-super-check",
        summary: "Experimental review aid for Australian payday-super deadlines and SG charge estimates",
        homepage: "https://duguid.com.au/tools/payday-super/",
        notes: "The command has the same name as in 0.2.3 and takes every option it took.
`--events` is new. The Python modules (`paydaysuper`) are gone:
`payday-super-check --api-help` lists the JSON subcommands that replace them.

Paydays that turn on 28 September, 3 November, 24 December or 31 December 2026 are
now `UNKNOWN`, where 0.2.3 could say `LATE` or `UNPAID`. `import` no longer takes a
remittance date from Xero's Super Payment Date column, and exits 2 when that leaves
the date blank. The interest table runs to 31 March 2027 (0.2.3's ends on
31 December 2026). Later rates come only with newer versions on crates.io and
GitHub Releases.",
        retired: Some("0.2.3"),
    },
    Project {
        name: "gst-review",
        binary: "gst-review",
        summary: "Review aids for Australian GST coding and BAS-to-ledger reconciliation",
        homepage: "https://github.com/ryanduguid/australian-accounting/tree/main/packages/gst-review",
        notes: "The command is new: 0.1.0 was a Python library without one. The Python modules
(`gstreview`) are gone. `gst-review review-coding` and `gst-review reconcile-bas`
replace `review_coding` and `reconcile_bas`. Each reads one JSON object on stdin.",
        retired: Some("0.1.0"),
    },
    Project {
        name: "the-exchequer-tally",
        binary: "the-exchequer-tally",
        summary: "Corporate tax, franking ledger and Division 203 benchmark review aids",
        homepage: "https://github.com/ryanduguid/australian-accounting/tree/main/packages/the-exchequer-tally",
        notes: "The command has the same name and options as in 0.2.0. The Python modules
(`edwinnixon`) are gone: `the-exchequer-tally --api-help` lists the JSON
subcommands that replace them.",
        retired: Some("0.2.0"),
    },
    Project {
        name: "the-wip-tally",
        binary: "wip-tally",
        summary: "Deterministic AASB 15 construction WIP schedule and practitioner review pack",
        homepage: "https://github.com/ryanduguid/australian-accounting/tree/main/packages/the-wip-tally",
        notes: "The command has the same name and options as in 0.2.0. The Python modules
(`wiptally`) are gone: `wip-tally --api-help` lists the JSON subcommands that
replace them.",
        retired: Some("0.2.0"),
    },
    Project {
        name: "lodgment-calendar",
        binary: "lodgment-calendar",
        summary: "Cited Australian lodgment program dates with explicit unknown facts",
        homepage: "https://github.com/ryanduguid/australian-accounting/tree/main/packages/lodgment-calendar",
        notes: "The command is new: 0.2.0 was a Python library without one. The Python modules
(`lodgmentcalendar`) are gone. `lodgment-calendar due-dates` and
`lodgment-calendar to-ics` replace `due_dates` and `to_ics`. Each reads one JSON
object on stdin.",
        retired: Some("0.2.0"),
    },
    Project {
        name: "div7a-loan-review",
        binary: "div7a-loan-review",
        summary: "Experimental review aid for ITAA 1936 Division 7A complying loan terms and minimum yearly repayments",
        homepage: "https://github.com/ryanduguid/australian-accounting/tree/main/packages/div7a-loan-review",
        notes: "The command has the same name and options as in 0.3.2. `myr` and `review` now
refuse a remaining term longer than the loan's facts allow, from which 0.3.2 worked
too low a repayment, and exit 2. The Python modules (`div7aloan`) are gone:
`div7a-loan-review --api-help` lists the JSON subcommands that replace them.",
        retired: Some("0.3.2"),
    },
    Project {
        name: "ato-benchmark-compare",
        binary: "ato-benchmark-compare",
        summary: "Compare profit and loss figures against the ATO small business benchmarks",
        homepage: "https://github.com/ryanduguid/australian-accounting/tree/main/packages/ato-benchmark-compare",
        notes: "The command has the same name and options as in 0.2.2. The Python modules
(`atobenchmark`) are gone: `ato-benchmark-compare --api-help` lists the JSON
subcommands that replace them.",
        retired: Some("0.2.2"),
    },
    Project {
        name: "solomons-sword",
        binary: "solomons-sword",
        summary: "Division 6 trust allocation, s 100A risk zoning and s 99B review aids",
        homepage: "https://github.com/ryanduguid/australian-accounting/tree/main/packages/solomons-sword",
        notes: "The command has the same name and options as in 0.3.2. The Python modules
(`louisgoldberg`) are gone: `solomons-sword --api-help` lists the JSON subcommands
that replace them.",
        retired: Some("0.3.2"),
    },
];

/// The wheel's METADATA. It names no platform, as PyPI shows one page for all of a
/// release's wheels.
pub(super) fn metadata(project: &Project, version: &str) -> String {
    let Project {
        name,
        summary,
        homepage,
        ..
    } = project;
    let release = release(name, version);
    let page = page(project, version);
    format!(
        "Metadata-Version: 2.4
Name: {name}
Version: {version}
Summary: {summary}
Author: Ryan Duguid
License-Expression: AGPL-3.0-or-later
License-File: LICENSE
License-File: NOTICE
Classifier: Environment :: Console
Classifier: Intended Audience :: Financial and Insurance Industry
Classifier: Operating System :: MacOS
Classifier: Operating System :: Microsoft :: Windows
Classifier: Operating System :: POSIX :: Linux
Classifier: Programming Language :: Rust
Classifier: Topic :: Office/Business :: Financial :: Accounting
Project-URL: Homepage, {homepage}
Project-URL: Source, {REPOSITORY}/tree/main/packages/{name}
Project-URL: Release, {release}
Description-Content-Type: text/markdown

{page}"
    )
}

fn release(name: &str, version: &str) -> String {
    format!("{REPOSITORY}/releases/tag/{name}/v{version}")
}

/// Which platforms have a wheel, why to pin the version and what to use elsewhere.
fn platforms(project: &Project, version: &str) -> String {
    let name = project.name;
    let elsewhere = match project.retired {
        Some(_) => format!("use `cargo install --locked {name}` or build from source"),
        None => "build from source".to_owned(),
    };
    format!(
        "There are wheels for Windows, macOS (10.12 or later on x86-64, 11 or later on ARM64)
and Linux, each on x86-64 and ARM64. Keep the `=={version}`: on any other platform, or
with a 32-bit Python, a plain `pip install {name}` can install an old
Python version without a warning. There, {elsewhere}."
    )
}

/// The project's page on PyPI.
fn page(project: &Project, version: &str) -> String {
    let Project {
        name,
        binary,
        summary,
        notes,
        ..
    } = project;
    let (release, platforms) = (release(name, version), platforms(project, version));
    let (moved, old) = match project.retired {
        Some(python) => (
            format!(
                "**This is the final PyPI release of `{name}`.** New versions are on
[crates.io](https://crates.io/crates/{name}) and the
[GitHub releases page]({REPOSITORY}/releases).

"
            ),
            format!(
                "\n\nCode that imports the Python modules must pin `{name}=={python}`,
which gets no more fixes."
            ),
        ),
        None => Default::default(),
    };
    format!(
        "# {name}

{moved}{summary}.

This package contains the Rust program, not Python code. It installs one command,
`{binary}`. Install it with pip, or run it with uvx without installing it:

```sh
pip install {name}=={version}
uvx --from {name}=={version} {binary} --version
```

{notes}{old}

Each wheel holds, unchanged, one executable attested in the GitHub release
[{name}/v{version}]({release}).
{platforms}

The [README]({REPOSITORY}/tree/main/packages/{name})
gives the inputs, limits and build.
"
    )
}
