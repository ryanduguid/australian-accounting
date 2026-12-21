// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! The Schedule 5 (NAT 3348) worksheets against the ATO's withholding amounts
//! examples 1 to 4 in the schedules for payments from 1 July 2026, 1 July 2025
//! and 1 July 2024 (docs/calculation-evidence.md#schedule-5), each rule's
//! boundary and the refusals.
use australian_tax_calculators::api;
use serde_json::{Value, json};

const A: &str = "schedule-5-method-a";
const B_I: &str = "schedule-5-method-b-i";
const B_II: &str = "schedule-5-method-b-ii";

fn method_a(year: &str, earnings: &str, additional: &str, periods: i64, pay: &str) -> Value {
    json!({
        "earnings": earnings, "additional_payment": additional, "pay_periods": periods,
        "pay_period": pay, "scale": 2, "study_loan": false, "year": year, "scope_confirmed": true,
    })
}

/// `count` earlier pay periods, each with the same earnings, back payment and amount withheld.
fn method_b_i(year: &str, earnings: &str, period: [&str; 3], count: usize, pay: &str) -> Value {
    let [paid, back, withheld] = period;
    let periods =
        vec![json!({"earnings": paid, "back_payment": back, "withheld": withheld}); count];
    json!({
        "earnings": earnings, "back_payment_periods": periods, "pay_period": pay, "scale": 2,
        "study_loan": false, "year": year, "scope_confirmed": true,
    })
}

/// Earnings, the additional payment, earnings to date and pay periods to date,
/// with no earlier Method B(ii) payments.
fn method_b_ii(
    year: &str,
    earnings: &str,
    additional: &str,
    to_date: (&str, i64),
    pay: &str,
) -> Value {
    json!({
        "earnings": earnings, "additional_payment": additional,
        "year_to_date_earnings": to_date.0, "pay_periods_to_date": to_date.1,
        "earlier_additional_payments": "0.00", "earlier_additional_withholding": "0.00",
        "pay_period": pay, "scale": 2, "study_loan": false, "year": year, "scope_confirmed": true,
    })
}

fn with(mut facts: Value, overrides: Value) -> Value {
    for (k, v) in overrides.as_object().unwrap() {
        facts[k] = v.clone();
    }
    facts
}

fn run(command: &str, facts: &Value) -> Value {
    let result = api::evaluate(command, facts).unwrap_or_else(|e| panic!("{command} {facts}: {e}"));
    // derive gives the same result, byte for byte.
    let doc = api::evaluate("derive", &json!({"command": command, "input": facts})).unwrap();
    assert_eq!(
        doc["result"].to_string(),
        result.to_string(),
        "derive {facts}"
    );
    result
}

fn refusal(command: &str, facts: &Value) -> &'static str {
    api::evaluate_coded(command, facts).unwrap_err().code
}

fn amounts<'a, const N: usize>(result: &'a Value, keys: [&str; N]) -> [&'a str; N] {
    keys.map(|key| {
        result["amounts"][key]
            .as_str()
            .unwrap_or_else(|| panic!("no {key}"))
    })
}

const A_KEYS: [&str; 8] = [
    "earnings_used",
    "withholding_on_earnings",
    "additional_payment_per_period",
    "withholding_on_earnings_and_share",
    "withholding_before_limit",
    "withholding_limit",
    "withholding_on_additional_payment",
    "withholding",
];
const B_I_KEYS: [&str; 4] = [
    "back_payment",
    "withholding_on_back_payment",
    "withholding_on_earnings",
    "withholding",
];
const B_II_KEYS: [&str; 9] = [
    "average_total_earnings",
    "withholding_on_average_earnings",
    "additional_payments_per_period",
    "withholding_on_average_and_share",
    "withholding_for_the_year",
    "withholding_limit",
    "withholding_on_additional_payment",
    "withholding_on_earnings",
    "withholding",
];

fn study_loan() -> Value {
    json!({"study_loan": true})
}

/// Example 1 (Jarrod, payments from 1 July 2026): a $900 annual bonus on $1,400
/// a week, scale 2, with a HELP debt. PAYG: $267, $17, $272, $5 x 52 = $260.
/// HELP: $10, $12, $2 x 52 = $104. Limit $423; $364 on the bonus; $641 in all.
#[test]
fn jarrod_method_a_gives_the_ato_example_1() {
    let jarrod = method_a("2026-27", "1400.00", "900.00", 52, "weekly");
    assert_eq!(
        amounts(&run(A, &jarrod), A_KEYS),
        [
            "1400.00", "267.00", "17.00", "272.00", "260.00", "423.00", "260.00", "527.00"
        ]
    );
    let with_help = run(A, &with(jarrod, study_loan()));
    assert_eq!(
        amounts(&with_help, A_KEYS),
        [
            "1400.00", "277.00", "17.00", "284.00", "364.00", "423.00", "364.00", "641.00"
        ]
    );
    assert_eq!(with_help["period"], "2026-27 weekly");
    assert_eq!(with_help["rates"]["limit_rate"], "0.47");
    assert_eq!(with_help["rates"]["study_loan"], "true");
}

/// The 2024 and 2025 schedules work Jarrod on the 1 July 2024 Schedule 1:
/// $272, $17, $277, $5 x 52 = $260. The HELP part is refused for 2024-25, which
/// has no Schedule 8 in this crate, and for a 2025-26 pay without its date.
#[test]
fn jarrod_method_a_gives_the_earlier_schedules_payg_figures() {
    for year in ["2024-25", "2025-26"] {
        let jarrod = method_a(year, "1400.00", "900.00", 52, "weekly");
        assert_eq!(
            amounts(&run(A, &jarrod), A_KEYS),
            [
                "1400.00", "272.00", "17.00", "277.00", "260.00", "423.00", "260.00", "532.00"
            ],
            "{year}"
        );
        let refused = api::evaluate_coded(A, &with(jarrod, study_loan())).unwrap_err();
        // The year is one the worksheet supports, so the message names the study loan.
        let (code, message) = if year == "2025-26" {
            (
                "input.missing_field",
                "pay_date is required for 2025-26: its Schedule 8 coefficients apply to payments made on or after 2025-09-24.",
            )
        } else {
            (
                "period.unsupported",
                "study_loan is supported for 2025-26, 2026-27 only: this crate does not hold the Schedule 8 study and training support loan component for 2024-25.",
            )
        };
        assert_eq!((refused.code, refused.message.as_str()), (code, message));
    }
}

