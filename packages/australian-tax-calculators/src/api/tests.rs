// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

#[cfg(all(test, feature = "full"))]
mod worksheet_tests {
    use super::super::*;

    #[test]
    fn each_command_is_unique_and_reports_missing_parameters_in_order() {
        let mut names = std::collections::BTreeSet::new();
        for name in commands() {
            assert!(names.insert(name), "duplicate command {name}");
        }
        for entry in sheets::ALL {
            let sheet = entry.command;
            let mut input = serde_json::json!({});
            for &(key, _) in sheet.params {
                let got = evaluate_coded(sheet.name, &input).unwrap_err();
                assert_eq!(
                    got,
                    Refusal::new("input.missing_field", format!("{key} is required")),
                    "{}",
                    sheet.name
                );
                input[key] = Value::Null;
            }
        }
    }

    #[test]
    fn every_command_accepts_its_advertised_fields() {
        use crate::metadata::{input_units, optional_inputs, supported_periods};

        for entry in sheets::ALL {
            let name = entry.command.name;
            let kind = name.replace('-', "_");
            assert!(!supported_periods(&kind).is_empty(), "{name}");
            for (key, _) in input_units(&kind).into_iter().chain(optional_inputs(&kind)) {
                assert!(takes(name, key), "{name}: {key}");
            }
            assert!(!takes(name, "no_such_field"), "{name}");
        }
    }

    #[test]
    fn payroll_checks_unknown_then_required_then_optional_inputs() {
        let mut input = serde_json::json!({
            "jurisdiction": "vic", "taxable_wages": "1", "australian_wages": "1",
            "group_member": false, "employed_all_year": true, "year": "2026-27",
            "periodic_tax": "1".repeat(8193), "periodic_levy": "bad", "unlisted": 0
        });
        let error = |data: &Value| evaluate_coded("payroll-tax", data).unwrap_err();
        assert_eq!(error(&input).code, "input.field_unknown");
        input.as_object_mut().unwrap().remove("unlisted");
        assert_eq!(error(&input).message, "scope_confirmed is required");
        input["scope_confirmed"] = Value::Bool(true);
        assert_eq!(
            error(&input).message,
            "periodic_tax: decimal input exceeds 8192 bytes"
        );
        input["periodic_tax"] = Value::from("1");
        assert_eq!(error(&input).code, "input.decimal_unreadable");
    }

    #[test]
    fn payg_entry_points_refuse_the_same_unknown_missing_and_invalid_inputs() {
        let required = serde_json::json!({
            "earnings":"1200", "pay_period":"weekly", "scale":2,
            "year":"2026-27", "scope_confirmed":true
        });
        for key in PAY_OPTIONAL.iter().map(|p| p.0).chain(["unknown"]) {
            let mut input = required.clone();
            input[key] = Value::from("bad");
            assert_eq!(
                evaluate_payg_withholding(&input),
                evaluate_coded("payg-withholding", &input),
                "{key}"
            );
        }
        for input in [Value::Null, serde_json::json!({})] {
            assert_eq!(
                evaluate_payg_withholding(&input),
                evaluate_coded("payg-withholding", &input)
            );
        }
    }

    #[test]
    fn float_repr_matches_cpython_corpus() {
        // CPython 3.15's repr for doubles chosen to exercise ties between two
        // equally short spellings: bits in hex, then the repr.
        assert_eq!(
            values::float_repr(1.0 + 2f64.powi(-17)),
            "1.0000076293945312"
        );
        let wrong: Vec<String> = include_str!("../../tests/data/float_repr.txt")
            .lines()
            .filter_map(|line| {
                let (bits, expected) = line.split_once(' ').expect("bits and repr");
                let actual =
                    values::float_repr(f64::from_bits(u64::from_str_radix(bits, 16).unwrap()));
                (actual != expected).then(|| format!("{bits}: python {expected}, rust {actual}"))
            })
            .collect();
        let shown = &wrong[..wrong.len().min(10)];
        assert!(wrong.is_empty(), "{} wrong: {shown:?}", wrong.len());
    }

    /// `takes` reads the catalogue's required inputs so that the FBT benefit
    /// worksheets' named inputs are taken; every other command's required
    /// inputs are its parameters, so no other command takes more than before.
    #[test]
    fn only_the_fbt_benefit_worksheets_take_inputs_beyond_their_parameters() {
        let named_only = [
            "fbt-loan",
            "fbt-meal-entertainment",
            "fbt-car-parking",
            "fbt-debt-waiver",
            "fbt-expense-payment",
            "fbt-property",
            "fbt-residual",
            "fbt-housing",
            "fbt-lafha",
            "fbt-board",
            "fbt-tax-exempt-body-entertainment",
        ];
        for entry in sheets::ALL {
            let sheet = entry.command;
            let (command, params) = (&sheet.name, sheet.params);
            let extra: Vec<_> = crate::metadata::input_units(&command.replace('-', "_"))
                .into_iter()
                .filter(|(n, _)| !params.iter().any(|(p, _)| p == n))
                .collect();
            assert_eq!(
                extra.is_empty(),
                !named_only.contains(command),
                "{command} {extra:?}"
            );
        }
    }

    #[test]
    fn float_repr_keeps_the_shortest_spelling_when_the_nearest_does_not_read_back() {
        // 2**-1017: rounded to its shortest spelling's 16 digits, the exact value
        // reads ...044e-307, which is not the same double.
        let value = f64::from_bits(0x0060_0000_0000_0000);
        assert_ne!(format!("{value:.15e}").parse::<f64>(), Ok(value));
        assert_eq!(values::float_repr(value), "7.120236347223045e-307");
        assert_eq!(values::float_repr(f64::NAN), "nan");
    }
}

#[cfg(test)]
mod payg_withholding_tests {
    use super::super::*;

    #[test]
    fn evaluate_payg_withholding_validates_inputs_and_computes_schedule_1() {
        let valid = serde_json::json!({
            "earnings": "1500.00",
            "pay_period": "weekly",
            "scale": 2,
            "year": "2026-27",
            "scope_confirmed": true
        });
        let result = evaluate_payg_withholding(&valid).unwrap();
        assert_eq!(result["amounts"]["withholding"], "299.00");
        #[cfg(feature = "full")]
        assert_eq!(result, evaluate_coded("payg-withholding", &valid).unwrap());

        assert_eq!(
            evaluate_payg_withholding(&serde_json::json!([1]))
                .unwrap_err()
                .code,
            "input.not_object"
        );
        assert_eq!(
            evaluate_payg_withholding(&serde_json::json!({ "unknown": 1 }))
                .unwrap_err()
                .code,
            "input.field_unknown"
        );
        assert_eq!(
            evaluate_payg_withholding(&serde_json::json!({ "earnings": "1500" }))
                .unwrap_err()
                .code,
            "input.missing_field"
        );
        assert_eq!(
            evaluate_payg_withholding(&serde_json::json!({
                "earnings": "1500.00",
                "pay_period": "weekly",
                "scale": 2,
                "year": "2027-28",
                "scope_confirmed": true
            }))
            .unwrap_err()
            .code,
            "period.unsupported"
        );
        assert_eq!(crate::metadata::source_review("nope"), ("", ""));
        assert!(crate::metadata::supported_periods("nope").is_empty());
    }
}
