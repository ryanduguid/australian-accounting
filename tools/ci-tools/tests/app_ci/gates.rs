// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use super::*;

fn reject_bad_jobs(apps: &[String], app_jobs: &[&str], select_job: &str, success: &Value) {
    for name in success.as_object().unwrap().keys() {
        let expected = &success[name]["result"];
        for bad in [
            json!("failure"),
            json!("cancelled"),
            json!("skipped"),
            json!("success"),
            json!("unknown"),
            Value::Null,
        ] {
            if &bad == expected {
                continue;
            }
            let mut changed = success.clone();
            changed[name]["result"] = bad;
            assert!(
                check_results(&changed, "pull_request", apps).is_err(),
                "{apps:?} {name}"
            );
        }
        for malformed in [Value::Null, json!([]), json!("success"), json!({})] {
            let mut changed = success.clone();
            changed[name] = malformed;
            assert!(check_results(&changed, "pull_request", apps).is_err());
        }
        if app_jobs.contains(&name.as_str()) || name == select_job {
            let mut changed = success.clone();
            changed.as_object_mut().unwrap().shift_remove(name);
            assert!(check_results(&changed, "pull_request", apps).is_err());
        }
    }
}

fn reject_bad_selection(apps: &[String], select_job: &str, success: &Value) {
    for invalid in [
        Value::Null,
        json!(true),
        json!(false),
        json!("TRUE"),
        json!("false "),
        json!(""),
        json!([]),
        json!({}),
    ] {
        let mut changed = success.clone();
        changed[select_job]["outputs"]["run"] = invalid;
        assert_eq!(
            check_results(&changed, "pull_request", apps),
            Err(Stop::Exit("Invalid application selection".into()))
        );
    }
    for malformed in [Value::Null, json!([]), json!("true"), json!({})] {
        let mut changed = success.clone();
        changed[select_job]["outputs"] = malformed;
        assert!(check_results(&changed, "pull_request", apps).is_err());
    }
}

#[test]
fn gate_truth_table_and_every_malformed_or_unsuccessful_job() {
    for (app, app_jobs) in SELECTED_JOBS {
        let apps = strings(&[app]);
        let select_job = selector(app);
        for (selection, result) in [("true", "success"), ("false", "skipped")] {
            let mut success = serde_json::Map::new();
            for name in app_jobs {
                success.insert((*name).into(), json!({"result": result}));
            }
            if app == app_ci::MCP {
                success.insert("test".into(), json!({"result": "success"}));
            }
            let mut outputs = json!({"run": selection});
            if app == "crates" {
                outputs["parity-run"] = json!(selection);
            }
            success.insert(
                select_job.into(),
                json!({"result": "success", "outputs": outputs}),
            );
            success.insert("packages".into(), json!({"result": "success"}));
            success.insert("future".into(), json!({"result": "success"}));
            let success = Value::Object(success);
            assert_eq!(check_results(&success, "pull_request", &apps), Ok(()));
            reject_bad_jobs(&apps, app_jobs, select_job, &success);
            reject_bad_selection(&apps, select_job, &success);
            if selection == "false" {
                for event in ["push", "workflow_dispatch", ""] {
                    assert!(check_results(&success, event, &apps).is_err());
                }
            }
        }
        for malformed in [Value::Null, json!([]), json!("success"), json!({})] {
            assert!(check_results(&malformed, "pull_request", &apps).is_err());
        }
    }
}

