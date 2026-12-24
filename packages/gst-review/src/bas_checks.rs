// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Graded checks: each comparison already in the output as `PASS`, `WARN`, `FAIL` or
//! `INFORM`, with its reason and figures, for a preparer and a reviewer to complete.
//!
//! It grades finished rows and works nothing out, so it cannot disagree with them.

use crate::Result;
use crate::field;
use serde_json::Map;
use serde_json::Value;
use serde_json::json;

const PASS: &str = "PASS";
const WARN: &str = "WARN";
const FAIL: &str = "FAIL";
const INFORM: &str = "INFORM";
/// Labels that some statements do not ask for. No input says which statement the client has.
const NOT_ON_EVERY_STATEMENT: [&str; 9] = ["G1", "G2", "G3", "G10", "G11", "1B", "8A", "8B", "9"];
/// The activity summary's totals. A blank one can hide an amount that is not known.
const TOTALS: [&str; 3] = ["8A", "8B", "9"];
const SECTIONS: [&str; 2] = ["payg_withholding", "activity_summary"];
const NOT_DECIDED: &str = "Whether the statement is ready to lodge. A grade describes 1 \
    comparison of supplied figures. The preparer and reviewer fields are left blank for people \
    to complete.";

type Grade = (&'static str, &'static str);

/// Read the optional `graded_checks` flag.
pub(crate) fn parse(input: &Value) -> Result<bool> {
    match field(input, "graded_checks") {
        Value::Null => Ok(false),
        flag => flag
            .as_bool()
            .ok_or_else(|| "graded_checks must be a boolean.".into()),
    }
}

/// The grade of a label's row or a sum, from its `status`.
fn grade(label: &str, row: &Value) -> Grade {
    match row["status"].as_str() {
        Some("matches") => (PASS, "The lodged figure agrees."),
        Some("differs") if points_the_other_way(row) => {
            (FAIL, "One figure is payable and the other is refundable.")
        }
        Some("differs") => (FAIL, "The lodged figure differs."),
        Some("total_only") => (
            WARN,
            "The year's total agrees, but some periods had no figure to check.",
        ),
        Some("offsets") => (
            FAIL,
            "The year agrees only because differences between periods cancel out.",
        ),
        Some("not_reported") if row["ledger_whole_dollars"] == "0" => {
            (INFORM, "There is nothing to report and the label is blank.")
        }
        Some("not_reported") if NOT_ON_EVERY_STATEMENT.contains(&label) => (
            WARN,
            "There is an amount and the label is blank. Some statements do not ask for this label.",
        ),
        Some("not_reported") => (FAIL, "There is an amount to report and the label is blank."),
        Some("should_be_blank") => (FAIL, "The ATO does not want this label from this client."),
        Some("not_required") => (INFORM, "This statement may not need the label."),
        Some("negative_ledger") => (
            WARN,
            "The ledger total is negative, so it was not compared.",
        ),
        _ => (WARN, "A figure is missing, so this was not compared."),
    }
}

/// Whether 9 is payable by the ledger and refundable as lodged, or the reverse.
fn points_the_other_way(row: &Value) -> bool {
    let ways = [&row["direction"], &row["lodged_direction"]];
    ways.iter()
        .all(|way| *way == "payable" || *way == "refundable")
        && ways[0] != ways[1]
}

/// The grade of a label for the year, which can turn on the periods in `changed`.
fn grade_year(label: &str, row: &Value) -> Grade {
    let any_changed = row["changed"] != json!([]);
    match row["status"].as_str() {
        Some("not_supplied") if any_changed => (
            WARN,
            "A figure is missing, so the year was not compared, but the periods in changed differ.",
        ),
        Some("differs") if !any_changed => (
            FAIL,
            "The ledger's total differs from the lodged figures, though no period checked differs.",
        ),
        _ => grade(label, row),
    }
}

