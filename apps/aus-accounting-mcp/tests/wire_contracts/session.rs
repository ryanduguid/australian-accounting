// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use super::*;

struct Server {
    child: Child,
    reader: Option<thread::JoinHandle<std::io::Result<()>>>,
}
impl Drop for Server {
    fn drop(&mut self) {
        self.child.stdin.take();
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn configure(session: &Value, directory: &SessionDirectory) -> (Command, usize) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_aus-accounting-mcp"));
    for name in aus_accounting_mcp::resources::RETRIEVAL_FOLDERS {
        command.env_remove(name);
    }
    let mut configured = false;
    let mut reference_folders = 0;
    if let Some(folders) = session["retrieval_files"].as_object() {
        for (name, files) in folders {
            assert!(aus_accounting_mcp::resources::RETRIEVAL_FOLDERS.contains(&name.as_str()));
            let root = directory.0.join(format!("reference-{reference_folders}"));
            std::fs::create_dir(&root).unwrap();
            for (relative, text) in files.as_object().unwrap() {
                let relative = std::path::Path::new(relative);
                assert!(
                    !relative.is_absolute()
                        && relative
                            .components()
                            .all(|c| matches!(c, std::path::Component::Normal(_)))
                );
                let target = root.join(relative);
                std::fs::create_dir_all(target.parent().unwrap()).unwrap();
                std::fs::write(target, text.as_str().unwrap()).unwrap();
            }
            command.env(name, &root);
            reference_folders += 1;
        }
    }
    if let Some(folders) = session["retrieval_folders"].as_object() {
        for (name, exists) in folders {
            assert!(aus_accounting_mcp::resources::RETRIEVAL_FOLDERS.contains(&name.as_str()));
            let exists = exists.as_bool().unwrap();
            let path = directory
                .0
                .join(if exists { "configured" } else { "missing" });
            if exists && !configured {
                std::fs::create_dir(&path).unwrap();
                configured = true;
            }
            command.env(name, path);
        }
    }
    (command, usize::from(configured) + reference_folders)
}

fn forward_replies(stdout: impl BufRead, tx: mpsc::Sender<String>) -> std::io::Result<()> {
    for line in stdout.lines() {
        if tx.send(line?).is_err() {
            break;
        }
    }
    Ok(())
}

#[test]
fn invalid_utf8_after_the_last_reply_is_not_eof() {
    let (tx, rx) = mpsc::channel();
    let result = forward_replies(&b"{}\n\xff\n"[..], tx);
    assert_eq!(rx.try_recv().unwrap(), "{}");
    assert_eq!(result.unwrap_err().kind(), std::io::ErrorKind::InvalidData);
}

fn start(mut command: Command, directory: &SessionDirectory) -> (Server, mpsc::Receiver<String>) {
    let mut child = command
        .current_dir(&directory.0)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let stdout = child.stdout.take().unwrap();
    let (tx, rx) = mpsc::channel();
    let reader = thread::spawn(move || forward_replies(BufReader::new(stdout), tx));
    let server = Server {
        child,
        reader: Some(reader),
    };
    (server, rx)
}

fn check_assertions(
    exchange: &Value,
    actual: &Value,
    directory: &SessionDirectory,
    folders: usize,
) {
    if let Some(assertions) = exchange["assertions"].as_object() {
        assert_eq!(actual["id"], exchange["request"]["id"]);
        assert_eq!(actual["jsonrpc"], "2.0");
        for (pointer, expected) in assertions {
            let mut expected = expected.clone();
            if pointer == "/result/serverInfo"
                && let Some(version) = expected.get_mut("version")
            {
                *version = json!(env!("CARGO_PKG_VERSION"));
            }
            assert_eq!(
                actual.pointer(pointer),
                Some(&expected),
                "{pointer}: {actual}"
            );
        }
        for pointer in exchange["absent"].as_array().unwrap() {
            assert!(
                actual.pointer(pointer.as_str().unwrap()).is_none(),
                "{actual}"
            );
        }
        if let Some(message) = exchange["message_contains"].as_str() {
            assert!(
                actual["result"]["content"][0]["text"]
                    .as_str()
                    .unwrap()
                    .contains(message),
                "{actual}"
            );
        }
        assert_eq!(
            std::fs::read_dir(&directory.0).unwrap().count(),
            folders,
            "tool wrote into its working directory"
        );
    }
}

fn check_pack(
    exchange: &Value,
    actual: &Value,
    size: usize,
    full_pack: &mut Option<(Value, usize)>,
) {
    let payload = &actual["result"]["structuredContent"];
    if exchange["request"]["params"]["arguments"]["response_detail"] == "full" {
        *full_pack = Some((payload.clone(), size));
    } else {
        let (full, bytes) = full_pack.as_ref().unwrap();
        assert_eq!(payload, full);
        assert!(
            (size as f64) < (*bytes as f64) * 0.55,
            "compact response did not reduce wire size"
        );
    }
}

// An empty queue can still have a live reader with a final line to send.
fn output_closed(rx: &mpsc::Receiver<String>, timeout: Duration) -> bool {
    matches!(
        rx.recv_timeout(timeout),
        Err(mpsc::RecvTimeoutError::Disconnected)
    )
}

#[test]
fn an_idle_reader_does_not_prove_the_server_is_silent() {
    let (tx, rx) = mpsc::channel();
    assert!(!output_closed(&rx, Duration::ZERO));
    tx.send("late reply".into()).unwrap();
    drop(tx);
    assert!(!output_closed(&rx, Duration::ZERO));
    assert!(output_closed(&rx, Duration::ZERO));
}

fn finish(mut server: Server, rx: mpsc::Receiver<String>, label: &Value) {
    server.child.stdin.take();
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    let status = loop {
        if let Some(status) = server.child.try_wait().unwrap() {
            break status;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "server failed to exit after EOF"
        );
        thread::sleep(Duration::from_millis(10));
    };
    assert!(status.success(), "{}: nonzero exit after EOF", label);
    assert!(
        output_closed(&rx, Duration::from_secs(10)),
        "unsolicited response or reader still open after session closed"
    );
    // Only join after the reader closes the channel. A pipe kept open must
    // not turn a timeout into an unbounded wait during panic cleanup.
    server
        .reader
        .take()
        .unwrap()
        .join()
        .expect("stdio reader joined")
        .expect("server stdout must be readable UTF-8");
}

fn receive(rx: &mpsc::Receiver<String>, label: &Value, exchange: &Value) -> String {
    rx.recv_timeout(Duration::from_secs(10))
        .unwrap_or_else(|e| panic!("{label} {}: {e}", exchange["request"]["method"]))
}

pub(super) fn replay_observed(
    sessions: &[Value],
    mut observe: impl FnMut(&Value, &Value),
) -> usize {
    let mut replies = 0;
    for session in sessions {
        let directory = SessionDirectory::new();
        let (command, folders) = configure(session, &directory);
        let (mut server, rx) = start(command, &directory);
        let mut full_pack: Option<(Value, usize)> = None;
        for exchange in session["exchanges"].as_array().unwrap() {
            let stdin = server.child.stdin.as_mut().unwrap();
            writeln!(stdin, "{}", exchange["request"]).unwrap();
            stdin.flush().unwrap();
            if exchange.get("expected").is_some() || exchange.get("assertions").is_some() {
                let line = receive(&rx, &session["label"], exchange);
                let actual: Value =
                    serde_json::from_str(&line).expect("stdio must contain JSON-RPC only");
                observe(exchange, &actual);
                check_assertions(exchange, &actual, &directory, folders);
                if session["label"] == "large-evidence-pack-full-and-compact"
                    && exchange["request"]["method"] == "tools/call"
                {
                    check_pack(exchange, &actual, line.len(), &mut full_pack);
                }
                expected::check(&session["label"], exchange, actual);
                replies += 1;
            }
            if let Some(ms) = exchange["quiet_ms"].as_u64() {
                assert!(
                    matches!(
                        rx.recv_timeout(Duration::from_millis(ms)),
                        Err(mpsc::RecvTimeoutError::Timeout)
                    ),
                    "unexpected post-cancel response"
                );
            }
        }
        finish(server, rx, &session["label"]);
        assert_eq!(
            std::fs::read_dir(&directory.0).unwrap().count(),
            folders,
            "server wrote files in its working directory"
        );
    }
    replies
}
