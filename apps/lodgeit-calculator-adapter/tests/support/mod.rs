// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Helpers shared by the integration tests. Each test file that needs them
//! declares `mod support;` and uses only some, hence `dead_code` is allowed.
#![allow(dead_code)]

use std::cell::RefCell;
use std::io::{self, Read, Write};
use std::rc::Rc;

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
