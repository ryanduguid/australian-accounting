// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Helpers shared by the integration tests. Each test file that needs them
//! declares `mod support;` and uses only some, hence `dead_code` is allowed.
#![allow(dead_code)]

use std::cell::RefCell;
use std::ffi::OsString;
use std::io::{self, Read, Write};
use std::rc::Rc;
use std::sync::Once;

use lodgeit_calculator_adapter::argparse::{Namespace, Parser};
use lodgeit_calculator_adapter::cli::{self, Io};
use lodgeit_calculator_adapter::contract::{self, Contract};
use lodgeit_calculator_adapter::pyjson::{self, Json};
use lodgeit_calculator_adapter::pyops::Exc;
use lodgeit_calculator_adapter::transport::{Connection, Dial};

pub mod loopback;
pub mod record;
pub mod trials;

pub fn json(text: &str) -> Json {
    pyjson::loads_standard(text).expect("valid JSON")
}

pub fn the_contract() -> Contract {
    contract::load("lodgeit-calculators", None).expect("the reviewed snapshot loads")
}

pub fn refusal<T>(result: Result<T, Exc>) -> (&'static str, String) {
    match result {
        Ok(_) => panic!("expected a refusal"),
        Err(error) => (error.class, text(&error.text)),
    }
}

pub fn on_a_big_stack(test: impl FnOnce() + Send + 'static) {
    std::thread::Builder::new()
        .stack_size(512 << 20)
        .spawn(test)
        .expect("spawn the test thread")
        .join()
        .expect("the test thread ran");
}

/// The synthetic discovery listing: each calculator's URI, supported periods
/// and input schema reference from a contract snapshot.
pub fn live_from(contract: &Contract) -> Vec<Json> {
    let Json::Object(calculators) = &contract.calculators else {
        panic!("calculators is an object");
    };
    calculators
        .iter()
        .map(|(uri, spec)| {
            Json::obj([
                ("calc_uri", Json::Str(uri.clone())),
                (
                    "supported_periods",
                    spec.get("supported_periods")
                        .cloned()
                        .unwrap_or(Json::Array(Vec::new())),
                ),
                (
                    "input_schema_ref",
                    spec.get("input_schema_ref").cloned().unwrap_or(Json::Null),
                ),
            ])
        })
        .collect()
}

/// `cli.main(argv)` with captured streams and no environment, over the given
/// dialler and sleep. Output reads `\n` for the `\r\n` Windows text-mode
/// stdout writes.
pub fn run_with(
    args: &[&str],
    dial: &mut dyn Dial,
    sleep: &mut dyn FnMut(f64) -> Result<(), Exc>,
) -> (i32, String, String) {
    let args: Vec<String> = args.iter().map(|a| (*a).to_owned()).collect();
    let env = |_: &str| -> Option<OsString> { None };
    let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
    let code = cli::run_io(
        &args,
        &mut stdout,
        &mut stderr,
        &mut Io {
            env: &env,
            dial,
            sleep,
        },
    );
    let decode = |bytes: Vec<u8>| {
        String::from_utf8(bytes)
            .expect("UTF-8 output")
            .replace("\r\n", "\n")
    };
    (code, decode(stdout), decode(stderr))
}

pub fn setup() {
    static ONCE: Once = Once::new();
    // SAFETY: every test in a file that calls this sets the same values before
    // reading any, and std's environment functions hold a lock.
    ONCE.call_once(|| unsafe {
        std::env::set_var("PYTHON_COLORS", "0");
        std::env::set_var("COLUMNS", "80");
        std::env::set_var("LINES", "24");
    });
}

pub fn args(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| s.to_string()).collect()
}

pub fn parse(p: &Parser, items: &[&str]) -> Namespace {
    setup();
    match p.parse(&args(items)) {
        Ok(ns) => ns,
        Err(exit) => panic!("{items:?} was refused: {exit:?}"),
    }
}

/// The `no_sockets` fixture: any dial is a failure of the test.
pub struct NoSockets;

impl Dial for NoSockets {
    fn dial(&mut self, host: &str, port: u16, _: bool, _: f64) -> io::Result<Box<dyn Connection>> {
        panic!("a socket was opened when none should have been ({host}:{port})");
    }
}

/// An in-memory connection: replies with fixed bytes and records what it is
/// sent.
pub struct Canned {
    pub reply: io::Cursor<Vec<u8>>,
    pub sent: Rc<RefCell<Vec<u8>>>,
}

impl Read for Canned {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.reply.read(buf)
    }
}

impl Write for Canned {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.sent.borrow_mut().extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

pub fn pts(text: &str) -> Vec<u32> {
    text.chars().map(u32::from).collect()
}

pub fn text(points: &[u32]) -> String {
    points.iter().filter_map(|&cp| char::from_u32(cp)).collect()
}
