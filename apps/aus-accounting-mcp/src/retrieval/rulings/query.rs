// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use super::super::Context;
use super::super::Lines;
use super::super::corpus;
use super::super::corpus::Ranked;
use super::super::index;
use super::super::index::ByteCache;
use super::super::index::FileSig;
use super::super::index::LineSpan;
use super::super::page;
use super::super::parse_json;
use super::super::position;
use super::super::terms;
use super::super::words;
use super::Catalogue;
use super::ROW_REF;
use super::Run;
use super::canonical;
use super::family_priority;
use super::policy;
use super::runs::catalogue;
use super::withdrawal;
use payday_super_checker::py;
use serde_json::Value;
use serde_json::json;
use std::collections::BinaryHeap;
use std::collections::HashMap;
use std::collections::HashSet;
use std::collections::VecDeque;
use std::fs;
use std::path::Path;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::LazyLock;
use std::sync::Mutex;

const RULINGS_CACHE_MAX_BYTES: usize = 128 * 1024 * 1024;
const RULINGS_CACHE_MAX_ENTRIES: usize = 512;

struct FamilyInfo {
    folded: String,
    is_gst_det: bool,
}

struct RunIndex {
    lines: Vec<LineSpan>,
    line_numbers: Vec<u32>,
    doc_ids: Vec<u32>,
    unique_docids: Vec<String>,
    families: Vec<u32>,
    unique_families: Vec<FamilyInfo>,
    index: HashMap<String, Vec<u32>>,
}

static RUN_INDEXES: LazyLock<Mutex<ByteCache<PathBuf, RunIndex>>> = LazyLock::new(|| {
    Mutex::new(ByteCache::new(
        RULINGS_CACHE_MAX_BYTES,
        RULINGS_CACHE_MAX_ENTRIES,
    ))
});

fn text(row: &Value, field: &str, cap: usize, caveat: &str) -> (String, usize, Vec<String>) {
    let text = row[field].as_str().unwrap_or("");
    let total = text.chars().count();
    (
        text.chars().take(cap).collect(),
        total,
        if total > cap {
            vec![
                caveat
                    .replace("{kept}", &cap.to_string())
                    .replace("{total}", &total.to_string()),
            ]
        } else {
            vec![]
        },
    )
}
fn paragraph(
    row: &Value,
    run: &Run,
    key: &str,
    line: usize,
    catalogue: &Catalogue,
    cap: usize,
) -> Result<Value, String> {
    let (text, total, mut caveats) = text(row, "text", cap, policy("TRUNCATED_CAVEAT"));
    let (status, _) = withdrawal(row)?;
    let (notice, _, extra) = self::text(
        row,
        "withdrawal_notice",
        cap,
        "Withdrawal notice is truncated at {kept} of {total} characters. Read source_url.",
    );
    caveats.extend(extra);
    if status == "NOTICE_PRESENT" {
        caveats.push(format!("A withdrawal notice was present in the page captured on {}. Check its effect and applicable period on the ATO Legal Database before reliance.",row["fetched_on"].as_str().unwrap()));
    }
    let serving = catalogue.owner.get(key) == Some(&run.name);
    if !serving {
        caveats.push(policy("REPLACED_CAVEAT").into());
    }
    if row["family"] == policy("EDITED_FAMILY") {
        caveats.push(policy("EDITED_CAVEAT").into());
    }
    if row["numbering"] == "sequential" {
        caveats.push(policy("SEQUENTIAL_CAVEAT").into());
    }
    let mut value = json!({"row_ref":format!("{}|{key}|{line}",run.name),"text":text,"total_chars":total,"withdrawal_status":status,"withdrawal_notice":notice,"run":run.name,"serving":serving,"caveats":caveats});
    for field in [
        "docid",
        "family",
        "title",
        "paragraph",
        "numbering",
        "heading",
        "source_url",
        "source_sha256",
        "fetched_on",
        "licence_basis",
    ] {
        value[field] = json!(row[field].as_str());
    }
    Ok(value)
}
fn after_catalogue(context: &Context, catalogue: &Catalogue, read: bool) {
    #[cfg(test)]
    if context.fault.as_deref() == Some("rulings-changed-after-validation") {
        let path = &catalogue.runs.last().unwrap().path;
        if read {
            fs::write(path, "{not json\n".repeat(3)).unwrap();
        } else {
            fs::remove_file(path).unwrap();
        }
    }
    let _ = (context, catalogue, read);
}
fn words(query: &str, field: &str) -> Result<Vec<String>, String> {
    let t = terms(query);
    if t.is_empty() {
        Err(format!("Supply at least one word in {field}."))
    } else {
        Ok(t)
    }
}

