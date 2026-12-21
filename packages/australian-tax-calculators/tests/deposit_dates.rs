// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! A deposit paid or trade-in credited before the start of a hire purchase
//! agreement or chattel mortgage, and separate tax invoices for the goods and
//! the credit: what is worked, what is refused and why
//! (docs/calculation-evidence.md#deposit-and-trade-in-dates).
use australian_tax_calculators::api;
use serde_json::{Value, json};

const HP: &str = "hire-purchase-schedule";
const CM: &str = "chattel-mortgage-schedule";

/// $1,000 financed from 15 July 2026 in the 2026-27 income year: for a hire
/// purchase 2 instalments of $100 a month in arrears and a $1,000 balloon
/// (exactly 10% a month); for a chattel mortgage 3 monthly instalments at 12%
/// a year. A `null` override drops the input.
fn input(command: &str, overrides: &Value) -> Value {
    let mut input = if command == HP {
        json!({"amount_financed": "1000.00", "instalment": "100.00", "instalments": 2,
               "balloon": "1000.00"})
    } else {
        json!({"amount_financed": "1000.00", "annual_rate": "0.12", "instalments": 3,
               "balloon": "0.00"})
    };
    for (k, v) in json!({"timing": "in_arrears", "start_date": "2026-07-15",
                          "year": "2026-27", "scope_confirmed": true})
    .as_object()
    .unwrap()
    .iter()
    .chain(overrides.as_object().unwrap())
    {
        if v.is_null() {
            input.as_object_mut().unwrap().remove(k);
        } else {
            input[k] = v.clone();
        }
    }
    input
}

fn run(command: &str, overrides: Value) -> Value {
    let input = input(command, &overrides);
    let result = api::evaluate(command, &input).unwrap_or_else(|e| panic!("{input}: {e}"));
    let doc = api::evaluate("derive", &json!({"command": command, "input": input})).unwrap();
    assert_eq!(
        doc["result"].to_string(),
        result.to_string(),
        "derive {input}"
    );
    result
}

/// The derivation's steps, which carry each amount's authority.
fn steps(command: &str, overrides: Value) -> Vec<Value> {
    let input = input(command, &overrides);
    let doc = api::evaluate("derive", &json!({"command": command, "input": input})).unwrap();
    doc["steps"].as_array().unwrap().clone()
}

fn code(command: &str, overrides: Value) -> &'static str {
    api::evaluate_coded(command, &input(command, &overrides))
        .unwrap_err()
        .code
}

fn registered() -> Value {
    json!({"registered": true, "accounting_basis": "accruals", "creditable_purpose": "0.5",
           "asset": "other"})
}

fn money(text: &Value) -> i64 {
    text.as_str().unwrap().replace('.', "").parse().unwrap()
}

/// The new inputs at their defaults (the start date, one
/// tax invoice) give the result the command gives without them, byte for byte.
#[test]
fn the_new_inputs_at_their_defaults_change_nothing() {
    let defaults = json!({"deposit_date": "2026-07-15", "trade_in_date": "2026-07-15"});
    let mut with_gst = registered();
    with_gst["tax_invoices"] = json!("one");
    for (command, given) in [
        (
            HP,
            json!({"deposit": "100.00", "trade_in": "250.00", "gst": registered()}),
        ),
        (
            CM,
            json!({"deposit": "100.00", "trade_in": "50.00", "gst": registered()}),
        ),
        (
            CM,
            json!({"deposit": "100.00", "gst": registered(),
                    "division_40_cost": {"car_limit": false}}),
        ),
    ] {
        let plain = run(command, given.clone()).to_string();
        let mut dated = given.clone();
        for (k, v) in defaults.as_object().unwrap() {
            dated[k] = v.clone();
        }
        dated["gst"] = with_gst.clone();
        if dated.get("trade_in").is_none() {
            dated.as_object_mut().unwrap().remove("trade_in_date");
        }
        assert_eq!(run(command, dated).to_string(), plain, "{command} {given}");
    }
}

