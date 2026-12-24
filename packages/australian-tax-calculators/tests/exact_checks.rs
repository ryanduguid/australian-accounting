// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Worksheets against answers worked separately in exact fractions, from each
//! worksheet's stated scope and never from its code. Nothing is rounded until the
//! scope says so, and then exact halves go away from nil. The cases are seeded, so a
//! failure repeats.
use australian_tax_calculators::api;
use num_bigint::BigInt;
use num_rational::Ratio;
use num_traits::{One, Zero};
use serde_json::{Value, json};

const CASES: u64 = 200;

type BigRational = Ratio<BigInt>;

/// `SplitMix64`, as in `properties.rs`.
struct Rng(u64);

impl Rng {
    /// Uniform in `low..=high`.
    fn int(&mut self, low: i64, high: i64) -> i64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        low + (z % (high - low + 1) as u64) as i64
    }

    fn bool(&mut self) -> bool {
        self.int(0, 1) == 1
    }

    /// Cents from `low` to a limit that is itself small, middling or large.
    fn cents(&mut self, low: i64) -> i64 {
        let high = [1_000, 1_000_000, 5_000_000_000][self.int(0, 2) as usize];
        self.int(low, low + high)
    }
}

fn ratio(top: i64, bottom: i64) -> BigRational {
    BigRational::new(top.into(), bottom.into())
}

/// `value` rounded to `places`, exact halves away from zero.
fn rounded(value: &BigRational, places: u32) -> BigRational {
    let scale = BigRational::from(BigInt::from(10).pow(places));
    (value * &scale).round() / scale
}

/// `value` rounded and written with `places` decimal places.
fn text(value: &BigRational, places: u32) -> String {
    let scale = BigInt::from(10).pow(places);
    let units = (value * BigRational::from(scale)).round().to_integer();
    let sign = if units < BigInt::zero() { "-" } else { "" };
    let width = places as usize + 1;
    let digits = format!("{:0>width$}", units.magnitude().to_string());
    let (whole, part) = digits.split_at(digits.len() - places as usize);
    format!("{sign}{whole}.{part}")
}

fn cents(value: &BigRational) -> String {
    text(value, 2)
}

/// A whole number of 1 / 10^`places`, as an input.
fn input(units: i64, places: u32) -> String {
    text(&ratio(units, 10_i64.pow(places)), places)
}

fn answer(command: &str, facts: &Value) -> Value {
    api::evaluate(command, facts).unwrap_or_else(|e| panic!("{command} {facts}: {e:?}"))
}

/// Each schedule row's interest, as shown.
fn interest_column(out: &Value) -> Vec<&str> {
    let rows = out["schedule"].as_array().unwrap().iter();
    rows.map(|row| row["interest"].as_str().unwrap()).collect()
}

