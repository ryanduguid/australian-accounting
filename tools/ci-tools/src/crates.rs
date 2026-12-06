// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! `ci-tools rust-crates` lists the repository's Rust crates for the CI
//! matrices, as `.github/ci/rust_crates.py` did, writing 3 lines for
//! `$GITHUB_OUTPUT`:
//!
//! - `ci-matrix`: the ci-rust.yml include list (package, root, binary, smoke and
//!   candidate archive inputs) of every crate except those whose own workflow
//!   calls ci-rust.yml (`[package.metadata.ci] workflow`), for ci.yml;
//! - `parity`: the artefact names, as a brace pattern, of au-accounting and the
//!   engines it links by path;
//! - `parity-count`: how many native commands that pattern unpacks.
//!
//! Every packages/*/Cargo.toml and apps/*/Cargo.toml is a crate CI checks; the
//! manifests are the only list, so adding a crate edits no workflow. CI smokes
//! one command per crate: its one `[[bin]]` name, or the crate name from
//! src/main.rs. A crate with more commands names the one CI smokes in
//! `[package.metadata.ci] binary`; one with more and no choice, or with none,
//! stops the listing. Its smoke arguments are `[package.metadata.ci] smoke`, or
//! `--api-help`; `candidate-test` names an ignored test run on its archive. The
//! optional extra-binaries, extra-examples and candidate-files lists name what
//! the archive includes alongside the primary command. `windows-coverage = true`
//! also measures and uploads the crate's Windows run, for a crate with
//! cfg(windows) lines.
//!
//! Exit codes: 0 with the 3 lines on stdout, 1 with one line on stderr.

use std::io::Write;
use std::path::Path;

use toml::{Table, Value};

/// The umbrella command, which links the engines by path.
pub const UMBRELLA: &str = "apps/au-accounting";

/// One crate's ci-rust.yml inputs, in the order the matrix gives them.
pub type Row = Vec<(String, String)>;

/// Why the listing stopped: the script's own refusal, printed as it is, or
/// input the script failed on with a traceback.
#[derive(Debug, PartialEq)]
pub enum Stop {
    Exit(String),
    Failed(String),
}

/// Writes the 3 output lines for the checkout at `root`; returns the exit code.
pub fn run(root: &Path, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let lines = (|| {
        let mut parity = linked(root)?;
        parity.push("au-accounting".into());
        let include = crates(root, true)?;
        Ok::<_, Stop>(format!(
            "ci-matrix={{\"include\":[{}]}}\nparity={{{}}}\nparity-count={}\n",
            include
                .iter()
                .map(|row| json_object(row))
                .collect::<Vec<_>>()
                .join(","),
            parity.join(","),
            parity.len()
        ))
    })()
    .and_then(|lines| {
        out.write_all(lines.as_bytes())
            .map_err(|e| Stop::Failed(format!("stdout: {e}")))
    });
    report(lines, err)
}

/// Prints a stop on stderr as the script did (its own message, or one line in
/// place of a traceback) and gives the exit code.
pub(crate) fn report(result: Result<(), Stop>, err: &mut dyn Write) -> u8 {
    let line = match result {
        Ok(()) => return 0,
        Err(Stop::Exit(why)) => why,
        Err(Stop::Failed(why)) => format!("ci-tools: {why}"),
    };
    // A closed stream has nowhere left to report to; the exit code still says it.
    let _ = writeln!(err, "{line}");
    1
}

/// Every crate, or with `ci_yml` only those no workflow of their own calls.
pub fn crates(root: &Path, ci_yml: bool) -> Result<Vec<Row>, Stop> {
    let mut found = Vec::new();
    let empty = Table::new();
    for (parent, name) in manifests(root) {
        let where_ = format!("{parent}/{name}/Cargo.toml");
        let dir = root.join(parent).join(&name);
        let data = read_toml(&dir.join("Cargo.toml"), &where_)?;
        let ci = ci_table(&data, &name, &where_)?.unwrap_or(&empty);
        let binary = binary(&data, ci, &dir, &name, &where_)?;
        if ci_yml && ci.contains_key("workflow") {
            continue;
        }
        found.push(row(ci, name, parent, binary, &where_)?);
    }
    if found.is_empty() {
        return Err(Stop::Exit(
            "No Rust crates found; run from a checkout with packages/ and apps/".into(),
        ));
    }
    Ok(found)
}

