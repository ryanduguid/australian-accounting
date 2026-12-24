// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Translation to the linked checker's public assessment and pack APIs.
use payday_super_checker::{
    self as engine, Failure,
    assess::{self, Assessed},
    calendar, csv_io,
    deadlines::ContribLine,
    decimal::Decimal,
    evidence_pack,
    py::Date,
    rates, report,
};
use regex::Regex;
use serde_json::{Map, Value, json};
use std::sync::LazyLock;

pub const DISCLAIMER: &str = "Experimental review aid. Not a compliance determination, an ATO assessment or professional advice. payday-super-checker refuses or marks UNKNOWN where the supplied facts do not establish the statutory test (SGAA 1992 s 18C). This MCP does not model clearing-house latency. Fund receipt must be supplied before a contribution can be ON_TIME.";
const SINGLE: &str = "This review covers one contribution. It does not review related contributions, allocate receipts across QE days or apply s 18C(2) item 4 deadline alignment. Those facts can change the deadline or shortfall. Use payday-super-checker's full contribution review with the related evidence before drawing a conclusion. The supplied sg_amount is not a calculation of SG entitlement.";
pub const SINGLE_NOT_COVERED: [&str; 4] = [
    "Related contributions and s 18C(2) item 4 deadline alignment across paydays (use review_payday_super_contributions).",
    "Allocation of raw bank or clearing-house receipts across qualifying-earnings days.",
    "Calculation of statutory SG entitlement (sg_amount is operator-supplied).",
    "Returned contributions and LCR 2026/1 transition allocation confirmation.",
];
pub const GROUP_NOT_COVERED: [&str; 3] = [
    "Allocation of raw bank or clearing-house receipts to individual contribution rows.",
    "Calculation of statutory SG entitlement (sg_amount is operator-supplied).",
    "Confirmation of LCR 2026/1 transition allocation or returned-contribution assessment.",
];
/// Carried by every ON_TIME verdict or horizon candidate, because the server's
/// assessment takes no fund return. It applies no rule of its own.
const RETURNED: &str = "aus-accounting-mcp: returned contributions were not assessed, so ON_TIME assumes the fund kept every receipt. Check fund records before relying on it.";
/// A caller that knows of a return gets a refusal rather than a review that reads the
/// receipt as kept, as the Python server does until the MCP passes returns through.
const RETURNED_REFUSAL: &str = "the fund returned some or all of this contribution, and the payday-super-checker this server links cannot assess that, so it would read the receipt as kept. Review the row with the native payday-super-check command, using its returned_by_fund column and --events file, or remove the row once the fund's records settle it.";
/// How the checker's hint about a first contribution to a fund begins.
const FIRST_TO_FUND: &str = "this assumes the contribution is not the first to this fund.";
static NUMERIC: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(\d{1,2})[/-](\d{1,2})[/-]\d{2,4}").unwrap());

fn failure(error: Failure) -> String {
    if matches!(error, Failure::Overflow) {
        "A date is too far in the future to work with. Check for placeholder dates such as 9999-12-31.".into()
    } else {
        error.message().replace(
            "--confirm-transition-allocation",
            "a human reconciliation of June-quarter balances; this MCP cannot confirm that",
        )
    }
}