/// The grade of the LI 2023/32 result. A known breach outranks a period that is not known.
fn grade_correction(correction: &Value) -> Grade {
    let periods = || correction["periods"].as_array().into_iter().flatten();
    let is_error = |row: &Value| row["error_kind"] == "debit" || row["error_kind"] == "credit";
    let too_late = |row: &Value| row["within_debit_time_limit"] == false;
    let too_early = |row: &Value| row["period_started_from_2012_07_01"] == false;
    let breach = |row: &Value| is_error(row) && (too_late(row) || too_early(row));
    if correction["within_debit_value_limit"] == false || periods().any(breach) {
        (
            FAIL,
            "A GST error is outside an LI 2023/32 limit or in a period from before 1 July 2012.",
        )
    } else if correction["within_debit_value_limit"].is_null() {
        (
            WARN,
            "The net GST error of a period could not be worked out.",
        )
    } else if periods().any(is_error) {
        (
            INFORM,
            "The net GST errors are within the LI 2023/32 limits that apply to them.",
        )
    } else {
        (INFORM, "No lodged period has a net GST error to correct.")
    }
}

/// The grade of the bank reconciliation, if the input said anything about it.
fn grade_bank(output: &Map<String, Value>) -> Option<Grade> {
    let get = |key: &str| output.get(key).unwrap_or(&Value::Null);
    let unconfirmed = get("facts_used")["bank_reconciled"].is_null();
    let no_lines = get("unreconciled_bank_lines") == &json!([]);
    match get("hold").as_bool()? {
        false => Some((PASS, "The bank reconciliation was stated to be complete.")),
        true if unconfirmed && no_lines => Some((
            WARN,
            "The bank reconciliation was not confirmed as complete.",
        )),
        true => Some((FAIL, "The bank reconciliation is not complete.")),
    }
}

struct Checks(Vec<Value>);

impl Checks {
    fn push(&mut self, check: &str, place: [&Value; 2], (grade, reason): Grade, figures: Value) {
        let [period, label] = place;
        self.0.push(json!({
            "check": check,
            "period": period,
            "label": label,
            "grade": grade,
            "reason": reason,
            "figures": figures,
            "preparer": null,
            "reviewer": null,
        }));
    }

    /// A check for a list that should be empty.
    fn list(&mut self, check: &str, period: &Value, grade: Grade, items: &Value) {
        if items.as_array().is_some_and(|items| !items.is_empty()) {
            self.push(
                check,
                [period, &Value::Null],
                grade,
                json!({"items": items}),
            );
        }
    }

    fn period(&mut self, period: &Value, has_lines: bool) {
        let name = &period["period"];
        let kept_out = (INFORM, "These lines are coded as outside the statement.");
        self.list("lines_kept_out", name, kept_out, &period["kept_out"]);
        let timing = (
            INFORM,
            "These lines were invoiced in this period and are unpaid or fall in another.",
        );
        self.list("timing", name, timing, &period["timing"]);
        let group = (
            INFORM,
            "These lines are between group members, so the group leaves them out.",
        );
        let within = &period["intra_group_excluded"];
        self.list("intra_group_excluded", name, group, within);
        if period["lodged"] == false {
            if has_lines || SECTIONS.iter().any(|s| any_known(&period[s]["labels"])) {
                let grade = (
                    WARN,
                    "No figures were supplied for this period's statement.",
                );
                self.push("lodged", [name, &Value::Null], grade, Value::Null);
            }
            return;
        }
        for (label, row) in rows(&period["labels"]) {
            // A blank GST label in a period with no ledger lines says nothing.
            if has_lines || !row["lodged"].is_null() {
                let grade = if has_lines {
                    grade(label, row)
                } else {
                    (WARN, "No ledger line supports this period.")
                };
                self.push("gst", [name, &json!(label)], grade, row.clone());
            }
        }
        for section in SECTIONS {
            self.section(section, name, &period[section]);
        }
    }

