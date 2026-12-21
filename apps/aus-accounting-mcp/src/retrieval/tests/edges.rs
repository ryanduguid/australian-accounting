// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use super::super::*;
use super::{Tree, fixture, restore, scratch};

mod encoding;
mod legislation;

/// A row nested past any parser's depth is a broken corpus, not a crash. Python's
/// RecursionError text and serde_json's depth error differ, so only the verdict is compared.
#[test]
fn doctor_reports_a_row_nested_past_the_limit_as_broken() {
    let tree = Tree(scratch("native-mcp-nested"));
    let titles = tree.0.join("markdown/C9999A00001");
    fs::create_dir_all(&titles).unwrap();
    fs::create_dir_all(tree.0.join("rates")).unwrap();
    let row = r#"{"row_id":"C9999A00001:0001:1","text":"Synthetic levy."}"#;
    fs::write(
        titles.join("sections.jsonl"),
        format!("{row}\n{}\n", "[".repeat(1_000_000)),
    )
    .unwrap();
    fs::write(
        tree.0.join("rates/rates.jsonl"),
        r#"{"rate_id":"r1","content":"A cap of $6."}"#.to_owned() + "\n",
    )
    .unwrap();
    let context = edge_context(tree.0.clone());
    let (ok, _) = crate::doctor::judged("AUS_ACCOUNTING_CORPUS_ROOT", corpus::census(&context));
    assert!(!ok);
}

fn original_case<'a>(fixture: &'a Value, test: &str, function: &str) -> &'a Value {
    fixture["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["test"] == test && item["function"] == function)
        .unwrap()
}

fn relation_tree(label: &str) -> Tree {
    let tree = Tree(scratch(&format!("native-mcp-relation-{label}")));
    fs::create_dir(&tree.0).unwrap();
    tree
}

#[test]
fn corpus_link_refusal_with_a_valid_readable_external_index() {
    let fixture = fixture();
    let tree = relation_tree("corpus-link");
    let valid = restore(
        &tree.0,
        original_case(
            &fixture,
            "tests/test_corpus.py::test_search_returns_a_traceable_citation",
            "search_sections",
        ),
        &fixture["blobs"],
    );
    let linked = restore(
        &tree.0,
        original_case(
            &fixture,
            "tests/test_corpus.py::test_a_linked_markdown_directory_is_refused_by_read_as_well_as_search",
            "read_section",
        ),
        &fixture["blobs"],
    );
    let target = tree.0.join("outside/C9999A00001/sections.jsonl");
    fs::create_dir_all(target.parent().unwrap()).unwrap();
    fs::copy(
        valid
            .root
            .as_ref()
            .unwrap()
            .join("markdown/C9999A00001/sections.jsonl"),
        &target,
    )
    .unwrap();
    let args = json!({"row_id":"C9999A00001:0003:5-15","neighbours":0,"start":0});
    assert!(corpus::evaluate(&valid, "read_tax_legislation_section", &args).is_ok());
    assert!(
        linked
            .root
            .as_ref()
            .unwrap()
            .join("markdown/C9999A00001/sections.jsonl")
            .is_file()
    );
    assert_eq!(
        corpus::evaluate(&linked, "read_tax_legislation_section", &args).unwrap_err(),
        "No title index for that row_id in the configured corpus."
    );
    assert_eq!(corpus::evaluate(&linked, "search_tax_legislation", &json!({"query":"synthetic levy rate","limit":5,"offset":0,"act":null,"in_force_only":true})).unwrap_err(), "The corpus folder must contain a markdown directory of title indexes.");
}

fn write_tied_rulings(run: &Path, families: &[&str]) {
    let path = run.join("manifest.json");
    let mut manifest: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    let rows = fs::read_to_string(run.join("rulings.jsonl")).unwrap();
    let template = manifest["documents"][0].to_string();
    let original = manifest["documents"][0]["docid"].as_str().unwrap();
    let mut documents = Vec::<Value>::new();
    let mut targets = Vec::new();
    let mut lines = String::new();
    for (i, family) in families.iter().enumerate().rev() {
        let id = format!("TXR/TR2099{i}/NAT/ATO/00001");
        let copy = |s: &str| s.replace(original, &id).replace("Taxation Ruling", family);
        documents.push(serde_json::from_str(&copy(&template)).unwrap());
        lines.push_str(&copy(&rows));
        targets.push(id);
    }
    manifest["targets"] = json!(targets);
    manifest["documents"] = json!(documents);
    manifest["rows"] = json!(lines.lines().count());
    fs::write(path, manifest.to_string()).unwrap();
    fs::write(run.join("rulings.jsonl"), lines).unwrap();
}

