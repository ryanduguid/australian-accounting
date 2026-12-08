// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! The crate listing behind `app-ci select crates`, with the crate lister's cases from
//! tests/test_rust_engine.py and the refusals of manifests CI cannot read.

use std::path::Path;
use std::process::Command;

use ci_tools::app_ci::PACKAGES;
use ci_tools::crates::{self, Stop};
use tempfile::TempDir;

const ENGINE: &str = "[package]\nname = \"engine\"\n";

fn write(root: &Path, path: &str, text: &str) {
    let path = root.join(path);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

/// A checkout holding packages/engine with this manifest and these sources.
fn engine(manifest: &str, sources: &[&str]) -> TempDir {
    let scratch = TempDir::new().unwrap();
    for source in sources {
        write(scratch.path(), &format!("packages/engine/{source}"), "");
    }
    write(scratch.path(), "packages/engine/Cargo.toml", manifest);
    scratch
}

fn listed(manifest: &str, sources: &[&str]) -> Result<Vec<Vec<(String, String)>>, Stop> {
    crates::crates(engine(manifest, sources).path(), true)
}

/// `app-ci select crates` off a pull request, which lists every crate.
fn select(root: &Path, out: &mut dyn std::io::Write, err: &mut dyn std::io::Write) -> u8 {
    let args = ["select".to_owned(), "crates".to_owned()];
    ci_tools::app_ci::run(root, &args, &|_| None, out, err)
}

/// Exit code, stdout and stderr of the crate selection on `root`.
fn run(root: &Path) -> (u8, String, String) {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = select(root, &mut out, &mut err);
    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

#[test]
fn the_crate_lister_rejects_what_ci_rust_cannot_check() {
    let cases = [
        (
            "renamed",
            "[package]\nname = \"other\"\n".to_owned(),
            vec!["src/main.rs"],
            "the crate must be named as its directory",
        ),
        (
            "two commands",
            format!("{ENGINE}[[bin]]\nname = \"a\"\n[[bin]]\nname = \"b\"\n"),
            vec!["src/main.rs"],
            "this crate builds more",
        ),
        (
            "an implicit second command",
            ENGINE.to_owned(),
            vec!["src/main.rs", "src/bin/extra.rs"],
            "this crate builds more",
        ),
        (
            "no command",
            ENGINE.to_owned(),
            vec!["src/lib.rs"],
            "this crate builds none",
        ),
        (
            "a chosen command it does not build",
            format!(
                "{ENGINE}[package.metadata.ci]\nbinary = \"c\"\n[[bin]]\nname = \"a\"\n[[bin]]\nname = \"b\"\n"
            ),
            vec!["src/main.rs"],
            "binary is not one of its [[bin]] names",
        ),
    ];
    for (case, manifest, sources, why) in cases {
        match listed(&manifest, &sources) {
            Err(Stop::Exit(message)) => {
                assert!(
                    message.starts_with("packages/engine/Cargo.toml: "),
                    "{case}: {message}"
                );
                assert!(message.ends_with(why), "{case}: {message}");
            }
            other => panic!("{case}: {other:?}"),
        }
    }
    let empty = TempDir::new().unwrap();
    assert_eq!(
        crates::crates(empty.path(), false),
        Err(Stop::Exit(
            "No Rust crates found; run from a checkout with packages/ and apps/".into()
        ))
    );
}

#[test]
fn the_crate_lister_takes_the_chosen_command_of_several() {
    let manifest = format!(
        "{ENGINE}[package.metadata.ci]\nbinary = \"a\"\n[[bin]]\nname = \"a\"\npath = \"src/main.rs\"\n[[bin]]\nname = \"b\"\npath = \"src/bin/b.rs\"\n"
    );
    let found = listed(&manifest, &["src/bin/b.rs"]).unwrap();
    assert_eq!(found[0][2], ("binary".into(), "a".into()));
}

#[test]
fn parity_names_a_renamed_dependency_by_its_crate() {
    let scratch = TempDir::new().unwrap();
    write(
        scratch.path(),
        "apps/au-accounting/Cargo.toml",
        "[package]\nname = \"au-accounting\"\n[dependencies]\nserde_json = \"1\"\n\
         gst = { path = \"../../packages/gst-review\", package = \"gst-review\" }\n\
         wip = { path = \"../../packages/the-wip-tally\" }\n",
    );
    assert_eq!(
        crates::linked(scratch.path()).unwrap(),
        ["gst-review", "wip"]
    );
}

#[test]
fn the_rows_hold_each_input_in_the_scripts_order_and_form() {
    let scratch = engine(
        &format!(
            "{ENGINE}[package.metadata.ci]\nsmoke = \"validate\"\ncandidate-test = \"t\"\n\
             extra-binaries = [\"x\", \"y\"]\nextra-examples = \"ab\"\nwindows-coverage = true\n"
        ),
        &["src/main.rs"],
    );
    write(
        scratch.path(),
        "apps/own/Cargo.toml",
        "[package]\nname = \"own\"\n[package.metadata.ci]\nworkflow = \"own.yml\"\n",
    );
    write(scratch.path(), "apps/own/src/main.rs", "");
    write(
        scratch.path(),
        "apps/au-accounting/Cargo.toml",
        "[package]\nname = \"au-accounting\"\n[dependencies]\nengine = { path = \"../../packages/engine\" }\n",
    );
    write(scratch.path(), "apps/au-accounting/src/main.rs", "");
    // A directory without a manifest is no crate.
    std::fs::create_dir_all(scratch.path().join("apps/empty")).unwrap();
    let all: Vec<String> = crates::crates(scratch.path(), false)
        .unwrap()
        .iter()
        .map(|row| row[0].1.clone())
        .collect();
    // pathlib sorted apps/ before packages/.
    assert_eq!(all, ["au-accounting", "own", "engine"]);
    let (code, out, err) = run(scratch.path());
    assert_eq!(
        (code, err.as_str()),
        (
            0,
            "Crate checks: selected 2 crate(s): au-accounting, engine\n"
        )
    );
    assert_eq!(
        out,
        "run=true\nparity-run=true\nci-matrix={\"include\":[\
         {\"package\":\"au-accounting\",\"root\":\"apps\",\"binary\":\"au-accounting\",\"smoke\":\"--api-help\",\"candidate-test\":\"\",\
         \"extra-binaries\":\"\",\"extra-examples\":\"\",\"candidate-files\":\"\",\"windows-coverage\":\"false\"},\
         {\"package\":\"engine\",\"root\":\"packages\",\"binary\":\"engine\",\"smoke\":\"validate\",\"candidate-test\":\"t\",\
         \"extra-binaries\":\"x y\",\"extra-examples\":\"a b\",\"candidate-files\":\"\",\"windows-coverage\":\"true\"}]}\n\
         parity={engine,au-accounting}\nparity-count=2\nparity-engines=\n"
    );
}

#[test]
fn windows_coverage_takes_python_truth() {
    for (value, wanted) in [
        ("false", "false"),
        ("1", "true"),
        ("0", "false"),
        ("0.5", "true"),
        ("0.0", "false"),
        ("\"\"", "false"),
        ("\"no\"", "true"),
        ("[]", "false"),
        ("[1]", "true"),
        ("{}", "false"),
        ("{ a = 1 }", "true"),
        ("1979-05-27", "true"),
    ] {
        let found = listed(
            &format!("{ENGINE}[package.metadata.ci]\nwindows-coverage = {value}\n"),
            &["src/main.rs"],
        )
        .unwrap();
        assert_eq!(found[0][8].1, wanted, "{value}");
    }
}

#[test]
fn strings_are_written_as_python_json_wrote_them() {
    let found = listed(&format!("{ENGINE}[package.metadata.ci]\nsmoke = \"\\\"\\\\\\n\\r\\t\\b\\f\\u0001\\u007f é 😀\"\n"), &["src/main.rs"]).unwrap();
    assert_eq!(found[0][3].1, "\"\\\n\r\t\u{8}\u{c}\u{1}\u{7f} é 😀");
    let manifest = format!(
        "{ENGINE}[package.metadata.ci]\nsmoke = \"\\\"\\\\\\n\\r\\t\\b\\f\\u0001\\u007f é 😀\"\n"
    );
    let checkout = engine(&manifest, &["src/main.rs"]);
    write(
        checkout.path(),
        "apps/au-accounting/Cargo.toml",
        "[package]\nname = \"au-accounting\"\n[dependencies]\n",
    );
    write(checkout.path(), "apps/au-accounting/src/main.rs", "");
    let (_, out, _) = run(checkout.path());
    // Each character outside ASCII as its UTF-16 escapes, as ensure_ascii writes them.
    let escaped: String = [
        0x22, 0x5c, 0x0a, 0x0d, 0x09, 0x08, 0x0c, 0x01, 0x7f, 0x20, 0xe9, 0x20, 0xd83d, 0xde00,
    ]
    .iter()
    .map(|unit: &u32| match unit {
        0x22 => "\\\"".to_owned(),
        0x5c => "\\\\".to_owned(),
        0x0a => "\\n".to_owned(),
        0x0d => "\\r".to_owned(),
        0x09 => "\\t".to_owned(),
        0x08 => "\\b".to_owned(),
        0x0c => "\\f".to_owned(),
        0x20 => " ".to_owned(),
        unit => format!("{}u{unit:04x}", '\\'),
    })
    .collect();
    assert!(out.contains(&format!("\"smoke\":\"{escaped}\"")), "{out}");
}

#[test]
fn values_of_another_type_are_refused() {
    let wrong = |manifest: &str, key: &str| {
        assert_eq!(
            listed(manifest, &["src/main.rs"]),
            Err(Stop::Failed(format!(
                "packages/engine/Cargo.toml: {key} is not of the type CI reads"
            ))),
            "{manifest}"
        );
    };
    wrong("[project]\n", "package");
    wrong(&format!("{ENGINE}metadata = 1\n"), "package.metadata");
    wrong(
        &format!("{ENGINE}[package.metadata]\nci = 1\n"),
        "package.metadata.ci",
    );
    wrong(&format!("bin = 1\n{ENGINE}"), "bin");
    wrong(&format!("{ENGINE}[[bin]]\nname = 1\n"), "[[bin]] name");
    wrong(
        &format!("{ENGINE}[package.metadata.ci]\nsmoke = 1\n"),
        "[package.metadata.ci] smoke",
    );
    wrong(
        &format!("{ENGINE}[package.metadata.ci]\ncandidate-files = 1\n"),
        "candidate-files",
    );
    wrong(
        &format!("{ENGINE}[package.metadata.ci]\nextra-examples = [1]\n"),
        "extra-examples",
    );
    assert!(
        matches!(listed("[package\n", &[]), Err(Stop::Failed(why)) if why.starts_with("packages/engine/Cargo.toml: "))
    );
}

#[test]
fn the_umbrella_manifest_must_be_readable() {
    let scratch = TempDir::new().unwrap();
    // The crates are listed before the umbrella manifest is read.
    let (code, out, err) = run(scratch.path());
    assert_eq!((code, out.as_str()), (1, ""));
    assert_eq!(
        err,
        "No Rust crates found; run from a checkout with packages/ and apps/\n"
    );
    write(scratch.path(), "packages/engine/Cargo.toml", ENGINE);
    write(scratch.path(), "packages/engine/src/main.rs", "");
    let (code, out, err) = run(scratch.path());
    assert_eq!((code, out.as_str()), (1, ""));
    assert!(
        err.starts_with("ci-tools: apps/au-accounting/Cargo.toml: "),
        "{err}"
    );
    write(
        scratch.path(),
        "apps/au-accounting/Cargo.toml",
        "[package]\nname = \"au-accounting\"\n",
    );
    assert_eq!(
        crates::linked(scratch.path()),
        Err(Stop::Failed(
            "apps/au-accounting/Cargo.toml: dependencies is not of the type CI reads".into()
        ))
    );
    write(
        scratch.path(),
        "apps/au-accounting/Cargo.toml",
        "[package]\nname = \"au-accounting\"\n[dependencies]\ngst = { path = \"x\", package = 1 }\n",
    );
    assert_eq!(
        crates::linked(scratch.path()),
        Err(Stop::Failed(
            "apps/au-accounting/Cargo.toml: package is not of the type CI reads".into()
        ))
    );
    // The listing's own refusal prints as the script printed it, with nothing on stdout.
    write(
        scratch.path(),
        "apps/au-accounting/Cargo.toml",
        "[package]\nname = \"au-accounting\"\n[dependencies]\n",
    );
    let (code, out, err) = run(scratch.path());
    assert_eq!((code, out.as_str()), (1, ""));
    assert_eq!(
        err,
        "apps/au-accounting/Cargo.toml: ci-rust.yml smokes a command; this crate builds none\n"
    );
}

/// A stream that refuses every write.
struct Closed;

impl std::io::Write for Closed {
    fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
        Err(std::io::Error::other("closed"))
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
fn a_closed_stdout_fails() {
    let checkout = engine(ENGINE, &["src/main.rs"]);
    write(
        checkout.path(),
        "apps/au-accounting/Cargo.toml",
        "[package]\nname = \"au-accounting\"\n[dependencies]\n",
    );
    write(checkout.path(), "apps/au-accounting/src/main.rs", "");
    let mut err = Vec::new();
    assert_eq!(select(checkout.path(), &mut Closed, &mut err), 1);
    assert_eq!(
        String::from_utf8(err).unwrap(),
        "Crate checks: selected 2 crate(s): au-accounting, engine\nci-tools: stdout: closed\n"
    );
    // With stderr closed too, the exit code still says it.
    assert_eq!(select(checkout.path(), &mut Vec::new(), &mut Closed), 1);
}

#[test]
fn the_repository_lists_through_the_command() {
    let out = Command::new(env!("CARGO_BIN_EXE_ci-tools"))
        .args(["app-ci", "select", "crates"])
        .env_remove("GITHUB_EVENT_NAME")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    assert!(out.stderr.starts_with(b"Crate checks: selected "));
    let out = String::from_utf8(out.stdout).unwrap();
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines[..2], ["run=true", "parity-run=true"]);
    assert!(
        lines[2].starts_with("ci-matrix={\"include\":[{\"package\":\""),
        "{out}"
    );
    let parity = lines[3]
        .strip_prefix("parity={")
        .unwrap()
        .strip_suffix('}')
        .unwrap();
    assert!(parity.ends_with(",au-accounting"));
    assert_eq!(
        lines[4],
        format!("parity-count={}", parity.split(',').count())
    );
    assert_eq!(lines[5], "parity-engines=");
}

/// A control character would add lines to `$GITHUB_OUTPUT`, where the names go.
#[test]
fn a_linked_name_holding_a_control_character_is_refused() {
    let scratch = TempDir::new().unwrap();
    for (spec, name) in [
        ("\"a\\nrun=false\" = { path = \"x\" }", "\"a\\nrun=false\""),
        ("gst = { path = \"x\", package = \"a\\rb\" }", "\"a\\rb\""),
    ] {
        write(
            scratch.path(),
            "apps/au-accounting/Cargo.toml",
            &format!("[package]\nname = \"au-accounting\"\n[dependencies]\n{spec}\n"),
        );
        assert_eq!(
            crates::linked(scratch.path()),
            Err(Stop::Failed(format!(
                "apps/au-accounting/Cargo.toml: dependency {name} holds a control character"
            )))
        );
    }
}

fn repo() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// One input of a listed crate's row.
fn field<'a>(row: &'a crates::Row, key: &str) -> &'a str {
    &row.iter().find(|(name, _)| name == key).unwrap().1
}