    fn section(&mut self, section: &str, name: &Value, results: &Value) {
        let labels = &results["labels"];
        let any_known = any_known(labels);
        for (label, row) in rows(labels) {
            // An unknown activity summary label has no check of its own: 8A or 8B names it.
            let is_listed = section != "activity_summary" || TOTALS.contains(&label.as_str());
            if row["status"] != "not_supplied" || is_known(row) || (any_known && is_listed) {
                let place = [name, &json!(label)];
                self.push(section, place, grade(label, row), row.clone());
            }
        }
        for sum in results["sums"].as_array().into_iter().flatten() {
            let check = format!("{section}_sum");
            self.push(&check, [name, &sum["label"]], grade("", sum), sum.clone());
        }
    }

    fn year(&mut self, year: &Value) {
        for (label, row) in rows(&year["labels"]) {
            let place = [&Value::Null, &json!(label)];
            self.push("year_to_date", place, grade_year(label, row), row.clone());
        }
    }

    fn correction(&mut self, correction: &Value) {
        let mut figures = correction.clone();
        figures.as_object_mut().map(|all| all.remove("authority"));
        let place = [&Value::Null; 2];
        self.push(
            "error_correction",
            place,
            grade_correction(correction),
            figures,
        );
    }

    fn count(&self, grade: &str) -> usize {
        self.0
            .iter()
            .filter(|check| check["grade"] == grade)
            .count()
    }
}

fn rows(labels: &Value) -> impl Iterator<Item = (&String, &Value)> {
    labels.as_object().into_iter().flatten()
}

/// Whether a row has a figure, or names a label whose amount was given as not known.
fn is_known(row: &Value) -> bool {
    let names = row["not_supplied"].as_array();
    let any_figure = !(row["lodged"].is_null() && row["ledger"].is_null());
    any_figure || names.is_some_and(|names| !names.is_empty())
}

/// Whether anything was supplied for a section. If not, the client may not have its labels.
fn any_known(labels: &Value) -> bool {
    rows(labels).any(|(_, row)| is_known(row))
}

/// Grade every comparison in the finished `output`. `has_lines` says which periods have
/// ledger lines.
pub(crate) fn evaluate(output: &Map<String, Value>, has_lines: &[bool]) -> Value {
    let mut checks = Checks(Vec::new());
    let get = |key: &str| output.get(key).unwrap_or(&Value::Null);
    let periods = get("periods").as_array().into_iter().flatten();
    for (period, has_lines) in periods.zip(has_lines) {
        checks.period(period, *has_lines);
    }
    let outside = (WARN, "These lines fall in no supplied period.");
    checks.list(
        "outside_periods",
        &Value::Null,
        outside,
        get("outside_periods"),
    );
    let no_lines = (WARN, "These lodged periods have no ledger lines.");
    let periods = get("no_ledger_lines");
    checks.list("no_ledger_lines", &Value::Null, no_lines, periods);
    let unpaid = (
        INFORM,
        "These lines are unpaid, so cash basis leaves them out.",
    );
    checks.list("unpaid", &Value::Null, unpaid, get("unpaid"));
    if let Some(grade) = grade_bank(output) {
        let figures = json!({
            "hold_reasons": get("hold_reasons"),
            "unreconciled_bank_lines": get("unreconciled_bank_lines"),
        });
        checks.push("bank_reconciliation", [&Value::Null; 2], grade, figures);
    }
    if !get("year_to_date").is_null() {
        checks.year(get("year_to_date"));
    }
    if !get("error_correction").is_null() {
        checks.correction(get("error_correction"));
    }
    let [pass, warn, fail, inform] = [PASS, WARN, FAIL, INFORM].map(|grade| checks.count(grade));
    json!({
        "counts": {PASS: pass, WARN: warn, FAIL: fail, INFORM: inform},
        "checks": checks.0,
    })
}

pub(crate) fn record_facts(facts: &mut Map<String, Value>, not_decided: &mut Vec<Value>) {
    facts.insert("graded_checks".into(), json!(true));
    not_decided.push(json!(NOT_DECIDED));
}
