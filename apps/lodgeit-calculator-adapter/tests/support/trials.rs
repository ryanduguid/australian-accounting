// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! The loopback stub the trial tests share: `conftest.py`'s `stub` and
//! `stub_config` fixtures.
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread;

use lodgeit_calculator_adapter::client::Client;
use lodgeit_calculator_adapter::config::AdapterConfig;
use lodgeit_calculator_adapter::contract;
use lodgeit_calculator_adapter::decimal::Decimal;
use lodgeit_calculator_adapter::dial::{self, Net};
use lodgeit_calculator_adapter::pyjson::{self, Json, Layout};
use lodgeit_calculator_adapter::pyvalue::points_lossy;
use lodgeit_calculator_adapter::trials::div7a::{self as trial, Case};
use lodgeit_calculator_adapter::trials::{Comparison, Money};
use num_bigint::BigInt;

use super::pts;

pub struct Seen {
    pub method: String,
    pub path: String,
}

pub struct StubState {
    pub status: u16,
    pub body: Vec<u8>,
    pub requests: Vec<Seen>,
}

pub struct Stub {
    pub base_url: String,
    pub state: Arc<Mutex<StubState>>,
}

impl Stub {
    /// An HTTP server on 127.0.0.1, answering every request with the reply
    /// set by `respond` and recording what it saw. Its thread ends with the
    /// test process.
    pub fn start() -> Stub {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a loopback port");
        let port = listener.local_addr().expect("a bound address").port();
        let state = Arc::new(Mutex::new(StubState {
            status: 200,
            body: b"{}".to_vec(),
            requests: Vec::new(),
        }));
        let shared = Arc::clone(&state);
        thread::spawn(move || {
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
        let mut state = self.state.lock().unwrap();
        state.status = status;
        state.body = pyjson::dumps(payload, Layout::Canonical).into_bytes();
    }

    pub fn request_count(&self) -> usize {
        self.state.lock().unwrap().requests.len()
    }
}

fn reason_phrase(status: u16) -> &'static str {
    match status {
        200 => "OK",
        400 => "Bad Request",
        403 => "Forbidden",
        404 => "Not Found",
        503 => "Service Unavailable",
        _ => "Unknown",
    }
}

fn serve(stream: TcpStream, state: &Mutex<StubState>) {
    let mut reader = BufReader::new(stream.try_clone().expect("a second handle"));
    let mut request_line = String::new();
    if reader.read_line(&mut request_line).unwrap_or(0) == 0 {
        return;
    }
    let mut length = 0usize;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) == 0 {
            break;
        }
        let line = line.trim_end();
        if line.is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':')
            && name.eq_ignore_ascii_case("content-length")
        {
            length = value.trim().parse().unwrap_or(0);
        }
    }
    let mut body = vec![0u8; length];
    if reader.read_exact(&mut body).is_err() {
        return;
    }
    let mut parts = request_line.split_whitespace();
    let (status, reply) = {
        let mut state = state.lock().unwrap();
        state.requests.push(Seen {
            method: parts.next().unwrap_or_default().to_owned(),
            path: parts.next().unwrap_or_default().to_owned(),
        });
        (state.status, state.body.clone())
    };
    let mut stream = stream;
    let head = format!(
        "HTTP/1.0 {status} {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n",
        reason_phrase(status),
        reply.len()
    );
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(&reply);
    let _ = stream.flush();
}

/// `LodgeitClient(stub_config, contract)` over the named contract snapshot:
/// enabled, the stub's base URL, `allow_loopback=True`, `max_attempts=1`,
/// the real dialler.
pub fn with_client<T>(stub: &Stub, snapshot: &str, run: impl FnOnce(&mut Client<'_>) -> T) -> T {
    let contract = contract::load(snapshot, None).expect("the snapshot loads");
    with_contract(stub, &contract, run)
}

pub fn with_contract<T>(
    stub: &Stub,
    contract: &contract::Contract,
    run: impl FnOnce(&mut Client<'_>) -> T,
) -> T {
    let config = AdapterConfig {
        enabled: true,
        base_url: Some(stub.base_url.clone()),
        allow_loopback: true,
        max_attempts: BigInt::from(1),
        ..AdapterConfig::default()
    }
    .checked()
    .expect("a loopback config");
    let mut net = Net;
    let mut sleep = dial::sleep;
    let mut client = Client {
        config: &config,
        contract,
        dial: &mut net,
        sleep: &mut sleep,
    };
    run(&mut client)
}

// ---------------------------------------------------------------------------
// Helpers.

pub fn dec(text: &str) -> Decimal {
    Decimal::parse_exact(text).expect("a literal")
}

pub fn money<'a>(values: &'a Money, name: &str) -> Option<&'a Decimal> {
    let name = pts(name);
    values.iter().find(|(k, _)| *k == name).map(|(_, v)| v)
}

pub fn reasons(comparison: &Comparison) -> Vec<String> {
    comparison.reasons.iter().map(|r| points_lossy(r)).collect()
}

pub fn case(id: &str) -> Case {
    trial::load_cases(None)
        .expect("the packaged cases load")
        .into_iter()
        .find(|c| c.case_id == id)
        .expect("a case")
}

pub fn set(body: &mut Json, key: &str, value: Json) {
    let Json::Object(pairs) = body else {
        panic!("an object")
    };
    match pairs.iter_mut().find(|(k, _)| k.as_str() == Some(key)) {
        Some(slot) => slot.1 = value,
        None => {
            let Json::Str(name) = Json::str(key) else {
                unreachable!()
            };
            pairs.push((name, value));
        }
    }
}

pub fn remove(body: &mut Json, key: &str) {
    let Json::Object(pairs) = body else {
        panic!("an object")
    };
    pairs.retain(|(k, _)| k.as_str() != Some(key));
}