fn date(text: &str, field: &str) -> Result<Date, String> {
    if let Some(capture) = NUMERIC.captures(text)
        && text[capture[0].len()..]
            .chars()
            .next()
            .is_none_or(engine::py::is_space)
    {
        let number = |part: &str| {
            part.chars()
                .fold(0, |n, c| n * 10 + engine::py::decimal_value(c).unwrap())
        };
        let first = number(&capture[1]);
        let second = number(&capture[2]);
        if first != second && first <= 12 && second <= 12 {
            return Err(format!(
                "{field}: {} is ambiguous. A numeric date like this is read day first, so it means day {first} of month {second}, but nothing in the text rules out day {second} of month {first}, and the difference decides the verdict. Supply it as YYYY-MM-DD.",
                div7a_loan_review::raw::Raw::text(text).py_repr()
            ));
        }
    }
    csv_io::parse_date_text(text).map_err(|e|format!("{field}: {}",e.message()))?.ok_or_else(||format!("{field}: {} is not a date this tool reads. Use YYYY-MM-DD; a day-first numeric date, a form like '9 Jul 2026', and a date-time with no timezone marker are also read.",div7a_loan_review::raw::Raw::text(text).py_repr()))
}
fn required_date(text: &str, field: &str) -> Result<Date, String> {
    let text = super::money::strip(text);
    if text.is_empty() {
        return Err(format!("{field} is required (YYYY-MM-DD)"));
    }
    date(text, field)
}
fn optional_date(input: &Value, field: &str) -> Result<Option<Date>, String> {
    match input[field]
        .as_str()
        .map(super::money::strip)
        .filter(|s| !s.is_empty())
    {
        None => Ok(None),
        Some(text) => date(text, field).map(Some),
    }
}
fn amount(text: &str, field: &str) -> Result<Decimal, String> {
    super::money::amount(text, field)?;
    Decimal::parse(super::money::strip(text)).map_err(|e| e.name().into())
}
fn optional_amount(input: &Value, field: &str) -> Result<Option<Decimal>, String> {
    super::money::optional(input.get(field), field)?
        .map(|d| Decimal::parse(&d.to_string()).map_err(|e| e.name().into()))
        .transpose()
}
fn line(input: &Value, row: i64) -> Result<ContribLine, String> {
    if input["returned_by_fund"] == true {
        return Err(format!("row {row}: {RETURNED_REFUSAL}"));
    }
    let qe_day = required_date(input["qe_day"].as_str().unwrap(), "qe_day")?;
    let sg_amount = amount(input["sg_amount"].as_str().unwrap(), "sg_amount")?;
    let remitted = optional_date(input, "remitted")?;
    let remitted_amount = optional_amount(input, "remitted_amount")?;
    let matched_amount = optional_amount(input, "matched_amount")?;
    let received = optional_date(input, "received")?;
    let next_standard_qe_day = optional_date(input, "next_standard_qe_day")?;
    Ok(ContribLine {
        employee_id: input["employee_id"].as_str().unwrap_or("mcp-1").into(),
        qe_day,
        sg_amount,
        remitted,
        remitted_amount,
        matched_amount,
        received,
        next_standard_qe_day,
        first_to_fund: input["first_to_fund"].as_bool().unwrap_or(false),
        out_of_cycle: input["out_of_cycle"].as_bool().unwrap_or(false),
        db_interest: input["db_interest"].as_bool().unwrap_or(false),
        row,
        duplicate_note: String::new(),
        join_caveats: vec![],
        returned_by_fund: false,
        events: vec![],
        return_not_shown: false,
        // These tools take no receipt_evidence, mvr_status or fund_error_ref
        // argument and refuse unknown ones, so the line states no evidence.
        evidence: Default::default(),
    })
}
fn relies_on_kept_receipts(result: &Assessed) -> bool {
    result.verdict == assess::ON_TIME
        || result
            .horizon_verdicts
            .as_ref()
            .is_some_and(|(a, b)| a == assess::ON_TIME || b == assess::ON_TIME)
}
fn qualification(statement: bool) -> Value {
    let mut out = json!({"code":"RETURNED_CONTRIBUTIONS_NOT_ASSESSED","returned_contributions_assessed":false,"assumes_fund_kept_every_receipt":true});
    if statement {
        out["statement"] = json!(RETURNED);
    }
    out
}
/// Python's `json.loads` then `json.dumps(indent=2, ensure_ascii=True)`; the
/// engine's queue holds no floats, so any other number is a broken invariant.
fn python_json(value: &Value) -> evidence_pack::Out {
    use evidence_pack::Out;
    match value {
        Value::Null => Out::Null,
        Value::Bool(b) => Out::Bool(*b),
        Value::Number(n) => {
            assert!(
                n.is_i64() || n.is_u64(),
                "engine pack JSON holds an integer"
            );
            Out::Int(n.to_string())
        }
        Value::String(s) => Out::Str(s.clone()),
        Value::Array(items) => Out::List(items.iter().map(python_json).collect()),
        Value::Object(map) => Out::Object(
            map.iter()
                .map(|(k, v)| (k.clone(), python_json(v)))
                .collect(),
        ),
    }
}
/// State the limit in the files too, since they are saved without the envelope.
/// The note precedes the engine's status line, whose verdict it qualifies.
fn qualify_pack_files(files: &mut Map<String, Value>, exceptions: &mut Value) {
    let notice = format!(
        "> **Limit on every ON_TIME verdict or candidate.** {RETURNED}

"
    );
    for name in ["practitioner-review.md", "decision-log.md"] {
        let text = files[name].as_str().unwrap();
        files[name] = Value::String(format!("{notice}{text}"));
    }
    exceptions["verdict_qualification"] = qualification(true);
    files["exceptions.json"] = Value::String(format!(
        "{}
",
        python_json(exceptions).dumps()
    ));
}
fn money(value: Option<&Decimal>) -> Value {
    value
        .map(|d| json!(d.to_sci_string()))
        .unwrap_or(Value::Null)
}
#[expect(
    clippy::too_many_lines,
    reason = "cohesive statutory calculation routine keeping rule branches together"
)]
fn serialise(result: &Assessed, single: bool) -> Result<Value, String> {
    let figures = report::rounded_figures(result).map_err(failure)?;
    let uplift = if let Some(rows) = &result.uplift {
        let mut output = Map::new();
        for (name, scenarios) in rows {
            let mut items = Map::new();
            for (key, value) in scenarios {
                items.insert(
                    key.clone(),
                    json!(csv_io::cents(Some(value)).map_err(failure)?.to_sci_string()),
                );
            }
            output.insert(name.clone(), Value::Object(items));
        }
        Value::Object(output)
    } else {
        Value::Null
    };
    let mut caveats = result.caveats.clone();
    if single {
        caveats.push(SINGLE.into());
    }
    let line = &result.line;
    let qualified = relies_on_kept_receipts(result);
    let mut output = json!({"employee_id":line.employee_id,"qe_day":line.qe_day.isoformat(),"sg_amount":line.sg_amount.to_sci_string(),
        "remitted_amount":money(line.remitted_amount.as_ref()),"matched_amount":money(line.matched_amount.as_ref()),
        "remitted":line.remitted.map(|d|d.isoformat()),"received":line.received.map(|d|d.isoformat()),"due":result.deadline.due.map(|d|d.isoformat()),
        "pathway":result.deadline.pathway,"verdict":result.verdict,"days_late":result.days_late,
        "lateness_basis":if result.lateness_basis.is_empty() {None}else{Some(&result.lateness_basis)},
        "base_shortfall":money(result.base_shortfall.as_ref()),"final_shortfall":money(result.final_shortfall.as_ref()),
        "notional_earnings":money(figures.nec.as_ref()),"experimental_sgc_low":money(figures.low.as_ref()),"experimental_sgc_high":money(figures.high.as_ref()),
        "uplift":uplift,"notes":result.notes,"caveats":caveats,"horizon_verdicts":result.horizon_verdicts.as_ref().map(|(a,b)|json!([a,b]))});
    if qualified {
        output["verdict_qualification"] = qualification(false);
    }
    if result.deadline.is_unresolved() {
        output["status"] = json!(result.deadline.status);
        output["possible_dues"] = json!(
            result
                .deadline
                .possible_dues
                .iter()
                .map(|d| d.isoformat())
                .collect::<Vec<_>>()
        );
        output["due_date_note"] = json!(result.deadline.due_date_note);
        output["unresolved_days"] = json!(result.deadline.unresolved_days.iter().map(|u|json!({"date":u.day.isoformat(),"name":u.name,"jurisdictions":u.jurisdictions,"reason":u.reason})).collect::<Vec<_>>());
    }
    if !single {
        output["input_row"] = json!(line.row);
    }
    Ok(output)
}
pub fn evaluate(name: &str, input: &Value) -> Result<Value, String> {
    let single = name == "calc_payday_super_deadline";
    let lines = contribution_lines(single, input)?;
    let as_at = required_date(input["as_at"].as_str().unwrap(), "as_at")?;
    let gic = rates::load_gic().map_err(failure)?;
    let calendar = calendar::load_calendar(None).map_err(failure)?;
    let results = assessed(lines, &calendar, &gic, as_at)?;
    let mut output = json!({"ok":true,"engine":"payday-super-checker","engine_version":engine::VERSION,"law_content_date":engine::LAW_CONTENT_DATE,"as_at":as_at.isoformat(),"disclaimer":DISCLAIMER});
    if name == "build_payday_super_evidence_pack" {
        attach_pack(&mut output, &results, &gic, as_at)?;
    } else if single {
        output["assessment_scope"] = json!("single_contribution");
        output["not_covered"] = json!(SINGLE_NOT_COVERED);
        output["result"] = serialise(&results[0], true)?;
    } else {
        attach_group(&mut output, &results)?;
    }
    Ok(output)
}

