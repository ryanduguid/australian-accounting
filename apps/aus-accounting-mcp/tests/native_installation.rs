// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Distribution checks use a copied server, registered tools and an empty PATH.
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

#[path = "native_installation/builder.rs"]
mod builder;

struct Directory(PathBuf);
impl Directory {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = std::env::temp_dir().canonicalize().unwrap().join(format!(
            "native-mcp-installation-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}
/// Removes the folder. Windows can hold a stopped server's program for a moment
/// after it exits, so a refusal there is tried again for up to 10 seconds.
fn remove(folder: &Path) -> std::io::Result<()> {
    let end = Instant::now() + Duration::from_secs(10);
    loop {
        match fs::remove_dir_all(folder) {
            Err(_) if cfg!(windows) && Instant::now() < end => {
                thread::sleep(Duration::from_millis(100));
            }
            done => return done,
        }
    }
}
impl Drop for Directory {
    fn drop(&mut self) {
        let cleanup = self.0.canonicalize().and_then(|resolved| {
            if resolved == self.0 {
                remove(&resolved)
            } else {
                Err(std::io::Error::other("owned temporary path changed"))
            }
        });
        if !thread::panicking() {
            cleanup.unwrap();
        }
    }
}

struct Server {
    child: Child,
    lines: mpsc::Receiver<String>,
    reader: Option<thread::JoinHandle<()>>,
    next_id: u32,
}
impl Server {
    fn start(binary: &Path, cwd: &Path, rulings: Option<&Path>) -> Self {
        let mut command = Command::new(binary);
        command.current_dir(cwd).env("PATH", "");
        for name in aus_accounting_mcp::resources::RETRIEVAL_FOLDERS {
            command.env_remove(name);
        }
        if let Some(root) = rulings {
            command.env("AUS_ACCOUNTING_RULINGS_ROOT", root);
        }
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .unwrap();
        let stdout = child.stdout.take().unwrap();
        let (sender, lines) = mpsc::channel();
        let reader = thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let Ok(line) = line else { break };
                if sender.send(line).is_err() {
                    break;
                }
            }
        });
        let mut server = Self {
            child,
            lines,
            reader: Some(reader),
            next_id: 0,
        };
        let hello = server.request(
            "initialize",
            json!({
                "protocolVersion":"2025-11-25", "capabilities":{},
                "clientInfo":{"name":"native-installation-check","version":"1"}
            }),
        );
        assert_eq!(hello["serverInfo"]["version"], aus_accounting_mcp::VERSION);
        server.send(json!({"jsonrpc":"2.0","method":"notifications/initialized"}));
        server
    }
    fn send(&mut self, request: Value) {
        let stdin = self.child.stdin.as_mut().unwrap();
        writeln!(stdin, "{request}").unwrap();
        stdin.flush().unwrap();
    }
    fn request(&mut self, method: &str, params: Value) -> Value {
        let id = self.next_id;
        self.next_id += 1;
        self.send(json!({"jsonrpc":"2.0","id":id,"method":method,"params":params}));
        let line = self
            .lines
            .recv_timeout(Duration::from_secs(10))
            .expect("bounded MCP reply");
        let reply: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(reply["id"], id, "{reply}");
        assert!(reply.get("error").is_none(), "{reply}");
        reply.get("result").expect("JSON-RPC result").clone()
    }
    fn resource(&mut self, uri: &str) -> Value {
        let result = self.request("resources/read", json!({"uri":uri}));
        assert_eq!(result["contents"].as_array().unwrap().len(), 1);
        assert_eq!(result["contents"][0]["uri"], uri);
        serde_json::from_str(result["contents"][0]["text"].as_str().unwrap()).unwrap()
    }
    fn tool(&mut self, name: &str, arguments: Value) -> Value {
        let result = self.request("tools/call", json!({"name":name,"arguments":arguments}));
        assert_eq!(result["isError"], false, "{name}: {result}");
        let data = result["structuredContent"]
            .as_object()
            .expect("structured evidence");
        let text: Value =
            serde_json::from_str(result["content"][0]["text"].as_str().unwrap()).unwrap();
        assert_eq!(
            &text,
            &Value::Object(data.clone()),
            "text and structured evidence"
        );
        Value::Object(data.clone())
    }
    fn finish(&mut self) {
        self.child.stdin.take();
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                assert!(status.success());
                break;
            }
            assert!(Instant::now() < deadline, "server did not exit after EOF");
            thread::sleep(Duration::from_millis(10));
        }
        self.reader.take().unwrap().join().unwrap();
        assert!(self.lines.try_recv().is_err(), "unsolicited reply");
    }
}
impl Drop for Server {
    fn drop(&mut self) {
        self.child.stdin.take();
        let _ = self.child.kill();
        let _ = self.child.wait();
        if let Some(reader) = self.reader.take() {
            let _ = reader.join();
        }
    }
}
fn installed_server(root: &Path) -> (PathBuf, PathBuf) {
    let bin = root.join("bin");
    let empty = root.join("empty");
    fs::create_dir(&bin).unwrap();
    fs::create_dir(&empty).unwrap();
    let server = bin.join(format!(
        "aus-accounting-mcp{}",
        std::env::consts::EXE_SUFFIX
    ));
    fs::copy(env!("CARGO_BIN_EXE_aus-accounting-mcp"), &server).unwrap();
    (server, empty)
}