fn dated_study_loan(pay_date: &str) -> Value {
    json!({"study_loan": true, "pay_date": pay_date})
}

/// Each method's study loan part for a 2025-26 pay, worked by hand from the
/// 1 July 2024 Schedule 1 and F2025L01016's Schedule 8, as no schedule works an
/// example on F2025L01016's Schedule 8 coefficients. Jarrod: $1,400 gives $272 + $17
/// = $289; $1,417 gives $277 + $19 = $296; $7 x 52 = $364 under the $423 limit.
#[test]
fn method_a_works_a_2025_26_study_loan_with_its_pay_date() {
    let jarrod = method_a("2025-26", "1400.00", "900.00", 52, "weekly");
    for pay_date in ["2025-09-24", "2026-06-30"] {
        let pay = run(A, &with(jarrod.clone(), dated_study_loan(pay_date)));
        assert_eq!(
            amounts(&pay, A_KEYS),
            [
                "1400.00", "289.00", "17.00", "296.00", "364.00", "423.00", "364.00", "653.00"
            ],
            "{pay_date}"
        );
        assert_eq!(pay["rates"]["study_loan"], "true");
    }
}

/// Worked by hand, as for Jarrod: $3,000 a fortnight, $30,000 over 10 pays,
/// $2,480 of arrears. $3,000 gives $672, $3,095 gives $716, so $44 x 26 =
/// $1,144 under the $1,165.60 limit.
#[test]
fn method_b_ii_works_a_2025_26_study_loan_with_its_pay_date() {
    let laura = method_b_ii(
        "2025-26",
        "3000.00",
        "2480.00",
        ("30000.00", 10),
        "fortnightly",
    );
    let laura = run(B_II, &with(laura, dated_study_loan("2026-01-15")));
    assert_eq!(
        amounts(&laura, B_II_KEYS),
        [
            "3000.00", "672.00", "95.00", "716.00", "1144.00", "1165.60", "1144.00", "672.00",
            "1816.00"
        ]
    );
}

/// Method B(i) recalculates earlier periods, and Schedule 5 does not say with
/// which Schedule 8 coefficients when they changed during the year, as
/// 2025-26's did on 24 September 2025, so it refuses a 2025-26 study loan
/// whatever the pay date. 2026-27's apply from 1 July.
#[test]
fn method_b_i_refuses_a_2025_26_study_loan() {
    let robyn = |year| {
        method_b_i(
            year,
            "1700.00",
            ["1600.00", "100.00", "371.00"],
            8,
            "weekly",
        )
    };
    for overrides in [
        study_loan(),
        dated_study_loan("2025-09-24"),
        dated_study_loan("2026-06-30"),
    ] {
        let refused =
            api::evaluate_coded(B_I, &with(robyn("2025-26"), overrides.clone())).unwrap_err();
        assert_eq!(
            (refused.code, refused.message.as_str()),
            (
                "period.unsupported",
                "Method B(i) does not take study_loan for 2025-26: its Schedule 8 coefficients changed on 2025-09-24, and Schedule 5 does not say which recalculate the earlier periods. Method A takes it with the pay date."
            ),
            "{overrides}"
        );
    }
    assert_eq!(
        refusal(
            B_I,
            &with(
                robyn("2025-26"),
                json!({"study_loan": false, "pay_date": "2025-09-24"})
            )
        ),
        "payg.pay_date_without_study_loan"
    );
    assert_eq!(
        run(B_I, &with(robyn("2026-27"), dated_study_loan("2026-07-01"))),
        run(B_I, &with(robyn("2026-27"), study_loan()))
    );
    // A year without Schedule 8 here names only the years Method B(i) takes.
    let refused = api::evaluate_coded(B_I, &with(robyn("2024-25"), study_loan())).unwrap_err();
    assert_eq!(
        (refused.code, refused.message.as_str()),
        (
            "period.unsupported",
            "study_loan is supported for 2026-27 only: this crate does not hold the Schedule 8 study and training support loan component for 2024-25."
        )
    );
}

/// The pay date follows study-loan-withholding's rules, and is refused
/// without a study loan, where it selects nothing.
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "table-driven integration test covering statutory and boundary cases"
)]
fn schedule_5_refuses_a_pay_date_it_cannot_use() {
    let facts = [
        (A, method_a("2025-26", "1400.00", "900.00", 52, "weekly")),
        (
            B_II,
            method_b_ii(
                "2025-26",
                "3000.00",
                "2480.00",
                ("30000.00", 10),
                "fortnightly",
            ),
        ),
    ];
    for (command, facts) in facts {
        for (overrides, code) in [
            (
                dated_study_loan("2025-09-23"),
                "payg.pay_date_before_schedule",
            ),
            (dated_study_loan("2026-07-01"), "payg.pay_date_outside_year"),
            (dated_study_loan("2025-9-24"), "input.date_invalid"),
            (
                json!({"study_loan": true, "pay_date": null}),
                "input.date_invalid",
            ),
            (
                json!({"study_loan": true, "pay_date": 20250924}),
                "input.date_invalid",
            ),
            (
                json!({"study_loan": true, "pay_date": ["2025-09-24"]}),
                "input.date_invalid",
            ),
            (
                json!({"study_loan": true, "pay_date": true}),
                "input.date_invalid",
            ),
            (study_loan(), "input.missing_field"),
            (
                json!({"study_loan": false, "pay_date": "2025-09-24"}),
                "payg.pay_date_without_study_loan",
            ),
        ] {
            assert_eq!(
                refusal(command, &with(facts.clone(), overrides.clone())),
                code,
                "{command} {overrides}"
            );
        }
        run(command, &facts);
    }
    // 2026-27's coefficients apply from 1 July, so its pay date stays optional.
    let jarrod = method_a("2026-27", "1400.00", "900.00", 52, "weekly");
    assert_eq!(
        run(A, &with(jarrod.clone(), dated_study_loan("2026-07-01"))),
        run(A, &with(jarrod.clone(), study_loan()))
    );
    // An optional date is still checked.
    for (pay_date, code) in [
        (json!("2026-7-01"), "input.date_invalid"),
        (json!(false), "input.date_invalid"),
        (json!("2026-06-30"), "payg.pay_date_outside_year"),
    ] {
        let facts = with(
            jarrod.clone(),
            json!({"study_loan": true, "pay_date": pay_date}),
        );
        assert_eq!(refusal(A, &facts), code, "{pay_date}");
    }
}

