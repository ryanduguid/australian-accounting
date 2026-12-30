// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Worker-specific tool contracts. Keep the stdio catalogue and engine results intact.
use aus_accounting_mcp_core::{adapters::freshness, contracts};
use serde_json::{Value, json};

mod schedule;

const FRESHNESS: &str = "get_data_freshness";
const WORKSHEET: &str = "tax_worksheet:";
const PAGE: usize = 4;
const STATEMENT: &str = "These dates and versions come from the deployed Worker. No live lookup. \
    UNKNOWN means the engine has no record. INSIDE_RECORDED_PERIOD means the date is covered. \
    Figures may have changed. Verify mutable facts against current official sources before relying \
    on a result.";

pub(super) fn describe(entry: &mut Value) {
    let description = entry["description"].as_str().unwrap_or_default();
    let hosted = match entry["name"].as_str() {
        Some("calc_payday_super_deadline") => description.replace(
            "Runs locally\nwithout network access",
            "Runs on a Cloudflare Worker without outbound requests",
        ),
        Some("review_div7a_loan") => description.replace(
            "Runs locally with no network",
            "Runs on a Cloudflare Worker with no outbound requests",
        ),
        Some("calculate_tax_worksheet") => {
            let hosted = description
                .replace("in aus-accounting://scope", "in describe_tax_worksheet")
                .replace("Local review aid", "Hosted review aid");
            let facts = &mut entry["inputSchema"]["properties"]["facts"]["description"];
            *facts = json!(facts.as_str().unwrap_or_default().replace(
                "Read calculation_worksheets in aus-accounting://scope",
                "Call describe_tax_worksheet for the kind",
            ));
            schedule::describe(entry);
            format!(
                "{hosted} For hire purchase, chattel mortgage, loan transactions, lessee lease, \
                lease remeasurement and TOFA accruals, the default gives totals and yearly figures. \
                Request response_detail full with the same facts and each next_offset as offset \
                until next_offset is null to get all rows."
            )
        }
        Some(FRESHNESS) => {
            freshness_schema(entry);
            "Summarise the datasets bundled with this Cloudflare Worker. Filter by hosted tool \
             or pass as_at (YYYY-MM-DD) to check recorded periods. Pass kind for one worksheet \
             or response_detail full for pages of periods, versions, dates and sources. Use \
             next_offset as offset for the next page. No live lookup. Currency is always \
             NOT_ESTABLISHED. Retain the statement and verify current official sources."
                .to_owned()
        }
        Some(name) => hosted_description(name, description),
        None => return,
    };
    entry["description"] = json!(hosted);
}

fn hosted_description(name: &str, description: &str) -> String {
    let note = match name {
        "get_reviewed_rate" => {
            let text = description
                .replace("with no folder to configure", "with no live connection")
                .replace(
                    "not perform general legislative research; use search_tax_rates to search the\n\
                 configured legislation corpus for rate, threshold and indexation provisions, and\n\
                 the reviewed engines for a calculation.",
                    "not perform general legislative research or calculations.",
                );
            return format!("{} Check status even when ok is true.", text.trim_end());
        }
        // Keep the separator from the tested tool list after this description.
        "describe_tax_worksheet" => "",
        "validate_abn" | "validate_acn" => {
            "Use only public or synthetic numbers. The check runs on the hosted service. \
             ok means the check ran. Inspect result to see whether the digits passed."
        }
        "get_lodgment_due_dates" | "list_ato_benchmark_industries" | "get_ato_benchmarks" => {
            "Use only public or synthetic inputs. ok means the review ran. It establishes \
             neither compliance nor a known verdict."
        }
        _ => return description.to_owned(),
    };
    let text = description
        .trim_end()
        .replace(
            "Reads bundled data locally",
            "Reads bundled data on the Worker",
        )
        .replace(
            "Runs locally with no network",
            "Runs on the Worker without outbound requests",
        );
    format!("{text} {note}")
}

