// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! The chattel mortgage schedule: a stated or implicit rate, the schedule and
//! its printable table, interest by income year and the purchaser's input tax
//! credit on the price, worked by hand at 1% a month or week, against the
//! closed-form annuity payment and the ATO's Darren example
//! (docs/calculation-evidence.md#chattel-mortgage-schedule).
use australian_tax_calculators::api;
use serde_json::{Value, json};

/// $1,000 financed at 12% a year (1% a month), 3 monthly instalments in
/// arrears, no balloon, from 15 July 2026. A `null` override drops the input.
fn input(overrides: Value) -> Value {
    let mut input = json!({
        "amount_financed": "1000.00", "annual_rate": "0.12", "instalments": 3,
        "balloon": "0.00", "timing": "in_arrears", "start_date": "2026-07-15",
        "year": "2026-27", "scope_confirmed": true,
    });
    for (k, v) in overrides.as_object().unwrap() {
        if v.is_null() {
            input.as_object_mut().unwrap().remove(k);
        } else {
            input[k] = v.clone();
        }
    }
    input
}

fn run(overrides: Value) -> Value {
    let input = input(overrides);
    let result = api::evaluate("chattel-mortgage-schedule", &input).unwrap();
    // derive gives the same result.
    let envelope = json!({"command": "chattel-mortgage-schedule", "input": input});
    let doc = api::evaluate("derive", &envelope).unwrap();
    assert_eq!(doc["result"], result, "derive {input}");
    result
}

fn code(overrides: Value) -> &'static str {
    api::evaluate_coded("chattel-mortgage-schedule", &input(overrides))
        .unwrap_err()
        .code
}

fn amount<'a>(result: &'a Value, key: &str) -> &'a str {
    result["amounts"][key].as_str().unwrap()
}

fn column<'a>(result: &'a Value, key: &str) -> Vec<&'a str> {
    result["schedule"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row[key].as_str().unwrap())
        .collect()
}

/// By hand: 1.01^3 = 1.030301, so the level instalment is
/// 10 x 1.030301 / 0.030301 = $340.0221..., $340.02. Month 1 charges $10.00
/// and leaves $669.98; month 2 $6.6998, leaving $336.6598; month 3 $3.366598,
/// leaving $0.006398 after $340.02, so the last instalment is $340.03. The
/// interest to date shows $10.00, $16.70 and $20.07.
#[test]
fn a_stated_rate_sets_the_instalment_and_the_last_absorbs_the_rounding() {
    let r = run(json!({}));
    for (key, value) in [
        ("amount_financed", "1000.00"),
        ("instalment", "340.02"),
        ("final_adjustment", "0.01"),
        ("total_payments", "1020.07"),
        ("total_interest", "20.07"),
    ] {
        assert_eq!(amount(&r, key), value, "{key}");
    }
    assert_eq!(column(&r, "interest"), ["10.00", "6.70", "3.37"]);
    assert_eq!(column(&r, "payment"), ["340.02", "340.02", "340.03"]);
    assert_eq!(column(&r, "principal"), ["330.02", "333.32", "336.66"]);
    assert_eq!(column(&r, "closing"), ["669.98", "336.66", "0.00"]);
    assert_eq!(r["rates"]["monthly_rate"], "0.0100000000000000");
    assert_eq!(r["rates"]["nominal_annual_rate"], "0.1200000000000000");
    let printed = r["statement"].as_str().unwrap();
    assert!(
        printed.starts_with("| Instalment | Period end |"),
        "{printed}"
    );
    assert!(
        printed.contains(
            "| 3 | 2026-10-15 | 2026-10-15 | 336.66 | 3.37 | 340.03 | 0.00 | 336.66 | 0.00 |"
        ),
        "{printed}"
    );
}

/// A balloon equal to the amount financed leaves an interest-only loan: at
/// 1% a month on $10,000 each instalment is the month's $100.00 of interest.
/// Weekly at 52% a year is 1% a week, so $10.00 on $1,000.
#[test]
fn an_interest_only_loan_pays_the_interest_and_the_balloon_repays_it() {
    let r = run(json!({"amount_financed": "10000.00", "balloon": "10000.00"}));
    assert_eq!(amount(&r, "instalment"), "100.00");
    assert_eq!(amount(&r, "final_adjustment"), "0.00");
    assert_eq!(column(&r, "interest"), ["100.00", "100.00", "100.00"]);
    assert_eq!(column(&r, "balloon"), ["0.00", "0.00", "10000.00"]);
    assert_eq!(r["balloon_date"], "2026-10-15");
    let r = run(
        json!({"annual_rate": "0.52", "frequency": "weekly", "instalments": 2,
                       "balloon": "1000.00"}),
    );
    assert_eq!(amount(&r, "instalment"), "10.00");
    assert_eq!(column(&r, "period_end"), ["2026-07-22", "2026-07-29"]);
    assert_eq!(r["rates"]["weekly_rate"], "0.0100000000000000");
}

/// Rounding can leave less than half a cent owed to the borrower, which is nil and
/// not -0.00. At 1% a month over 2 months, $202.00 leaves exactly half a cent:
/// 202 x 1.0201 - 102.52 x 2.01 = 206.0602 - 206.0652 = -0.005, so -$0.01.
#[test]
fn a_small_negative_balance_at_the_end_is_nil_or_a_whole_cent() {
    let nil = run(
        json!({"amount_financed": "1006.72", "annual_rate": "0.0797",
                         "instalments": 2, "balloon": "155.96"}),
    );
    assert_eq!(amount(&nil, "final_adjustment"), "0.00");
    let half = run(json!({"amount_financed": "202.00", "annual_rate": "0.12",
                          "instalments": 2, "balloon": "0.00"}));
    assert_eq!(amount(&half, "instalment"), "102.52");
    assert_eq!(amount(&half, "final_adjustment"), "-0.01");
    assert_eq!(column(&half, "payment"), ["102.52", "102.51"]);
}