/// Example 2 (Robyn, 2026): $1,600 a week for pay periods 1 to 8, then $1,700;
/// an $800 back payment, $100 for each. PAYG: $363 less $331 = $32 x 8 = $256,
/// $363 on the current pay, $619. HELP: $55 less $40 = $15 x 8 = $120; $794 in all.
#[test]
fn robyn_method_b_i_gives_the_ato_example_2() {
    let payg = method_b_i(
        "2026-27",
        "1700.00",
        ["1600.00", "100.00", "331.00"],
        8,
        "weekly",
    );
    assert_eq!(
        amounts(&run(B_I, &payg), B_I_KEYS),
        ["800.00", "256.00", "363.00", "619.00"]
    );
    // With HELP, each period had $331 + $40 withheld.
    let help = method_b_i(
        "2026-27",
        "1700.00",
        ["1600.00", "100.00", "371.00"],
        8,
        "weekly",
    );
    let help = run(B_I, &with(help, study_loan()));
    assert_eq!(
        amounts(&help, B_I_KEYS),
        ["800.00", "376.00", "418.00", "794.00"]
    );
    assert_eq!(help["rates"]["back_payment_periods"], "8");
}

/// The 2024 and 2025 schedules' Robyn: $1,100 a week, then $1,200: $208 less
/// $175 = $33 x 8 = $264, $208 on the current pay, $472.
#[test]
fn robyn_method_b_i_gives_the_earlier_schedules_payg_figures() {
    for year in ["2024-25", "2025-26"] {
        let robyn = method_b_i(
            year,
            "1200.00",
            ["1100.00", "100.00", "175.00"],
            8,
            "weekly",
        );
        assert_eq!(
            amounts(&run(B_I, &robyn), B_I_KEYS),
            ["800.00", "264.00", "208.00", "472.00"],
            "{year}"
        );
    }
}

/// Example 3 (Laura, 2026): $1,800 a fortnight, $18,000 to date over 10 pays,
/// $2,480 of arrears: $1,800 gives $212, $95 a period, $1,895 gives $242, $30 x 26
/// = $780, limit $1,165, $780 on the arrears and $992 in all. The 2024 and 2025
/// schedules give $222, $252, $780 and $1,002.
#[test]
fn laura_method_b_ii_gives_the_ato_example_3() {
    let laura = |year| method_b_ii(year, "1800.00", "2480.00", ("18000.00", 10), "fortnightly");
    assert_eq!(
        amounts(&run(B_II, &laura("2026-27")), B_II_KEYS),
        [
            "1800.00", "212.00", "95.00", "242.00", "780.00", "1165.60", "780.00", "212.00",
            "992.00"
        ]
    );
    for year in ["2024-25", "2025-26"] {
        assert_eq!(
            amounts(&run(B_II, &laura(year)), B_II_KEYS),
            [
                "1800.00", "222.00", "95.00", "252.00", "780.00", "1165.60", "780.00", "222.00",
                "1002.00"
            ],
            "{year}"
        );
    }
}

/// Example 4 (Bradley, 2026): monthly salary $6,200, then $7,000, backdated
/// $10,400: $1,600 for 2 periods this year by B(i), $8,800 for last year by B(ii).
/// PAYG: B(i) $1,452 less $1,196 = $256 x 2 = $512; B(ii) average $7,000 gives
/// $1,452, $733 a period, $7,733 gives $1,686, $234 x 12 = $2,808. FS: B(i)
/// $182 less $61 = $121 x 2 = $242; B(ii) $290 less $182 = $108 x 12 = $1,296.
/// Limit $4,136; earnings $1,452 + $182; $6,492 in all.
#[test]
fn bradley_methods_b_i_and_b_ii_give_the_ato_example_4() {
    let back = method_b_i(
        "2026-27",
        "7000.00",
        ["6200.00", "800.00", "1196.00"],
        2,
        "monthly",
    );
    let prior = method_b_ii("2026-27", "7000.00", "8800.00", ("21000.00", 3), "monthly");
    assert_eq!(
        amounts(&run(B_I, &back), B_I_KEYS),
        ["1600.00", "512.00", "1452.00", "1964.00"]
    );
    let payg = run(B_II, &prior);
    assert_eq!(payg["amounts"]["withholding_for_the_year"], "2808.00");
    assert_eq!(
        payg["amounts"]["withholding_on_additional_payment"],
        "2808.00"
    );

    // With FS, each earlier period had $1,196 + $61 withheld.
    let back = with(
        method_b_i(
            "2026-27",
            "7000.00",
            ["6200.00", "800.00", "1257.00"],
            2,
            "monthly",
        ),
        study_loan(),
    );
    let back = run(B_I, &back);
    let prior = run(B_II, &with(prior, study_loan()));
    assert_eq!(
        amounts(&back, B_I_KEYS),
        ["1600.00", "754.00", "1634.00", "2388.00"]
    );
    assert_eq!(
        amounts(&prior, B_II_KEYS),
        [
            "7000.00", "1634.00", "733.00", "1976.00", "4104.00", "4136.00", "4104.00", "1634.00",
            "5738.00"
        ]
    );
    // Both methods in one pay count the earnings' amount once.
    let number = |amount: &str| amount.parse::<f64>().unwrap();
    let [earnings, on_back] = amounts(
        &back,
        ["withholding_on_earnings", "withholding_on_back_payment"],
    )
    .map(number);
    let [on_prior] = amounts(&prior, ["withholding_on_additional_payment"]).map(number);
    assert_eq!(earnings + on_back + on_prior, 6492.0);
}

