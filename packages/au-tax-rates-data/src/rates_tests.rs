// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! The behaviours of `tests/test_dataset.py`, `test_numeric_validation.py`,
//! `test_pattern_reports.py` and `test_ato_tables.py` at 24fcf24, one test
//! here per Python test. Where Python monkeypatched `subprocess.run`,
//! `fetch_text`, `HTTPSConnection`, `load_records` or `fetch_all`, these call
//! the step below the patched one with the same fabricated input.
use std::sync::atomic::{AtomicUsize, Ordering as AtomicOrdering};

use super::*;

// ------------------------------------------------------------------ helpers

fn s(text: &str) -> S {
    pts(text)
}

fn st(points: &[u32]) -> String {
    points.iter().filter_map(|&cp| char::from_u32(cp)).collect()
}

fn j(text: &str) -> Json {
    pyjson::loads_standard(text).expect("test JSON")
}

fn int(n: i64) -> Json {
    Json::Int(BigInt::from(n))
}

fn nl() -> &'static str {
    if cfg!(windows) { "\r\n" } else { "\n" }
}

fn ctx() -> Ctx {
    Ctx::new()
}

fn records() -> Vec<Json> {
    load_records(&ctx()).expect("the committed records load")
}

fn by_id(records: &[Json], id: &str) -> Json {
    records
        .iter()
        .find(|r| r.at("id").as_str() == Some(id))
        .cloned()
        .expect("record id")
}

/// `dict(record, key=value)`.
fn with(record: &Json, key: &str, value: Json) -> Json {
    let mut record = record.clone();
    set(&mut record, key, value);
    record
}

fn set(record: &mut Json, key: &str, value: Json) {
    let Json::Object(pairs) = record else {
        panic!("not a dict")
    };
    match pairs.iter_mut().find(|(k, _)| k.as_str() == Some(key)) {
        Some(pair) => pair.1 = value,
        None => pairs.push((PyStr::Text(key.into()), value)),
    }
}

fn without(record: &Json, key: &str) -> Json {
    let Json::Object(pairs) = record else {
        panic!("not a dict")
    };
    Json::Object(
        pairs
            .iter()
            .filter(|(k, _)| k.as_str() != Some(key))
            .cloned()
            .collect(),
    )
}

fn row_mut(scale: &mut Json, i: usize) -> &mut Json {
    let Json::Array(rows) = scale else {
        panic!("not a list")
    };
    &mut rows[i]
}

fn snapshot(record: &Json) -> S {
    let snap = snapshot_path(&ctx(), &str_points(record.at("source_url"))).expect("snapshot path");
    pts(&snap.read().expect("snapshot text"))
}

fn replace(text: &[u32], from: &str, to: &str) -> S {
    pts(&st(text).replace(from, to))
}

fn texts(problems: &[S]) -> Vec<String> {
    problems.iter().map(|p| st(p)).collect()
}

fn validate(record: &Json) -> Vec<String> {
    texts(&validate_record(record, None).expect("no exception"))
}

fn page(record: &Json, text: &str) -> Vec<String> {
    texts(&page_problems(record, &s(text)).expect("no exception"))
}

fn date(text: &str) -> Date {
    fromisoformat(&Json::str(text)).expect("ISO date")
}

/// `{r["source_url"]: snapshot(r) for r in records}`.
fn snapshot_pages(records: &[Json]) -> Vec<(Json, Page)> {
    let mut pages: Vec<(Json, Page)> = Vec::new();
    for record in records {
        let url = record.at("source_url").clone();
        let text = Ok(snapshot(record));
        match pages.iter_mut().find(|(u, _)| *u == url) {
            Some(slot) => slot.1 = text,
            None => pages.push((url, text)),
        }
    }
    pages
}

fn report(records: &[Json], pages: &[(Json, Page)], today: &str) -> (String, usize) {
    let (report, findings) = build_report(&ctx(), records, pages, today).expect("no exception");
    (st(&report), findings)
}

fn found(number: &str) -> Found {
    Found::Number(Decimal::parse(number).expect("decimal"))
}

fn same(a: &Found, b: &Found) -> bool {
    match (a, b) {
        (Found::Date(x), Found::Date(y)) => x == y,
        (Found::Number(x), Found::Number(y)) => {
            x.equals(y).unwrap_or(false) && x.to_string() == y.to_string()
        }
        _ => false,
    }
}

/// A fresh folder under the system temporary folder.
fn tmp(name: &str) -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, AtomicOrdering::Relaxed);
    let path = std::env::temp_dir().join(format!("rates-test-{}-{name}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).expect("temporary folder");
    path
}

fn out() -> Out<Vec<u8>> {
    Out::new(Vec::new())
}

fn printed(out: Out<Vec<u8>>) -> String {
    String::from_utf8(out.w).expect("UTF-8 output")
}

/// `cmd_validate` with `DATA` pointed at a folder holding these files.
fn validate_folder(files: &[(&str, Vec<u8>)]) -> (i32, String) {
    let folder = tmp("data");
    for (name, content) in files {
        std::fs::write(folder.join(name), content).expect("write record");
    }
    let real = ctx();
    let ctx = Ctx {
        data: PyPath::new(&folder.to_string_lossy()),
        root: real.root,
        snapshots: real.snapshots,
    };
    let mut out = out();
    let code = cmd_validate(&ctx, &mut out).expect("no exception");
    let _ = std::fs::remove_dir_all(&folder);
    (code, printed(out))
}

fn first_aud() -> Json {
    records()
        .into_iter()
        .find(|r| r.at("unit").as_str() == Some("AUD"))
        .expect("an AUD record")
}

/// `json.dumps(value, sort_keys=True)`: ASCII, so every code point is a char.
fn dumps(value: &Json) -> Vec<u8> {
    pyvalue::dumps_with(value, None, true, true)
        .into_iter()
        .map(|cp| char::from_u32(cp).expect("ensure_ascii writes ASCII"))
        .collect::<String>()
        .into_bytes()
}

/// `json.dumps(value, indent=2, ensure_ascii=False)`.
fn dumps_indented(value: &Json, level: usize, out: &mut String) {
    let pad = |level: usize| "  ".repeat(level);
    match value {
        Json::Null => out.push_str("null"),
        Json::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Json::Int(i) => out.push_str(&i.to_string()),
        Json::Float(f) => out.push_str(&py::float_repr(*f)),
        Json::Str(text) => dump_text(&text.code_points(), out),
        Json::Array(items) if items.is_empty() => out.push_str("[]"),
        Json::Array(items) => {
            out.push_str("[\n");
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push_str(",\n");
                }
                out.push_str(&pad(level + 1));
                dumps_indented(item, level + 1, out);
            }
            out.push('\n');
            out.push_str(&pad(level));
            out.push(']');
        }
        Json::Object(pairs) if pairs.is_empty() => out.push_str("{}"),
        Json::Object(pairs) => {
            out.push_str("{\n");
            for (i, (key, item)) in pairs.iter().enumerate() {
                if i > 0 {
                    out.push_str(",\n");
                }
                out.push_str(&pad(level + 1));
                dump_text(&key.code_points(), out);
                out.push_str(": ");
                dumps_indented(item, level + 1, out);
            }
            out.push('\n');
            out.push_str(&pad(level));
            out.push('}');
        }
    }
}

fn dump_text(points: &[u32], out: &mut String) {
    out.push('"');
    for &cp in points {
        match cp {
            0x22 => out.push_str("\\\""),
            0x5c => out.push_str("\\\\"),
            0x0a => out.push_str("\\n"),
            0x0d => out.push_str("\\r"),
            0x09 => out.push_str("\\t"),
            0x08 => out.push_str("\\b"),
            0x0c => out.push_str("\\f"),
            0..0x20 => out.push_str(&format!("\\u{cp:04x}")),
            _ => out.push(char::from_u32(cp).expect("no lone surrogate in the data")),
        }
    }
    out.push('"');
}

// ------------------------------------------------------------------ test_dataset.py

#[test]
fn every_file_is_named_after_its_unique_id() {
    let records = records();
    let mut ids: Vec<String> = records
        .iter()
        .map(|r| pyvalue::py_str(r.at("id")))
        .collect();
    let count = ids.len();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), count);
    let mut stems: Vec<String> = glob_json(&ctx().data)
        .expect("the data folder lists")
        .iter()
        .map(|e| st(&e.stem()))
        .collect();
    stems.sort();
    assert_eq!(stems, ids);
}

#[test]
fn validation_accepts_a_record_named_after_its_id() {
    let record = first_aud();
    let filename = format!("{}.json", pyvalue::py_str(record.at("id")));
    let (code, output) = validate_folder(&[(&filename, dumps(&record))]);
    assert_eq!(code, 0, "{output}");
    assert_eq!(output, format!("0 record(s) with problems{}", nl()));
}

#[test]
fn validation_refuses_a_record_with_the_wrong_filename() {
    let record = first_aud();
    let (code, output) = validate_folder(&[("croft-manor.json", dumps(&record))]);
    assert_eq!(code, 1, "{output}");
    assert!(output.contains("id does not match file name 'croft-manor'"));
}

#[test]
fn validation_refuses_a_copied_record_with_a_duplicate_id() {
    let record = first_aud();
    let filename = format!("{}.json", pyvalue::py_str(record.at("id")));
    let (code, output) = validate_folder(&[
        (&filename, dumps(&record)),
        ("duplicate.json", dumps(&record)),
    ]);
    assert_eq!(code, 1, "{output}");
    assert!(output.contains("id does not match file name 'duplicate'"));
    assert!(output.ends_with(&format!("1 record(s) with problems{}", nl())));
}

#[test]
fn validation_refuses_records_with_swapped_ids() {
    let records: Vec<_> = records().into_iter().take(2).collect();
    let first_filename = format!("{}.json", pyvalue::py_str(records[0].at("id")));
    let second_filename = format!("{}.json", pyvalue::py_str(records[1].at("id")));
    let (code, output) = validate_folder(&[
        (&first_filename, dumps(&records[1])),
        (&second_filename, dumps(&records[0])),
    ]);
    assert_eq!(code, 1, "{output}");
    assert!(output.ends_with(&format!("2 record(s) with problems{}", nl())));
}

#[test]
fn record_passes_schema_quote_and_pattern_checks() {
    for record in records() {
        let problems = validate_record(&record, Some(&snapshot(&record))).expect("no exception");
        assert_eq!(
            texts(&problems),
            Vec::<String>::new(),
            "{}",
            pyvalue::py_str(record.at("id"))
        );
    }
}

#[test]
fn pattern_reads_the_committed_value_from_the_snapshot() {
    let mut checked = 0;
    for record in records() {
        let Some(pattern) = record.get("pattern").filter(|p| p.truthy()) else {
            continue;
        };
        let text = norm(&snapshot(&record));
        let compiled = compile(pattern).expect("pattern compiles");
        let m = compiled.search(&text).expect("pattern matches");
        let (start, end) = m.span(1).expect("group 1");
        let read = parse_text(record.at("unit"), &text[start..end]).expect("value parses");
        let expected = if record.at("unit").as_str() == Some("date") {
            Found::Date(str_points(record.at("value")))
        } else {
            Found::Number(str_decimal(record.at("value")).expect("decimal value"))
        };
        let equal = match (&read, &expected) {
            (Found::Date(a), Found::Date(b)) => a == b,
            (Found::Number(a), Found::Number(b)) => a.equals(b).expect("comparable"),
            _ => false,
        };
        assert!(equal, "{}", pyvalue::py_str(record.at("id")));
        checked += 1;
    }
    assert!(checked > 0);
}