/// The closed-form annuity payment, A = (P - B v^n) r / (1 - v^n) with
/// v = 1 / (1 + r), as a spreadsheet's PMT(0.0799/12, 60, -45000, 5000)
/// gives it, worked separately in exact fractions: $844.1560..., so $844.16,
/// with the balance left at the end -$0.29 and the interest $10,649.31. Given
/// that instalment instead, the rate the payments imply is 7.99% again.
#[test]
fn the_instalment_matches_the_closed_form_annuity_payment() {
    let facts = json!({"amount_financed": "45000.00", "annual_rate": "0.0799",
                       "instalments": 60, "balloon": "5000.00"});
    let r = run(facts);
    assert_eq!(amount(&r, "instalment"), "844.16");
    assert_eq!(amount(&r, "final_adjustment"), "-0.29");
    assert_eq!(amount(&r, "total_interest"), "10649.31");
    assert_eq!(column(&r, "payment").last(), Some(&"843.87"));
    let implicit = run(json!({"amount_financed": "45000.00", "annual_rate": null,
                              "instalment": "844.16", "instalments": 60, "balloon": "5000.00"}));
    let nominal: f64 = implicit["rates"]["nominal_annual_rate"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();
    assert!((nominal - 0.0799).abs() < 0.00001, "{nominal}");
    assert!(implicit["rates"].get("implicit_monthly_rate").is_some());
    // 104 weekly instalments of $20,000 at 6.5%: $205.1984..., so $205.20.
    let weekly = run(
        json!({"amount_financed": "20000.00", "annual_rate": "0.065",
                            "frequency": "weekly", "instalments": 104}),
    );
    assert_eq!(amount(&weekly, "instalment"), "205.20");
    assert_eq!(amount(&weekly, "final_adjustment"), "-0.17");
    assert_eq!(amount(&weekly, "total_interest"), "1340.63");
}

/// Given the instalment, the rate is found as hire-purchase-schedule finds
/// it: $100 twice and a $1,000 balloon on $1,000 is exactly 10% a month, in
/// arrears; in advance the first instalment pays no interest.
#[test]
fn an_instalment_given_implies_the_rate() {
    let r = run(
        json!({"annual_rate": null, "instalment": "100.00", "instalments": 2,
                       "balloon": "1000.00"}),
    );
    assert_eq!(column(&r, "interest"), ["100.00", "100.00"]);
    assert_eq!(r["rates"]["implicit_monthly_rate"], "0.1000000000000000");
    assert!(r["amounts"].get("instalment").is_none());
    let r = run(
        json!({"annual_rate": null, "instalment": "100.00", "instalments": 2,
                       "balloon": "979.00", "timing": "in_advance"}),
    );
    assert_eq!(column(&r, "interest"), ["90.00", "89.00"]);
}

/// 12 monthly instalments from 15 July 2026: periods 1 to 11 fall in
/// 2026-27, and period 12, 15 June to 15 July 2027, spans 30 June with 16
/// days before 1 July and 14 from it.
#[test]
fn interest_is_totalled_by_income_year_with_the_period_across_30_june_apart() {
    let r = run(json!({"amount_financed": "12000.00", "instalments": 12}));
    let years = r["interest_by_income_year"].as_array().unwrap();
    assert_eq!(years.len(), 1);
    assert_eq!(years[0]["income_year"], "2026-27");
    assert_eq!(years[0]["last_instalment"], 11);
    let across = &r["interest_across_30_june"][0];
    assert_eq!(across["instalment"], 12);
    assert_eq!(across["income_years"], json!(["2026-27", "2027-28"]));
    assert_eq!(across["days"], json!([16, 14]));
    let interest: Vec<f64> = column(&r, "interest")
        .iter()
        .map(|v| v.parse().unwrap())
        .collect();
    let year: f64 = years[0]["interest"].as_str().unwrap().parse().unwrap();
    let sum: f64 = interest[..11].iter().sum();
    assert!((year - sum).abs() < 0.001);
}

/// Darren's example ('Purchasing a motor vehicle'): a car for $91,242.80
/// including $8,075.91 GST and $2,407.80 luxury car tax, first used in
/// 2026-27 and worth more than the $69,883 car limit, so the credit is at most
/// 1/11 of it, $6,353, and $3,176.50 at 50%. Bought with a $10,000 deposit
/// and $81,242.80 lent, the loan's interest gives no credit.
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "table-driven integration test covering statutory and boundary cases"
)]
fn darren_s_car_credit_is_capped_at_one_eleventh_of_the_car_limit() {
    let gst = |purpose: &str, basis: &str| {
        json!({"registered": true, "accounting_basis": basis, "creditable_purpose": purpose,
               "asset": "passenger_car", "first_used_year": "2026-27",
               "gst_inclusive_market_value": "91242.80", "luxury_car_tax": "2407.80",
               "quotes_abn_for_luxury_car_tax": false})
    };
    let facts = |purpose: &str, basis: &str| {
        json!({"amount_financed": "81242.80", "deposit": "10000.00", "annual_rate": "0.0799",
               "instalments": 60, "gst": gst(purpose, basis)})
    };
    let r = run(facts("1", "accruals"));
    for (key, value) in [
        ("price", "91242.80"),
        ("gst_payable", "8075.91"),
        ("full_input_tax_credit", "6353.00"),
        ("input_tax_credit", "6353.00"),
    ] {
        assert_eq!(amount(&r, key), value, "{key}");
    }
    assert!(r["amounts"].get("credit_on_interest").is_none());
    assert_eq!(r["rates"]["car_limit"], "69883");
    for (year, date, first_use, credit) in [
        ("2022-23", "2022-07-01", "2022-23", "5885.55"),
        ("2022-23", "2023-06-30", "2022-23", "5885.55"),
        ("2022-23", "2023-06-30", "2023-24", "6191.64"),
        ("2023-24", "2023-07-01", "2023-24", "6191.64"),
        ("2023-24", "2024-06-30", "2022-23", "5885.55"),
    ] {
        let mut earlier = facts("1", "accruals");
        earlier["year"] = json!(year);
        earlier["start_date"] = json!(date);
        earlier["gst"]["first_used_year"] = json!(first_use);
        let schedule = run(earlier);
        let scope = schedule["scope"].as_str().unwrap();
        assert!(scope.contains("$64,741 for 2022-23") && scope.contains("$68,108 for 2023-24"));
        assert_eq!(amount(&schedule, "input_tax_credit"), credit, "{date}");
    }
    let said = r["gst"]["attributable"].as_str().unwrap();
    assert!(
        said.contains("s 29-10(1)") && said.contains("issue 1.21"),
        "{said}"
    );
    let notes = r["gst"]["notes"].to_string();
    assert!(notes.contains("s 40-5(1)"), "{notes}");
    let half = run(facts("0.5", "cash"));
    assert_eq!(amount(&half, "input_tax_credit"), "3176.50");
    let said = half["gst"]["attributable"].as_str().unwrap();
    assert!(said.contains("s 29-10(2)(a)"), "{said}");
    assert_eq!(half["gst"]["purchase_date"], "2026-07-15");
    // Quoting an ABN, the cap does not apply (s 69-10(1)(b)).
    let mut quoting = facts("1", "accruals");
    quoting["gst"]["quotes_abn_for_luxury_car_tax"] = json!(true);
    assert_eq!(amount(&run(quoting), "input_tax_credit"), "8075.91");
}