/// CI compares au-accounting with exactly the engines it links: every engine
/// but the Python one.
#[test]
fn umbrella_links_every_engine_by_path() {
    let root = repo();
    let engines: Vec<&str> = PACKAGES
        .into_iter()
        .filter(|package| {
            !root
                .join("packages")
                .join(package)
                .join("pyproject.toml")
                .is_file()
        })
        .collect();
    assert_eq!(crates::linked(&root).unwrap(), engines);
}

/// The Cargo.toml files are the one list of Rust crates, and the rows CI
/// smokes each crate with hold their inputs.
#[test]
fn crate_lists_follow_the_manifests() {
    let root = repo();
    let mut manifests = Vec::new();
    for parent in ["apps", "packages"] {
        for entry in std::fs::read_dir(root.join(parent)).unwrap() {
            let name = entry.unwrap().file_name().into_string().unwrap();
            if root.join(parent).join(&name).join("Cargo.toml").is_file() {
                manifests.push(format!("{parent}/{name}"));
            }
        }
    }
    manifests.sort();
    let all = crates::crates(&root, false).unwrap();
    let listed: Vec<String> = all
        .iter()
        .map(|row| format!("{}/{}", field(row, "root"), field(row, "package")))
        .collect();
    assert_eq!(listed, manifests);
    // A crate with its own caller workflow is checked there, not again in ci.yml.
    let ci_yml = crates::crates(&root, true).unwrap();
    let own: Vec<&str> = all
        .iter()
        .filter(|row| !ci_yml.contains(row))
        .map(|row| field(row, "package"))
        .collect();
    assert_eq!(own, ["lodgeit-calculator-adapter"]);
    let by_name = |name: &str| {
        all.iter()
            .find(|row| field(row, "package") == name)
            .unwrap()
    };
    let keys = [
        "package",
        "root",
        "binary",
        "smoke",
        "candidate-test",
        "extra-binaries",
        "extra-examples",
        "candidate-files",
        "windows-coverage",
    ];
    // Each with no candidate test and no extra binaries, examples or files.
    for (package, parent, binary, smoke, windows) in [
        ("au-tax-rates-data", "packages", "rates", "validate", "true"),
        (
            "au-accounting",
            "apps",
            "au-accounting",
            "--version",
            "false",
        ),
        (
            "lodgeit-calculator-adapter",
            "apps",
            "lodgeit-adapter",
            "contract",
            "false",
        ),
    ] {
        let values = [package, parent, binary, smoke, "", "", "", "", windows];
        let row: crates::Row = keys
            .into_iter()
            .zip(values)
            .map(|(key, value)| (key.to_owned(), value.to_owned()))
            .collect();
        assert_eq!(*by_name(package), row);
    }
    assert_eq!(field(by_name("the-wip-tally"), "binary"), "wip-tally");
    assert_eq!(field(by_name("gst-review"), "smoke"), "--api-help");
}

/// The MCP candidate's archive inputs reach ci.yml's matrix, and the files it
/// names exist.
#[test]
fn mcp_candidate_archive_inputs_reach_ci() {
    let root = repo();
    let rows = crates::crates(&root, true).unwrap();
    let candidate = rows
        .iter()
        .find(|row| field(row, "package") == "aus-accounting-mcp")
        .unwrap();
    for key in [
        "extra-binaries",
        "extra-examples",
        "candidate-files",
        "candidate-test",
    ] {
        assert!(
            !field(candidate, key).is_empty(),
            "MCP candidate has no {key}"
        );
    }
    let words = |key| field(candidate, key).split_whitespace().collect::<Vec<_>>();
    assert_eq!(
        words("extra-binaries"),
        ["aus-accounting-mcp-demo", "aus-accounting-mcp-evaluate"]
    );
    assert_eq!(words("extra-examples"), ["group_review"]);
    assert_eq!(field(candidate, "candidate-test"), "native_candidate");
    for path in words("candidate-files") {
        assert!(root.join(path).is_file(), "{path}");
    }
}