#[test]
fn rulings_search_accepts_current_and_historical_family_names() {
    let fixture = fixture();
    let tree = relation_tree("rulings-families");
    let valid = restore(
        &tree.0,
        original_case(
            &fixture,
            "tests/test_rulings.py::test_a_same_day_tie_goes_to_the_later_folder_name",
            "search_rulings",
        ),
        &fixture["blobs"],
    );
    let short = "GST determination";
    let long = "Goods and Services Tax Determination";
    let families = [
        "Taxation Determination",
        "Law Companion Ruling",
        "GST ruling or determination",
        short,
        long,
    ];
    // Give all five documents equal text scores, in reverse priority order.
    let run = valid.root.unwrap().join("run-b");
    write_tied_rulings(&run, &families);
    let ctx = edge_context(run);
    let search = |query: &str, family: Option<&str>| {
        let args = json!({"query":query,"limit":5,"offset":0,"family":family});
        ruling_matches(&ctx, &args)
            .into_iter()
            .map(|row| row["family"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    let query = "second fetch wording";
    assert_eq!(search(query, None), families);
    assert_eq!(search(query, Some(short)), families[2..]);
    assert_eq!(search(query, Some(long)), families[3..]);
    assert_eq!(search(query, Some("GS gooD")), families[3..]);
    assert_eq!(search(query, Some("LAW comp")), [families[1]]);
    assert!(search("goods", None).is_empty());
}

#[test]
fn rulings_link_refusal_with_a_valid_searchable_external_run() {
    let fixture = fixture();
    let tree = relation_tree("rulings-link");
    let valid = restore(
        &tree.0,
        original_case(
            &fixture,
            "tests/test_rulings.py::test_a_same_day_tie_goes_to_the_later_folder_name",
            "search_rulings",
        ),
        &fixture["blobs"],
    );
    let linked = restore(
        &tree.0,
        original_case(
            &fixture,
            "tests/test_rulings.py::test_a_linked_run_is_not_followed",
            "search_rulings",
        ),
        &fixture["blobs"],
    );
    let outside = tree.0.join("outside");
    copy_ruling_files(valid.root.as_ref().unwrap().join("run-b"), &outside);
    rewrite_linked_wording(&outside);
    let direct = edge_context(outside);
    let args = json!({"query":"linked outside wording","limit":5,"offset":0,"family":null});
    assert!(!ruling_matches(&direct, &args).is_empty());
    assert!(ruling_matches(&linked, &args).is_empty());
}

fn copy_ruling_files(from: PathBuf, outside: &Path) {
    for name in ["manifest.json", "rulings.jsonl", "LICENCE-NOTICE.md"] {
        fs::copy(from.join(name), outside.join(name)).unwrap();
    }
}

fn rewrite_linked_wording(outside: &Path) {
    let rows = fs::read_to_string(outside.join("rulings.jsonl")).unwrap();
    assert!(rows.contains("second fetch wording"));
    fs::write(
        outside.join("rulings.jsonl"),
        rows.replace("second fetch wording", "linked outside wording"),
    )
    .unwrap();
}

fn ruling_matches(context: &Context, args: &Value) -> Vec<Value> {
    rulings::evaluate(context, "search_ato_rulings", args).unwrap()["matches"]
        .as_array()
        .unwrap()
        .clone()
}

#[test]
fn oversized_rulings_rows_are_refused_before_an_invalid_manifest() {
    let fixture = fixture();
    let tree = relation_tree("rulings-order");
    let mut context = restore(
        &tree.0,
        original_case(
            &fixture,
            "tests/test_rulings.py::test_an_oversized_folder_is_refused_before_anything_is_parsed",
            "search_rulings",
        ),
        &fixture["blobs"],
    );
    fs::write(
        context
            .root
            .as_ref()
            .unwrap()
            .join("run-2099-01-01/manifest.json"),
        "{not json",
    )
    .unwrap();
    let args = json!({"query":"synthetic","limit":5,"offset":0,"family":null});
    assert_eq!(
        rulings::evaluate(&context, "search_ato_rulings", &args).unwrap_err(),
        "The configured rulings runs hold more than 0 MB of rows; configure a smaller folder."
    );
    context
        .limits
        .insert("MAX_CORPUS_BYTES".into(), 320_000_000);
    let error = rulings::evaluate(&context, "search_ato_rulings", &args).unwrap_err();
    assert!(error.contains("invalid manifest.json"), "{error}");
}

fn write_def_act(dir: &Path, id: &str, act: &str, text: &str) {
    fs::create_dir_all(dir.join(id)).unwrap();
    let row = json!({
        "row_id": format!("{id}:0001:2"),
        "register_id": id,
        "act": act,
        "section": "2",
        "heading": "2 Definitions",
        "text": text,
        "version_is_current": true,
    });
    fs::write(dir.join(id).join("sections.jsonl"), format!("{row}\n")).unwrap();
}

pub(super) fn edge_context(root: PathBuf) -> Context {
    Context {
        root: Some(root),
        limits: Default::default(),
        denied: false,
        principal_acts: None,
        fault: None,
    }
}

#[test]
fn corpus_search_refuses_row_nested_past_the_limit() {
    let tree = relation_tree("corpus-rows-depth");
    let dir = tree.0.join("markdown/C9999A00001");
    fs::create_dir_all(&dir).unwrap();
    let deep = format!(
        r#"{}"synthetic levy"{}"#,
        "[".repeat(1001),
        "]".repeat(1001)
    );
    fs::write(dir.join("sections.jsonl"), format!("{deep}\n")).unwrap();
    let err = corpus::evaluate(
        &edge_context(tree.0.clone()),
        "search_tax_legislation",
        &json!({"query":"synthetic levy","limit":5,"offset":0,"act":null,"in_force_only":true}),
    )
    .unwrap_err();
    assert_eq!(
        err,
        "Cannot read a UTF-8 JSONL index in the configured corpus."
    );
}

#[cfg(unix)]
struct RestoreMode(PathBuf, u32);
#[cfg(unix)]
impl Drop for RestoreMode {
    fn drop(&mut self) {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(self.1));
    }
}

#[cfg(unix)]
#[test]
fn corpus_provenance_ignores_unreadable_sources_json() {
    let tree = relation_tree("corpus-sources-unreadable");
    let dir = tree.0.join("markdown");
    write_def_act(&dir, "C9999A00001", "Synthetic Act 2099", "Synthetic levy.");
    let sources = tree.0.join("sources.json");
    fs::write(&sources, r#"{"corpus":"Synthetic"}"#).unwrap();
    let _guard = locked(&sources);
    let res = corpus::evaluate(
        &edge_context(tree.0.clone()),
        "search_tax_legislation",
        &json!({"query":"synthetic levy","limit":5,"offset":0,"act":null,"in_force_only":true}),
    )
    .unwrap();
    assert_eq!(res["corpus"], json!({}));
}

#[cfg(unix)]
#[test]
fn library_search_skips_unreadable_subdirectory() {
    let tree = relation_tree("library-unreadable-dir");
    fs::write(tree.0.join("ok.md"), "GST guidance").unwrap();
    let hidden = tree.0.join("locked");
    fs::create_dir(&hidden).unwrap();
    fs::write(hidden.join("hidden.md"), "GST hidden").unwrap();
    let _guard = locked(&hidden);
    let found = library::search(&edge_context(tree.0.clone()), "GST", 5, 0).unwrap();
    let matches = found["matches"].as_array().unwrap();
    assert_eq!(matches.len(), 1);
    assert_eq!(matches[0]["path"], "ok.md");
}

#[cfg(unix)]
#[test]
fn lines_iterator_surfaces_read_error_on_directory() {
    let tree = relation_tree("lines-read-dir");
    let err = Lines::open(&tree.0).unwrap().next().unwrap().unwrap_err();
    assert!(err.raw_os_error().is_some());
}

#[test]
fn rulings_census_refuses_non_object_row_after_cache_hit() {
    let fixture = fixture();
    let tree = relation_tree("rulings-census-non-object");
    let valid = restore(
        &tree.0,
        original_case(
            &fixture,
            "tests/test_rulings.py::test_a_same_day_tie_goes_to_the_later_folder_name",
            "search_rulings",
        ),
        &fixture["blobs"],
    );
    let run = tree.0.join("run-2099-01-01");
    fs::create_dir(&run).unwrap();
    copy_ruling_files(valid.root.as_ref().unwrap().join("run-b"), &run);
    let rows_path = run.join("rulings.jsonl");
    let fixed = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000);
    let set_time = || {
        fs::File::options()
            .write(true)
            .open(&rows_path)
            .unwrap()
            .set_modified(fixed)
            .unwrap();
    };
    set_time();
    let ctx = edge_context(run);
    assert!(rulings::census(&ctx).is_ok());
    let len = fs::metadata(&rows_path).unwrap().len() as usize;
    fs::write(&rows_path, format!("[{}]", " ".repeat(len - 2))).unwrap();
    set_time();
    let err = rulings::census(&ctx).unwrap_err();
    assert_eq!(err, "a rulings row is not a JSON object.");
    let (ok, line) = crate::doctor::judged("AUS_ACCOUNTING_RULINGS_ROOT", Err(err));
    assert!(!ok);
    assert_eq!(line, "a rulings row is not a JSON object.");
}

#[test]
fn a_pdf_page_marker_of_any_length_is_read_as_a_page_number() {
    let tree = relation_tree("library-page-long");
    fs::write(
        tree.0.join("big.md"),
        format!(
            "<!-- PDF page {} -->
GST guidance
",
            "9".repeat(400)
        ),
    )
    .unwrap();
    let found = library::search(&edge_context(tree.0.clone()), "GST", 5, 0).unwrap();
    assert_eq!(found["matches"][0]["pdf_page"].to_string(), "9".repeat(400));
}

#[test]
fn a_file_the_server_may_not_read_refuses_a_read_as_unreadable() {
    let tree = relation_tree("library-read-denied");
    fs::write(tree.0.join("locked.md"), "GST guidance").unwrap();
    let mut context = edge_context(tree.0.clone());
    context.denied = true;
    assert_eq!(
        library::read(&context, "locked.md", 1, 1).unwrap_err(),
        "Cannot read that UTF-8 Markdown file in the configured library."
    );
}

#[cfg(unix)]
#[test]
fn library_search_leaves_out_a_linked_folder() {
    let tree = relation_tree("library-linked-folder");
    fs::write(tree.0.join("ok.md"), "GST guidance").unwrap();
    let outside = tree.0.join("outside");
    fs::create_dir(&outside).unwrap();
    fs::write(outside.join("hidden.md"), "GST hidden").unwrap();
    let library = tree.0.join("library");
    fs::create_dir(&library).unwrap();
    fs::copy(tree.0.join("ok.md"), library.join("ok.md")).unwrap();
    std::os::unix::fs::symlink(&outside, library.join("linked")).unwrap();
    let found = library::search(&edge_context(library), "GST", 5, 0).unwrap();
    let matches = found["matches"].as_array().unwrap();
    assert_eq!(matches.len(), 1);
    assert_eq!(matches[0]["path"], "ok.md");
}

#[cfg(unix)]
fn locked(path: &Path) -> RestoreMode {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o000)).unwrap();
    RestoreMode(path.to_path_buf(), 0o755)
}