/// Goods that are not a car: 1/11 of the $33,000 price, $3,000.00, and
/// $1,500.00 at 50%; nothing on the interest. Unregistered, the credit is nil.
#[test]
fn other_goods_give_one_eleventh_of_the_price() {
    let gst = json!({"registered": true, "accounting_basis": "accruals",
                     "creditable_purpose": "0.5", "asset": "other"});
    let r = run(json!({"amount_financed": "30000.00", "trade_in": "3000.00",
                       "instalments": 36, "gst": gst}));
    assert_eq!(amount(&r, "price"), "33000.00");
    assert_eq!(amount(&r, "gst_payable"), "3000.00");
    assert_eq!(amount(&r, "input_tax_credit"), "1500.00");
    let r = run(json!({"gst": {"registered": false}}));
    assert_eq!(amount(&r, "input_tax_credit"), "0.00");
    let r = run(json!({}));
    assert_eq!(r["gst"], json!({"computed": false, "missing": ["gst"]}));
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "table-driven integration test covering statutory and boundary cases"
)]
fn input_the_schedule_cannot_represent_is_refused() {
    let instalment = json!({"instalment": "340.02"});
    assert_eq!(code(instalment), "chattel_mortgage.terms_conflict");
    assert_eq!(
        code(json!({"annual_rate": null})),
        "chattel_mortgage.terms_conflict"
    );
    assert_eq!(
        code(json!({"timing": "in_advance"})),
        "chattel_mortgage.stated_rate_unsupported"
    );
    assert_eq!(
        code(json!({"frequency": "fortnightly"})),
        "chattel_mortgage.stated_rate_unsupported"
    );
    assert_eq!(
        code(json!({"instalments": 1, "balloon": "2000.00"})),
        "chattel_mortgage.balloon_too_large"
    );
    // $1.46 over 30 years at 1% a month: $0.0150... rounds up to $0.02,
    // overpaying by $17.41 by the end.
    assert_eq!(
        code(json!({"amount_financed": "1.46", "instalments": 360})),
        "chattel_mortgage.final_instalment_unsupported"
    );
    // $50,000 over 30 years at 50% a year: $2,083.3333... rounds down to
    // $2,083.33, and the 1/3 cent unpaid each month compounds to $242,950.50
    // by the end, more than a whole instalment.
    let compounded = json!({"amount_financed": "50000.00", "annual_rate": "0.50",
                            "instalments": 360});
    assert_eq!(
        code(compounded),
        "chattel_mortgage.final_instalment_unsupported"
    );
    // At 30% the $678.01 left is less than the $1,250.17 instalment.
    let r = run(json!({"amount_financed": "50000.00", "annual_rate": "0.30",
                       "instalments": 360}));
    assert_eq!(amount(&r, "final_adjustment"), "678.01");
    assert_eq!(
        code(json!({"annual_rate": "1.5"})),
        "input.fraction_invalid"
    );
    assert_eq!(
        code(json!({"amount_financed": "0.00"})),
        "hire_purchase.amount_nil"
    );
    assert_eq!(
        code(json!({"start_date": "2026-06-30"})),
        "hire_purchase.start_outside_year"
    );
    assert_eq!(
        code(json!({"instalments": 361})),
        "hire_purchase.instalments_unsupported"
    );
    assert_eq!(code(json!({"segments": []})), "input.field_unknown");
    assert_eq!(code(json!({"payout": {}})), "input.field_unknown");
    let car = json!({"registered": true, "accounting_basis": "cash", "creditable_purpose": "1",
                     "asset": "passenger_car", "first_used_year": "2027-28",
                     "gst_inclusive_market_value": "1000.00", "luxury_car_tax": "0.00",
                     "quotes_abn_for_luxury_car_tax": false});
    assert_eq!(code(json!({"gst": car})), "hire_purchase.car_limit_unknown");
}

/// The calendar year 2026 as a December balancer's substituted accounting
/// period (ITAA 1936 s 18), in lieu of the 2026-27 income year (PS LA 2007/21
/// para 4A).
fn december(start: &str) -> Value {
    json!({"start": start, "end": "2026-12-31"})
}

/// Interest to the cent, summed over `range` of the schedule's periods.
fn interest_of(r: &Value, range: std::ops::Range<usize>) -> String {
    let cents: i64 = column(r, "interest")[range]
        .iter()
        .map(|v| v.replace('.', "").parse::<i64>().unwrap())
        .sum();
    format!("{}.{:02}", cents / 100, cents % 100)
}

/// 12 monthly instalments from 15 July 2026 for a December balancer: periods
/// 1 to 5 end by 15 December 2026, in the 2026 accounting period (2026-27);
/// period 6, 15 December 2026 to 15 January 2027, spans 31 December with 17
/// days before 1 January and 14 from it; periods 7 to 12 fall in the 2027
/// accounting period (2027-28). Period 12 ends on 15 July 2027, inside it, so
/// nothing is set apart at 30 June. The schedule itself is the ordinary one.
#[test]
fn a_substituted_accounting_period_totals_interest_by_its_accounting_periods() {
    let ordinary = run(json!({"amount_financed": "12000.00", "instalments": 12}));
    let r = run(json!({"amount_financed": "12000.00", "instalments": 12,
                       "substituted_accounting_period": december("2026-01-01")}));
    assert_eq!(r["schedule"], ordinary["schedule"]);
    assert_eq!(r["amounts"], ordinary["amounts"]);
    assert_eq!(
        r["interest_by_income_year"],
        json!([
            {"income_year": "2026-27", "first_instalment": 1, "last_instalment": 5,
             "interest": interest_of(&r, 0..5)},
            {"income_year": "2027-28", "first_instalment": 7, "last_instalment": 12,
             "interest": interest_of(&r, 6..12)},
        ])
    );
    assert_eq!(
        r["interest_across_30_june"],
        json!([{"instalment": 6, "interest": interest_of(&r, 5..6),
                "income_years": ["2026-27", "2027-28"], "days": [17, 14]}])
    );
    assert_eq!(
        r["substituted_accounting_period"],
        json!({"start": "2026-01-01", "end": "2026-12-31", "income_year": "2026-27"})
    );
    let scope = r["scope"].as_str().unwrap();
    assert!(scope.contains("ITAA 1936 s 18") && scope.contains("PS LA 2007/21"));
    assert!(scope.contains("a retained late December balance date"));
    let warnings = r["warnings"].as_array().unwrap();
    assert!(warnings.contains(&json!(SAP_WARNING)));
    assert!(
        !warnings
            .iter()
            .any(|w| w.as_str().unwrap().contains("30 June is listed"))
    );
}

