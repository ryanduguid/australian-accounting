// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Money is rounded to the cent with `Decimal::cents()`. Rounding to 2 places
//! with `quantize` reads only the first 40 digits, so an exact half cent that
//! follows a recurring share or rate can go down instead of up.
use std::fs;
use std::path::{Path, PathBuf};

/// The files that may round to 2 places with `quantize`, how many times, and
/// why. Paths are under `src`.
const EXCEPTIONS: &[(&str, usize, &str)] = &[
    (
        "decimal.rs",
        6,
        "quantize and half_up themselves, and the tests of NaN and Infinity",
    ),
    ("engine.rs", 1, "the Division 296 percentage, to 2 places"),
    (
        "engine/aml_cdd_review/country_risk.rs",
        1,
        "a country's risk score, not money",
    ),
    (
        "engine/help_to_buy.rs",
        1,
        "the share of the valuation, a percentage",
    ),
    (
        "engine/home_guarantee.rs",
        1,
        "the loan to value ratio, a percentage",
    ),
    (
        "engine/motor_vehicle_duty.rs",
        1,
        "Western Australia's rate of duty, a percentage to 2 places",
    ),
    (
        "engine/payg_instalment.rs",
        2,
        "the instalment rates, percentages to 2 places",
    ),
    (
        "engine/lease_remeasurement.rs",
        1,
        "an input of at most 4 or 6 places, scaled to whole units",
    ),
    ("engine/pcg_2021_4.rs", 1, "a percentage to 2 places"),
    (
        "engine/sole_trader_set_aside.rs",
        1,
        "each share of the set-aside, a percentage",
    ),
];

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// What stands between a call's brackets, without spaces.
fn arguments(call: &str) -> String {
    let mut depth = 1;
    call.chars()
        .take_while(|c| {
            depth += i32::from(*c == '(') - i32::from(*c == ')');
            depth > 0
        })
        .filter(|c| !c.is_whitespace())
        .collect()
}

/// The line of each `quantize` that is, or could be, half up to 2 places: every
/// one but those that state another number of places or name another rounding.
fn old_form(source: &str) -> Vec<usize> {
    source
        .match_indices("quantize(")
        .filter(|(at, name)| {
            let arguments = arguments(&source[at + name.len()..]);
            let places = arguments.split(',').next().unwrap().parse::<i32>();
            let another = ["::Down", "::HalfEven"]
                .iter()
                .any(|r| arguments.contains(r));
            !another && places.map_or(true, |places| places == -2)
        })
        .map(|(at, _)| source[..at].lines().count())
        .collect()
}

#[test]
fn money_is_rounded_with_cents() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    rust_files(&src, &mut files);
    let mut wrong = Vec::new();
    for (name, _, reason) in EXCEPTIONS {
        if !src.join(name).is_file() {
            wrong.push(format!("src/{name} is gone ({reason})"));
        }
    }
    for path in files {
        let name = path.strip_prefix(&src).unwrap().to_str().unwrap();
        let name = name.replace('\\', "/");
        let lines = old_form(&fs::read_to_string(&path).unwrap());
        let (allowed, reason) = EXCEPTIONS
            .iter()
            .find(|(file, _, _)| *file == name)
            .map_or((0, "money"), |(_, count, reason)| (*count, *reason));
        if lines.len() != allowed {
            let at: Vec<String> = lines.iter().map(|l| format!("src/{name}:{l}")).collect();
            wrong.push(format!(
                "{} of {allowed} allowed ({reason}): {}",
                lines.len(),
                at.join(", ")
            ));
        }
    }
    assert!(
        wrong.is_empty(),
        "round money to the cent with cents(), or list why not in EXCEPTIONS:\n{}",
        wrong.join("\n")
    );
}

#[test]
fn the_old_form_is_found_however_it_is_written() {
    for old in [
        "a.quantize(-2, Rounding::HalfUp)?;",
        "a.quantize(\n    -2,\n    Round::HalfUp,\n)?;",
        "a.quantize(-2, HalfUp)?;",
        "a.quantize((-2), Rounding::HalfUp)?;",
        "a.quantize(CENTS, Rounding::HalfUp)?;",
        "a.quantize(-(places), Rounding::HalfUp)?;",
        "Decimal::quantize(&a, -2, Rounding::HalfUp)?;",
        "a.quantize(-2, mode)?;",
    ] {
        assert_eq!(old_form(&format!("\n{old}\n")), [2], "{old}");
    }
    for other in [
        "a.cents()?;",
        "a.quantize(-2, Rounding::Down)?;",
        "a.quantize(-places, Rounding::Down)?;",
        "a.quantize(-20, Rounding::HalfUp)?;",
        "a.quantize(0, Rounding::HalfUp)?;",
    ] {
        assert_eq!(old_form(other), [0; 0], "{other}");
    }
}