/// Each packages/* and apps/* folder with a Cargo.toml, in pathlib's order.
fn manifests(root: &Path) -> Vec<(&'static str, String)> {
    let mut manifests = Vec::new();
    for parent in ["packages", "apps"] {
        for entry in std::fs::read_dir(root.join(parent))
            .into_iter()
            .flatten()
            .flatten()
        {
            let name = entry.file_name().to_string_lossy().into_owned();
            if entry.path().join("Cargo.toml").symlink_metadata().is_ok() {
                manifests.push((parent, name));
            }
        }
    }
    // pathlib sorted the paths part by part.
    manifests.sort_by(|a, b| (a.0 != "apps", &a.1).cmp(&(b.0 != "apps", &b.1)));
    manifests
}

/// The manifest's `[package.metadata.ci]` table, once its package is named as
/// its folder.
fn ci_table<'a>(data: &'a Table, name: &str, where_: &str) -> Result<Option<&'a Table>, Stop> {
    let package = table(data.get("package"), where_, "package")?;
    // ci-rust.yml uses one input as both the directory and the crate name.
    if package.get("name").and_then(Value::as_str) != Some(name) {
        return Err(Stop::Exit(format!(
            "{where_}: the crate must be named as its directory"
        )));
    }
    let ci = match package.get("metadata") {
        None => None,
        Some(metadata) => table(Some(metadata), where_, "package.metadata")?.get("ci"),
    };
    match ci {
        None => Ok(None),
        ci => table(ci, where_, "package.metadata.ci").map(Some),
    }
}

/// The one command CI smokes for the crate.
fn binary(data: &Table, ci: &Table, dir: &Path, name: &str, where_: &str) -> Result<String, Stop> {
    let mut names = Vec::new();
    for bin in data.get("bin").map_or(Ok(&Vec::new()), |bins| {
        bins.as_array().ok_or_else(|| wrong(where_, "bin"))
    })? {
        names.push(text(bin.get("name"), where_, "[[bin]] name")?);
    }
    if names.is_empty() && dir.join("src/main.rs").is_file() {
        names.push(name.to_owned());
    }
    let more = format!("{where_}: ci-rust.yml smokes one command; this crate builds more");
    if !ci.contains_key("binary") && dir.join("src/bin").exists() {
        return Err(Stop::Exit(more));
    }
    if let Some(binary) = ci.get("binary") {
        if !names.iter().any(|name| binary.as_str() == Some(name)) {
            return Err(Stop::Exit(format!(
                "{where_}: [package.metadata.ci] binary is not one of its [[bin]] names"
            )));
        }
        names = vec![binary.as_str().unwrap_or_default().to_owned()];
    }
    if names.len() > 1 {
        return Err(Stop::Exit(more));
    }
    names.pop().ok_or_else(|| {
        Stop::Exit(format!(
            "{where_}: ci-rust.yml smokes a command; this crate builds none"
        ))
    })
}

/// The crate's ci-rust.yml inputs.
fn row(ci: &Table, name: String, parent: &str, binary: String, where_: &str) -> Result<Row, Stop> {
    let setting = |key: &str, default: &str| match ci.get(key) {
        None => Ok(default.to_owned()),
        value => text(value, where_, &format!("[package.metadata.ci] {key}")),
    };
    let list = |key: &str| match ci.get(key) {
        None => Ok(String::new()),
        Some(value) => joined(value).ok_or_else(|| wrong(where_, key)),
    };
    let windows = ci.get("windows-coverage").is_some_and(truthy);
    Ok(vec![
        ("package".into(), name),
        ("root".into(), parent.into()),
        ("binary".into(), binary),
        ("smoke".into(), setting("smoke", "--api-help")?),
        ("candidate-test".into(), setting("candidate-test", "")?),
        ("extra-binaries".into(), list("extra-binaries")?),
        ("extra-examples".into(), list("extra-examples")?),
        ("candidate-files".into(), list("candidate-files")?),
        ("windows-coverage".into(), windows.to_string()),
    ])
}

