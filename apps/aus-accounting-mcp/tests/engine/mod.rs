// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Named divergences between the Python oracle and the engine crates this server links.
//!
//! The frozen inputs remain useful when a tool changes. For worksheets use the
//! released Python 0.14.2 contract and the linked engine's catalogue. Other
//! tools retain the original fixtures with the explicit adjustments below.
#![allow(dead_code)]

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

/// Only translate a recorded Python version when this binary links its replacement.
pub fn update_linked_version(record: &mut Value) {
    let (name, field) = if record.get("engine_version").is_some() {
        (&record["engine"], "engine_version")
    } else if record.get("version").is_some() {
        (&record["distribution"], "version")
    } else {
        return;
    };
    let version = match name.as_str().unwrap_or_default() {
        "aus-accounting-mcp" => aus_accounting_mcp::VERSION,
        "ato-benchmark-compare" => ato_benchmark_compare::VERSION,
        "div7a-loan-review" => div7a_loan_review::VERSION,
        "payday-super-checker" => payday_super_checker::VERSION,
        "australian-tax-calculators" => australian_tax_calculators::engine::VERSION,
        "lodgment-calendar" => lodgment_calendar::VERSION,
        "gst-review" => gst_review::VERSION,
        _ => return,
    };
    record[field] = json!(version);
}

pub fn native_provenance(value: &mut Value) {
    match value {
        Value::Object(object) => {
            for (key, value) in object {
                if key == "rate_table_uris" {
                    for row in value.as_array_mut().unwrap() {
                        if row["uri"] == "div7aloan/data/benchmark_rates.csv" {
                            row["uri"] = json!("data/benchmark_rates.csv");
                        }
                    }
                } else {
                    native_provenance(value);
                }
            }
        }
        Value::Array(items) => {
            for item in items {
                native_provenance(item);
            }
        }
        Value::String(text) => {
            *text = text
                .replace("paydaysuper/data/gic_rates.json", "data/gic_rates.json")
                .replace(
                    "paydaysuper/data/business_days.json",
                    "data/business_days.json",
                )
        }
        _ => {}
    }
}

pub fn native_pack(files: &mut Value) {
    let Some(files) = files.as_object_mut() else {
        return;
    };
    let old_report = files["report.csv"].as_str().unwrap();
    let old_digest = payday_super_checker::rates::hex(&Sha256::digest(old_report.as_bytes()));
    for text in files.values_mut() {
        let mut new = text.as_str().unwrap().to_string();
        // 0.2.2 before the 2026-10-31 refreeze, 0.2.3 after it, 1.0.0 in wire fixtures.
        for version in ["0.2.2", "0.2.3", "1.0.0"] {
            new = new
                .replace(
                    &format!("payday-super-checker {version}"),
                    &format!("payday-super-checker {}", payday_super_checker::VERSION),
                )
                .replace(
                    &format!("\"engine_version\": \"{version}\""),
                    &format!("\"engine_version\": \"{}\"", payday_super_checker::VERSION),
                );
        }
        *text = json!(payday_hint(&new));
        native_provenance(text);
    }
    let digest = payday_super_checker::rates::hex(&Sha256::digest(
        files["report.csv"].as_str().unwrap().as_bytes(),
    ));
    for text in files.values_mut() {
        *text = json!(text.as_str().unwrap().replace(&old_digest, &digest));
    }
}

pub const ADDED_TOOLS: [&str; 7] = [
    "get_bas_preparation_checklist",
    "calculate_business_days",
    "calculate_part_ivc_objection_deadline",
    "score_pcg_2021_4_risk",
    "itr_label",
    "validate_bsb_format",
    "validate_account_number_format",
];