#[cfg(unix)]
#[test]
fn an_unreadable_rulings_folder_is_refused_by_name() {
    let tree = relation_tree("rulings-folder-locked");
    let _guard = locked(&tree.0);
    assert_eq!(
        rulings::census(&edge_context(tree.0.clone())).unwrap_err(),
        "Cannot read the configured rulings folder."
    );
}

#[cfg(unix)]
#[test]
fn an_unreadable_rulings_manifest_is_refused_as_invalid() {
    let tree = relation_tree("rulings-manifest-locked");
    let run = tree.0.join("run-2099-01-01");
    fs::create_dir(&run).unwrap();
    fs::write(run.join("rulings.jsonl"), "").unwrap();
    fs::write(run.join("manifest.json"), "{}").unwrap();
    let _guard = locked(&run.join("manifest.json"));
    assert_eq!(
        rulings::census(&edge_context(tree.0.clone())).unwrap_err(),
        "Rulings run run-2099-01-01 has an invalid manifest.json: it is not readable UTF-8 JSON without duplicate keys."
    );
}

#[cfg(unix)]
#[test]
fn an_unreadable_corpus_markdown_folder_is_refused_by_name() {
    let tree = relation_tree("corpus-markdown-locked");
    let titles = tree.0.join("markdown");
    fs::create_dir(&titles).unwrap();
    let _guard = locked(&titles);
    assert_eq!(
        corpus::census(&edge_context(tree.0.clone())).unwrap_err(),
        "Cannot read a UTF-8 JSONL index in the configured corpus."
    );
}