/// The 2024 and 2025 schedules' Bradley: $4,600 a month, then $5,400. PAYG:
/// B(i) $962 less $706 = $256 x 2 = $512; B(ii) average $5,400 gives $962, $733,
/// $6,133 gives $1,200, $238 x 12 = $2,856.
#[test]
fn bradley_gives_the_earlier_schedules_payg_figures() {
    for year in ["2024-25", "2025-26"] {
        let back = method_b_i(
            year,
            "5400.00",
            ["4600.00", "800.00", "706.00"],
            2,
            "monthly",
        );
        assert_eq!(
            amounts(&run(B_I, &back), B_I_KEYS),
            ["1600.00", "512.00", "962.00", "1474.00"],
            "{year}"
        );
        let prior = method_b_ii(year, "5400.00", "8800.00", ("16200.00", 3), "monthly");
        let prior = run(B_II, &prior);
        assert_eq!(
            amounts(
                &prior,
                [
                    "withholding_on_average_and_share",
                    "withholding_for_the_year"
                ]
            ),
            ["1200.00", "2856.00"],
            "{year}"
        );
    }
}

/// Step 1 ignores the cents of the earnings, so a monthly amount ending in 33
/// cents does not gain the cent Schedule 1 adds: $4,346.33 is worked as $4,346
/// ($598), not as Schedule 1 works $4,346.33 ($602).
#[test]
fn method_a_ignores_the_cents_of_the_earnings_before_the_table() {
    let pay = run(A, &method_a("2026-27", "4346.33", "1200.00", 12, "monthly"));
    assert_eq!(
        amounts(&pay, ["earnings_used", "withholding_on_earnings"]),
        ["4346.00", "598.00"]
    );
    let schedule_1 = |earnings: &str| {
        let pay = json!({"earnings": earnings, "pay_period": "monthly", "scale": 2,
                         "year": "2026-27", "scope_confirmed": true});
        run("payg-withholding", &pay)["amounts"]["withholding"].clone()
    };
    assert_eq!(schedule_1("4346.00"), "598.00");
    assert_eq!(schedule_1("4346.33"), "602.00");
}

/// Step 3 ignores the cents of the share: $884 over 52 is $17, $883.99 is $16.
#[test]
fn method_a_ignores_the_cents_of_the_share() {
    let share = |bonus| {
        let pay = run(A, &method_a("2026-27", "1400.00", bonus, 52, "weekly"));
        pay["amounts"]["additional_payment_per_period"].clone()
    };
    assert_eq!(share("884.00"), "17.00");
    assert_eq!(share("883.99"), "16.00");
}

/// A commission for a defined period of less than 12 months may be divided by
/// the pay periods it relates to and the difference multiplied by the same:
/// $400 for 4 weeks on $1,400 a week is $100 a period, $1,500 gives $299, $32 x 4.
/// One pay period is refused, as is more than a year's 52, 26 or 12.
#[test]
fn method_a_spreads_over_the_pay_periods_given_from_2_to_a_year() {
    let pay = run(A, &method_a("2026-27", "1400.00", "400.00", 4, "weekly"));
    assert_eq!(
        amounts(&pay, A_KEYS),
        [
            "1400.00", "267.00", "100.00", "299.00", "128.00", "188.00", "128.00", "395.00"
        ]
    );
    assert_eq!(pay["rates"]["pay_periods"], "4");
    for (periods, pay, accepted) in [
        (json!(1), "weekly", false),
        (json!(2), "weekly", true),
        (json!(52), "weekly", true),
        (json!(53), "weekly", false),
        (json!(26), "fortnightly", true),
        (json!(27), "fortnightly", false),
        (json!(12), "monthly", true),
        (json!(13), "monthly", false),
        (json!("52"), "weekly", false),
        (json!(52.0), "weekly", false),
    ] {
        let facts = with(
            method_a("2026-27", "1400.00", "900.00", 2, pay),
            json!({"pay_periods": periods}),
        );
        if accepted {
            run(A, &facts);
        } else {
            assert_eq!(
                refusal(A, &facts),
                "input.pay_periods_invalid",
                "{periods} {pay}"
            );
        }
    }
}

/// The 47% limit binds when the marginal rate with the study loan component
/// exceeds it: $5,200.99 on $4,000 a week gives $57 x 52 = $2,964 before the
/// limit of $2,444.47, which becomes $2,444 with cents ignored.
#[test]
fn the_47_percent_limit_binds_with_cents_ignored() {
    let pay = with(
        method_a("2026-27", "4000.00", "5200.99", 52, "weekly"),
        study_loan(),
    );
    assert_eq!(
        amounts(&run(A, &pay), A_KEYS),
        [
            "4000.00", "1625.00", "100.00", "1682.00", "2964.00", "2444.47", "2444.00", "4069.00"
        ]
    );
    let average = with(
        method_b_ii("2026-27", "4000.00", "5200.99", ("40000.00", 10), "weekly"),
        study_loan(),
    );
    assert_eq!(
        amounts(
            &run(B_II, &average),
            [
                "withholding_for_the_year",
                "withholding_limit",
                "withholding_on_additional_payment"
            ]
        ),
        ["2964.00", "2444.47", "2444.00"]
    );
}