fn freshness_schema(entry: &mut Value) {
    let properties = &mut entry["inputSchema"]["properties"];
    properties["tool"]["anyOf"][0]["enum"] = contracts::CATALOGUE["tools"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|tool| tool["name"].clone())
        .collect();
    properties["kind"] = json!({"type":"string","minLength":1,"maxLength":80,
        "description":"Return the full record for one served worksheet kind, such as gst."});
    properties["response_detail"] = json!({"type":"string","enum":["summary","full"],
        "default":"summary","description":"Full returns up to 4 complete records per page."});
    properties["offset"] = json!({"type":"integer","minimum":0,
        "description":"Start a full page at next_offset from the previous reply."});
    let output = &mut entry["outputSchema"]["properties"];
    output["server"]["description"] = json!("Deployed connector name and version.");
    output["datasets"]["description"] =
        json!("Complete records for a kind or full page. Empty in summaries.");
    output["summary"] = json!({"type":"object","description":"Matching datasets, worksheets, versions and recorded dates."});
    output["next_offset"] = json!({"anyOf":[{"type":"integer"},{"type":"null"}],
        "description":"Next full page, or null if there is no further page."});
    output["not_listed"]["description"] = json!("Scope of this hosted report.");
    let fields = &mut entry["outputSchema"]["$defs"]["DatasetFreshness"]["properties"];
    fields["engine_version"]["description"] = json!("Bundled engine version, or UNKNOWN.");
    fields["effective_periods"]["description"] =
        json!("Recorded periods. Coverage does not establish currency.");
    for field in [
        "effective_periods",
        "sources",
        "retrieved",
        "source_checked",
    ] {
        fields[field]["anyOf"][1]["description"] =
            json!("The bundled engine records no such fact.");
    }
}

pub(super) fn call(name: &str, arguments: &Value) -> Value {
    if name == "calculate_tax_worksheet"
        && let Some(key) = schedule::rows(&arguments["facts"]["kind"])
    {
        return schedule::call(name, arguments, key).unwrap_or_else(|reason| {
            contracts::error(format!("Error executing tool {name}: {reason}"))
        });
    }
    if name != FRESHNESS {
        return aus_accounting_mcp_core::call(name, arguments);
    }
    match report(arguments).and_then(|result| {
        contracts::validate_output(name, &result)?;
        Ok(result)
    }) {
        Ok(result) => contracts::compact_success(result),
        Err(reason) => contracts::error(format!("Error executing tool {name}: {reason}")),
    }
}

// JSON Schema accepts 4.0 and 4e0 as integers. Keep the decimal digits exact
// so a nearby fraction cannot round to a valid offset.
fn page_offset(value: &Value) -> Option<usize> {
    let text = value.as_number()?.as_str();
    let (mantissa, exponent) = text.split_once(['e', 'E']).unwrap_or((text, "0"));
    let decimals = mantissa.split_once('.').map_or(0, |(_, tail)| tail.len());
    let digits = mantissa.replace('.', "");
    let significant = digits.trim_end_matches('0');
    if significant.is_empty() || significant == "-" {
        return Some(0);
    }
    let zeros = digits.len() - significant.len();
    let power = exponent
        .parse::<i64>()
        .ok()?
        .checked_add(i64::try_from(zeros).ok()?)?
        .checked_sub(i64::try_from(decimals).ok()?)?;
    let scale = 10usize.checked_pow(u32::try_from(power).ok()?)?;
    significant.parse::<usize>().ok()?.checked_mul(scale)
}

fn filters(input: &Value) -> Result<(Option<&str>, bool, usize), String> {
    let args = input.as_object().ok_or("arguments must be an object")?;
    for key in args.keys() {
        if !matches!(
            key.as_str(),
            "tool" | "kind" | "as_at" | "response_detail" | "offset"
        ) {
            return Err(format!("unsupported argument: {key}"));
        }
    }
    if !input["as_at"].is_null() && !input["as_at"].is_string() {
        return Err("as_at must be a YYYY-MM-DD date".into());
    }
    let tool = &input["tool"];
    if !tool.is_null() && tool.as_str().and_then(contracts::tool).is_none() {
        return Err("tool must name a hosted tool".into());
    }
    let kind = args
        .get("kind")
        .map(|value| {
            value
                .as_str()
                .filter(|s| (1..=80).contains(&s.len()))
                .ok_or("invalid worksheet kind")
        })
        .transpose()?;
    let (full, offset) = detail(input, kind.is_some())?;
    Ok((kind, full, offset))
}