#[test]
fn a_manifest_with_a_repeated_key_past_the_recursion_limit_is_refused_as_invalid() {
    let tree = relation_tree("rulings-manifest-deep-repeat");
    let run = tree.0.join("run-2099-01-01");
    fs::create_dir(&run).unwrap();
    fs::write(run.join("rulings.jsonl"), "").unwrap();
    fs::write(
        run.join("manifest.json"),
        format!(
            r#"{{"stage":"rulings","deep":{}{{"k":1,"k":2}}{}}}"#,
            "[".repeat(300),
            "]".repeat(300)
        ),
    )
    .unwrap();
    assert_eq!(
        rulings::census(&edge_context(tree.0.clone())).unwrap_err(),
        "Rulings run run-2099-01-01 has an invalid manifest.json: it is not readable UTF-8 JSON without duplicate keys."
    );
}

#[test]
fn a_listing_that_fails_to_open_or_part_way_gives_the_stated_message() {
    type Listing = io::Result<std::vec::IntoIter<io::Result<u8>>>;
    let listed = |items: Vec<io::Result<u8>>| -> Listing { Ok(items.into_iter()) };
    assert_eq!(read_all(listed(vec![Ok(1), Ok(2)]), "no"), Ok(vec![1, 2]));
    assert_eq!(
        read_all(listed(vec![Ok(1), Err(io::Error::other("x"))]), "no"),
        Err("no")
    );
    let unopened: Listing = Err(io::Error::other("x"));
    assert_eq!(read_all(unopened, "no"), Err("no"));
}
