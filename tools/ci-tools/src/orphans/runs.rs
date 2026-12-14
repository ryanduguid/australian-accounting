// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! What pytest, cargo and npm run from a step's directory.

use super::*;

impl Check<'_> {
    /// The pytest settings of the pyproject.toml in base, refused outside the grammar.
    pub(super) fn pytest_config(&self, where_: &str, base: &str) -> Result<toml::Table, Stop> {
        let directory = self.root.join(base);
        let pyproject = directory.join("pyproject.toml");
        let mut table = None;
        if pyproject.is_file() {
            let label = format!("{base}/pyproject.toml");
            let text = read_text(&pyproject, &label)?;
            let data: toml::Table =
                toml::from_str(&text).map_err(|e| failed(format!("{label}: {}", e.message())))?;
            table = data
                .get("tool")
                .and_then(|tool| tool.get("pytest"))
                .cloned();
        }
        // pytest reads PYTEST_FIRST before pyproject.toml. Without them or a pytest
        // table (an empty [tool.pytest] counts as none), it reads tox.ini, setup.cfg
        // or a parent directory's settings.
        let first = PYTEST_FIRST
            .iter()
            .any(|name| directory.join(name).is_file());
        let table = match table {
            Some(Value::Table(table)) if !first && !table.is_empty() => table,
            _ => {
                return Err(Stop::Unreadable(format!(
                    "{where_}: pytest in {base} must read its pyproject.toml's pytest table"
                )));
            }
        };
        let config = match table.get("ini_options") {
            Some(options) if table.len() == 1 => options.as_table().ok_or_else(|| {
                failed(format!(
                    "{where_}: pytest's ini_options in {base} is not a table"
                ))
            })?,
            _ => &table,
        }
        .clone();
        if let Some(unknown) = config
            .keys()
            .filter(|key| !PYTEST_SETTINGS.contains(&key.as_str()))
            .min()
        {
            return Err(Stop::Unreadable(format!(
                "{where_}: pytest setting {} is outside the step grammar",
                repr(unknown)
            )));
        }
        Ok(config)
    }

    /// The files pytest collects from base: those under its testpaths that its
    /// python_files match and it reaches. It takes no paths, so every argument is
    /// an option.
    pub(super) fn pytest_runs(
        &self,
        where_: &str,
        base: &str,
        arguments: &str,
        addopts: &str,
    ) -> Result<BTreeSet<String>, Stop> {
        let config = self.pytest_config(where_, base)?;
        let listed = |key: &str, default: &[&str]| listed(&config, key, default, where_, base);
        let from_env = env_options(where_, addopts)?;
        let mut options: Vec<String> = py_split(arguments).into_iter().map(String::from).collect();
        options.extend(listed("addopts", &[])?);
        options.extend(from_env);
        check_options(where_, &options)?;
        let patterns = listed("python_files", &PYTEST_FILES)?;
        // pytest matches a pattern with a separator against the whole path.
        if let Some(pattern) = patterns
            .iter()
            .find(|pattern| pattern.contains(['/', '\\']))
        {
            return Err(Stop::Unreadable(format!(
                "{where_}: python_files pattern {} is outside the step grammar",
                repr(pattern)
            )));
        }
        let roots: Vec<String> = listed("testpaths", &["."])?
            .iter()
            .map(|path| join(base, path))
            .collect();
        let tracked: BTreeSet<&str> = self.files.iter().map(String::as_str).collect();
        Ok(self
            .files
            .iter()
            .filter(|path| {
                roots.iter().any(|root| inside(path, root))
                    && patterns
                        .iter()
                        .any(|pattern| fnmatch(basename(path), pattern))
                    && collected(path, base, &tracked)
            })
            .cloned()
            .collect())
    }

    /// The targets a step's commands run from its working directory.
    pub(super) fn runs(
        &self,
        where_: &str,
        directory: &str,
        found: &[Command],
        addopts: &str,
        depth: usize,
    ) -> Result<BTreeSet<String>, Stop> {
        if directory.contains("${{") {
            return Err(Stop::Unreadable(format!(
                "{where_}: cannot resolve the working directory {}",
                repr(directory)
            )));
        }
        let base = normpath(directory);
        let mut run = BTreeSet::new();
        for command in found {
            match command {
                Command::Pytest(arguments) => {
                    run.extend(self.pytest_runs(where_, &base, arguments, addopts)?)
                }
                Command::Npm(script) => {
                    run.extend(self.npm_runs(
                        where_,
                        directory,
                        &base,
                        script.as_deref().unwrap_or("test"),
                        addopts,
                        depth,
                    )?);
                }
                other => run.extend(direct_runs(other, &base)),
            }
        }
        Ok(run)
    }

    /// The scripts of the package.json in base; none without one.
    pub(super) fn npm_scripts(
        &self,
        base: &str,
    ) -> Result<serde_json::Map<String, serde_json::Value>, Stop> {
        let package = self.root.join(base).join("package.json");
        if !package.is_file() {
            return Ok(serde_json::Map::new());
        }
        let label = format!("{base}/package.json");
        let data: serde_json::Value = serde_json::from_str(&read_text(&package, &label)?)
            .map_err(|e| failed(format!("{label}: {e}")))?;
        let object = data
            .as_object()
            .ok_or_else(|| failed(format!("{label}: not an object")))?;
        object.get("scripts").map_or_else(
            || Ok(serde_json::Map::new()),
            |found| {
                found
                    .as_object()
                    .cloned()
                    .ok_or_else(|| failed(format!("{label}: scripts is not an object")))
            },
        )
    }

    pub(super) fn npm_runs(
        &self,
        where_: &str,
        directory: &str,
        base: &str,
        name: &str,
        addopts: &str,
        depth: usize,
    ) -> Result<BTreeSet<String>, Stop> {
        let scripts = self.npm_scripts(base)?;
        // npm runs preNAME before NAME and postNAME after it.
        for hook in [format!("pre{name}"), format!("post{name}")] {
            if scripts.contains_key(&hook) {
                return Err(Stop::Unreadable(format!(
                    "{where_}: npm script {} is outside the step grammar",
                    repr(&hook)
                )));
            }
        }
        let Some(script) = scripts.get(name).and_then(serde_json::Value::as_str) else {
            return Ok(BTreeSet::new());
        };
        if !TESTS.is_match(script) {
            return Ok(BTreeSet::new());
        }
        // npm's shell does not stop at a failing command, so a script is one command.
        let unsplit = script.chars().any(|c| is_space(c) && c != ' ' && c != '\t');
        let single = if unsplit {
            None
        } else {
            as_command(&py_split(script).join(" "))
        };
        let Some(single) = single else {
            return Err(Stop::Unreadable(format!(
                "{where_}: npm script {} {} is outside the step grammar (one command)",
                repr(name),
                repr(script)
            )));
        };
        if depth >= DEPTH {
            return Err(failed(format!(
                "{where_}: npm script {} runs itself",
                repr(name)
            )));
        }
        self.runs(where_, directory, &[single], addopts, depth + 1)
    }
}