const SAP_WARNING: &str = "interest_by_income_year totals only the periods wholly in each substituted accounting period, the 12 months ending on 31 December each year, named for the income year it is in lieu of. A period spanning 31 December is listed in interest_across_30_june, despite its name, with its days before and from 1 January, not split: the operator establishes how much of its interest each income year incurs (ITAA 1997 s 8-1), from the lender's statements where they give it (TR 93/16 para 2).";

/// Either side of the accounting period's end: from 1 January 2026 the
/// twelfth period ends on 1 January 2027, the day the next accounting period
/// opens, so all 12 fall in 2026; from 2 January the twelfth, 2 December 2026
/// to 2 January 2027, spans 31 December by 30 days and 1. A start on the
/// period's first or last day is taken; the day before or after is refused.
#[test]
fn the_accounting_period_s_boundaries_fall_either_side_of_its_end() {
    let from = |start: &str| {
        run(
            json!({"start_date": start, "instalments": 12, "amount_financed": "12000.00",
                   "substituted_accounting_period": december("2026-01-01")}),
        )
    };
    let whole = from("2026-01-01");
    assert_eq!(whole["interest_by_income_year"][0]["last_instalment"], 12);
    assert_eq!(whole["interest_across_30_june"], json!([]));
    let spans = from("2026-01-02");
    assert_eq!(spans["interest_by_income_year"][0]["last_instalment"], 11);
    assert_eq!(spans["interest_across_30_june"][0]["days"], json!([30, 1]));
    let last = from("2026-12-31");
    assert_eq!(last["interest_by_income_year"][0]["income_year"], "2027-28");
    assert_eq!(last["interest_across_30_june"][0]["days"], json!([1, 30]));
    for start in ["2025-12-31", "2027-01-01"] {
        assert_eq!(
            code(json!({"start_date": start,
                        "substituted_accounting_period": december("2026-01-01")})),
            "hire_purchase.start_outside_year",
            "{start}"
        );
    }
}

/// PS LA 2007/21 para 4A: a period ending from 1 July to 30 November is in
/// lieu of the income year ending on the preceding 30 June (late balancing);
/// one ending from 1 December to 31 May, of the year ending on the succeeding
/// 30 June (early balancing), as Examples 5 and 6 there give.
#[test]
fn the_income_year_follows_late_or_early_balancing() {
    for (start, end, year, start_date) in [
        ("2025-12-01", "2026-11-30", "2025-26", "2026-07-15"),
        ("2025-08-01", "2026-07-31", "2025-26", "2026-07-01"),
        ("2026-04-01", "2027-03-31", "2026-27", "2026-07-15"),
        ("2022-06-01", "2023-05-31", "2022-23", "2022-07-01"),
        ("2023-01-01", "2023-12-31", "2023-24", "2023-01-01"),
        ("2025-07-02", "2026-07-01", "2025-26", "2026-04-01"),
        ("2025-12-02", "2026-12-01", "2026-27", "2026-07-15"),
    ] {
        let sap = json!({"start": start, "end": end});
        let r = run(json!({"year": year, "start_date": start_date,
                           "substituted_accounting_period": sap}));
        assert_eq!(
            r["interest_by_income_year"][0]["income_year"], year,
            "{end}"
        );
        assert_eq!(r["substituted_accounting_period"]["income_year"], year);
    }
    // A December period given as late balancing, as an entity that kept a
    // late December balance date would: refused, not relabelled.
    let late = json!({"year": "2025-26", "substituted_accounting_period": december("2026-01-01")});
    assert_eq!(
        code(late.clone()),
        "chattel_mortgage.accounting_period_year_mismatch"
    );
    let why = api::evaluate("chattel-mortgage-schedule", &input(late)).unwrap_err();
    assert!(
        format!("{why:?}")
            .contains("a late December balance date (PS LA 2007/21 para 6H) is not taken")
    );
    assert_eq!(
        code(json!({"year": "2026-27", "start_date": "2026-07-15",
                    "substituted_accounting_period": {"start": "2025-12-01", "end": "2026-11-30"}})),
        "chattel_mortgage.accounting_period_year_mismatch"
    );
}

/// Section 18 takes only the 12 months ending on a day other than 30 June.
/// A transitional period, a 52 or 53 week period, a June end that para 4A does
/// not relate to a 30 June year, and an end on 28 or 29 February, which this
/// worksheet does not take, are refused.
#[test]
fn an_accounting_period_the_law_does_not_settle_is_refused() {
    let unsupported = "chattel_mortgage.accounting_period_unsupported";
    for (start, end) in [
        ("2026-02-01", "2026-12-31"),
        ("2025-12-01", "2026-12-31"),
        ("2026-01-02", "2026-12-31"),
        ("2025-07-01", "2026-06-30"),
        ("2025-06-16", "2026-06-15"),
        ("2026-03-01", "2027-02-28"),
        ("2027-03-01", "2028-02-29"),
    ] {
        let sap = json!({"start": start, "end": end});
        assert_eq!(
            code(json!({"substituted_accounting_period": sap})),
            unsupported,
            "{start} to {end}"
        );
    }
    let invalid = "chattel_mortgage.accounting_period_invalid";
    for sap in [
        json!("2026-12-31"),
        json!({"start": "2026-01-01"}),
        json!({"start": "2026-01-01", "end": "2026-12-31", "balance_date": "31 December"}),
        json!({"start": "2026-01-01", "end": 20261231}),
        json!({"start": "2026-01-01", "end": "2026-12-32"}),
    ] {
        assert_eq!(
            code(json!({"substituted_accounting_period": sap})),
            invalid,
            "{sap}"
        );
    }
}

/// Without a substituted accounting period every result is the one the
/// worksheet gave before it took one, byte for byte: seven ordinary-year
/// contracts recorded from it, apart from the scope and source fields.
#[test]
fn an_ordinary_income_year_result_is_unchanged() {
    let recorded = include_str!("data/chattel_mortgage_ordinary_year.jsonl");
    assert_eq!(recorded.lines().count(), 7);
    for line in recorded.lines() {
        let case: Value = serde_json::from_str(line).unwrap();
        let mut result = api::evaluate("chattel-mortgage-schedule", &case["input"]).unwrap();
        for key in ["scope", "sources", "source_checked"] {
            result.as_object_mut().unwrap().remove(key);
        }
        assert_eq!(
            result.to_string(),
            case["result"].to_string(),
            "{}",
            case["name"]
        );
    }
}

