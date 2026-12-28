// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use super::*;
use std::path::PathBuf;

fn evaluate_live(kind: &str, facts: &Value) -> Result<Value, String> {
    let mut engine_facts = facts.clone();
    engine_facts.as_object_mut().unwrap().shift_remove("kind");
    let direct = australian_tax_calculators::api::evaluate(&kind.replace('_', "-"), &engine_facts);
    let adapted = crate::adapters::tax::calculate(&json!({"facts": facts}));
    assert_eq!(direct.is_ok(), adapted.is_ok());
    if let (Ok(d), Ok(a)) = (&direct, &adapted) {
        assert_eq!(d, a);
    }
    direct
}

#[test]
fn disclaimer_requires_the_worksheet_placeholder() {
    assert_eq!(
        render_policy_value(
            "aus-accounting://disclaimer",
            json!("missing"),
            &DataDir::Shipped,
            None,
        )
        .unwrap_err(),
        "disclaimer"
    );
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
    let error = render_policy_value(
        "aus-accounting://benchmark-dataset-years",
        json!({}),
        &DataDir::Path(&path),
        None,
    )
    .unwrap_err();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(error.contains("benchmarks-2025-26.json"), "{error}");
    assert!(
        error.ends_with(": schema version None is not supported by this release (expected 1)"),
        "{error}"
    );
}

#[test]
fn a_missing_calendar_override_fails_payday_coverage() {
    let err = render_policy_value(
        "aus-accounting://payday-coverage",
        json!({}),
        &DataDir::Shipped,
        Some("nonexistent-calendar.json"),
    )
    .unwrap_err();
    assert!(!err.is_empty());
}

#[test]
fn all_policy_resources_resolve_with_declared_mime_types() {
    for (uri, mime) in [
        ("aus-accounting://scope", "application/json"),
        ("aus-accounting://disclaimer", "text/markdown"),
        ("aus-accounting://div7a-scope", "text/markdown"),
        (
            "aus-accounting://benchmark-dataset-years",
            "application/json",
        ),
        ("aus-accounting://component-versions", "application/json"),
        ("aus-accounting://payday-coverage", "application/json"),
    ] {
        let payload = result(uri).unwrap();
        assert_eq!(payload["contents"][0]["uri"], uri);
        assert_eq!(payload["contents"][0]["mimeType"], mime);
        assert!(!payload["contents"][0]["text"].as_str().unwrap().is_empty());
    }
}

#[test]
fn resource_templates_advertise_rate_and_worksheet_schema_uris() {
    let listed_templates = templates();
    let listed = listed_templates.as_array().unwrap();
    assert_eq!(listed.len(), 2);
    assert_eq!(listed[0]["uriTemplate"], "aus-accounting://rates/{id}");
    assert_eq!(listed[0]["mimeType"], "application/json");
    assert_eq!(
        listed[1]["uriTemplate"],
        "aus-accounting://worksheets/{kind}/schema"
    );
    assert_eq!(listed[1]["mimeType"], "application/schema+json");
}

