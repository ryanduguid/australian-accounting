// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use super::*;

#[test]
fn dated_compilations_charge_used_bytes_and_bound_all_indexes() {
    let tree = Tree(scratch("historical-bounds"));
    let prior = tree.0.join("compilations/2098-06-30");
    write_window(&tree.0, "Later receipt", "2098-09-01", None);
    write_window(&prior, "Earlier receipt", "2097-01-01", Some("2098-09-01"));
    let rel = "markdown/C9999A10001/sections.jsonl";
    let current = fs::read_to_string(tree.0.join(rel)).expect("current");
    let history = fs::read_to_string(prior.join(rel)).expect("prior");
    // Non-JSON lines before the first row are scanned too. The unused tail of
    // the current file should not consume the allowance for a historical query.
    let prefix = format!("ignored\n{current}\n");
    fs::write(
        tree.0.join(rel),
        format!("{prefix}{}", " ".repeat(history.len() - 1)),
    )
    .expect("unused tail");
    let mut context = edge_context(tree.0.clone());
    let run = |ctx: &Context| dated_search(ctx, "receipt", "2098-08-01");
    let limit = prefix.len() + history.len();
    context.limits.insert("MAX_CORPUS_BYTES".into(), limit);
    assert_eq!(
        run(&context).expect("within budget")["matches"][0]["text"],
        "Earlier receipt"
    );
    context.limits.insert("MAX_CORPUS_BYTES".into(), limit - 1);
    assert!(run(&context).expect_err("over budget").contains("MB"));
    context.limits.insert("MAX_CORPUS_BYTES".into(), limit);
    context.limits.insert("MAX_INDEX_FILES".into(), 1);
    assert!(
        run(&context)
            .expect_err("too many versions")
            .contains("title indexes")
    );
}

#[test]
fn dated_search_skips_historical_tails_but_charges_malformed_prefixes() {
    let tree = Tree(scratch("historical-prefix"));
    let prior = tree.0.join("compilations/2098-06-30");
    write_window(&tree.0, "Later receipt", "2098-09-01", None);
    write_window(&prior, "Earlier receipt", "2097-01-01", Some("2098-09-01"));
    let rel = "markdown/C9999A10001/sections.jsonl";
    let path = prior.join(rel);
    let history = format!("{}\n", fs::read_to_string(&path).unwrap());
    let limit = fs::read(tree.0.join(rel)).unwrap().len() + history.len();
    let mut context = edge_context(tree.0.clone());
    context.limits.insert("MAX_CORPUS_BYTES".into(), limit);
    let run = || dated_search(&context, "receipt", "2098-10-01");

    fs::write(&path, format!("{history}{}", " ".repeat(limit))).unwrap();
    assert_eq!(run().unwrap()["matches"][0]["text"], "Later receipt");
    fs::write(&path, "x".repeat(limit * 2)).unwrap();
    assert!(run().unwrap_err().contains("MB"));
}

#[test]
fn dated_reads_find_historical_only_titles_and_ignore_unrelated_indexes() {
    let tree = Tree(scratch("historical-only"));
    let prior = tree.0.join("compilations/2098-06-30");
    write_window(&prior, "Earlier receipt", "2097-01-01", Some("2098-09-01"));
    fs::create_dir(tree.0.join("compilations/.staging")).unwrap();
    let other = prior.join("markdown/C9999A20002");
    fs::create_dir(&other).unwrap();
    fs::write(other.join("sections.jsonl"), "[".repeat(1001)).unwrap();

    let context = edge_context(tree.0.clone());
    let read = |id| dated_read(&context, id, 0);
    let row = read("C9999A10001:0001:1").expect("historical index");
    assert_eq!(row["section"]["text"], "Earlier receipt");
    assert!(
        read("C9999A30003:0001:1")
            .unwrap_err()
            .contains("No title index")
    );
    assert!(
        read("C9999A20002:0001:1")
            .unwrap_err()
            .contains("Cannot read")
    );
}

