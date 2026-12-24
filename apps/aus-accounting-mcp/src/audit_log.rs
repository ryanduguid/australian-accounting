// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Optional PII-free JSONL audit log for tool invocations.
//! Records only UTC timestamp, transport, per-session opaque hash, tool name
//! and outcome (`ok` or `error`); never amounts, names, TFNs, BSBs or arguments.

use serde_json::json;
use sha2::{Digest, Sha256};
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{LazyLock, Mutex};

static SESSION_COUNTER: AtomicU64 = AtomicU64::new(1);
static AUDIT_PATH: LazyLock<Mutex<Option<PathBuf>>> = LazyLock::new(|| Mutex::new(None));

/// Whether the last write failed, and so has been reported.
static FAILURE_REPORTED: AtomicBool = AtomicBool::new(false);

/// Generates a unique per-session seed from PID, monotonic counter and UTC nanos.
pub fn new_session_seed() -> String {
    let seq = SESSION_COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let nanos = jiff::Timestamp::now().as_nanosecond();
    format!("{pid}:{seq}:{nanos}")
}

/// Generates a fresh opaque 16-hex-char session hash with zero shared mutable seed state.
pub fn new_session_hash() -> String {
    opaque_hash(&new_session_seed())
}

/// Configures the optional JSONL audit log file path.
///
/// # Errors
///
/// Returns the error if the file cannot be opened for writing.
pub fn configure(path: PathBuf) -> std::io::Result<()> {
    open(&path)?;
    *AUDIT_PATH.lock().expect("audit log path") = Some(path);
    Ok(())
}

fn open(path: &Path) -> std::io::Result<File> {
    OpenOptions::new().create(true).append(true).open(path)
}

/// Clears the optional JSONL audit log path (used by tests).
#[cfg(test)]
pub(crate) fn clear() {
    *AUDIT_PATH.lock().expect("audit log path") = None;
}

/// Computes a short opaque SHA-256 hex digest (16 hex chars) from a session seed.
pub fn opaque_hash(seed: &str) -> String {
    let digest = Sha256::digest(seed.as_bytes());
    let mut out = String::with_capacity(16);
    for byte in &digest[..8] {
        use std::fmt::Write as _;
        let _ = write!(out, "{byte:02x}");
    }
    out
}

/// Appends one PII-free JSONL record if `--audit-log` was configured.
///
/// The client chooses the name, so one that is not a tool is recorded as `unknown`.
/// Each run of failed writes is reported once on stderr.
pub fn record_if_enabled(session_hash: &str, transport: &str, tool: &str, ok: bool) {
    let path = AUDIT_PATH.lock().expect("audit log path").clone();
    if let Some(path) = path {
        let tool = crate::contracts::tool(tool).map_or("unknown", |_| tool);
        let written = append_record(&path, session_hash, transport, tool, ok);
        let reported = FAILURE_REPORTED.swap(written.is_err(), Ordering::Relaxed);
        if let Err(error) = written
            && !reported
        {
            // `eprintln!` panics if stderr is closed, which would lose the tool's answer.
            let _ = writeln!(
                std::io::stderr(),
                "aus-accounting-mcp: calls are missing from the audit log: {error}"
            );
        }
    }
}

/// Appends one PII-free JSONL record to `path`.
pub fn append_record(
    path: &Path,
    session_hash: &str,
    transport: &str,
    tool: &str,
    ok: bool,
) -> std::io::Result<()> {
    let timestamp = jiff::Timestamp::now().to_string();
    let entry = json!({
        "timestamp": timestamp,
        "transport": transport,
        "session_hash": session_hash,
        "tool": tool,
        "outcome": if ok { "ok" } else { "error" },
    });
    // One write per record, so that calls made together do not mix their lines.
    open(path)?.write_all(format!("{entry}\n").as_bytes())
}