pub fn extend_scope(reviews: &mut Value) {
    for name in &ADDED_TOOLS[..4] {
        reviews[*name] = aus_accounting_mcp::contracts::tool(name).unwrap()["description"].clone();
    }
    reviews["itr_label"] = json!(
        "Find a sourced individual return destination by income year, channel and item. Keep unmapped destinations open."
    );
    reviews["validate_bsb_format"] = json!(
        "Test a BSB's 6 digit format; proves no institution, branch or account, and holds no BSB directory."
    );
    reviews["validate_account_number_format"] = json!(
        "Test a bank account number against the 9 character BECS field; proves no account, payee or BSB match."
    );
}

/// Older Python fixtures point to the documentation for their pinned validator.
pub fn validation_links(result: &mut Value) {
    if result["isError"] == true {
        for block in result["content"].as_array_mut().unwrap() {
            let text = block["text"].as_str().unwrap();
            block["text"] = json!(text.replace(
                "https://errors.pydantic.dev/2.13/v/",
                "https://errors.pydantic.dev/2.14/v/"
            ));
        }
    }
}

pub fn label_dataset() -> Value {
    let fixture: Value =
        serde_json::from_str(include_str!("../fixtures/native/return-and-format.json")).unwrap();
    let mut row = fixture["dataset"].clone();
    row["engine_version"] = json!(aus_accounting_mcp::VERSION);
    row
}