#[test]
fn rate_index_and_every_rate_record_resource_match_bundled_records() {
    let rates_res = result("aus-accounting://rates").unwrap();
    assert_eq!(rates_res["contents"][0]["uri"], "aus-accounting://rates");
    assert_eq!(rates_res["contents"][0]["mimeType"], "application/json");
    let index: Value =
        serde_json::from_str(rates_res["contents"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(index["bundled_data"], true);
    assert_eq!(index["live_lookup"], false);
    assert_eq!(index["currency"], "NOT_ESTABLISHED");
    let entries = index["rates"].as_array().unwrap();
    assert_eq!(
        entries.len(),
        crate::adapters::reviewed_rates::ENTRIES.len()
    );
    assert_eq!(index["count"], entries.len());

    for entry in entries {
        let id = entry["id"].as_str().unwrap();
        let uri = entry["uri"].as_str().unwrap();
        assert_eq!(uri, format!("aus-accounting://rates/{id}"));
        let item = result(uri).unwrap();
        assert_eq!(item["contents"][0]["uri"], uri);
        assert_eq!(item["contents"][0]["mimeType"], "application/json");
        let payload: Value =
            serde_json::from_str(item["contents"][0]["text"].as_str().unwrap()).unwrap();
        assert_eq!(payload["uri"], uri);
        assert_eq!(
            payload["record"],
            crate::adapters::reviewed_rates::RECORDS[id]
        );
    }
}

#[test]
fn worksheet_index_and_every_schema_are_typed_and_validate_examples() {
    let ws_res = result("aus-accounting://worksheets").unwrap();
    assert_eq!(ws_res["contents"][0]["uri"], "aus-accounting://worksheets");
    assert_eq!(ws_res["contents"][0]["mimeType"], "application/json");
    let index: Value =
        serde_json::from_str(ws_res["contents"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(index["engine"], "australian-tax-calculators");
    let entries = index["worksheets"].as_array().unwrap();
    let catalogue = crate::adapters::tax::WORKSHEETS.as_object().unwrap();
    assert_eq!(entries.len(), catalogue.len());
    assert_eq!(index["count"], catalogue.len());

    for entry in entries {
        let kind = entry["kind"].as_str().unwrap();
        let uri = entry["uri"].as_str().unwrap();
        assert_eq!(uri, format!("aus-accounting://worksheets/{kind}/schema"));
        let item = result(uri).unwrap();
        assert_eq!(item["contents"][0]["mimeType"], "application/schema+json");
        let text = item["contents"][0]["text"].as_str().unwrap();
        assert!(!text.contains("\"$ref\""), "{kind} must be self-contained");
        let schema: Value = serde_json::from_str(text).unwrap();
        assert_eq!(schema["$id"], uri);
        assert_eq!(schema["additionalProperties"], false);
        for (field, prop) in schema["properties"].as_object().unwrap() {
            assert!(prop.get("type").is_some(), "{kind}.{field} missing type");
        }
        let example = &catalogue[kind]["example"]["facts"];
        assert_eq!(
            crate::contracts::validate_schema(&schema, example),
            Ok(()),
            "{kind}"
        );
    }
}

#[test]
fn worksheet_schemas_reject_wrong_types_and_out_of_range_values() {
    let check_err = |kind: &str, key: &str, val: Value| -> String {
        let schema = read(&format!("aus-accounting://worksheets/{kind}/schema")).unwrap();
        let mut facts = crate::adapters::tax::WORKSHEETS[kind]["example"]["facts"].clone();
        facts[key] = val;
        crate::contracts::validate_schema(&schema, &facts)
            .expect_err(&format!("{kind}.{key} must reject invalid value"))
    };
    check_err("gst", "unexpected_field", json!(true));
    check_err("gst", "scope_confirmed", json!(false));
    check_err("depreciation", "effective_life", json!(4));
    check_err(
        "residential_vacancy_fee",
        "residentially_occupied_days",
        json!("180"),
    );
    check_err("payg_withholding", "scale", json!(7));
    check_err("payg_withholding", "pay_period", json!("annual"));
    check_err("study_loan_withholding", "scale", json!(4));
    check_err("quarterly_sg", "quarter", json!(5));
    check_err("fbt_instalment", "quarter", json!(0));
    let date_err = check_err(
        "residential_vacancy_fee",
        "vacancy_year_start",
        json!("not-a-date"),
    );
    assert!(
        date_err.contains("date"),
        "expected date-format error, got: {date_err}"
    );
    check_err("payroll_tax", "jurisdiction", json!("nz"));
}

#[test]
fn nullable_worksheet_properties_and_period_dedup_match_engine_contracts() {
    let nsw = read("aus-accounting://worksheets/non_resident_withholding/schema").unwrap();
    assert_eq!(
        nsw["properties"]["treaty_rate"]["type"],
        json!(["string", "null"])
    );
    let franking = read("aus-accounting://worksheets/franking_account/schema").unwrap();
    assert_eq!(
        franking["properties"]["last_benchmark"]["type"],
        json!(["object", "null"])
    );
    assert_eq!(
        worksheet_schema::period_argument_enums(&json!({
            "supported_periods": [
                {"arguments": {"year": "2026-27"}},
                {"arguments": {"year": "2026-27"}}
            ]
        }))["year"],
        vec![json!("2026-27")]
    );
}

#[test]
fn unused_leave_payment_scale_4_matches_schema_and_live_engine() {
    let schema = read("aus-accounting://worksheets/unused_leave_payment/schema").unwrap();
    assert_eq!(
        schema["properties"]["scale"]["enum"],
        json!([1, 2, 3, 4, 5, 6])
    );
    for other in ["study_loan_withholding", "schedule_5_method_a"] {
        let other_schema = read(&format!("aus-accounting://worksheets/{other}/schema")).unwrap();
        assert_eq!(
            other_schema["properties"]["scale"]["enum"],
            json!([1, 2, 3, 5, 6])
        );
    }
    let mut facts =
        crate::adapters::tax::WORKSHEETS["unused_leave_payment"]["example"]["facts"].clone();
    facts["scale"] = json!(4);
    facts["foreign_resident"] = json!(false);
    assert_eq!(crate::contracts::validate_schema(&schema, &facts), Ok(()));
    let reply = evaluate_live("unused_leave_payment", &facts).unwrap();
    assert_eq!(reply["ok"], true);
}

#[test]
fn gst_credit_time_limit_tax_invoice_held_from_accepts_date_and_not_held() {
    let schema = read("aus-accounting://worksheets/gst_credit_time_limit/schema").unwrap();
    let mut facts =
        crate::adapters::tax::WORKSHEETS["gst_credit_time_limit"]["example"]["facts"].clone();
    facts["tax_invoice_held_from"] = json!("2025-10-01");
    assert_eq!(crate::contracts::validate_schema(&schema, &facts), Ok(()));

    facts["tax_invoice_held_from"] = json!("not_held");
    assert_eq!(crate::contracts::validate_schema(&schema, &facts), Ok(()));
    let reply = evaluate_live("gst_credit_time_limit", &facts).unwrap();
    assert_eq!(reply["ok"], true);

    facts["tax_invoice_held_from"] = json!("not-a-date");
    assert!(crate::contracts::validate_schema(&schema, &facts).is_err());
}

#[test]
fn contribution_caps_accepts_earlier_contributions_without_unused_cap() {
    let schema = read("aus-accounting://worksheets/contribution_caps/schema").unwrap();
    let example = &crate::adapters::tax::WORKSHEETS["contribution_caps"]["example"]["facts"];
    let mut facts = example.clone();
    let start_year: i32 = facts["year"].as_str().unwrap()[..4].parse().unwrap();
    let earlier: Vec<Value> = ((start_year - 5)..start_year)
        .map(|y| {
            json!({
                "year": format!("{y}-{:02}", (y + 1) % 100),
                "concessional_contributions": "20000.00",
            })
        })
        .collect();
    facts
        .as_object_mut()
        .unwrap()
        .shift_remove("unused_concessional_cap");
    assert!(crate::contracts::validate_schema(&schema, &facts).is_err());

    facts["earlier_concessional_contributions"] = Value::Array(earlier);
    assert!(crate::contracts::validate_schema(&schema, &facts).is_err());
    assert!(evaluate_live("contribution_caps", &facts).is_err());

    facts["defined_benefit_interest"] = json!(false);
    assert_eq!(crate::contracts::validate_schema(&schema, &facts), Ok(()));
    let reply = evaluate_live("contribution_caps", &facts).unwrap();
    assert_eq!(reply["ok"], true);

    facts["unused_concessional_cap"] = json!("15000.00");
    assert!(crate::contracts::validate_schema(&schema, &facts).is_err());
    assert!(evaluate_live("contribution_caps", &facts).is_err());

    let mut unused_plus_dbi = example.clone();
    unused_plus_dbi["defined_benefit_interest"] = json!(false);
    assert!(crate::contracts::validate_schema(&schema, &unused_plus_dbi).is_err());
    assert!(evaluate_live("contribution_caps", &unused_plus_dbi).is_err());
}

fn car_parking_spaces_facts(year_ended: &Value) -> Value {
    json!({
        "kind": "fbt_car_parking",
        "year_ended": year_ended,
        "scope_confirmed": true,
        "method": "spaces",
        "space_groups": [{
            "first_business_day_fee": "18.00",
            "daily_rate_amount": "18.00",
            "availability_days": 365,
            "spaces": 10
        }],
        "employees_at_start": 10,
        "employees_at_end": 10,
        "eligible_spaces_at_start": 10,
        "eligible_spaces_at_end": 10,
        "employee_contribution": "0.00"
    })
}

#[test]
fn fbt_car_parking_spaces_omits_top_level_first_business_day_fee() {
    let schema = read("aus-accounting://worksheets/fbt_car_parking/schema").unwrap();
    let example = &crate::adapters::tax::WORKSHEETS["fbt_car_parking"]["example"]["facts"];
    let spaces = car_parking_spaces_facts(&example["year_ended"]);
    assert_eq!(crate::contracts::validate_schema(&schema, &spaces), Ok(()));
    let reply = evaluate_live("fbt_car_parking", &spaces).unwrap();
    assert_eq!(reply["ok"], true);

    for field in [
        "space_groups",
        "employees_at_start",
        "employees_at_end",
        "eligible_spaces_at_start",
        "eligible_spaces_at_end",
        "employee_contribution",
    ] {
        let mut missing = spaces.clone();
        missing.as_object_mut().unwrap().shift_remove(field);
        assert!(crate::contracts::validate_schema(&schema, &missing).is_err());
        assert!(evaluate_live("fbt_car_parking", &missing).is_err());
    }
}

#[test]
fn fbt_car_parking_enforces_method_exclusive_fields() {
    let schema = read("aus-accounting://worksheets/fbt_car_parking/schema").unwrap();
    let example = &crate::adapters::tax::WORKSHEETS["fbt_car_parking"]["example"]["facts"];
    let mut spaces_with_fee = car_parking_spaces_facts(&example["year_ended"]);
    spaces_with_fee["first_business_day_fee"] = json!("18.00");
    assert!(crate::contracts::validate_schema(&schema, &spaces_with_fee).is_err());
    assert!(evaluate_live("fbt_car_parking", &spaces_with_fee).is_err());

    let mut non_spaces = example.clone();
    non_spaces
        .as_object_mut()
        .unwrap()
        .shift_remove("first_business_day_fee");
    assert!(crate::contracts::validate_schema(&schema, &non_spaces).is_err());
    assert!(evaluate_live("fbt_car_parking", &non_spaces).is_err());

    for (field, val) in [
        ("space_groups", json!([])),
        ("employees_at_start", json!(1)),
        ("employees_at_end", json!(1)),
        ("eligible_spaces_at_start", json!(1)),
        ("eligible_spaces_at_end", json!(1)),
    ] {
        let mut mixed = example.clone();
        mixed[field] = val;
        assert!(crate::contracts::validate_schema(&schema, &mixed).is_err());
        assert!(evaluate_live("fbt_car_parking", &mixed).is_err());
    }
}

#[test]
fn malicious_and_invalid_resource_uris_are_rejected_without_panic() {
    let oversized = format!("aus-accounting://rates/{}", "a".repeat(MAX_URI_LEN));
    let invalid_uris = [
        oversized.as_str(),
        "",
        "http://example.com/rates",
        "https://duguid.com.au/mcp",
        "file:///etc/passwd",
        "AUS-ACCOUNTING://scope",
        "aus-accounting://",
        "aus-accounting://evil-authority",
        "aus-accounting://evil.example/rates",
        "aus-accounting://other/foo",
        "aus-accounting://scope/extra",
        "aus-accounting://rates/",
        "aus-accounting://rates/--",
        "aus-accounting://rates/-bad",
        "aus-accounting://rates/bad-",
        "aus-accounting://rates/bad--id",
        "aus-accounting://rates/..",
        "aus-accounting://rates/../scope",
        "aus-accounting://rates/%2e%2e/scope",
        "aus-accounting://rates/concessional-cap-2026-27%00",
        "aus-accounting://rates\\concessional-cap-2026-27",
        "aus-accounting://user@rates/concessional-cap-2026-27",
        "aus-accounting://rates:443/concessional-cap-2026-27",
        "aus-accounting://rates/concessional-cap-2026-27#frag",
        "aus-accounting://rates/concessional-cap-2026-27?as_at=2026-07-01",
        "aus-accounting://rates/concessional-cap-2026-27/extra",
        "aus-accounting://rates//concessional-cap-2026-27",
        "aus-accounting://worksheets/gst",
        "aus-accounting://worksheets/gst/other",
        "aus-accounting://worksheets/gst/schema/extra",
        "aus-accounting://worksheets/../gst/schema",
        "aus-accounting://worksheets//schema",
    ];
    for uri in invalid_uris {
        assert!(
            matches!(result(uri), Err(ResourceError::InvalidUri(_))),
            "expected InvalidUri for {uri:?}"
        );
        assert!(read(uri).is_err(), "read() must reject {uri:?}");
    }
}

#[test]
fn missing_well_formed_resource_uris_return_not_found() {
    for missing in [
        "aus-accounting://unknown",
        "aus-accounting://rates/no-such-rate",
        "aus-accounting://worksheets/no_such_kind/schema",
    ] {
        let expected = format!("Unknown resource: {missing}");
        assert!(matches!(
            result(missing),
            Err(ResourceError::NotFound(msg)) if msg == expected
        ));
        assert_eq!(read(missing).unwrap_err(), expected);
    }
    for (err, msg) in [
        (ResourceError::InvalidUri("a".into()), "a"),
        (ResourceError::NotFound("b".into()), "b"),
        (ResourceError::Internal("c".into()), "c"),
    ] {
        assert!(!format!("{err:?}").is_empty());
        assert_eq!(error_message(err), msg);
    }
}

#[test]
fn rate_id_extractor_decodes_json_escapes_and_rejects_bad_ids() {
    use super::rate_records_build::extract_id;

    assert_eq!(extract_id(r#"{"id":"a\u002db"}"#).as_deref(), Ok("a-b"));
    assert_eq!(
        extract_id(r#"{"nested":{"id":"ignored"},"id":"top-level"}"#).as_deref(),
        Ok("top-level")
    );
    for bad in [
        "{not json",
        r#"{"nested":{"id":"only-nested"}}"#,
        r#"{"id":123}"#,
        r#"{"id":""}"#,
        r#"{"id":"-lead"}"#,
        r#"{"id":"trail-"}"#,
        r#"{"id":"double--dash"}"#,
        r#"{"id":"Upper"}"#,
    ] {
        assert!(extract_id(bad).is_err(), "must reject {bad}");
    }
}

#[test]
fn unique_canonical_rate_ids() {
    use std::{env, fs, path::Path, process::Command, time::SystemTime};

    // Give the build step its own Cargo paths without changing the test runner's environment.
    const CHILD: &str = "MCP_RATE_RECORDS_BUILD_TEST";
    const TEST: &str = "resources::tests::unique_canonical_rate_ids";
    if env::var_os(CHILD).is_some() {
        rate_records_build::embed(Path::new("records"));
        return;
    }

    let stamp = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = env::temp_dir().join(format!("mcp-rates-{}-{stamp}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let records = root.join("records");
    fs::create_dir(&records).unwrap();
    fs::write(records.join("a.json"), r#"{"id":"zeta"}"#).unwrap();
    fs::write(records.join("b.json"), r#"{"id":"alpha"}"#).unwrap();
    fs::write(records.join("notes.txt"), "not a rate").unwrap();

    let mut run = Command::new(env::current_exe().unwrap());
    run.args(["--exact", TEST, "--nocapture"])
        .current_dir(&root)
        .env(CHILD, "1")
        .env("CARGO_MANIFEST_DIR", &root)
        .env("OUT_DIR", &root);
    let result = run.output().unwrap();
    assert!(result.status.success(), "{result:?}");
    let output = root.join("rate_records.rs");
    let first = fs::read_to_string(&output).unwrap();
    let path = root.display().to_string().replace('\\', "/");
    assert_eq!(
        first,
        format!(
            r#"&[
    ("alpha", "aus-accounting://rates/alpha", include_str!("{path}/records/b.json")),
    ("zeta", "aus-accounting://rates/zeta", include_str!("{path}/records/a.json")),
]
"#
        )
    );

    for (record, error) in [
        (r#"{"id":"alpha"}"#, "duplicate canonical rate record id"),
        (r#"{"id":"invalid id"}"#, "invalid canonical rate record id"),
    ] {
        fs::write(records.join("a.json"), record).unwrap();
        let failed = run.output().unwrap();
        assert!(!failed.status.success());
        assert!(String::from_utf8_lossy(&failed.stderr).contains(error));
        assert_eq!(fs::read_to_string(&output).unwrap(), first);
    }
    fs::remove_dir_all(root).unwrap();
}
