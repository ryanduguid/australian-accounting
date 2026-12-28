// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! `charity-check` against a fabricated register copy; the ABNs are unissued.
use super::*;
use crate::dated_worksheets::release_day;

const FIXTURE: &str = concat!(
    r#"{"source":"fixture","snapshot_date":"2026-11-22","charities":2,"licence":"Creative Commons Attribution 3.0 Australia"}"#,
    "\n",
    r#"["23000000004","EXAMPLE HEALTH CHARITY",null,[1,14]]"#,
    "\n",
    r#"["61000000002","EXAMPLE SCHOOL","2012-12-03",[2]]"#,
    "\n",
);

fn run(input: Value) -> Result<Value, Refusal> {
    check_with(&parse_register(FIXTURE), &input)
}

#[test]
fn the_bundled_copy_decodes_in_full_and_finds_the_boundary_rows() {
    let copy = register();
    let lines = include_str!("../../data/acnc-register.jsonl")
        .lines()
        .skip(1);
    assert!(copy.rows.iter().copied().eq(lines));
    for line in &copy.rows {
        read_row(line);
    }

    for at in [0, copy.rows.len() / 2, copy.rows.len() - 1] {
        let raw: Value = serde_json::from_str(copy.rows[at]).unwrap();
        let input = json!({"abns": [raw[0]], "as_at": copy.snapshot_date});
        let first = check_with(copy, &input).unwrap();
        assert_eq!(first["charities"][0]["legal_name"], raw[1]);
        assert_eq!(first["charities"][0]["registration_date"], raw[2]);
        assert_eq!(check_with(copy, &input).unwrap(), first);
    }
}

fn code(input: Value) -> String {
    run(input).unwrap_err().code.to_string()
}

#[test]
fn an_abn_on_the_copy_gives_its_name_date_and_subtypes_in_table_order() {
    let out =
        run(json!({"abns": ["23 000 000 004", "61000000002"], "as_at": "2026-11-24"})).unwrap();
    let first = &out["charities"][0];
    assert_eq!(first["on_register_snapshot"], true);
    assert_eq!(first["abn"], "23000000004");
    assert_eq!(first["legal_name"], "EXAMPLE HEALTH CHARITY");
    assert_eq!(first["registration_date"], Value::Null);
    assert_eq!(
        first["subtypes"],
        json!([{"item": 1, "subtype": "advancing health"}, {"item": 14, "subtype": "public benevolent institution"}])
    );
    assert_eq!(first["snapshot_date"], "2026-11-22");
    assert_eq!(out["charities"][1]["registration_date"], "2012-12-03");
    assert_eq!(out["charities"][1]["index"], 1);
    assert_eq!(out["data"]["answers_until"], "2026-12-23");
    assert_eq!(out["data"]["charities"], 2);
}

#[test]
fn an_abn_not_on_the_copy_is_not_called_unregistered() {
    let out = run(json!({"abns": ["42000000003"], "as_at": "2026-11-22"})).unwrap();
    let result = &out["charities"][0];
    assert_eq!(result["on_register_snapshot"], false);
    let finding = result["finding"].as_str().unwrap();
    assert!(finding.contains("does not establish that the entity is not a registered charity"));
    assert_eq!(result["limits"], json!(LIMITS));
    let both = run(json!({"abns": ["42000000003", "23000000004"], "as_at": "2026-11-22"})).unwrap();
    for result in both["charities"].as_array().unwrap() {
        let finding = result["finding"].as_str().unwrap().to_lowercase();
        for word in ["eligible", "clear", "exempt", "deductible"] {
            assert!(!finding.contains(word), "{word}: {finding}");
        }
    }
}

#[test]
fn a_copy_up_to_31_days_old_answers_without_an_age() {
    for day in ["2026-11-22", "2026-12-23"] {
        let out = run(json!({"abns": ["23000000004", "42000000003"], "as_at": day})).unwrap();
        assert_eq!(out["warnings"].as_array().unwrap().len(), 2, "{day}");
        for result in out["charities"].as_array().unwrap() {
            for field in ["copy_age_days", "current_position", "register_url"] {
                assert!(result.get(field).is_none(), "{day}: {field}");
            }
        }
    }
    assert_eq!(
        code(json!({"abns": ["42000000003"], "as_at": "2026-11-21"})),
        "charity_check.as_at_before_snapshot"
    );
}

/// From day 32 the copy still says what it showed on its date, and nothing
/// about the current position.
#[test]
fn a_copy_over_31_days_old_shows_its_own_date_and_leaves_the_present_open() {
    let abns = ["23000000004", "42000000003"];
    for (day, age) in [("2026-12-24", 32), ("2027-11-22", 365)] {
        let out = run(json!({"abns": abns, "as_at": day})).unwrap();
        let warning = out["warnings"][0].as_str().unwrap();
        for part in [
            "2026-11-22",
            &format!("{age} days"),
            "not assessed",
            REGISTER,
        ] {
            assert!(warning.contains(part), "{part}: {warning}");
        }
        for (result, on_copy) in out["charities"]
            .as_array()
            .unwrap()
            .iter()
            .zip([true, false])
        {
            assert_eq!(result["on_register_snapshot"], on_copy);
            assert_eq!(result["snapshot_date"], "2026-11-22");
            assert_eq!(result["copy_age_days"], age);
            assert_eq!(result["current_position"], "not assessed");
            assert_eq!(result["register_url"], REGISTER);
        }
        let on = &out["charities"][0];
        assert_eq!(on["legal_name"], "EXAMPLE HEALTH CHARITY");
        let unissued = ["23", "000", "000", "004"].join(" ");
        assert_eq!(
            on["finding"],
            format!(
                "ABN {unissued} (EXAMPLE HEALTH CHARITY) was on the ACNC register in the data of 2026-11-22, {age} days before {day}. The current position is not assessed: check the ACNC Charity Register, {REGISTER}."
            )
        );
        let off = out["charities"][1]["finding"].as_str().unwrap();
        assert!(off.contains("was not on the ACNC register in the data of 2026-11-22,"));
        assert!(off.contains(&format!("does not establish that the entity is not a registered charity. The current position is not assessed: check the ACNC Charity Register, {REGISTER}.")));
    }
}