type RankKey = (usize, bool, usize, usize);
struct Query<'a> {
    catalogue: &'a Catalogue,
    context: &'a Context,
    terms: &'a [String],
    words: &'a [String],
    family: &'a [String],
    offset: usize,
    limit: usize,
}
struct Hits {
    best: BinaryHeap<Ranked<RankKey>>,
    order: usize,
}
struct Window {
    before: VecDeque<(usize, Value)>,
    after: Vec<(usize, Value)>,
    found: Option<Value>,
}
type WordLists = (Vec<String>, Vec<String>, Vec<String>);

fn requested(input: &Value) -> Result<WordLists, String> {
    let terms = self::words(input["query"].as_str().unwrap(), "query")?;
    let words = words::query_words(&terms);
    let family = input["family"]
        .as_str()
        .filter(|s| !s.is_empty())
        .map(|s| self::words(s, "family"))
        .transpose()?
        .unwrap_or_default();
    Ok((terms, words, family))
}

fn family_matches(info: &FamilyInfo, terms: &[String]) -> bool {
    if terms.is_empty() {
        return true;
    }
    // Runs can carry either label. Keep the captured one for ranking and citations.
    if info.is_gst_det {
        terms
            .iter()
            .all(|term| "gst determination goods and services tax determination".contains(term))
    } else {
        terms.iter().all(|term| info.folded.contains(term))
    }
}

fn intern_docid(
    key: String,
    docid_map: &mut HashMap<String, u32>,
    unique_docids: &mut Vec<String>,
) -> u32 {
    if let Some(&id) = docid_map.get(&key) {
        return id;
    }
    let id = unique_docids.len() as u32;
    docid_map.insert(key.clone(), id);
    unique_docids.push(key);
    id
}

fn intern_family(
    family_raw: Option<String>,
    family_map: &mut HashMap<Option<String>, u32>,
    unique_families: &mut Vec<FamilyInfo>,
) -> u32 {
    if let Some(&id) = family_map.get(&family_raw) {
        return id;
    }
    let id = unique_families.len() as u32;
    let is_gst_det = matches!(
        family_raw.as_deref(),
        Some("GST determination" | "Goods and Services Tax Determination")
    );
    let folded = family_raw.as_deref().map_or_else(String::new, py::casefold);
    family_map.insert(family_raw, id);
    unique_families.push(FamilyInfo { folded, is_gst_det });
    id
}

impl RunIndex {
    fn new() -> Self {
        Self {
            lines: Vec::new(),
            line_numbers: Vec::new(),
            doc_ids: Vec::new(),
            unique_docids: Vec::new(),
            families: Vec::new(),
            unique_families: Vec::new(),
            index: HashMap::new(),
        }
    }

    fn push_row(
        &mut self,
        span: LineSpan,
        line_number: u32,
        row: &Value,
        docid_map: &mut HashMap<String, u32>,
        family_map: &mut HashMap<Option<String>, u32>,
    ) {
        let doc_id = intern_docid(
            canonical(row["docid"].as_str().unwrap_or("")),
            docid_map,
            &mut self.unique_docids,
        );
        let family_id = intern_family(
            row["family"].as_str().map(str::to_owned),
            family_map,
            &mut self.unique_families,
        );
        let row_idx = self.lines.len() as u32;
        let folded = corpus::joined(row, &["title", "heading", "text"]);
        index::index_folded_doc(&mut self.index, &folded, row_idx);
        self.lines.push(span);
        self.line_numbers.push(line_number);
        self.doc_ids.push(doc_id);
        self.families.push(family_id);
    }
}

