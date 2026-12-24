// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! `ci-tools release`, with the cases of the Python script it replaced
//! (tests/test_release_script.py) and the refusals of its malformed inputs.
//! git, gh, PyPI and the clock are an in-memory repository; nothing is tagged,
//! pushed or published.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::process::Command;

use ci_tools::release::{self, Host, Output, REPO, System};

const SHA: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const MOVED: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

const CALLER: &str = "jobs:
  release:
    with:
      required-checks: |
        .github/workflows/ci.yml: {name} / test (3.14)
        .github/workflows/boundaries.yml: boundaries
      source-directory: {root}/{name}
";

const COMPONENTS: [&str; 3] = [
    "payday-super-checker",
    "solomons-sword",
    "aus-accounting-mcp",
];

fn done(stdout: &str) -> Output {
    Output {
        code: 0,
        stdout: stdout.into(),
        stderr: String::new(),
    }
}

fn failed(code: i32, stderr: &str) -> Output {
    Output {
        code,
        stdout: String::new(),
        stderr: stderr.into(),
    }
}

/// A run's jobs: (name, conclusion), with no conclusion while it runs.
type Jobs = Vec<(String, Option<String>)>;

/// Answers the git and gh commands the release runs, and records them.
struct Fake {
    main: String,
    files: HashMap<String, String>,
    immutable: String,
    local_tags: HashSet<String>,
    remote_tags: HashSet<String>,
    releases: HashSet<String>,
    pypi_published: HashSet<(String, String)>,
    pypi_answer: Option<Result<u16, String>>,
    gh_error: Option<String>,
    /// Tag -> run conclusion; a tag missing here never starts a run.
    conclusions: HashMap<String, String>,
    move_main_after_push: bool,
    calls: Vec<Vec<String>>,
    pushed: Vec<String>,
    runs: HashMap<u64, String>,
    /// Push runs of main for SHA: run id -> (workflow path, [(job name, conclusion)]).
    ci: BTreeMap<u64, (String, Jobs)>,
    ci_event: String,
    /// Answers that replace the in-memory repository's, by the command line after the program.
    answers: HashMap<String, Output>,
    unrunnable: bool,
    sleeps: Vec<u64>,
}