fn assert_added_definition(name: &str, block: &str) {
    let tool = aus_accounting_mcp::contracts::CATALOGUE["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|tool| tool["name"] == name)
        .unwrap();
    let (title, body) = block.split_once(")\n\n").unwrap();
    let (description, schemas) = body.split_once("\n\nInput schema:\n\n").unwrap();
    let (input, output) = schemas.split_once("\n\nOutput schema:\n\n").unwrap();
    assert_eq!(title, tool["title"].as_str().unwrap());
    assert_eq!(description, tool["description"].as_str().unwrap().trim());
    for (actual, key) in [(input, "inputSchema"), (output, "outputSchema")] {
        assert_eq!(serde_json::from_str::<Value>(actual).unwrap(), tool[key]);
    }
}

/// Compare every original definition and verify every appended block in order.
pub fn original_definitions(definitions: &str) -> String {
    let (original, mut added) = definitions
        .split_once("## get_bas_preparation_checklist (")
        .unwrap();
    for (i, name) in ADDED_TOOLS.iter().copied().enumerate() {
        let block = if let Some(next) = ADDED_TOOLS.get(i + 1) {
            let (block, rest) = added.split_once(&format!("\n\n## {next} (")).unwrap();
            added = rest;
            block
        } else {
            added
        };
        assert_added_definition(name, block);
    }
    let tools = "\n\n# Tools\n\n";
    let guidance = format!(
        "{}{}{}{}{}{}{tools}",
        aus_accounting_mcp::contracts::BAS_GUIDANCE,
        aus_accounting_mcp::contracts::BUSINESS_DAYS_GUIDANCE,
        aus_accounting_mcp::contracts::PART_IVC_GUIDANCE,
        aus_accounting_mcp::contracts::PCG_2021_4_GUIDANCE,
        aus_accounting_mcp::contracts::RETURN_AND_FORMAT_GUIDANCE,
        aus_accounting_mcp::contracts::RESOURCE_CATALOGUE_GUIDANCE
    );
    assert!(original.contains(&guidance));
    let original = original.replacen(&guidance, tools, 1);
    // The freshness filter gained exactly one choice in Python 0.14.2.
    let mut schema =
        aus_accounting_mcp::contracts::tool("get_data_freshness").unwrap()["inputSchema"].clone();
    schema.sort_all_objects();
    let current = serde_json::to_string_pretty(&schema).unwrap();
    assert_eq!(
        schema["properties"]["tool"]["anyOf"][0]["enum"]
            .as_array_mut()
            .unwrap()
            .pop(),
        Some(json!("itr_label"))
    );
    assert!(original.contains(&current));
    original.replacen(&current, &serde_json::to_string_pretty(&schema).unwrap(), 1)
}

pub static WORKSHEETS: std::sync::LazyLock<Value> = std::sync::LazyLock::new(|| {
    serde_json::from_str(include_str!("../fixtures/native/worksheets-0.14.2.json")).unwrap()
});

// These 5 pre-existing tools gained inputs, output schemas or updated descriptions.
// `tests/activity_statement.rs` compares what `reconcile_bas` had before with the recording.
pub const UPDATED_TOOLS: [&str; 5] = [
    "reconcile_bas",
    "calc_payday_super_deadline",
    "review_payday_super_contributions",
    "get_reviewed_rate",
    "search_tax_rates",
];

// Tool, field, previous description and replacement from Python 0.15.0 tools/list.
pub fn updated_descriptions() -> [[String; 4]; 4] {
    serde_json::from_str(include_str!(
        "../fixtures/native/input-descriptions-0.15.0.json"
    ))
    .unwrap()
}

pub fn worksheet_tool() -> Value {
    let mut tool = WORKSHEETS["tool"].clone();
    tool["description"] = json!(tool["description"].as_str().unwrap().replace(
        "installed australian-tax-calculators executable",
        "linked australian-tax-calculators engine"
    ).replace("Every number\nis a string in plain decimal notation, such as 1234.56; money_format in the\ncatalogue states each kind's money bounds.","Send decimal\namounts as plain strings such as 1234.56. Send a PAYG scale as a JSON\ninteger such as 2. The server refuses 2.0, 2e0, strings and booleans.\nRead each kind's inputs and money_format in the catalogue.\nCheck the engine version, periods, sources and warnings before using a result."));
    untitled(&mut tool);
    tool
}

/// Python's recorded schemas carry the generated titles that this server drops.
pub fn untitled(tool: &mut Value) {
    for schema in ["inputSchema", "outputSchema"] {
        aus_accounting_mcp::contracts::drop_schema_titles(&mut tool[schema]);
    }
}

/// The same for the schemas printed in a recorded definitions document.
fn untitled_definitions(text: &str) -> String {
    let mut parts = text.split(" schema:\n\n");
    let mut result = parts.next().unwrap().to_owned();
    for part in parts {
        let (schema, rest) = part.split_once("\n}").unwrap();
        let mut schema = serde_json::from_str(&format!("{schema}\n}}")).unwrap();
        aus_accounting_mcp::contracts::drop_schema_titles(&mut schema);
        result.push_str(" schema:\n\n");
        for c in serde_json::to_string_pretty(&schema).unwrap().chars() {
            if c.is_ascii() {
                result.push(c);
            } else {
                // The document escapes these as Python's json.dumps does.
                for unit in c.encode_utf16(&mut [0; 2]) {
                    result.push_str(&format!("\\u{unit:04x}"));
                }
            }
        }
        result.push_str(rest);
    }
    result
}

pub fn guidance(text: &str) -> String {
    text.replace("  covers fourteen bounded worksheets, each with required scope confirmation and periods.\n  Establish every scope condition before calling. Do not invent confirmation.\n  Broader classifications, exemptions, BAS/returns, trusts, partnerships, SMSF fund\n  tax and audit, the transfer balance cap and payroll tax remain unsupported.", "  covers every bounded worksheet of the linked calculators engine. Check its scope, exclusions, periods and inputs.\n  Establish every scope condition before calling. Do not invent confirmation.\n  These worksheets do not prepare a BAS or return.")
}

pub fn current_definitions(original: &str) -> String {
    let mut text = guidance(original);
    for [_, _, before, after] in updated_descriptions() {
        let old = serde_json::to_string(&before).unwrap();
        assert_eq!(text.matches(&old).count(), 1);
        text = text.replacen(&old, &serde_json::to_string(&after).unwrap(), 1);
    }
    let refreshed =
        UPDATED_TOOLS.map(|name| aus_accounting_mcp::contracts::tool(name).unwrap().clone());
    for mut tool in refreshed.into_iter().chain([worksheet_tool()]) {
        tool.sort_all_objects();
        let heading = format!(
            "## {} ({})\n\n",
            tool["name"].as_str().unwrap(),
            tool["title"].as_str().unwrap()
        );
        let start = text.find(&heading).unwrap() + heading.len();
        let end = text[start..]
            .find("\n\n## ")
            .map_or(text.len(), |i| start + i);
        let replacement = format!(
            "{}\n\nInput schema:\n\n{}\n\nOutput schema:\n\n{}",
            tool["description"].as_str().unwrap().trim(),
            serde_json::to_string_pretty(&tool["inputSchema"]).unwrap(),
            serde_json::to_string_pretty(&tool["outputSchema"]).unwrap(),
        );
        text.replace_range(start..end, &replacement);
    }
    untitled_definitions(&text)
}

pub fn update_scope(scope: &mut Value) {
    extend_scope(&mut scope["review_tools"]);
    scope["calculation_worksheets"] = australian_tax_calculators::engine::worksheet_catalogue();
    for value in scope["unsupported_calculations"]
        .as_object_mut()
        .unwrap()
        .values_mut()
    {
        *value = json!(format!(
            "{} outside the listed worksheet scopes.",
            value.as_str().unwrap().trim_end_matches('.')
        ));
    }
}

pub fn disclaimer(text: &str) -> String {
    let (head, rest) = text.split_once("# australian-tax-calculators\n\n").unwrap();
    let (_, tail) = rest.split_once("\n\n# gst-review").unwrap();
    let mut result = format!("{head}# australian-tax-calculators\n");
    for (kind, entry) in australian_tax_calculators::engine::worksheet_catalogue()
        .as_object()
        .unwrap()
    {
        result.push_str(&format!("\n{kind}: {}", entry["scope"].as_str().unwrap()));
    }
    format!("{result}\n\n# gst-review{tail}")
}

/// 56afe0c (#602): the payday first-contribution hint names recommenced employment, as
/// the engine's `tests/data/amendments.json` applies it to the engine's own frozen cases.
/// Only these words change; no deadline, verdict or figure.
const HINT_BEFORE: &str =
    "If it is a new starter or a fund switch, set first_contribution_to_fund=yes";
const HINT_AFTER: &str = "If it is the first after employment starts or recommences (including rehiring a worker under a new arrangement), or after a fund switch, set first_contribution_to_fund=yes";

/// 23 December 2026: a review pack with no estimate for any late or unpaid row says that
/// the range is not assessed. Python showed a nil charge.
const RANGE_BEFORE: &str = "The displayed experimental SG-charge range across LATE and UNPAID rows is **$0.00 to $0.00**. Reconcile it to the source report; it is not an ATO assessment.";
const RANGE_AFTER: &str = "The experimental SG-charge range across LATE and UNPAID rows is **not assessed**: no such row carries an estimate. See those rows' notes in the source report.";
/// With no late or unpaid row it counts the UNKNOWN rows. Each such frozen pack has 1.
const RANGE_UNKNOWN: &str = "There are no LATE or UNPAID rows, so no experimental SG-charge range is shown. 1 UNKNOWN row(s) remain unresolved.";

/// Frozen payday text, as the linked engine words it (including Q3 2026-27 GIC provenance).
pub fn payday_hint(text: &str) -> String {
    let mut text = text.replace(HINT_BEFORE, HINT_AFTER);
    if ["| LATE | not displayed |", "| UNPAID | not displayed |"]
        .iter()
        .any(|row| text.contains(row))
    {
        text = text.replace(RANGE_BEFORE, RANGE_AFTER);
    } else if text.contains("| UNKNOWN | 1 |") {
        text = text.replace(RANGE_BEFORE, RANGE_UNKNOWN);
    }
    gic_q3_2026_27_text(&text)
}

/// Q3 2026-27 GIC (11.93% p.a., 1 January to 31 March 2027, checked 11 December 2026) text delta.
pub fn gic_q3_2026_27_text(text: &str) -> String {
    text.replace(
        "GIC table covers 2026-04-01 to 2026-12-31 (latest quarter 11.51% p.a., checked 2026-09-14)",
        "GIC table covers 2026-04-01 to 2027-03-31 (latest quarter 11.93% p.a., checked 2026-12-11)",
    )
    .replace("on record (2026-12-31)", "on record (2027-03-31)")
    .replace(
        "at the last known rate (11.51% p.a.)",
        "at the last known rate (11.93% p.a.)",
    )
    .replace(
        "243e64b50d686ac5f780c6f32c856db434b4495f99e117af9f6062954985e550",
        "f5c4449740aad21a5b6dba557dfdc911e37e46118905d1a402d57539ab2f6097",
    )
}

/// Frozen `aus-accounting://payday-coverage` resource with Q3 2026-27 GIC coverage applied.
pub fn payday_coverage(value: &mut Value) {
    if let Some(gic) = value.get_mut("gic").and_then(Value::as_object_mut)
        && gic.get("known_until").and_then(Value::as_str) == Some("2026-12-31")
    {
        gic.insert("known_until".into(), json!("2027-03-31"));
    }
    payday(value);
}

/// The bundled business-day note after the 14 November 2026 reading of the WA, TAS and ACT pages.
const CALENDAR_BEFORE: &str = "The WA Government says 2028 dates will be published when confirmed, and the Public and Bank Holidays Amendment Bill 2025 remains at Legislative Council second reading.";
const CALENDAR_AFTER: &str = "On 14 November 2026 the WA page (last updated 5 November 2026) gave the 2028 dates the Public and Bank Holiday Amendment Act 2026 sets: Labour Day on 13 March, Easter Saturday, King's Birthday on 12 June and Western Australia Day on 13 November; Show Day is left out because some regions observe another day instead. The same day the TAS page (last updated 23 January 2026) listed Easter Sunday statewide for 2027 and 2028, and the ACT page listed ANZAC Day 2027 on Sunday 25 and Monday 26 April.";

pub fn calendar_note(text: &str) -> String {
    text.replace(CALENDAR_BEFORE, CALENDAR_AFTER)
}

/// Every string of a frozen payday result, as the linked engine words it.
pub fn payday(value: &mut Value) {
    match value {
        Value::String(text) => *text = calendar_note(&payday_hint(text)),
        Value::Array(items) => items.iter_mut().for_each(payday),
        Value::Object(object) => object.values_mut().for_each(payday),
        _ => {}
    }
}

/// A computed native repayment records when the agreed loan term was not supplied.
const TERM_NOT_CHECKED: &str = "maximum_term_years was not supplied, so this engine has not checked the remaining term against the loan's term or that term less the years since the loan year (s 109E(6)). A remaining term that is too long gives a lower minimum yearly repayment than the Act requires.";

pub fn div7a(arguments: &Value, result: &mut Value) {
    let repayment = &mut result["minimum_yearly_repayment"];
    if arguments["maximum_term_years"].is_null() && repayment["myr_required"].is_string() {
        repayment["caveats"]
            .as_array_mut()
            .unwrap()
            .push(json!(TERM_NOT_CHECKED));
    }
}

/// The coding review counts an invalid supplier ABN. Frozen lines have none, so the count is nil.
pub fn gst(result: &mut Value) {
    let Some(counts) = result.get_mut("counts").and_then(Value::as_object_mut) else {
        return;
    };
    if counts.contains_key("supplier_abn_invalid") {
        return;
    }
    let mut next = serde_json::Map::new();
    for (key, value) in counts.iter() {
        next.insert(key.clone(), value.clone());
        if key == "gst_differs_from_registration" {
            next.insert("supplier_abn_invalid".into(), json!(0));
        }
    }
    *counts = next;
}

/// The rate records added after the frozen 72-record list.
const ADDED_RATE_IDS: [&str; 11] = [
    "cgt-improvement-threshold-2025-26",
    "cgt-improvement-threshold-2026-27",
    "commonwealth-penalty-unit-2026-27",
    "division-296-tax-rate",
    "division-296-very-large-balance-tax-rate",
    "fbt-record-keeping-exemption-fbt-year-2027",
    "gic-annual-rate-jan-mar-2027",
    "help-indexation-rate-2025-26",
    "lct-threshold-fuel-efficient-2026-27",
    "lct-threshold-other-2026-27",
    "payg-instalments-gdp-adjustment-2026-27",
];

/// Source URLs introduced by records added after the frozen list, at their
/// final indices in `BTreeMap` `id` order (matching `freshness::reviewed_rates`).
const ADDED_RATE_SOURCES: [(usize, &str); 5] = [
    (
        4,
        "https://www.ato.gov.au/individuals-and-families/investments-and-assets/capital-gains-tax/property-and-capital-gains-tax/property-improvements-and-additions",
    ),
    (
        6,
        "https://www.ato.gov.au/individuals-and-families/paying-the-ato/interest-and-penalties/penalties/penalty-units",
    ),
    (
        16,
        "https://www.ato.gov.au/tax-rates-and-codes/study-and-training-support-loans-indexation-rates",
    ),
    (
        20,
        "https://www.ato.gov.au/tax-rates-and-codes/luxury-car-tax-rate-and-thresholds",
    ),
    (
        26,
        "https://www.ato.gov.au/businesses-and-organisations/income-deductions-and-concessions/payg-instalments/calculate-your-payg-instalments/how-we-calculate-your-payg-instalment-amount-or-rate",
    ),
];

pub fn reviewed_rates(value: &mut Value) {
    match value {
        Value::Object(object) => {
            if let Some(ids) = object.get_mut("known_ids").and_then(Value::as_array_mut)
                && ids.len() == 72
            {
                for id in ADDED_RATE_IDS {
                    let at = ids
                        .iter()
                        .position(|item| item.as_str().unwrap() > id)
                        .unwrap_or(ids.len());
                    ids.insert(at, json!(id));
                }
            }
            for (key, child) in object.iter_mut() {
                if key != "known_ids" {
                    reviewed_rates(child);
                }
            }
        }
        Value::Array(items) => items.iter_mut().for_each(reviewed_rates),
        _ => {}
    }
}

pub fn rate_records(row: &mut Value) {
    if row["dataset"] == "reviewed_ato_rates" && row["provenance"]["records"] == 72 {
        row["provenance"]["records"] = json!(83);
        if let Some(sources) = row.get_mut("sources").and_then(Value::as_array_mut) {
            for (index, url) in ADDED_RATE_SOURCES {
                if !sources.iter().any(|v| v.as_str() == Some(url)) {
                    sources.insert(index.min(sources.len()), json!(url));
                }
            }
        }
        if let Some(retrieved) = row.get_mut("retrieved").and_then(Value::as_array_mut) {
            for day in ["2026-12-11", "2026-12-18"] {
                if !retrieved.iter().any(|v| v.as_str() == Some(day)) {
                    retrieved.push(json!(day));
                }
            }
        }
    }
    if row["dataset"] == "payday_gic_rates" {
        if let Some(periods) = row
            .get_mut("effective_periods")
            .and_then(Value::as_array_mut)
            && !periods
                .iter()
                .any(|p| p["id"].as_str() == Some("2027-01-01/2027-03-31"))
        {
            periods.push(json!({
                "id": "2027-01-01/2027-03-31",
                "basis": "GIC quarter",
                "start": "2027-01-01",
                "end": "2027-03-31"
            }));
        }
        if let Some(retrieved) = row.get_mut("retrieved").and_then(Value::as_array_mut)
            && !retrieved.iter().any(|v| v.as_str() == Some("2026-12-11"))
        {
            retrieved.push(json!("2026-12-11"));
        }
    }
}
