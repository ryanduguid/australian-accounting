// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Tests for packages/ato-benchmark-compare/workbooks/ato-benchmark-compare.xlsx.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde_json::Value;

use super::xlsx::{
    Decimal, Workbook, as_decimal, assert_clean_workbook, json_field, opt_str, repo, str_or_empty,
};

const WORKBOOK_ENGINE_VERSION: &str = "1.0.0";
const SHEETS: [&str; 8] = [
    "Start Here",
    "P&L Import",
    "Mapping",
    "Benchmarks",
    "Calculation",
    "Results",
    "Review Checks",
    "Sources & Version",
];

fn root() -> PathBuf {
    repo().join("packages/ato-benchmark-compare")
}

fn open_workbook() -> Workbook {
    Workbook::open(&root().join("workbooks/ato-benchmark-compare.xlsx"))
}

fn bakery_comparison() -> Value {
    let text = std::fs::read_to_string(root().join("tests/data/workbook-sample.json")).unwrap();
    serde_json::from_str(&text).unwrap()
}

fn decimal_pair(value: &Value) -> (Option<Decimal>, Option<Decimal>) {
    if value.is_null() {
        (None, None)
    } else {
        (
            Some(Decimal::parse(json_field(value, "min").as_str().unwrap())),
            Some(Decimal::parse(json_field(value, "max").as_str().unwrap())),
        )
    }
}

#[derive(Debug, PartialEq)]
struct BenchmarkRow {
    year: Option<String>,
    name: Option<String>,
    key_ratio: Option<String>,
    band: Option<String>,
    turnover_from: Option<Decimal>,
    turnover_to: Option<Decimal>,
    cos_min: Option<Decimal>,
    cos_max: Option<Decimal>,
    te_min: Option<Decimal>,
    te_max: Option<Decimal>,
    source_sha256: Option<String>,
    labour_min: Option<Decimal>,
    labour_max: Option<Decimal>,
    rent_min: Option<Decimal>,
    rent_max: Option<Decimal>,
    mv_min: Option<Decimal>,
    mv_max: Option<Decimal>,
    page_ranges: Option<String>,
    text_sha256: Option<String>,
}

#[expect(
    clippy::too_many_lines,
    reason = "table-driven ATO benchmark workbook contract test"
)]
fn expected_benchmark_rows() -> Vec<BenchmarkRow> {
    let page_keys = [
        "cost_of_sales_to_turnover",
        "labour_to_turnover",
        "rent_to_turnover",
        "motor_vehicle_to_turnover",
    ];
    let data_dir = root().join("data");
    let mut paths: Vec<PathBuf> = std::fs::read_dir(&data_dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("benchmarks-") && name.ends_with(".json"))
        })
        .collect();
    paths.sort();

    let mut expected = Vec::new();
    for path in paths {
        let data: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let file_name = path.file_name().unwrap().to_str().unwrap();
        let pages_path = path.with_file_name(format!("other-{file_name}"));
        let mut pages: BTreeMap<String, Value> = BTreeMap::new();
        if pages_path.is_file() {
            let pages_doc: Value =
                serde_json::from_str(&std::fs::read_to_string(&pages_path).unwrap()).unwrap();
            for entry in json_field(&pages_doc, "business_types").as_array().unwrap() {
                pages.insert(
                    json_field(entry, "name").as_str().unwrap().to_owned(),
                    entry.clone(),
                );
            }
        }
        let year = json_field(&data, "benchmark_year")
            .as_str()
            .unwrap()
            .to_owned();
        let source_sha = json_field(json_field(&data, "source"), "sha256")
            .as_str()
            .unwrap()
            .to_owned();
        for business_type in json_field(&data, "business_types").as_array().unwrap() {
            let name = json_field(business_type, "name")
                .as_str()
                .unwrap()
                .to_owned();
            let key_ratio = json_field(business_type, "key_ratio")
                .as_str()
                .unwrap()
                .to_owned();
            let page = pages.get(&name);
            for (pos, band) in json_field(business_type, "turnover_bands")
                .as_array()
                .unwrap()
                .iter()
                .enumerate()
            {
                let page_band =
                    page.map(|p| &json_field(p, "turnover_bands").as_array().unwrap()[pos]);
                let from_page: Vec<&str> = page_keys
                    .iter()
                    .copied()
                    .filter(|key| page_band.is_some_and(|pb| !json_field(pb, key).is_null()))
                    .collect();
                let band_cos = json_field(band, "cost_of_sales_to_turnover");
                let cos = if !band_cos.is_null() {
                    band_cos
                } else {
                    page_band.map_or(&Value::Null, |pb| {
                        json_field(pb, "cost_of_sales_to_turnover")
                    })
                };
                let (cos_min, cos_max) = decimal_pair(cos);
                let (te_min, te_max) = decimal_pair(json_field(band, "total_expenses_to_turnover"));
                let (labour_min, labour_max) = page_band.map_or((None, None), |pb| {
                    decimal_pair(json_field(pb, "labour_to_turnover"))
                });
                let (rent_min, rent_max) = page_band.map_or((None, None), |pb| {
                    decimal_pair(json_field(pb, "rent_to_turnover"))
                });
                let (mv_min, mv_max) = page_band.map_or((None, None), |pb| {
                    decimal_pair(json_field(pb, "motor_vehicle_to_turnover"))
                });
                let turnover_to = json_field(band, "turnover_to").as_str().map(Decimal::parse);
                let page_ranges = (!from_page.is_empty()).then(|| from_page.join(" "));
                let text_sha256 = (!from_page.is_empty()).then(|| {
                    json_field(page.unwrap(), "text_sha256")
                        .as_str()
                        .unwrap()
                        .to_owned()
                });
                expected.push(BenchmarkRow {
                    year: Some(year.clone()),
                    name: Some(name.clone()),
                    key_ratio: Some(key_ratio.clone()),
                    band: Some(json_field(band, "band").as_str().unwrap().to_owned()),
                    turnover_from: Some(Decimal::parse(
                        json_field(band, "turnover_from").as_str().unwrap(),
                    )),
                    turnover_to,
                    cos_min,
                    cos_max,
                    te_min,
                    te_max,
                    source_sha256: Some(source_sha.clone()),
                    labour_min,
                    labour_max,
                    rent_min,
                    rent_max,
                    mv_min,
                    mv_max,
                    page_ranges,
                    text_sha256,
                });
            }
        }
    }
    expected
}