/// A pytest setting that lists entries, or `default` without it.
fn listed(
    config: &toml::Table,
    key: &str,
    default: &[&str],
    where_: &str,
    base: &str,
) -> Result<Vec<String>, Stop> {
    match config.get(key) {
        None => Ok(default.iter().map(|value| (*value).to_owned()).collect()),
        // The ini form separates entries with spaces.
        Some(Value::String(text)) => Ok(py_split(text).into_iter().map(String::from).collect()),
        Some(value) => value
            .as_array()
            .and_then(|values| {
                values
                    .iter()
                    .map(|value| value.as_str().map(String::from))
                    .collect()
            })
            .ok_or_else(|| {
                failed(format!(
                    "{where_}: pytest setting {key} in {base} is not text"
                ))
            }),
    }
}

pub(super) fn inside(path: &str, directory: &str) -> bool {
    directory == "."
        || path == directory
        || path
            .strip_prefix(directory)
            .is_some_and(|rest| rest.starts_with('/'))
}

/// Whether pytest reaches a file from base: no directory on the way is one
/// that PYTEST_SKIPPED names (in any case, as on Windows) or a virtual
/// environment, which holds pyvenv.cfg or conda-meta/history.
pub(super) fn collected(path: &str, base: &str, tracked: &BTreeSet<&str>) -> bool {
    let relative = relpath(path, base);
    let parts: Vec<&str> = relative.split('/').collect();
    for index in 1..parts.len() {
        let directory = join(base, &parts[..index].join("/"));
        let part = parts[index - 1].to_lowercase();
        if PYTEST_SKIPPED
            .iter()
            .any(|name| fnmatch(&part, &name.to_lowercase()))
        {
            return false;
        }
        if tracked.contains(format!("{directory}/pyvenv.cfg").as_str())
            || tracked.contains(format!("{directory}/conda-meta/history").as_str())
        {
            return false;
        }
    }
    true
}
