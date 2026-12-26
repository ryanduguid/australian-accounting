// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! The step grammar: the commands a test step may run.

use super::*;

// Python's \s also takes the separators U+001C to U+001F.
pub(super) const PLAIN: &str = r"[\w+=:./-]+";
pub(super) const VARIABLE: &str = r#""(?:[\w+=:./-]|\$[A-Za-z_]\w*)+""#;
pub(super) const CARGO: &str = r"cargo(?: \+[\w.-]+)?";
/// A path or name, which an option cannot pass for.
pub(super) const NAME: &str = r"[\w.][\w./-]*";

pub(super) fn whole(pattern: &str) -> Regex {
    Regex::new(&format!(r"\A(?:{pattern})\z")).expect("a valid pattern")
}

pub(super) static EXPRESSION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\$\{\{[\s\x1C-\x1F]*(inputs|matrix)\.([\w-]+)[\s\x1C-\x1F]*\}\}")
        .expect("a valid pattern")
});
pub(super) static WORDS: LazyLock<Regex> = LazyLock::new(|| whole(r"[\w.-]+"));
/// The step grammar. TESTS finds the steps that name a test runner.
pub(super) static TESTS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"\bcargo[\s\x1C-\x1F]+(?:\+[^\s\x1C-\x1F]+[\s\x1C-\x1F]+)?(?:test|nextest|llvm-cov|fuzz)\b",
        r"|\bpytest\b|\bunittest\b|\bnpm[\s\x1C-\x1F]+(?:test|run)\b|\bnode\b.*--test\b",
    ))
    .expect("a valid pattern")
});
pub(super) static CAPTURE: LazyLock<Regex> = LazyLock::new(|| {
    whole(&format!(
        r#"[a-z_]+="\$\(jq(?: {PLAIN}| {VARIABLE}| '[^']*')*\)""#
    ))
});
pub(super) static OTHER: LazyLock<Regex> = LazyLock::new(|| {
    whole(&format!(
        r"(?:cargo (?:build|clippy|fmt|llvm-cov report)|rustup target add|node {PLAIN}\.mjs)(?: {PLAIN}| {VARIABLE})*"
    ))
});
pub(super) static CARGO_TEST: LazyLock<Regex> = LazyLock::new(|| {
    whole(&format!(
        r"{CARGO} test(?: --locked| --release| --features {NAME}| --manifest-path (?P<manifest>{NAME}))*(?P<part> --test {NAME} -- --ignored --nocapture| --doc)?"
    ))
});
pub(super) static CARGO_NEXTEST: LazyLock<Regex> = LazyLock::new(|| {
    whole(&format!(
        r"{CARGO} nextest run(?: --locked| --all-targets| --no-fail-fast| --features {NAME}| --manifest-path (?P<manifest>{NAME}))*"
    ))
});
pub(super) static LLVM_COV: LazyLock<Regex> = LazyLock::new(|| {
    whole(&format!(
        r#"{CARGO} llvm-cov(?: nextest)?(?: --locked| --all-targets| --no-fail-fast| --fail-under-lines (?:\d+|"\$[a-z_]+"))*"#
    ))
});
pub(super) static FUZZ: LazyLock<Regex> = LazyLock::new(|| {
    whole(&format!(
        r"{CARGO} fuzz run(?: --target {NAME})? {NAME}(?: {NAME})?(?: --(?: -\w+=\d+)+)?"
    ))
});
pub(super) static PYTEST: LazyLock<Regex> = LazyLock::new(|| {
    whole(&format!(
        r"uv run(?: --locked| --extra {NAME}| --group {NAME})* pytest(?P<arguments>(?: {PLAIN})*)"
    ))
});
pub(super) static PYTEST_OPTION: LazyLock<Regex> = LazyLock::new(|| {
    whole(
        r"-q|--cov(?:=[\w.-]+)?|--cov-branch|--cov-report=[\w.:-]+|--numprocesses=(?:auto|logical|[1-9]\d*)|--dist=(?:load|loadscope|loadfile|loadgroup|worksteal)",
    )
});
/// A comparison is true or false, so this yields the options or nothing.
pub(super) static ADDOPTS: LazyLock<Regex> =
    LazyLock::new(|| whole(r"\$\{\{ (?:[\w.-]+ == '[^']*' && )+'(?P<options>[^']*)' \|\| '' \}\}"));
pub(super) static UNITTEST: LazyLock<Regex> = LazyLock::new(|| {
    whole(&format!(
        r"python -m unittest(?: -v)?(?P<files>(?: {NAME}\.py)+)"
    ))
});
pub(super) static NODE: LazyLock<Regex> = LazyLock::new(|| {
    whole(&format!(
        r"node --test(?: --test-concurrency=\d+| --experimental-test-coverage| --test-reporter=lcov| --test-reporter-destination={NAME}| --test-coverage-include={NAME}| --test-coverage-lines=\d+)*(?P<files>(?: {NAME}\.test\.[cm]?js)+)"
    ))
});
pub(super) static NPM: LazyLock<Regex> =
    LazyLock::new(|| whole(r"npm (?:test|run (?P<script>[\w:-]+))"));