impl Fake {
    #[expect(
        clippy::too_many_lines,
        reason = "cohesive fake release environment builder"
    )]
    fn new() -> Self {
        let mut files = HashMap::new();
        for (name, version, root) in [
            ("payday-super-checker", "0.2.3", "packages"),
            ("solomons-sword", "0.3.3", "packages"),
            ("aus-accounting-mcp", "0.6.1", "apps"),
        ] {
            files.insert(
                format!(".github/workflows/release-{name}.yml"),
                CALLER.replace("{name}", name).replace("{root}", root),
            );
            files.insert(
                format!("{root}/{name}/pyproject.toml"),
                format!("[project]\nname = \"{name}\"\nversion = \"{version}\"\n"),
            );
            files.insert(
                format!("{root}/{name}/RELEASE_NOTES.md"),
                format!("# v{version}\n\nNotes.\n"),
            );
        }
        let tests = COMPONENTS
            .iter()
            .map(|name| (format!("{name} / test (3.14)"), Some("success".into())));
        let mut ci = BTreeMap::new();
        ci.insert(101, (".github/workflows/ci.yml".into(), tests.collect()));
        ci.insert(
            102,
            (
                ".github/workflows/boundaries.yml".into(),
                vec![("boundaries".into(), Some("success".into()))],
            ),
        );
        Fake {
            main: SHA.into(),
            files,
            immutable: r#"{"enabled": true}"#.into(),
            local_tags: HashSet::new(),
            remote_tags: HashSet::new(),
            releases: HashSet::new(),
            pypi_published: HashSet::new(),
            pypi_answer: None,
            gh_error: None,
            conclusions: HashMap::new(),
            move_main_after_push: false,
            calls: Vec::new(),
            pushed: Vec::new(),
            runs: HashMap::new(),
            ci,
            ci_event: "push".into(),
            answers: HashMap::new(),
            unrunnable: false,
            sleeps: Vec::new(),
        }
    }

    fn file(&mut self, path: &str, text: &str) {
        self.files.insert(path.into(), text.into());
    }

    fn answer(&mut self, command: &str, output: Output) {
        self.answers.insert(command.into(), output);
    }

    #[expect(clippy::too_many_lines, reason = "cohesive mock GitHub API responder")]
    fn api(&mut self, endpoint: &str) -> Output {
        if let Some(error) = &self.gh_error {
            return failed(1, error);
        }
        let missing = failed(1, "gh: Not Found (HTTP 404)");
        if endpoint.ends_with("/immutable-releases") {
            return done(&self.immutable);
        }
        if let Some((_, tag)) = endpoint.split_once("/releases/tags/") {
            return if self.releases.contains(tag) {
                done("{}")
            } else {
                missing
            };
        }
        if endpoint.starts_with(&format!("repos/{REPO}/actions/workflows/")) {
            let tag = endpoint
                .split_once("branch=")
                .unwrap()
                .1
                .split('&')
                .next()
                .unwrap();
            if !self.conclusions.contains_key(tag) || !self.pushed.iter().any(|t| t == tag) {
                return done(r#"{"workflow_runs": []}"#);
            }
            let id = self.pushed.iter().position(|t| t == tag).unwrap() as u64 + 1;
            self.runs.insert(id, tag.into());
            return done(&format!(
                r#"{{"workflow_runs": [{{"id": {id}, "head_sha": "{SHA}", "html_url": "https://example.invalid/runs/{id}"}}]}}"#
            ));
        }
        if endpoint.starts_with(&format!("repos/{REPO}/actions/runs?head_sha={SHA}&")) {
            let runs: Vec<String> = self
                .ci
                .iter()
                .map(|(id, (path, _))| {
                    format!(
                        r#"{{"id": {id}, "path": "{path}", "head_sha": "{SHA}", "event": "{}", "head_branch": "main", "html_url": "https://example.invalid/ci/{id}"}}"#,
                        self.ci_event
                    )
                })
                .collect();
            return done(&format!(
                r#"{{"total_count": {}, "workflow_runs": [{}]}}"#,
                runs.len(),
                runs.join(", ")
            ));
        }
        if let Some((rest, page)) = endpoint.split_once("/jobs?per_page=100") {
            let page: usize = page
                .strip_prefix("&page=")
                .map_or(1, |page| page.parse().unwrap());
            let Some((_, jobs)) = rest
                .rsplit('/')
                .next()
                .unwrap()
                .parse()
                .ok()
                .and_then(|id: u64| self.ci.get(&id))
            else {
                return missing;
            };
            let jobs: Vec<String> = jobs
                .iter()
                .skip((page - 1) * 100)
                .take(100)
                .map(|(name, conclusion)| match conclusion {
                    Some(c) => format!(
                        r#"{{"name": "{name}", "status": "completed", "conclusion": "{c}"}}"#
                    ),
                    None => format!(
                        r#"{{"name": "{name}", "status": "in_progress", "conclusion": null}}"#
                    ),
                })
                .collect();
            return done(&format!(r#"{{"jobs": [{}]}}"#, jobs.join(", ")));
        }
        let id: u64 = endpoint.rsplit('/').next().unwrap().parse().unwrap();
        let tag = &self.runs[&id];
        done(&format!(
            r#"{{"status": "completed", "conclusion": "{}"}}"#,
            self.conclusions[tag]
        ))
    }
}

impl Host for Fake {
    #[expect(clippy::too_many_lines, reason = "cohesive mock command dispatcher")]
    fn run(&mut self, program: &str, args: &[&str]) -> Result<Output, String> {
        let mut call = vec![program.to_owned()];
        call.extend(args.iter().map(|arg| arg.to_string()));
        self.calls.push(call);
        if self.unrunnable {
            return Err(format!("{program} could not run: not found"));
        }
        if let Some(answer) = self.answers.get(&args.join(" ")) {
            return Ok(Output {
                code: answer.code,
                stdout: answer.stdout.clone(),
                stderr: answer.stderr.clone(),
            });
        }
        assert!(program == "git" || program == "gh", "ran {program}");
        Ok(match args {
            ["ls-remote", "origin", "refs/heads/main"] => {
                done(&format!("{}\trefs/heads/main\n", self.main))
            }
            ["ls-remote", "origin", reference] => {
                let tag = reference.strip_prefix("refs/tags/").unwrap();
                done(&if self.remote_tags.contains(tag) {
                    format!("{SHA}\t{reference}\n")
                } else {
                    String::new()
                })
            }
            ["fetch", ..] => done(""),
            ["show", spec] => {
                let (sha, path) = spec.split_once(':').unwrap();
                match self.files.get(path) {
                    Some(text) if sha == SHA => done(text),
                    _ => failed(128, "fatal: path does not exist"),
                }
            }
            ["rev-parse", "-q", "--verify", reference] => {
                let tag = reference.strip_prefix("refs/tags/").unwrap();
                failed(if self.local_tags.contains(tag) { 0 } else { 1 }, "")
            }
            ["tag", "-a", tag, "-m", _, sha] => {
                assert_eq!(*sha, SHA);
                self.local_tags.insert(tag.to_string());
                done("")
            }
            ["push", "origin", reference] => {
                let tag = reference.strip_prefix("refs/tags/").unwrap();
                self.pushed.push(tag.into());
                self.remote_tags.insert(tag.into());
                if self.move_main_after_push {
                    self.main = MOVED.into();
                }
                done("")
            }
            ["api", "-H", _, endpoint] => self.api(endpoint),
            other => panic!("unexpected command {program} {other:?}"),
        })
    }

    fn pypi(&mut self, name: &str, version: &str) -> Result<u16, String> {
        if let Some(answer) = &self.pypi_answer {
            return answer.clone();
        }
        Ok(
            if self.pypi_published.contains(&(name.into(), version.into())) {
                200
            } else {
                404
            },
        )
    }

    fn sleep(&mut self, seconds: u64) {
        self.sleeps.push(seconds);
    }
}

fn release(fake: &mut Fake, args: &[&str]) -> (u8, String, String) {
    let args: Vec<String> = args.iter().map(|arg| arg.to_string()).collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = release::run(&args, fake, &mut out, &mut err);
    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

/// Every command the release ran changes nothing: no tag, push or API write.
fn read_only(fake: &Fake) {
    for call in &fake.calls {
        let read = match call[0].as_str() {
            "git" => ["ls-remote", "fetch", "show", "rev-parse"].contains(&call[1].as_str()),
            _ => call.len() == 5 && call[1..4] == ["api", "-H", "X-GitHub-Api-Version: 2026-03-10"],
        };
        assert!(read, "ran {call:?}");
    }
    assert!(fake.pushed.is_empty());
}

fn assert_refused(fake: &mut Fake, message: &str, args: &[&str]) {
    let (code, out, err) = release(fake, args);
    assert_eq!(code, 1, "{err}");
    assert!(
        err.starts_with("release: ") && err.contains(message),
        "{err}"
    );
    assert_eq!(err.lines().count(), 1, "{err}");
    assert!(!out.contains("released"), "{out}");
    read_only(fake);
    assert!(fake.local_tags.is_empty());
}

fn refuses(setup: impl FnOnce(&mut Fake), message: &str, args: &[&str]) {
    let mut fake = Fake::new();
    setup(&mut fake);
    assert_refused(&mut fake, message, args);
}

// Refusals before any tag, as tests/test_release_script.py had them.

#[test]
fn refuses_a_component_named_twice() {
    refuses(
        |_| {},
        "named more than once: solomons-sword",
        &["solomons-sword", "solomons-sword"],
    );
    refuses(
        |_| {},
        "named more than once: a, b",
        &["b", "a", "b", "a", "c"],
    );
}

#[test]
fn refuses_without_release_immutability() {
    refuses(
        |f| f.immutable = r#"{"enabled": false}"#.into(),
        "immutability is not enabled",
        &["solomons-sword"],
    );
    // Only JSON `true` is enabled, as Python's `is not True` read it.
    refuses(
        |f| f.immutable = r#"{"enabled": 1}"#.into(),
        "immutability is not enabled",
        &["solomons-sword"],
    );
    refuses(
        |f| f.immutable = "{}".into(),
        "immutability is not enabled",
        &["solomons-sword"],
    );
    refuses(
        |f| {
            f.answer(
                &format!("api -H X-GitHub-Api-Version: 2026-03-10 repos/{REPO}/immutable-releases"),
                failed(1, "HTTP 404"),
            )
        },
        "release: release immutability is not enabled for this repository",
        &["solomons-sword"],
    );
}

#[test]
fn refuses_a_name_that_is_not_a_component() {
    for (name, shown) in [
        ("../solomons-sword", "'../solomons-sword'"),
        ("Solomons", "'Solomons'"),
        ("a--b", "'a--b'"),
        ("-", "'-'"),
        ("", "''"),
        ("it's", "\"it's\""),
        ("a\"b'c", "'a\"b\\'c'"),
        ("tab\there", "'tab\\there'"),
        ("back\\slash", "'back\\\\slash'"),
        ("new\nline\r", "'new\\nline\\r'"),
        ("\u{1}\u{7f}\u{a0}\u{ad}", "'\\x01\\x7f\\xa0\\xad'"),
        ("é", "'é'"),
        // Python's repr escaped this one as ' '.
        ("a\u{2028}", "'a\u{2028}'"),
        ("a_b", "'a_b'"),
    ] {
        refuses(
            |_| {},
            &format!("release: {shown} is not a component name"),
            &[name],
        );
    }
}

#[test]
fn refuses_a_version_that_cannot_be_a_tag() {
    for version in [
        "0.3.3rc1", "0.3", "0.3.3.1", "00.3.3", "0.03.3", "0..3", "v0.3.3", "0.3.3 ", "٠.3.3",
    ] {
        let pyproject = format!("[project]\nname = \"solomons-sword\"\nversion = \"{version}\"\n");
        refuses(
            |f| f.file("packages/solomons-sword/pyproject.toml", &pyproject),
            &format!("solomons-sword: version '{version}' is not MAJOR.MINOR.PATCH"),
            &["solomons-sword"],
        );
    }
    refuses(
        |f| {
            f.file(
                "packages/solomons-sword/pyproject.toml",
                "[project]\nname = \"solomons-sword\"\nversion = 3\n",
            )
        },
        "solomons-sword: version 3 is not a string",
        &["solomons-sword"],
    );
}

#[test]
fn refuses_a_component_without_a_release_workflow() {
    refuses(
        |_| {},
        "the-exchequer-tally: no .github/workflows/release-the-exchequer-tally.yml on main",
        &["solomons-sword", "the-exchequer-tally"],
    );
}

#[test]
fn refuses_a_workflow_without_a_component() {
    refuses(
        |f| f.file(".github/workflows/release-ghost.yml", "on: push\n"),
        "ghost: no pyproject.toml under packages/ or apps/",
        &["ghost"],
    );
}

#[test]
fn refuses_a_name_that_is_not_the_component() {
    for (name, shown) in [
        ("\"louisgoldberg\"", "'louisgoldberg'"),
        ("5", "5"),
        ("1.5", "1.5"),
        ("true", "True"),
        ("false", "False"),
        ("[\"a\", 1]", "['a', 1]"),
        ("{ a = \"b\" }", "{'a': 'b'}"),
    ] {
        let pyproject = format!("[project]\nname = {name}\nversion = \"0.3.3\"\n");
        refuses(
            |f| f.file("packages/solomons-sword/pyproject.toml", &pyproject),
            &format!("solomons-sword: pyproject name is {shown}"),
            &["solomons-sword"],
        );
    }
}

#[test]
fn refuses_a_pyproject_that_cannot_be_read() {
    for (pyproject, message) in [
        ("[project\n", "solomons-sword: pyproject.toml is not TOML: "),
        ("[tool]\n", "an answer has no 'project'"),
        (
            "project = 5\n",
            "an answer is not an object where 'name' was expected",
        ),
        (
            "[project]\nversion = \"0.3.3\"\n",
            "an answer has no 'name'",
        ),
        (
            "[project]\nname = \"solomons-sword\"\n",
            "an answer has no 'version'",
        ),
        (
            "\u{feff}[project]\nname = \"solomons-sword\"\nversion = \"0.3.3\"\n",
            "solomons-sword: pyproject.toml is not TOML: it starts with a byte order mark",
        ),
        // TOML allows year 0000 and second 60; Python's `datetime` holds neither.
        (
            "[project]\nname = \"solomons-sword\"\nversion = \"0.3.3\"\nd = 0000-01-01\n",
            "it holds a date-time Python cannot hold",
        ),
        (
            "[project]\nname = \"solomons-sword\"\nversion = \"0.3.3\"\nd = 2020-01-01T23:59:60Z\n",
            "it holds a date-time Python cannot hold",
        ),
        (
            "[project]\nname = \"solomons-sword\"\nversion = \"0.3.3\"\n[tool]\nd = [[12:00:60]]\n",
            "it holds a date-time Python cannot hold",
        ),
        (
            "[project]\nname = \"solomons-sword\"\nversion = \"0.3.3\"\n[[tool.x]]\nd = 0000-12-31T00:00:00\n",
            "it holds a date-time Python cannot hold",
        ),
        // Python showed `datetime.date(1979, 5, 27)`; both refuse.
        (
            "[project]\nname = 1979-05-27\nversion = \"0.3.3\"\n",
            "solomons-sword: pyproject name is {'$__toml_private_datetime': '1979-05-27'}",
        ),
    ] {
        refuses(
            |f| f.file("packages/solomons-sword/pyproject.toml", pyproject),
            message,
            &["solomons-sword"],
        );
    }
}

#[test]
fn refuses_notes_for_another_version() {
    for notes in [
        "# v0.3.2\n",
        "",
        "\n# v0.3.3\n",
        "# v0.3.3 \n",
        " # v0.3.3\n",
        "# V0.3.3\n",
    ] {
        refuses(
            |f| f.file("packages/solomons-sword/RELEASE_NOTES.md", notes),
            "solomons-sword: RELEASE_NOTES.md must start with '# v0.3.3'",
            &["solomons-sword"],
        );
    }
    let mut fake = Fake::new();
    fake.files
        .remove("packages/solomons-sword/RELEASE_NOTES.md");
    assert_refused(&mut fake, "must start with '# v0.3.3'", &["solomons-sword"]);
}

#[test]
fn reads_the_first_line_of_the_notes_as_python_split_lines() {
    for notes in [
        "# v0.3.3",
        "# v0.3.3\r\nrest",
        "# v0.3.3\rrest",
        "# v0.3.3\x0crest",
        "# v0.3.3\u{2028}rest",
    ] {
        let mut fake = Fake::new();
        fake.file("packages/solomons-sword/RELEASE_NOTES.md", notes);
        let (code, _, err) = release(&mut fake, &["--dry-run", "solomons-sword"]);
        assert_eq!(code, 0, "{notes:?}: {err}");
    }
}

#[test]
fn refuses_a_local_tag() {
    let mut fake = Fake::new();
    fake.local_tags.insert("solomons-sword/v0.3.3".into());
    let (code, _, err) = release(&mut fake, &["payday-super-checker", "solomons-sword"]);
    assert_eq!(code, 1);
    assert!(
        err.contains("solomons-sword/v0.3.3: a local tag that is not on GitHub"),
        "{err}"
    );
    read_only(&fake);
}

#[test]
fn refuses_a_pushed_tag_that_never_released() {
    refuses(
        |f| _ = f.remote_tags.insert("solomons-sword/v0.3.3".into()),
        "solomons-sword/v0.3.3: already on GitHub. A pushed tag cannot be deleted or moved, so release this change under the next version",
        &["payday-super-checker", "solomons-sword"],
    );
}

#[test]
fn refuses_an_existing_github_release() {
    refuses(
        |f| _ = f.releases.insert("solomons-sword/v0.3.3".into()),
        "solomons-sword/v0.3.3: a GitHub release already exists",
        &["solomons-sword"],
    );
}

#[test]
fn refuses_a_version_already_on_pypi() {
    refuses(
        |f| {
            _ = f
                .pypi_published
                .insert(("aus-accounting-mcp".into(), "0.6.1".into()))
        },
        "aus-accounting-mcp 0.6.1: already on PyPI",
        &["aus-accounting-mcp"],
    );
}

#[test]
fn refuses_when_pypi_cannot_answer() {
    refuses(
        |f| f.pypi_answer = Some(Ok(503)),
        "solomons-sword 0.3.3: PyPI answered HTTP 503",
        &["solomons-sword"],
    );
    refuses(
        |f| f.pypi_answer = Some(Ok(203)),
        "PyPI answered HTTP 203",
        &["solomons-sword"],
    );
    refuses(
        |f| f.pypi_answer = Some(Err("PyPI could not be reached: timeout".into())),
        "release: PyPI could not be reached: timeout",
        &["solomons-sword"],
    );
}

#[test]
fn refuses_when_github_cannot_answer() {
    refuses(
        |f| f.gh_error = Some("HTTP 502: Bad Gateway\n".into()),
        &format!("release: gh api repos/{REPO}/immutable-releases failed: HTTP 502: Bad Gateway"),
        &["solomons-sword"],
    );
}

#[test]
fn refuses_when_git_cannot_answer() {
    refuses(
        |f| {
            f.answer(
                "ls-remote origin refs/heads/main",
                failed(128, "fatal: no remote\n"),
            )
        },
        "release: `git ls-remote origin refs/heads/main` failed: fatal: no remote",
        &["solomons-sword"],
    );
    refuses(
        |f| f.answer("ls-remote origin refs/heads/main", done(" \n")),
        "release: origin has no main branch",
        &["solomons-sword"],
    );
    refuses(
        |f| {
            f.answer(
                &format!("fetch --quiet origin {SHA}"),
                failed(1, "fatal: couldn't find remote ref"),
            )
        },
        &format!("`git fetch --quiet origin {SHA}` failed: fatal: couldn't find remote ref"),
        &["solomons-sword"],
    );
    refuses(
        |f| {
            f.answer(
                "ls-remote origin refs/tags/solomons-sword/v0.3.3",
                failed(2, ""),
            )
        },
        "`git ls-remote origin refs/tags/solomons-sword/v0.3.3` failed: ",
        &["solomons-sword"],
    );
    refuses(
        |f| f.unrunnable = true,
        "release: gh could not run: not found",
        &["solomons-sword"],
    );
}

#[test]
fn refuses_a_failed_required_check() {
    refuses(
        |f| f.ci.get_mut(&101).unwrap().1[1].1 = Some("failure".into()),
        "solomons-sword: required check '.github/workflows/ci.yml: solomons-sword / test (3.14)' is failure in https://example.invalid/ci/101",
        &["payday-super-checker", "solomons-sword"],
    );
}

#[test]
fn refuses_a_required_check_still_running() {
    refuses(
        |f| f.ci.get_mut(&102).unwrap().1[0].1 = None,
        "'.github/workflows/boundaries.yml: boundaries' is in_progress",
        &["solomons-sword"],
    );
}

#[test]
fn refuses_a_missing_required_job() {
    refuses(
        |f| _ = f.ci.get_mut(&101).unwrap().1.remove(1),
        "solomons-sword / test (3.14)' matches 0 jobs in https://example.invalid/ci/101",
        &["solomons-sword"],
    );
    refuses(
        |f| {
            f.ci.get_mut(&102)
                .unwrap()
                .1
                .push(("boundaries".into(), Some("success".into())))
        },
        "'.github/workflows/boundaries.yml: boundaries' matches 2 jobs",
        &["solomons-sword"],
    );
}

#[test]
fn reads_every_page_of_a_runs_jobs() {
    let many = |f: &mut Fake| {
        let others = (0..100).map(|n| (format!("other {n}"), Some("success".into())));
        f.ci.get_mut(&101).unwrap().1.splice(0..0, others);
    };
    let mut fake = Fake::new();
    many(&mut fake);
    let (code, _, err) = release(&mut fake, &["--dry-run", "solomons-sword"]);
    assert_eq!(code, 0, "{err}");
    refuses(
        |f| {
            many(f);
            f.ci.get_mut(&101).unwrap().1[101].1 = Some("failure".into());
        },
        "solomons-sword / test (3.14)' is failure in https://example.invalid/ci/101",
        &["solomons-sword"],
    );
}

#[test]
fn refuses_without_a_push_run_of_a_required_workflow() {
    for event in ["pull_request", "schedule"] {
        refuses(
            |f| f.ci_event = event.into(),
            &format!("solomons-sword: no push run of .github/workflows/ci.yml on main for {SHA}"),
            &["solomons-sword"],
        );
    }
}

#[test]
fn a_dispatched_run_counts_as_a_push_run() {
    let mut fake = Fake::new();
    fake.ci_event = "workflow_dispatch".into();
    assert_eq!(release(&mut fake, &["--dry-run", "solomons-sword"]).0, 0);
}

#[test]
fn refuses_a_caller_without_required_checks() {
    for caller in [
        "on: push\n",
        "      required-checks: |\n",
        "required-checks: |\n\n   \nnext: 1\n",
        "required-checks: >\n  a: b\n",
    ] {
        refuses(
            |f| f.file(".github/workflows/release-solomons-sword.yml", caller),
            "solomons-sword: its release workflow names no required-checks",
            &["solomons-sword"],
        );
    }
}

#[test]
fn reads_the_required_checks_block_as_python_did() {
    // Blank lines inside the block are skipped, the block ends at the first line
    // indented no deeper than its key, and a line without ': ' is a path alone.
    let caller = "  required-checks: |\n    .github/workflows/boundaries.yml: boundaries\n\n    \t.github/workflows/lone.yml\n  next: |\n    .github/workflows/x.yml: y\n";
    refuses(
        |f| f.file(".github/workflows/release-solomons-sword.yml", caller),
        &format!("solomons-sword: no push run of .github/workflows/lone.yml on main for {SHA}"),
        &["solomons-sword"],
    );
    let caller = "\u{2028}  required-checks: |\r\n    .github/workflows/boundaries.yml: boundaries\r\n  x: 1\r\n    .github/workflows/never.yml: read\n";
    let mut fake = Fake::new();
    fake.file(".github/workflows/release-solomons-sword.yml", caller);
    assert_eq!(release(&mut fake, &["--dry-run", "solomons-sword"]).0, 0);
}

/// The checks each release caller requires: its component jobs, plus the
/// aggregate of each workflow branch protection requires. A release accepts
/// only a push or manual run on main, where src/app_ci/gate.rs refuses a
/// skipped selection, so tests-gates and lodgeit-gates pass only when every
/// job they hold succeeded. A package's own ` / gates` job still tolerates
/// skips on main, so it is never listed and the component jobs stay. Review
/// the list when a component's CI contract changes.
const REQUIRED: [(&str, &[&str]); 10] = [
    (
        "release-ato-benchmark-compare.yml",
        &[
            ".github/workflows/no-ai-attribution.yml: Attribution policy / Attribution policy runner",
            ".github/workflows/ci.yml: rust ato-benchmark-compare / check (ubuntu-latest)",
            ".github/workflows/ci.yml: rust ato-benchmark-compare / check (windows-latest)",
            ".github/workflows/ci.yml: rust ato-benchmark-compare / check (macos-latest)",
            ".github/workflows/ci.yml: rust ato-benchmark-compare / dependency-audit",
            ".github/workflows/boundaries.yml: boundaries",
            ".github/workflows/boundaries.yml: ci-tools",
            ".github/workflows/codeql.yml: Analyze Rust",
            ".github/workflows/codeql.yml: codeql-gates",
            ".github/workflows/ci.yml: tests-gates",
            ".github/workflows/boundaries.yml: boundaries-gates",
            ".github/workflows/ci-lodgeit-adapter.yml: lodgeit-gates",
            ".github/workflows/joined-fixtures.yml: public-fixtures-gates",
        ],
    ),
    (
        "release-aus-accounting-mcp.yml",
        &[
            ".github/workflows/no-ai-attribution.yml: Attribution policy / Attribution policy runner",
            ".github/workflows/ci.yml: rust aus-accounting-mcp / check (ubuntu-latest)",
            ".github/workflows/ci.yml: rust aus-accounting-mcp / check (windows-latest)",
            ".github/workflows/ci.yml: rust aus-accounting-mcp / check (macos-latest)",
            ".github/workflows/ci.yml: rust aus-accounting-mcp / dependency-audit",
            ".github/workflows/boundaries.yml: boundaries",
            ".github/workflows/boundaries.yml: ci-tools",
            ".github/workflows/codeql.yml: Analyze Rust",
            ".github/workflows/codeql.yml: codeql-gates",
            ".github/workflows/ci.yml: tests-gates",
            ".github/workflows/boundaries.yml: boundaries-gates",
            ".github/workflows/ci-lodgeit-adapter.yml: lodgeit-gates",
            ".github/workflows/joined-fixtures.yml: public-fixtures-gates",
        ],
    ),
    (
        "release-australian-tax-calculators.yml",
        &[
            ".github/workflows/no-ai-attribution.yml: Attribution policy / Attribution policy runner",
            ".github/workflows/ci.yml: rust australian-tax-calculators / check (ubuntu-latest)",
            ".github/workflows/ci.yml: rust australian-tax-calculators / check (windows-latest)",
            ".github/workflows/ci.yml: rust australian-tax-calculators / check (macos-latest)",
            ".github/workflows/ci.yml: rust australian-tax-calculators / dependency-audit",
            ".github/workflows/boundaries.yml: boundaries",
            ".github/workflows/boundaries.yml: ci-tools",
            ".github/workflows/codeql.yml: Analyze Rust",
            ".github/workflows/codeql.yml: codeql-gates",
            ".github/workflows/ci.yml: tests-gates",
            ".github/workflows/boundaries.yml: boundaries-gates",
            ".github/workflows/ci-lodgeit-adapter.yml: lodgeit-gates",
            ".github/workflows/joined-fixtures.yml: public-fixtures-gates",
        ],
    ),
    (
        "release-div7a-loan-review.yml",
        &[
            ".github/workflows/no-ai-attribution.yml: Attribution policy / Attribution policy runner",
            ".github/workflows/ci.yml: rust div7a-loan-review / check (ubuntu-latest)",
            ".github/workflows/ci.yml: rust div7a-loan-review / check (windows-latest)",
            ".github/workflows/ci.yml: rust div7a-loan-review / check (macos-latest)",
            ".github/workflows/ci.yml: rust div7a-loan-review / dependency-audit",
            ".github/workflows/boundaries.yml: boundaries",
            ".github/workflows/boundaries.yml: ci-tools",
            ".github/workflows/codeql.yml: Analyze Rust",
            ".github/workflows/codeql.yml: codeql-gates",
            ".github/workflows/ci.yml: tests-gates",
            ".github/workflows/boundaries.yml: boundaries-gates",
            ".github/workflows/ci-lodgeit-adapter.yml: lodgeit-gates",
            ".github/workflows/joined-fixtures.yml: public-fixtures-gates",
        ],
    ),
    (
        "release-gst-review.yml",
        &[
            ".github/workflows/no-ai-attribution.yml: Attribution policy / Attribution policy runner",
            ".github/workflows/ci.yml: rust gst-review / check (ubuntu-latest)",
            ".github/workflows/ci.yml: rust gst-review / check (windows-latest)",
            ".github/workflows/ci.yml: rust gst-review / check (macos-latest)",
            ".github/workflows/ci.yml: rust gst-review / dependency-audit",
            ".github/workflows/boundaries.yml: boundaries",
            ".github/workflows/boundaries.yml: ci-tools",
            ".github/workflows/codeql.yml: Analyze Rust",
            ".github/workflows/codeql.yml: codeql-gates",
            ".github/workflows/ci.yml: tests-gates",
            ".github/workflows/boundaries.yml: boundaries-gates",
            ".github/workflows/ci-lodgeit-adapter.yml: lodgeit-gates",
            ".github/workflows/joined-fixtures.yml: public-fixtures-gates",
        ],
    ),
    (
        "release-lodgment-calendar.yml",
        &[
            ".github/workflows/no-ai-attribution.yml: Attribution policy / Attribution policy runner",
            ".github/workflows/ci.yml: package lodgment-calendar / build",
            ".github/workflows/ci.yml: package lodgment-calendar / dependency-audit",
            ".github/workflows/ci.yml: package lodgment-calendar / lint",
            ".github/workflows/ci.yml: package lodgment-calendar / test (3.14)",
            ".github/workflows/boundaries.yml: boundaries",
            ".github/workflows/boundaries.yml: ci-tools",
            ".github/workflows/codeql.yml: Analyze Python",
            ".github/workflows/codeql.yml: codeql-gates",
            ".github/workflows/ci.yml: tests-gates",
            ".github/workflows/boundaries.yml: boundaries-gates",
            ".github/workflows/ci-lodgeit-adapter.yml: lodgeit-gates",
            ".github/workflows/joined-fixtures.yml: public-fixtures-gates",
        ],
    ),
    (
        "release-payday-super-checker.yml",
        &[
            ".github/workflows/no-ai-attribution.yml: Attribution policy / Attribution policy runner",
            ".github/workflows/ci.yml: rust payday-super-checker / check (ubuntu-latest)",
            ".github/workflows/ci.yml: rust payday-super-checker / check (windows-latest)",
            ".github/workflows/ci.yml: rust payday-super-checker / check (macos-latest)",
            ".github/workflows/ci.yml: rust payday-super-checker / dependency-audit",
            ".github/workflows/boundaries.yml: boundaries",
            ".github/workflows/boundaries.yml: ci-tools",
            ".github/workflows/codeql.yml: Analyze Rust",
            ".github/workflows/codeql.yml: codeql-gates",
            ".github/workflows/ci.yml: tests-gates",
            ".github/workflows/boundaries.yml: boundaries-gates",
            ".github/workflows/ci-lodgeit-adapter.yml: lodgeit-gates",
            ".github/workflows/joined-fixtures.yml: public-fixtures-gates",
        ],
    ),
    (
        "release-solomons-sword.yml",
        &[
            ".github/workflows/no-ai-attribution.yml: Attribution policy / Attribution policy runner",
            ".github/workflows/ci.yml: rust solomons-sword / check (ubuntu-latest)",
            ".github/workflows/ci.yml: rust solomons-sword / check (windows-latest)",
            ".github/workflows/ci.yml: rust solomons-sword / check (macos-latest)",
            ".github/workflows/ci.yml: rust solomons-sword / dependency-audit",
            ".github/workflows/boundaries.yml: boundaries",
            ".github/workflows/boundaries.yml: ci-tools",
            ".github/workflows/codeql.yml: Analyze Rust",
            ".github/workflows/codeql.yml: codeql-gates",
            ".github/workflows/ci.yml: tests-gates",
            ".github/workflows/boundaries.yml: boundaries-gates",
            ".github/workflows/ci-lodgeit-adapter.yml: lodgeit-gates",
            ".github/workflows/joined-fixtures.yml: public-fixtures-gates",
        ],
    ),
    (
        "release-the-exchequer-tally.yml",
        &[
            ".github/workflows/no-ai-attribution.yml: Attribution policy / Attribution policy runner",
            ".github/workflows/ci.yml: rust the-exchequer-tally / check (ubuntu-latest)",
            ".github/workflows/ci.yml: rust the-exchequer-tally / check (windows-latest)",
            ".github/workflows/ci.yml: rust the-exchequer-tally / check (macos-latest)",
            ".github/workflows/ci.yml: rust the-exchequer-tally / dependency-audit",
            ".github/workflows/boundaries.yml: boundaries",
            ".github/workflows/boundaries.yml: ci-tools",
            ".github/workflows/codeql.yml: Analyze Rust",
            ".github/workflows/codeql.yml: codeql-gates",
            ".github/workflows/ci.yml: tests-gates",
            ".github/workflows/boundaries.yml: boundaries-gates",
            ".github/workflows/ci-lodgeit-adapter.yml: lodgeit-gates",
            ".github/workflows/joined-fixtures.yml: public-fixtures-gates",
        ],
    ),
    (
        "release-the-wip-tally.yml",
        &[
            ".github/workflows/no-ai-attribution.yml: Attribution policy / Attribution policy runner",
            ".github/workflows/ci.yml: rust the-wip-tally / check (ubuntu-latest)",
            ".github/workflows/ci.yml: rust the-wip-tally / check (windows-latest)",
            ".github/workflows/ci.yml: rust the-wip-tally / check (macos-latest)",
            ".github/workflows/ci.yml: rust the-wip-tally / dependency-audit",
            ".github/workflows/boundaries.yml: boundaries",
            ".github/workflows/boundaries.yml: ci-tools",
            ".github/workflows/codeql.yml: Analyze Rust",
            ".github/workflows/codeql.yml: codeql-gates",
            ".github/workflows/ci.yml: tests-gates",
            ".github/workflows/boundaries.yml: boundaries-gates",
            ".github/workflows/ci-lodgeit-adapter.yml: lodgeit-gates",
            ".github/workflows/joined-fixtures.yml: public-fixtures-gates",
        ],
    ),
];
const CALENDAR_NATIVE_CHECKS: [&str; 13] = [
    ".github/workflows/no-ai-attribution.yml: Attribution policy / Attribution policy runner",
    ".github/workflows/ci.yml: rust lodgment-calendar / check (ubuntu-latest)",
    ".github/workflows/ci.yml: rust lodgment-calendar / check (windows-latest)",
    ".github/workflows/ci.yml: rust lodgment-calendar / check (macos-latest)",
    ".github/workflows/ci.yml: rust lodgment-calendar / Rust dependency-audit",
    ".github/workflows/boundaries.yml: boundaries",
    ".github/workflows/boundaries.yml: ci-tools",
    ".github/workflows/codeql.yml: Analyze Rust",
    ".github/workflows/codeql.yml: codeql-gates",
    ".github/workflows/ci.yml: tests-gates",
    ".github/workflows/boundaries.yml: boundaries-gates",
    ".github/workflows/ci-lodgeit-adapter.yml: lodgeit-gates",
    ".github/workflows/joined-fixtures.yml: public-fixtures-gates",
];

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "table-driven release caller checks test"
)]
fn every_release_caller_requires_its_component_checks() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let workflows = root.join(".github/workflows");
    let mut callers: Vec<String> = std::fs::read_dir(&workflows)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| {
            name.starts_with("release") && (name.ends_with(".yml") || name.ends_with(".yaml"))
        })
        .collect();
    callers.sort();
    let mut expected_callers: Vec<&str> = REQUIRED.iter().map(|(caller, _)| *caller).collect();
    expected_callers.push("release-aus-accounting-connector.yml");
    expected_callers.push("release-payg-withholding-npm.yml");
    expected_callers.sort_unstable();
    assert_eq!(callers, expected_callers);
    let next_job = regex::Regex::new(r"\n  [a-z][a-z-]*:\n").unwrap();
    let pin = regex::Regex::new(
        r"(?m)^    uses: ryanduguid/release-policy/\.github/workflows/release-(?:python|archive|skills|binary)\.yml@([0-9a-f]{40})$",
    )
    .unwrap();
    let actions = regex::Regex::new(r"(?m)^      actions: read(?: #.*)?$").unwrap();
    let block =
        regex::Regex::new(r"(?m)^      required-checks: \|\n((?:        [^\n]*\n)+)").unwrap();
    // The pin is the callers' to set; a re-pin edits the callers and nothing here.
    let mut pins = HashSet::new();
    let mut jobs: Vec<(&str, &str, &[&str])> = REQUIRED
        .iter()
        .map(|(caller, checks)| (*caller, "release", *checks))
        .collect();
    jobs.push((
        "release-lodgment-calendar.yml",
        "native",
        &CALENDAR_NATIVE_CHECKS,
    ));
    for (caller, name, expected) in jobs {
        let text = std::fs::read_to_string(workflows.join(caller)).unwrap();
        let (_, following) = text.split_once(&format!("\n  {name}:\n")).unwrap();
        let job = next_job.split(following).next().unwrap();
        let found = pin
            .captures(job)
            .unwrap_or_else(|| panic!("{caller}: release-policy is not pinned by full commit"));
        pins.insert(found[1].to_owned());
        let permissions = job
            .split_once("    permissions:\n")
            .unwrap()
            .1
            .split("    uses:")
            .next()
            .unwrap();
        assert!(actions.is_match(permissions), "{caller}");
        let listed = block
            .captures(job)
            .unwrap_or_else(|| panic!("{caller}: missing explicit component checks"));
        let mut actual: Vec<&str> = listed[1].lines().map(str::trim).collect();
        let count = actual.len();
        actual.sort_unstable();
        let mut wanted = expected.to_vec();
        wanted.sort_unstable();
        assert_eq!(actual, wanted, "{caller} {name}");
        actual.dedup();
        assert_eq!(actual.len(), count, "{caller}: duplicate check selector");
        for selector in actual {
            let (path, check) = selector.split_once(": ").unwrap();
            assert!(root.join(path).is_file(), "{path}");
            assert!(!check.ends_with(" / gates"), "{check}");
        }
    }
    assert_eq!(
        pins.len(),
        1,
        "release callers pin different policies: {pins:?}"
    );
    let pin = pins.into_iter().next().unwrap();
    for manual in [
        "release-aus-accounting-connector.yml",
        "release-payg-withholding-npm.yml",
    ] {
        let text = std::fs::read_to_string(workflows.join(manual)).unwrap();
        assert_eq!(
            text.matches(&format!("          ref: {pin}\n")).count(),
            2,
            "{manual}"
        );
    }
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "table-driven release selector parsing test"
)]
fn reads_every_selector_from_each_release_caller() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for (caller, expected) in REQUIRED {
        let component = caller
            .strip_prefix("release-")
            .unwrap()
            .strip_suffix(".yml")
            .unwrap();
        let workflow =
            std::fs::read_to_string(root.join(".github/workflows").join(caller)).unwrap();
        // One run per workflow with every expected job successful passes; with
        // any one job missing, the refusal names that selector.
        let mut fake = Fake::new();
        fake.file(&format!(".github/workflows/{caller}"), &workflow);
        fake.file(
            &format!("packages/{component}/pyproject.toml"),
            &format!("[project]\nname = \"{component}\"\nversion = \"1.0.0\"\n"),
        );
        fake.file(
            &format!("packages/{component}/RELEASE_NOTES.md"),
            "# v1.0.0\n",
        );
        fake.ci.clear();
        let mut paths: Vec<&str> = Vec::new();
        for selector in expected {
            let (path, job) = selector.split_once(": ").unwrap();
            if !paths.contains(&path) {
                paths.push(path);
            }
            let id = 200 + paths.iter().position(|p| *p == path).unwrap() as u64;
            let entry = fake.ci.entry(id).or_insert((path.into(), Vec::new()));
            entry.1.push((job.into(), Some("success".into())));
        }
        let (code, out, err) = release(&mut fake, &["--dry-run", component]);
        assert_eq!(code, 0, "{caller}: {err}");
        assert!(out.contains(&format!("  {component}/v1.0.0")), "{out}");
        let full = fake.ci.clone();
        for selector in expected {
            let (path, job) = selector.split_once(": ").unwrap();
            let id = 200 + paths.iter().position(|p| *p == path).unwrap() as u64;
            fake.ci = full.clone();
            fake.ci
                .get_mut(&id)
                .unwrap()
                .1
                .retain(|(name, _)| name != job);
            let (code, _, err) = release(&mut fake, &["--dry-run", component]);
            assert_eq!(code, 1, "{caller}");
            assert!(
                err.contains(&format!("required check '{selector}' matches 0 jobs")),
                "{err}"
            );
        }
    }
}

