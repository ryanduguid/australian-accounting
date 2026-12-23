// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Integration tests for `cpi-indexation` covering ITAA 1997 Subdivision 960-M,
//! exact escalation/deflation, ABS index rebasing, Fisher rate conversion and
//! all coded refusals.

use australian_tax_calculators::api;
use serde_json::Value;
use serde_json::json;

fn eval(input: &Value) -> Value {
    api::evaluate("cpi-indexation", input).expect("expected valid cpi-indexation result")
}

fn code(input: &Value) -> &'static str {
    api::evaluate_coded("cpi-indexation", input)
        .expect_err("expected refusal")
        .code
}

#[test]
fn subdivision_960_m_four_quarter_and_tie_rounding() {
    // 554.7 / 542.5 = 1.022488... -> 1.022 under s 960-275(5) (4th digit is 4).
    let out = eval(&json!({
        "year": "2026-27",
        "scope_confirmed": true,
        "mode": "subdivision_960_m",
        "current_indices": ["137.4", "138.8", "139.1", "139.4"],
        "base_indices": ["133.7", "135.3", "136.1", "137.4"],
        "base_amount": "100000.00",
        "rounding_multiple": "1",
        "rounding_mode": "down"
    }));
    assert_eq!(out["calculation"], "cpi_indexation");
    assert_eq!(out["rates"]["indexation_factor"], "1.022");
    assert_eq!(out["amounts"]["indexed_amount"], "102200.00");
    assert_eq!(out["floor_applied"], false);

    // Exact .xxx5 tie rounds up under s 960-275(5): 1000.5 / 1000.0 = 1.0005 -> 1.001.
    // Exact unrounded amount 69674.00 * 1.001 = 69743.674 preserves sub-cent digits in rates.
    let tie = eval(&json!({
        "year": "2026-27",
        "scope_confirmed": true,
        "mode": "subdivision_960_m",
        "current_indices": ["1000.5"],
        "base_indices": ["1000.0"],
        "base_amount": "69674.00",
        "rounding_multiple": "100",
        "rounding_mode": "half_up"
    }));
    assert_eq!(tie["rates"]["indexation_factor"], "1.001");
    assert_eq!(tie["rates"]["unrounded_indexed_amount"], "69743.67400");
    assert_eq!(tie["amounts"]["indexed_amount"], "69700.00");
}

#[test]
fn subdivision_960_m_default_rounding_and_floor() {
    // 101.00 * 1.005 = 101.505 -> default 0.01 + down = 101.50; explicit half_up = 101.51.
    let down = eval(&json!({
        "year": "2026-27",
        "scope_confirmed": true,
        "mode": "subdivision_960_m",
        "current_indices": ["100.5"],
        "base_indices": ["100.0"],
        "base_amount": "101.00"
    }));
    assert_eq!(down["amounts"]["indexed_amount"], "101.50");
    assert_eq!(down["rates"]["unrounded_indexed_amount"], "101.50500");

    let half_up = eval(&json!({
        "year": "2026-27",
        "scope_confirmed": true,
        "mode": "subdivision_960_m",
        "current_indices": ["100.5"],
        "base_indices": ["100.0"],
        "base_amount": "101.00",
        "rounding_mode": "half_up"
    }));
    assert_eq!(half_up["amounts"]["indexed_amount"], "101.51");

    // Factor <= 1.000 floors at 1.000 under s 960-270(2) by default.
    let floored = eval(&json!({
        "year": "2026-27",
        "scope_confirmed": true,
        "mode": "subdivision_960_m",
        "current_indices": ["98.0"],
        "base_indices": ["100.0"],
        "base_amount": "50000.00"
    }));
    assert_eq!(floored["rates"]["applied_factor"], "1.000");
    assert_eq!(floored["floor_applied"], true);

    // Disabling floor_at_one allows deflation factor without base_amount.
    let unfloored = eval(&json!({
        "year": "2026-27",
        "scope_confirmed": true,
        "mode": "subdivision_960_m",
        "current_indices": ["98.0"],
        "base_indices": ["100.0"],
        "floor_at_one": false
    }));
    assert_eq!(unfloored["rates"]["applied_factor"], "0.980");
    assert!(unfloored["amounts"].as_object().expect("map").is_empty());
}

