// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Policy is embedded; mutable engine metadata comes from the linked engines.
use ato_benchmark_compare::{
    dataset::{self, DataDir},
    report,
};
use payday_super_checker::{calendar, rates};
use serde_json::{Value, json};
use std::sync::LazyLock;

static POLICY: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../data/resource-policy.v1.json")).unwrap()
});
pub const RETRIEVAL_FOLDERS: [&str; 3] = [
    "AUS_ACCOUNTING_LIBRARY_ROOT",
    "AUS_ACCOUNTING_CORPUS_ROOT",
    "AUS_ACCOUNTING_RULINGS_ROOT",
];

pub fn read(uri: &str) -> Result<Value, String> {
    let mut value = POLICY
        .get(uri)
        .ok_or_else(|| format!("Unknown resource: {uri}"))?
        .clone();
    match uri {
        "aus-accounting://scope" => configure_scope(&mut value),
        "aus-accounting://disclaimer" => value = disclaimer(value)?,
        "aus-accounting://component-versions" => {
            value["server"]["version"] = json!(crate::VERSION);
            value["engines"] = json!([
                {"distribution":"ato-benchmark-compare","version":ato_benchmark_compare::VERSION},
                {"distribution":"div7a-loan-review","version":div7a_loan_review::VERSION},
                {"distribution":"payday-super-checker","version":payday_super_checker::VERSION},
                {"distribution":"australian-tax-calculators","version":australian_tax_calculators::engine::VERSION},
                {"distribution":"gst-review","version":gst_review::VERSION},
                {"distribution":"lodgment-calendar","version":lodgment_calendar::VERSION}]);
        }
        "aus-accounting://benchmark-dataset-years" => {
            benchmark_years(&mut value, &DataDir::Shipped)?;
        }
        "aus-accounting://payday-coverage" => {
            let calendar = calendar::load_calendar(None).map_err(|e| e.message())?;
            let gic = rates::load_gic().map_err(|e| e.message())?;
            value["engine_version"] = json!(payday_super_checker::VERSION);
            value["law_content_date"] = json!(payday_super_checker::LAW_CONTENT_DATE);
            value["calendar"] = json!({"verified_from":calendar.verified_from.isoformat(),"verified_until":calendar.verified_until.isoformat(),"coverage_until":calendar.coverage_until.isoformat()});
            value["gic"]["known_until"] = json!(gic.last_known().isoformat());
            value["gic"]["provenance"] = json!(gic.provenance());
        }
        _ => {}
    }
    Ok(value)
}

fn configure_scope(value: &mut Value) {
    let reviews = &mut value["review_tools"];
    reviews["itr_label"] = json!(
        "Find a sourced individual return destination by income year, channel and item. Keep unmapped destinations open."
    );
    reviews["validate_bsb_format"] = json!(
        "Test a BSB's 6 digit format; proves no institution, branch or account, and holds no BSB directory."
    );
    reviews["validate_account_number_format"] = json!(
        "Test a bank account number against the 9 character BECS field; proves no account, payee or BSB match."
    );
    for name in [
        "get_bas_preparation_checklist",
        "calculate_business_days",
        "calculate_part_ivc_objection_deadline",
        "score_pcg_2021_4_risk",
    ] {
        reviews[name] = crate::contracts::tool(name).unwrap()["description"].clone();
    }
    value["calculation_worksheets"] = crate::adapters::tax::WORKSHEETS.clone();
    for name in RETRIEVAL_FOLDERS {
        let configured = std::env::var_os(name)
            .filter(|s| !s.is_empty())
            .is_some_and(|p| std::path::Path::new(&p).is_dir());
        value["retrieval_folders_configured"][name] = json!(configured);
    }
}

fn disclaimer(value: Value) -> Result<Value, String> {
    let (head, tail) = value
        .as_str()
        .unwrap()
        .split_once("{worksheet_scopes}")
        .ok_or("disclaimer")?;
    let scopes = crate::adapters::tax::WORKSHEETS
        .as_object()
        .unwrap()
        .iter()
        .map(|(kind, entry)| format!("{kind}: {}", entry["scope"].as_str().unwrap()))
        .collect::<Vec<_>>()
        .join("\n");
    Ok(json!(format!("{head}{scopes}{tail}")))
}

fn benchmark_years(value: &mut Value, dir: &DataDir) -> Result<(), String> {
    let years = dataset::available_years(dir);
    value["engine_version"] = json!(ato_benchmark_compare::VERSION);
    value["latest_benchmark_year"] = json!(years.last());
    value["datasets"] = Value::Array(
        years
            .iter()
            .map(|year| {
                let data = dataset::load(Some(year), dir).map_err(|e| e.to_string())?;
                Ok(json!({"benchmark_year":data.year,"business_types":data.business_types.len(),"source":report::raw_json(&data.source)}))
            })
            .collect::<Result<_, String>>()?,
    );
    Ok(())
}

pub fn result(uri: &str) -> Result<Value, String> {
    let value = read(uri)?;
    let metadata = crate::contracts::CATALOGUE["resources"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["uri"] == uri)
        .unwrap();
    let text = if value.is_string() {
        value.as_str().unwrap().to_string()
    } else {
        serde_json::to_string_pretty(&value).unwrap()
    };
    Ok(json!({"contents":[{"uri":uri,"mimeType":metadata["mimeType"],"text":text}]}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn disclaimer_requires_the_worksheet_placeholder() {
        assert_eq!(disclaimer(json!("missing")).unwrap_err(), "disclaimer");
    }

    #[test]
    fn a_benchmark_file_that_does_not_load_fails_the_years_resource() {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join("scratch")
            .join(format!("resources-benchmarks-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("benchmarks-2025-26.json"), "{}").unwrap();
        let path = ato_benchmark_compare::py::PyPath::new(dir.to_str().unwrap());
        let error = benchmark_years(&mut json!({}), &DataDir::Path(&path)).unwrap_err();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(error.contains("benchmarks-2025-26.json"), "{error}");
        assert!(
            error.ends_with(": schema version None is not supported by this release (expected 1)"),
            "{error}"
        );
    }
}