#[test]
fn dry_run_checks_everything_and_tags_nothing() {
    let mut fake = Fake::new();
    let (code, out, err) = release(
        &mut fake,
        &["--dry-run", "payday-super-checker", "solomons-sword"],
    );
    assert_eq!(code, 0, "{err}");
    assert_eq!(
        out,
        format!(
            "main {SHA}\n  payday-super-checker/v0.2.3\n  solomons-sword/v0.3.3\ndry run: nothing tagged\n"
        )
    );
    assert!(err.is_empty());
    read_only(&fake);
    assert!(fake.local_tags.is_empty());
    // Every check ran: both components' notes, tags, releases and required jobs.
    let shown = fake.calls.iter().filter(|call| call[1] == "show").count();
    assert_eq!(shown, 2 * 3);
    // Each component reads the jobs of both runs once, as Python's per-component cache did.
    let jobs = fake
        .calls
        .iter()
        .filter(|call| call.last().unwrap().ends_with("/jobs?per_page=100"))
        .count();
    assert_eq!(jobs, 2 * 2);
}

// Stops after tagging begins.

#[test]
fn releases_in_order_with_one_tag_per_push() {
    let mut fake = Fake::new();
    fake.conclusions
        .insert("payday-super-checker/v0.2.3".into(), "success".into());
    fake.conclusions
        .insert("solomons-sword/v0.3.3".into(), "success".into());
    let (code, out, err) = release(&mut fake, &["payday-super-checker", "solomons-sword"]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(
        fake.pushed,
        ["payday-super-checker/v0.2.3", "solomons-sword/v0.3.3"]
    );
    let at = |what: &dyn Fn(&[String]) -> bool| -> Vec<usize> {
        fake.calls
            .iter()
            .enumerate()
            .filter(|(_, call)| what(call))
            .map(|(at, _)| at)
            .collect()
    };
    let pushes = at(&|call| call[1] == "push");
    let polls = at(&|call| call.last().unwrap().ends_with("/runs/1"));
    // The second tag is pushed only after the first run is seen to finish.
    assert!(polls[0] < pushes[1]);
    let tags: Vec<&Vec<String>> = fake.calls.iter().filter(|call| call[1] == "tag").collect();
    assert_eq!(
        tags[0][2..],
        [
            "-a",
            "payday-super-checker/v0.2.3",
            "-m",
            "payday-super-checker v0.2.3",
            SHA
        ]
    );
    assert_eq!(
        out,
        format!(
            "main {SHA}\n  payday-super-checker/v0.2.3\n  solomons-sword/v0.3.3\n\
             payday-super-checker/v0.2.3: https://example.invalid/runs/1 (keep main frozen until it finishes)\n\
             payday-super-checker/v0.2.3: released\n\
             solomons-sword/v0.3.3: https://example.invalid/runs/2 (keep main frozen until it finishes)\n\
             solomons-sword/v0.3.3: released\n"
        )
    );
    assert!(fake.sleeps.is_empty());
}

#[test]
fn stops_when_main_moves_before_the_next_tag() {
    let mut fake = Fake::new();
    fake.conclusions
        .insert("payday-super-checker/v0.2.3".into(), "success".into());
    fake.move_main_after_push = true;
    let (code, _, err) = release(
        &mut fake,
        &[
            "payday-super-checker",
            "solomons-sword",
            "aus-accounting-mcp",
        ],
    );
    assert_eq!(code, 1);
    assert_eq!(
        err,
        format!(
            "release: main moved from {SHA} to {MOVED}, so solomons-sword/v0.3.3 was not tagged; \
             not tagged: aus-accounting-mcp/v0.6.1\n"
        )
    );
    assert_eq!(fake.pushed, ["payday-super-checker/v0.2.3"]);
}

#[test]
fn stops_when_no_run_starts() {
    let mut fake = Fake::new();
    let (code, _, err) = release(&mut fake, &["payday-super-checker", "solomons-sword"]);
    assert_eq!(code, 1);
    assert!(
        err.contains("no release-payday-super-checker.yml run after 60 seconds"),
        "{err}"
    );
    assert!(err.contains("not tagged: solomons-sword/v0.3.3"), "{err}");
    assert_eq!(fake.pushed, ["payday-super-checker/v0.2.3"]);
    assert_eq!(fake.sleeps, [5; 11]);
}

#[test]
fn stops_on_the_first_failed_run() {
    let mut fake = Fake::new();
    fake.conclusions
        .insert("payday-super-checker/v0.2.3".into(), "failure".into());
    fake.conclusions
        .insert("solomons-sword/v0.3.3".into(), "success".into());
    let (code, _, err) = release(&mut fake, &["payday-super-checker", "solomons-sword"]);
    assert_eq!(code, 1);
    assert!(
        err.contains("payday-super-checker/v0.2.3: release run https://example.invalid/runs/1 concluded failure"),
        "{err}"
    );
    assert!(err.contains("not tagged: solomons-sword/v0.3.3"), "{err}");
    assert_eq!(fake.pushed, ["payday-super-checker/v0.2.3"]);
}

#[test]
fn a_failure_on_the_last_component_leaves_none_untagged() {
    let mut fake = Fake::new();
    fake.answer(
        "push origin refs/tags/solomons-sword/v0.3.3",
        failed(1, "error: failed to push some refs\n"),
    );
    let (code, _, err) = release(&mut fake, &["solomons-sword"]);
    assert_eq!(code, 1);
    assert_eq!(
        err,
        "release: `git push origin refs/tags/solomons-sword/v0.3.3` failed: error: failed to push some refs; not tagged: none\n"
    );
    let mut fake = Fake::new();
    let message = format!("tag -a solomons-sword/v0.3.3 -m solomons-sword v0.3.3 {SHA}");
    fake.answer(&message, failed(128, "fatal: tag exists"));
    let (code, _, err) = release(&mut fake, &["solomons-sword"]);
    assert_eq!(code, 1);
    assert!(err.contains("fatal: tag exists; not tagged: none"), "{err}");
    assert!(fake.pushed.is_empty());
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "cohesive release workflow wait-loop test"
)]
fn waits_for_a_run_on_this_commit_and_for_it_to_finish() {
    let workflow_runs = format!(
        "api -H X-GitHub-Api-Version: 2026-03-10 repos/{REPO}/actions/workflows/release-solomons-sword.yml/runs?branch=solomons-sword/v0.3.3&event=push&per_page=1"
    );
    let run = format!("api -H X-GitHub-Api-Version: 2026-03-10 repos/{REPO}/actions/runs/7");
    // A run on another commit is not this tag's run.
    let mut fake = Fake::new();
    fake.answer(
        &workflow_runs,
        done(&format!(
            r#"{{"workflow_runs": [{{"id": 7, "head_sha": "{MOVED}"}}]}}"#
        )),
    );
    let (code, _, err) = release(&mut fake, &["solomons-sword"]);
    assert_eq!(code, 1);
    assert!(
        err.contains("no release-solomons-sword.yml run after 60 seconds"),
        "{err}"
    );
    // A run that never finishes is waited on 180 times, 20 seconds apart.
    let this_run =
        format!(r#"{{"workflow_runs": [{{"id": 7, "head_sha": "{SHA}", "html_url": "u7"}}]}}"#);
    let mut fake = Fake::new();
    fake.answer(&workflow_runs, done(&this_run));
    fake.answer(&run, done(r#"{"status": "in_progress"}"#));
    let (code, out, err) = release(&mut fake, &["solomons-sword"]);
    assert_eq!(code, 1);
    assert_eq!(
        err,
        "release: solomons-sword/v0.3.3: release run u7 has not finished; check it; not tagged: none\n"
    );
    assert!(
        out.contains("solomons-sword/v0.3.3: u7 (keep main frozen until it finishes)"),
        "{out}"
    );
    assert_eq!(fake.sleeps, [20; 180]);
    // A completed run without a conclusion has not succeeded.
    for (body, shown) in [
        (r#"{"status": "completed"}"#, "None"),
        (
            r#"{"status": "completed", "conclusion": "cancelled"}"#,
            "cancelled",
        ),
    ] {
        let mut fake = Fake::new();
        fake.answer(&workflow_runs, done(&this_run));
        fake.answer(&run, done(body));
        let (code, _, err) = release(&mut fake, &["solomons-sword"]);
        assert_eq!(code, 1);
        assert!(
            err.contains(&format!(
                "release run u7 concluded {shown}; not tagged: none"
            )),
            "{err}"
        );
    }
}

// Answers of an unexpected shape refuse (Python raised an exception) and tag nothing.

fn runs_listing() -> String {
    format!(
        "api -H X-GitHub-Api-Version: 2026-03-10 repos/{REPO}/actions/runs?head_sha={SHA}&per_page=100"
    )
}

fn jobs_listing(id: &str) -> String {
    format!(
        "api -H X-GitHub-Api-Version: 2026-03-10 repos/{REPO}/actions/runs/{id}/jobs?per_page=100"
    )
}

fn ci_run(fields: &str) -> String {
    format!(
        r#"{{"workflow_runs": [{{"head_sha": "{SHA}", "event": "push", "head_branch": "main", {fields}}}]}}"#
    )
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "table-driven malformed GitHub response test"
)]
fn refuses_github_answers_of_an_unexpected_shape() {
    let ci = ".github/workflows/ci.yml";
    for (endpoint, body, message) in [
        (
            format!("api -H X-GitHub-Api-Version: 2026-03-10 repos/{REPO}/immutable-releases"),
            "",
            "immutable-releases answered something that is not JSON",
        ),
        (
            format!("api -H X-GitHub-Api-Version: 2026-03-10 repos/{REPO}/immutable-releases"),
            "[]",
            "an answer is not an object where 'enabled' was expected",
        ),
        (
            runs_listing(),
            "[]",
            "an answer is not an object where 'total_count' was expected",
        ),
        (
            runs_listing(),
            r#"{"total_count": 101}"#,
            "solomons-sword: more than 100 runs for",
        ),
        (
            runs_listing(),
            r#"{"total_count": 100.5}"#,
            "more than 100 runs",
        ),
        (
            runs_listing(),
            r#"{"total_count": "5"}"#,
            "an answer has \"5\" where a count was expected",
        ),
        (
            runs_listing(),
            r#"{"total_count": null}"#,
            "an answer has null where a count was expected",
        ),
        (
            runs_listing(),
            r#"{"total_count": true}"#,
            "no push run of .github/workflows/ci.yml",
        ),
        (
            runs_listing(),
            "",
            "no push run of .github/workflows/ci.yml",
        ),
        (
            runs_listing(),
            r#"{"workflow_runs": null}"#,
            "an answer has null where a list was expected",
        ),
        (
            runs_listing(),
            r#"{"workflow_runs": "x"}"#,
            "an answer has \"x\" where a list was expected",
        ),
        (runs_listing(), r#"{"workflow_runs": ""}"#, "no push run of"),
        (runs_listing(), r#"{"workflow_runs": {}}"#, "no push run of"),
        (
            runs_listing(),
            r#"{"workflow_runs": [5]}"#,
            "an answer is not an object where 'head_sha' was expected",
        ),
        (
            runs_listing(),
            r#"{"workflow_runs": [{}]}"#,
            "an answer has no 'head_sha'",
        ),
        (
            runs_listing(),
            &*ci_run(r#""event": ["push"]"#).replacen(r#""event": "push", "#, "", 1),
            "an answer has [\"push\"] where an event was expected",
        ),
        (
            runs_listing(),
            &*ci_run(r#""path": 1"#).replacen(r#""event": "push""#, r#""event": 5"#, 1),
            "no push run of",
        ),
        (
            runs_listing(),
            &*ci_run(&format!(r#""path": "{ci}""#)),
            "an answer has no 'id'",
        ),
        (
            runs_listing(),
            &*ci_run(&format!(r#""path": "{ci}", "id": [1]"#)),
            "an answer has [1] where a run id was expected",
        ),
        (
            runs_listing(),
            &*ci_run(&format!(r#""path": "{ci}", "id": {{}}"#)),
            "an answer has {} where a run id was expected",
        ),
        (
            runs_listing(),
            &*ci_run(&format!(r#""path": "{ci}", "id": "run9", "html_url": "h""#)),
            "matches 0 jobs in h",
        ),
        (
            jobs_listing("101"),
            r#"{"jobs": {}}"#,
            "matches 0 jobs in https://example.invalid/ci/101",
        ),
        (
            jobs_listing("101"),
            r#"{"jobs": [1]}"#,
            "an answer is not an object where 'name' was expected",
        ),
        (
            jobs_listing("101"),
            r#"{"jobs": [{"name": "payday-super-checker / test (3.14)"}, {"name": "solomons-sword / test (3.14)", "conclusion": "", "status": "queued"}]}"#,
            "is queued in",
        ),
        (
            jobs_listing("101"),
            r#"{"jobs": [{"name": "solomons-sword / test (3.14)", "conclusion": 0}]}"#,
            "(3.14)' is None in",
        ),
        (
            jobs_listing("101"),
            r#"{"jobs": [{"name": "solomons-sword / test (3.14)", "conclusion": [], "status": false}]}"#,
            "(3.14)' is False in",
        ),
        (
            jobs_listing("101"),
            r#"{"jobs": [{"name": "solomons-sword / test (3.14)", "conclusion": 1.5}]}"#,
            "(3.14)' is 1.5 in",
        ),
        (
            jobs_listing("101"),
            r#"{"jobs": [{"name": "solomons-sword / test (3.14)", "conclusion": {"a": [null, true]}}]}"#,
            "(3.14)' is {'a': [None, True]} in",
        ),
        (
            jobs_listing("101"),
            r#"{"jobs": [{"name": "solomons-sword / test (3.14)", "conclusion": false, "status": "waiting"}]}"#,
            "(3.14)' is waiting in",
        ),
        (
            jobs_listing("101"),
            "not json",
            "answered something that is not JSON",
        ),
    ] {
        refuses(
            |f| f.answer(&endpoint, done(body)),
            message,
            &["solomons-sword"],
        );
    }
    // A run without a page address refuses when the address is needed.
    refuses(
        |f| {
            f.answer(
                &runs_listing(),
                done(&ci_run(&format!(r#""path": "{ci}", "id": 102"#))),
            )
        },
        "an answer has no 'html_url'",
        &["solomons-sword"],
    );
}

#[test]
fn refuses_a_release_run_answer_of_an_unexpected_shape() {
    let workflow_runs = format!(
        "api -H X-GitHub-Api-Version: 2026-03-10 repos/{REPO}/actions/workflows/release-solomons-sword.yml/runs?branch=solomons-sword/v0.3.3&event=push&per_page=1"
    );
    let run = format!("api -H X-GitHub-Api-Version: 2026-03-10 repos/{REPO}/actions/runs/7");
    for (runs, current, message) in [
        (
            r#"{"workflow_runs": {"a": 1}}"#,
            "",
            "an answer has {\"a\":1} where a list was expected",
        ),
        (
            r#"{"workflow_runs": 0}"#,
            "",
            "no release-solomons-sword.yml run after 60 seconds",
        ),
        (
            &*format!(r#"{{"workflow_runs": [{{"id": 7, "head_sha": "{SHA}"}}]}}"#),
            "",
            "an answer has no 'html_url'",
        ),
        (
            &*format!(r#"{{"workflow_runs": [{{"head_sha": "{SHA}", "html_url": "u"}}]}}"#),
            "",
            "an answer has no 'id'",
        ),
        (
            &*format!(
                r#"{{"workflow_runs": [{{"id": 7, "head_sha": "{SHA}", "html_url": "u"}}]}}"#
            ),
            "[]",
            "an answer is not an object where 'status' was expected",
        ),
    ] {
        let mut fake = Fake::new();
        fake.answer(&workflow_runs, done(runs));
        fake.answer(&run, done(current));
        let (code, _, err) = release(&mut fake, &["solomons-sword"]);
        assert_eq!(code, 1);
        assert!(
            err.contains(message) && err.ends_with("; not tagged: none\n"),
            "{err}"
        );
        assert_eq!(fake.pushed, ["solomons-sword/v0.3.3"]);
    }
}

#[test]
fn refuses_json_that_python_alone_read() {
    // Python's json module read NaN and Infinity; GitHub's API never sends them.
    refuses(
        |f| f.immutable = r#"{"enabled": true, "x": NaN}"#.into(),
        "immutable-releases answered something that is not JSON",
        &["--dry-run", "solomons-sword"],
    );
}

#[test]
fn takes_a_toml_1_1_pyproject() {
    // Python 3.14's tomllib read TOML 1.0 and failed on this; Python 3.15's reads it.
    let mut fake = Fake::new();
    fake.file(
        "packages/solomons-sword/pyproject.toml",
        "[project]\nname = \"solomons-sword\"\nversion = \"0.3.3\"\ndescription = \"\\e\"\n",
    );
    assert_eq!(release(&mut fake, &["--dry-run", "solomons-sword"]).0, 0);
}

#[test]
fn takes_the_date_times_python_holds() {
    let mut fake = Fake::new();
    fake.file(
        "packages/solomons-sword/pyproject.toml",
        "[project]\nname = \"solomons-sword\"\nversion = \"0.3.3\"\na = 0001-01-01\nb = 9999-12-31T23:59:59.999999Z\nc = 00:00:59\nd = [2020-02-29T12:00:00+23:59]\n",
    );
    assert_eq!(release(&mut fake, &["--dry-run", "solomons-sword"]).0, 0);
}

#[test]
fn reads_one_run_listed_under_two_spellings_of_its_id_once() {
    // Python's dictionary read `101` and `101.0` as one key.
    let ci = ".github/workflows/ci.yml";
    let run = |id: &str, path: &str| {
        format!(
            r#"{{"id": {id}, "path": "{path}", "head_sha": "{SHA}", "event": "push", "head_branch": "main", "html_url": "u"}}"#
        )
    };
    let listing = format!(
        r#"{{"total_count": 3, "workflow_runs": [{}, {}, {}]}}"#,
        run("101", ci),
        run("101.0", ci),
        run("102", ".github/workflows/boundaries.yml")
    );
    let mut fake = Fake::new();
    fake.answer(&runs_listing(), done(&listing));
    assert_eq!(release(&mut fake, &["--dry-run", "solomons-sword"]).0, 0);
    let asked = |id: &str| {
        fake.calls
            .iter()
            .filter(|call| call.last().unwrap().contains(&format!("runs/{id}/jobs")))
            .count()
    };
    assert_eq!((asked("101"), asked("101.0")), (1, 0));
}

// The command line, read as argparse read it.

fn parsed(args: &[&str]) -> (u8, String, String, Vec<Vec<String>>) {
    let mut fake = Fake::new();
    let (code, out, err) = release(&mut fake, args);
    (code, out, err, fake.calls)
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "table-driven release CLI argument parity test"
)]
fn reads_the_command_line_as_argparse_did() {
    // Released (dry run) with these components.
    let cases: &[(&[&str], &str)] = &[
        (
            &["--dry-run", "solomons-sword"],
            "  solomons-sword/v0.3.3\n",
        ),
        (
            &["solomons-sword", "--dry-run"],
            "  solomons-sword/v0.3.3\n",
        ),
        (&["--dry", "solomons-sword"], "  solomons-sword/v0.3.3\n"),
        (
            &["--d", "--dry-run", "solomons-sword", "payday-super-checker"],
            "  solomons-sword/v0.3.3\n  payday-super-checker/v0.2.3\n",
        ),
        (
            &["--dry-run", "--", "solomons-sword"],
            "  solomons-sword/v0.3.3\n",
        ),
        (
            &["--dry-run", "solomons-sword", "--"],
            "  solomons-sword/v0.3.3\n",
        ),
        (
            &["--dry-run", "solomons-sword", "--", "payday-super-checker"],
            "  solomons-sword/v0.3.3\n  payday-super-checker/v0.2.3\n",
        ),
    ];
    for (args, tags) in cases {
        let (code, out, err, _) = parsed(args);
        assert_eq!((code, err.as_str()), (0, ""), "{args:?}");
        assert_eq!(
            out,
            format!("main {SHA}\n{tags}dry run: nothing tagged\n"),
            "{args:?}"
        );
    }
    // Read as components, which then fail the name check.
    let cases: &[(&[&str], &str)] = &[
        (&["--dry-run", "--", "--dry-run"], "'--dry-run'"),
        (&["--dry-run", "--", "-h"], "'-h'"),
        (&["--dry-run", "-1"], "'-1'"),
        (&["--dry-run", "-1.5"], "'-1.5'"),
        (&["--dry-run", "-.5"], "'-.5'"),
        (&["--dry-run", "-7\n"], "'-7\\n'"),
        (&["--dry-run", "-1."], "'-1.'"),
        (&["--dry-run", "-1x"], "'-1x'"),
        (&["--dry-run", "-١"], "'-١'"),
        (&["--dry-run", "-x y"], "'-x y'"),
        (&["--dry-run", "--x y"], "'--x y'"),
        (&["--dry-run", "-"], "'-'"),
        (&["--dry-run", "--", "--", "a"], "'--'"),
    ];
    for (args, shown) in cases {
        let (code, _, err, _) = parsed(args);
        assert_eq!(code, 1, "{args:?}");
        assert_eq!(
            err,
            format!("release: {shown} is not a component name\n"),
            "{args:?}"
        );
    }
    // Help, before anything runs.
    let helps: &[&[&str]] = &[
        &["-h"],
        &["--help"],
        &["--he"],
        &["--h"],
        &["-hh"],
        &["-hx"],
        &["-hhx"],
        &["-h x"],
        &["a", "-h", "--bogus"],
        &["-h", "--dry-run=x"],
        &["-h", "--=x"],
    ];
    for args in helps {
        let (code, out, err, calls) = parsed(args);
        assert_eq!((code, err.as_str()), (0, ""), "{args:?}");
        assert!(
            out.starts_with("usage: ci-tools release [-h] [--dry-run] components"),
            "{out}"
        );
        assert!(calls.is_empty());
    }
    // Usage errors, before anything runs.
    let cases: &[(&[&str], &str)] = &[
        (&[], "the following arguments are required: components"),
        (
            &["--dry-run"],
            "the following arguments are required: components",
        ),
        (&["--"], "the following arguments are required: components"),
        (
            &["--dry-run=yes", "a"],
            "--dry-run=yes: ignored explicit argument",
        ),
        (
            &["--dry-run=", "a"],
            "--dry-run=: ignored explicit argument",
        ),
        (&["--dry=1", "a"], "--dry=1: ignored explicit argument"),
        (&["--help=1"], "--help=1: ignored explicit argument"),
        (&["-h-x"], "-h-x: ignored explicit argument"),
        (&["-h=x"], "-h=x: ignored explicit argument"),
        (&["-hh=x"], "-hh=x: ignored explicit argument"),
        (
            &["--=x", "-h"],
            "ambiguous option: --=x could match --help, --dry-run",
        ),
        (
            &["a", "--="],
            "ambiguous option: --= could match --help, --dry-run",
        ),
        (&["-.", "a"], "unrecognized arguments: -."),
        (&["a", "--bogus"], "unrecognized arguments: --bogus"),
        (&["-x", "a"], "unrecognized arguments: -x"),
        (&["---dry-run", "a"], "unrecognized arguments: ---dry-run"),
        (&["--dry-runs", "a"], "unrecognized arguments: --dry-runs"),
        (&["a", "--dry-run", "b"], "unrecognized arguments: b"),
        (&["a", "-x", "b", "c"], "unrecognized arguments: -x b c"),
    ];
    for (args, why) in cases {
        let (code, out, err, calls) = parsed(args);
        assert_eq!(code, 2, "{args:?}");
        assert!(out.is_empty());
        assert_eq!(
            err,
            format!(
                "usage: ci-tools release [-h] [--dry-run] components [components ...]\nci-tools release: error: {why}\n"
            ),
            "{args:?}"
        );
        assert!(calls.is_empty());
    }
}

// Safety: the real host.

#[test]
fn runs_only_git_and_gh() {
    let mut host = System {
        pypi: release::PYPI.into(),
    };
    for program in ["sh", "bash", "cmd", "curl", "git ", "./git"] {
        let error = host.run(program, &["-c", "true"]).err().unwrap();
        assert!(
            error.starts_with("release runs only git and gh, not '"),
            "{error}"
        );
    }
    let version = host.run("git", &["--version"]).ok().unwrap();
    assert_eq!(version.code, 0);
    assert!(
        version.stdout.starts_with("git version"),
        "{}",
        version.stdout
    );
}

#[test]
fn passes_each_argument_to_git_as_it_is() {
    // An argument vector, not a shell string: quotes, `;`, `$(...)` and
    // spaces reach git unchanged.
    let mut host = System {
        pypi: release::PYPI.into(),
    };
    let argument = "a b; $(echo c) | 'd' \"e\" `f` > g";
    let output = host
        .run("git", &["rev-parse", "--sq-quote", argument])
        .ok()
        .unwrap();
    assert_eq!(
        output.stdout.trim(),
        "'a b; $(echo c) | '\\''d'\\'' \"e\" `f` > g'"
    );
}

#[test]
fn reads_git_output_as_python_text_mode_did() {
    let directory = tempfile::tempdir().unwrap();
    let repository = directory.path().to_str().unwrap();
    let mut host = System {
        pypi: release::PYPI.into(),
    };
    assert_eq!(
        host.run("git", &["init", "-q", repository])
            .ok()
            .unwrap()
            .code,
        0
    );
    let mut blob = |bytes: &[u8]| {
        let file = directory.path().join("blob");
        std::fs::write(&file, bytes).unwrap();
        let hash = host
            .run("git", &["-C", repository, "hash-object", "-w", "blob"])
            .ok()
            .unwrap();
        host.run(
            "git",
            &["-C", repository, "cat-file", "blob", hash.stdout.trim()],
        )
    };
    assert_eq!(blob(b"a\r\nb\rc\n").ok().unwrap().stdout, "a\nb\nc\n");
    assert_eq!(
        blob(b"\xff").err().unwrap(),
        "git printed text that is not UTF-8"
    );
    let failed = host
        .run("git", &["-C", repository, "show", "HEAD:missing"])
        .ok()
        .unwrap();
    assert_ne!(failed.code, 0);
    assert!(!failed.stderr.is_empty());
}

/// Answers one HTTP request with `status` and returns the request line it read.
fn serve(status: u16) -> (String, std::thread::JoinHandle<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}/pypi", listener.local_addr().unwrap());
    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut request = Vec::new();
        let mut buffer = [0; 1024];
        while !request.ends_with(b"\r\n\r\n") {
            let read = stream.read(&mut buffer).unwrap();
            request.extend_from_slice(&buffer[..read]);
        }
        write!(
            stream,
            "HTTP/1.1 {status} X\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        )
        .unwrap();
        String::from_utf8(request)
            .unwrap()
            .lines()
            .next()
            .unwrap()
            .to_owned()
    });
    (base, server)
}

#[test]
fn asks_pypi_for_the_release_page() {
    for status in [200, 404, 503] {
        let (base, server) = serve(status);
        let mut host = System { pypi: base };
        assert_eq!(host.pypi("solomons-sword", "0.3.3"), Ok(status));
        assert_eq!(
            server.join().unwrap(),
            "GET /pypi/solomons-sword/0.3.3/json HTTP/1.1"
        );
    }
    let closed = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();
    let mut host = System {
        pypi: format!("http://{closed}/pypi"),
    };
    let error = host.pypi("solomons-sword", "0.3.3").err().unwrap();
    assert!(error.starts_with("PyPI could not be reached: "), "{error}");
    assert_eq!(release::PYPI, "https://pypi.org/pypi");
}

#[test]
fn sleeps_for_the_seconds_asked() {
    let mut host = System {
        pypi: release::PYPI.into(),
    };
    let start = std::time::Instant::now();
    host.sleep(0);
    assert!(start.elapsed().as_secs() < 1);
    assert_eq!(
        (
            release::RUN_START_POLLS,
            release::RUN_START_SECONDS,
            release::RUN_END_POLLS,
            release::RUN_END_SECONDS
        ),
        (12, 5, 180, 20)
    );
}

#[test]
fn reads_no_file_or_environment_value() {
    // The release reads files only from main's commit, through git, and no
    // token or other environment value: gh holds its own login.
    let source = [
        include_str!("../src/release/mod.rs"),
        include_str!("../src/release/args.rs"),
        include_str!("../src/release/check.rs"),
        include_str!("../src/release/python.rs"),
    ]
    .concat();
    for forbidden in [
        "env::",
        "fs::",
        "File::",
        "read_to_string",
        "option_env!",
        "env!(",
    ] {
        assert!(
            !source.contains(forbidden),
            "the release module uses {forbidden}"
        );
    }
    let main = include_str!("../src/main.rs");
    assert!(
        !main.contains("env::var"),
        "main.rs reads an environment variable"
    );
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "cohesive release subcommand dispatch integration test"
)]
fn the_command_runs_release_from_its_name() {
    let command = env!("CARGO_BIN_EXE_ci-tools");
    let out = Command::new(command).arg("release").output().unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(
        String::from_utf8(out.stderr)
            .unwrap()
            .contains("required: components")
    );
    let out = Command::new(command)
        .args(["release", "--help"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    assert!(
        String::from_utf8(out.stdout)
            .unwrap()
            .starts_with("usage: ci-tools release")
    );
    // Without git or gh on PATH it refuses at the first GitHub call.
    let out = Command::new(command)
        .args(["release", "--dry-run", "solomons-sword"])
        .env("PATH", "")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(
        String::from_utf8(out.stderr)
            .unwrap()
            .starts_with("release: gh could not run: ")
    );
    // A name that is not UTF-8 is read lossily and refused as a name: stub git
    // and gh answer the checks that come before it.
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        use std::os::unix::fs::PermissionsExt;
        let bin = tempfile::tempdir().unwrap();
        for program in ["git", "gh"] {
            let path = bin.path().join(program);
            std::fs::write(
                &path,
                "#!/bin/sh\ncase \"$1\" in\n  ls-remote) echo \"aaaa refs/heads/main\";;\n  api) echo '{\"enabled\": true}';;\nesac\n",
            )
            .unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let name = std::ffi::OsStr::from_bytes(b"\xff");
        let out = Command::new(command)
            .arg("release")
            .arg("--")
            .arg(name)
            .env("PATH", bin.path())
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(1));
        assert_eq!(
            String::from_utf8(out.stderr).unwrap(),
            "release: '\u{fffd}' is not a component name\n"
        );
    }
}