/// Method B(i) has no 47% limit; a negative total, when more was withheld
/// than the recalculation gives, is nil.
#[test]
fn method_b_i_takes_a_negative_total_as_nil() {
    // $1,600 a week gives $331; $400 was withheld, and the back payment is nil.
    let over = method_b_i(
        "2026-27",
        "1700.00",
        ["1600.00", "0.00", "400.00"],
        1,
        "weekly",
    );
    assert_eq!(
        amounts(&run(B_I, &over), B_I_KEYS),
        ["0.00", "0.00", "363.00", "363.00"]
    );
    // Periods net: $32 owed on one, $69 over on the other, so nil.
    let mut netted = method_b_i(
        "2026-27",
        "1700.00",
        ["1600.00", "100.00", "331.00"],
        1,
        "weekly",
    );
    netted["back_payment_periods"]
        .as_array_mut()
        .unwrap()
        .push(json!({"earnings": "1600.00", "back_payment": "0.00", "withheld": "400.00"}));
    assert_eq!(
        run(B_I, &netted)["amounts"]["withholding_on_back_payment"],
        "0.00"
    );
    // In either order: no period's difference is taken as nil on its own.
    netted["back_payment_periods"]
        .as_array_mut()
        .unwrap()
        .reverse();
    assert_eq!(
        run(B_I, &netted)["amounts"]["withholding_on_back_payment"],
        "0.00"
    );
}

/// At most 52 weekly, 26 fortnightly or 11 monthly earlier periods, and each
/// must be an object of exactly 3 decimal strings.
#[test]
fn method_b_i_refuses_a_malformed_list_of_periods() {
    let period = ["1600.00", "100.00", "331.00"];
    for (count, pay, accepted) in [
        (0, "weekly", false),
        (52, "weekly", true),
        (53, "weekly", false),
        (26, "fortnightly", true),
        (27, "fortnightly", false),
        (11, "monthly", true),
        (12, "monthly", false),
    ] {
        let facts = method_b_i("2026-27", "1700.00", period, count, pay);
        if accepted {
            run(B_I, &facts);
        } else {
            assert_eq!(
                refusal(B_I, &facts),
                "input.back_payment_periods_invalid",
                "{count} {pay}"
            );
        }
    }
    for periods in [
        json!({"earnings": "1600.00"}),
        json!([{"earnings": "1600.00", "back_payment": "100.00"}]),
        json!([{"earnings": "1600.00", "back_payment": "100.00", "withheld": "331.00", "date": "2026-07-07"}]),
        json!([{"earnings": 1600, "back_payment": "100.00", "withheld": "331.00"}]),
        json!([{"earnings": "1,600", "back_payment": "100.00", "withheld": "331.00"}]),
        json!(["1600.00"]),
    ] {
        let facts = with(
            method_b_i("2026-27", "1700.00", period, 1, "weekly"),
            json!({"back_payment_periods": periods}),
        );
        assert_eq!(
            refusal(B_I, &facts),
            "input.back_payment_periods_invalid",
            "{periods}"
        );
    }
    let negative = method_b_i(
        "2026-27",
        "1700.00",
        ["1600.00", "-100.00", "331.00"],
        1,
        "weekly",
    );
    assert_eq!(refusal(B_I, &negative), "input.amount_invalid");
}

/// Step 1 of Method B(ii) ignores the cents of the average.
#[test]
fn method_b_ii_ignores_the_cents_of_the_average() {
    let average = |to_date| {
        let pay = method_b_ii(
            "2026-27",
            "1800.00",
            "2480.00",
            (to_date, 10),
            "fortnightly",
        );
        run(B_II, &pay)["amounts"]["average_total_earnings"].clone()
    };
    assert_eq!(average("18009.99"), "1800.00");
    assert_eq!(average("18010.00"), "1801.00");
}

/// Earlier Method B(ii) payments in the year join this one at step 3, and
/// what was withheld from them comes off at step 8: Laura's $2,480 paid twice
/// gives $190 a period, $1,990 gives $272, $60 x 26 = $1,560, less the $780
/// withheld before. More withheld before than that gives nil.
#[test]
fn method_b_ii_counts_earlier_payments_and_their_withholding() {
    let laura = method_b_ii(
        "2026-27",
        "1800.00",
        "2480.00",
        ("18000.00", 10),
        "fortnightly",
    );
    let again = with(
        laura.clone(),
        json!({"earlier_additional_payments": "2480.00", "earlier_additional_withholding": "780.00"}),
    );
    assert_eq!(
        amounts(&run(B_II, &again), B_II_KEYS),
        [
            "1800.00", "212.00", "190.00", "272.00", "1560.00", "1165.60", "780.00", "212.00",
            "992.00"
        ]
    );
    let over = with(laura, json!({"earlier_additional_withholding": "1000.00"}));
    assert_eq!(
        run(B_II, &over)["amounts"]["withholding_on_additional_payment"],
        "0.00"
    );
}

