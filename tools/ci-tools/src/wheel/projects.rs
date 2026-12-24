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
    /// Its folder in the repository.
    directory: &'static str,
    summary: &'static str,
    homepage: &'static str,
    /// What the page says after the command: the program's use and what became
    /// of the Python package.
    notes: &'static str,
}

pub(super) static PROJECTS: [Project; 2] = [
    Project {
        name: "australian-tax-calculators",
        binary: "australian-tax-calculators",
        directory: "packages/australian-tax-calculators",
        summary: "Bounded Australian tax calculation worksheets with explicit scope and sources",
        homepage: "https://duguid.com.au/tools/australian-tax-ai-agents/",
        notes: "Each worksheet is a subcommand that reads one JSON object on stdin and writes one
JSON result on stdout, with its amounts, scope exclusions, official source URLs and
engine version. It makes no network calls and writes no files.

Versions 0.2.0 and earlier were a Python package with an `austaxcalc` import API.",
    },
    Project {
        name: "aus-accounting-mcp",
        binary: "aus-accounting-mcp",
        directory: "apps/aus-accounting-mcp",
        summary: "Local MCP server of Australian accounting tools, with 181 bounded tax and super worksheets",
        homepage: "https://duguid.com.au/tools/australian-tax-ai-agents/",
        notes:
            "An MCP client such as Claude Desktop or Claude Code starts the command and talks to it
over stdio. With uv, set the client to run `uvx aus-accounting-mcp@1.0.0`. The server
needs no API key and makes no network calls. It writes no files unless you start it with
`--audit-log PATH`. Your AI assistant's provider still receives the inputs and results of
each tool call.

Versions 0.17.2 and earlier are a Python package. A client that names one keeps running
it, so change the version to move. The worksheets are part of this program, so remove
`--with australian-tax-calculators`, if you added it. Version 1.0.0 is the last on PyPI;
later releases are on GitHub.",
    },
];

/// The wheel's METADATA. It names no platform, as PyPI shows one page for all of a
/// release's wheels.
pub(super) fn metadata(project: &Project, version: &str) -> String {
    let Project {
        name,
        directory,
        summary,
        homepage,
        ..
    } = project;
    let source = format!("{REPOSITORY}/tree/main/{directory}");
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
Project-URL: Source, {source}
Project-URL: Release, {release}
Description-Content-Type: text/markdown

{page}"
    )
}

fn release(name: &str, version: &str) -> String {
    format!("{REPOSITORY}/releases/tag/{name}/v{version}")
}

/// Which platforms have a wheel, why to pin the version and what to use elsewhere.
fn platforms(name: &str, version: &str) -> String {
    format!(
        "There are wheels for Windows, macOS (10.12 or later on x86-64, 11 or later on ARM64)
and Linux, each on x86-64 and ARM64. Keep the `=={version}`: on any other platform, or
with a 32-bit Python, a plain `pip install {name}` can install an old
Python version without a warning. There, build from source."
    )
}

/// The project's page on PyPI.
fn page(project: &Project, version: &str) -> String {
    let Project {
        name,
        binary,
        directory,
        summary,
        notes,
        ..
    } = project;
    let (release, platforms) = (release(name, version), platforms(name, version));
    format!(
        "# {name}

{summary}.

This package contains the Rust program, not Python code. It installs one command,
`{binary}`. Install it with pip, or run it with uvx without installing it:

```sh
pip install {name}=={version}
uvx --from {name}=={version} {binary} --version
```

{notes}

Each wheel holds, unchanged, one executable attested in the GitHub release
[{name}/v{version}]({release}).
{platforms}

The [README]({REPOSITORY}/tree/main/{directory})
gives the inputs, limits and build.
"
    )
}
