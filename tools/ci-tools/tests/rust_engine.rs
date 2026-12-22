// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Rust engine manifest, binstall layout, umbrella linkage and Dependabot directory checks.
//!
//! Replaces `tests/test_rust_engine.py`.

mod common;

use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::fs;

const REMOVED_IMPORTS: &[(&str, &str)] = &[
    ("the-exchequer-tally", "edwinnixon"),
    ("solomons-sword", "louisgoldberg"),
    ("the-wip-tally", "wiptally"),
    ("australian-tax-calculators", "austaxcalc"),
    ("div7a-loan-review", "div7aloan"),
    ("ato-benchmark-compare", "atobenchmark"),
    ("payday-super-checker", "paydaysuper"),
    ("gst-review", "gstreview"),
];

const BINARY_RELEASES: &[&str] = &[
    "ato-benchmark-compare",
    "australian-tax-calculators",
    "div7a-loan-review",
    "gst-review",
    "payday-super-checker",
    "solomons-sword",
    "the-exchequer-tally",
    "the-wip-tally",
];

const ALLOWED_DEPENDENCIES: &[&str] = &[
    "num-bigint",
    "num-integer",
    "num-traits",
    "serde_json",
    "jiff",
    "sha2",
];

const DATASETS: &[&str] = &["packages/au-tax-rates-data"];
const NATIVE_CANDIDATES: &[&str] = &["packages/lodgment-calendar", "apps/aus-accounting-mcp"];
const RUST_APPLICATIONS: &[&str] = &["apps/lodgeit-calculator-adapter"];
const BINSTALL_URL_TEMPLATE: &str = concat!(
    "{ repo }/releases/download/{ name }/v{ version }/",
    "{ name }-{ version }-{ target }{ archive-suffix }",
);

fn rust_engines() -> BTreeMap<String, String> {
    let root = common::repo();
    let mut engines = BTreeMap::new();
    for entry in fs::read_dir(root.join("packages")).expect("read packages dir") {
        let dir = entry.expect("packages entry").path();
        if !dir.join("Cargo.toml").is_file() {
            continue;
        }
        let name = dir
            .file_name()
            .expect("package dir name")
            .to_string_lossy()
            .into_owned();
        let rel = format!("packages/{name}");
        if !DATASETS.contains(&rel.as_str()) && !NATIVE_CANDIDATES.contains(&rel.as_str()) {
            engines.insert(rel, name);
        }
    }
    engines
}

fn manifest_dirs(parent: &str, nested: Option<&str>) -> BTreeSet<String> {
    let root = common::repo();
    let mut out = BTreeSet::new();
    for entry in fs::read_dir(root.join(parent)).expect("read component parent dir") {
        let dir = entry.expect("component entry").path();
        let target = match nested {
            Some(sub) => dir.join(sub),
            None => dir.clone(),
        };
        if target.join("Cargo.toml").is_file() {
            let name = dir
                .file_name()
                .expect("component dir name")
                .to_string_lossy();
            let rel = match nested {
                Some(sub) => format!("{parent}/{name}/{sub}"),
                None => format!("{parent}/{name}"),
            };
            out.insert(rel);
        }
    }
    out
}

fn dependabot_directories(ecosystem: &str, text: &str) -> Result<Vec<String>, String> {
    let norm = text.replace("\r\n", "\n");
    let mut directories = Vec::new();
    for entry in norm.split("\n  - ").skip(1) {
        let mut lines = entry.lines();
        let Some(first) = lines.next() else { continue };
        if first.trim() != format!("package-ecosystem: {ecosystem}") {
            continue;
        }
        let mut listing = false;
        for line in lines {
            let value = if line.trim_start().starts_with('#') {
                ""
            } else {
                line.split(" #").next().unwrap_or("").trim()
            };
            if value.is_empty() {
                continue;
            }
            if let Some(dir) = value.strip_prefix("directory:") {
                directories.push(dir.trim().to_owned());
                listing = false;
            } else if value.starts_with("directories:") {
                if value != "directories:" {
                    return Err(format!("unsupported directories value: {line:?}"));
                }
                listing = true;
            } else if listing && line.starts_with("      - ") {
                directories.push(value.strip_prefix("- ").unwrap_or(value).trim().to_owned());
            } else if listing && line.starts_with("      ") {
                return Err(format!("unsupported directories line: {line:?}"));
            } else {
                listing = false;
            }
        }
    }
    Ok(directories)
}