#[test]
fn dated_compilations_reject_substituted_titles() {
    let tree = Tree(scratch("historical-id"));
    let prior = tree.0.join("compilations/2098-06-30");
    write_window(&tree.0, "Later receipt", "2098-09-01", None);
    write_window(&prior, "Earlier receipt", "2097-01-01", Some("2098-09-01"));
    // No current index for the substituted directory can expose the mismatch.
    let titles = prior.join("markdown");
    fs::rename(titles.join("C9999A10001"), titles.join("C9999A20002")).unwrap();
    let context = edge_context(tree.0.clone());
    for result in [
        dated_search(&context, "receipt", "2098-08-01"),
        dated_read(&context, "C9999A20002:0001:1", 0),
    ] {
        assert!(result.expect_err("wrong title").contains("register ID"));
    }
}

fn write_window(dir: &std::path::Path, text: &str, start: &str, end: Option<&str>) {
    let folder = dir.join("markdown/C9999A10001");
    fs::create_dir_all(&folder).expect("synthetic index directory");
    let record = json!({
        "register_id":"C9999A10001", "act":"Synthetic Act 2098",
        "row_id":"C9999A10001:0001:1", "section":"1", "heading":"1 Receipt",
        "text":text, "compilation_date":start, "retrieved":"2099-01-01",
        "version_is_current":end.is_none(), "superseded_from":end
    });
    fs::write(folder.join("sections.jsonl"), record.to_string()).expect("synthetic text");
}

#[test]
fn dated_compilations_select_one_version_for_search_and_read() {
    let tree = Tree(scratch("historical-reader"));
    let prior = tree.0.join("compilations/2098-08-01");
    write_window(&tree.0, "Later receipt", "2098-09-01", None);
    write_window(&prior, "Earlier receipt", "2097-01-01", Some("2098-09-01"));
    let context = edge_context(tree.0.clone());
    let find = |on: &str| dated_search(&context, "receipt", on).expect("dated search");
    let previous = find("2098-08-31");
    assert_eq!(previous["matches"][0]["text"], "Earlier receipt");
    assert_eq!(previous["as_at_summary"]["rows"], 1);
    assert_eq!(previous["refusals"], json!([]));
    assert_eq!(find("2098-09-01")["matches"][0]["text"], "Later receipt");
    let row = dated_read(&context, "C9999A10001:0001:1", 0).expect("dated read");
    assert_eq!(row["section"]["text"], "Earlier receipt");
    let missing = find("2096-12-31");
    assert_eq!(missing["matches"], json!([]));
    assert_eq!(missing["as_at_summary"]["refused_titles"], 1);
    let plain = corpus::evaluate(
        &context,
        "search_tax_legislation",
        &json!({"query":"receipt","limit":5,"offset":0,"act":null,"in_force_only":false,"as_at":null}),
    ).expect("undated search");
    assert_eq!(plain["matches"][0]["text"], "Later receipt");
    assert_eq!(plain["matches"].as_array().expect("matches").len(), 1);
}

#[test]
fn dated_compilations_refuse_overlap_and_leave_gaps_empty() {
    let tree = Tree(scratch("historical-windows"));
    let prior = tree.0.join("compilations/2098-06-30");
    write_window(&tree.0, "Later receipt", "2098-09-01", None);
    write_window(&prior, "Earlier receipt", "2097-01-01", Some("2098-07-01"));
    let context = edge_context(tree.0.clone());
    let find = || dated_search(&context, "receipt", "2098-08-01");
    let read = || dated_read(&context, "C9999A10001:0001:1", 0);
    assert_eq!(find().expect("gap")["matches"], json!([]));
    assert_eq!(read().expect("gap")["section"]["text"], "");
    write_window(&prior, "Earlier receipt", "2097-01-01", Some("2098-10-01"));
    for result in [find(), read()] {
        assert!(result.expect_err("overlap").contains("overlap"));
    }
}

