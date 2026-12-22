// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Local preparation aid for the recorded 2026-27 ATO lodgment program.
//! Missing facts, ambiguous rules and incomplete calendars remain UNKNOWN.
pub mod api;
pub mod cli;
mod fbt;
pub mod holidays;
mod returns;
mod statements;

use jiff::civil::Date;
use serde::Deserialize;
use serde_json::Value;
use std::sync::OnceLock;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const CHECKED: &str = "2026-12-23";

/// What the program records about its period and sources, for a freshness report.
pub fn provenance() -> Value {
    serde_json::json!({"program_year":"2026-27","activity_year":"2026-27","return_year":"2025-26",
        "covers_from":"2026-07-01","covers_to":"2027-06-30","source_checked":CHECKED,
        "sources":data()["sources"],"holiday_provision":data()["holiday_provision"]})
}

/// The facts in this build of the program and what each one means.
/// Adapters can check their input descriptions against the linked calendar.
///
/// ```
/// let mut facts = lodgment_calendar::fact_meanings().peekable();
/// assert!(facts.peek().is_some());
/// assert!(facts.all(|(name, meaning)| !name.is_empty() && !meaning.is_empty()));
/// ```
pub fn fact_meanings() -> impl Iterator<Item = (&'static str, &'static str)> {
    data()["fact_meanings"]
        .as_object()
        .expect("compiled program facts")
        .iter()
        .map(|(name, meaning)| (name.as_str(), meaning.as_str().expect("fact meaning")))
}

fn data() -> &'static Value {
    static DATA: OnceLock<Value> = OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_str(include_str!("../data/program-2026-27.json"))
            .expect("compiled program data")
    })
}

#[derive(Clone, Deserialize)]
#[serde(untagged)]
enum Payment {
    Mode(String),
    Separate(Box<Rule>),
}

#[derive(Clone, Deserialize)]
struct Rule {
    id: String,
    summary: String,
    source: String,
    nominal: Option<Date>,
    unresolved: Option<String>,
    payment: Payment,
}

impl Rule {
    fn new(id: &str, summary: impl Into<String>, source: &str, nominal: Option<Date>) -> Self {
        Self {
            id: id.into(),
            summary: summary.into(),
            source: source.into(),
            nominal,
            unresolved: None,
            payment: Payment::Mode("with_lodgment".into()),
        }
    }
    fn unresolved(mut self, reason: &str) -> Self {
        self.unresolved = Some(reason.into());
        self
    }
}

struct Ask<'a> {
    facts: &'a Value,
    missing: Vec<String>,
}
impl<'a> Ask<'a> {
    fn new(facts: &'a Value) -> Self {
        Self {
            facts,
            missing: Vec::new(),
        }
    }
    fn get(&mut self, name: &str) -> Option<bool> {
        let value = self.facts[name].as_bool();
        if value.is_none() && !self.missing.iter().any(|n| n == name) {
            self.missing.push(name.into());
        }
        value
    }
    fn yes(&mut self, name: &str) -> bool {
        self.get(name) == Some(true)
    }
}

fn date(year: i32, month: u32, day: u32) -> Date {
    Date::new(year as i16, month as i8, day as i8).expect("recorded date")
}