/// A late balancer crossing its own period end: period 1 December 2025 to 30
/// November 2026, in lieu of 2025-26. Periods 1 to 4 end by 15 November 2026:
/// $120.00 + $110.54 + $100.98 + $91.33 = $422.85. Period 5, 15 November to 15
/// December, spans 30 November by 16 days and 14: $81.58 apart. Periods 6 to
/// 12 fall in the period ending 30 November 2027, 2026-27: $289.79.
#[test]
fn a_late_balancer_sets_apart_the_period_across_30_november() {
    let sap = json!({"start": "2025-12-01", "end": "2026-11-30"});
    let r = run(
        json!({"amount_financed": "12000.00", "instalments": 12, "year": "2025-26",
                       "substituted_accounting_period": sap}),
    );
    assert_eq!(
        r["interest_by_income_year"],
        json!([
            {"income_year": "2025-26", "first_instalment": 1, "last_instalment": 4,
             "interest": "422.85"},
            {"income_year": "2026-27", "first_instalment": 6, "last_instalment": 12,
             "interest": "289.79"},
        ])
    );
    assert_eq!(
        r["interest_across_30_june"],
        json!([{"instalment": 5, "interest": "81.58",
                "income_years": ["2025-26", "2026-27"], "days": [16, 14]}])
    );
}

/// With a substituted accounting period start_date must still fall from 1 July
/// 2022 to 30 June 2027, the dates whose law the worksheet reads.
#[test]
fn a_substituted_period_start_stays_within_the_dates_read() {
    let early = json!({"start": "2022-01-01", "end": "2022-12-31"});
    let late = json!({"start": "2026-12-01", "end": "2027-11-30"});
    for (year, sap, start, taken) in [
        ("2022-23", &early, "2022-06-30", false),
        ("2022-23", &early, "2022-07-01", true),
        ("2026-27", &late, "2027-06-30", true),
        ("2026-27", &late, "2027-07-01", false),
    ] {
        let given =
            json!({"year": year, "start_date": start, "substituted_accounting_period": sap});
        if taken {
            run(given);
        } else {
            assert_eq!(code(given), "hire_purchase.start_outside_year", "{start}");
        }
    }
}

/// A fee or the duty: `{date, amount, financed}`.
fn charge(date: &str, amount: &str, financed: bool) -> Value {
    json!({"date": date, "amount": amount, "financed": financed})
}

/// $1,000 lent at 1% a month, of which $110.00 pays the establishment fee,
/// with a $10.00 fee paid in cash, $30.00 duty paid in cash and a $100.00
/// deposit, for goods other than a car bought by a registered purchaser using
/// them wholly for a creditable purpose. Price: $1,000.00 - $110.00 + $100.00
/// = $990.00. Credit: $990.00 / 11 = $90.00. Cost: $990.00 + $30.00 = $1,020.00,
/// less $90.00 = $930.00. The interest is on the whole $1,000.00: $20.07.
#[test]
fn financed_fees_leave_the_interest_and_come_out_of_the_price_and_cost() {
    let r = run(json!({
        "fees": [charge("2026-07-15", "110.00", true), charge("2026-07-01", "10.00", false)],
        "stamp_duty": charge("2026-07-20", "30.00", false),
        "deposit": "100.00",
        "gst": {"registered": true, "accounting_basis": "accruals",
                "creditable_purpose": "1", "asset": "other"},
        "division_40_cost": {"car_limit": false},
    }));
    let amounts = &r["amounts"];
    assert_eq!(amounts["total_interest"], "20.07");
    assert_eq!(amounts["financed_charges"], "110.00");
    assert_eq!(amounts["price"], "990.00");
    assert_eq!(amounts["input_tax_credit"], "90.00");
    assert_eq!(amounts["stamp_duty"], "30.00");
    assert_eq!(amounts["first_element_of_cost"], "1020.00");
    assert_eq!(amounts["cost_less_input_tax_credit"], "930.00");
    assert_eq!(amounts["division_40_cost"], "930.00");
    assert_eq!(r["fees"]["total"], "120.00");
    assert_eq!(r["fees"]["loan_start"], "2026-07-15");
    assert_eq!(r["balloon_date"], "2026-10-15");
    assert_eq!(r["fees"]["loan_term_end"], "2026-10-14");
    assert_eq!(r["fees"]["items"][1], charge("2026-07-01", "10.00", false));
    assert!(
        r["fees"]["treatment"]
            .as_str()
            .unwrap()
            .contains("s 25-25(6)")
    );
    assert_eq!(r["stamp_duty"]["amount"], "30.00");
    assert!(
        r["stamp_duty"]["treatment"]
            .as_str()
            .unwrap()
            .contains("s 40-180(3)")
    );
    // Unfinanced, nothing comes out of the price.
    let cash =
        run(json!({"fees": [charge("2026-07-15", "110.00", false)], "gst": {"registered": false}}));
    assert_eq!(cash["amounts"]["price"], "1000.00");
    assert!(cash["amounts"].get("financed_charges").is_none());
    assert!(cash.get("stamp_duty").is_none());
}

/// Darren's car (price $91,242.80, credit capped at $69,883 / 11 = $6,353.00)
/// with $3,000.00 duty: $94,242.80, less $6,353.00 = $87,889.80, over the
/// 2026-27 car limit, so $69,883.00. At 50%, $94,242.80 - $3,176.50 =
/// $91,066.30, also $69,883.00.
#[test]
fn a_car_s_cost_is_reduced_by_the_credit_then_to_the_car_limit() {
    let facts = |purpose: &str| {
        json!({"amount_financed": "81242.80", "deposit": "10000.00", "annual_rate": "0.0799",
               "instalments": 60, "stamp_duty": charge("2026-07-15", "3000.00", false),
               "division_40_cost": {"car_limit": true},
               "gst": {"registered": true, "accounting_basis": "accruals",
                       "creditable_purpose": purpose, "asset": "passenger_car",
                       "first_used_year": "2026-27", "gst_inclusive_market_value": "91242.80",
                       "luxury_car_tax": "2407.80", "quotes_abn_for_luxury_car_tax": false}})
    };
    let full = run(facts("1"));
    assert_eq!(full["amounts"]["first_element_of_cost"], "94242.80");
    assert_eq!(full["amounts"]["cost_less_input_tax_credit"], "87889.80");
    assert_eq!(full["amounts"]["division_40_cost"], "69883.00");
    let half = run(facts("0.5"));
    assert_eq!(half["amounts"]["cost_less_input_tax_credit"], "91066.30");
    assert_eq!(half["amounts"]["division_40_cost"], "69883.00");
}