fn build_run_index(
    file: fs::File,
    error: &str,
) -> Result<(Arc<RunIndex>, usize, fs::File), String> {
    let mut run_index = RunIndex::new();
    let mut docid_map = HashMap::new();
    let mut family_map = HashMap::new();
    let mut reader = Lines::from_file(file);
    let mut line_idx = 0u32;
    while let Some(item) = reader.next_with_span() {
        line_idx += 1;
        let (span, raw) = item.map_err(|_| error)?;
        let Ok(row) = parse_json(&raw) else {
            continue;
        };
        if row.is_object() {
            run_index.push_row(span, line_idx, &row, &mut docid_map, &mut family_map);
        }
    }
    let docid_bytes: usize = run_index
        .unique_docids
        .iter()
        .map(|s| s.len() + std::mem::size_of::<String>())
        .sum();
    let family_bytes: usize = run_index
        .unique_families
        .iter()
        .map(|f| f.folded.len() + std::mem::size_of::<FamilyInfo>())
        .sum();
    let bytes = index::index_bytes(&run_index.index, run_index.lines.len())
        + run_index.lines.len() * 24
        + docid_bytes
        + family_bytes;
    Ok((Arc::new(run_index), bytes, reader.into_file()))
}

fn load_run_index(path: &Path, error: &str) -> Result<(Arc<RunIndex>, fs::File), String> {
    let mut file = fs::File::open(path).map_err(|_| error)?;
    let open_sig = FileSig::of_sampled_file(&mut file).map_err(|_| error)?;
    let key = path.to_path_buf();
    if let Some(hit) = RUN_INDEXES
        .lock()
        .expect("rulings index cache")
        .get_signed(&key, open_sig)
    {
        return Ok((hit, file));
    }
    let (built, bytes, file) = build_run_index(file, error)?;
    RUN_INDEXES
        .lock()
        .expect("rulings index cache")
        .insert_signed(key, open_sig, bytes, Arc::clone(&built));
    Ok((built, file))
}

fn consider(
    hits: &mut Hits,
    query: &Query<'_>,
    row: &Value,
    run: &Run,
    line: usize,
) -> Result<(), String> {
    let key = canonical(row["docid"].as_str().unwrap_or(""));
    if query.catalogue.owner.get(&key) != Some(&run.name)
        || !in_family(row, query.family)
        || !words::holds_all(
            query.words,
            &corpus::joined(row, &["title", "heading", "text"]),
        )
    {
        return Ok(());
    }
    let value = paragraph(
        row,
        run,
        &key,
        line,
        query.catalogue,
        query.context.limit("SEARCH_TEXT_CHARS", 1200),
    )?;
    corpus::retain(
        &mut hits.best,
        Ranked {
            key: (
                corpus::tier(
                    query.words,
                    query.terms,
                    &["title", "heading"],
                    &["text"],
                    row,
                ),
                value["withdrawal_status"] == "NOTICE_PRESENT",
                family_priority(row),
                hits.order,
            ),
            value,
        },
        query.offset + query.limit + 1,
    );
    hits.order += 1;
    Ok(())
}

fn in_family(row: &Value, terms: &[String]) -> bool {
    if terms.is_empty() {
        return true;
    }
    // Runs can carry either label. Keep the captured one for ranking and citations.
    match row["family"].as_str() {
        Some("GST determination" | "Goods and Services Tax Determination") => terms
            .iter()
            .all(|term| "gst determination goods and services tax determination".contains(term)),
        _ => corpus::holds(row, &["family"], terms),
    }
}