/// Pay periods to date run from 1 to the most a year holds: 53 weekly, 27
/// fortnightly or 12 monthly. A year of 53 or 27 pays still divides the
/// additional payments by 52 or 26: $2,480 is $47 or $95 a period.
#[test]
fn method_b_ii_takes_pay_periods_to_date_up_to_a_years_pays() {
    for (pays, pay, share) in [
        (0, "weekly", None),
        (1, "weekly", Some("47.00")),
        (53, "weekly", Some("47.00")),
        (54, "weekly", None),
        (27, "fortnightly", Some("95.00")),
        (28, "fortnightly", None),
        (12, "monthly", Some("206.00")),
        (13, "monthly", None),
    ] {
        let facts = method_b_ii("2026-27", "1800.00", "2480.00", ("18000.00", pays), pay);
        if let Some(share) = share {
            assert_eq!(
                run(B_II, &facts)["amounts"]["additional_payments_per_period"],
                share,
                "{pays} {pay}"
            );
        } else {
            assert_eq!(
                refusal(B_II, &facts),
                "input.pay_periods_invalid",
                "{pays} {pay}"
            );
        }
    }
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "table-driven integration test covering statutory and boundary cases"
)]
fn every_method_refuses_what_it_does_not_cover() {
    let cases = [
        (A, method_a("2026-27", "1400.00", "900.00", 52, "weekly")),
        (
            B_I,
            method_b_i(
                "2026-27",
                "1700.00",
                ["1600.00", "100.00", "331.00"],
                8,
                "weekly",
            ),
        ),
        (
            B_II,
            method_b_ii(
                "2026-27",
                "1800.00",
                "2480.00",
                ("18000.00", 10),
                "fortnightly",
            ),
        ),
    ];
    for (command, facts) in cases {
        // Method B(i) refuses a 2025-26 study loan before asking for its date.
        let undated_2025_26 = if command == B_I {
            "period.unsupported"
        } else {
            "input.missing_field"
        };
        for (overrides, code) in [
            (json!({"scope_confirmed": false}), "scope.not_confirmed"),
            (json!({"year": "2027-28"}), "period.unsupported"),
            (json!({"year": "2023-24"}), "period.unsupported"),
            (json!({"scale": 4}), "input.tax_scale_unsupported"),
            (
                json!({"pay_period": "quarterly"}),
                "input.pay_period_invalid",
            ),
            (json!({"study_loan": "yes"}), "input.flag_invalid"),
            (json!({"earnings": "1400.001"}), "input.amount_invalid"),
            (
                json!({"study_loan": true, "year": "2024-25"}),
                "period.unsupported",
            ),
            (
                json!({"study_loan": true, "year": "2025-26"}),
                undated_2025_26,
            ),
            // A field the method does not take is refused, never ignored.
            (json!({"back_payment": "100.00"}), "input.field_unknown"),
            (json!({"defined_period": true}), "input.field_unknown"),
        ] {
            assert_eq!(
                refusal(command, &with(facts.clone(), overrides.clone())),
                code,
                "{command} {overrides}"
            );
        }
    }
}

/// Each catalogue example runs as given and is the ATO's example 1, 2 or 3.
#[test]
fn the_catalogue_examples_are_the_ato_examples() {
    let catalogue = api::evaluate("worksheet-catalogue", &json!({})).unwrap();
    for (command, kind, total) in [
        (A, "schedule_5_method_a", "641.00"),
        (B_I, "schedule_5_method_b_i", "794.00"),
        (B_II, "schedule_5_method_b_ii", "992.00"),
    ] {
        let entry = &catalogue[kind];
        let mut facts = entry["example"]["facts"].clone();
        facts.as_object_mut().unwrap().remove("kind");
        assert_eq!(
            run(command, &facts)["amounts"]["withholding"],
            total,
            "{kind}"
        );
        let periods = entry["supported_periods"].as_array().unwrap();
        let ids: Vec<&str> = periods.iter().map(|p| p["id"].as_str().unwrap()).collect();
        assert_eq!(ids, ["2024-25", "2025-26", "2026-27"], "{kind}");
        assert_eq!(entry["source_checked"], "2026-11-14", "{kind}");
    }
}

