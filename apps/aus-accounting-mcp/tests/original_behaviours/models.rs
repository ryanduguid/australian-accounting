// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use super::*;

pub(super) fn money_paths(node: &Value, root: &Value, path: &str, found: &mut BTreeSet<String>) {
    if let Some(nodes) = node.as_array() {
        for node in nodes {
            money_paths(node, root, path, found);
        }
    } else if node.is_object() {
        if let Some(reference) = node["$ref"].as_str() {
            money_paths(
                root.pointer(reference.strip_prefix('#').unwrap()).unwrap(),
                root,
                path,
                found,
            );
        }
        if node["pattern"] == r"^\s*-?[0-9]+(?:\.[0-9]{1,2})?\s*$" {
            found.insert(path.into());
        }
        if let Some(properties) = node["properties"].as_object() {
            for (key, child) in properties {
                money_paths(child, root, &format!("{path}.{key}"), found);
            }
        }
        for key in ["anyOf", "oneOf", "allOf", "items"] {
            money_paths(&node[key], root, path, found);
        }
    }
}

pub(super) fn bound(node: &Value, key: &str) -> u64 {
    if let Some(value) = node[key].as_u64() {
        return value;
    }
    if let Some(value) = node.get("schema") {
        return bound(value, key);
    }
    if let Some(nodes) = node["anyOf"].as_array() {
        return nodes.iter().find_map(|n| n[key].as_u64()).unwrap();
    }
    panic!("missing {key}: {node}")
}

fn find_model<'a>(node: &'a Value, name: &str) -> Option<&'a Value> {
    if node["name"] == name {
        return Some(node);
    }
    match node {
        Value::Object(m) => m.values().find_map(|v| find_model(v, name)),
        Value::Array(a) => a.iter().find_map(|v| find_model(v, name)),
        _ => None,
    }
}

pub(super) fn field_limits(models: &Value) -> Vec<(&'static str, &'static str, u64)> {
    let contribution = find_model(models, "ContributionInput").unwrap();
    let employee = bound(
        &contribution["schema"]["fields"]["employee_id"],
        "max_length",
    );
    let money = bound(
        &models["get_ato_benchmarks"]["schema"]["fields"]["turnover"],
        "max_length",
    );
    let ratio = bound(
        &models["review_div7a_loan"]["schema"]["fields"]["maximum_term_years"],
        "max_length",
    );
    let mut fields = vec![
        ("calc_payday_super_deadline", "employee_id", employee),
        ("get_ato_benchmarks", "turnover", money),
    ];
    fields.extend(
        [
            ("calc_payday_super_deadline", "sg_amount"),
            ("calc_payday_super_deadline", "remitted_amount"),
            ("calc_payday_super_deadline", "matched_amount"),
            (
                "review_div7a_loan",
                "amalgamated_loan_unpaid_at_end_of_previous_year",
            ),
            ("review_div7a_loan", "payments_applied_during_the_year"),
            ("generate_synthetic_sbr_fixture", "revenue_or_sales"),
        ]
        .map(|(t, f)| (t, f, money)),
    );
    fields.extend(
        [
            "maximum_term_years",
            "remaining_term_years",
            "security_coverage_at_first_made",
            "interest_rate_for_years_after_year_loan_made",
        ]
        .map(|f| ("review_div7a_loan", f, ratio)),
    );
    fields
}