fn contribution_lines(single: bool, input: &Value) -> Result<Vec<ContribLine>, String> {
    if single {
        return Ok(vec![line(input, 1)?]);
    }
    input["contributions"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
        .map(|(i, value)| line(value, (i + 1) as i64))
        .collect()
}

/// Whether the due date is open but the row is late or unpaid on every reading of it.
fn exposed_on_every_reading(result: &Assessed) -> bool {
    result.deadline.possible_dues.len() > 1
        && matches!(&result.horizon_verdicts, Some((worse, better))
            if worse == better && assess::EXPOSED.contains(&worse.as_str()))
}

/// The text and due date of the checker's first-contribution hint, if it gives one.
fn dated_hint(result: &Assessed) -> Option<(&str, &str)> {
    let mut caveats = result.caveats.iter();
    let hint = caveats.find(|c| c.starts_with(FIRST_TO_FUND))?;
    hint.strip_suffix(')')?.rsplit_once("(due ")
}

/// The checker's first-contribution hint for row `at`, dated across `readings`.
///
/// The checker gives it only with a settled verdict, so it comes from the readings.
/// The last reading, which holds every unresolved day, decides whether there is one.
fn first_contribution_hint(
    at: usize,
    readings: &[Vec<Assessed>],
    calendar: &calendar::BusinessCalendar,
) -> Option<String> {
    dated_hint(&readings.last()?[at])?;
    let hints: Vec<(&str, &str)> = readings
        .iter()
        .filter_map(|reading| dated_hint(&reading[at]))
        .collect();
    // ISO dates, so the text order is the date order.
    let first = hints.iter().map(|(_, due)| *due).min()?;
    let (text, last) = *hints.iter().max_by_key(|(_, due)| *due)?;
    let mut hint = if first == last {
        format!("{text}(due {last})")
    } else {
        format!("{text}(due {first} to {last}, unresolved holiday window)")
    };
    if hints.len() < readings.len() {
        let paid = readings[0][at].line.qe_day;
        let days = calendar.unresolved_in_range(paid, required_date(last, "due").ok()?);
        let days: Vec<String> = days.iter().map(|d| d.day.isoformat()).collect();
        let days = days.join(" or ");
        hint += &format!(" (this depends on whether {days} is a public holiday)");
    }
    Some(hint)
}

/// Where the checker dated its first-contribution hint across an unresolved holiday.
fn open_hint(result: &Assessed) -> Option<usize> {
    let mut caveats = result.caveats.iter();
    caveats.position(|c| c.starts_with(FIRST_TO_FUND) && c.ends_with("unresolved holiday window)"))
}

/// Says when an open due date leaves the verdict no doubt, with the checker's hint, and
/// names the holidays that a hint already given turns on.
fn note_every_reading(
    results: &mut [Assessed],
    lines: &[ContribLine],
    calendar: &calendar::BusinessCalendar,
    gic: &rates::GicTable,
    as_at: Date,
) -> Result<(), String> {
    if !results
        .iter()
        .any(|result| exposed_on_every_reading(result) || open_hint(result).is_some())
    {
        return Ok(());
    }
    // One reading for each way of settling the unresolved days, of which the calendar
    // holds few enough to try them all.
    let mut settled: Vec<Vec<&calendar::UnresolvedDay>> = vec![vec![]];
    for day in calendar.unresolved_days() {
        for mut held in settled.clone() {
            held.push(day);
            settled.push(held);
        }
    }
    let mut readings = Vec::new();
    for held in &settled {
        let (known, options) = (calendar.settled(held), assess::Options::default());
        let reading = assess::assess(lines.to_vec(), &known, gic, as_at, options);
        readings.push(reading.map_err(failure)?);
    }
    for (at, result) in results.iter_mut().enumerate() {
        if let Some(given) = open_hint(result) {
            let hint = first_contribution_hint(at, &readings, calendar);
            result.caveats.splice(given..=given, hint);
        }
        if !exposed_on_every_reading(result) {
            continue;
        }
        result
            .caveats
            .extend(first_contribution_hint(at, &readings, calendar));
        let verdict = &readings[0][at].verdict;
        result.caveats.push(format!(
            "on the facts supplied this row is {verdict} on every reading; only the due date, \
             days late and charge are open"
        ));
    }
    Ok(())
}

fn assessed(
    lines: Vec<ContribLine>,
    calendar: &calendar::BusinessCalendar,
    gic: &rates::GicTable,
    as_at: Date,
) -> Result<Vec<Assessed>, String> {
    let options = assess::Options::default();
    let mut results =
        assess::assess(lines.clone(), calendar, gic, as_at, options).map_err(failure)?;
    note_every_reading(&mut results, &lines, calendar, gic, as_at)?;
    // On the engine's results, so report.csv carries the caveat in the row and
    // the pack's hashes bind the report as returned.
    for result in &mut results {
        if relies_on_kept_receipts(result) {
            result.caveats.push(RETURNED.into());
        }
    }
    Ok(results)
}

fn attach_pack(
    output: &mut Value,
    results: &[Assessed],
    gic: &rates::GicTable,
    as_at: Date,
) -> Result<(), String> {
    let provenance = gic.provenance();
    let tables: Vec<_> = gic.source.clone().into_iter().collect();
    let mut files: Map<_, _> = evidence_pack::build_evidence_pack(
        results,
        &evidence_pack::PackFacts {
            as_at,
            assessment_date: None,
            gic_provenance: &provenance,
            remittance_only_confirmed: false,
            rate_tables: &tables,
        },
    )
    .map_err(failure)?
    .into_iter()
    .map(|(name, text)| (name, Value::String(text)))
    .collect();
    let mut exceptions: Value =
        serde_json::from_str(files["exceptions.json"].as_str().unwrap()).expect("engine pack JSON");
    output["review_exit_code"] =
        json!(if exceptions["exceptions"].as_array().unwrap().is_empty() {
            0
        } else {
            2
        });
    let qualified = results.iter().any(relies_on_kept_receipts);
    if qualified {
        qualify_pack_files(&mut files, &mut exceptions);
    }
    output["files"] = Value::Object(files);
    output["caveats"] = pack_caveats(qualified);
    if qualified {
        output["verdict_qualification"] = qualification(true);
    }
    Ok(())
}

fn pack_caveats(qualified: bool) -> Value {
    let mut caveats = vec![
        json!(
            "Private review artefacts. No files are written. Save returned strings as UTF-8 without altering newlines or the CSV's initial BOM, so the report hash matches."
        ),
        json!("Source row references are one-based positions in the supplied contribution list."),
        json!(
            "Supply all related rows for one employer with established receipt allocation. No ATO assessment is assumed to have issued. Transition allocation is unconfirmed."
        ),
        json!(
            "Employee identifiers are omitted from the returned pack. The calling host still receives the input references; use an approved environment and fabricated demos."
        ),
    ];
    if qualified {
        caveats.push(json!(RETURNED));
    }
    Value::Array(caveats)
}

fn attach_group(output: &mut Value, results: &[Assessed]) -> Result<(), String> {
    output["assessment_scope"] = json!("contribution_group");
    output["not_covered"] = json!(GROUP_NOT_COVERED);
    let rows: Result<Vec<Value>, String> = results
        .iter()
        .map(|result| serialise(result, false))
        .collect();
    output["results"] = Value::Array(rows?);
    output["caveats"] = json!([
        "Supply all related contributions for one employer. Employee references are exact.",
        "Receipt amounts must already be allocated to rows without double counting. This tool does not allocate raw payments or calculate SG entitlement.",
        "No ATO assessment is assumed to have issued. Transition allocation is unconfirmed."
    ]);
    Ok(())
}