/// By hand: a $100 deposit paid on 1 July 2026 for the agreement from 15 July
/// leaves the notional loan principal at $1,000.00 (s 240-25(3), 'at or
/// before the start'): every amount and row is as on the start date. The
/// journals pay the $100 from the bank on 1 July into `paid_before_start`,
/// which the start entry clears beside the $250 trade-in.
#[test]
fn a_hire_purchase_deposit_paid_earlier_changes_no_amount() {
    let upfront = json!({"deposit": "100.00", "trade_in": "250.00"});
    let mut earlier = upfront.clone();
    earlier["deposit_date"] = json!("2026-07-01");
    for gst in [Value::Null, json!({"registered": false})] {
        let mut given = earlier.clone();
        given["gst"] = gst.clone();
        let mut plain = upfront.clone();
        plain["gst"] = gst;
        let (r, start) = (run(HP, given), run(HP, plain));
        assert_eq!(
            r["paid_before_start"],
            json!([{"item": "deposit", "date": "2026-07-01", "amount": "100.00"}])
        );
        for key in [
            "amounts",
            "rates",
            "schedule",
            "gst",
            "interest_by_income_year",
        ] {
            assert_eq!(r[key], start[key], "{key}");
        }
        let j = &r["journals"];
        assert_eq!(
            j["before_start"],
            json!([{"date": "2026-07-01", "lines": [
                {"account": "paid_before_start", "debit": "100.00", "credit": "0.00"},
                {"account": "bank", "debit": "0.00", "credit": "100.00"}]}])
        );
        assert_eq!(
            j["start"]["lines"],
            json!([
                {"account": "hire_purchase_asset", "debit": "1350.00", "credit": "0.00"},
                {"account": "hire_purchase_liability", "debit": "0.00", "credit": "1000.00"},
                {"account": "paid_before_start", "debit": "0.00", "credit": "100.00"},
                {"account": "trade_in_allowance", "debit": "0.00", "credit": "250.00"}])
        );
        assert_eq!(j["payments"], start["journals"]["payments"]);
    }
}

/// Both handed over earlier: listed in date order, the trade-in first.
#[test]
fn earlier_days_are_listed_in_date_order() {
    let r = run(
        HP,
        json!({"deposit": "100.00", "deposit_date": "2026-07-10",
               "trade_in": "250.00", "trade_in_date": "2026-07-02"}),
    );
    let items: Vec<&str> = r["paid_before_start"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["item"].as_str().unwrap())
        .collect();
    assert_eq!(items, ["trade_in", "deposit"]);
    let days: Vec<&str> = r["journals"]["before_start"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["date"].as_str().unwrap())
        .collect();
    assert_eq!(days, ["2026-07-02", "2026-07-10"]);
    let start = &r["journals"]["start"]["lines"];
    assert_eq!(
        start[2],
        json!({"account": "paid_before_start", "debit": "0.00", "credit": "350.00"})
    );
}

/// A chattel mortgage deposit paid on 10 July for the purchase on 15 July is
/// part of the price all the same, and the Division 40 cost's first element
/// counts it (ITAA 1997 s 40-180(1)): $1,000.00 + $100.00 = $1,100.00, less a
/// nil credit for a purchaser not registered.
#[test]
fn a_chattel_mortgage_deposit_paid_earlier_changes_no_amount() {
    let given = json!({"deposit": "100.00", "gst": {"registered": false},
                       "division_40_cost": {"car_limit": false}});
    let mut earlier = given.clone();
    earlier["deposit_date"] = json!("2026-07-10");
    let (r, start) = (run(CM, earlier.clone()), run(CM, given.clone()));
    assert_eq!(r["amounts"], start["amounts"]);
    assert_eq!(r["amounts"]["division_40_cost"], "1100.00");
    assert_eq!(
        r["paid_before_start"],
        json!([{"item": "deposit", "date": "2026-07-10", "amount": "100.00"}])
    );
    let authority = |given: &Value, id: &str| {
        let steps = steps(CM, given.clone());
        steps.iter().find(|s| s["id"] == id).unwrap()["authority"].clone()
    };
    let deposit = authority(&earlier, "deposit");
    assert!(deposit.as_str().unwrap().contains("before the purchase"));
    assert_ne!(deposit, authority(&given, "deposit"));
    assert_eq!(
        authority(&earlier, "trade_in"),
        authority(&given, "trade_in")
    );
    assert_eq!(r["schedule"], start["schedule"]);
    // A trade-in handed over on 12 July: its step says so; the price is the
    // same $1,000.00 + $100.00 + $250.00 = $1,350.00.
    let traded = json!({"deposit": "100.00", "trade_in": "250.00", "trade_in_date": "2026-07-12",
                        "gst": {"registered": false}});
    let text = authority(&traded, "trade_in");
    assert!(
        text.as_str()
            .unwrap()
            .contains("handed over before the purchase")
    );
    assert_eq!(authority(&traded, "deposit"), authority(&given, "deposit"));
    assert_eq!(run(CM, traded)["amounts"]["price"], "1350.00");
}