#[test]
fn gate_messages_are_the_scripts() {
    let apps = strings(&[app_ci::MCP]);
    let check = |value: Value| check_results(&value, "pull_request", &apps).unwrap_err();
    assert_eq!(
        check(json!([])),
        Stop::Exit("Job results must be an object".into())
    );
    assert_eq!(
        check(json!({"changes": {"result": "failure"}})),
        Stop::Exit("Application selection did not succeed".into())
    );
    assert_eq!(
        check(json!({"changes": {"result": "success", "outputs": {"run": "true"}}})),
        Stop::Exit("Missing application job results".into())
    );
    // Failing jobs are named in the order the results give them.
    let found = check(json!({
        "zeta": {"result": "failure"}, "changes": {"result": "success", "outputs": {"run": "false"}},
        "test": {"result": "success"}, "lint": {"result": "success"}, "dependency-audit": {"result": "skipped"}, "alpha": 1
    }));
    assert_eq!(
        found,
        Stop::Exit("Jobs did not satisfy application selection: zeta, lint, alpha".into())
    );
}

#[test]
fn ci_yml_gate_holds_each_selection_to_its_own_jobs() {
    let both = strings(&[app_ci::MCP, "crates"]);
    for (app_run, crates_run, parity_run) in [
        ("true", "false", "false"),
        ("false", "true", "true"),
        ("false", "true", "false"),
        ("true", "true", "false"),
        ("false", "false", "false"),
    ] {
        let outcome = |on: &str| if on == "true" { "success" } else { "skipped" };
        let results = json!({
            "dependency-audit": {"result": outcome(app_run)}, "lint": {"result": outcome(app_run)}, "test": {"result": "success"},
            "rust": {"result": outcome(crates_run)}, "umbrella-parity": {"result": outcome(parity_run)},
            "changes": {"result": "success", "outputs": {"run": app_run}},
            "crates": {"result": "success", "outputs": {"run": crates_run, "parity-run": parity_run}},
            "packages": {"result": "success"},
        });
        assert_eq!(check_results(&results, "pull_request", &both), Ok(()));
        // A selection the gate is not told about leaves its skipped jobs failing.
        if crates_run == "false" || parity_run == "false" {
            assert!(check_results(&results, "pull_request", &strings(&[app_ci::MCP])).is_err());
        }
        if app_run == "false" {
            assert!(check_results(&results, "pull_request", &strings(&["crates"])).is_err());
        }
        for event in ["push", "workflow_dispatch"] {
            assert!(check_results(&results, event, &both).is_err());
        }
    }
    // Running parity when rust is skipped, or omitting or malforming parity-run, always fails.
    for bad_outputs in [
        json!({"run": "false", "parity-run": "true"}),
        json!({"run": "true"}),
        json!({"run": "true", "parity-run": "TRUE"}),
    ] {
        let bad = json!({"crates": {"result": "success", "outputs": bad_outputs}, "rust": {"result": "skipped"}, "umbrella-parity": {"result": "success"}});
        assert!(check_results(&bad, "pull_request", &strings(&["crates"])).is_err());
    }
}

#[test]
fn gate_cli_works_without_a_checkout_and_rejects_invalid_json() {
    let blank = TempDir::new().unwrap();
    for (app, app_jobs) in SELECTED_JOBS {
        let mut results = serde_json::Map::new();
        for name in app_jobs {
            results.insert((*name).into(), json!({"result": "skipped"}));
        }
        if app == app_ci::MCP {
            results.insert("test".into(), json!({"result": "success"}));
        }
        let mut outputs = json!({"run": "false"});
        if app == "crates" {
            outputs["parity-run"] = json!("false");
        }
        results.insert(
            selector(app).into(),
            json!({"result": "success", "outputs": outputs}),
        );
        let raw = Value::Object(results).to_string();
        for (raw, gate, expected) in [
            (raw.as_str(), &[app][..], 0),
            ("{invalid", &[app][..], 1),
            ("null", &[app][..], 1),
            ("", &[app][..], 1),
            (raw.as_str(), &[][..], 2),
            (raw.as_str(), &["unknown-app"][..], 2),
            (raw.as_str(), &[app, "unknown-app"][..], 2),
        ] {
            let mut args = vec!["gate"];
            args.extend(gate);
            let (code, out, _) = app_cli(blank.path(), &args, raw);
            assert_eq!((code, out.as_str()), (expected, ""), "{app} {raw} {gate:?}");
        }
    }
}