fn collect_matches(query: &Query<'_>) -> Result<Hits, String> {
    let mut hits = Hits {
        best: BinaryHeap::new(),
        order: 0,
    };
    let error = "Cannot read a UTF-8 rulings run in the configured folder.";
    let mut buf = Vec::new();
    for run in &query.catalogue.runs {
        let (run_index, mut handle) = load_run_index(&run.path, error)?;
        let candidates = index::all_candidates(&run_index.index, query.words);
        for row_idx in candidates {
            let i = row_idx as usize;
            let docid = &run_index.unique_docids[run_index.doc_ids[i] as usize];
            if query.catalogue.owner.get(docid) != Some(&run.name) {
                continue;
            }
            let family = &run_index.unique_families[run_index.families[i] as usize];
            if !family_matches(family, query.family) {
                continue;
            }
            let raw =
                index::read_span(&mut handle, run_index.lines[i], &mut buf).map_err(|_| error)?;
            let row = parse_json(raw).map_err(|_| error)?;
            consider(
                &mut hits,
                query,
                &row,
                run,
                run_index.line_numbers[i] as usize,
            )?;
        }
    }
    Ok(hits)
}
fn finish(
    best: BinaryHeap<Ranked<RankKey>>,
    offset: usize,
    limit: usize,
    catalogue: &Catalogue,
) -> Result<Value, String> {
    let best = best.into_sorted_vec();
    let more = best.len() > offset + limit;
    let matches = best
        .into_iter()
        .skip(offset)
        .take(limit)
        .map(|v| v.value)
        .collect::<Vec<_>>();
    let empty = matches.is_empty();
    let mut result = page(matches, offset + limit, more, policy("NOTICE"), 10000);
    result["corpus"] = provenance(catalogue);
    if empty && offset == 0 {
        result["notice"] = json!(format!("{} {}", policy("NOTICE"), policy("NO_MATCH_HINT")));
    }
    Ok(result)
}
pub(super) fn search(context: &Context, input: &Value) -> Result<Value, String> {
    let (terms, words, family) = requested(input)?;
    let catalogue = catalogue(context)?;
    after_catalogue(context, &catalogue, false);
    let (offset, limit) = (position(&input["offset"]), position(&input["limit"]));
    let hits = collect_matches(&Query {
        catalogue: &catalogue,
        context,
        terms: &terms,
        words: &words,
        family: &family,
        offset,
        limit,
    })?;
    finish(hits.best, offset, limit, &catalogue)
}
fn row_reference(reference: &str) -> Result<(String, String, usize), String> {
    if !ROW_REF.fullmatch(reference) {
        return Err("Use a row_ref returned by search_ato_rulings.".into());
    }
    let captures = ROW_REF.captures(reference).unwrap();
    Ok((
        captures.name("run").unwrap(),
        captures.name("docid").unwrap(),
        captures.name("line").unwrap().parse::<usize>().unwrap(),
    ))
}
fn serving_run<'a>(catalogue: &'a Catalogue, name: &str, key: &str) -> Result<&'a Run, String> {
    let run = catalogue
        .runs
        .iter()
        .find(|r| r.name == name)
        .ok_or("No rulings run with that name in the configured folder; search again.")?;
    if !run.documents.contains(key) {
        return Err("That rulings run holds no document with that docid; search again.".into());
    }
    if catalogue.withheld.contains_key(key) {
        return Err(
            "A later rulings run excluded that document, so no copy of it can be read.".into(),
        );
    }
    Ok(run)
}
fn place_row(
    window: &mut Window,
    row: Value,
    same: bool,
    line: usize,
    target: usize,
    near: usize,
) -> Result<bool, String> {
    if line < target {
        if same && near > 0 {
            window.before.push_back((line, row));
            if window.before.len() > near {
                window.before.pop_front();
            }
        }
        return Ok(false);
    }
    if line == target {
        if !same {
            return Err(
                "The row at that row_ref belongs to another document; search again.".into(),
            );
        }
        window.found = Some(row);
        return Ok(near == 0);
    }
    if same {
        window.after.push((line, row));
        if window.after.len() >= near {
            return Ok(true);
        }
    }
    Ok(false)
}
type Neighbours = (VecDeque<(usize, Value)>, Vec<(usize, Value)>, Value);

