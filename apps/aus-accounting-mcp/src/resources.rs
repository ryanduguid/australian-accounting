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
        "aus-accounting://scope" => {
            value["review_tools"]["get_bas_preparation_checklist"] =
                crate::contracts::tool("get_bas_preparation_checklist").unwrap()["description"]
                    .clone();
            value["review_tools"]["calculate_business_days"] =
                crate::contracts::tool("calculate_business_days").unwrap()["description"].clone();
            value["review_tools"]["calculate_part_ivc_objection_deadline"] =
                crate::contracts::tool("calculate_part_ivc_objection_deadline").unwrap()
                    ["description"]
                    .clone();
            value["review_tools"]["score_pcg_2021_4_risk"] =
                crate::contracts::tool("score_pcg_2021_4_risk").unwrap()["description"].clone();
            value["calculation_worksheets"] = crate::adapters::tax::advertised_worksheets()?;
            for name in RETRIEVAL_FOLDERS {
                let configured = std::env::var_os(name)
                    .filter(|s| !s.is_empty())
                    .is_some_and(|p| std::path::Path::new(&p).is_dir());
                value["retrieval_folders_configured"][name] = json!(configured);
            }
        }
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

fn disclaimer(value: Value) -> Result<Value, String> {
    // Python lists its installed engine's worksheet scopes; these are the linked
    // engine's, as the scope resource serves them.
    let catalogue = crate::adapters::tax::advertised_worksheets()?;
    let heading = "# australian-tax-calculators\n\n";
    let text = value.as_str().unwrap();
    let (head, rest) = text.split_once(heading).ok_or("disclaimer")?;
    let (section, tail) = rest.split_once("\n\n# gst-review").ok_or("disclaimer")?;
    let scopes = section
        .split('\n')
        .map(|line| worksheet_scope(line, &catalogue))
        .collect::<Result<Vec<_>, String>>()?;
    Ok(json!(format!(
        "{head}{heading}{}\n\n# gst-review{tail}",
        scopes.join("\n")
    )))
}

fn worksheet_scope(line: &str, catalogue: &Value) -> Result<String, String> {
    let kind = line.split_once(": ").ok_or("disclaimer scope")?.0;
    let scope = catalogue[kind]["scope"]
        .as_str()
        .ok_or("disclaimer scope")?;
    Ok(format!("{kind}: {scope}"))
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
    fn a_disclaimer_scope_line_that_names_no_served_kind_is_refused() {
        for line in ["no colon here", "unknown_kind: its scope"] {
            let text = format!("# australian-tax-calculators\n\n{line}\n\n# gst-review");
            assert_eq!(
                disclaimer(json!(text)).unwrap_err(),
                "disclaimer scope",
                "{line}"
            );
        }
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