/// The crates au-accounting links by path, by their package names.
pub fn linked(root: &Path) -> Result<Vec<String>, Stop> {
    let where_ = format!("{UMBRELLA}/Cargo.toml");
    let data = read_toml(&root.join(&where_), &where_)?;
    let mut found = Vec::new();
    for (name, spec) in table(data.get("dependencies"), &where_, "dependencies")? {
        // An artefact is named after the crate, which a renamed dependency gives as package.
        if let Some(spec) = spec.as_table()
            && spec.contains_key("path")
        {
            let package = spec.get("package").map_or(Ok(name.clone()), |package| {
                text(Some(package), &where_, "package")
            })?;
            found.push(package);
        }
    }
    found.sort();
    Ok(found)
}

fn read_toml(path: &Path, where_: &str) -> Result<Table, Stop> {
    let text = std::fs::read_to_string(path).map_err(|e| Stop::Failed(format!("{where_}: {e}")))?;
    toml::from_str(&text).map_err(|e| Stop::Failed(format!("{where_}: {}", e.message())))
}

fn wrong(where_: &str, key: &str) -> Stop {
    Stop::Failed(format!("{where_}: {key} is not of the type CI reads"))
}

fn table<'a>(value: Option<&'a Value>, where_: &str, key: &str) -> Result<&'a Table, Stop> {
    value
        .and_then(Value::as_table)
        .ok_or_else(|| wrong(where_, key))
}

fn text(value: Option<&Value>, where_: &str, key: &str) -> Result<String, Stop> {
    value
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| wrong(where_, key))
}

/// `" ".join(value)`: a list of strings, or a string's characters.
fn joined(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.chars().map(String::from).collect::<Vec<_>>().join(" ")),
        Value::Array(items) => items
            .iter()
            .map(|item| item.as_str().map(str::to_owned))
            .collect::<Option<Vec<_>>>()
            .map(|items| items.join(" ")),
        _ => None,
    }
}

/// Python's truth value of a TOML value.
fn truthy(value: &Value) -> bool {
    match value {
        Value::Boolean(on) => *on,
        Value::Integer(number) => *number != 0,
        Value::Float(number) => *number != 0.0,
        Value::String(text) => !text.is_empty(),
        Value::Array(items) => !items.is_empty(),
        Value::Table(table) => !table.is_empty(),
        Value::Datetime(_) => true,
    }
}

/// A row as Python's compact `json.dumps` wrote it.
pub(crate) fn json_object(row: &[(String, String)]) -> String {
    let fields: Vec<String> = row
        .iter()
        .map(|(key, value)| format!("{}:{}", json_string(key), json_string(value)))
        .collect();
    format!("{{{}}}", fields.join(","))
}

/// A string as Python's `json.dumps` wrote it, with `ensure_ascii`.
pub(crate) fn json_string(text: &str) -> String {
    let mut found = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => found.push_str("\\\""),
            '\\' => found.push_str("\\\\"),
            '\n' => found.push_str("\\n"),
            '\r' => found.push_str("\\r"),
            '\t' => found.push_str("\\t"),
            '\u{8}' => found.push_str("\\b"),
            '\u{c}' => found.push_str("\\f"),
            ' '..='~' => found.push(c),
            _ => {
                let mut units = [0; 2];
                for unit in c.encode_utf16(&mut units) {
                    found.push_str(&format!("\\u{unit:04x}"));
                }
            }
        }
    }
    found.push('"');
    found
}