#[test]
fn component_and_root_routing() {
    let root = common::repo();
    let engines = rust_engines();
    let removed: BTreeMap<&str, &str> = REMOVED_IMPORTS.iter().copied().collect();
    let engine_names: BTreeSet<&str> = engines.values().map(String::as_str).collect();
    assert_eq!(
        removed.keys().copied().collect::<BTreeSet<_>>(),
        engine_names
    );
    let pyproject: toml::Table = common::read("pyproject.toml")
        .parse()
        .expect("parse root pyproject.toml");
    let exclude: BTreeSet<&str> = pyproject["tool"]["uv"]["workspace"]["exclude"]
        .as_array()
        .expect("uv workspace exclude array")
        .iter()
        .map(|v| v.as_str().expect("exclude entry string"))
        .collect();
    for (component, name) in &engines {
        let dir = root.join(component);
        let cargo: toml::Table = fs::read_to_string(dir.join("Cargo.toml"))
            .expect("read engine Cargo.toml")
            .parse()
            .expect("parse engine Cargo.toml");
        assert_eq!(
            cargo["package"]["name"].as_str().expect("package name"),
            name
        );
        assert!(!dir.join("pyproject.toml").exists(), "{component}");
        assert!(!dir.join(removed[name.as_str()]).exists(), "{component}");
        assert!(dir.join("src/main.rs").is_file(), "{component}");
        assert!(exclude.contains(component.as_str()), "{component}");
        let deps = cargo["dependencies"]
            .as_table()
            .expect("dependencies table");
        for (dep_name, val) in deps {
            assert!(
                ALLOWED_DEPENDENCIES.contains(&dep_name.as_str()),
                "{component}: {dep_name}"
            );
            if let Some(table) = val.as_table() {
                assert!(!table.contains_key("path"), "{component}: {dep_name}");
            }
        }
    }
}

#[expect(
    clippy::too_many_lines,
    reason = "table-driven Rust engine workflow test"
)]
fn verify_binstall_targets(
    binstall: &toml::Table,
    repo: &str,
    name: &str,
    version: &str,
    binary: &str,
    binary_release: bool,
) {
    let pkg_fmt = binstall["pkg-fmt"].as_str().expect("pkg-fmt string");
    let pkg_url = binstall["pkg-url"].as_str().expect("pkg-url string");
    let bin_dir = binstall["bin-dir"].as_str().expect("bin-dir string");
    for target in [
        "x86_64-unknown-linux-gnu",
        "aarch64-apple-darwin",
        "x86_64-pc-windows-msvc",
    ] {
        let fmt = binstall["overrides"]
            .get(target)
            .and_then(|t| t.get("pkg-fmt"))
            .and_then(toml::Value::as_str)
            .unwrap_or(pkg_fmt);
        let suffix = match fmt {
            "tgz" => {
                if binary_release {
                    ".tar.gz"
                } else {
                    ".tgz"
                }
            }
            "zip" => ".zip",
            other => panic!("unexpected fmt {other}"),
        };
        let ext = if target.ends_with("windows-msvc") {
            ".exe"
        } else {
            ""
        };
        let base = format!("{name}-{version}-{target}");
        let url = pkg_url
            .replace("{ repo }", repo)
            .replace("{ name }", name)
            .replace("{ version }", version)
            .replace("{ target }", target)
            .replace("{ archive-suffix }", suffix);
        assert_eq!(
            url,
            format!("{repo}/releases/download/{name}/v{version}/{base}{suffix}")
        );
        let bin_path = bin_dir
            .replace("{ name }", name)
            .replace("{ version }", version)
            .replace("{ target }", target)
            .replace("{ bin }", binary)
            .replace("{ binary-ext }", ext);
        let folder = if binary_release {
            String::new()
        } else {
            format!("{base}/")
        };
        assert_eq!(bin_path, format!("{folder}{binary}{ext}"));
    }
}

fn verify_binstall_component(component: &str) {
    let cargo: toml::Table = common::read(&format!("{component}/Cargo.toml"))
        .parse()
        .expect("parse component Cargo.toml");
    let pkg = cargo["package"].as_table().expect("package table");
    let name = pkg["name"].as_str().expect("package name");
    let version = pkg["version"].as_str().expect("package version");
    let repo = pkg["repository"].as_str().expect("package repository");
    assert_eq!(repo, "https://github.com/ryanduguid/australian-accounting");
    let binary_release = BINARY_RELEASES.contains(&name);
    let binstall = pkg["metadata"]["binstall"]
        .as_table()
        .expect("binstall metadata table");
    let expected_bin_dir = if binary_release {
        "{ bin }{ binary-ext }"
    } else {
        "{ name }-{ version }-{ target }/{ bin }{ binary-ext }"
    };
    let expected_binstall: toml::Table = toml::from_str(&format!(
        "pkg-url = \"{BINSTALL_URL_TEMPLATE}\"\n\
         bin-dir = \"{expected_bin_dir}\"\n\
         pkg-fmt = \"tgz\"\n\
         [overrides.x86_64-pc-windows-msvc]\n\
         pkg-fmt = \"zip\"\n"
    ))
    .expect("parse expected binstall table");
    assert_eq!(binstall, &expected_binstall, "{component}");
    let binary = cargo
        .get("bin")
        .and_then(toml::Value::as_array)
        .and_then(|arr| arr.first())
        .and_then(|item| item.get("name"))
        .and_then(toml::Value::as_str)
        .unwrap_or(name);
    verify_binstall_targets(binstall, repo, name, version, binary, binary_release);
}

#[test]
fn binstall_metadata_names_the_ci_archive_layout() {
    for component in rust_engines().keys() {
        verify_binstall_component(component);
    }
    verify_binstall_component("apps/au-accounting");
}

