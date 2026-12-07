// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Optional PII-free JSONL audit log for tool invocations.
//! Records only UTC timestamp, opaque session/entity hash, tool name and
//! outcome (`ok` or `error`) — never amounts, names, TFNs, BSBs or arguments.

use serde_json::json;
use sha2::{Digest, Sha256};
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};

static AUDIT_PATH: LazyLock<Mutex<Option<PathBuf>>> = LazyLock::new(|| Mutex::new(None));

/// Configures the optional JSONL audit log file path.
pub fn configure(path: PathBuf) {
    *AUDIT_PATH.lock().expect("audit log path") = Some(path);
}

/// Computes a short opaque SHA-256 hex digest (16 hex chars) from a session or entity seed.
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
pub fn record_if_enabled(tool: &str, session_seed: &str, ok: bool) {
    let path = AUDIT_PATH.lock().expect("audit log path").clone();
    if let Some(path) = path {
        let _ = append_record(&path, tool, session_seed, ok);
    }
}

/// Appends one PII-free JSONL record to `path`.
pub fn append_record(path: &Path, tool: &str, session_seed: &str, ok: bool) -> std::io::Result<()> {
    let timestamp = jiff::Timestamp::now().to_string();
    let entry = json!({
        "timestamp": timestamp,
        "session_hash": opaque_hash(session_seed),
        "tool": tool,
        "outcome": if ok { "ok" } else { "error" },
    });
    let mut file = OpenOptions::new().create(true).append(true).open(path)?;
    writeln!(file, "{entry}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn audit_log_writes_pii_free_jsonl_records() {
        let dir = std::env::temp_dir().join(format!("aus-mcp-audit-{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        let path = dir.join("audit.jsonl");
        let _ = fs::remove_file(&path);

        configure(path.clone());
        record_if_enabled("refuse_div7a", "session-synthetic-1", true);
        record_if_enabled("review_div7a_loan", "session-synthetic-1", false);
        *AUDIT_PATH.lock().expect("audit log path") = None;

        let contents = fs::read_to_string(&path).unwrap();
        let lines: Vec<serde_json::Value> = contents
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0]["tool"], "refuse_div7a");
        assert_eq!(lines[0]["outcome"], "ok");
        assert_eq!(lines[1]["tool"], "review_div7a_loan");
        assert_eq!(lines[1]["outcome"], "error");
        assert_eq!(lines[0]["session_hash"], lines[1]["session_hash"]);
        assert_eq!(lines[0]["session_hash"].as_str().unwrap().len(), 16);
        assert!(!contents.contains("session-synthetic-1"));

        let _ = fs::remove_file(&path);
        let _ = fs::remove_dir(&dir);
    }
}