fn scan_document(run: &Run, key: &str, target: usize, near: usize) -> Result<Neighbours, String> {
    let mut window = Window {
        before: VecDeque::new(),
        after: Vec::new(),
        found: None,
    };
    let error = "Cannot read that rulings run as UTF-8 JSONL.";
    for (line, raw) in Lines::open(&run.path).map_err(|_| error)?.enumerate() {
        let raw = raw.map_err(|_| error)?;
        let line = line + 1;
        if line < target && near == 0 {
            continue;
        }
        let row = parse_json(&raw).map_err(|_| error)?;
        let same = canonical(row["docid"].as_str().ok_or(error)?) == key;
        if place_row(&mut window, row, same, line, target, near)? {
            break;
        }
    }
    let Window {
        before,
        after,
        found,
    } = window;
    let found = found
        .ok_or("No paragraph at that row_ref in the configured rulings runs; search again.")?;
    Ok((before, after, found))
}
fn slice_text(
    found: &mut Value,
    start: usize,
    context: &Context,
) -> Result<(usize, usize), String> {
    let whole = found["text"].as_str().unwrap_or("");
    let total = whole.chars().count();
    if start > 0 && start >= total {
        return Err(format!(
            "start is past the end of this paragraph, which has {total} characters."
        ));
    }
    let end = start
        .saturating_add(context.limit("READ_TEXT_CHARS", 12000))
        .min(total);
    found["text"] = json!(
        whole
            .chars()
            .skip(start)
            .take(end - start)
            .collect::<String>()
    );
    Ok((end, total))
}
fn note_part(selected: &mut Value, start: usize, end: usize, total: usize) {
    if start > 0 || end < total {
        selected["caveats"].as_array_mut().unwrap().insert(
            0,
            json!(
                policy("PART_CAVEAT")
                    .replace("{start}", &start.to_string())
                    .replace("{end}", &end.to_string())
                    .replace("{total}", &total.to_string())
            ),
        );
    }
}
pub(super) fn read(context: &Context, input: &Value) -> Result<Value, String> {
    let (name, key, target) = row_reference(input["row_ref"].as_str().unwrap())?;
    let catalogue = catalogue(context)?;
    after_catalogue(context, &catalogue, true);
    let run = serving_run(&catalogue, &name, &key)?;
    let (near, start) = (position(&input["neighbours"]), position(&input["start"]));
    let (before, after, mut found) = scan_document(run, &key, target, near)?;
    let (end, total) = slice_text(&mut found, start, context)?;
    let mut selected = paragraph(
        &found,
        run,
        &key,
        target,
        &catalogue,
        context.limit("READ_TEXT_CHARS", 12000),
    )?;
    selected["total_chars"] = json!(total);
    note_part(&mut selected, start, end, total);
    let build = |(line, row): &(usize, Value)| {
        paragraph(
            row,
            run,
            &key,
            *line,
            &catalogue,
            context.limit("SEARCH_TEXT_CHARS", 1200),
        )
    };
    Ok(
        json!({"paragraph":selected,"start":start,"next_start":(end<total).then_some(end),"before":before.iter().map(build).collect::<Result<Vec<_>,_>>()?,"after":after.iter().map(build).collect::<Result<Vec<_>,_>>()?,"corpus":provenance(&catalogue),"notice":policy("NOTICE")}),
    )
}