#[test]
fn workbook_is_macro_free_and_carries_no_build_path() {
    let book = open_workbook();
    assert_clean_workbook(&book, &SHEETS, &[]);
}

#[test]
fn table_formulas_fill_down_when_rows_are_pasted() {
    let book = open_workbook();
    super::xlsx::assert_calculated_columns(&book, &["Bucket", "Guard", "Key"]);
}

#[test]
fn cached_values_were_calculated_by_desktop_excel() {
    let book = open_workbook();
    let sources = book.sheet("Sources & Version");
    assert_eq!(opt_str(sources.at("B2")), Some(WORKBOOK_ENGINE_VERSION));
    assert!(str_or_empty(sources.at("B3")).starts_with("Excel "));
    let checks = book.sheet("Review Checks");
    assert_eq!(opt_str(checks.at("B12")), Some("REVIEW"));
    for row in 2..12 {
        assert_eq!(opt_str(checks.cell(row, 2)), Some("PASS"), "row {row}");
    }
    assert_eq!(opt_str(checks.at("B13")), Some("REVIEW"));
    assert_eq!(opt_str(book.sheet("Start Here").at("A11")), Some("REVIEW"));
}

#[test]
fn bakery_results_match_the_engine() {
    let book = open_workbook();
    let comparison = bakery_comparison();
    let results = book.sheet("Results");
    assert_eq!(
        as_decimal(results.at("B8")),
        Some(Decimal::parse(
            json_field(&comparison, "turnover").as_str().unwrap()
        ))
    );
    assert_eq!(
        opt_str(results.at("B9")),
        json_field(json_field(&comparison, "turnover_band"), "label").as_str()
    );
    for (idx, entry) in json_field(&comparison, "ratios")
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
    {
        let row = idx + 2;
        let key = json_field(entry, "ratio").as_str().unwrap();
        assert_eq!(opt_str(results.cell(row, 1)), Some(key));
        let actual = as_decimal(results.cell(row, 3)).unwrap().quantize_4dp();
        assert_eq!(
            actual,
            Decimal::parse(json_field(entry, "value").as_str().unwrap()),
            "{key}"
        );
        assert_eq!(
            opt_str(results.cell(row, 6)),
            json_field(entry, "status").as_str(),
            "{key}"
        );
        assert_eq!(
            opt_str(results.cell(row, 7)) == Some("key"),
            json_field(entry, "is_key_ratio").as_bool().unwrap(),
            "{key}"
        );
        if let Some(min) = json_field(entry, "benchmark_min").as_str() {
            let max = json_field(entry, "benchmark_max").as_str().unwrap();
            assert_eq!(as_decimal(results.cell(row, 4)), Some(Decimal::parse(min)));
            assert_eq!(as_decimal(results.cell(row, 5)), Some(Decimal::parse(max)));
        }
        assert_eq!(
            opt_str(results.cell(row, 8)),
            json_field(entry, "benchmark_source").as_str(),
            "{key}"
        );
    }
}

#[test]
fn benchmark_table_matches_the_shipped_data() {
    let book = open_workbook();
    let expected = expected_benchmark_rows();
    let ws = book.sheet("Benchmarks");
    let mut rows = Vec::new();
    for row in 2..=ws.max_row() {
        if opt_str(ws.cell(row, 1)).is_none() {
            continue;
        }
        let s = |col: usize| opt_str(ws.cell(row, col)).map(str::to_owned);
        let d = |col: usize| as_decimal(ws.cell(row, col));
        rows.push(BenchmarkRow {
            year: s(1),
            name: s(2),
            key_ratio: s(3),
            band: s(4),
            turnover_from: d(6),
            turnover_to: d(8),
            cos_min: d(9),
            cos_max: d(10),
            te_min: d(11),
            te_max: d(12),
            source_sha256: s(14),
            labour_min: d(15),
            labour_max: d(16),
            rent_min: d(17),
            rent_max: d(18),
            mv_min: d(19),
            mv_max: d(20),
            page_ranges: s(21),
            text_sha256: s(22),
        });
    }
    assert_eq!(rows.len(), expected.len());
    for (index, (got, want)) in rows.iter().zip(&expected).enumerate() {
        assert_eq!(got, want, "row {}", index + 2);
    }
}

#[test]
fn account_columns_are_text_so_pasted_formulas_stay_inert() {
    let book = open_workbook();
    let pnl = book.sheet("P&L Import");
    let mapping = book.sheet("Mapping");
    assert_eq!(pnl.at("A2").unwrap().number_format, "@");
    assert_eq!(mapping.at("A2").unwrap().number_format, "@");
    let guard = pnl.at("D2").unwrap().formula.as_deref().unwrap();
    assert!(guard.contains("ISFORMULA("), "{guard}");
    assert!(!pnl.is_protected(), "pasting extends the table");
    assert!(book.sheet("Calculation").is_protected());
}