/// No sentence of an answer about an entity says 'registered' without a date,
/// except the one that says absence does not settle it.
#[test]
fn no_finding_says_registered_without_the_date() {
    for day in ["2026-11-22", "2026-12-24"] {
        let out = run(json!({"abns": ["23000000004", "42000000003"], "as_at": day})).unwrap();
        for result in out["charities"].as_array().unwrap() {
            let finding = result["finding"].as_str().unwrap();
            let rest = finding.replace(
                "does not establish that the entity is not a registered charity",
                "",
            );
            assert!(finding.contains("in the data of 2026-11-22"), "{finding}");
            assert!(!rest.contains("registered"), "{finding}");
        }
    }
}

#[test]
fn inputs_it_cannot_read_are_refused() {
    let many: Vec<&str> = vec!["42000000003"; MAX_ABNS + 1];
    let cases = [
        (
            json!({"abns": [], "as_at": "2026-11-22"}),
            "charity_check.abns_invalid",
        ),
        (
            json!({"abns": many, "as_at": "2026-11-22"}),
            "charity_check.abns_invalid",
        ),
        (
            json!({"abns": "42000000003", "as_at": "2026-11-22"}),
            "charity_check.abns_invalid",
        ),
        (
            json!({"abns": ["42000000004"], "as_at": "2026-11-22"}),
            "input.abn_invalid",
        ),
        (
            json!({"abns": [42000000003_u64], "as_at": "2026-11-22"}),
            "input.abn_invalid",
        ),
        (json!({"as_at": "2026-11-22"}), "input.missing_field"),
        (json!({"abns": ["42000000003"]}), "input.missing_field"),
        (
            json!({"abns": ["42000000003"], "as_at": "22/11/2026"}),
            "input.date_invalid",
        ),
        (
            json!({"abns": ["42000000003"], "as_at": "2026-11-22", "names": []}),
            "input.field_unknown",
        ),
    ];
    for (input, expected) in cases {
        assert_eq!(code(input.clone()), expected, "{input}");
    }
    let refused =
        run(json!({"abns": ["42000000003", "42000000004"], "as_at": "2026-11-22"})).unwrap_err();
    assert!(
        refused.message.starts_with("abns[1] "),
        "{}",
        refused.message
    );
}

#[test]
#[should_panic(expected = "charity count")]
fn a_copy_whose_count_disagrees_with_its_lines_does_not_load() {
    parse_register(&FIXTURE.replace("\"charities\":2", "\"charities\":3"));
}

#[test]
#[should_panic(expected = "sorted")]
fn an_unsorted_copy_does_not_load() {
    let swapped = FIXTURE
        .replace("23000000004", "99999999999")
        .replace("61000000002", "23000000004")
        .replace("99999999999", "61000000002");
    parse_register(&swapped);
}

/// The committed copy is at most 31 days old on the day it is released and for
/// 14 days after.
/// The release workflow's build runs this suite with `RELEASE_SOURCE_COMMIT`
/// set, and the day is then the current date; elsewhere it is the copy's own
/// date, so an ordinary pull request does not start failing as the copy ages.
/// Before tagging, run the release's check with
/// `RELEASE_SOURCE_COMMIT=check cargo test --locked charity`.
#[test]
fn a_released_copy_answers_for_14_more_days() {
    let copy = register();
    let day = release_day(&copy.snapshot_date);
    for as_at in [day, day + 14] {
        let age = age_on(copy, &dates::format(as_at)).unwrap();
        assert!(
            age <= MAX_AGE_DAYS,
            "refresh the copy before a release: it is {age} days old on {}",
            dates::format(as_at)
        );
    }
}

/// The licence notice and the evidence name the copy the header describes, so
/// a refresh that leaves either behind fails here.
#[test]
fn the_notice_and_evidence_name_the_committed_copy() {
    let header = &register().header;
    let text = |field: &str| header[field].as_str().unwrap();
    let date = &register().snapshot_date;
    let month: usize = date[5..7].parse().unwrap();
    let day: u8 = date[8..].parse().unwrap();
    let written = format!("{day} {} {}", dates::MONTHS[month - 1], &date[..4]);
    let notice = include_str!("../../NOTICE").replace(['\r', '\n'], " ");
    assert!(
        notice
            .replace("  ", " ")
            .contains(&format!("Register of Australian charities of {written},")),
        "NOTICE does not name {written}"
    );
    let evidence = include_str!("../../docs/calculation-evidence.md");
    for field in ["csv_sha256", "last_modified"] {
        assert!(evidence.contains(text(field)), "{field}: {}", text(field));
    }
}
