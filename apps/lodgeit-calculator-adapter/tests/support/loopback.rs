// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! The loopback listener `cli_paths.rs`, `evidence.rs` and `module_paths.rs` share:
//! conftest.py's `stub` and `stub_config`.
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use num_bigint::BigInt;

use lodgeit_calculator_adapter::config::AdapterConfig;
use lodgeit_calculator_adapter::pyjson::{self, Json, Layout};

struct StubState {
    status: u16,
    body: Vec<u8>,
    openapi: Option<Vec<u8>>,
    requests: Vec<String>,
}

pub struct Stub {
    pub base_url: String,
    state: Arc<Mutex<StubState>>,
}

impl Stub {
    pub fn start() -> Stub {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind a loopback port");
        let port = listener.local_addr().expect("a local address").port();
        let state = Arc::new(Mutex::new(StubState {
            status: 200,
            body: b"{}".to_vec(),
            openapi: None,
            requests: Vec::new(),
        }));
        let shared = Arc::clone(&state);
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                serve(stream, &shared);
            }
        });
        Stub {
            base_url: format!("http://127.0.0.1:{port}"),
            state,
        }
    }

    pub fn respond(&self, payload: &Json, status: u16) {
        let mut state = self.state.lock().expect("stub state");
        state.status = status;
        state.body = pyjson::dumps(payload, Layout::Canonical).into_bytes();
    }

    pub fn respond_openapi(&self, payload: &Json) {
        self.state.lock().expect("stub state").openapi =
            Some(pyjson::dumps(payload, Layout::Canonical).into_bytes());
    }

    pub fn requests(&self) -> usize {
        self.state.lock().expect("stub state").requests.len()
    }

    pub fn paths(&self) -> Vec<String> {
        self.state.lock().expect("stub state").requests.clone()
    }

    /// `AdapterConfig(enabled=True, base_url=..., allow_loopback=True, max_attempts=1)`.
    pub fn config(&self) -> AdapterConfig {
        AdapterConfig {
            enabled: true,
            base_url: Some(self.base_url.clone()),
            allow_loopback: true,
            max_attempts: BigInt::from(1),
            ..AdapterConfig::default()
        }
        .checked()
        .expect("the stub config is valid")
    }
}

fn serve(stream: TcpStream, state: &Mutex<StubState>) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let Ok(mut writer) = stream.try_clone() else {
        return;
    };
    let mut reader = BufReader::new(stream);
    let mut request_line = String::new();
    if reader.read_line(&mut request_line).is_err() {
        return;
    }
    let path = request_line
        .split_whitespace()
        .nth(1)
        .unwrap_or_default()
        .to_owned();
    let mut length = 0;
    loop {
        let mut header = String::new();
        if reader.read_line(&mut header).is_err() || header == "\r\n" || header.is_empty() {
            break;
        }
        if let Some((name, value)) = header.split_once(':')
            && name.eq_ignore_ascii_case("content-length")
        {
            length = value.trim().parse().unwrap_or(0);
        }
    }
    let mut body = vec![0; length];
    if reader.read_exact(&mut body).is_err() {
        return;
    }
    let (status, reply) = {
        let mut state = state.lock().expect("stub state");
        let response = if path == "/openapi.json" {
            (200, state.openapi.clone().unwrap_or_default())
        } else {
            (state.status, state.body.clone())
        };
        state.requests.push(path);
        response
    };
    let head = format!(
        "HTTP/1.0 {status} {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n",
        status_reason(status),
        reply.len()
    );
    let _ = writer.write_all(head.as_bytes());
    let _ = writer.write_all(&reply);
}

fn status_reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        400 => "Bad Request",
        503 => "Service Unavailable",
        _ => "Status",
    }
}