#[test]
fn escalate_and_deflate_modes() {
    let esc = eval(&json!({
        "year": "2026-27",
        "scope_confirmed": true,
        "mode": "escalate",
        "amount": "50000.00",
        "base_index": "125.0",
        "target_index": "135.0"
    }));
    assert_eq!(esc["amounts"]["adjusted_amount"], "54000.00");
    assert_eq!(esc["amounts"]["change_amount"], "4000.00");
    assert_eq!(esc["rates"]["factor"], "1.080000");

    let def = eval(&json!({
        "year": "2026-27",
        "scope_confirmed": true,
        "mode": "deflate",
        "amount": "54000.00",
        "base_index": "125.0",
        "target_index": "135.0"
    }));
    assert_eq!(def["amounts"]["adjusted_amount"], "50000.00");
    assert_eq!(def["amounts"]["change_amount"], "-4000.00");
}

#[test]
fn rebase_and_fisher_modes() {
    let rebased = eval(&json!({
        "year": "2026-27",
        "scope_confirmed": true,
        "mode": "rebase",
        "series": ["137.4", "138.8", "139.1", "143.0"],
        "base_position": 4,
        "target_base": "100.0"
    }));
    assert_eq!(rebased["rates"]["base_value"], "143.0");
    assert_eq!(
        rebased["rebased_series"],
        json!(["96.1", "97.1", "97.3", "100.0"])
    );

    let rebased_default = eval(&json!({
        "year": "2025-26",
        "scope_confirmed": true,
        "mode": "rebase",
        "series": ["100.0", "105.0"],
        "base_position": 1
    }));
    assert_eq!(rebased_default["rebased_series"], json!(["100.0", "105.0"]));

    let real = eval(&json!({
        "year": "2026-27",
        "scope_confirmed": true,
        "mode": "fisher",
        "nominal_rate": "0.07",
        "inflation_rate": "0.03"
    }));
    assert_eq!(real["solved"], "real_rate");
    assert_eq!(real["rates"]["real_rate"], "0.038835");

    let nominal = eval(&json!({
        "year": "2026-27",
        "scope_confirmed": true,
        "mode": "fisher",
        "real_rate": "0.04",
        "inflation_rate": "0.03"
    }));
    assert_eq!(nominal["solved"], "nominal_rate");
    assert_eq!(nominal["rates"]["nominal_rate"], "0.071200");
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "table-driven integration test covering statutory and boundary cases"
)]
fn subdivision_960_m_refusals() {
    let cases = [
        (
            json!({"year": "2026-27", "scope_confirmed": true, "mode": "unknown"}),
            "cpi_indexation.fact_invalid",
        ),
        (
            json!({
                "year": "2026-27", "scope_confirmed": true, "mode": "subdivision_960_m",
                "current_indices": ["100", "101"], "base_indices": ["100", "101"]
            }),
            "cpi_indexation.fact_invalid",
        ),
        (
            json!({
                "year": "2026-27", "scope_confirmed": true, "mode": "subdivision_960_m",
                "current_indices": ["100"], "base_indices": ["100"], "amount": "10.00"
            }),
            "cpi_indexation.unexpected_input",
        ),
        (
            json!({
                "year": "2026-27", "scope_confirmed": true, "mode": "subdivision_960_m",
                "current_indices": "not_a_list", "base_indices": ["100"]
            }),
            "cpi_indexation.fact_invalid",
        ),
        (
            json!({
                "year": "2026-27", "scope_confirmed": true, "mode": "subdivision_960_m",
                "current_indices": [], "base_indices": ["100"]
            }),
            "cpi_indexation.fact_invalid",
        ),
        (
            json!({
                "year": "2026-27", "scope_confirmed": true, "mode": "subdivision_960_m",
                "current_indices": [100], "base_indices": ["100"]
            }),
            "cpi_indexation.fact_invalid",
        ),
        (
            json!({
                "year": "2026-27", "scope_confirmed": true, "mode": "subdivision_960_m",
                "current_indices": ["1e2"], "base_indices": ["100"]
            }),
            "cpi_indexation.fact_invalid",
        ),
        (
            json!({
                "year": "2026-27", "scope_confirmed": true, "mode": "subdivision_960_m",
                "current_indices": ["0"], "base_indices": ["100"]
            }),
            "cpi_indexation.fact_invalid",
        ),
        (
            json!({
                "year": "2026-27", "scope_confirmed": true, "mode": "subdivision_960_m",
                "current_indices": ["100"], "base_indices": ["100"],
                "base_amount": "100.00", "rounding_mode": "nearest"
            }),
            "cpi_indexation.fact_invalid",
        ),
        (
            json!({
                "year": "2026-27", "scope_confirmed": true, "mode": "subdivision_960_m",
                "current_indices": ["100"], "base_indices": ["100"],
                "rounding_mode": "down"
            }),
            "cpi_indexation.fact_invalid",
        ),
        (
            json!({
                "year": "2026-27", "scope_confirmed": true, "mode": "subdivision_960_m",
                "current_indices": ["100"], "base_indices": ["100"],
                "base_amount": "100.00", "rounding_multiple": "0"
            }),
            "cpi_indexation.fact_invalid",
        ),
    ];
    for (input, expected) in cases {
        assert_eq!(code(&input), expected, "{input}");
    }
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "table-driven integration test covering statutory and boundary cases"
)]
fn escalate_rebase_and_fisher_refusals() {
    let cases = [
        (
            json!({
                "year": "2026-27", "scope_confirmed": true, "mode": "escalate",
                "base_index": "100", "target_index": "105"
            }),
            "cpi_indexation.fact_invalid",
        ),
        (
            json!({
                "year": "2026-27", "scope_confirmed": true, "mode": "escalate",
                "amount": "100.00", "target_index": "105"
            }),
            "cpi_indexation.fact_invalid",
        ),
        (
            json!({
                "year": "2026-27", "scope_confirmed": true, "mode": "deflate",
                "amount": "100.00", "base_index": "100", "target_index": "105",
                "floor_at_one": true
            }),
            "cpi_indexation.unexpected_input",
        ),
        (
            json!({
                "year": "2026-27", "scope_confirmed": true, "mode": "rebase",
                "series": ["100", "105"], "base_position": 0
            }),
            "cpi_indexation.fact_invalid",
        ),
        (
            json!({
                "year": "2026-27", "scope_confirmed": true, "mode": "rebase",
                "series": ["100", "105"], "base_position": 3
            }),
            "cpi_indexation.fact_invalid",
        ),
        (
            json!({
                "year": "2026-27", "scope_confirmed": true, "mode": "rebase",
                "series": ["100", "105"], "base_position": 1, "target_base": "0"
            }),
            "cpi_indexation.fact_invalid",
        ),
        (
            json!({
                "year": "2026-27", "scope_confirmed": true, "mode": "fisher",
                "nominal_rate": "0.05", "real_rate": "0.02", "inflation_rate": "0.03"
            }),
            "cpi_indexation.unexpected_input",
        ),
        (
            json!({
                "year": "2026-27", "scope_confirmed": true, "mode": "fisher",
                "inflation_rate": "0.03"
            }),
            "cpi_indexation.fact_invalid",
        ),
        (
            json!({
                "year": "2026-27", "scope_confirmed": true, "mode": "fisher",
                "nominal_rate": "-1.0", "inflation_rate": "0.03"
            }),
            "cpi_indexation.fact_invalid",
        ),
        (
            json!({
                "year": "2026-27", "scope_confirmed": true, "mode": "fisher",
                "nominal_rate": "0.05"
            }),
            "cpi_indexation.fact_invalid",
        ),
    ];
    for (input, expected) in cases {
        assert_eq!(code(&input), expected, "{input}");
    }
}

/// $154.95 x 148 / 120 is $191.105, though 148 / 120 recurs, and 89.955 is
/// 99.95 where 90 is 100.
#[test]
fn a_half_after_a_recurring_ratio_rounds_up() {
    for (mode, base, target) in [
        ("escalate", "120.00", "148.00"),
        ("deflate", "148.00", "120.00"),
    ] {
        let out = eval(&json!({
            "year": "2026-27", "scope_confirmed": true, "mode": mode,
            "amount": "154.95", "base_index": base, "target_index": target,
        }));
        assert_eq!(out["amounts"]["adjusted_amount"], "191.11", "{mode}");
        assert_eq!(out["amounts"]["change_amount"], "36.16", "{mode}");
    }
    let out = eval(&json!({
        "year": "2026-27", "scope_confirmed": true, "mode": "rebase",
        "series": ["90", "89.955"], "base_position": 1,
    }));
    assert_eq!(out["rebased_series"], json!(["100.0", "100.0"]));
}