#[test]
fn parse_text_units() {
    for (unit, text, expected) in [
        ("AUD", "$32,500", found("32500")),
        ("AUD", "$7,483.05", found("7483.05")),
        ("percent", "8.77%", found("8.77")),
        ("percent", "12.00", found("12.00")),
        ("cents_per_km", "91 cents", found("91")),
        ("cents_per_km", "70c", found("70")),
        ("factor", "2.0802", found("2.0802")),
        ("factor", "2", found("2")),
        ("date", "1\u{a0}July 2026", Found::Date(s("2026-07-01"))),
    ] {
        let read = parse_text(&Json::str(unit), &s(text)).expect("parses");
        assert!(same(&read, &expected), "{unit} {text}");
    }
    // Decimal("12.00") == Decimal("12"), as the Python test compares.
    let Found::Number(twelve) = parse_text(&Json::str("percent"), &s("12.00")).unwrap() else {
        panic!()
    };
    assert!(twelve.equals(&decimal(12)).unwrap());
}

#[test]
fn parse_text_rejects_other_formats() {
    for (unit, text) in [
        ("AUD", "about $30k"),
        ("percent", "47 per cent"),
        ("date", "2026-07-01"),
        ("factor", "2.08%"),
        ("factor", ".5"),
    ] {
        let Err(e) = parse_text(&Json::str(unit), &s(text)) else {
            panic!("{unit} {text} parsed")
        };
        assert!(e.is("ValueError"), "{unit} {text}: {}", e.class);
    }
}

#[test]
fn check_value_rejects_bad_values() {
    for (unit, value) in [
        ("AUD", int(-1)),
        ("AUD", Json::str("75000")),
        ("AUD", Json::Bool(true)),
        ("percent", int(101)),
        ("date", Json::str("27 August 2025")),
    ] {
        assert!(!check_value(unit, &value).unwrap().is_empty(), "{unit}");
    }
}

#[test]
fn tax_scale_base_amounts_must_add_up() {
    let mut scale = records()
        .into_iter()
        .find(|r| r.at("unit").as_str() == Some("tax_scale"))
        .unwrap()
        .at("value")
        .clone();
    assert!(check_scale(&scale).unwrap().is_empty());
    let row = row_mut(&mut scale, 2);
    let bumped = match row.at("base_tax") {
        Json::Int(i) => Json::Int(i + 1),
        Json::Float(f) => Json::Float(f + 1.0),
        other => panic!("{other:?}"),
    };
    set(row, "base_tax", bumped);
    assert!(
        texts(&check_scale(&scale).unwrap())
            .iter()
            .any(|p| p.contains("base_tax"))
    );
}

#[test]
fn schema_rejects_missing_fields_and_foreign_sources() {
    let first = records()[0].clone();
    assert!(validate(&without(&first, "quote")).contains(&"missing or wrong type: quote".into()));
    let foreign = with(&first, "source_url", Json::str("https://example.com/rates"));
    assert!(validate(&foreign).contains(&"source_url is not a public ato.gov.au page".into()));
}

#[test]
fn income_year_must_describe_adjacent_calendar_years() {
    let first = records()[0].clone();
    for year in [
        "2026-99",
        "2026-26",
        "2026-25",
        "2026-27\n",
        "0000-01",
        "9999-00",
    ] {
        let record = with(
            &first,
            "period",
            Json::obj([("income_year", Json::str(year))]),
        );
        assert!(
            validate(&record).iter().any(|p| p.contains("income_year")),
            "{year:?}"
        );
    }
}

#[test]
fn valid_periods_keep_century_rollover_open_bounds_and_retrieval_dates() {
    let first = records()[0].clone();
    for period in [
        r#"{"income_year": "2026-27"}"#,
        r#"{"income_year": "1999-00"}"#,
        r#"{"income_year": "2099-00"}"#,
        r#"{"effective_from": "2026-07-01", "effective_to": "2027-06-30"}"#,
        r#"{"effective_from": "2024-02-29", "effective_to": "2024-02-29"}"#,
        r#"{"effective_from": "2026-07-01"}"#,
        r#"{"effective_to": "2026-06-30"}"#,
        r#"{"as_at": "2026-06-01", "effective_from": "2026-07-01"}"#,
    ] {
        assert_eq!(
            validate(&with(&first, "period", j(period))),
            Vec::<String>::new(),
            "{period}"
        );
    }
}