pub(super) fn provenance(catalogue: &Catalogue) -> Value {
    let serving: HashSet<&str> = catalogue.owner.values().map(String::as_str).collect();
    let runs = catalogue
        .runs
        .iter()
        .filter(|run| serving.contains(run.name.as_str()))
        .collect::<Vec<_>>();
    let mut notices: Vec<Value> = Vec::new();
    for run in &runs {
        if let Some(notice) = notices
            .iter_mut()
            .find(|n| n["notice"] == run.notice && n["notice_url"] == run.url)
        {
            notice["runs"].as_array_mut().unwrap().push(json!(run.name));
        } else {
            notices.push(json!({"notice":run.notice,"notice_url":run.url,"runs":[run.name]}));
        }
    }
    json!({"runs_configured":catalogue.runs.len(),"runs_serving":runs.len(),"documents_serving":catalogue.owner.len(),"documents_withheld":catalogue.withheld.len(),"fetched_on_earliest":runs.iter().map(|r|&r.date).min(),"fetched_on_latest":runs.iter().map(|r|&r.date).max(),"reuse_notices":notices,"ranking":policy("RANKING_NOTE")})
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::retrieval::tests::{Tree, scratch};

    fn test_context() -> Context {
        Context {
            root: None,
            limits: Default::default(),
            denied: false,
            principal_acts: None,
            fault: None,
        }
    }

    fn ruling_row(docid: &str, family: &str, text: &str) -> String {
        json!({
            "docid": docid,
            "family": family,
            "title": "Sample Ruling",
            "paragraph": "1",
            "numbering": "document",
            "heading": "Heading",
            "text": text,
            "source_url": "https://example.invalid/r",
            "source_sha256": "0".repeat(64),
            "fetched_on": "2026-01-01",
            "licence_basis": "document-notice",
            "withdrawal_status": "UNKNOWN",
            "withdrawal_notice": ""
        })
        .to_string()
    }

    fn make_run(name: &str, path: PathBuf, docid: &str) -> Run {
        Run {
            name: name.into(),
            path,
            date: "2026-01-01".into(),
            documents: HashSet::from([docid.into()]),
            excluded: HashSet::new(),
            notice: "Notice".into(),
            url: "https://example.invalid/n".into(),
        }
    }

    fn match_count(
        cat: &Catalogue,
        ctx: &Context,
        term: &[String],
        fam: &[String],
    ) -> Result<usize, String> {
        collect_matches(&Query {
            catalogue: cat,
            context: ctx,
            terms: term,
            words: term,
            family: fam,
            offset: 0,
            limit: 10,
        })
        .map(|hits| hits.order)
    }

    #[test]
    fn run_index_handles_escapes_malformed_lines_owner_and_invalidation() {
        let dir = Tree(scratch("aus-accounting-mcp-rulings-index"));
        fs::create_dir_all(&dir.0).unwrap();
        let path = dir.0.join("rulings.jsonl");
        let content = format!(
            "not json\n[1,2,3]\n{}\n",
            r#"{"docid":"GSTD 2026/1","family":"GST determination","title":"GST","paragraph":"1","numbering":"document","heading":"H","text":"cr\u0065dit\/claim","source_url":"https://example.invalid/r","source_sha256":"0000000000000000000000000000000000000000000000000000000000000000","fetched_on":"2026-01-01","licence_basis":"document-notice","withdrawal_status":"UNKNOWN","withdrawal_notice":""}"#
        );
        fs::write(&path, content).unwrap();
        let ctx = test_context();
        let mut cat = Catalogue {
            runs: vec![make_run("r1", path.clone(), "GSTD 2026/1")],
            owner: HashMap::from([("GSTD 2026/1".into(), "r1".into())]),
            withheld: HashMap::new(),
        };
        let t = vec!["credit".to_owned()];
        let fam = vec!["goods".to_owned()];
        assert_eq!(match_count(&cat, &ctx, &t, &fam).unwrap(), 1);
        assert_eq!(match_count(&cat, &ctx, &t, &fam).unwrap(), 1);
        cat.owner.insert("GSTD 2026/1".into(), "r2".into());
        assert_eq!(match_count(&cat, &ctx, &t, &fam).unwrap(), 0);
        cat.owner.insert("GSTD 2026/1".into(), "r1".into());
        let edited = ruling_row("GSTD 2026/1", "Taxation ruling", "other text");
        fs::write(&path, format!("{edited}\n")).unwrap();
        assert_eq!(match_count(&cat, &ctx, &t, &fam).unwrap(), 0);
        fs::remove_file(&path).unwrap();
        assert!(match_count(&cat, &ctx, &t, &fam).is_err());
    }
}