/// R3511: Schedule 5 Method A using Schedule 9 (NAT 4466) for seniors and
/// pensioners across all status columns (single, illness_separated, couple),
/// Medicare levy exemptions (none, full, half), optional Schedule 8 study-loan
/// component, 47% combined withholding limit, and refusal boundaries.
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "table-driven integration test covering statutory and boundary cases"
)]
fn schedule_9_method_a_covers_statuses_exemptions_study_loan_cap_and_refusals() {
    let senior_bonus = |earnings: &str,
                        additional: &str,
                        pay_periods: i64,
                        pay_period: &str,
                        status: &str,
                        exemption: &str,
                        study_loan: bool,
                        year: &str,
                        pay_date: Option<&str>| {
        let mut facts = json!({
            "earnings": earnings,
            "additional_payment": additional,
            "pay_periods": pay_periods,
            "pay_period": pay_period,
            "status": status,
            "medicare_levy_exemption": exemption,
            "schedule_9_declaration_confirmed": true,
            "study_loan": study_loan,
            "year": year,
            "scope_confirmed": true,
        });
        if let Some(date) = pay_date {
            facts["pay_date"] = json!(date);
        }
        facts
    };

    // Verify Schedule 9 Method A against direct Schedule 9 calls and derive
    // across single, illness_separated and couple, and none, full and half
    // Medicare levy exemptions (scales 1..=9).
    for (status, exemption, expected_scale) in [
        ("single", "none", "1"),
        ("illness_separated", "none", "2"),
        ("couple", "none", "3"),
        ("single", "full", "4"),
        ("couple", "full", "6"),
        ("single", "half", "7"),
        ("illness_separated", "half", "8"),
    ] {
        let facts = senior_bonus(
            "1000.00", "2600.00", 52, "weekly", status, exemption, false, "2026-27", None,
        );
        let out = run(A, &facts);
        assert_eq!(out["rates"]["table"], "schedule_9");
        assert_eq!(out["rates"]["status"], status);
        assert_eq!(out["rates"]["medicare_levy_exemption"], exemption);
        assert_eq!(out["rates"]["scale"], expected_scale);

        // Cross-check steps 2 and 5 directly against seniors-pensioners-withholding.
        let s9 = |e: &str| {
            api::evaluate(
                "seniors-pensioners-withholding",
                &json!({
                    "earnings": e, "pay_period": "weekly", "status": status,
                    "medicare_levy_exemption": exemption, "year": "2026-27",
                    "scope_confirmed": true
                }),
            )
            .unwrap()["amounts"]["withholding"]
                .clone()
        };
        assert_eq!(out["amounts"]["withholding_on_earnings"], s9("1000.00"));
        assert_eq!(
            out["amounts"]["withholding_on_earnings_and_share"],
            s9("1050.00")
        );

        // Audit trail (derive) must cite Schedule 9 (NAT 4466), never Schedule 1.
        let doc = api::evaluate("derive", &json!({"command": A, "input": facts})).unwrap();
        assert_eq!(doc["result"].to_string(), out.to_string());
        let steps = doc["steps"].as_array().unwrap();
        for id in [
            "withholding_on_earnings",
            "withholding_on_earnings_and_share",
        ] {
            let step = steps.iter().find(|s| s["id"] == id).unwrap();
            let auth = step["authority"].as_str().unwrap();
            assert!(auth.contains("Schedule 9 (NAT 4466)"), "{id}: {auth}");
            assert!(!auth.contains("Schedule 1"), "{id}: {auth}");
        }
    }

    // Schedule 9 + HELP debt (Schedule 8 component with payment-date-dependent coefficients):
    // 2025-26 with pay_date >= 2025-09-24 and 2026-27.
    for (year, pay_date) in [("2026-27", None), ("2025-26", Some("2025-10-01"))] {
        let facts = senior_bonus(
            "1800.00", "5200.00", 52, "weekly", "single", "none", true, year, pay_date,
        );
        let out = run(A, &facts);
        let mut s9_in = json!({
            "earnings": "1800.00", "pay_period": "weekly", "status": "single",
            "medicare_levy_exemption": "none", "study_loan": true, "year": year,
            "scope_confirmed": true
        });
        if let Some(d) = pay_date {
            s9_in["pay_date"] = json!(d);
        }
        let base_w = api::evaluate("seniors-pensioners-withholding", &s9_in).unwrap()["amounts"]
            ["withholding"]
            .clone();
        s9_in["earnings"] = json!("1900.00");
        let plus_w = api::evaluate("seniors-pensioners-withholding", &s9_in).unwrap()["amounts"]
            ["withholding"]
            .clone();
        assert_eq!(out["amounts"]["withholding_on_earnings"], base_w);
        assert_eq!(out["amounts"]["withholding_on_earnings_and_share"], plus_w);
        // Also verify without study_loan yields strictly less withholding on earnings.
        let no_loan = run(
            A,
            &senior_bonus(
                "1800.00", "5200.00", 52, "weekly", "single", "none", false, year, None,
            ),
        );
        assert_ne!(
            out["amounts"]["withholding_on_earnings"],
            no_loan["amounts"]["withholding_on_earnings"]
        );
        let doc = api::evaluate("derive", &json!({"command": A, "input": facts})).unwrap();
        assert_eq!(doc["result"].to_string(), out.to_string());
    }

    // Fortnightly Schedule 9 bonus (covers 26-period branch).
    let fortnightly = run(
        A,
        &senior_bonus(
            "2000.00",
            "2600.00",
            26,
            "fortnightly",
            "couple",
            "none",
            false,
            "2026-27",
            None,
        ),
    );
    assert_eq!(fortnightly["period"], "2026-27 fortnightly");
    assert_eq!(fortnightly["rates"]["table"], "schedule_9");

    // Schedule 9 + HELP debt near/above 47% cap: combined additional-payment withholding capped at 47%.
    let capped = run(
        A,
        &senior_bonus(
            "4000.00", "10400.00", 52, "weekly", "single", "none", true, "2026-27", None,
        ),
    );
    // 47% of $10,400 = $4,888.00; Schedule 9 top rate (47%) + Schedule 8 (10%) exceeds 47%.
    assert_eq!(capped["amounts"]["withholding_limit"], "4888.00");
    assert_eq!(
        capped["amounts"]["withholding_on_additional_payment"],
        "4888.00"
    );

    // Quarterly Schedule 9 bonus is refused with the NAT 4466 statutory message.
    let quarterly = api::evaluate_coded(
        A,
        &senior_bonus(
            "1000.00",
            "2000.00",
            4,
            "quarterly",
            "single",
            "none",
            false,
            "2026-27",
            None,
        ),
    )
    .unwrap_err();
    assert_eq!(quarterly.code, "input.pay_period_invalid");
    assert!(quarterly.message.contains("Schedule 9 (NAT 4466)"));

    // Conflicting scale and Schedule 9 inputs are refused.
    let mut conflict = senior_bonus(
        "1000.00", "2600.00", 52, "weekly", "single", "none", false, "2026-27", None,
    );
    conflict["scale"] = json!(2);
    assert_eq!(refusal(A, &conflict), "input.field_unknown");

    // Schedule 9 without required declaration confirmation (omitted or false) is refused.
    let mut undeclared = senior_bonus(
        "1000.00", "2600.00", 52, "weekly", "single", "none", false, "2026-27", None,
    );
    undeclared
        .as_object_mut()
        .unwrap()
        .remove("schedule_9_declaration_confirmed");
    assert_eq!(refusal(A, &undeclared), "scope.not_confirmed");
    undeclared["schedule_9_declaration_confirmed"] = json!(false);
    assert_eq!(refusal(A, &undeclared), "scope.not_confirmed");
    undeclared["schedule_9_declaration_confirmed"] = json!("yes");
    assert_eq!(refusal(A, &undeclared), "input.flag_invalid");

    // Missing status, missing medicare_levy_exemption, or neither scale nor Schedule 9 are refused.
    let mut no_status = senior_bonus(
        "1000.00", "2600.00", 52, "weekly", "single", "none", false, "2026-27", None,
    );
    no_status.as_object_mut().unwrap().remove("status");
    assert_eq!(refusal(A, &no_status), "input.missing_field");

    let mut no_exemption = senior_bonus(
        "1000.00", "2600.00", 52, "weekly", "single", "none", false, "2026-27", None,
    );
    no_exemption
        .as_object_mut()
        .unwrap()
        .remove("medicare_levy_exemption");
    assert_eq!(refusal(A, &no_exemption), "input.missing_field");

    let neither = json!({
        "earnings": "1000.00",
        "additional_payment": "2600.00",
        "pay_periods": 52,
        "pay_period": "weekly",
        "study_loan": false,
        "year": "2026-27",
        "scope_confirmed": true,
    });
    assert_eq!(refusal(A, &neither), "input.missing_field");
}

