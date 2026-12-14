// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Helpers shared by the integration tests. Each test file that needs them
//! declares `mod support;` and uses only some, hence `dead_code` is allowed.
#![allow(dead_code)]

use lodgeit_calculator_adapter::contract::{self, Contract};
use lodgeit_calculator_adapter::pyjson::{self, Json};

pub mod loopback;
pub mod record;
pub mod trials;

pub fn json(text: &str) -> Json {
    pyjson::loads_standard(text).expect("valid JSON")
}

pub fn the_contract() -> Contract {
    contract::load("lodgeit-calculators", None).expect("the reviewed snapshot loads")
}

pub fn pts(text: &str) -> Vec<u32> {
    text.chars().map(u32::from).collect()
}

pub fn text(points: &[u32]) -> String {
    points.iter().filter_map(|&cp| char::from_u32(cp)).collect()
}