/// The car limit is the one for start_date's financial year and caps only a
/// cost that exceeds it: $69,883.00 stays, $69,883.01 falls by a cent, and a
/// 2022-23 car is held to $64,741.00. Without the limit the cost stands.
#[test]
fn the_car_limit_caps_only_a_cost_above_it() {
    let cost = |financed: &str, start: &str, year: &str, limit: bool| {
        run(
            json!({"amount_financed": financed, "start_date": start, "year": year,
                   "gst": {"registered": false}, "division_40_cost": {"car_limit": limit}}),
        )["amounts"]["division_40_cost"]
            .clone()
    };
    assert_eq!(cost("69883.00", "2026-07-15", "2026-27", true), "69883.00");
    assert_eq!(cost("69883.01", "2026-07-15", "2026-27", true), "69883.00");
    assert_eq!(cost("69883.01", "2026-07-15", "2026-27", false), "69883.01");
    assert_eq!(cost("70000.00", "2023-06-30", "2022-23", true), "64741.00");
    assert_eq!(cost("70000.00", "2023-07-01", "2023-24", true), "68108.00");
}

/// A fee or duty must fall in the income year the loan is made: for a
/// 12-month loan made on 15 July 2026, 1 July 2026 to 30 June 2027. With a
/// period ending 31 December, in lieu of 2026-27, it is 1 January to 31
/// December 2026.
#[test]
fn a_fee_is_taken_only_in_the_year_the_loan_is_made() {
    let fee = |date: &str| json!({"instalments": 12, "fees": [charge(date, "10.00", false)]});
    for date in ["2026-07-01", "2027-06-30"] {
        assert_eq!(run(fee(date))["fees"]["total"], "10.00", "{date}");
    }
    for date in ["2026-06-30", "2027-07-01"] {
        assert_eq!(
            code(fee(date)),
            "chattel_mortgage.charge_outside_year",
            "{date}"
        );
    }
    let duty = json!({"stamp_duty": charge("2027-07-01", "10.00", false)});
    assert_eq!(code(duty), "chattel_mortgage.charge_outside_year");
    let sap = json!({"start": "2026-01-01", "end": "2026-12-31"});
    let in_period = |date: &str| json!({"instalments": 12, "substituted_accounting_period": sap, "fees": [charge(date, "10.00", false)]});
    assert_eq!(run(in_period("2026-01-01"))["fees"]["total"], "10.00");
    assert_eq!(run(in_period("2026-12-31"))["fees"]["total"], "10.00");
    assert_eq!(
        code(in_period("2025-12-31")),
        "chattel_mortgage.charge_outside_year"
    );
    assert_eq!(
        code(in_period("2027-01-01")),
        "chattel_mortgage.charge_outside_year"
    );
}

#[test]
fn an_undated_or_malformed_charge_is_refused() {
    let undated = [
        json!({"fees": [{"amount": "10.00", "financed": false}]}),
        json!({"fees": [{"date": null, "amount": "10.00", "financed": false}]}),
        json!({"stamp_duty": {"amount": "10.00", "financed": true}}),
    ];
    for given in undated {
        assert_eq!(
            code(given.clone()),
            "chattel_mortgage.charge_undated",
            "{given}"
        );
    }
    let ok = charge("2026-07-15", "10.00", false);
    let many: Vec<Value> = (0..21).map(|_| ok.clone()).collect();
    let invalid = [
        json!({"fees": "10.00"}),
        json!({"fees": []}),
        json!({"fees": many}),
        json!({"fees": [{"date": "2026-07-15", "amount": "10.00", "financed": false, "kind": "x"}]}),
        json!({"fees": [charge("2026-07-15", "0.00", false)]}),
        json!({"fees": [charge("2026-07-15", "1.234", false)]}),
        json!({"fees": [charge("2026-07-15", "-1.00", false)]}),
        json!({"fees": [{"date": "2026-07-15", "amount": 10, "financed": false}]}),
        json!({"fees": [{"date": "2026-07-15", "amount": "10.00", "financed": "yes"}]}),
        json!({"fees": [charge("2026-13-01", "10.00", false)]}),
        json!({"fees": [ok, "fee"]}),
        json!({"stamp_duty": [ok]}),
    ];
    for given in invalid {
        assert_eq!(
            code(given.clone()),
            "chattel_mortgage.charge_invalid",
            "{given}"
        );
    }
}

/// $1,000.00 financed cannot all be fees: $999.99 can.
#[test]
fn financed_charges_must_leave_part_of_the_amount_financed_for_the_goods() {
    let financed = |fee: &str| {
        json!({"fees": [charge("2026-07-15", fee, true)],
               "stamp_duty": charge("2026-07-15", "0.01", true), "deposit": "0.00"})
    };
    assert_eq!(run(financed("999.98"))["amounts"]["price"], "0.01");
    assert_eq!(
        code(financed("999.99")),
        "chattel_mortgage.charges_exceed_financed"
    );
}

#[test]
fn the_cost_needs_the_gst_facts_and_no_trade_in() {
    let cost = json!({"car_limit": false});
    let unregistered = json!({"registered": false});
    let refused = [
        json!({"division_40_cost": cost}),
        json!({"division_40_cost": cost, "gst": {"registered": true}}),
        json!({"division_40_cost": cost, "gst": unregistered, "trade_in": "500.00"}),
        json!({"division_40_cost": {}, "gst": unregistered}),
        json!({"division_40_cost": {"car_limit": "yes"}, "gst": unregistered}),
        json!({"division_40_cost": {"car_limit": true, "x": 1}, "gst": unregistered}),
        json!({"division_40_cost": true, "gst": unregistered}),
        // The GST facts say the goods are not a car.
        json!({"division_40_cost": {"car_limit": true},
               "gst": {"registered": true, "accounting_basis": "accruals",
                       "creditable_purpose": "1", "asset": "other"}}),
    ];
    for given in refused {
        assert_eq!(
            code(given.clone()),
            "chattel_mortgage.cost_unsupported",
            "{given}"
        );
    }
    let nil_trade_in =
        run(json!({"division_40_cost": cost, "gst": unregistered, "trade_in": "0.00"}));
    assert_eq!(nil_trade_in["amounts"]["division_40_cost"], "1000.00");
}