/// Independent statutory assertions for Schedule 9 scales 5 and 9, fortnightly
/// and monthly Method A, Schedule 8 23 vs 24 September 2025 commencement,
/// invalid status/exemption validation, and fractional/exact 47% cap edges.
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "table-driven integration test covering statutory and boundary cases"
)]
fn schedule_9_method_a_independent_statutory_and_boundary_checks() {
    let s9 = |e: &str, add: &str, n: i64, p: &str, st: &str, ex: &str, loan: bool, y: &str| {
        json!({
            "earnings": e, "additional_payment": add, "pay_periods": n, "pay_period": p,
            "status": st, "medicare_levy_exemption": ex, "schedule_9_declaration_confirmed": true,
            "study_loan": loan, "year": y, "scope_confirmed": true,
        })
    };
    // Scale 5 (illness_separated + full, weekly): 0.4277*900.99-307.9976=$77, 0.4277*950.99-307.9976=$99.
    let s5_in = s9(
        "900.00",
        "2600.00",
        52,
        "weekly",
        "illness_separated",
        "full",
        false,
        "2026-27",
    );
    let s5 = run(A, &s5_in);
    assert_eq!(s5["rates"]["scale"], "5");
    assert_eq!(s5["amounts"]["withholding_on_earnings"], "77.00");
    assert_eq!(
        s5["amounts"]["withholding_on_additional_payment"],
        "1144.00"
    );
    assert_eq!(s5["amounts"]["withholding"], "1221.00");
    let s5_doc = api::evaluate("derive", &json!({"command": A, "input": s5_in})).unwrap();
    assert_eq!(s5_doc["result"].to_string(), s5.to_string());

    // Scale 9 (couple + half, weekly): 0.3527*1200.99-244.4452=$179, 0.3527*1250.99-244.4452=$197.
    let s9_in = s9(
        "1200.00", "2600.00", 52, "weekly", "couple", "half", false, "2026-27",
    );
    let s9_out = run(A, &s9_in);
    assert_eq!(s9_out["rates"]["scale"], "9");
    assert_eq!(s9_out["amounts"]["withholding_on_earnings"], "179.00");
    assert_eq!(
        s9_out["amounts"]["withholding_on_additional_payment"],
        "936.00"
    );
    assert_eq!(s9_out["amounts"]["withholding"], "1115.00");
    let s9_doc = api::evaluate("derive", &json!({"command": A, "input": s9_in})).unwrap();
    assert_eq!(s9_doc["result"].to_string(), s9_out.to_string());

    // Fortnightly (couple, none, scale 3): $2,000 -> $266, $2,100 -> $306; (306-266)*26 = $1,040.
    let fn_out = run(
        A,
        &s9(
            "2000.00",
            "2600.00",
            26,
            "fortnightly",
            "couple",
            "none",
            false,
            "2026-27",
        ),
    );
    assert_eq!(fn_out["amounts"]["withholding_on_earnings"], "266.00");
    assert_eq!(
        fn_out["amounts"]["withholding_on_additional_payment"],
        "1040.00"
    );
    assert_eq!(fn_out["amounts"]["withholding"], "1306.00");

    // Monthly (single, none, scale 1): $4,000 -> $381, $4,500 -> $641; extra $3,120 capped at 47% ($2,820).
    let mo_out = run(
        A,
        &s9(
            "4000.00", "6000.00", 12, "monthly", "single", "none", false, "2026-27",
        ),
    );
    assert_eq!(mo_out["amounts"]["withholding_on_earnings"], "381.00");
    assert_eq!(
        mo_out["amounts"]["withholding_on_additional_payment"],
        "2820.00"
    );
    assert_eq!(mo_out["amounts"]["withholding"], "3201.00");

    // 2025-26 Schedule 8 commencement: 23 Sep 2025 refused, 24 Sep 2025 accepted.
    let mut s8_25 = s9(
        "1800.00", "5200.00", 52, "weekly", "single", "none", true, "2025-26",
    );
    s8_25["pay_date"] = json!("2025-09-23");
    assert_eq!(refusal(A, &s8_25), "payg.pay_date_before_schedule");
    s8_25["pay_date"] = json!("2025-09-24");
    assert!(api::evaluate(A, &s8_25).is_ok());

    // Invalid status and Medicare levy exemption refused with specific codes.
    assert_eq!(
        refusal(
            A,
            &s9(
                "1000.00", "2600.00", 52, "weekly", "married", "none", false, "2026-27"
            )
        ),
        "input.status_invalid"
    );
    assert_eq!(
        refusal(
            A,
            &s9(
                "1000.00", "2600.00", 52, "weekly", "single", "quarter", false, "2026-27"
            )
        ),
        "input.medicare_levy_exemption_invalid"
    );

    // 47% cap: fractional-dollar limit ($1,001 * 0.47 = $470.47 -> $470.00) and exact equality ($5,200 * 0.47 = $2,444.00).
    let frac = run(
        A,
        &s9(
            "4000.00", "1001.00", 52, "weekly", "single", "none", true, "2026-27",
        ),
    );
    assert_eq!(frac["amounts"]["withholding_limit"], "470.47");
    assert_eq!(
        frac["amounts"]["withholding_on_additional_payment"],
        "470.00"
    );
    let exact = run(
        A,
        &s9(
            "4000.00", "5200.00", 52, "weekly", "single", "none", false, "2026-27",
        ),
    );
    assert_eq!(exact["amounts"]["withholding_before_limit"], "2444.00");
    assert_eq!(exact["amounts"]["withholding_limit"], "2444.00");
    assert_eq!(
        exact["amounts"]["withholding_on_additional_payment"],
        "2444.00"
    );
}
