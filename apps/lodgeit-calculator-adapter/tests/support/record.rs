// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Record editing helpers the evidence tests share.
use lodgeit_calculator_adapter::evidence;
use lodgeit_calculator_adapter::pyjson::{Json, PyStr};

use super::text;

pub fn member_mut<'a>(value: &'a mut Json, key: &str) -> &'a mut Json {
    let Json::Object(pairs) = value else {
        panic!("not an object");
    };
    &mut pairs
        .iter_mut()
        .find(|(k, _)| k.as_str() == Some(key))
        .unwrap_or_else(|| panic!("no member {key}"))
        .1
}

pub fn set(value: &mut Json, key: &str, item: Json) {
    let Json::Object(pairs) = value else {
        panic!("not an object");
    };
    match pairs.iter_mut().find(|(k, _)| k.as_str() == Some(key)) {
        Some(pair) => pair.1 = item,
        None => pairs.push((PyStr::Text(key.to_owned()), item)),
    }
}

pub fn redigest(record: &mut Json) {
    let digest = evidence::digest_of(record).expect("a digest");
    set(record, "calculation_sha256", Json::str(&digest));
}

pub fn findings(record: &Json) -> Vec<String> {
    evidence::verify(record)
        .expect("verify runs")
        .iter()
        .map(|f| text(f))
        .collect()
}