/// The loan is a separate, input taxed supply (GST Act s 40-5(1)), so separate
/// tax invoices change no chattel mortgage figure.
#[test]
fn separate_invoices_change_no_chattel_mortgage_figure() {
    let mut separate = registered();
    separate["tax_invoices"] = json!("separate");
    assert_eq!(
        run(CM, json!({"gst": separate})).to_string(),
        run(CM, json!({"gst": registered()})).to_string()
    );
}

/// For every computed shape the payments listed come to
/// what is paid, deposit and trade-in included, to the cent, and no credit is
/// split (a purchaser not registered has a nil credit).
#[test]
fn the_payments_listed_come_to_what_is_paid() {
    for (command, trade_in_date) in [(HP, "2026-07-15"), (CM, "2026-07-15"), (CM, "2026-07-01")] {
        let given = json!({"deposit": "100.00", "deposit_date": "2026-07-01", "trade_in": "50.00",
                           "trade_in_date": trade_in_date, "gst": {"registered": false}});
        let r = run(command, given.clone());
        let before: i64 = r["paid_before_start"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| money(&p["amount"]))
            .sum();
        // What the result shows was paid or credited up front, less what it
        // lists before the start, was paid at it.
        let upfront = money(&r["amounts"]["deposit"]) + money(&r["amounts"]["trade_in"]);
        let at_start = upfront - before;
        let expected = if trade_in_date == "2026-07-15" {
            5_000
        } else {
            0
        };
        assert_eq!(at_start, expected, "{command} {trade_in_date}");
        let scheduled: i64 = r["schedule"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| money(&row["payment"]) + money(&row["balloon"]))
            .sum();
        let paid = money(&r["amounts"]["total_payments"]) + 15_000;
        assert_eq!(
            before + at_start + scheduled,
            paid,
            "{command} {trade_in_date}"
        );
        assert_eq!(r["amounts"]["input_tax_credit"], "0.00", "{command}");
        let credits = steps(command, given);
        let credits = credits.iter().filter(|s| s["id"] == "input_tax_credit");
        assert_eq!(credits.count(), 1, "{command}");
    }
}

/// With a substituted accounting period from 1 January 2026, a deposit on 1
/// March 2026 is in the period the purchase on 15 July falls in; without it,
/// 1 March is in the 2025-26 income year and refused.
#[test]
fn the_earliest_day_is_the_first_of_the_start_s_year_or_period() {
    let given = json!({"deposit": "100.00", "deposit_date": "2026-03-01",
                       "substituted_accounting_period": {"start": "2026-01-01", "end": "2026-12-31"}});
    assert_eq!(
        run(CM, given.clone())["paid_before_start"][0]["date"],
        "2026-03-01"
    );
    // The period's first day is taken; the day before it is refused.
    let mut edge = given.clone();
    edge["deposit_date"] = json!("2026-01-01");
    run(CM, edge.clone());
    edge["deposit_date"] = json!("2025-12-31");
    assert_eq!(code(CM, edge), "hire_purchase.upfront_date_outside_year");
    let mut ordinary = given;
    ordinary["substituted_accounting_period"] = Value::Null;
    assert_eq!(
        code(CM, ordinary),
        "hire_purchase.upfront_date_outside_year"
    );
    for command in [HP, CM] {
        run(
            command,
            json!({"deposit": "100.00", "deposit_date": "2026-07-01"}),
        );
        assert_eq!(
            code(
                command,
                json!({"deposit": "100.00", "deposit_date": "2026-06-30"})
            ),
            "hire_purchase.upfront_date_outside_year"
        );
    }
}