fn check_versions(server: &mut Server) {
    let versions = server.resource("aus-accounting://component-versions");
    assert_eq!(versions["server"]["version"], aus_accounting_mcp::VERSION);
    let engines = versions["engines"].as_array().unwrap();
    let expected_versions = [
        ("ato-benchmark-compare", ato_benchmark_compare::VERSION),
        ("payday-super-checker", payday_super_checker::VERSION),
        ("div7a-loan-review", div7a_loan_review::VERSION),
        (
            "australian-tax-calculators",
            australian_tax_calculators::engine::VERSION,
        ),
        ("gst-review", gst_review::VERSION),
        ("lodgment-calendar", lodgment_calendar::VERSION),
    ];
    assert_eq!(engines.len(), expected_versions.len());
    for (name, version) in expected_versions {
        let matched: Vec<_> = engines
            .iter()
            .filter(|e| e["distribution"] == name)
            .collect();
        assert_eq!(matched.len(), 1, "{name}");
        assert_eq!(matched[0]["version"], version, "{name}");
    }
}

fn check_example(server: &mut Server, kind: &str, entry: &Value) {
    let example = &entry["example"]["facts"];
    let result = server.tool(
        "calculate_tax_worksheet",
        json!({"facts":example,"file_note":true}),
    );
    check_identity(kind, entry, &result);
    assert_eq!(result["scope"], entry["scope"], "{kind}");
    assert!(
        result["file_note"]
            .as_str()
            .unwrap()
            .contains(entry["scope"].as_str().unwrap())
    );

    check_note(example, &result, &entry["source_passage"]);
}

fn check_refusal(server: &mut Server, kind: &str, id: &str, facts: &Value) {
    // The unmodified example must still produce the exact refusal.
    let reply = server.request(
        "tools/call",
        json!({"name":"calculate_tax_worksheet","arguments":{"facts":facts}}),
    );
    let error = engine_result(kind, facts).unwrap_err();
    assert_eq!(reply["isError"], true, "{kind} {id}");
    assert_eq!(
        reply["content"][0]["text"],
        format!("Error executing tool calculate_tax_worksheet: {error}")
    );
}

fn apply_overrides(kind: &str, period: &Value, facts: &mut Value, changes: &Value) {
    let id = period["id"].as_str().unwrap();
    for (field, value) in changes.as_object().unwrap() {
        assert!(
            period["arguments"].get(field).is_none(),
            "{kind} {id} changes period"
        );
        if value.is_null() {
            facts.as_object_mut().unwrap().shift_remove(field).unwrap();
        } else {
            facts[field] = value.clone();
        }
    }
}

fn check_periods(
    server: &mut Server,
    kind: &str,
    entry: &Value,
    overrides: &mut Value,
) -> (usize, usize) {
    let example = &entry["example"]["facts"];
    let mut refusals = 0;
    let periods = entry["supported_periods"].as_array().unwrap();
    assert!(!periods.is_empty(), "{kind}");
    for period in periods {
        let mut facts = example.clone();
        facts
            .as_object_mut()
            .unwrap()
            .extend(period["arguments"].as_object().unwrap().clone());
        let id = period["id"].as_str().unwrap();
        if let Some(changes) = overrides
            .get_mut(kind)
            .and_then(Value::as_object_mut)
            .and_then(|periods| periods.shift_remove(id))
        {
            check_refusal(server, kind, id, &facts);
            refusals += 1;
            apply_overrides(kind, period, &mut facts, &changes);
        }
        let expected =
            engine_result(kind, &facts).unwrap_or_else(|error| panic!("{kind} {id}: {error}"));
        let result = server.tool("calculate_tax_worksheet", json!({"facts":facts}));
        check_identity(kind, entry, &result);
        assert_eq!(result, expected, "{kind} {id}");
    }
    (periods.len(), refusals)
}