fn detail(input: &Value, single_record: bool) -> Result<(bool, usize), String> {
    let full = match input.get("response_detail") {
        None => single_record,
        Some(value) if value == "full" => true,
        Some(value) if value == "summary" => single_record,
        _ => return Err("response_detail must be summary or full".into()),
    };
    let offset = match input.get("offset") {
        None => 0,
        Some(value) if full => page_offset(value).ok_or("offset must be a non-negative integer")?,
        _ => return Err("offset needs full detail".into()),
    };
    Ok((full, offset))
}

fn report(input: &Value) -> Result<Value, String> {
    let (kind, full, offset) = filters(input)?;
    let mut report = freshness::report_on(input, || hosted_rows(kind))?;
    let rows = report["datasets"]
        .as_array_mut()
        .ok_or("missing dataset list")?;
    let count = rows.len();
    if kind.is_some() && count == 0 {
        return Err("no served worksheet matches kind and tool".into());
    }
    if offset != 0 && offset >= count {
        return Err("offset is outside the report".into());
    }
    let summary = summary(rows);
    let end = if full { (offset + PAGE).min(count) } else { 0 };
    rows.truncate(end);
    rows.drain(..offset);
    report["server"] = json!({"distribution":"aus-accounting-connector",
                              "version":env!("CARGO_PKG_VERSION")});
    report["statement"] = json!(STATEMENT);
    report["summary"] = summary;
    report["next_offset"] = json!((full && end < count).then_some(end));
    report["not_listed"] = json!("Only hosted datasets are listed. refuse_div7a reads no dataset.");
    Ok(report)
}

fn hosted_rows(kind: Option<&str>) -> Result<Vec<Value>, String> {
    let mut rows = freshness::served()?;
    if let Some(kind) = kind {
        let wanted = format!("{WORKSHEET}{kind}");
        rows.retain(|row| row["dataset"] == wanted);
    }
    for row in &mut rows {
        let dataset = row["dataset"].as_str().ok_or("missing dataset name")?;
        let extra = if dataset.starts_with(WORKSHEET) {
            Some("describe_tax_worksheet")
        } else if dataset == "payday_business_day_calendar" {
            Some("upcoming_super_deadlines")
        } else {
            None
        };
        let tools = row["tools"].as_array_mut().ok_or("missing tool list")?;
        tools.retain(|tool| tool.as_str().and_then(contracts::tool).is_some());
        tools.extend(extra.map(Value::from));
        tools.push(json!(FRESHNESS));
    }
    Ok(rows)
}

fn summary(rows: &[Value]) -> Value {
    let mut versions = json!({});
    let mut dates = Vec::new();
    let mut statuses = std::collections::BTreeMap::new();
    let mut worksheets = 0;
    let mut checked = Vec::new();
    for row in rows {
        if let Some(engine) = row["engine"].as_str() {
            versions[engine] = row["engine_version"].clone();
        }
        if let Some(status) = row["as_at_status"].as_str() {
            *statuses.entry(status).or_insert(0) += 1;
        }
        if row["dataset"]
            .as_str()
            .is_some_and(|name| name.starts_with(WORKSHEET))
        {
            worksheets += 1;
            if let Some(date) = row["source_checked"].as_str().filter(|d| *d != "UNKNOWN") {
                checked.push(date);
            }
        } else {
            dates.push(super::ordered(
                row,
                &["dataset", "retrieved", "source_checked", "as_at_status"],
            ));
        }
    }
    json!({"datasets":rows.len(), "worksheets":worksheets, "engine_versions":versions,
           "worksheet_source_checks":{"earliest":checked.iter().min(),"latest":checked.iter().max(),
                                      "unknown":worksheets - checked.len()},
           "non_worksheet_dates":dates,"as_at_counts":statuses})
}