/// Each shape the law read does not settle, and
/// each date that cannot be a deposit's or trade-in's, is refused with its
/// own code and no figure; a date is never ignored.
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "table-driven integration test covering statutory and boundary cases"
)]
fn each_unsettled_or_impossible_shape_is_refused_with_its_own_code() {
    let mut separate = registered();
    separate["tax_invoices"] = json!("separate");
    let mut both = registered();
    both["tax_invoices"] = json!("both");
    let shared = [
        (
            json!({"deposit": "100.00", "deposit_date": "2026-07-16"}),
            "hire_purchase.upfront_date_after_start",
        ),
        (
            json!({"trade_in": "50.00", "trade_in_date": "2027-06-30"}),
            "hire_purchase.upfront_date_after_start",
        ),
        (
            json!({"trade_in": "50.00", "trade_in_date": "2025-07-15"}),
            "hire_purchase.upfront_date_outside_year",
        ),
        (
            json!({"deposit_date": "2026-07-01"}),
            "hire_purchase.upfront_date_without_amount",
        ),
        (
            json!({"deposit": "0.00", "deposit_date": "2026-07-15"}),
            "hire_purchase.upfront_date_without_amount",
        ),
        (
            json!({"trade_in_date": "2026-07-15"}),
            "hire_purchase.upfront_date_without_amount",
        ),
        (
            json!({"deposit": "100.00", "deposit_date": "2026-02-30"}),
            "input.date_invalid",
        ),
        (
            json!({"deposit": "100.00", "deposit_date": "15/07/2026"}),
            "input.date_invalid",
        ),
        (
            json!({"deposit": "100.00", "deposit_date": 20260715}),
            "input.date_invalid",
        ),
        (
            json!({"trade_in": "50.00", "trade_in_date": ""}),
            "input.date_invalid",
        ),
        (
            json!({"deposit": "100.00", "deposit_date": "2026-07-01", "gst": registered()}),
            "hire_purchase.deposit_date_gst_unsettled",
        ),
        (
            json!({"deposit": "100.00", "deposit_date": "2026-07-01", "gst": {"registered": true}}),
            "hire_purchase.deposit_date_gst_unsettled",
        ),
        (
            json!({"deposit": "100.00", "deposit_date": "2026-07-01", "gst": {}}),
            "hire_purchase.deposit_date_gst_unsettled",
        ),
        (
            json!({"trade_in": "50.00", "trade_in_date": "2026-07-01", "gst": registered()}),
            "hire_purchase.trade_in_date_gst_unsettled",
        ),
        (
            json!({"deposit": "100.00", "deposit_date": "2026-07-02", "trade_in": "50.00",
                "trade_in_date": "2026-07-01", "gst": registered()}),
            "hire_purchase.deposit_date_gst_unsettled",
        ),
        (json!({"gst": both}), "hire_purchase.gst_fact_invalid"),
    ];
    for command in [HP, CM] {
        for (given, expected) in &shared {
            let input = input(command, given);
            assert!(api::evaluate(command, &input).is_err(), "{command} {given}");
            assert_eq!(code(command, given.clone()), *expected, "{command} {given}");
        }
    }
    assert_eq!(
        code(HP, json!({"gst": separate})),
        "hire_purchase.separate_invoices_unsupported"
    );
    let mut not_registered = json!({"registered": false});
    not_registered["accounting_basis"] = json!("cash");
    assert_eq!(
        code(HP, json!({"gst": not_registered})),
        "input.field_unknown"
    );
}