#[test]
fn installed_binary_exercises_every_advertised_worksheet_period() {
    let directory = Directory::new();
    let (binary, empty) = installed_server(&directory.0);
    let mut server = Server::start(&binary, &empty, None);
    check_versions(&mut server);
    let scope = server.resource("aus-accounting://scope");
    let catalogue = scope["calculation_worksheets"].as_object().unwrap();
    assert_eq!(
        scope["calculation_worksheets"],
        australian_tax_calculators::engine::worksheet_catalogue()
    );
    let mut calls = 0;
    // Synthetic overrides only for examples whose other facts no longer fit
    // the requested period. Null removes an optional input from the example.
    let mut overrides: Value =
        serde_json::from_str(include_str!("fixtures/native/worksheet-periods.json")).unwrap();
    let mut refusals = 0;
    for (kind, entry) in catalogue {
        check_example(&mut server, kind, entry);
        let (periods, rejected) = check_periods(&mut server, kind, entry, &mut overrides);
        calls += periods;
        refusals += rejected;
    }
    for (kind, unused) in overrides.as_object().unwrap() {
        assert!(
            unused.as_object().unwrap().is_empty(),
            "unused {kind} fixtures: {unused}"
        );
    }
    server.finish();
    assert_eq!(fs::read_dir(&empty).unwrap().count(), 0);
    println!(
        "Installed native server: {} worksheet kinds, {calls} successful period calls and {refusals} separate engine refusals, 6 linked engine identities; synthetic examples, not tax validation.",
        catalogue.len()
    );
}

#[test]
#[ignore = "requires FADDEN_SETUP_BINARY built with the corpus builder's fake-http feature"]
fn native_builder_fabricated_page_reaches_registered_mcp_citation_tools() {
    let directory = Directory::new();
    let (binary, empty) = installed_server(&directory.0);
    let html = include_str!("fixtures/native/setup-ruling.html");
    let corpus = builder::build_corpus(&directory.0, &binary, html);
    let mut server = Server::start(&binary, &empty, Some(&corpus));
    let (found, read) = builder::check_citation(&mut server, html);
    server.finish();
    assert_eq!(fs::read_dir(&empty).unwrap().count(), 0);
    // The explicitly selected evidence directory survives success or failure.
    // Default runs remain temporary, including this inspection report.
    let report = json!({
        "synthetic": true,
        "network_requests": 0,
        "scope": "Fabricated HTML through the actual native builder and registered MCP retrieval tools.",
        "limits": "No live capture, current-law verification, model behaviour or publication is established.",
        "search": found,
        "read": read
    });
    {
        let mut file = fs::File::options()
            .write(true)
            .create_new(true)
            .open(corpus.join("setup-report.json"))
            .unwrap();
        serde_json::to_writer_pretty(&mut file, &report).unwrap();
        file.write_all(b"\n").unwrap();
    }
    println!(
        "Fabricated HTML passed through the actual native builder and registered MCP search/read citation; scripted HTTP only, no live capture or current-law validation."
    );
}

fn check_note(facts: &Value, result: &Value, passage: &Value) {
    static NUMBER: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"\d+(?:\.\d+)?").unwrap());
    let mut result = result.clone();
    let note = result
        .as_object_mut()
        .unwrap()
        .shift_remove("file_note")
        .unwrap();
    let note = note.as_str().unwrap();
    assert_eq!(
        note.lines()
            .filter(|line| line.starts_with("## "))
            .collect::<Vec<_>>(),
        [
            "## Facts relied on",
            "## Calculation",
            "## Assumptions",
            "## Provisions and sources",
            "## Open issues"
        ]
    );
    for (name, value) in result["amounts"].as_object().unwrap() {
        assert!(note.contains(&format!("| `{name}` | {} |", value.as_str().unwrap())));
    }
    let stated = format!("{facts}{result}{passage}");
    let numbers: std::collections::BTreeSet<_> =
        NUMBER.find_iter(&stated).map(|m| m.as_str()).collect();
    for number in NUMBER.find_iter(note) {
        assert!(
            numbers.contains(number.as_str()),
            "unstated number {number:?} in {note}"
        );
    }
}

fn engine_result(kind: &str, facts: &Value) -> Result<Value, String> {
    let mut arguments = facts.clone();
    assert_eq!(
        arguments
            .as_object_mut()
            .unwrap()
            .shift_remove("kind")
            .unwrap(),
        kind
    );
    australian_tax_calculators::api::evaluate(&kind.replace('_', "-"), &arguments)
}

fn check_identity(kind: &str, entry: &Value, result: &Value) {
    assert_eq!(result["calculation"], kind);
    assert_eq!(result["source_checked"], entry["source_checked"], "{kind}");
    assert_eq!(
        result["engine_version"],
        australian_tax_calculators::engine::VERSION
    );
    assert!(!result["warnings"].as_array().unwrap().is_empty(), "{kind}");
}