#[test]
fn original_queries_are_tokenised_before_ranking() {
    for (query, row, expected) in token_cases() {
        assert_eq!(
            corpus::tier(&terms(query), &terms(query), &["heading"], &["text"], &row),
            expected,
            "{query}: {row}"
        );
    }
}

fn token_cases() -> Vec<(&'static str, serde_json::Value, usize)> {
    vec![
        (
            "small entity",
            json!({"heading":"8-5 Meaning of small entity"}),
            0,
        ),
        (
            "small entity",
            json!({"heading":"9 Entity that is small"}),
            1,
        ),
        (
            "small entity",
            json!({"heading":"4 Other","text":"a *small entity for the year"}),
            2,
        ),
        (
            "small entity",
            json!({"heading":"4 Other","text":"a small or large entity"}),
            3,
        ),
        (
            "40-230 car limit",
            json!({"heading":"40\u{2011}230 Car limit"}),
            0,
        ),
        (
            "write-off",
            json!({"heading":"1 Other","text":"the write\u{2011}off applies"}),
            2,
        ),
        (
            "car limit",
            json!({"heading":"9 Scar limitation","text":"a car limit applies"}),
            2,
        ),
        (
            "car limit",
            json!({"heading":"9 Scar limitation","text":"scar limitation"}),
            3,
        ),
    ]
}

fn dated_search(context: &Context, query: &str, on: &str) -> Result<Value, String> {
    corpus::evaluate(
        context,
        "search_tax_legislation",
        &json!({"query":query,"limit":5,"offset":0,"act":null,"in_force_only":true,"as_at":on}),
    )
}

fn dated_read(context: &Context, row_id: &str, neighbours: u64) -> Result<Value, String> {
    corpus::evaluate(
        context,
        "read_tax_legislation_section",
        &json!({"row_id":row_id,"neighbours":neighbours,"start":0,"as_at":"2098-08-01"}),
    )
}

/// Main 139d5ac (#594): a dated call classifies a title from its first row and checks
/// only the rows it returns or counts, so a disagreeing row no result uses leaves it
/// answering, and a read looks for its row before checking the rows around it.
#[test]
fn a_dated_call_checks_only_the_rows_it_uses() {
    let tree = Tree(scratch("native-mcp-agreeing"));
    assert!(!tree.0.exists());
    let index = tree.0.join("markdown/C9999A10001/sections.jsonl");
    fs::create_dir_all(index.parent().unwrap()).unwrap();
    fs::write(&index, dated_rows().join("\n") + "\n").unwrap();
    let context = edge_context(tree.0.clone());
    let search = |query: &str, on: &str| dated_search(&context, query, on);
    let read = |row_id: &str, neighbours: u64| dated_read(&context, row_id, neighbours);
    let broken = "Rows of C9999A10001 disagree about their compilation window; the title's index is broken: tell the user, and do not retry.";

    let found = search("return lodged", "2098-08-01").unwrap();
    let ids: Vec<&Value> = found["matches"]
        .as_array()
        .unwrap()
        .iter()
        .map(|hit| &hit["row_id"])
        .collect();
    assert_eq!(ids, ["C9999A10001:0002:2"]);
    assert_eq!(
        read("C9999A10001:0001:1", 0).unwrap()["section"]["as_at"]["status"],
        "captured"
    );
    assert_eq!(
        read("C9999A10001:0009:9", 0).unwrap_err(),
        "No section with that row_id in the configured corpus."
    );
    // A row a page returns, a refusal counts or a read returns beside its row is checked.
    assert_eq!(search("receipt kept", "2098-08-01").unwrap_err(), broken);
    assert_eq!(search("receipt kept", "2098-01-01").unwrap_err(), broken);
    assert_eq!(read("C9999A10001:0002:2", 1).unwrap_err(), broken);
}