/// A hire purchase on separate tax invoices is refused whatever else the GST
/// facts give, complete, incomplete or without `registered`, unless
/// `registered` is false; never a schedule.
#[test]
fn a_hire_purchase_on_separate_invoices_is_refused_whatever_else_the_gst_facts_say() {
    let mut complete = registered();
    complete["tax_invoices"] = json!("separate");
    for gst in [
        complete,
        json!({"registered": true, "tax_invoices": "separate"}),
        json!({"tax_invoices": "separate"}),
        json!({"tax_invoices": "separate", "asset": "passenger_car"}),
    ] {
        let given = json!({"gst": gst});
        assert!(api::evaluate(HP, &input(HP, &given)).is_err(), "{given}");
        assert_eq!(
            code(HP, given.clone()),
            "hire_purchase.separate_invoices_unsupported",
            "{given}"
        );
    }
}

/// A hirer or purchaser neither registered nor required to be registered has no input
/// tax credit (GST Act s 11-5(d)), so separate tax invoices settle nothing to attribute: either
/// command gives the figures of one invoice. A chattel mortgage gives them for
/// `registered` absent too, as it did before.
#[test]
fn separate_invoices_beside_registered_false_give_the_one_invoice_figures() {
    for command in [HP, CM] {
        let plain = run(command, json!({"gst": {"registered": false}})).to_string();
        for tax_invoices in ["one", "separate"] {
            let gst = json!({"registered": false, "tax_invoices": tax_invoices});
            assert_eq!(
                run(command, json!({"gst": gst})).to_string(),
                plain,
                "{command}"
            );
        }
        let dated = json!({"deposit": "100.00", "deposit_date": "2026-07-10",
                           "gst": {"registered": false, "tax_invoices": "separate"}});
        let mut plain = dated.clone();
        plain["gst"] = json!({"registered": false});
        assert_eq!(
            run(command, dated).to_string(),
            run(command, plain).to_string()
        );
    }
    assert_eq!(
        run(CM, json!({"gst": {"tax_invoices": "separate"}})).to_string(),
        run(CM, json!({"gst": {"tax_invoices": "one"}})).to_string()
    );
}

/// Walk-through, by hand: a hirer not registered, on separate tax invoices,
/// pays a $100 deposit on 1 July 2026 and hands over a $250 trade-in on 10
/// July for the agreement from 15 July. The notional loan principal stays
/// $1,000.00 (s 240-25(3)); at exactly 10% a month each month's interest is
/// $100.00, paid on 15 August with the first $100 instalment and on 15
/// September with the second and the $1,000 balloon ($1,100.00). There is no
/// credit, so no GST line. The year's totals: asset $1,350.00 debit;
/// liability $1,200.00 debit (2 payments) and credit (start $1,000.00 and
/// interest $200.00); interest $200.00; `paid_before_start` $350.00 each way;
/// trade-in $250.00 credit; bank $1,300.00 credit ($100 + $100 + $1,100);
/// debits and credits $3,100.00 each.
#[test]
fn walk_through_a_hirer_not_registered_with_earlier_payments() {
    let given = json!({"deposit": "100.00", "deposit_date": "2026-07-01",
                       "trade_in": "250.00", "trade_in_date": "2026-07-10",
                       "gst": {"registered": false, "tax_invoices": "separate"}});
    let r = run(HP, given.clone());
    let mut one = given;
    one["gst"] = json!({"registered": false});
    assert_eq!(r.to_string(), run(HP, one).to_string());
    let line = |account: &str, debit: &str, credit: &str| json!({"account": account, "debit": debit, "credit": credit});
    let interest = json!([
        line("hire_purchase_liability", "0.00", "100.00"),
        line("interest_expense", "100.00", "0.00")
    ]);
    assert_eq!(
        r["journals"],
        json!({
            "gst_booked": false,
            "before_start": [
                {"date": "2026-07-01", "lines": [
                    line("paid_before_start", "100.00", "0.00"),
                    line("bank", "0.00", "100.00")]},
                {"date": "2026-07-10", "lines": [
                    line("paid_before_start", "250.00", "0.00"),
                    line("trade_in_allowance", "0.00", "250.00")]}],
            "start": {"date": "2026-07-15", "lines": [
                line("hire_purchase_asset", "1350.00", "0.00"),
                line("hire_purchase_liability", "0.00", "1000.00"),
                line("paid_before_start", "0.00", "350.00")]},
            "periods": [
                {"instalment": 1, "date": "2026-08-15", "lines": interest},
                {"instalment": 2, "date": "2026-09-15", "lines": interest}],
            "payments": [
                {"instalment": 1, "date": "2026-08-15", "lines": [
                    line("hire_purchase_liability", "100.00", "0.00"),
                    line("bank", "0.00", "100.00")]},
                {"instalment": 2, "date": "2026-09-15", "lines": [
                    line("hire_purchase_liability", "1100.00", "0.00"),
                    line("bank", "0.00", "1100.00")]}],
            "payout": null,
            "by_income_year": [{"income_year": "2026-27", "lines": [
                line("hire_purchase_asset", "1350.00", "0.00"),
                line("hire_purchase_liability", "1200.00", "1200.00"),
                line("interest_expense", "200.00", "0.00"),
                line("paid_before_start", "350.00", "350.00"),
                line("trade_in_allowance", "0.00", "250.00"),
                line("bank", "0.00", "1300.00")]}],
            "across_30_june": []
        })
    );
    assert_eq!(r["amounts"]["input_tax_credit"], "0.00");
}