/// Every malformed value in the new fields, null included, and every date at
/// either end of the dates read (1900 to 2100), is refused, never a panic,
/// with and without a substituted accounting period.
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "table-driven integration test covering statutory and boundary cases"
)]
fn no_charge_input_panics() {
    let mut values = vec![
        json!(null),
        json!(true),
        json!(0),
        json!(-1),
        json!(1e300),
        json!("x"),
        json!([]),
        json!({}),
        json!([null]),
        json!([{}]),
        json!([[]]),
        json!({"date": "2026-07-15", "amount": "1e12", "financed": true}),
        json!({"date": "2026-07-15", "amount": "1000000000000.01", "financed": false}),
        json!({"date": "1899-12-31", "amount": "1.00", "financed": false}),
        json!({"date": "2026-07-15", "amount": "NaN", "financed": false}),
        json!({"car_limit": null}),
    ];
    for date in [
        "1899-12-31",
        "1900-01-01",
        "1900-06-30",
        "1900-07-01",
        "2099-12-31",
        "2100-06-30",
        "2100-07-01",
        "2100-12-31",
        "2101-01-01",
    ] {
        values.push(charge(date, "1.00", false));
    }
    let sap = json!({"start": "2026-01-01", "end": "2026-12-31"});
    for period in [Value::Null, sap] {
        for key in ["fees", "stamp_duty", "division_40_cost"] {
            for value in &values {
                for wrapped in [value.clone(), json!([value])] {
                    // Set after `input`, which drops a null override.
                    let mut given = input(json!({
                        "gst": {"registered": false},
                        "substituted_accounting_period": period,
                    }));
                    given[key] = wrapped.clone();
                    let refused = api::evaluate_coded("chattel-mortgage-schedule", &given);
                    assert!(refused.is_err(), "{given}");
                    let envelope = json!({"command": "chattel-mortgage-schedule", "input": given});
                    assert!(
                        api::evaluate("derive", &envelope).is_err(),
                        "derive {given}"
                    );
                }
            }
        }
    }
}

/// A fee or duty dated 1 July to 31 December 2100, a year that ends in 2101,
/// is refused as outside the year the loan is made, like one in 1900.
#[test]
fn a_charge_at_either_end_of_the_dates_read_is_outside_the_year() {
    for date in [
        "1900-01-01",
        "1900-06-30",
        "2100-06-30",
        "2100-07-01",
        "2100-12-31",
    ] {
        for given in [
            json!({"fees": [charge(date, "10.00", false)]}),
            json!({"stamp_duty": charge(date, "10.00", true)}),
        ] {
            assert_eq!(
                code(given.clone()),
                "chattel_mortgage.charge_outside_year",
                "{given}"
            );
        }
    }
}

/// `borrowing-expenses` for the fees as the result sets them apart, the only
/// borrowing of the year, wholly for income.
fn borrowing_expenses(fees: &Value, year: &str) -> Value {
    api::evaluate(
        "borrowing-expenses",
        &json!({
            "borrowing_expenses": fees["total"], "other_borrowing_expenses_in_year": "0.00",
            "income_use": "1", "loan_start": fees["loan_start"],
            "loan_term_end": fees["loan_term_end"], "repaid_on": null,
            "section_26_50_applies": false, "year": year, "scope_confirmed": true,
        }),
    )
    .unwrap()
}

/// Ben (`borrowing-expenses`, Library ¶4-160): $3,600.00 of fees on a
/// 48-month loan from 1 September 2025. The contract's period is 1 September
/// 2025 to 31 August 2029, 1,461 days, each counted (s 25-25(4)'s example:
/// '4 years starting on 1 September 1997 (1,461 days)'): the day before the
/// balloon date. The fees as given to `borrowing-expenses` deduct $3,600.00 x
/// 303 / 1,461 = $746.6119, so $746.61, for 2025-26.
#[test]
fn the_fees_give_borrowing_expenses_the_term_s_last_day() {
    let r = run(json!({
        "amount_financed": "40000.00", "annual_rate": "0.08", "instalments": 48,
        "start_date": "2025-09-01", "year": "2025-26",
        "fees": [charge("2025-09-01", "3600.00", false)],
    }));
    assert_eq!(r["balloon_date"], "2029-09-01");
    let fees = &r["fees"];
    assert_eq!(fees["loan_term_end"], "2029-08-31");
    let deduction = borrowing_expenses(fees, "2025-26");
    assert_eq!(deduction["amounts"]["deduction"], "746.61");
    assert_eq!(deduction["rates"]["remaining_loan_period_days"], "1461");
    // Weekly: 52 weeks from 15 July 2026 end on 13 July 2027.
    let weekly = run(json!({"frequency": "weekly", "instalments": 52,
                            "fees": [charge("2026-07-15", "10.00", false)]}));
    assert_eq!(weekly["balloon_date"], "2027-07-14");
    assert_eq!(weekly["fees"]["loan_term_end"], "2027-07-13");
}

/// The term's last day counts months as `borrowing-expenses` does
/// (`dates::months_end`): the day before the balloon date when the final month
/// has the start's day of the month, else that month's last day, the balloon
/// date itself.
#[test]
fn the_term_s_last_day_counts_months_as_borrowing_expenses_does() {
    let term_end = |start: &str, year: &str, months: i64| {
        let fees = [charge(start, "600.00", false)];
        let r =
            run(json!({"start_date": start, "year": year, "instalments": months, "fees": fees}));
        let end = r["fees"]["loan_term_end"].as_str().unwrap().to_owned();
        (end, r["balloon_date"].as_str().unwrap().to_owned())
    };
    // Starts the final month lacks: the capped month end, the balloon date.
    for (start, year, months, end) in [
        ("2026-01-29", "2025-26", 13, "2027-02-28"),
        ("2026-01-30", "2025-26", 25, "2028-02-29"),
        ("2026-01-31", "2025-26", 37, "2029-02-28"),
        ("2026-03-31", "2025-26", 6, "2026-09-30"),
        ("2025-08-31", "2025-26", 18, "2027-02-28"),
        ("2025-08-31", "2025-26", 30, "2028-02-29"),
        ("2024-02-29", "2023-24", 60, "2029-02-28"),
    ] {
        assert_eq!(
            term_end(start, year, months),
            (end.into(), end.into()),
            "{start}"
        );
    }
    // Starts the final month has: the day before the balloon date.
    for (start, year, months, end, balloon) in [
        ("2026-01-28", "2025-26", 13, "2027-02-27", "2027-02-28"),
        ("2026-01-29", "2025-26", 25, "2028-02-28", "2028-02-29"),
        ("2024-02-29", "2023-24", 48, "2028-02-28", "2028-02-29"),
        ("2025-08-30", "2025-26", 1, "2025-09-29", "2025-09-30"),
    ] {
        assert_eq!(
            term_end(start, year, months),
            (end.into(), balloon.into()),
            "{start}"
        );
    }
    // borrowing-expenses: 29 February to 30 June 2024 is 123 of the 1,827
    // days to 28 February 2029, so $600.00 x 123 / 1,827 = $40.39.
    let r = run(
        json!({"start_date": "2024-02-29", "year": "2023-24", "instalments": 60,
                       "fees": [charge("2024-02-29", "600.00", false)]}),
    );
    let deduction = borrowing_expenses(&r["fees"], "2023-24");
    assert_eq!(deduction["amounts"]["deduction"], "40.39");
    assert_eq!(deduction["rates"]["remaining_loan_period_days"], "1827");
}