fn dated_rows() -> Vec<String> {
    let texts = [
        "The synthetic levy applies to a dated receipt.",
        "The synthetic levy return must be lodged.",
        "A dated receipt must be kept.",
    ];
    texts
        .iter()
        .enumerate()
        .map(|(i, text)| {
            // The third row's window disagrees with the first row's.
            let compiled = if i == 2 { "2098-06-01" } else { "2098-07-01" };
            json!({"register_id":"C9999A10001","act":"Synthetic Act 2098",
                "row_id":format!("C9999A10001:{:04}:{}", i + 1, i + 1),"section":(i + 1).to_string(),
                "heading":format!("{} {}", i + 1, text.trim_end_matches('.')),"text":text,
                "compilation_date":compiled,"retrieved":"2099-01-01","version_is_current":true,
                "superseded_from":null})
            .to_string()
        })
        .collect()
}

#[test]
fn define_term_nearest_terms_keep_full_partial_heads_before_limit_and_clear_on_exact() {
    let tree = relation_tree("define-nearest");
    let dir = tree.0.join("markdown");
    write_def_act(
        &dir,
        "C9999A00001",
        "Synthetic Beta Act 2099",
        "small cap means 1.\n\nsmall cap limit means 2.",
    );
    write_def_act(
        &dir,
        "C9999A00002",
        "Income Tax Assessment Act 1997",
        "small cap threshold means 3.\n\nsmall cap means 4.",
    );
    let ctx = edge_context(tree.0.clone());
    let partial = corpus::evaluate(
        &ctx,
        "define_tax_term",
        &json!({"term":"cap","act":null,"limit":1,"in_force_only":true}),
    )
    .unwrap();
    assert_eq!(partial["defined"], false);
    assert_eq!(partial["definitions"].as_array().unwrap().len(), 1);
    assert_eq!(partial["has_more"], true);
    assert!(partial["defined_note"].is_string());
    assert_eq!(
        partial["nearest_terms"],
        json!(["small cap threshold", "small cap", "small cap limit"])
    );
    let exact = corpus::evaluate(
        &ctx,
        "define_tax_term",
        &json!({"term":"small cap","act":"income tax assessment","limit":1,"in_force_only":true}),
    )
    .unwrap();
    assert_eq!(exact["defined"], true);
    assert_eq!(exact["nearest_terms"], json!([]));
    assert!(exact["defined_note"].is_null());
}

#[test]
fn cited_by_preserves_unicode_offsets_paragraph_cutoff_and_truncation() {
    let tree = relation_tree("cited-by-edges");
    let dir = tree.0.join("markdown");
    fs::create_dir_all(dir.join("C9999A00001")).unwrap();
    let target = json!({"row_id":"C9999A00001:0001:5-10","register_id":"C9999A00001",
        "act":"Synthetic Levy Act 2099","section":"5\u{2011}10","heading":"5-10 Rate",
        "text":"Rate is 7%.", "version_is_current":true});
    let long_tail = " word".repeat(160);
    let body = format!(
        "Intro \u{2011}\u{00a0}ignore.\n\nSee s\u{00a0}5\u{2011}10, s 5\u{2011}10, and sections 5-5, 5-10(2)(a) and 5-15{long_tail}.\n\nClosing."
    );
    let citing = json!({"row_id":"C9999A00001:0002:5-20","register_id":"C9999A00001",
        "act":"Synthetic Levy Act 2099","section":"5-20","heading":"5-20 Use",
        "text":body,"version_is_current":true});
    fs::write(
        dir.join("C9999A00001/sections.jsonl"),
        format!("{target}\n{citing}\n"),
    )
    .unwrap();
    let res = corpus::evaluate(
        &edge_context(tree.0.clone()),
        "find_citing_provisions",
        &json!({"row_id":"C9999A00001:0001:5-10","limit":20,"in_force_only":true}),
    )
    .unwrap();
    let entry = &res["cited_by"][0];
    assert_eq!(
        entry["citations"],
        json!(["s 5\u{2011}10", "sections 5-5, 5-10(2)(a) and 5-15"])
    );
    assert!(!entry["text"].as_str().unwrap().contains("Intro"));
    assert!(!entry["text"].as_str().unwrap().contains("Closing"));
    assert!(entry["total_chars"].as_u64().unwrap() > 600);
    assert!(
        entry["caveats"][0]
            .as_str()
            .unwrap()
            .contains("truncated at 600")
    );
}