/// Walk-through: a registered hirer with the goods and the credit on separate
/// tax invoices is refused, with this message and no figure.
#[test]
fn walk_through_a_registered_hirer_on_separate_invoices_is_refused() {
    let mut gst = registered();
    gst["tax_invoices"] = json!("separate");
    let refusal = api::evaluate_coded(HP, &input(HP, &json!({"gst": gst}))).unwrap_err();
    assert_eq!(refusal.code, "hire_purchase.separate_invoices_unsupported");
    assert_eq!(
        refusal.message,
        "gst: with the goods and the credit on separate tax invoices they are separate acquisitions (GSTR 2000/29 para 104A), each rounded on its own invoice (GST Act s 9-90(1)) and each input tax credit attributable to the tax period in which any of the consideration for that acquisition is provided or, if before then an invoice relating to it is issued, the tax period in which that invoice is issued (s 29-10(1)). This worksheet is not told when each invoice was issued or when the instalments first provide consideration for the credit, so it works separate invoices only for a hirer neither registered nor required to be registered, who has no input tax credit (s 11-5(d))."
    );
}

/// Walk-through, by hand: a December balancer (accounting period 1 January to
/// 31 December 2026, in lieu of 2026-27) pays a $100 deposit on 1 January
/// 2026, the period's first day and in the 2025-26 income year, for a
/// purchase on 15 December 2026 financed at 12% a year over 3 months
/// ($340.02, $340.02, $340.03, as `chattel_mortgage.rs` works by hand).
/// Period 1, 15 December to 15 January 2027, spans 31 December (17 days
/// before 1 January, 14 from it): its $10.00 is set apart. Periods 2 and 3
/// ($6.70 and $3.37) fall in the 2027 period, in lieu of 2027-28: $10.07.
/// A deposit on 31 December 2025, the day before the period, is refused.
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "table-driven integration test covering statutory and boundary cases"
)]
fn walk_through_a_substituted_period_with_payments_either_side_of_its_end() {
    let period = json!({"start": "2026-01-01", "end": "2026-12-31"});
    let given = json!({"deposit": "100.00", "deposit_date": "2026-01-01",
                       "start_date": "2026-12-15", "gst": {"registered": false},
                       "substituted_accounting_period": period});
    let r = run(CM, given.clone());
    assert_eq!(
        r["paid_before_start"],
        json!([{"item": "deposit", "date": "2026-01-01", "amount": "100.00"}])
    );
    // Instalment, period start and end, paid, opening, interest, payment,
    // principal, closing.
    let keys = [
        "instalment",
        "period_start",
        "period_end",
        "payment_date",
        "opening",
        "interest",
        "payment",
        "principal",
        "closing",
    ];
    let rows: Vec<String> = r["schedule"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| {
            let cells = keys.map(|k| row[k].as_str().map_or(row[k].to_string(), str::to_owned));
            cells.join(" ")
        })
        .collect();
    assert_eq!(
        rows,
        [
            "1 2026-12-15 2027-01-15 2027-01-15 1000.00 10.00 340.02 330.02 669.98",
            "2 2027-01-15 2027-02-15 2027-02-15 669.98 6.70 340.02 333.32 336.66",
            "3 2027-02-15 2027-03-15 2027-03-15 336.66 3.37 340.03 336.66 0.00",
        ]
    );
    assert_eq!(
        r["interest_by_income_year"],
        json!([{"income_year": "2027-28", "first_instalment": 2, "last_instalment": 3,
                "interest": "10.07"}])
    );
    assert_eq!(
        r["interest_across_30_june"],
        json!([{"instalment": 1, "interest": "10.00",
                "income_years": ["2026-27", "2027-28"], "days": [17, 14]}])
    );
    assert_eq!(r["amounts"]["price"], "1100.00");
    let mut earlier = given;
    earlier["deposit_date"] = json!("2025-12-31");
    assert_eq!(code(CM, earlier), "hire_purchase.upfront_date_outside_year");
}