/// This worksheet takes a fee only up to the term's last day, as its limit and
/// not as a finding under s 25-25(1): for the 3-month loan from 15 July 2026,
/// 14 October 2026.
#[test]
fn a_fee_after_the_term_s_last_day_is_refused() {
    let fee = |date: &str| json!({"fees": [charge(date, "10.00", false)]});
    assert_eq!(run(fee("2026-10-14"))["fees"]["total"], "10.00");
    for date in ["2026-10-15", "2027-06-30"] {
        assert_eq!(code(fee(date)), "chattel_mortgage.fee_after_term", "{date}");
    }
    // A fee on a balloon date the term ends on is inside the term: 3 months
    // from 31 March 2026 end on 30 June 2026.
    let fee = run(json!({"start_date": "2026-03-31", "year": "2025-26",
                         "fees": [charge("2026-06-30", "10.00", false)]}));
    assert_eq!(fee["fees"]["loan_term_end"], "2026-06-30");
    // Duty is not a borrowing expense: it is taken in the year.
    let duty = run(json!({"stamp_duty": charge("2027-06-30", "10.00", false)}));
    assert_eq!(duty["stamp_duty"]["amount"], "10.00");
}

/// $990.11 at 50%: GST $90.01; the credit $45.005 is shown as $45.01, and the
/// cost takes off the credit as shown, $990.11 - $45.01 = $945.10.
#[test]
fn the_cost_takes_off_the_credit_as_shown() {
    let r = run(json!({
        "amount_financed": "990.11", "division_40_cost": {"car_limit": false},
        "gst": {"registered": true, "accounting_basis": "accruals",
                "creditable_purpose": "0.5", "asset": "other"},
    }));
    let amounts = &r["amounts"];
    assert_eq!(amounts["first_element_of_cost"], "990.11");
    assert_eq!(amounts["input_tax_credit"], "45.01");
    assert_eq!(amounts["cost_less_input_tax_credit"], "945.10");
    assert_eq!(amounts["division_40_cost"], "945.10");
}

/// A financed fee or duty alone, with no deposit, trade-in, GST facts or cost,
/// still comes out of the price: $1,000.00 - $110.00 = $890.00, and
/// $1,000.00 - $30.00 = $970.00. The interest stays on the whole $1,000.00.
#[test]
fn a_financed_charge_alone_comes_out_of_the_price() {
    let fee = json!({"fees": [charge("2026-07-15", "110.00", true)]});
    let duty = json!({"stamp_duty": charge("2026-07-15", "30.00", true)});
    for (extra, charges, price) in [(fee, "110.00", "890.00"), (duty, "30.00", "970.00")] {
        let amounts = &run(extra)["amounts"];
        assert_eq!(amounts["financed_charges"], charges);
        assert_eq!(amounts["price"], price);
        assert_eq!(amounts["total_interest"], "20.07");
    }
    // A fee paid in cash leaves the result without a price, as before.
    let cash = run(json!({"fees": [charge("2026-07-15", "110.00", false)]}));
    assert!(cash["amounts"].get("price").is_none());
}

/// A car held from 30 June 2026 and first used on 1 July 2026: the credit is
/// capped at 1/11 of the 2026-27 limit, $69,883 / 11 = $6,353.00, but the
/// cost, $91,242.80 - $6,353.00 = $84,889.80, falls to the 2025-26 limit,
/// $69,674.00, for the year the car started to be held (s 40-230(1)).
#[test]
fn the_cost_takes_the_year_held_not_the_year_first_used() {
    let r = run(json!({
        "amount_financed": "81242.80", "deposit": "10000.00", "annual_rate": "0.0799",
        "instalments": 60, "start_date": "2026-06-30", "year": "2025-26",
        "division_40_cost": {"car_limit": true},
        "gst": {"registered": true, "accounting_basis": "accruals", "creditable_purpose": "1",
                "asset": "passenger_car", "first_used_year": "2026-27",
                "gst_inclusive_market_value": "91242.80", "luxury_car_tax": "2407.80",
                "quotes_abn_for_luxury_car_tax": false},
    }));
    let amounts = &r["amounts"];
    assert_eq!(amounts["input_tax_credit"], "6353.00");
    assert_eq!(amounts["cost_less_input_tax_credit"], "84889.80");
    assert_eq!(amounts["division_40_cost"], "69674.00");
}

/// With a substituted accounting period in lieu of 2025-26 (1 December 2025
/// to 30 November 2026), a car bought on 10 August 2026 takes the 2026-27 car
/// limit, the one for the financial year it started to be held (s 40-230(1)).
#[test]
fn the_car_limit_follows_start_date_s_financial_year_in_a_substituted_period() {
    let r = run(json!({
        "amount_financed": "69900.00", "start_date": "2026-08-10", "year": "2025-26",
        "substituted_accounting_period": {"start": "2025-12-01", "end": "2026-11-30"},
        "gst": {"registered": false}, "division_40_cost": {"car_limit": true},
    }));
    assert_eq!(r["amounts"]["division_40_cost"], "69883.00");
}

/// $1,530.00 at 7% a year, a rate that recurs by the month: month 1 charges
/// 1,530 x 7/1200 = 357/40 = $8.925 exactly, so $8.93.
#[test]
fn an_exact_half_cent_of_interest_at_a_recurring_monthly_rate_rounds_up() {
    let r = run(json!({"amount_financed": "1530.00", "annual_rate": "0.07"}));
    assert_eq!(column(&r, "interest"), ["8.93", "5.96", "2.99"]);
    assert_eq!(amount(&r, "total_interest"), "17.88");
}