fn section_id(register: &str, number: usize, label: &str) -> String {
    format!("{register}:{number:04}:{label}")
}

fn write_sections<'a>(
    root: &Path,
    register: &str,
    act: &Value,
    sections: impl Iterator<Item = (&'a str, &'a Value)>,
) {
    let dir = root.join("markdown").join(register);
    fs::create_dir_all(&dir).unwrap();
    let rows: String = sections
        .enumerate()
        .map(|(i, (label, text))| {
            let row = json!({"row_id": section_id(register, i + 1, label), "register_id": register,
            "act": act, "section": label, "heading": format!("{label} Rule"),
            "text": text, "version_is_current": true});
            format!("{row}\n")
        })
        .collect();
    fs::write(dir.join("sections.jsonl"), rows).unwrap();
}

#[test]
fn cited_by_reads_a_very_long_list_of_sections() {
    let tree = relation_tree("cited-by-long-list");
    let act = json!("Synthetic Levy Act 2099");
    let rate = json!("Rate.");
    let repeals = json!(format!(
        "Repeal sections 1{} and 5-10.",
        ", 1".repeat(20_000)
    ));
    let sections = [("5-10", &rate), ("9-1", &repeals)];
    write_sections(&tree.0, "C9999A00001", &act, sections.into_iter());
    let res = corpus::evaluate(
        &edge_context(tree.0.clone()),
        "find_citing_provisions",
        &json!({"row_id": section_id("C9999A00001", 1, "5-10"), "limit": 20, "in_force_only": true}),
    )
    .unwrap();
    assert_eq!(res["cited_by"][0]["section"], "9-1");
}

/// The case table `tests/test_citing_provisions.py` also reads: ranges, lists and single
/// sections give the same citing provisions in both servers.
#[test]
fn cited_by_follows_the_shared_range_case_table() {
    let table: Value =
        serde_json::from_str(include_str!("../../../../tests/fixtures/cited-ranges.json")).unwrap();
    let (register_id, act) = (table["register_id"].as_str().unwrap(), &table["act"]);
    let rate = json!("Rate.");
    let other = table["other_register_id"].as_str().unwrap();
    for case in table["cases"].as_array().unwrap() {
        let tree = relation_tree("cited-ranges");
        let mut texts: Vec<_> = table["sections"]
            .as_array()
            .unwrap()
            .iter()
            .map(|label| (label.as_str().unwrap(), &rate))
            .collect();
        for (label, text) in case["citing"].as_object().unwrap() {
            texts.push((label.as_str(), text));
        }
        write_sections(&tree.0, register_id, act, texts.iter().copied());
        let elsewhere = case.get("elsewhere").and_then(Value::as_object);
        write_sections(
            &tree.0,
            other,
            &table["other_act"],
            elsewhere
                .into_iter()
                .flatten()
                .map(|(label, text)| (label.as_str(), text)),
        );
        for (cited, expected) in case["cited_by"].as_object().unwrap() {
            let n = texts.iter().position(|(label, _)| *label == cited).unwrap() + 1;
            let res = corpus::evaluate(
                &edge_context(tree.0.clone()),
                "find_citing_provisions",
                &json!({"row_id": section_id(register_id, n, cited), "limit": 20, "in_force_only": true}),
            )
            .unwrap();
            let found: Vec<_> = res["cited_by"]
                .as_array()
                .unwrap()
                .iter()
                .map(|entry| entry["section"].clone())
                .collect();
            assert_eq!(json!(found), *expected, "{} {cited}", case["name"]);
        }
    }
}