#[test]
fn umbrella_links_every_engine_by_path() {
    let cargo: toml::Table = common::read("apps/au-accounting/Cargo.toml")
        .parse()
        .expect("parse apps/au-accounting/Cargo.toml");
    let deps = cargo["dependencies"]
        .as_table()
        .expect("umbrella dependencies table");
    let mut linked = BTreeMap::new();
    for (name, val) in deps {
        if !matches!(name.as_str(), "serde" | "serde_json") {
            let table = val.as_table().expect("engine dependency table");
            assert_eq!(table.len(), 1, "{name}: unexpected extra dependency keys");
            let path = table
                .get("path")
                .and_then(toml::Value::as_str)
                .expect("engine dependency path");
            linked.insert(name.clone(), path.to_owned());
        }
    }
    let expected: BTreeMap<String, String> = rust_engines()
        .into_iter()
        .map(|(comp, name)| (name, format!("../../{comp}")))
        .collect();
    assert_eq!(linked, expected);
    let source = common::read("apps/au-accounting/src/main.rs");
    for name in expected.keys() {
        assert!(
            source.contains(&format!("{}::", name.replace('-', "_"))),
            "{name}"
        );
    }
}

#[test]
fn crate_lists_follow_the_manifests() {
    let mut directories = manifest_dirs("packages", None);
    directories.extend(manifest_dirs("apps", None));
    let mut expected_dirs: BTreeSet<String> = rust_engines().into_keys().collect();
    expected_dirs.extend(DATASETS.iter().map(|s| (*s).to_owned()));
    expected_dirs.extend(RUST_APPLICATIONS.iter().map(|s| (*s).to_owned()));
    expected_dirs.extend(NATIVE_CANDIDATES.iter().map(|s| (*s).to_owned()));
    expected_dirs.insert("apps/au-accounting".to_owned());
    assert_eq!(directories, expected_dirs);

    let pyproject: toml::Table = common::read("pyproject.toml")
        .parse()
        .expect("parse root pyproject.toml");
    let exclude: Vec<String> = pyproject["tool"]["uv"]["workspace"]["exclude"]
        .as_array()
        .expect("uv workspace exclude array")
        .iter()
        .map(|v| v.as_str().expect("exclude entry string").to_owned())
        .collect();
    let exclude_set: BTreeSet<String> = exclude.iter().cloned().collect();
    assert_eq!(exclude.len(), exclude_set.len());
    let expected_exclude: BTreeSet<String> = directories
        .iter()
        .filter(|d| !NATIVE_CANDIDATES.contains(&d.as_str()))
        .cloned()
        .collect();
    assert_eq!(exclude_set, expected_exclude);

    let mut all_cargo = directories.clone();
    all_cargo.extend(manifest_dirs("packages", Some("fuzz")));
    all_cargo.extend(manifest_dirs("apps", Some("fuzz")));
    all_cargo.extend(manifest_dirs("packages", Some("wasm")));
    all_cargo.extend(manifest_dirs("tools", None));
    all_cargo.extend(manifest_dirs(".github", None));
    let dependabot = dependabot_directories("cargo", &common::read(".github/dependabot.yml"))
        .expect("parse .github/dependabot.yml");
    let dep_set: BTreeSet<String> = dependabot.iter().cloned().collect();
    assert_eq!(dependabot.len(), dep_set.len());
    let expected_dep: BTreeSet<String> = all_cargo.into_iter().map(|d| format!("/{d}")).collect();
    assert_eq!(dep_set, expected_dep);
}

#[test]
fn dependabot_reader_sees_every_directory() {
    let base = concat!(
        "version: 2\n",
        "updates:\n",
        "  - package-ecosystem: cargo\n",
        "    directories:\n",
        "      - /packages/a\n",
        "      - /packages/b\n",
        "    schedule:\n",
        "      interval: weekly\n",
    );
    assert_eq!(
        dependabot_directories("cargo", base).expect("base dependabot yaml"),
        vec!["/packages/a", "/packages/b"]
    );
    let cases = [
        base.replace(
            "      - /packages/b\n",
            "      - /packages/b\n      # more\n      - /packages/c\n",
        ),
        base.replace(
            "/packages/b\n",
            "/packages/b  # note\n      - /packages/c\n",
        ),
        format!("{base}  - package-ecosystem: cargo\n    directory: /packages/c\n"),
    ];
    for text in cases {
        let got = dependabot_directories("cargo", &text).expect("valid dependabot case");
        assert!(got.iter().any(|d| d == "/packages/c"), "{got:?}");
        assert!(!got.iter().any(|d| d == "/packages/b  # note"), "{got:?}");
    }
    let bad = [
        base.replace(
            "    directories:\n      - /packages/a\n      - /packages/b\n",
            "    directories: [\"/packages/a\"]\n",
        ),
        base.replace(
            "      - /packages/b\n",
            "      - /packages/b\n        - /packages/c\n",
        ),
    ];
    for text in bad {
        assert!(dependabot_directories("cargo", &text).is_err());
    }
}