fn days_in_month(year: i64, month: i64) -> i64 {
    match month {
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

fn next_day((year, month, day): (i64, i64, i64)) -> (i64, i64, i64) {
    if day < days_in_month(year, month) {
        (year, month, day + 1)
    } else if month < 12 {
        (year, month + 1, 1)
    } else {
        (year + 1, 1, 1)
    }
}

fn iso((year, month, day): (i64, i64, i64)) -> String {
    format!("{year}-{month:02}-{day:02}")
}

/// A loan's balance and the interest it has accrued since the last debit.
struct Loan {
    balance: BigRational,
    accrued: BigRational,
    interest: BigRational,
}

impl Loan {
    /// A drawing or a repayment of at most the balance.
    fn move_money(&mut self, rng: &mut Rng, date: &str) -> Value {
        let owing = (&self.balance * ratio(100, 1)).to_integer();
        let owing = i64::try_from(owing).unwrap();
        let drawing = owing == 0 || rng.bool();
        let amount = if drawing {
            rng.cents(1)
        } else {
            rng.int(1, owing)
        };
        self.balance += ratio(if drawing { amount } else { -amount }, 100);
        let kind = if drawing { "drawing" } else { "repayment" };
        json!({"date": date, "kind": kind, "amount": input(amount, 2)})
    }

    fn debit_interest(&mut self) -> BigRational {
        let debit = rounded(&self.accrued, 2);
        self.accrued = BigRational::zero();
        self.balance += &debit;
        self.interest += &debit;
        debit
    }
}

/// A made-up loan's facts, its interest debits (date, amount and balance) and how it ends.
fn loan_case(rng: &mut Rng) -> (Value, Vec<[String; 3]>, Loan) {
    let mut day = (2026, 7, rng.int(1, 31));
    let (start, opening, first_rate) = (day, rng.cents(0), rng.int(0, 10_000));
    let mut rate = first_rate;
    let mut loan = Loan {
        balance: ratio(opening, 100),
        accrued: BigRational::zero(),
        interest: BigRational::zero(),
    };
    let (mut debits, mut entries, mut changes) = (vec![], vec![], vec![]);
    let length = rng.int(1, 900);
    for index in 1..=length {
        if index > 1 {
            day = next_day(day);
            if rng.int(0, 99) == 0 {
                rate = rng.int(0, 10_000);
                changes.push(json!({"date": iso(day), "annual_rate": input(rate, 4)}));
            }
        }
        if rng.int(0, 19) == 0 {
            entries.push(loan.move_money(rng, &iso(day)));
        }
        loan.accrued += &loan.balance * ratio(rate, 10_000 * 365);
        if day.2 == days_in_month(day.0, day.1) || index == length {
            let debit = loan.debit_interest();
            if !debit.is_zero() {
                debits.push([iso(day), cents(&debit), cents(&loan.balance)]);
            }
        }
    }
    let facts = json!({
        "scope_confirmed": true, "year": "2026-27",
        "opening_balance": input(opening, 2), "annual_rate": input(first_rate, 4),
        "start_date": iso(start), "end_date": iso(day),
        "transactions": entries, "rate_changes": changes,
    });
    (facts, debits, loan)
}

/// By hand: $10,000 drawn on 1 July 2026 at 7.3% is $2 a day, so 31 days to
/// 31 July add $62.00.
#[test]
fn loan_transactions_match_exact_daily_interest() {
    for seed in 0..CASES {
        let (facts, debits, loan) = loan_case(&mut Rng(seed));
        let out = answer("loan-transactions", &facts);
        let got: Vec<_> = out["statement_rows"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|row| row["details"] == "Interest")
            .map(|row| ["date", "debit", "balance"].map(|key| row[key].as_str().unwrap()))
            .collect();
        assert_eq!(got, debits, "seed {seed}: {facts}");
        let amounts = &out["amounts"];
        assert_eq!(
            amounts["total_interest"],
            cents(&loan.interest),
            "seed {seed}"
        );
        assert_eq!(
            amounts["closing_balance"],
            cents(&loan.balance),
            "seed {seed}"
        );
    }
}

/// The level payment at the end of each period that leaves `last` owing.
fn level_instalment(
    amount: &BigRational,
    last: &BigRational,
    rate: &BigRational,
    count: i64,
) -> BigRational {
    let growth = rate + BigRational::one();
    // What $1 paid each period, and $1 lent, come to at the end.
    let (mut paid, mut lent) = (BigRational::zero(), BigRational::one());
    for _ in 0..count {
        paid = paid * &growth + BigRational::one();
        lent *= &growth;
    }
    rounded(&((amount * lent - last) / paid), 2)
}

/// Each period's interest as shown, rounded on the total to date, and the balance left.
fn interest_shown(
    amount: &BigRational,
    instalment: &BigRational,
    rate: &BigRational,
    count: i64,
) -> (Vec<String>, BigRational) {
    let mut owing = amount.clone();
    let (mut to_date, mut before) = (BigRational::zero(), BigRational::zero());
    let mut shown = vec![];
    for _ in 0..count {
        let interest = &owing * rate;
        to_date += &interest;
        owing += interest - instalment;
        let now = rounded(&to_date, 2);
        shown.push(cents(&(&now - before)));
        before = now;
    }
    (shown, owing)
}

/// By hand: $1,200 over 2 months at 12% a year is 1% a month, so the instalment is
/// 1,200 x 1.01^2 x 0.01 / (1.01^2 - 1) = $609.01 and the first interest is $12.00.
#[test]
fn chattel_mortgages_at_a_stated_rate_match_exact_schedules() {
    for seed in 0..CASES {
        let mut rng = Rng(seed);
        let (frequency, periods) = [("monthly", 12), ("weekly", 52)][rng.int(0, 1) as usize];
        let financed = rng.cents(100_000);
        let balloon = if rng.bool() {
            rng.int(0, financed / 2)
        } else {
            0
        };
        let count = [2, 12, 60, 120][rng.int(0, 3) as usize];
        let annual = rng.int(0, 4_000);
        let facts = json!({
            "scope_confirmed": true, "year": "2026-27", "timing": "in_arrears",
            "start_date": iso((2026, 7, rng.int(1, 31))),
            "amount_financed": input(financed, 2), "balloon": input(balloon, 2),
            "annual_rate": input(annual, 4), "instalments": count, "frequency": frequency,
        });
        let (amount, last) = (ratio(financed, 100), ratio(balloon, 100));
        let rate = ratio(annual, 10_000 * periods);
        let instalment = level_instalment(&amount, &last, &rate, count);
        let (interest, owing) = interest_shown(&amount, &instalment, &rate, count);
        let adjustment = rounded(&(owing - &last), 2);
        let paid = &instalment * ratio(count, 1) + &last + &adjustment;

        let out = answer("chattel-mortgage-schedule", &facts);
        for (key, want) in [
            ("instalment", &instalment),
            ("final_adjustment", &adjustment),
            ("total_payments", &paid),
            ("total_interest", &(&paid - &amount)),
        ] {
            assert_eq!(
                out["amounts"][key],
                cents(want),
                "{key}, seed {seed}: {facts}"
            );
        }
        let schedule = out["schedule"].as_array().unwrap();
        let got = interest_column(&out);
        assert_eq!(got, interest, "seed {seed}: {facts}");
        assert_eq!(
            schedule.last().unwrap()["closing"],
            "0.00",
            "seed {seed}: {facts}"
        );
    }
}

/// A made-up line, its value at the current rate and its provision.
fn leave_line(rng: &mut Rng, label: i64) -> (Value, String, BigRational) {
    let (hours, pay) = (rng.int(1, 500_000), rng.int(1, 50_000));
    let (probability, short) = (rng.int(0, 1_000), rng.bool());
    let mut line = json!({
        "label": format!("Line {label}"), "leave": "long_service",
        "hours": input(hours, 2), "hourly_rate": input(pay, 2),
        "probability": input(probability, 3), "settled_within_12_months": short,
    });
    let mut value = ratio(hours, 100) * ratio(pay, 100);
    let current = cents(&value);
    if !short {
        let (years, growth, discount) = (rng.int(1, 50), rng.int(0, 2_000), rng.int(0, 2_000));
        line["years_to_settlement"] = json!(years);
        line["salary_growth"] = json!(input(growth, 4));
        line["discount_rate"] = json!(input(discount, 4));
        line["can_defer_settlement"] = json!(true);
        for _ in 0..years {
            value *= ratio(10_000 + growth, 10_000 + discount);
        }
    }
    (
        line,
        current,
        rounded(&(value * ratio(probability, 1_000)), 2),
    )
}

/// By hand: 100 hours at $50 growing 10% for 1 year is $5,500, and at a 50%
/// probability discounted at 10% it is $2,500.
#[test]
fn leave_provisions_match_exact_present_values() {
    for seed in 0..CASES {
        let mut rng = Rng(seed);
        let (mut lines, mut want) = (vec![], vec![]);
        let mut total = BigRational::zero();
        for label in 0..rng.int(1, 8) {
            let (line, current, provision) = leave_line(&mut rng, label);
            lines.push(line);
            want.push([current, cents(&provision)]);
            total += provision;
        }
        let facts = json!({
            "scope_confirmed": true, "year": "2025-26", "lines": lines,
            "defined_benefit_plan": false, "plan_assets": false,
        });
        let out = answer("leave-provisions", &facts);
        let keys = ["value_at_current_rate", "provision"];
        let got: Vec<_> = out["lines"]
            .as_array()
            .unwrap()
            .iter()
            .map(|line| keys.map(|key| line[key].as_str().unwrap()))
            .collect();
        assert_eq!(got, want, "seed {seed}: {facts}");
        assert_eq!(
            out["amounts"]["total_provision"],
            cents(&total),
            "seed {seed}: {facts}"
        );
    }
}

/// By hand: WIP of $100 on revenue of $1,000 is 36.5 days of a 365-day year, and
/// receivables of $200 on billings of $1,000 are 73, so lock-up is 109.5 days.
#[test]
fn wip_lockup_matches_exact_days() {
    for seed in 0..CASES {
        let mut rng = Rng(seed);
        let (mut entries, mut wip) = (vec![], 0);
        for label in 0..rng.int(1, 20) {
            let amount = rng.cents(0);
            wip += amount;
            entries.push(json!({
                "label": format!("Client {label}"), "amount": input(amount, 2),
                "date": format!("2026-06-{:02}", rng.int(1, 30)),
            }));
        }
        let (revenue, billings) = (rng.cents(1), rng.cents(1));
        let (receivables, days) = (rng.cents(0), rng.int(1, 3_660));
        let facts = json!({
            "scope_confirmed": true, "year": "2025-26", "as_at": "2026-06-30",
            "entries": entries, "fee_revenue": input(revenue, 2), "days": days,
            "receivables": input(receivables, 2), "billings": input(billings, 2),
        });
        let wip_days = ratio(wip, revenue) * ratio(days, 1);
        let receivable_days = ratio(receivables, billings) * ratio(days, 1);
        let lock_up_days = &wip_days + &receivable_days;
        let out = answer("wip-lockup", &facts);
        assert_eq!(out["amounts"]["wip"], input(wip, 2), "seed {seed}: {facts}");
        for (key, want) in [
            ("wip_days", wip_days),
            ("receivable_days", receivable_days),
            ("lock_up_days", lock_up_days),
        ] {
            assert_eq!(
                out["amounts"][key],
                text(&want, 2),
                "{key}, seed {seed}: {facts}"
            );
            assert_eq!(
                out["rates"][key],
                text(&want, 4),
                "{key}, seed {seed}: {facts}"
            );
        }
    }
}

/// Answers of exactly half a cent, whose working does not end within the digits a
/// calculation carries. Release 2.3.5 got some of the leave and loan ones wrong. Seeded
/// cases almost never land on one. By hand: WIP of $0.25 on revenue of $30 over 3 days
/// is 0.025 days, shown as 0.03, although 0.25 / 30 is 0.008333...
#[test]
fn exact_half_cents_go_up() {
    for odd in (1..400).step_by(2) {
        let want = cents(&ratio(odd, 200));

        let wip = json!({
            "scope_confirmed": true, "year": "2025-26", "as_at": "2026-06-30", "days": 3,
            "entries": [{"label": "A", "amount": input(5 * odd, 2), "date": "2026-06-01"}],
            "fee_revenue": "30.00", "receivables": "0.00", "billings": "1.00",
        });
        let out = answer("wip-lockup", &wip);
        assert_eq!(out["amounts"]["wip_days"], want, "{wip}");

        // Growth equal to the discount leaves hours x $0.01 x 50%.
        let leave = json!({
            "scope_confirmed": true, "year": "2025-26",
            "defined_benefit_plan": false, "plan_assets": false,
            "lines": [{
                "label": "A", "leave": "long_service", "hours": input(odd * 100, 2),
                "hourly_rate": "0.01", "probability": "0.5", "settled_within_12_months": false,
                "years_to_settlement": 50, "salary_growth": "0.07", "discount_rate": "0.07",
                "can_defer_settlement": true,
            }],
        });
        let out = answer("leave-provisions", &leave);
        assert_eq!(out["lines"][0]["provision"], want, "{leave}");

        // $2.50 x odd for 1 day and $6 x odd for 30 add to $182.50 x odd, which earns
        // half a cent x odd at 1%.
        let loan = json!({
            "scope_confirmed": true, "year": "2026-27", "annual_rate": "0.01",
            "start_date": "2026-07-01", "end_date": "2026-07-31", "opening_balance": input(250 * odd, 2),
            "transactions": [{
                "date": "2026-07-02", "kind": "drawing", "amount": input(350 * odd, 2),
            }],
            "rate_changes": [],
        });
        let out = answer("loan-transactions", &loan);
        assert_eq!(out["amounts"]["total_interest"], want, "{loan}");
    }
}

/// By hand: $3,000 over 4 years for 146 of 365 days is $300.00 by prime cost,
/// and 40% taxable use of it is $120.00.
#[test]
fn depreciation_matches_exact_fractions() {
    for seed in 0..CASES {
        let rng = &mut Rng(seed);
        let (cost, life) = (rng.cents(1), rng.int(1, 4_000));
        let (days, taxable_use) = (rng.int(0, 366), rng.int(0, 10_000));
        let (prime_cost, later) = (rng.bool(), rng.bool());
        let opening = if later { rng.int(0, cost) } else { cost };
        let mut facts = json!({
            "scope_confirmed": true, "year": "2023-24", "cost": input(cost, 2),
            "effective_life": input(life, 2), "days": days,
            "taxable_use": input(taxable_use, 4),
            "method": if prime_cost { "prime_cost" } else { "diminishing_value" },
        });
        if later {
            facts["opening_adjustable_value"] = json!(input(opening, 2));
        }
        // A year's rate is 1 / life on cost, or 2 / life on the opening value.
        let base = ratio(if prime_cost { cost } else { 2 * opening }, 100);
        let decline = (base * ratio(days, 365) * ratio(100, life)).min(ratio(opening, 100));
        let out = answer("depreciation", &facts);
        let expected = json!({
            "decline_in_value": cents(&decline),
            "deduction": cents(&(&decline * ratio(taxable_use, 10_000))),
            "closing_adjustable_value": cents(&(ratio(opening, 100) - rounded(&decline, 2))),
        });
        assert_eq!(out["amounts"], expected, "seed {seed}: {facts}");
    }
}

/// Payments a year for each frequency a lease or hire purchase takes.
const FREQUENCIES: [(&str, i64); 5] = [
    ("weekly", 52),
    ("fortnightly", 26),
    ("monthly", 12),
    ("quarterly", 4),
    ("annual", 1),
];

/// A made-up lease's facts, its payments after commencement and its rate a period.
fn lease_case(rng: &mut Rng) -> (Value, Vec<BigRational>, BigRational) {
    let (frequency, per_year) = FREQUENCIES[rng.int(0, 4) as usize];
    let count = rng.int(1, (10 * per_year).min(120));
    let (payment, residual) = (rng.int(10_000, 5_000_000), rng.int(0, 1) * rng.cents(1));
    let (discount, advance) = (rng.int(0, 200_000), rng.bool());
    let facts = json!({
        "scope_confirmed": true, "year": "2026-27", "payment": input(payment, 2),
        "payments": count, "frequency": frequency,
        "timing": if advance { "advance" } else { "arrears" },
        "discount_rate": input(discount, 6), "commencement": iso((2026, 7, rng.int(1, 31))),
        "residual": input(residual, 2), "prepaid": input(rng.int(0, 100_000), 2),
        "initial_direct_costs": input(rng.int(0, 100_000), 2),
        "restoration": input(rng.int(0, 100_000), 2),
        "ownership_transfers": false, "remeasurement": false,
    });
    // In advance, the first payment falls at commencement and any residual a
    // period after the last.
    let mut due = vec![ratio(payment, 100); (count - i64::from(advance)) as usize];
    if advance && residual > 0 {
        due.push(ratio(residual, 100));
    } else if let Some(last) = due.last_mut() {
        *last += ratio(residual, 100);
    }
    (facts, due, ratio(discount, 1_000_000 * per_year))
}

/// Each payment's interest, half up to the cent, the last taking what is left.
fn lease_interest(
    liability: &BigRational,
    due: &[BigRational],
    rate: &BigRational,
) -> Vec<BigRational> {
    let mut owing = liability.clone();
    let mut shown = vec![];
    for (index, paid) in due.iter().enumerate() {
        let interest = if index + 1 == due.len() {
            paid - &owing
        } else {
            rounded(&(&owing * rate), 2)
        };
        owing += &interest - paid;
        shown.push(interest);
    }
    shown
}

/// A list's `key`, added up.
fn total(rows: &Value, key: &str) -> BigRational {
    let units = |row: &Value| {
        row[key]
            .as_str()
            .unwrap()
            .replace('.', "")
            .parse::<i64>()
            .unwrap()
    };
    ratio(rows.as_array().unwrap().iter().map(units).sum(), 100)
}

/// The liability, the payments made by commencement, and the direct and
/// restoration costs.
fn right_of_use_asset(facts: &Value, liability: &BigRational) -> BigRational {
    let mut keys = vec!["prepaid", "initial_direct_costs", "restoration"];
    if facts["timing"] == "advance" {
        keys.push("payment");
    }
    let costs = keys.iter().map(|key| total(&json!([facts]), key));
    costs.fold(liability.clone(), |asset, cost| asset + cost)
}

/// By hand: 2 yearly payments of $1,100 in arrears at 10% are worth
/// 1,100 / 1.1 + 1,100 / 1.21 = $1,909.09, so interest is $190.91 then $100.00.
#[test]
fn lessee_leases_match_exact_present_values() {
    let mut refused = 0;
    for seed in 0..CASES {
        let (facts, due, rate) = lease_case(&mut Rng(seed));
        let growth = &rate + BigRational::one();
        let worth = due
            .iter()
            .rev()
            .fold(BigRational::zero(), |later, paid| (later + paid) / &growth);
        let liability = rounded(&worth, 2);
        let interest = lease_interest(&liability, &due, &rate);
        // Refused, as the command says: rounding leaves the last interest below nil.
        if interest
            .last()
            .is_some_and(|last| *last < BigRational::zero())
        {
            assert!(
                api::evaluate("lessee-lease", &facts).is_err(),
                "seed {seed}: {facts}"
            );
            refused += 1;
            continue;
        }
        let asset = right_of_use_asset(&facts, &liability);
        let all: BigRational = interest.iter().sum();
        let out = answer("lessee-lease", &facts);
        for (key, expected) in [
            ("lease_liability", &liability),
            ("right_of_use_asset", &asset),
            ("total_interest", &all),
        ] {
            assert_eq!(
                out["amounts"][key],
                cents(expected),
                "seed {seed} {key}: {facts}"
            );
        }
        let rows = out["schedule"].as_array().unwrap();
        let shown = interest_column(&out);
        let expected: Vec<_> = interest.iter().map(cents).collect();
        assert_eq!(shown, expected, "seed {seed}: {facts}");
        let years = &out["income_years"];
        assert_eq!(total(years, "interest"), all, "seed {seed}: {facts}");
        assert_eq!(total(years, "depreciation"), asset, "seed {seed}: {facts}");
    }
    assert!(refused < 10, "{refused} refused");
}

/// The rate a period, to 80 halvings of 0 to 100%, at which `count` payments of
/// `instalment` cents and then `balloon` repay `owing`.
fn implicit_rate(owing: i64, instalment: i64, balloon: i64, count: i64) -> BigRational {
    let one: BigInt = BigInt::one() << 80;
    let (mut low, mut high) = (BigInt::zero(), one.clone());
    while &high - &low > BigInt::one() {
        let middle: BigInt = (&low + &high) >> 1;
        // The balance times `one` to the power of the periods so far.
        let (mut balance, mut scale) = (BigInt::from(owing), BigInt::one());
        for _ in 0..count {
            scale <<= 80;
            balance = balance * (&one + &middle) - &scale * instalment;
        }
        if balance > scale * balloon {
            high = middle;
        } else {
            low = middle;
        }
    }
    BigRational::new(low, one)
}

/// By hand: $1,000 repaid by 2 quarterly payments of $576.19 is 10% a quarter, so
/// interest is $100.00 and then $52.38, to the total of $152.38. An annual period
/// is 2 periods of 6 months (s 240-70(2)), so it is left out.
#[test]
fn hire_purchase_schedules_match_exact_implicit_rates() {
    for seed in 0..CASES {
        let rng = &mut Rng(seed);
        let (frequency, per_year) = FREQUENCIES[rng.int(0, 3) as usize];
        let count = rng.int(2, (10 * per_year).min(48));
        let (financed, advance) = (rng.int(100_000, 100_000_000), rng.bool());
        let balloon = rng.int(0, 1) * rng.int(1, financed / 2);
        let charges = financed * rng.int(1, 40) / 100;
        let instalment = (financed + charges - balloon) / count;
        let facts = json!({
            "scope_confirmed": true, "year": "2026-27", "amount_financed": input(financed, 2),
            "instalment": input(instalment, 2), "instalments": count, "frequency": frequency,
            "timing": if advance { "in_advance" } else { "in_arrears" },
            "balloon": input(balloon, 2), "start_date": iso((2026, 7, rng.int(1, 31))),
        });
        // In advance, the first instalment comes off before any interest and the
        // rest fall at the period ends, with only the balloon at the last.
        let owing = financed - if advance { instalment } else { 0 };
        let end = balloon - if advance { instalment } else { 0 };
        let rate = implicit_rate(owing, instalment, end, count);
        let (interest, _) =
            interest_shown(&ratio(owing, 100), &ratio(instalment, 100), &rate, count);
        let out = answer("hire-purchase-schedule", &facts);
        let rows = out["schedule"].as_array().unwrap();
        let shown = interest_column(&out);
        assert_eq!(shown, interest, "seed {seed}: {facts}");
        let charges = ratio(instalment * count + balloon - financed, 100);
        assert_eq!(
            out["amounts"]["total_interest"],
            cents(&charges),
            "seed {seed}: {facts}"
        );
        assert_eq!(
            rows[rows.len() - 1]["closing"],
            "0.00",
            "seed {seed}: {facts}"
        );
    }
}