#[test]
fn effective_period_cannot_end_before_it_starts() {
    let record = with(
        &records()[0],
        "period",
        j(r#"{"effective_from": "2026-07-01", "effective_to": "2026-06-30"}"#),
    );
    assert!(validate(&record).contains(&"effective_to precedes effective_from".into()));
}

#[test]
fn invalid_period_dates_report_a_problem_without_comparing_them() {
    let first = records()[0].clone();
    for invalid in [
        Json::str("2026-02-29"),
        Json::str("2024-02-30"),
        Json::str("0000-01-01"),
        int(20260701),
        Json::Null,
    ] {
        let period = Json::obj([
            ("effective_from", invalid.clone()),
            ("effective_to", Json::str("2026-06-30")),
        ]);
        let problems = validate(&with(&first, "period", period));
        assert!(
            problems.iter().any(|p| p.starts_with("effective_from:")),
            "{invalid:?}"
        );
    }
}

#[test]
fn page_problems_report_changed_value_and_missing_quote() {
    let record = by_id(&records(), "concessional-cap-2026-27");
    let changed = replace(&snapshot(&record), "$32,500", "$35,000");
    let problems = texts(&page_problems(&record, &changed).unwrap());
    assert!(problems.contains(&"quote not found on page".into()));
    assert!(problems.contains(&"value changed: 32500 -> $35,000".into()));
}

#[test]
fn report_flags_missing_pages_and_passes_unchanged_pages() {
    let records = records();
    let mut pages = snapshot_pages(&records);
    let (text, findings) = report(&records, &pages, "2026-09-24");
    assert!(findings == 0 && text.contains("0 finding(s)"));

    let missing = pages[0].0.clone();
    pages[0].1 = Err(Exc::msg("RuntimeError", "HTTP 404"));
    let (text, findings) = report(&records, &pages, "2026-09-24");
    let affected = records
        .iter()
        .filter(|r| *r.at("source_url") == missing)
        .count();
    assert_eq!(findings, affected);
    assert!(text.contains("page missing or unreadable (HTTP 404)"));
}

#[test]
fn report_notes_only_pages_whose_body_changed() {
    // A footer edit reaches every page at once; noting all of them buried the
    // one page that gained a new year's figure.
    let records = records();
    let mut pages = snapshot_pages(&records);
    for (_, page) in &mut pages {
        let text = page.as_ref().unwrap().clone();
        *page = Ok(replace(&text, "Privacy policy", "Privacy notice"));
    }
    let (text, findings) = report(&records, &pages, "2026-09-24");
    assert!(findings == 0 && !text.contains("## Pages with changed wording"));
    // A header edit too, including the GIC page whose capture reads "MenuSearch".
    for (_, page) in &mut pages {
        let text = page.as_ref().unwrap().clone();
        let mut lines: Vec<S> = splitlines(&text).into_iter().map(<[u32]>::to_vec).collect();
        lines.insert(1, s("A new header link"));
        *page = Ok(lines.join(&[u32::from('\n')][..]));
    }
    let (text, findings) = report(&records, &pages, "2026-09-24");
    assert!(findings == 0 && !text.contains("## Pages with changed wording"));

    let url = by_id(&records, "concessional-cap-2026-27")
        .at("source_url")
        .clone();
    let slot = pages.iter_mut().find(|(u, _)| *u == url).unwrap();
    // re.sub(r"(?m)^(QC\s?\d+)$", "A new cap applies from 1 July 2027.\n\1", page)
    let text = slot.1.as_ref().unwrap().clone();
    let lines: Vec<S> = text
        .split(|&c| c == u32::from('\n'))
        .map(|line| {
            if is_qc_line(line) {
                p!("A new cap applies from 1 July 2027.\n", line)
            } else {
                line.to_vec()
            }
        })
        .collect();
    slot.1 = Ok(lines.join(&[u32::from('\n')][..]));
    let (text, findings) = report(&records, &pages, "2026-09-24");
    assert_eq!(findings, 0);
    assert_eq!(text.matches("\n- https://").count(), 1);
    assert!(text.contains(&format!("- {}", pyvalue::py_str(&url))));
}

#[test]
fn a_record_ending_without_a_successor_is_a_finding() {
    // After 30 June 2027 the SG record kept passing with no 2027-28 figure.
    let records = records();
    let sg = by_id(&records, "super-guarantee-rate-2026-27");
    let sg_findings = |records: &[Json], today: &str| -> Vec<String> {
        texts(&expiring(records, &date(today)).unwrap())
            .into_iter()
            .filter(|f| f.starts_with("`super-guarantee"))
            .collect()
    };
    assert!(expiring(&records, &date("2026-09-24")).unwrap().is_empty());
    assert!(sg_findings(&records, "2027-06-15").is_empty());
    assert_eq!(
        sg_findings(&records, "2027-06-17"),
        [
            "`super-guarantee-rate-2026-27`: ends 2027-06-30 and no record for this figure starts 2027-07-01"
        ]
    );
    let successor = with(
        &with(&sg, "id", Json::str("super-guarantee-rate-2027-28")),
        "period",
        j(r#"{"effective_from": "2027-07-01", "effective_to": "2028-06-30"}"#),
    );
    let mut more = records.clone();
    more.push(successor);
    assert!(sg_findings(&more, "2027-06-17").is_empty());
    // Consecutive GIC quarters succeed one another; the last one does not.
    let gic_at = |day| -> Vec<String> {
        texts(&expiring(&records, &date(day)).unwrap())
            .into_iter()
            .map(|f| f.split(':').next().unwrap().to_string())
            .filter(|id| id.starts_with("`gic-"))
            .collect()
    };
    assert!(gic_at("2026-12-20").is_empty());
    assert_eq!(gic_at("2027-03-20"), ["`gic-annual-rate-jan-mar-2027`"]);
    let (text, _) = report(&records, &snapshot_pages(&records), "2027-07-01");
    assert!(text.contains("`super-guarantee-rate-2026-27`: ends 2027-06-30"));
}

#[test]
fn only_figures_with_no_known_start_keep_the_retrieval_date() {
    // Eight figures whose page names no year once took the retrieval date as
    // their period, although the law gives their start. No law was found that
    // sets the PAYG entry thresholds, and the update date is the page's own.
    let mut retrieval_only: Vec<String> = records()
        .iter()
        .filter(|r| !has(r.at("period"), "effective_from") && !has(r.at("period"), "income_year"))
        .map(|r| pyvalue::py_str(r.at("id")))
        .collect();
    retrieval_only.sort();
    assert_eq!(
        retrieval_only,
        [
            "key-super-rates-page-updated",
            "payg-instalments-entry-instalment-income",
            "payg-instalments-entry-notional-tax",
            "payg-instalments-entry-tax-payable",
        ]
    );
}

/// The first and last day a record's period covers, with no last day for a
/// figure still in force. `None` for a period that is only a retrieval date.
fn span(record: &Json) -> Option<(Date, Date)> {
    let period = record.at("period");
    let day = |key: &str| period.get(key).and_then(Json::as_str).map(date);
    if let Some(from) = day("effective_from") {
        return Some((from, day("effective_to").unwrap_or(crate::py::MAX_DATE)));
    }
    let year = period.get("income_year")?.as_str()?;
    let first: i32 = year[..4].parse().expect("income year");
    Some((
        date(&format!("{first}-07-01")),
        date(&format!("{}-06-30", first + 1)),
    ))
}

/// The value of the figure `id` records, on `day`, from whichever record for
/// that figure (its label) is in force then.
fn figure_on(records: &[Json], id: &str, day: Date) -> Option<String> {
    let label = pyvalue::py_str(by_id(records, id).at("label"));
    let values: Vec<String> = records
        .iter()
        .filter(|r| pyvalue::py_str(r.at("label")) == label)
        .filter(|r| span(r).is_some_and(|(from, to)| from <= day && day <= to))
        .map(|r| pyvalue::py_str(r.at("value")))
        .collect();
    assert!(
        values.len() <= 1,
        "{id}: {values:?} in force on {}",
        day.isoformat()
    );
    values.into_iter().next()
}

#[test]
fn moved_starts_apply_from_their_first_day_only() {
    // These figures once started on a date taken from the page or from a later
    // provision, not when the law first applied them. The FBT years starting
    // 1 April 2015 and 2016 had the 49% rate, and the carry-forward balance
    // test first applies to the 2019-20 cap.
    let records = records();
    let cases = [
        ("lito-income-limit", "2012-06-30", "2012-07-01", "66667"),
        ("fbt-rate", "2016-04-01", "2017-04-01", "47"),
        (
            "fbt-type-1-gross-up-rate",
            "2016-04-01",
            "2017-04-01",
            "2.0802",
        ),
        (
            "fbt-type-2-gross-up-rate",
            "2016-04-01",
            "2017-04-01",
            "1.8868",
        ),
        (
            "carry-forward-concessional-balance-limit",
            "2018-07-01",
            "2019-07-01",
            "500000",
        ),
    ];
    let mut wrong = Vec::new();
    for (id, earlier, start, value) in cases {
        let (earlier, start) = (date(earlier), date(start));
        let got = figure_on(&records, id, start);
        if got.as_deref() != Some(value) {
            wrong.push(format!(
                "{id} on {}: {got:?}, not {value}",
                start.isoformat()
            ));
        }
        let mut day = earlier;
        while day < start {
            if figure_on(&records, id, day).as_deref() == Some(value) {
                wrong.push(format!("{id} is already {value} on {}", day.isoformat()));
                break;
            }
            day = day.add_days(1).expect("date in range");
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn records_for_one_figure_do_not_overlap() {
    // `validate` requires each id to match its file name, so an id has one
    // record. A figure can have several, matched by label as `expiring` does:
    // the instant asset write-off record must close before its successor opens.
    let overlaps = |records: &[Json]| -> Vec<String> {
        let mut found = Vec::new();
        for (i, a) in records.iter().enumerate() {
            for b in &records[i + 1..] {
                if pyvalue::py_str(a.at("label")) != pyvalue::py_str(b.at("label")) {
                    continue;
                }
                if let (Some((a_from, a_to)), Some((b_from, b_to))) = (span(a), span(b))
                    && a_from <= b_to
                    && b_from <= a_to
                {
                    let mut ids = [pyvalue::py_str(a.at("id")), pyvalue::py_str(b.at("id"))];
                    ids.sort();
                    found.push(ids.join(" and "));
                }
            }
        }
        found
    };
    let records = records();
    assert_eq!(overlaps(&records), Vec::<String>::new());
    let mut reopened = records.clone();
    let old = reopened
        .iter_mut()
        .find(|r| r.at("id").as_str() == Some("instant-asset-write-off-threshold"))
        .expect("record id");
    set(old, "period", j(r#"{"effective_from": "2023-07-01"}"#));
    assert_eq!(
        overlaps(&reopened),
        ["instant-asset-write-off-threshold and instant-asset-write-off-threshold-from-2026-07-01"]
    );
}

fn renderings(value: &Json) -> Vec<String> {
    texts(&scale_renderings(&json_scale_rows(value).unwrap()).unwrap())
}

#[test]
fn a_scale_must_match_the_brackets_its_quote_prints() {
    // Firecrawl once returned the 2025-26 scale for 2026-27, and every
    // arithmetic check passed it.
    let records = records();
    let current = by_id(&records, "resident-tax-rates-2026-27");
    let previous = by_id(&records, "resident-tax-rates-2025-26");
    assert!(validate(&current).is_empty() && validate(&previous).is_empty());
    assert_eq!(
        renderings(current.at("value"))[..2],
        [
            "15c for each $1 over $18,200",
            "$4,020 plus 30c for each $1 over $45,000"
        ]
    );
    let problems = validate(&with(&current, "value", previous.at("value").clone()));
    assert!(
        problems.contains(&"quote does not show the bracket '16c for each $1 over $18,200'".into())
    );
    assert_eq!(problems.len(), 4);
}

#[test]
fn a_scale_taxed_from_the_first_dollar_renders_without_an_over_amount() {
    let foreign = by_id(&records(), "foreign-resident-tax-rates-2025-26");
    assert_eq!(
        renderings(foreign.at("value")),
        [
            "30c for each $1",
            "$40,500 plus 37c for each $1 over $135,000",
            "$60,850 plus 45c for each $1 over $190,000"
        ]
    );
    let mut shifted = foreign.at("value").clone();
    set(row_mut(&mut shifted, 0), "marginal_rate", Json::Float(32.5));
    set(row_mut(&mut shifted, 1), "base_tax", int(43875));
    set(row_mut(&mut shifted, 2), "base_tax", int(64225));
    assert!(check_scale(&shifted).unwrap().is_empty());
    assert!(
        validate(&with(&foreign, "value", shifted))
            .contains(&"quote does not show the bracket '32.5c for each $1'".into())
    );
}

#[test]
fn data_files_are_stable_json() {
    for entry in glob_json(&ctx().data).expect("the data folder lists") {
        let text = read_text(&entry.path, &entry.display).unwrap();
        let mut canonical = String::new();
        dumps_indented(&loads(&text).unwrap(), 0, &mut canonical);
        canonical.push('\n');
        assert_eq!(text, canonical, "{}", entry.display);
    }
}

/// The browser's JSON reply, as `browser_reply` fabricated it.
fn browser_reply(code: i64, status: &str, loaded: bool, text: &str) -> String {
    if code == 2 {
        return String::new();
    }
    format!(
        r#"{{"status": {status}, "loaded": {loaded}, "url": "https://www.ato.gov.au/p", "title": "t", "text": "{text}"}}"#
    )
}

#[test]
fn fetch_text_returns_the_page_text_with_plain_spaces() {
    let text = format!("Cap $30,000 {}", "x".repeat(250));
    let read = read_reply(0, &browser_reply(0, "200", true, &text), "").unwrap();
    assert!(st(&read).starts_with("Cap $30,000 "));
    // The browser's non-breaking spaces become plain ones; line breaks and tabs stay.
    let read = read_reply(
        0,
        &browser_reply(
            0,
            "200",
            true,
            &format!("a\\u00a0b\\n\\tc{}", "x".repeat(250)),
        ),
        "",
    )
    .unwrap();
    assert!(st(&read).starts_with("a b\n\tc"));
}

#[test]
fn fetch_text_rejects_unusable_pages() {
    let x = "x".repeat(250);
    for (code, status, loaded, text, message) in [
        (1, "404", true, x.as_str(), "HTTP 404"),
        (0, "200", false, x.as_str(), "HTTP 200"),
        (0, "200", true, "Access denied", "nearly empty"),
        (2, "null", false, "", "ERR_NAME_NOT_RESOLVED"),
    ] {
        let stdout = browser_reply(code, status, loaded, text);
        let e = read_reply(code, &stdout, "ToolError: net::ERR_NAME_NOT_RESOLVED").unwrap_err();
        assert_eq!(e.class, "RuntimeError");
        assert!(st(&e.text).contains(message), "{message}: {}", st(&e.text));
    }
}

#[test]
fn fetch_all_keeps_each_failure_as_that_page_s_value() {
    let urls = [
        Json::str("https://www.ato.gov.au/ok"),
        Json::str("https://www.ato.gov.au/bad"),
    ];
    let pages = fetch_all_with(
        &urls,
        |url| {
            if pyvalue::py_str(url).ends_with("bad") {
                Err(Exc::msg(
                    "subprocess.TimeoutExpired",
                    "Command 'browser' timed out after 180 seconds",
                ))
            } else {
                Ok(s("text"))
            }
        },
        false,
    )
    .unwrap();
    assert_eq!(pages[0].1.as_ref().unwrap(), &s("text"));
    assert_eq!(
        pages[1].1.as_ref().unwrap_err().class,
        "subprocess.TimeoutExpired"
    );
    // An exception outside fetch_all's list ends the run.
    let e = fetch_all_with(&urls, |_| Err(type_error("boom")), false).unwrap_err();
    assert_eq!(e.class, "TypeError");
}

#[test]
fn fetch_text_rejects_a_success_shaped_reply_from_a_failed_browser() {
    let e = read_reply(3, &browser_reply(3, "200", true, &"x".repeat(250)), "").unwrap_err();
    assert_eq!(e.class, "RuntimeError");
    assert!(st(&e.text).contains("exited with code 3"));
}

#[test]
fn a_malformed_reply_fails_only_its_own_page() {
    let good = browser_reply(0, "200", true, &"x".repeat(250));
    let urls = [
        Json::str("https://www.ato.gov.au/bad"),
        Json::str("https://www.ato.gov.au/ok"),
    ];
    let pages = fetch_all_with(
        &urls,
        |url| {
            let bad = pyvalue::py_str(url).ends_with("bad");
            read_reply(0, if bad { "null" } else { &good }, "")
        },
        false,
    )
    .unwrap();
    assert_eq!(pages[0].1.as_ref().unwrap_err().class, "RuntimeError");
    assert_eq!(st(pages[1].1.as_ref().unwrap()), "x".repeat(250));
}

#[test]
fn the_payg_section_is_checked_not_its_contents_entry() {
    let record = by_id(&records(), "payg-tax-tables-effective");
    let heading = "Tax tables that were updated and apply from 1 July 2026";
    for edit in ["change", "remove"] {
        let text = snapshot(&record);
        let mut lines: Vec<S> = splitlines(&text).into_iter().map(<[u32]>::to_vec).collect();
        let at: Vec<usize> = (0..lines.len())
            .filter(|&i| strip(&lines[i]) == s(heading).as_slice())
            .collect();
        let [contents, section] = at[..] else {
            panic!("the heading appears twice")
        };
        lines[section] = if edit == "change" {
            s(&heading.replace("2026", "2027"))
        } else {
            S::new()
        };
        assert_eq!(strip(&lines[contents]), s(heading).as_slice());
        let changed = lines.join(&[u32::from('\n')][..]);
        assert!(
            !page_problems(&record, &changed).unwrap().is_empty(),
            "{edit}"
        );
    }
}

// ------------------------------------------------------------------ test_numeric_validation.py

#[test]
fn non_finite_values_are_refused() {
    for unit in ["AUD", "percent", "cents_per_km", "factor"] {
        for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert!(
                !check_value(unit, &Json::Float(value)).unwrap().is_empty(),
                "{unit} {value}"
            );
        }
    }
}

#[test]
fn finite_non_negative_values_remain_valid() {
    for (unit, value) in [
        ("AUD", int(0)),
        ("AUD", Json::Float(7483.05)),
        ("percent", int(0)),
        ("percent", int(100)),
        ("cents_per_km", int(91)),
        ("factor", Json::Float(2.0802)),
        ("AUD", Json::Int(BigInt::from(10).pow(400))),
    ] {
        assert!(
            check_value(unit, &value).unwrap().is_empty(),
            "{unit} {value:?}"
        );
    }
}

fn tax_scale() -> Json {
    j(r#"[
        {"from": 0, "to": 100, "base_tax": 0, "marginal_rate": 0},
        {"from": 101, "to": 200, "base_tax": 0, "marginal_rate": 10},
        {"from": 201, "to": null, "base_tax": 10, "marginal_rate": 20}
    ]"#)
}

#[test]
fn invalid_bracket_values_return_problems() {
    let (nan, inf) = (Json::Float(f64::NAN), Json::Float(f64::INFINITY));
    for (index, field, value) in [
        (0, "from", int(-1)),
        (0, "from", int(1)),
        (0, "from", Json::Bool(true)),
        (0, "to", Json::Float(100.5)),
        (0, "to", Json::Null),
        (0, "to", Json::str("100")),
        (1, "from", Json::Null),
        (1, "from", Json::str("101")),
        (1, "from", nan.clone()),
        (1, "to", int(99)),
        (1, "to", inf.clone()),
        (1, "to", Json::Bool(false)),
        (0, "base_tax", Json::str("0")),
        (1, "base_tax", int(-1)),
        (1, "base_tax", Json::Null),
        (1, "base_tax", nan.clone()),
        (1, "base_tax", inf.clone()),
        (1, "base_tax", Json::Bool(true)),
        (1, "marginal_rate", Json::str("10")),
        (2, "marginal_rate", int(-5)),
        (2, "marginal_rate", int(101)),
        (2, "marginal_rate", Json::Null),
        (2, "marginal_rate", nan.clone()),
        (2, "marginal_rate", inf.clone()),
        (2, "marginal_rate", Json::Bool(false)),
    ] {
        let mut scale = tax_scale();
        set(row_mut(&mut scale, index), field, value.clone());
        assert!(
            !check_scale(&scale).unwrap().is_empty(),
            "{index} {field} {value:?}"
        );
    }
}

#[test]
fn valid_scale_uses_independently_calculated_base_amounts() {
    // The middle bracket covers 100 dollars at 10%, producing 10 dollars tax.
    assert!(check_scale(&tax_scale()).unwrap().is_empty());
    let one = j(r#"[{"from": 0, "to": null, "base_tax": 0, "marginal_rate": 100}]"#);
    assert!(check_scale(&one).unwrap().is_empty());
}

#[test]
fn an_unreadable_record_is_reported_and_the_rest_still_checked() {
    let later = with(&first_aud(), "value", int(-1));
    let id = pyvalue::py_str(later.at("id"));
    let deep = [vec![b'['; 100_000], vec![b']'; 100_000]].concat();
    let huge = [b"{\"value\": ".to_vec(), vec![b'9'; 5000], b"}".to_vec()].concat();
    for content in [
        b"".to_vec(),
        b"\xef\xbb\xbf".to_vec(),
        b"\xff\xfe\x00garbage".to_vec(),
        b"{not json".to_vec(),
        b"[]".to_vec(),
        b"\"x\"".to_vec(),
        b"null".to_vec(),
        deep,
        huge,
    ] {
        let (code, out) = validate_folder(&[
            (&format!("{id}.json"), dumps(&later)),
            ("aaa-broken.json", content),
        ]);
        assert_eq!(code, 1);
        assert!(out.starts_with("aaa-broken: "), "{out}");
        assert!(out.contains(&format!("\n{id}: ")), "{out}");
        assert!(out.contains("2 record(s) with problems"), "{out}");
    }
}

#[test]
fn a_source_url_that_is_not_text_is_a_problem_not_a_crash() {
    let record = first_aud();
    let id = pyvalue::py_str(record.at("id"));
    for url in [
        Json::Null,
        j("[]"),
        j("{}"),
        Json::Bool(true),
        Json::Float(1.5),
    ] {
        let record = with(&record, "source_url", url);
        let (code, out) = validate_folder(&[(&format!("{id}.json"), dumps(&record))]);
        assert_eq!(code, 1);
        assert!(out.contains("missing or wrong type: source_url"), "{out}");
    }
}

#[test]
fn validation_reports_overflowing_json_number() {
    let record = with(
        &without(&first_aud(), "pattern"),
        "value",
        Json::str("OVERFLOW"),
    );
    let id = pyvalue::py_str(record.at("id"));
    let text = String::from_utf8(dumps(&record))
        .unwrap()
        .replace("\"OVERFLOW\"", "1e999");
    let (code, out) = validate_folder(&[(&format!("{id}.json"), text.into_bytes())]);
    assert_eq!(code, 1);
    assert!(out.contains("1 record(s) with problems"), "{out}");
}

// ------------------------------------------------------------------ test_pattern_reports.py

fn fabricated(changes: &[(&str, Json)]) -> Json {
    let mut record = Json::obj([
        ("id", Json::str("fabricated-date")),
        ("unit", Json::str("date")),
        ("value", Json::str("2026-07-01")),
        ("quote", Json::str("Effective date")),
        ("pattern", Json::str("Effective date: (.*)")),
        (
            "source_url",
            Json::str("https://www.ato.gov.au/fabricated-date"),
        ),
    ]);
    for (key, value) in changes {
        set(&mut record, key, value.clone());
    }
    record
}

#[test]
fn unreadable_source_value_is_a_report_finding() {
    for text in ["31 February 2026", "1 August", "1/8/2026"] {
        let item = fabricated(&[]);
        let pages = [(
            item.at("source_url").clone(),
            Ok(s(&format!("Effective date: {text}"))),
        )];
        let (report, findings) = build_report(&ctx(), &[item], &pages, "2026-09-26").unwrap();
        let report = st(&report);
        assert_eq!(findings, 1);
        assert!(
            report.contains("value pattern could not be read"),
            "{report}"
        );
        assert!(report.contains("1 finding(s)"));
    }
}

#[test]
fn invalid_pattern_is_a_problem_instead_of_an_exception() {
    for pattern in [
        Json::str("("),
        Json::str("Effective date"),
        Json::str("(Effective) (date)"),
        int(42),
        Json::str("Effective date: (?:1 August)?(missing)?"),
    ] {
        let problems = page(
            &fabricated(&[("pattern", pattern.clone())]),
            "Effective date: 1 August 2026",
        );
        assert!(!problems.is_empty(), "{pattern:?}");
    }
}

#[test]
fn falsy_supplied_patterns_are_problems() {
    for pattern in [
        Json::str(""),
        Json::Null,
        Json::Bool(false),
        int(0),
        j("[]"),
        j("{}"),
    ] {
        let problems = page(
            &fabricated(&[("pattern", pattern.clone())]),
            "Effective date: 1 August 2026",
        );
        assert!(!problems.is_empty(), "{pattern:?}");
    }
}

#[test]
fn absent_pattern_remains_valid() {
    let item = without(&fabricated(&[]), "pattern");
    assert!(page(&item, "Effective date: 1 August 2026").is_empty());
}

#[test]
fn malformed_decimal_is_a_report_finding() {
    let item = fabricated(&[("unit", Json::str("percent")), ("value", int(12))]);
    assert!(!page(&item, "Effective date: 1..2%").is_empty());
}

#[test]
fn tax_scale_pattern_is_reported_as_unsupported() {
    let item = fabricated(&[("unit", Json::str("tax_scale")), ("value", j("[]"))]);
    assert!(!page(&item, "Effective date: 1 August 2026").is_empty());
}

#[test]
fn failed_parse_does_not_hide_later_changed_values() {
    let bad = fabricated(&[]);
    let changed = fabricated(&[
        ("id", Json::str("fabricated-changed")),
        (
            "source_url",
            Json::str("https://www.ato.gov.au/fabricated-changed"),
        ),
    ]);
    let pages = [
        (
            bad.at("source_url").clone(),
            Ok(s("Effective date: 31 February 2026")),
        ),
        (
            changed.at("source_url").clone(),
            Ok(s("Effective date: 1 August 2026")),
        ),
    ];
    let (report, findings) = build_report(&ctx(), &[bad, changed], &pages, "2026-09-26").unwrap();
    assert_eq!(findings, 2);
    assert!(st(&report).contains("value changed: 2026-07-01 -> 1 August 2026"));
}

fn check_into_folder(item: Json, page: &str) -> (i32, PathBuf) {
    let folder = tmp("reports");
    let pages = [(item.at("source_url").clone(), Ok(s(page)))];
    let mut out = out();
    let code = write_check(
        &ctx(),
        &mut out,
        &folder.to_string_lossy(),
        &[item],
        &pages,
        "2026-09-26",
    )
    .unwrap();
    (code, folder)
}

#[test]
fn check_writes_report_and_returns_failure_when_source_value_is_unreadable() {
    let (code, folder) = check_into_folder(fabricated(&[]), "Effective date: 31 February 2026");
    assert_eq!(code, 1);
    let reports: Vec<_> = std::fs::read_dir(&folder)
        .unwrap()
        .filter_map(Result::ok)
        .filter(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            name.starts_with("au-tax-rates-check-") && name.ends_with(".md")
        })
        .collect();
    assert_eq!(reports.len(), 1);
    let text = std::fs::read_to_string(reports[0].path()).unwrap();
    assert!(text.contains("value pattern could not be read"));
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn empty_pattern_cannot_produce_a_successful_check() {
    let (code, folder) = check_into_folder(
        fabricated(&[("pattern", Json::str(""))]),
        "Effective date: 1 August 2026",
    );
    assert_eq!(code, 1);
    let _ = std::fs::remove_dir_all(&folder);
}

// ------------------------------------------------------------------ test_ato_tables.py

const TC2: [&str; 7] = [
    "DT_EFFECT",
    "DT_END",
    "TX_DESC",
    "AM_INC_MIN",
    "AM_INC_MAX",
    "AM_OFFSET",
    "PC_TAX_RATE",
];
const TC9: [&str; 6] = [
    "NM_CALCN_TYPE",
    "DT_EFFECT",
    "DT_END",
    "AM_MIN_INCOME",
    "AM_MAX_INCOME",
    "PC_TAX_RATE_A",
];
const OPEN: &str = "99999999999";
const SCALE_LABEL: &str = "Resident individual income tax rates";

fn table(columns: &[&str], rows: &[&[&str]]) -> Json {
    let columns = columns
        .iter()
        .map(|c| Json::obj([("name", Json::str(c))]))
        .collect();
    let rows = rows
        .iter()
        .map(|row| Json::Array(row.iter().map(|v| Json::str(v)).collect()))
        .collect();
    Json::obj([
        ("columns", Json::Array(columns)),
        ("rows", Json::Array(rows)),
    ])
}

fn tables(tc2: &[&[&str]], tc9: &[&[&str]]) -> Vec<(&'static str, Json)> {
    vec![
        ("TC2TAXRTE", table(&TC2, tc2)),
        ("TC9GENTAC", table(&TC9, tc9)),
    ]
}

fn ato_record(id: &str, label: &str, unit: &str, value: Json, period: &str) -> Json {
    Json::obj([
        ("id", Json::str(id)),
        ("label", Json::str(label)),
        ("unit", Json::str(unit)),
        ("value", value),
        ("period", j(period)),
    ])
}

fn scale() -> Json {
    j(
        r#"[{"from": 0, "to": 18200, "base_tax": 0, "marginal_rate": 0},
          {"from": 18201, "to": 45000, "base_tax": 0, "marginal_rate": 15},
          {"from": 45001, "to": null, "base_tax": 4020, "marginal_rate": 30}]"#,
    )
}

const SCALE_ROWS: [&[&str]; 4] = [
    &[
        "2020-07-01",
        "9999-12-31",
        "Resident Full Year",
        "-99999999999",
        "18200",
        "0",
        "0",
    ],
    &[
        "2024-07-01",
        "2026-06-30",
        "Resident Full Year",
        "18201",
        "45000",
        "0",
        "0.16",
    ],
    &[
        "2026-07-01",
        "9999-12-31",
        "Resident Full Year",
        "45001",
        OPEN,
        "4020",
        "0.3",
    ],
    &[
        "2026-07-01",
        "9999-12-31",
        "Resident Full Year",
        "18201",
        "45000",
        "0",
        "0.15",
    ],
];
const LEVY_ROWS: [&[&str]; 3] = [
    &[
        "2025-07-01",
        "9999-12-31",
        "Medicare Basic Levy",
        "35014",
        OPEN,
        "0",
        "0.02",
    ],
    &[
        "2025-07-01",
        "9999-12-31",
        "Medicare Basic Levy",
        "-99999999999",
        "28011",
        "0",
        "0",
    ],
    &[
        "2025-07-01",
        "9999-12-31",
        "Medicare Basic Levy",
        "28012",
        "35013",
        "0",
        "0.1",
    ],
];
const FBT: &[&str] = &[
    "2017-04-01",
    "9999-03-31",
    "FBT rate",
    "0",
    "0",
    "0",
    "0.47",
];

fn levy_records() -> Vec<Json> {
    vec![
        ato_record(
            "lower",
            "Medicare levy low-income lower threshold, single, not SAPTO",
            "AUD",
            int(28011),
            r#"{"income_year": "2025-26"}"#,
        ),
        ato_record(
            "upper",
            "Medicare levy low-income upper threshold, single, not SAPTO",
            "AUD",
            int(35013),
            r#"{"income_year": "2025-26"}"#,
        ),
        ato_record(
            "rate",
            "Medicare levy rate",
            "percent",
            int(2),
            r#"{"as_at": "2026-09-24"}"#,
        ),
    ]
}

/// `ato_table_report(records, tables)` as text: (lines, findings).
fn compare(records: &[Json], tables: &[(&str, Json)]) -> (Vec<String>, Vec<String>) {
    let (lines, count) = ato_table_report(records, tables).expect("no exception");
    let lines = texts(&lines);
    let findings = lines[lines.len() - 1 - count..lines.len() - 1].to_vec();
    (lines, findings)
}

#[test]
fn matching_figures_produce_no_finding() {
    let records = [
        ato_record(
            "scale",
            SCALE_LABEL,
            "tax_scale",
            scale(),
            r#"{"income_year": "2026-27"}"#,
        ),
        ato_record(
            "sg",
            "Super guarantee percentage (general)",
            "percent",
            int(12),
            r#"{"effective_from": "2026-07-01", "effective_to": "2027-06-30"}"#,
        ),
        ato_record(
            "div7a",
            "Division 7A benchmark interest rate",
            "percent",
            Json::Float(8.77),
            r#"{"income_year": "2026-27"}"#,
        ),
    ];
    let mut tc2 = SCALE_ROWS.to_vec();
    tc2.push(&[
        "2025-07-01",
        "9999-12-31",
        "Superannuation Guarantee Rate",
        "0",
        "0",
        "0",
        "0.12",
    ]);
    let tc9: [&[&str]; 2] = [
        &["DIV7A", "2026-07-01", "2027-06-30", "0", "0", "0.0877"],
        &["DIV7A", "2025-07-01", "2026-06-30", "0", "0", "0.0837"],
    ];
    let (lines, findings) = compare(&records, &tables(&tc2, &tc9));
    assert!(findings.is_empty());
    assert_eq!(
        lines[..3],
        [
            "scale: matches TC2TAXRTE",
            "sg: matches TC2TAXRTE",
            "div7a: matches TC9GENTAC"
        ]
    );
    assert!(
        lines
            .last()
            .unwrap()
            .starts_with("3 record(s) compared, 0 finding(s).")
    );
}

#[test]
fn the_medicare_figures_come_from_the_basic_levy_rows() {
    assert!(
        compare(&levy_records(), &tables(&LEVY_ROWS, &[]))
            .1
            .is_empty()
    );
}

#[test]
fn a_different_figure_is_a_finding_that_shows_both() {
    let records = [
        ato_record(
            "fbt",
            "Fringe benefits tax rate",
            "percent",
            int(48),
            r#"{"effective_from": "2026-04-01"}"#,
        ),
        ato_record(
            "scale",
            SCALE_LABEL,
            "tax_scale",
            scale(),
            r#"{"income_year": "2025-26"}"#,
        ),
    ];
    let mut tc2: Vec<&[&str]> = vec![FBT];
    tc2.extend(SCALE_ROWS);
    let (_, findings) = compare(&records, &tables(&tc2, &[]));
    assert_eq!(
        findings,
        [
            "fbt: TC2TAXRTE shows 47; the record has 48",
            "scale: TC2TAXRTE shows 16c for each $1 over $18,200; the record has \
             15c for each $1 over $18,200; $4,020 plus 30c for each $1 over $45,000"
        ]
    );
}

#[test]
fn a_missing_or_doubled_row_is_a_finding() {
    let records = [
        ato_record(
            "div7a",
            "Division 7A benchmark interest rate",
            "percent",
            int(9),
            r#"{"income_year": "2027-28"}"#,
        ),
        ato_record(
            "fbt",
            "Fringe benefits tax rate",
            "percent",
            int(47),
            r#"{"effective_from": "2026-04-01"}"#,
        ),
    ];
    let tc9: [&[&str]; 1] = [&["DIV7A", "2026-07-01", "2027-06-30", "0", "0", "0.0877"]];
    let (_, findings) = compare(&records, &tables(&[FBT, FBT], &tc9));
    assert_eq!(
        findings,
        [
            "div7a: cannot read TC9GENTAC {'NM_CALCN_TYPE': 'DIV7A'}: no row in force on 2027-07-01",
            "fbt: cannot read TC2TAXRTE {'TX_DESC': 'FBT rate'}: rows in force overlap from 0"
        ]
    );
}

#[test]
fn a_doubled_or_overlapping_medicare_row_is_a_finding() {
    // Doubling the highest bracket left every positional reader on a plausible
    // figure, and the comparison reported 3 matches and 0 findings.
    let overlap: &[&str] = &[
        "2025-07-01",
        "9999-12-31",
        "Medicare Basic Levy",
        "35000",
        "35013",
        "0",
        "0.1",
    ];
    for (extra, start) in [(LEVY_ROWS[0], 35014), (overlap, 35000)] {
        let mut tc2 = LEVY_ROWS.to_vec();
        tc2.push(extra);
        let (lines, findings) = compare(&levy_records(), &tables(&tc2, &[]));
        let expected: Vec<String> = ["lower", "upper", "rate"]
            .iter()
            .map(|id| format!("{id}: cannot read TC2TAXRTE {{'TX_DESC': 'Medicare Basic Levy'}}: rows in force overlap from {start}"))
            .collect();
        assert_eq!(findings, expected);
        assert!(
            lines
                .last()
                .unwrap()
                .starts_with("3 record(s) compared, 3 finding(s).")
        );
    }
}

#[test]
fn two_separate_rows_for_a_single_rate_are_a_finding() {
    let records = [ato_record(
        "fbt",
        "Fringe benefits tax rate",
        "percent",
        int(47),
        r#"{"effective_from": "2026-04-01"}"#,
    )];
    let second: &[&str] = &[
        "2017-04-01",
        "9999-03-31",
        "FBT rate",
        "1",
        "1",
        "0",
        "0.47",
    ];
    let (_, findings) = compare(&records, &tables(&[FBT, second], &[]));
    assert_eq!(
        findings,
        ["fbt: cannot read TC2TAXRTE {'TX_DESC': 'FBT rate'}: 2 rows in force, expected 1"]
    );
}

#[test]
fn records_the_tables_do_not_hold_are_listed_without_a_finding() {
    let records = [ato_record(
        "gst",
        "GST registration threshold",
        "AUD",
        int(75000),
        r#"{"as_at": "2026-09-24"}"#,
    )];
    let (lines, findings) = compare(&records, &tables(&[], &[]));
    assert!(findings.is_empty());
    assert_eq!(
        lines,
        ["0 record(s) compared, 0 finding(s). Not in the ATO tables: gst"]
    );
}

#[test]
fn every_label_the_comparison_reads_belongs_to_a_record() {
    let labels: Vec<String> = records()
        .iter()
        .map(|r| pyvalue::py_str(r.at("label")))
        .collect();
    for (label, ..) in ATO_TABLE_FIGURES {
        assert!(labels.iter().any(|l| l == label), "{label}");
    }
}

#[test]
fn the_command_reads_both_tables_and_exits_1_on_a_finding() {
    assert_eq!(ATO_HOST, "onlineservices.ato.gov.au");
    assert_eq!(crate::https::TIMEOUT, Duration::from_secs(60));
    let served = tables(
        &[&["2017-04-01", "9999-03-31", "FBT rate", "0", "0", "0", "0.5"]],
        &[],
    );
    let mut requested = Vec::new();
    let mut out = out();
    let fbt = ato_record(
        "fbt",
        "Fringe benefits tax rate",
        "percent",
        int(47),
        r#"{"effective_from": "2026-04-01"}"#,
    );
    let code = ato_tables_with(
        &mut out,
        |name, path| {
            requested.push(path.to_string());
            let table = &served.iter().find(|(n, _)| *n == name).unwrap().1;
            Ok((200, dumps(table)))
        },
        || Ok(vec![fbt]),
    )
    .unwrap();
    assert_eq!(code, 1);
    assert_eq!(
        requested,
        [
            "/cdn/static-data/codes-tables/TC2TAXRTE.json",
            "/cdn/static-data/codes-tables/TC9GENTAC.json"
        ]
    );
    assert!(printed(out).contains("fbt: TC2TAXRTE shows 50; the record has 47"));
}

#[test]
fn an_unreadable_table_ends_the_command_with_exit_1() {
    let mut out = out();
    let code = ato_tables_with(
        &mut out,
        |_, _| Err("network unreachable".into()),
        || panic!("records read"),
    )
    .unwrap();
    assert_eq!(code, 1);
    assert_eq!(
        printed(out),
        format!("cannot read the ATO tables: network unreachable{}", nl())
    );
}

#[test]
fn redirects_and_http_errors_end_the_command_without_following_them() {
    for status in [301, 302, 404, 500] {
        let mut requested = Vec::new();
        let mut out = out();
        let code = ato_tables_with(
            &mut out,
            |_, path| {
                requested.push(path.to_string());
                Ok((status, Vec::new()))
            },
            || panic!("records read"),
        )
        .unwrap();
        assert_eq!(code, 1);
        assert_eq!(
            printed(out),
            format!(
                "cannot read the ATO tables: TC2TAXRTE: HTTP {status}{}",
                nl()
            )
        );
        assert_eq!(requested, ["/cdn/static-data/codes-tables/TC2TAXRTE.json"]);
    }
}

#[test]
fn failed_requests_and_invalid_json_close_the_connection() {
    let responses: [TableResponse; 2] = [
        Err("invalid response".into()),
        Ok((200, b"invalid JSON".to_vec())),
    ];
    for response in responses {
        let mut out = out();
        let code =
            ato_tables_with(&mut out, |_, _| response.clone(), || panic!("records read")).unwrap();
        assert_eq!(code, 1);
        assert!(printed(out).starts_with("cannot read the ATO tables: "));
    }
}

// ------------------------------------------------------------------ regressions

#[test]
fn a_url_path_keeps_supplementary_characters_and_lone_surrogates_apart() {
    // CPython 3.15's urlparse(...).path for each tail.
    let path = |tail: &[u32]| {
        url_path(&[s("https://example.test/a"), tail.to_vec()].concat()).expect("a path")
    };
    let want = |tail: &[u32]| [s("/a"), tail.to_vec()].concat();
    assert_eq!(path(&[0x10_0000]), want(&[0x10_0000]));
    assert_eq!(path(&[0x10_07FF, 0xD800]), want(&[0x10_07FF, 0xD800]));
    assert_eq!(path(&[0xD800, 0x4_0000]), want(&[0xD800, 0x4_0000]));
    assert_eq!(path(&[0xD800, 0x3B, 0x78]), want(&[0xD800]));
}

#[test]
fn the_browser_timeout_covers_a_pipe_a_descendant_holds_open() {
    // The command exits at once, leaving a 6-second descendant on its pipes.
    let command: Vec<Json> = if cfg!(windows) {
        ["cmd", "/c", "start", "/b", "ping", "-n", "7", "127.0.0.1"]
            .map(Json::str)
            .to_vec()
    } else {
        ["sh", "-c", "sleep 6 & exit 0"].map(Json::str).to_vec()
    };
    let started = Instant::now();
    let error = run_with_limit(&command, Duration::from_secs(1)).expect_err("a timeout");
    assert_eq!(error.class, "subprocess.TimeoutExpired");
    assert!(st(&error.text).ends_with("' timed out after 1 seconds"));
    assert!(
        started.elapsed() < Duration::from_secs(4),
        "{:?}",
        started.elapsed()
    );
}

#[test]
fn a_stdout_that_cannot_be_written_ends_with_status_120() {
    struct Full;
    impl Write for Full {
        fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
            Err(std::io::Error::from_raw_os_error(28))
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let mut out = Out::new(Full);
    out.print_str("one")
        .expect("print keeps going, as a buffered print does");
    out.print_str("two")
        .expect("print keeps going, as a buffered print does");
    assert_eq!(out.finish(), Some(120));
    assert_eq!(Out::new(Vec::new()).finish(), None);
}

#[test]
fn the_browser_is_given_the_url_where_test_dataset_py_looked_for_it() {
    // Python's fake subprocess.run picked its reply by args[3].
    let url = Json::str("https://www.ato.gov.au/rates");
    if std::env::var_os("RATES_BROWSER").is_none() {
        assert_eq!(browser_args(&browser_command(), &url)[3], url);
    }
}

#[test]
fn check_out_names_the_report_folder() {
    let args = ["check", "--out", "reports"].map(String::from);
    let Ok(namespace) = build_parser(&ctx()).parse(&args) else {
        panic!("check --out parses");
    };
    assert!(matches!(namespace.get("command"), Some(Value::Str(s)) if s == "check"));
    assert!(matches!(namespace.get("out"), Some(Value::Str(s)) if s == "reports"));
}

// --------------------------------------------------------- the command line

/// The package with its data folder holding just these records.
fn package(records: &[Json]) -> Ctx {
    let folder = tmp("data");
    for (i, record) in records.iter().enumerate() {
        std::fs::write(folder.join(format!("record-{i}.json")), dumps(record))
            .expect("write record");
    }
    let real = ctx();
    Ctx {
        data: PyPath::new(&folder.to_string_lossy()),
        root: real.root,
        snapshots: real.snapshots,
    }
}

/// `main(args)` with the browser and the ATO's server replaced: the exit
/// status and stdout.
fn run_with(
    ctx: &Ctx,
    args: &[&str],
    fetch: &mut dyn FnMut(&Json) -> R<S>,
    get: &mut dyn FnMut(&str, &str) -> TableResponse,
) -> (i32, String) {
    let argv: Vec<OsString> = args.iter().map(OsString::from).collect();
    let mut stdout = Vec::new();
    let mut get_with_host = |_host: &str, name: &str, path: &str| get(name, path);
    let world = World {
        fetch,
        pause: false,
        table_host: ATO_HOST,
        get: &mut get_with_host,
    };
    let code = run(ctx, &argv, world, &mut stdout);
    (code, String::from_utf8(stdout).expect("UTF-8 output"))
}

#[test]
fn main_check_fetches_each_source_and_writes_its_report() {
    let item = fabricated(&[]);
    let url = item.at("source_url").clone();
    let ctx = package(&[item]);
    let folder = tmp("reports");
    let mut fetched = Vec::new();
    let (code, printed) = run_with(
        &ctx,
        &["check", "--out", &folder.to_string_lossy()],
        &mut |u| {
            fetched.push(u.clone());
            Ok(s("Effective date: 31 February 2026"))
        },
        &mut |_, _| panic!("a table read"),
    );
    assert_eq!(code, 1);
    assert_eq!(fetched, std::slice::from_ref(&url));
    let reports: Vec<PathBuf> = std::fs::read_dir(&folder)
        .expect("the report folder")
        .map(|e| e.expect("an entry").path())
        .collect();
    let [report] = &reports[..] else {
        panic!("{reports:?}")
    };
    let name = report.file_name().unwrap().to_string_lossy().into_owned();
    assert_eq!(name, format!("au-tax-rates-check-{}.md", local_today()));
    assert_eq!(
        printed,
        format!("1 finding(s); report at {}{}", report.display(), nl())
    );
    // The file holds the report `check` built for the same records and page.
    let records = load_records(&ctx).expect("the records load");
    let pages = vec![(url, Ok(s("Effective date: 31 February 2026")))];
    let (want, findings) = build_report(&ctx, &records, &pages, &local_today()).unwrap();
    assert_eq!(findings, 1);
    let text = std::fs::read_to_string(report).expect("the report");
    assert_eq!(text, st(&want).replace('\n', nl()));
}

#[test]
fn main_ato_tables_reads_both_tables_and_keeps_escaped_pairs_apart_from_raw_surrogates() {
    // Rates review 5, finding 1: the raw U+D800 in "note" once took U+40000
    // as its stand-in, so the escaped U+40000 in DT_EFFECT came back as
    // U+D800 and the row counted as in force. CPython 3.15 at 24fcf24 prints
    // these lines and exits 1.
    let tc2 = b"{\"note\":\"\xed\xa0\x80\",\"columns\":[{\"name\":\"DT_EFFECT\"},{\"name\":\"DT_END\"},\
{\"name\":\"TX_DESC\"},{\"name\":\"AM_INC_MIN\"},{\"name\":\"AM_INC_MAX\"},{\"name\":\"AM_OFFSET\"},\
{\"name\":\"PC_TAX_RATE\"}],\"rows\":[[\"\\ud8c0\\udc00\",\"\\ud900\\udc00\",\"FBT rate\",\"0\",\"0\",\"0\",\"0.47\"]]}";
    let tc9 = dumps(&table(&TC9, &[]));
    let fbt = ato_record(
        "fbt",
        "Fringe benefits tax rate",
        "percent",
        int(47),
        "{\"income_year\": \"\u{FF12}\u{FF10}\u{FF12}\u{FF16}-\u{FF12}\u{FF17}\"}",
    );
    let mut requested = Vec::new();
    let (code, printed) = run_with(
        &package(&[fbt]),
        &["ato-tables"],
        &mut |_| panic!("a page fetched"),
        &mut |name, path| {
            requested.push(format!("{name} {path}"));
            Ok((
                200,
                if name == "TC2TAXRTE" {
                    tc2.to_vec()
                } else {
                    tc9.clone()
                },
            ))
        },
    );
    assert_eq!(code, 1);
    assert_eq!(
        requested,
        [
            "TC2TAXRTE /cdn/static-data/codes-tables/TC2TAXRTE.json",
            "TC9GENTAC /cdn/static-data/codes-tables/TC9GENTAC.json"
        ]
    );
    let want = "fbt: cannot read TC2TAXRTE {'TX_DESC': 'FBT rate'}: no row in force on \u{FF12}\u{FF10}\u{FF12}\u{FF16}-07-01\n\
1 record(s) compared, 1 finding(s). Not in the ATO tables: none\n";
    assert_eq!(printed, want.replace('\n', nl()));
}

#[test]
fn main_help_is_written_to_its_stdout() {
    let (code, printed) = run_with(
        &ctx(),
        &["--help"],
        &mut |_| panic!("a page fetched"),
        &mut |_, _| panic!("a table read"),
    );
    assert_eq!(code, 0);
    assert!(printed.starts_with("usage: rates"), "{printed}");
    assert!(
        printed.contains("AGPL-3.0-or-later with additional terms (see NOTICE)."),
        "{printed}"
    );
}

#[test]
fn a_missing_data_folder_is_refused_only_once_the_command_line_is_read() {
    // Rates review 6, finding 3: the refusal once came before argparse, so
    // `--help` and a usage error ended with it too.
    let real = ctx();
    let gone = Ctx {
        data: PyPath::new(&tmp("gone").join("data").to_string_lossy()),
        root: real.root,
        snapshots: real.snapshots,
    };
    let run = |args: &[&str]| {
        run_with(
            &gone,
            args,
            &mut |_| panic!("a page fetched"),
            &mut |_, _| panic!("a table read"),
        )
    };
    let (code, printed) = run(&["--help"]);
    assert_eq!(code, 0);
    assert!(printed.starts_with("usage: rates"), "{printed}");
    assert_eq!(run(&["no-such-command"]), (2, String::new()));
    for command in ["validate", "snapshot", "check", "ato-tables"] {
        assert_eq!(run(&[command]), (2, String::new()), "{command}");
    }
}

#[test]
fn an_invalid_browser_reply_fails_only_its_own_page_through_fetch_text() {
    // Python's fake subprocess.run answered by URL; here a script does.
    let good = browser_reply(0, "200", true, &"x".repeat(250));
    let folder = tmp("browser");
    let browser: Vec<String> = if cfg!(windows) {
        let script = folder.join("browser.cmd");
        let body = format!(
            "@echo off\r\nif \"%2\"==\"https://www.ato.gov.au/bad\" (echo null) else (echo {good})\r\n"
        );
        std::fs::write(&script, body).expect("write the browser");
        vec![script.to_string_lossy().into_owned()]
    } else {
        let script = folder.join("browser.sh");
        let body = format!("case \"$2\" in *bad) echo null ;; *) echo '{good}' ;; esac\n");
        std::fs::write(&script, body).expect("write the browser");
        vec!["sh".into(), script.to_string_lossy().into_owned()]
    };
    let urls = [
        Json::str("https://www.ato.gov.au/bad"),
        Json::str("https://www.ato.gov.au/ok"),
    ];
    let pages = fetch_all_with(&urls, |url| fetch_text_with(&browser, url), false).unwrap();
    let error = pages[0].1.as_ref().unwrap_err();
    assert_eq!(error.class, "RuntimeError");
    assert_eq!(st(&error.text), "the browser's reply is not a page");
    assert_eq!(st(pages[1].1.as_ref().unwrap()), "x".repeat(250));
}

#[test]
fn an_amount_in_millions_is_held_to_the_record_with_its_unit() {
    let records = records();
    let large = by_id(
        &records,
        "division-296-large-super-balance-threshold-2026-27",
    );
    let snapshot = snapshot(&large);
    let check = |record: &Json| texts(&page_problems(record, &snapshot).expect("no exception"));
    assert_eq!(check(&large), Vec::<String>::new());
    assert_eq!(
        check(&with(&large, "value", int(3_500_000))),
        ["value changed: 3500000 -> $3 million"]
    );
    assert_eq!(
        check(&with(&large, "value", int(3))),
        ["value changed: 3 -> $3 million"]
    );
    let very_large = by_id(
        &records,
        "division-296-very-large-super-balance-threshold-2026-27",
    );
    assert_eq!(
        check(&with(&very_large, "value", int(3_000_000))),
        ["value changed: 3000000 -> $10 million"]
    );
    let page = replace(
        &snapshot,
        "the VLSBT is $10 million",
        "the VLSBT is $12 million",
    );
    assert_eq!(
        texts(&page_problems(&very_large, &page).expect("no exception")),
        [
            "quote not found on page",
            "value changed: 10000000 -> $12 million"
        ]
    );
}

#[test]
fn every_cited_provision_has_the_shape_the_corpus_keys() {
    let records = records();
    let record = &records[0];
    let cited = |entries: &str| with(record, "legislation", j(entries));
    assert_eq!(
        validate(&cited(
            r#"[{"title_id": "C2004A05138", "provision": "291-20", "application": "Sch 1"}]"#
        )),
        Vec::<String>::new()
    );
    for (entries, problem) in [
        ("[]", "legislation must be a non-empty list"),
        (r#""s 5""#, "legislation must be a non-empty list"),
        (r#"["s 5"]"#, "legislation entries must be objects"),
        (
            r#"[{"title_id": "ITAA 1997", "provision": "5"}]"#,
            "title_id is not like C2004A05138",
        ),
        (
            r#"[{"provision": "5"}]"#,
            "title_id is not like C2004A05138",
        ),
        (
            r#"[{"title_id": "C2004A05138", "provision": " "}]"#,
            "a legislation entry needs title_id and provision, and may add application",
        ),
        (
            r#"[{"title_id": "C2004A05138", "provision": "5", "section": "5"}]"#,
            "a legislation entry needs title_id and provision, and may add application",
        ),
        (
            r#"[{"title_id": "C2004A05138", "provision": "5", "application": ""}]"#,
            "application must be non-empty text",
        ),
    ] {
        assert!(
            validate(&cited(entries)).contains(&problem.to_string()),
            "{entries}"
        );
    }
}

#[test]
fn main_runs_the_snapshot_and_validate_commands() {
    let item = fabricated(&[]);
    let url = item.at("source_url").clone();
    let mut ctx = package(&[item]);
    ctx.snapshots = PyPath::new(&tmp("main-snapshots").to_string_lossy());
    let mut fetched = Vec::new();
    let (code, printed) = run_with(
        &ctx,
        &["snapshot"],
        &mut |u| {
            fetched.push(u.clone());
            Ok(pts("a page"))
        },
        &mut |_, _| panic!("snapshot reads no table"),
    );
    assert_eq!((code, fetched), (0, vec![url]));
    assert!(
        printed.starts_with("saved ") && printed.trim_end().ends_with(".txt"),
        "{printed}"
    );
    let (code, printed) = run_with(
        &Ctx::new(),
        &["validate"],
        &mut |_| panic!("validate opens no page"),
        &mut |_, _| panic!("validate reads no table"),
    );
    assert_eq!(
        (code, printed),
        (0, format!("0 record(s) with problems{}", nl()))
    );
}

#[test]
fn a_record_ending_on_the_last_day_has_no_following_day() {
    let record = j(
        r#"{"label": "x", "period": {"effective_from": "2026-01-01", "effective_to": "9999-12-31"}}"#,
    );
    let e = expiring(&[record], &date("2026-01-01")).unwrap_err();
    assert_eq!(
        (e.class, pyvalue::points_lossy(&e.text)),
        ("OverflowError", "date value out of range".to_string())
    );
}

#[test]
fn printing_a_lone_surrogate_is_a_unicode_encode_error() {
    let e = Out::new(Vec::new()).print(&[0xD800]).unwrap_err();
    assert_eq!(
        (e.class, pyvalue::points_lossy(&e.text)),
        (
            "UnicodeEncodeError",
            "'utf-8' codec can't encode character '\\ud800' in position 0: surrogates not allowed"
                .to_string()
        )
    );
}

#[cfg(target_os = "linux")]
#[test]
fn a_write_to_a_full_device_fails_after_the_file_opens() {
    let e = write_text(Some(Path::new("/dev/full")), &pts("full.txt"), &pts("x")).unwrap_err();
    assert_eq!(
        (e.class, pyvalue::points_lossy(&e.text)),
        ("OSError", "[Errno 28] No space left on device".to_string())
    );
}

#[test]
fn a_snapshot_outside_the_package_root_reports_the_relative_path_error() {
    let mut ctx = Ctx::new();
    ctx.root = PyPath::new(&tmp("elsewhere").to_string_lossy());
    let snap = snapshot_path(&ctx, &pts("https://www.ato.gov.au/page")).unwrap();
    let message = pyvalue::points_lossy(&snap.relative.unwrap_err());
    assert!(message.contains("page.txt"), "{message}");
    assert!(
        message.ends_with(&format!(
            " is not in the subpath of {}",
            crate::py::repr_str(&ctx.root.display())
        )),
        "{message}"
    );
}

/// A name with a lone surrogate splits on `\` only where `\` is a separator.
#[cfg(windows)]
#[test]
fn a_surrogate_name_drops_empty_and_dot_parts_on_windows() {
    let mut url = pts("https://www.ato.gov.au/");
    url.push(0xD800);
    url.extend(pts(r"\\.\x"));
    let snap = snapshot_path(&Ctx::new(), &url).unwrap();
    assert_eq!(pyvalue::points_lossy(&snap.name), "x.txt");
    // The empty and `.` parts leave the joined path, not only the name.
    let mut tail = vec![0xD800];
    tail.extend(pts(r"\x.txt"));
    assert!(snap.display.ends_with(&tail), "{:?}", snap.display);
    assert!(snap.relative.unwrap().ends_with(&tail));
}

#[test]
fn fixed_matchers_cover_edge_cases() {
    for (sample, expected) in [
        ("2026-27", true),
        ("\u{0662}\u{0660}\u{0662}\u{0666}-\u{0662}\u{0667}", true),
        ("2026-27\n", false),
        ("2026-2", false),
        ("2026/27", false),
        ("", false),
        ("abcd-ef", false),
    ] {
        assert_eq!(is_income_year(&pts(sample)), expected, "{sample:?}");
    }
    for (sample, expected) in [
        ("QC16145", true),
        ("QC 16145", true),
        ("QC\u{00A0}\u{0661}\u{0662}", true),
        ("QC  16145", false),
        ("QC", false),
        ("QC ", false),
        ("qc 123", false),
        ("", false),
        ("QC\r\n123", false),
    ] {
        assert_eq!(is_qc_line(&pts(sample)), expected, "{sample:?}");
    }
    for (sample, expected) in [
        ("car-limit.json", true),
        ("CAR.JSON", cfg!(windows)),
        (".json", true),
        ("a.js", false),
        ("", false),
        ("dir/file.json", cfg!(windows)),
        (r"dir\file.json", !cfg!(windows)),
        ("a\r\n.json", true),
    ] {
        assert_eq!(is_json_name(&pts(sample)), expected, "{sample:?}");
    }
}

#[test]
fn regex_compile_and_search_edge_cases() {
    for bad in ["[unclosed", "(abc", "*invalid"] {
        let err = compile(&Json::str(bad))
            .err()
            .expect("malformed pattern fails");
        assert_eq!(err.class, "re.PatternError", "{bad}");
    }
    let surrogate = Json::Str(PyStr::from_code_points(vec![0xD800]));
    let err = compile(&surrogate).err().expect("lone surrogate fails");
    assert_eq!(err.class, "re.PatternError");

    let large = pts(&format!(
        "{}car limit is $69,674{}",
        "x".repeat(4096),
        "y".repeat(4096)
    ));
    let pat = compile(&Json::str(r"car limit is (\$[\d,]+)")).unwrap();
    let m = pat.search(&large).expect("large input matches");
    let (start, end) = m.span(1).expect("group 1");
    assert_eq!(pyvalue::points_lossy(&large[start..end]), "$69,674");

    // Non-pattern exceptions from pattern_problem (e.g. KeyError on unknown unit) propagate.
    let unknown_unit = Json::obj([
        ("unit", Json::str("unknown")),
        ("pattern", Json::str("(10)")),
        ("value", Json::str("10")),
    ]);
    let err = page_problems(&unknown_unit, &pts("10")).unwrap_err();
    assert_eq!(err.class, "KeyError");
    assert!(py::is_alpha(u32::from('A')));
    assert!(!py::is_alpha(0xD800));
}

#[test]
fn unsupported_sre_constructs_report_findings_and_multibyte_spans_align() {
    for unsupported in [r"(?<=is )(\$[\d,]+)", r"(\d+)\1", r"(?(1)a|b)"] {
        let record = Json::obj([
            ("unit", Json::str("AUD")),
            ("pattern", Json::str(unsupported)),
            ("value", Json::str("10")),
        ]);
        let problems = page_problems(&record, &pts("is $10")).expect("finding, not fatal error");
        assert_eq!(problems.len(), 1, "{unsupported}");
        let msg = pyvalue::points_lossy(&problems[0]);
        assert!(
            msg.starts_with("value pattern could not be read: "),
            "{msg}"
        );
    }

    // Multibyte UTF-8 (2-, 3- and 4-byte scalars) before capture group maps to exact code points.
    let subject = pts("2026\u{2013}27 \u{1F600} caf\u{00E9}: $69,674!");
    let pat = compile(&Json::str(r"caf\u{00E9}: (\$[\d,]+)")).unwrap();
    let m = pat.search(&subject).expect("multibyte subject matches");
    let (start, end) = m.span(1).expect("group 1");
    assert_eq!(pyvalue::points_lossy(&subject[start..end]), "$69,674");
}

fn check_scalar_quote(unit: &str, value: Json, quote: &str, pattern: Option<&str>) -> bool {
    let mut fields = vec![
        ("id", Json::str("test-scalar")),
        ("label", Json::str("Test scalar")),
        ("unit", Json::str(unit)),
        ("value", value),
        ("period", Json::obj([("income_year", Json::str("2026-27"))])),
        ("source_url", Json::str("https://www.ato.gov.au/test")),
        ("retrieved_at", Json::str("2026-10-01T00:00:00+00:00")),
        ("quote", Json::str(quote)),
    ];
    if let Some(pat) = pattern {
        fields.push(("pattern", Json::str(pat)));
    }
    let rec = Json::Object(
        fields
            .into_iter()
            .map(|(k, v)| (PyStr::Text(k.to_string()), v))
            .collect(),
    );
    validate_record(&rec, None)
        .expect("validate_record")
        .is_empty()
}

#[test]
fn scalar_quote_factor_controls() {
    let i = |n: i64| Json::Int(BigInt::from(n));
    assert!(!check_scalar_quote("factor", i(10), "100", None));
    assert!(!check_scalar_quote("factor", i(10), "10,000 10.0.1", None));
    let bad = "10 % 10 million 10 cents per kilometre ABC10";
    assert!(!check_scalar_quote("factor", i(10), bad, None));
    assert!(!check_scalar_quote(
        "factor",
        Json::Float(1.5),
        "-1.5",
        None
    ));
    assert!(!check_scalar_quote(
        "factor",
        Json::Float(1.8868),
        "11.8868",
        None
    ));
    let ok = "Ending 31 March 2027 47% 1.8868";
    assert!(check_scalar_quote("factor", Json::Float(1.8868), ok, None));
    assert!(!check_scalar_quote("factor", i(47), "$47 47%", None));
}

#[test]
fn scalar_quote_percent_controls() {
    let i = |n: i64| Json::Int(BigInt::from(n));
    assert!(!check_scalar_quote(
        "percent",
        i(10),
        "100% .10% -10% A10%",
        None
    ));
    assert!(check_scalar_quote("percent", i(10), "10.00%", None));
    assert!(!check_scalar_quote("percent", i(10), "10.01%", None));
    assert!(check_scalar_quote(
        "percent",
        Json::Float(8.77),
        "rate is 8.7700%",
        None
    ));
    assert!(check_scalar_quote(
        "percent",
        i(15),
        "15c for each $1 over $69,528",
        None
    ));
    let bads = [
        "17c for each $1",
        "15c for each $10",
        "15c for each $100",
        "15c for each $1,000",
        "15c for each $1.50",
        "15c for each $1 million",
        "15c for each $1m",
    ];
    for bad in bads {
        assert!(!check_scalar_quote("percent", i(15), bad, None), "{bad}");
    }
}

#[test]
fn scalar_quote_aud_controls() {
    let i = |n: i64| Json::Int(BigInt::from(n));
    assert!(!check_scalar_quote("AUD", i(10_000), "$100,000", None));
    assert!(check_scalar_quote(
        "AUD",
        i(20_000),
        "threshold is $20,000.",
        None
    ));
    assert!(check_scalar_quote(
        "AUD",
        i(20_000),
        "The threshold is $20,000, and applies from July.",
        None
    ));
    assert!(check_scalar_quote(
        "AUD",
        i(1_000),
        "The threshold is $1,000, monthly.",
        None
    ));
    assert!(check_scalar_quote(
        "AUD",
        i(20_000),
        "threshold is $20000",
        None
    ));
}

#[test]
fn scalar_quote_aud_suffix_and_grouping_controls() {
    let i = |n: i64| Json::Int(BigInt::from(n));
    for word in ["monthly.", "maximum", "minimum", "must"] {
        let q = format!("The threshold is $20,000 {word}");
        assert!(check_scalar_quote("AUD", i(20_000), &q, None), "{word}");
    }
    assert!(!check_scalar_quote(
        "AUD",
        i(20_000),
        "1$20,000 $20,000x -$20,000",
        None
    ));
    assert!(!check_scalar_quote("AUD", i(1_000), "$10,00", None));
    assert!(!check_scalar_quote("AUD", i(123_456), "$1,23,456", None));
    assert!(!check_scalar_quote("AUD", i(1), "$1,,000 $1,.50", None));
    assert!(!check_scalar_quote("AUD", i(20_000), "$20,000,,500", None));
    assert!(check_scalar_quote(
        "AUD",
        i(50_000_000),
        "2021\u{2013}22 and future years $50m 25.0% 30.0%",
        None
    ));
    assert!(!check_scalar_quote("AUD", i(50_000_000), "$50meters", None));
    assert!(check_scalar_quote(
        "AUD",
        i(2_000_000),
        "$2 million, you can access",
        None
    ));
}

#[test]
fn scalar_quote_aud_millions_header() {
    let i = |n: i64| Json::Int(BigInt::from(n));
    assert!(check_scalar_quote(
        "AUD",
        i(2_100_000),
        "Table 26: General transfer balance cap Year General transfer balance cap ($m) 2026\u{2013}27 2.1",
        None
    ));
    assert!(!check_scalar_quote(
        "AUD",
        i(2_100_000),
        "General transfer balance cap 2026\u{2013}27 2.1 million elsewhere",
        None
    ));
    assert!(!check_scalar_quote(
        "AUD",
        i(2_026_000_000),
        "Cap ($m) 2026\u{2013}27 25% 2.1",
        None
    ));
    assert!(!check_scalar_quote(
        "AUD",
        i(25_000_000),
        "Cap ($m) 2026\u{2013}27 2.1 Adjustment 25 %",
        None
    ));
    assert!(!check_scalar_quote(
        "AUD",
        i(2_026_000_000),
        "Cap ($m) 2026 2.1",
        None
    ));
    assert!(!check_scalar_quote(
        "AUD",
        i(2_100_000),
        "Cap ($m) reference A2.1",
        None
    ));
}

#[test]
fn scalar_quote_cents_per_km_controls() {
    let i = |n: i64| Json::Int(BigInt::from(n));
    assert!(check_scalar_quote(
        "cents_per_km",
        i(91),
        "2026-27: use 91 cents per kilometre",
        None
    ));
    assert!(check_scalar_quote(
        "cents_per_km",
        i(91),
        "rate is 91 cents/km",
        None
    ));
    let bad = "191 cents/km .91 cents/km 91 cents/kmh";
    assert!(!check_scalar_quote("cents_per_km", i(91), bad, None));
}

#[test]
fn scalar_quote_date_controls() {
    let d = Json::str("2026-07-01");
    assert!(!check_scalar_quote(
        "date",
        d.clone(),
        "Effective 11 July 2026",
        None
    ));
    assert!(check_scalar_quote(
        "date",
        d.clone(),
        "apply from 1 July 2026",
        None
    ));
    assert!(check_scalar_quote(
        "date",
        d.clone(),
        "apply from 2026-07-01 onwards",
        None
    ));
    let bads = [
        "2026-07-02",
        "2026-07-011",
        "12026-07-01",
        "ID2026-07-01",
        "2026-07-01A",
        "A1 July 2026",
        "1 July 20260",
    ];
    for bad in bads {
        assert!(!check_scalar_quote("date", d.clone(), bad, None), "{bad}");
    }
}

#[test]
fn scalar_quote_pattern_scoping() {
    let i = |n: i64| Json::Int(BigInt::from(n));
    let div296 =
        "For the 2026\u{2013}27 income year, the LSBT is $3 million and the VLSBT is $10 million.";
    let lsbt = Some(r"the LSBT is (\$\d+ million)");
    assert!(check_scalar_quote("AUD", i(3_000_000), div296, lsbt));
    assert!(!check_scalar_quote("AUD", i(10_000_000), div296, lsbt));
    let dpat = Some(r"apply from (\d{1,2} \w+ \d{4})");
    assert!(check_scalar_quote(
        "date",
        Json::str("2026-07-01"),
        "apply from 1 July 2026",
        dpat
    ));
    assert!(!check_scalar_quote(
        "date",
        Json::str("2026-07-02"),
        "apply from 1 July 2026",
        dpat
    ));
    let bare = Some(r"\$(10)");
    assert!(check_scalar_quote(
        "AUD",
        i(10),
        "The threshold is $10",
        bare
    ));
    for bad in ["The threshold is -$10", "ID$10"] {
        assert!(!check_scalar_quote("AUD", i(10), bad, bare), "{bad}");
    }
}

#[test]
fn scalar_quote_pattern_fail_closed_boundaries() {
    let ten = Json::Int(BigInt::from(10));
    let pat = Some(r"(\$10)");
    for bad in [
        "The threshold is $100",
        "The threshold is $10.50",
        "The threshold is 1$10",
        "The threshold is -$10",
        "The threshold is $10x",
        "The threshold is $10 million",
        "The threshold is $10m",
    ] {
        assert!(!check_scalar_quote("AUD", ten.clone(), bad, pat), "{bad}");
    }
    for bad in ["10 %", "10 million"] {
        assert!(!check_scalar_quote(
            "factor",
            ten.clone(),
            bad,
            Some("(10)")
        ));
    }
    let iso = Some(r"(\d{4}-\d{2}-\d{2})");
    for bad in ["ID2026-07-01", "2026-07-01A"] {
        assert!(!check_scalar_quote(
            "date",
            Json::str("2026-07-01"),
            bad,
            iso
        ));
    }
    assert!(!check_scalar_quote(
        "AUD",
        ten.clone(),
        "Note: foo ($10)",
        Some(r"Note: (\w+)")
    ));
    assert!(!check_scalar_quote(
        "AUD",
        ten,
        "Note: $10",
        Some(r"Note:(?: (foo))?")
    ));
}