/// Each shared refusal states the law of the command that raised it: a hirer
/// is treated as not on a cash basis (GST Act s 158-5(2)), and only a hire
/// purchase has arrangement payments (ITAA 1997 s 240-25(3)).
#[test]
fn each_shared_refusal_states_its_own_command_s_law() {
    let message = |command: &str, given: Value| {
        api::evaluate_coded(command, &input(command, &given))
            .unwrap_err()
            .message
    };
    let early = json!({"deposit": "100.00", "deposit_date": "2026-07-10", "gst": registered()});
    assert!(!message(HP, early.clone()).contains("29-10(2)(b)"));
    assert!(message(CM, early).contains("29-10(2)(b)"));
    let late = json!({"deposit": "100.00", "deposit_date": "2026-07-16"});
    let hire_purchase = message(HP, late.clone());
    assert!(hire_purchase.contains("s 240-25(3)") && hire_purchase.contains("arrangement payment"));
    let chattel_mortgage = message(CM, late);
    assert!(!chattel_mortgage.contains("240-25") && !chattel_mortgage.contains("payments"));
    assert!(chattel_mortgage.contains("day of the purchase"));
}

/// No date panics, at either end of the dates read, on 29
/// February or in 2100, for either command, with and without GST facts or a
/// substituted accounting period.
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "table-driven integration test covering statutory and boundary cases"
)]
fn no_date_panics() {
    let days = [
        "1899-12-31",
        "1900-01-01",
        "1900-02-29",
        "2000-02-29",
        "2026-02-29",
        "2028-02-29",
        "2026-06-30",
        "2026-07-01",
        "2027-06-30",
        "2027-07-01",
        "2100-02-28",
        "2100-02-29",
        "2100-06-30",
        "2100-07-01",
        "2100-12-31",
        "2101-01-01",
        "0000-01-01",
        "9999-12-31",
    ];
    let starts = [
        ("2026-07-01", "2026-27"),
        ("2027-06-30", "2026-27"),
        ("2028-02-29", "2027-28"),
    ];
    let period = json!({"start": "2026-01-01", "end": "2026-12-31"});
    for command in [HP, CM] {
        for (start, year) in starts {
            for day in days {
                for key in ["deposit_date", "trade_in_date"] {
                    for extra in [
                        json!({}),
                        json!({"gst": registered()}),
                        json!({"substituted_accounting_period": period}),
                    ] {
                        let mut given = extra.clone();
                        for (k, v) in [
                            ("start_date", json!(start)),
                            ("year", json!(year)),
                            ("deposit", json!("100.00")),
                            ("trade_in", json!("50.00")),
                            (key, json!(day)),
                        ] {
                            given[k] = v;
                        }
                        if command == HP && extra.get("substituted_accounting_period").is_some() {
                            continue;
                        }
                        let _ = api::evaluate_coded(command, &input(command, &given));
                    }
                }
            }
        }
    }
}