/// The condition grammar.
pub(super) static BOUND: LazyLock<Regex> = LazyLock::new(|| {
    whole(
        r"(?P<name>inputs\.[\w-]+|runner\.os|needs\.[\w-]+\.result) (?P<op>==|!=) '(?P<value>[^']*)'",
    )
});
pub(super) static OUTPUT: LazyLock<Regex> = LazyLock::new(|| {
    whole(r"(?P<name>needs\.(?P<job>[\w-]+)\.outputs\.[\w-]+) == '(?P<value>[^']*)'")
});
pub(super) static CHOICE: LazyLock<Regex> = LazyLock::new(|| whole(r"\( ?(.*?) ?\)"));
/// A quoted literal, whose spaces count, or whitespace outside one.
pub(super) static LITERAL_OR_SPACE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"('[^']*')|[\s\x1C-\x1F]+").expect("a valid pattern"));
pub(super) static KEY: LazyLock<Regex> = LazyLock::new(|| {
    whole(r#"(?P<key>[\w-][\w.-]*|"[^"]*"|'[^']*'):(?:[ \t]+(?P<rest>[^ \t].*)?)?"#)
});
pub(super) static QUOTED: LazyLock<Regex> =
    LazyLock::new(|| whole(r#"("(?:[^"\\]|\\.)*"|'(?:[^']|'')*')[ \t]*(?:#.*)?"#));

/// A test command a step runs.
pub(super) enum Command {
    Cargo {
        manifest: Option<String>,
        part: bool,
    },
    Coverage,
    Fuzz,
    Pytest(String),
    Files(String),
    Npm(Option<String>),
}

pub(super) fn as_command(line: &str) -> Option<Command> {
    if let Some(found) = CARGO_TEST.captures(line) {
        let manifest = found.name("manifest").map(|path| path.as_str().to_owned());
        return Some(Command::Cargo {
            manifest,
            part: found.name("part").is_some(),
        });
    }
    if let Some(found) = CARGO_NEXTEST.captures(line) {
        let manifest = found.name("manifest").map(|path| path.as_str().to_owned());
        return Some(Command::Cargo {
            manifest,
            part: false,
        });
    }
    if LLVM_COV.is_match(line) {
        return Some(Command::Coverage);
    }
    if FUZZ.is_match(line) {
        return Some(Command::Fuzz);
    }
    if let Some(found) = PYTEST.captures(line) {
        return Some(Command::Pytest(found["arguments"].to_owned()));
    }
    if let Some(found) = UNITTEST.captures(line).or_else(|| NODE.captures(line)) {
        return Some(Command::Files(found["files"].to_owned()));
    }
    NPM.captures(line)
        .map(|found| Command::Npm(found.name("script").map(|name| name.as_str().to_owned())))
}

/// A script's test commands, read a line at a time once bash has deleted
/// each backslash-newline. Each line must fit the step grammar.
pub(super) fn commands(where_: &str, script: &str) -> Result<Vec<Command>, Stop> {
    let mut found = Vec::new();
    for line in splitlines(&script.replace("\\\n", "")) {
        let line = py_split(line).join(" ");
        if line.is_empty()
            || line.starts_with('#')
            || CAPTURE.is_match(&line)
            || OTHER.is_match(&line)
        {
            continue;
        }
        let command = as_command(&line).ok_or_else(|| {
            Stop::Unreadable(format!(
                "{where_}: {} is outside the step grammar",
                repr(&line)
            ))
        })?;
        found.push(command);
    }
    Ok(found)
}

/// The targets a command runs that reads no file to know them.
pub(super) fn direct_runs(command: &Command, base: &str) -> Vec<String> {
    match command {
        Command::Cargo {
            manifest,
            part: false,
        } => vec![manifest.as_ref().map_or_else(
            || base.to_owned(),
            |manifest| dirname(&join(base, manifest)),
        )],
        Command::Coverage => vec![base.to_owned()],
        Command::Fuzz => vec![join(base, "fuzz")],
        Command::Files(files) => py_split(files)
            .into_iter()
            .map(|path| join(base, path))
            .collect(),
        _ => Vec::new(),
    }
}

/// The arguments PYTEST_ADDOPTS gives, refused outside the grammar.
pub(super) fn env_options(where_: &str, addopts: &str) -> Result<Vec<String>, Stop> {
    let mut addopts = addopts.to_owned();
    if addopts.contains("${{") {
        let joined = py_split(&addopts).join(" ");
        let expression = ADDOPTS.captures(&joined).ok_or_else(|| {
            Stop::Unreadable(format!(
                "{where_}: PYTEST_ADDOPTS {} is outside the step grammar",
                repr(&addopts)
            ))
        })?;
        addopts = expression["options"].to_owned();
    }
    Ok(py_split(&addopts).into_iter().map(String::from).collect())
}

/// Refuse a pytest argument, from the step, the addopts setting or
/// PYTEST_ADDOPTS, outside the grammar.
pub(super) fn check_options(where_: &str, options: &[String]) -> Result<(), Stop> {
    if let Some(argument) = options
        .iter()
        .find(|argument| !PYTEST_OPTION.is_match(argument))
    {
        return Err(Stop::Unreadable(format!(
            "{where_}: pytest argument {} is outside the step grammar",
            repr(argument)
        )));
    }
    Ok(())
}
