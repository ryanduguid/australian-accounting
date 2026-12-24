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
/// Labels that only add others, so a blank one can hide an amount that is not known.
const TOTALS: [&str; 5] = ["W5", "4", "8A", "8B", "9"];
/// GST labels that a client using Simpler BAS leaves blank.
const NOT_IN_SIMPLER_BAS: [&str; 4] = ["G2", "G3", "G10", "G11"];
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
fn grade(row: &Value) -> Grade {
    match row["status"].as_str() {
        Some("matches") => (PASS, "The lodged figure agrees."),
        Some("differs") => (FAIL, "The lodged figure differs."),
        Some("total_only") => (
            WARN,
            "The year's total agrees, but some periods had no figure to check.",
        ),
        Some("offsets") => (
            FAIL,
            "The year agrees only because differences between periods cancel out.",
        ),
        Some("not_reported") => (FAIL, "There is an amount to report and the label is blank."),
        Some("should_be_blank") => (FAIL, "The ATO does not want this label from this client."),
        Some("not_required") => (INFORM, "The label can be blank."),
        Some("negative_ledger") => (
            WARN,
            "The ledger total is negative, so it was not compared.",
        ),
        _ => (WARN, "A figure is missing, so this was not compared."),
    }
}

/// The grade of a GST label, which has no status for a blank that may be right.
fn grade_gst(label: &str, row: &Value, has_lines: bool) -> Grade {
    let blank = row["status"] == "not_reported";
    if !has_lines && row["status"] != "negative_ledger" {
        (WARN, "No ledger line supports this period.")
    } else if blank && row["ledger_whole_dollars"] == "0" {
        (INFORM, "There is nothing to report and the label is blank.")
    } else if blank && NOT_IN_SIMPLER_BAS.contains(&label) {
        (
            WARN,
            "There is an amount and the label is blank, which is right only for Simpler BAS.",
        )
    } else {
        grade(row)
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
        if period["lodged"] == false {
            if has_lines || has_other_figures(period) {
                let grade = (
                    WARN,
                    "No figures were supplied for this period's statement.",
                );
                self.push("lodged", [name, &Value::Null], grade, Value::Null);
            }
            return;
        }
        let other_labels_only = !has_lines && has_other_figures(period);
        for (label, row) in rows(&period["labels"]) {
            // A blank GST label in a period with no ledger lines says nothing.
            if !row["lodged"].is_null() || (has_lines && !other_labels_only) {
                let grade = grade_gst(label, row, has_lines);
                self.push("gst", [name, &json!(label)], grade, row.clone());
            }
        }
        for section in ["payg_withholding", "activity_summary"] {
            let labels = &period[section]["labels"];
            let any_figure = rows(labels).any(|(_, row)| has_figure(row));
            for (label, row) in rows(labels) {
                // With no figure anywhere, nothing says that the client has this label.
                let silent = row["status"] == "not_supplied" && !has_figure(row);
                if !silent || (any_figure && TOTALS.contains(&label.as_str())) {
                    self.push(section, [name, &json!(label)], grade(row), row.clone());
                }
            }
            for sum in period[section]["sums"].as_array().into_iter().flatten() {
                let check = format!("{section}_sum");
                self.push(&check, [name, &sum["label"]], grade(sum), sum.clone());
            }
        }
    }

    fn year(&mut self, year: &Value) {
        for (label, row) in rows(&year["labels"]) {
            let place = [&Value::Null, &json!(label)];
            self.push("year_to_date", place, grade(row), row.clone());
        }
    }

    fn correction(&mut self, correction: &Value) {
        let mut figures = correction.clone();
        figures.as_object_mut().map(|all| all.remove("authority"));
        let periods = correction["periods"].as_array();
        let mut kinds = periods.into_iter().flatten().map(|row| &row["error_kind"]);
        let grade = if correction["periods"] == json!([]) {
            (INFORM, "There was no lodged GST period to check.")
        } else if correction["within_debit_value_limit"].is_null() {
            (
                WARN,
                "The net GST error of a period could not be worked out.",
            )
        } else if kinds.all(|kind| kind == "none") {
            (PASS, "No GST error was found in the lodged periods.")
        } else if correction["all_periods_within_limits"] == true {
            (
                INFORM,
                "The GST errors are within the LI 2023/32 time and value limits.",
            )
        } else {
            (
                FAIL,
                "The GST errors are outside an LI 2023/32 time or value limit.",
            )
        };
        self.push("error_correction", [&Value::Null; 2], grade, figures);
    }
}

fn rows(labels: &Value) -> impl Iterator<Item = (&String, &Value)> {
    labels.as_object().into_iter().flatten()
}

fn has_figure(row: &Value) -> bool {
    !(row["lodged"].is_null() && row["ledger"].is_null())
}

/// Whether any figure other than GST was supplied for this period.
fn has_other_figures(period: &Value) -> bool {
    let sections = ["payg_withholding", "activity_summary"];
    let mut rows = sections.iter().flat_map(|s| rows(&period[s]["labels"]));
    rows.any(|(_, row)| has_figure(row))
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
    let unpaid = (
        INFORM,
        "These lines are unpaid, so cash basis leaves them out.",
    );
    checks.list("unpaid", &Value::Null, unpaid, get("unpaid"));
    if let Some(hold) = get("hold").as_bool() {
        let grade = if hold {
            (FAIL, "The bank reconciliation is not complete.")
        } else {
            (PASS, "The bank reconciliation was stated to be complete.")
        };
        let figures = json!({"hold_reasons": get("hold_reasons")});
        checks.push("bank_reconciliation", [&Value::Null; 2], grade, figures);
    }
    if !get("year_to_date").is_null() {
        checks.year(get("year_to_date"));
    }
    if !get("error_correction").is_null() {
        checks.correction(get("error_correction"));
    }
    let count = |grade: &str| {
        checks
            .0
            .iter()
            .filter(|check| check["grade"] == grade)
            .count()
    };
    json!({
        "counts": {PASS: count(PASS), WARN: count(WARN), FAIL: count(FAIL), INFORM: count(INFORM)},
        "checks": checks.0,
    })
}

pub(crate) fn record_facts(facts: &mut Map<String, Value>, not_decided: &mut Vec<Value>) {
    facts.insert("graded_checks".into(), json!(true));
    not_decided.push(json!(NOT_DECIDED));
}
