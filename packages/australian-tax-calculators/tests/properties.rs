// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Seeded properties that hold for every input the worksheets accept. The
//! seeds, run counts, explicit examples and input domains are the Python
//! fast-check properties'; the generator is a local SplitMix64.
use australian_tax_calculators::api;
use australian_tax_calculators::decimal::{Decimal, Rounding, with_precision};
use australian_tax_calculators::metadata::{
    PAYG_WITHHOLDING_COEFFICIENTS, PRIOR_RESIDENT_TAX_SCALES, RESIDENT_TAX_SCALES,
    STUDY_LOAN_WITHHOLDING_FROM, supported_periods,
};
use serde_json::{Value, json};

mod common;

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform in `low..=high`.
    fn int(&mut self, low: i64, high: i64) -> i64 {
        low + (self.next() % (high - low + 1) as u64) as i64
    }

    fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.int(0, items.len() as i64 - 1) as usize]
    }

    fn bool(&mut self) -> bool {
        self.next() & 1 == 1
    }

    /// Two-decimal money up to `max_cents`, biased to the ends of the range.
    fn cents(&mut self, max_cents: i64) -> String {
        let cents = match self.int(0, 9) {
            0 => self.int(0, 100),
            1 => max_cents - self.int(0, 100),
            _ => self.int(0, max_cents),
        };
        format!("{}.{:02}", cents / 100, cents % 100)
    }

    fn money(&mut self) -> String {
        self.cents(10_000_000_000)
    }

    fn pay(&mut self) -> String {
        self.cents(10_000_000)
    }

    fn dollars(&mut self) -> i64 {
        match self.int(0, 9) {
            0 => self.int(0, 100),
            _ => self.int(0, 2_000_000),
        }
    }
}

fn d(text: &str) -> Decimal {
    Decimal::parse(text).unwrap()
}

fn n(value: i64) -> Decimal {
    Decimal::from_int(value)
}

fn run(command: &str, input: Value) -> Value {
    let result =
        api::evaluate(command, &input).unwrap_or_else(|e| panic!("{command} {input}: {e}"));
    check_sanity(command, &result);
    // Every input of a command derive explains derives to this result, byte for byte.
    match api::evaluate_coded("derive", &json!({"command": command, "input": input})) {
        Ok(doc) => assert_eq!(
            doc["result"].to_string(),
            result.to_string(),
            "derive {command} {input}"
        ),
        Err(refusal) => assert_eq!(refusal.code, "derivation.unsupported", "{command} {input}"),
    }
    result
}

/// What every worksheet result must say, whatever its inputs: it names its
/// period, scope and sources, and every amount is whole cents and not negative.
fn check_sanity(command: &str, result: &Value) {
    assert_eq!(result["ok"], json!(true), "{command} {result}");
    for key in ["period", "scope"] {
        let text = result[key].as_str().unwrap_or_default();
        assert!(!text.is_empty(), "{command} has no {key}: {result}");
    }
    let sources = result["sources"].as_array();
    assert!(
        sources.is_some_and(|s| !s.is_empty()),
        "{command} cites nothing: {result}"
    );
    for (name, value) in result["amounts"].as_object().unwrap() {
        if value.is_null() {
            continue;
        }
        let text = value
            .as_str()
            .unwrap_or_else(|| panic!("{command} {name} is {value}"));
        let (whole, cents) = text
            .split_once('.')
            .unwrap_or_else(|| panic!("{command} {name} is {text}"));
        assert!(
            cents.len() == 2
                && whole
                    .chars()
                    .chain(cents.chars())
                    .all(|c| c.is_ascii_digit()),
            "{command} {name} is {text}"
        );
    }
}

fn amount(result: &Value, key: &str) -> Decimal {
    d(result["amounts"][key].as_str().unwrap())
}

fn le(a: &Decimal, b: &Decimal) -> bool {
    a.le(b).unwrap()
}

fn eq(a: &Decimal, b: &Decimal) -> bool {
    a.equals(b).unwrap()
}

fn sorted<T: Ord>(a: T, b: T) -> (T, T) {
    if b < a { (b, a) } else { (a, b) }
}

fn sorted_dec(a: String, b: String) -> (String, String) {
    if d(&b).lt(&d(&a)).unwrap() {
        (b, a)
    } else {
        (a, b)
    }
}

const RUNS: usize = 100;

fn check_gst(amount_text: &str, inclusive: bool) {
    let result = run(
        "gst",
        json!({"amount": amount_text, "gst_inclusive": inclusive,
               "scope_confirmed": true, "year": "2025-26"}),
    );
    let (gst, exclusive, total) = (
        amount(&result, "gst"),
        amount(&result, "exclusive"),
        amount(&result, "inclusive"),
    );
    assert!(eq(&gst.add(&exclusive).unwrap(), &total), "{amount_text}");
    let given = if inclusive { &total } else { &exclusive };
    assert!(eq(given, &d(amount_text)), "{amount_text}");
    let share = if inclusive {
        total.div(&n(11)).unwrap()
    } else {
        exclusive.div(&n(10)).unwrap()
    };
    let gap = gst.sub(&share).unwrap();
    assert!(
        le(&gap, &d("0.005")) && le(&d("-0.005"), &gap),
        "{amount_text}"
    );
}

#[test]
fn gst_and_the_exclusive_amount_add_to_the_inclusive_amount_to_the_cent() {
    check_gst("0.06", true);
    check_gst("0.05", false);
    let mut rng = Rng(0x6571);
    for _ in 0..RUNS {
        let (text, inclusive) = (rng.money(), rng.bool());
        check_gst(&text, inclusive);
    }
}

fn tax(income: i64, year: &str) -> Decimal {
    let result = run(
        "resident-tax",
        json!({"taxable_income": income.to_string(), "year": year, "scope_confirmed": true}),
    );
    amount(&result, "basic_income_tax")
}

fn check_resident_tax(year: &str, low: i64, high: i64) {
    let (low, high) = sorted(low, high);
    // As resident_tax looks a year up: the current table, then the earlier ones.
    let scale = RESIDENT_TAX_SCALES
        .iter()
        .chain(PRIOR_RESIDENT_TAX_SCALES)
        .find(|(y, _)| *y == year)
        .unwrap()
        .1;
    let mut top_rate = n(0);
    for (_, _, rate) in scale {
        if top_rate.lt(&d(rate)).unwrap() {
            top_rate = d(rate);
        }
    }
    let (t_low, t_high) = (tax(low, year), tax(high, year));
    assert!(le(&n(0), &t_low) && le(&t_low, &t_high));
    assert!(
        le(&t_high, &n(high).mul(&top_rate).unwrap()),
        "{year} {high}"
    );
    let step = |x: i64| tax(x + 1, year).sub(&tax(x, year)).unwrap();
    assert!(le(&step(low), &step(high)), "{year} {low} {high}");
    if low <= scale[0].0 {
        assert!(t_low.is_zero(), "{year} {low}");
    }
}

#[test]
fn resident_tax_never_falls_and_its_marginal_rate_never_falls() {
    check_resident_tax("2026-27", 18200, 18201);
    check_resident_tax("2026-27", 45000, 45001);
    let years = supported_periods("resident_tax");
    let mut rng = Rng(0x7A11);
    for _ in 0..RUNS {
        let year = *rng.pick(&years);
        let (low, high) = (rng.dollars(), rng.dollars());
        check_resident_tax(year, low, high);
    }
}

/// `foreign` is scale 4's residency, `None` on the other scales.
fn withheld(
    earnings: &str,
    period: &str,
    scale: i64,
    year: &str,
    foreign: Option<bool>,
) -> Decimal {
    let mut input = json!({"earnings": earnings, "pay_period": period, "scale": scale,
                           "year": year, "scope_confirmed": true});
    if let Some(foreign) = foreign {
        input["foreign_resident"] = json!(foreign);
    }
    amount(&run("payg-withholding", input), "withholding")
}

/// Every year's scales, with scale 4 for a resident and a foreign resident.
fn payg_scales() -> Vec<(&'static str, i64, Option<bool>)> {
    PAYG_WITHHOLDING_COEFFICIENTS
        .iter()
        .flat_map(|(year, scales)| {
            let no_tfn = [false, true].map(|foreign| (*year, 4, Some(foreign)));
            scales
                .iter()
                .map(move |(scale, _)| (*year, *scale, None))
                .chain(no_tfn)
        })
        .collect()
}

#[test]
fn payg_withholding_never_falls_as_earnings_rise() {
    let check = |(year, scale, foreign): (&str, i64, Option<bool>),
                 period: &str,
                 low: String,
                 high: String| {
        let (low, high) = sorted_dec(low, high);
        let (a, b) = (
            withheld(&low, period, scale, year, foreign),
            withheld(&high, period, scale, year, foreign),
        );
        assert!(
            le(&n(0), &a) && le(&a, &b),
            "{year} {scale} {foreign:?} {period} {low} {high}"
        );
    };
    check(
        ("2026-27", 2, None),
        "monthly",
        "3000.32".into(),
        "3000.33".into(),
    );
    check(
        ("2026-27", 4, Some(false)),
        "weekly",
        "2.99".into(),
        "3.00".into(),
    );
    let scales = payg_scales();
    let mut rng = Rng(0x9A76);
    for _ in 0..RUNS {
        let year_scale = *rng.pick(&scales);
        let period = *rng.pick(&["weekly", "fortnightly", "monthly", "quarterly"]);
        let (low, high) = (rng.pay(), rng.pay());
        check(year_scale, period, low, high);
    }
}

#[test]
fn payg_withholding_never_falls_across_any_bracket_boundary() {
    // Schedule 1 is piecewise affine in whole-dollar weekly earnings: within a
    // bracket y = a * x - b with a >= 0 is monotonic, so any drop occurs at a
    // bracket edge, at the zero floor or across a period-conversion step.
    // Sweeping $1 steps across a +-10 dollar window around every bracket edge
    // (spanning more than 2 weekly-dollar transitions on each side even for
    // monthly payments where 13/3 ~= 4.33), plus the floor, each bracket
    // midpoint and the top tail, checks every boundary and global monotonicity
    // without repeating ~425,000 interior calls.
    for (year, scales) in PAYG_WITHHOLDING_COEFFICIENTS {
        for (scale, rows) in *scales {
            let limits: Vec<u64> = rows
                .iter()
                .filter_map(|r| r.0)
                .map(|l| u64::try_from(l).unwrap())
                .collect();
            let last_limit = *limits.iter().max().unwrap();
            for (period, num, den) in [
                ("weekly", 1_u64, 1_u64),
                ("fortnightly", 2, 1),
                ("monthly", 13, 3),
            ] {
                let top = ((last_limit + 50) * num).div_ceil(den);
                let mut points: Vec<u64> = (0..=15).collect();
                let mut prev_edge = 0_u64;
                for &limit in &limits {
                    let edge = (limit * num).div_ceil(den);
                    points.push((prev_edge + edge) / 2);
                    points.extend(edge.saturating_sub(10)..=edge + 10);
                    prev_edge = edge;
                }
                points.extend(top.saturating_sub(5)..=top);
                points.sort_unstable();
                points.dedup();
                let mut previous = n(0);
                for dollars in points {
                    let amount = withheld(&dollars.to_string(), period, *scale, year, None);
                    assert!(le(&previous, &amount), "{year} {scale} {period} {dollars}");
                    previous = amount;
                }
            }
        }
    }
}

/// The grosses `payg-gross-up` gives for `facts`: the one it returns, or
/// those its refusal of a tie lists.
fn grossed_up(facts: &Value) -> Vec<Decimal> {
    match api::evaluate_coded("payg-gross-up", facts) {
        Ok(result) => {
            check_sanity("payg-gross-up", &result);
            vec![amount(&result, "gross_pay")]
        }
        Err(refusal) => {
            assert_eq!(refusal.code, "payg.gross_up_not_unique", "{facts}");
            let (_, listed) = refusal.message.split_once(": ").unwrap();
            let (listed, _) = listed.split_once(". ").unwrap();
            listed
                .split([',', ' '])
                .filter_map(|word| word.strip_prefix('$'))
                .map(d)
                .collect()
        }
    }
}

/// Every gross whose withholding leaves `net` is listed, and no other within
/// $60 of withholding either side of them leaves it.
fn check_grossed_up(
    net: &Decimal,
    grosses: &[Decimal],
    leaves: impl Fn(&Decimal) -> bool,
    case: &str,
) {
    assert!(!grosses.is_empty() && grosses.iter().all(&leaves), "{case}");
    let low = grosses[0].sub(&n(60)).unwrap();
    let mut gross = if low.lt(net).unwrap() {
        net.clone()
    } else {
        low
    };
    let high = grosses[grosses.len() - 1].add(&n(60)).unwrap();
    while le(&gross, &high) {
        let listed = grosses.iter().any(|g| eq(g, &gross));
        assert_eq!(leaves(&gross), listed, "{case}: gross {gross}");
        gross = gross.add(&n(1)).unwrap();
    }
}

#[test]
fn withholding_on_the_grossed_up_pay_leaves_the_net() {
    let scales = payg_scales();
    let mut rng = Rng(0x6055);
    for _ in 0..RUNS {
        let (year, scale, foreign) = *rng.pick(&scales);
        let period = *rng.pick(&["weekly", "fortnightly", "monthly", "quarterly"]);
        let net = d(&rng.pay());
        let case = format!("{year} {scale} {foreign:?} {period} net {net}");
        let leaves = |gross: &Decimal| {
            let withholding = withheld(&gross.fixed(2, false), period, scale, year, foreign);
            eq(&gross.sub(&withholding).unwrap(), &net)
        };
        let mut facts = json!({"net_pay": net.fixed(2, false), "pay_period": period,
                               "scale": scale, "year": year, "scope_confirmed": true});
        if let Some(foreign) = foreign {
            facts["foreign_resident"] = json!(foreign);
        }
        check_grossed_up(&net, &grossed_up(&facts), leaves, &case);
    }
}

#[test]
fn withholding_with_a_study_loan_on_the_grossed_up_pay_leaves_the_net() {
    let mut rng = Rng(0x5718);
    for _ in 0..RUNS {
        let (year, pay_date) = *rng.pick(STUDY_LOAN_WITHHOLDING_FROM);
        let scale = *rng.pick(&[1, 2, 3, 5, 6]);
        let period = *rng.pick(&["weekly", "fortnightly", "monthly", "quarterly"]);
        let net = d(&rng.pay());
        let case = format!("{year} {scale} {period} net {net} with a study loan");
        let leaves = |gross: &Decimal| {
            let input = json!({"earnings": gross.fixed(2, false), "pay_period": period,
                               "scale": scale, "year": year, "scope_confirmed": true,
                               "pay_date": pay_date});
            let withholding = amount(&run("study-loan-withholding", input), "withholding");
            eq(&gross.sub(&withholding).unwrap(), &net)
        };
        let facts = json!({"net_pay": net.fixed(2, false), "pay_period": period,
                           "scale": scale, "year": year, "scope_confirmed": true,
                           "study_loan": true, "pay_date": pay_date});
        check_grossed_up(&net, &grossed_up(&facts), leaves, &case);
    }
}

fn check_study_loan(year: &str, low: i64, high: i64) {
    let (low, high) = sorted(low, high);
    let repayment = |income: i64| {
        let result = run(
            "study-loan-repayment",
            json!({"repayment_income": income.to_string(), "year": year, "scope_confirmed": true}),
        );
        amount(&result, "compulsory_repayment")
    };
    let (a, b) = (repayment(low), repayment(high));
    assert!(le(&n(0), &a) && le(&a, &b), "{year} {low} {high}");
    assert!(le(&b, &n(high).div(&n(10)).unwrap()), "{year} {high}");
}

#[test]
fn study_loan_repayment_never_falls_and_never_exceeds_a_tenth() {
    check_study_loan("2026-27", 69528, 69529);
    check_study_loan("2026-27", 186050, 186051);
    let years = supported_periods("study_loan_repayment");
    let mut rng = Rng(0x5714);
    for _ in 0..RUNS {
        let year = *rng.pick(&years);
        let (low, high) = (rng.dollars(), rng.dollars());
        check_study_loan(year, low, high);
    }
}

fn check_pension(year: &str, low: String, high: String, younger: i64, older: i64, days: i64) {
    let (low, high) = sorted_dec(low, high);
    let (younger, older) = sorted(younger, older);
    let minimum = |balance: &str, age: i64| {
        let result = run(
            "pension-minimum",
            json!({"account_balance": balance, "age": age, "days": days,
                   "year": year, "scope_confirmed": true}),
        );
        amount(&result, "minimum_payment")
    };
    let (a, b, c) = (
        minimum(&low, younger),
        minimum(&high, younger),
        minimum(&high, older),
    );
    assert!(
        le(&a, &b) && le(&b, &c),
        "{year} {low} {high} {younger} {older} {days}"
    );
    assert!(c.rem(&n(10)).unwrap().is_zero(), "{c}");
}

#[test]
fn pension_minimum_never_falls_with_balance_or_age() {
    check_pension(
        "2025-26",
        "100000.00".into(),
        "100000.00".into(),
        64,
        65,
        365,
    );
    let years = supported_periods("pension_minimum");
    let mut rng = Rng(0x9E45);
    for _ in 0..RUNS {
        let year = *rng.pick(&years);
        let (low, high) = (rng.money(), rng.money());
        let (younger, older, days) = (rng.int(0, 150), rng.int(0, 150), rng.int(1, 365));
        check_pension(year, low, high, younger, older, days);
    }
}

fn check_capital_losses(other: &str, discount: &str, current: &str, prior: &str, extra: &str) {
    let gains = |prior: &str| {
        run(
            "capital-gains",
            json!({"other_gains": other, "discount_gains": discount,
                   "current_losses": current, "prior_losses": prior,
                   "scope_confirmed": true, "year": "2025-26"}),
        )
    };
    let more_prior = d(prior).add(&d(extra)).unwrap().to_string();
    let (first, more) = (gains(prior), gains(&more_prior));
    let losses = d(current).add(&d(prior)).unwrap();
    let used = amount(&first, "losses_used");
    let gross = d(other).add(&d(discount)).unwrap();
    assert!(eq(
        &used.add(&amount(&first, "losses_remaining")).unwrap(),
        &losses
    ));
    assert!(le(&used, &gross));
    let (net_first, net_more) = (
        amount(&first, "net_capital_gain"),
        amount(&more, "net_capital_gain"),
    );
    assert!(le(&net_more, &net_first) && le(&net_first, &gross));
}

#[test]
fn capital_losses_are_all_accounted_for_and_more_losses_never_raise_the_gain() {
    check_capital_losses("100.00", "100.00", "150.00", "0.00", "0.01");
    let mut rng = Rng(0xC671);
    for _ in 0..RUNS {
        let v: Vec<String> = (0..5).map(|_| rng.money()).collect();
        check_capital_losses(&v[0], &v[1], &v[2], &v[3], &v[4]);
    }
}

#[test]
fn cap_room_and_excess_reconcile_to_the_cap_available() {
    let years = supported_periods("contribution_caps");
    let mut rng = Rng(0xCA95);
    for _ in 0..RUNS {
        let year = *rng.pick(&years);
        let (balance, concessional, unused, non_concessional) =
            (rng.money(), rng.money(), rng.money(), rng.money());
        let result = run(
            "contribution-caps",
            json!({"total_super_balance": balance, "concessional_contributions": concessional,
                   "unused_concessional_cap": unused,
                   "non_concessional_contributions": non_concessional,
                   "under_75_in_year": rng.bool(), "year": year, "scope_confirmed": true}),
        );
        for (kind, contributed) in [
            ("concessional", &concessional),
            ("non_concessional", &non_concessional),
        ] {
            let remaining = amount(&result, &format!("{kind}_remaining"));
            let excess = amount(&result, &format!("excess_{kind}"));
            let available = amount(&result, &format!("{kind}_available"));
            assert!(eq(
                &remaining.sub(&excess).unwrap(),
                &available.sub(&d(contributed)).unwrap()
            ));
            assert!(remaining.is_zero() || excess.is_zero(), "{result}");
        }
    }
}

#[test]
fn carry_forward_applies_only_the_unused_cap_the_excess_needs() {
    // s 291-20(3)-(4): 2025-26 cap $30,000 and $15,000 unused.
    for (balance, concessional, applied, excess) in [
        ("450000", "20000", "0.00", "0.00"),
        ("450000", "30000", "0.00", "0.00"),
        ("450000", "40000", "10000.00", "0.00"),
        ("450000", "50000", "15000.00", "5000.00"),
        ("499999.99", "40000", "10000.00", "0.00"),
        ("500000", "40000", "0.00", "10000.00"),
    ] {
        let result = run(
            "contribution-caps",
            json!({"total_super_balance": balance, "concessional_contributions": concessional,
                   "unused_concessional_cap": "15000", "non_concessional_contributions": "0",
                   "under_75_in_year": true, "year": "2025-26", "scope_confirmed": true}),
        );
        assert_eq!(
            result["amounts"]["carry_forward_applied"], applied,
            "{result}"
        );
        assert_eq!(result["amounts"]["excess_concessional"], excess, "{result}");
    }
}

// Whole-range sweeps from the Python tests. The frozen corpus keeps only their
// first 60 calls, so each sweep runs here in full.

#[test]
fn division_293_tax_never_exceeds_15_percent_of_contributions() {
    for income in (200_000..=300_000).step_by(2500) {
        for contributions in ["0", "1000", "25000", "60000"] {
            let result = run(
                "division-293",
                json!({"division_293_income": income.to_string(),
                       "low_tax_contributions": contributions,
                       "year": "2025-26", "scope_confirmed": true}),
            );
            let tax = amount(&result, "division_293_tax");
            let limit = d(contributions).mul(&d("0.15")).unwrap();
            assert!(
                le(&n(0), &tax) && le(&tax, &limit),
                "{income} {contributions}"
            );
        }
    }
}

#[test]
fn low_income_tax_offset_never_rises_with_income() {
    let mut previous = n(700);
    for income in (37_000..=67_000).step_by(7) {
        let result = run(
            "low-income-tax-offset",
            json!({"taxable_income": income.to_string(), "year": "2025-26",
                   "scope_confirmed": true}),
        );
        let offset = amount(&result, "low_income_tax_offset");
        assert!(le(&n(0), &offset) && le(&offset, &previous), "{income}");
        previous = offset;
    }
}

#[test]
fn medicare_levy_never_falls_as_income_rises() {
    for (year, lower, upper) in [
        ("2024-25", 27222, 34027),
        ("2025-26", 28011, 35013),
        ("2026-27", 28011, 35013),
    ] {
        let mut previous = n(0);
        for income in lower - 2..upper + 3 {
            let result = run(
                "medicare-levy",
                json!({"taxable_income": income.to_string(),
                       "section_9a_adjustment_applies": false,
                       "year": year, "scope_confirmed": true}),
            );
            let levy = amount(&result, "medicare_levy");
            let limit = n(income).mul(&d("0.02")).unwrap();
            assert!(le(&previous, &levy) && le(&levy, &limit), "{year} {income}");
            previous = levy;
        }
    }
}

/// Medicare Levy Act s 9(1): whatever the income and family facts, another
/// exemption day never raises the levy, and a full day never leaves more than
/// a half one.
#[test]
fn medicare_levy_never_rises_with_exemption_days() {
    let mut rng = Rng(0x9E1D);
    for _ in 0..400 {
        let year = *rng.pick(&["2024-25", "2025-26", "2026-27"]);
        let mut facts = json!({"taxable_income": rng.int(0, 150_000).to_string(),
                               "section_9a_adjustment_applies": false,
                               "sapto_entitled": rng.bool(),
                               "year": year, "scope_confirmed": true});
        if rng.bool() {
            facts["spouse_taxable_income"] = json!(rng.int(0, 90_000).to_string());
            facts["spouse_sapto_entitled"] = json!(rng.bool());
            facts["dependent_children"] = json!(rng.int(0, 4));
        }
        let levy = |full: i64, half: i64| {
            let mut input = facts.clone();
            input["medicare_levy_exemption_full_days"] = json!(full);
            input["medicare_levy_exemption_half_days"] = json!(half);
            amount(&run("medicare-levy", input), "medicare_levy")
        };
        let full = rng.int(0, 364);
        let half = rng.int(0, 364 - full);
        let (now, more_full, more_half) =
            (levy(full, half), levy(full + 1, half), levy(full, half + 1));
        assert!(
            le(&more_half, &now) && le(&more_full, &more_half),
            "{facts} {full} {half}"
        );
    }
}

/// Medicare levy surcharge: with income for surcharge purposes, and so the
/// tier, held, the surcharge never falls as taxable income, reportable fringe
/// benefits or the days without cover rise.
#[test]
fn medicare_levy_surcharge_never_falls_as_its_base_or_days_rise() {
    let mut rng = Rng(0x3B5C);
    for _ in 0..400 {
        let year = *rng.pick(&["2024-25", "2025-26", "2026-27"]);
        let income = rng.int(0, 400_000);
        let mut facts = json!({"income_for_surcharge_purposes": income.to_string(),
                               "year": year, "scope_confirmed": true});
        if rng.bool() {
            facts["spouse_income_for_surcharge_purposes"] = json!(rng.int(0, 300_000).to_string());
            facts["dependent_children"] = json!(rng.int(0, 5));
        }
        let surcharge = |taxable: i64, fringe: i64, days: i64| {
            let mut input = facts.clone();
            input["taxable_income"] = json!(taxable.to_string());
            input["reportable_fringe_benefits"] = json!(fringe.to_string());
            input["days_without_cover"] = json!(days);
            amount(
                &run("medicare-levy-surcharge", input),
                "medicare_levy_surcharge",
            )
        };
        let (taxable, fringe, days) = (rng.int(0, income), rng.int(0, 50_000), rng.int(0, 364));
        let now = surcharge(taxable, fringe, days);
        for later in [
            surcharge(taxable + 1, fringe, days),
            surcharge(taxable, fringe + 1, days),
            surcharge(taxable, fringe, days + 1),
        ] {
            assert!(le(&now, &later), "{facts} {taxable} {fringe} {days}");
        }
    }
}

#[test]
fn study_loan_components_agree_with_the_combined_coefficients_to_a_dollar() {
    // The ATO says the two methods can differ slightly through rounding and accepts
    // either. Every whole-dollar weekly amount to $4,000 stays within $1.
    for (year, scale, _, rows) in common::COMBINED {
        let (_, first_pay_date) = STUDY_LOAN_WITHHOLDING_FROM
            .iter()
            .find(|(y, _)| *y == year)
            .unwrap();
        let mut saw_zero = false;
        for dollars in 0..=4000 {
            let x = n(dollars).add(&d("0.99")).unwrap();
            let (_, a, b) = rows
                .iter()
                .find(|(top, _, _)| top.is_none_or(|top| x.lt(&n(top)).unwrap()))
                .unwrap();
            let formula = d(a).mul(&x).unwrap().sub(&d(b)).unwrap();
            let rounded = formula
                .quantize(0, australian_tax_calculators::decimal::Rounding::HalfUp)
                .unwrap();
            let expected = if rounded.lt(&n(0)).unwrap() {
                n(0)
            } else {
                rounded
            };
            let result = run(
                "study-loan-withholding",
                json!({"earnings": dollars.to_string(), "pay_period": "weekly",
                       "scale": scale, "year": year, "scope_confirmed": true,
                       "pay_date": first_pay_date}),
            );
            let gap = amount(&result, "withholding").sub(&expected).unwrap();
            assert!(
                le(&n(-1), &gap) && le(&gap, &n(1)),
                "{year} {scale} {dollars}"
            );
            saw_zero |= gap.is_zero();
        }
        assert!(saw_zero, "{year} {scale}");
    }
}

#[test]
fn study_loan_withholding_never_falls_as_weekly_earnings_rise() {
    // Every whole-dollar weekly amount to $4,000 passes every Schedule 1 and
    // Schedule 8 bracket edge of each year's tables.
    for (year, first_pay_date) in STUDY_LOAN_WITHHOLDING_FROM {
        for scale in [1, 2, 3, 5, 6] {
            let mut previous = n(0);
            for dollars in 0..=4000 {
                let result = run(
                    "study-loan-withholding",
                    json!({"earnings": dollars.to_string(), "pay_period": "weekly",
                           "scale": scale, "year": year, "scope_confirmed": true,
                           "pay_date": first_pay_date}),
                );
                let withheld = amount(&result, "withholding");
                assert!(le(&previous, &withheld), "{year} {scale} {dollars}");
                previous = withheld;
            }
        }
    }
}

#[test]
fn quarterly_study_loan_withholding_is_13_weekly_amounts() {
    for (year, first_pay_date) in STUDY_LOAN_WITHHOLDING_FROM {
        for scale in [1, 2, 3, 5, 6] {
            for dollars in (0..=4000).step_by(7) {
                let pay = |earnings: i64, period| {
                    let input = json!({"earnings": earnings.to_string(), "pay_period": period,
                                       "scale": scale, "year": year, "scope_confirmed": true,
                                       "pay_date": first_pay_date});
                    amount(&run("study-loan-withholding", input), "withholding")
                };
                let weekly = pay(dollars, "weekly").mul(&n(13)).unwrap();
                let gap = pay(dollars * 13, "quarterly").sub(&weekly).unwrap();
                assert!(gap.is_zero(), "{year} {scale} {dollars}");
            }
        }
    }
}

/// Every car result reconciles to the cent: the applied and excess
/// contribution make up the contribution, the applied part and the value
/// before exemption make up the gross value, that value is also the reportable
/// taxable value, and an exempt car is nil.
fn check_car_reconciles(result: &Value, contribution: &str, exempt: bool) {
    let gross = amount(result, "gross_taxable_value");
    let applied = amount(result, "employee_contribution_applied");
    let before = amount(result, "taxable_value_before_exemption");
    let total = applied
        .add(&amount(result, "excess_employee_contribution"))
        .unwrap();
    assert!(eq(&total, &d(contribution)), "{result}");
    // Under s 10(5) the operating cost value gives way to a lower statutory value.
    let own = match result["amounts"].get("operating_cost_taxable_value") {
        Some(_) => {
            let own = amount(result, "operating_cost_taxable_value");
            let statutory = amount(result, "statutory_formula_taxable_value");
            let lower = if le(&own, &statutory) {
                &own
            } else {
                &statutory
            };
            assert!(eq(&before, lower), "{result}");
            own
        }
        None => before.clone(),
    };
    assert!(eq(&applied.add(&own).unwrap(), &gross), "{result}");
    assert!(le(&n(0), &before), "{result}");
    // The reportable taxable value ignores the exemption.
    assert!(
        eq(&amount(result, "reportable_taxable_value"), &before),
        "{result}"
    );
    let expected = if exempt { n(0) } else { before };
    assert!(eq(&amount(result, "taxable_value"), &expected), "{result}");
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "property test exercising statutory calculation invariants"
)]
fn car_worksheets_reconcile_and_stay_within_their_bases() {
    let mut rng = Rng(0xCA45);
    for _ in 0..RUNS {
        let year = rng.int(2026, 2027);
        let (contribution, exempt) = (rng.pay(), rng.bool());
        let (cost, accessories) = (rng.pay(), rng.pay());
        let (days, reduce) = (rng.int(0, 365), rng.bool());
        let result = run(
            "fbt-car-statutory",
            json!({"cost_price": cost, "later_accessories": accessories,
                   "one_third_reduction": reduce, "days_available": days,
                   "employee_contribution": contribution, "electric_car_exempt": exempt,
                   "year_ended": year, "scope_confirmed": true}),
        );
        check_car_reconciles(&result, &contribution, exempt);
        // The base never exceeds cost plus accessories, nor the gross value 20% of
        // it, allowing a cent for the unrounded base behind the displayed one.
        let base = amount(&result, "base_value");
        assert!(
            le(&base, &d(&cost).add(&d(&accessories)).unwrap()),
            "{result}"
        );
        let ceiling = base.mul(&d("0.20")).unwrap().add(&d("0.01")).unwrap();
        assert!(
            le(&amount(&result, "gross_taxable_value"), &ceiling),
            "{result}"
        );

        let owned = rng.bool();
        let (running, value) = (rng.pay(), rng.pay());
        let lease = if owned { "0.00".to_string() } else { rng.pay() };
        let value = if owned { value } else { "0.00".to_string() };
        let business = format!("0.{:04}", rng.int(0, 9999));
        let result = run(
            "fbt-car-operating-cost",
            json!({"running_costs": running, "lease_charges": lease, "depreciated_value": value,
                   "effective_life_years": "8",
                   "days_held": rng.int(0, 365), "business_use": business,
                   "employee_contribution": contribution,
                   "statutory_formula_taxable_value": rng.pay(), "electric_car_exempt": exempt,
                   "year_ended": year, "scope_confirmed": true}),
        );
        check_car_reconciles(&result, &contribution, exempt);
        // The displayed parts add to the operating costs within a cent, since the
        // deemed amounts are rounded only for display.
        let parts = ["deemed_depreciation", "deemed_interest"]
            .iter()
            .fold(d(&running).add(&d(&lease)).unwrap(), |sum, key| {
                sum.add(&amount(&result, key)).unwrap()
            });
        let gap = parts.sub(&amount(&result, "operating_costs")).unwrap();
        assert!(le(&d("-0.01"), &gap) && le(&gap, &d("0.01")), "{result}");
        let costs = amount(&result, "operating_costs").add(&d("0.005")).unwrap();
        assert!(
            le(&amount(&result, "gross_taxable_value"), &costs),
            "{result}"
        );
    }
}

/// A car parking result: the applied and excess payment make up the payment,
/// the applied part never exceeds the gross value, and the taxable value is
/// the gross value less the applied part; when no benefit arises, a nil
/// taxable value alone.
fn check_parking_reconciles(result: &Value, contribution: &str, arises: bool) {
    if !arises {
        assert_eq!(result["amounts"], json!({"taxable_value": "0.00"}));
        return;
    }
    let gross = amount(result, "gross_taxable_value");
    let applied = amount(result, "employee_contribution_applied");
    let excess = amount(result, "excess_employee_contribution");
    assert!(
        eq(&applied.add(&excess).unwrap(), &d(contribution)),
        "{result}"
    );
    assert!(le(&applied, &gross), "{result}");
    let net = gross.sub(&applied).unwrap();
    assert!(eq(&amount(result, "taxable_value"), &net), "{result}");
}

/// The loan, meal entertainment and car parking taxable values are never
/// negative and never exceed the value they start from, and neither the
/// interest accrued, the otherwise deductible rule nor a recipient's payment
/// takes one below nil.
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "property test exercising statutory calculation invariants"
)]
fn fbt_benefit_values_reconcile_and_never_fall_below_nil() {
    let mut rng = Rng(0xFB7_2026);
    for _ in 0..RUNS {
        let year = rng.int(2026, 2027);
        let (deduction, accrued) = sorted_dec(rng.pay(), rng.pay());
        let result = run(
            "fbt-loan",
            json!({"daily_balance_total": rng.money(), "interest_accrued": accrued,
                   "income_use": format!("0.{:04}", rng.int(0, 9999)),
                   "accrued_interest_deduction": deduction,
                   "year_ended": year, "scope_confirmed": true}),
        );
        let notional = amount(&result, "notional_interest");
        let applied = amount(&result, "interest_accrued_applied");
        let gross = amount(&result, "gross_taxable_value");
        let reduction = amount(&result, "reduction_applied");
        let taxable = amount(&result, "taxable_value");
        assert!(le(&applied, &d(&accrued)), "{result}");
        assert!(eq(&notional.sub(&applied).unwrap(), &gross), "{result}");
        assert!(
            le(&reduction, &amount(&result, "notional_deduction")),
            "{result}"
        );
        assert!(eq(&gross.sub(&reduction).unwrap(), &taxable), "{result}");
        assert!(le(&n(0), &taxable) && le(&taxable, &gross), "{result}");

        let fee = rng.cents(3000);
        let arises = d(&fee)
            .gt(&d(if year == 2026 { "11.03" } else { "11.48" }))
            .unwrap();
        let mut contribution = rng.pay();
        let benefits = rng.int(0, 2000);
        let mut facts = json!({"first_business_day_fee": fee, "benefits": benefits,
                               "employee_contribution": contribution,
                               "year_ended": year, "scope_confirmed": true});
        let per_benefit = if rng.bool() {
            let day_fee = rng.cents(5000);
            facts["method"] = json!("commercial_parking_station");
            facts["lowest_fee"] = json!(day_fee);
            d(&day_fee)
        } else {
            let first = format!("{:.2}", rng.int(1, 5000) as f64 / 100.0);
            let last = format!("{:.2}", rng.int(1, 5000) as f64 / 100.0);
            facts["method"] = json!("average_cost");
            facts["first_day_fee"] = json!(first);
            facts["last_day_fee"] = json!(last);
            d(&first).add(&d(&last)).unwrap().div(&n(2)).unwrap()
        };
        let gross = per_benefit.mul(&n(benefits)).unwrap();
        if arises && benefits > 1 && d(&contribution).gt(&per_benefit).unwrap() {
            let err = api::evaluate_coded("fbt-car-parking", &facts).unwrap_err();
            assert_eq!(err.code, "fbt_car_parking.contribution_allocation_needed");
            contribution = sorted_dec(contribution, gross.to_string()).0;
            facts["employee_contribution"] = json!({"capped_total": contribution});
        }
        let parking = run("fbt-car-parking", facts);
        if arises {
            let contribution = d(&contribution);
            let applied = if le(&contribution, &gross) {
                &contribution
            } else {
                &gross
            };
            let excess = contribution.sub(applied).unwrap();
            let taxable = gross.sub(applied).unwrap();
            for (key, exact) in [
                ("gross_taxable_value", &gross),
                ("employee_contribution_applied", applied),
                ("excess_employee_contribution", &excess),
                ("taxable_value", &taxable),
            ] {
                let cents = exact.quantize(-2, Rounding::HalfUp).unwrap();
                assert!(eq(&amount(&parking, key), &cents), "{key}: {parking}");
            }
        } else {
            assert_eq!(parking["amounts"], json!({"taxable_value": "0.00"}));
        }
        let value = rng.pay();
        let result = run(
            "fbt-car-parking",
            json!({"method": "12_week_register", "first_business_day_fee": fee,
                   "register_value": value, "availability_days": rng.int(1, 365),
                   "register_first_year": year - rng.int(0, 4),
                   "year_ended": year, "scope_confirmed": true}),
        );
        let taxable = amount(&result, "taxable_value");
        // 52 / 12 of the register's value at most, allowing a cent for rounding.
        let ceiling = d(&value).mul(&n(52)).unwrap().div(&n(12)).unwrap();
        let ceiling = ceiling.add(&d("0.01")).unwrap();
        assert!(le(&n(0), &taxable) && le(&taxable, &ceiling), "{result}");

        let expenditure = rng.money();
        let result = run(
            "fbt-meal-entertainment",
            json!({"method": "50_50_split", "meal_entertainment_expenditure": expenditure,
                   "year_ended": year, "scope_confirmed": true}),
        );
        let taxable = amount(&result, "taxable_value");
        assert!(
            le(&n(0), &taxable) && le(&taxable, &d(&expenditure)),
            "{result}"
        );
        let (benefits, total) = sorted_dec(rng.pay(), rng.pay());
        let total = if d(&total).is_zero() {
            "0.01".to_string()
        } else {
            total
        };
        // Earlier years' expenses as the first valid year's, so the register
        // stays valid (s 37CD(3)).
        let first = year - rng.int(0, 4);
        let earlier = vec![expenditure.clone(); (year - first) as usize];
        let result = run(
            "fbt-meal-entertainment",
            json!({"method": "12_week_register", "meal_entertainment_expenditure": expenditure,
                   "register_fringe_benefits_value": benefits,
                   "register_meal_entertainment_value": total,
                   "register_first_year": first, "register_years_expenditure": earlier,
                   "year_ended": year, "scope_confirmed": true}),
        );
        let taxable = amount(&result, "taxable_value");
        assert!(
            le(&n(0), &taxable) && le(&taxable, &d(&expenditure)),
            "{result}"
        );
    }
}

/// The spaces method's total statutory benefit is each group's daily rate
/// times its days times 228 times its spaces, over 366, to the cent (s
/// 39FA(4)); s 39FB never raises it; and the payments reconcile as for the
/// other car parking methods.
#[test]
fn the_spaces_method_reconciles_with_its_formula() {
    let mut rng = Rng(0x39FA_2026);
    for _ in 0..RUNS {
        let year = rng.int(2026, 2027);
        let mut groups = Vec::new();
        let mut sum = n(0);
        for _ in 0..rng.int(1, 4) {
            let (rate, days, spaces) = (
                format!("{:.2}", rng.int(1, 5000) as f64 / 100.0),
                rng.int(1, 365),
                rng.int(1, 500),
            );
            let term = d(&rate).mul(&n(days * 228 * spaces)).unwrap();
            sum = sum.add(&term).unwrap();
            groups.push(
                json!({"first_business_day_fee": "20.00", "daily_rate_amount": rate,
                               "availability_days": days, "spaces": spaces}),
            );
        }
        let contribution = rng.pay();
        let result = run(
            "fbt-car-parking",
            json!({"method": "spaces", "space_groups": groups,
                   "employees_at_start": rng.int(1, 600), "employees_at_end": rng.int(1, 600),
                   "eligible_spaces_at_start": rng.int(1, 600),
                   "eligible_spaces_at_end": rng.int(1, 600),
                   "employee_contribution": contribution,
                   "year_ended": year, "scope_confirmed": true}),
        );
        let total = with_precision(40, || sum.div(&n(366)).unwrap())
            .quantize(-2, Rounding::HalfUp)
            .unwrap();
        assert!(
            eq(&amount(&result, "total_statutory_benefit"), &total),
            "{result}"
        );
        assert!(
            le(&amount(&result, "gross_taxable_value"), &total),
            "{result}"
        );
        check_parking_reconciles(&result, &contribution, true);
    }
}

/// The amount `key` of `result`, nil where the result has none.
fn amount_or_nil(result: &Value, key: &str) -> Decimal {
    result["amounts"]
        .get(key)
        .map_or_else(|| n(0), |_| amount(result, key))
}

/// An expense payment or property result: the contribution splits into its
/// applied part and excess, the value after it is the gross value less the
/// applied part, and the taxable value is that less each reduction, never
/// above it.
fn check_benefit_reconciles(result: &Value, contribution_key: &str, contribution: &Decimal) {
    let gross = amount(result, "gross_taxable_value");
    let applied = amount(result, &format!("{contribution_key}_applied"));
    let excess = amount(result, &format!("excess_{contribution_key}"));
    assert!(eq(&applied.add(&excess).unwrap(), contribution), "{result}");
    let value = amount(result, "value_after_contribution");
    assert!(eq(&gross.sub(&applied).unwrap(), &value), "{result}");
    let [odr, in_house] =
        ["reduction_applied", "in_house_reduction_applied"].map(|key| amount_or_nil(result, key));
    let taxable = amount(result, "taxable_value");
    let net = value.sub(&odr).unwrap().sub(&in_house).unwrap();
    assert!(eq(&taxable, &net) && le(&taxable, &value), "{result}");
}

/// The in-house and external property rules, in the property worksheet's order.
const PROPERTY_RULES: [&str; 9] = [
    "in_house_salary_packaging",
    "in_house_trade_price",
    "in_house_public_price",
    "in_house_produced_other",
    "in_house_acquired",
    "in_house_other",
    "external_cost_price",
    "external_expenditure",
    "external_notional_value",
];

/// `facts` with random inputs for the property rule `method`, and the s 62
/// reduction left where the rule takes one.
fn add_rule_facts(rng: &mut Rng, method: &str, facts: &mut Value) {
    let names: &[&str] = match method {
        "in_house_trade_price" | "in_house_public_price" => &["lowest_price"],
        "in_house_acquired" => &["arms_length_price", "notional_value"],
        "external_cost_price" => &["cost_price"],
        "external_expenditure" => &["employer_expenditure"],
        _ => &["notional_value"],
    };
    for name in names {
        let value = rng.pay();
        facts[*name] = json!(if d(&value).is_zero() {
            "0.01".to_string()
        } else {
            value
        });
    }
    if method.starts_with("in_house_") && method != "in_house_salary_packaging" {
        facts["in_house_reduction_available"] = json!(rng.cents(100_000));
    }
}

/// The property and expense payment taxable values reconcile with their
/// contributions and reductions, and neither a contribution, the otherwise
/// deductible rule nor the in-house reduction takes one below nil.
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "property test exercising statutory calculation invariants"
)]
fn fbt_property_and_expense_payment_values_reconcile() {
    let mut rng = Rng(0xFB7_2A26);
    for _ in 0..RUNS {
        let year = rng.int(2026, 2027);
        let share = format!("0.{:04}", rng.int(0, 9999));
        let method = *rng.pick(&PROPERTY_RULES);
        let (deduction, contribution) = sorted_dec(rng.pay(), rng.pay());
        let mut facts = json!({"method": method, "employee_contribution": contribution,
                               "income_use": share, "contribution_deduction": deduction,
                               "year_ended": year, "scope_confirmed": true});
        add_rule_facts(&mut rng, method, &mut facts);
        let result = run("fbt-property", facts.clone());
        check_benefit_reconciles(&result, "employee_contribution", &d(&contribution));
        if let Some(available) = facts["in_house_reduction_available"].as_str() {
            let applied = amount(&result, "in_house_reduction_applied");
            assert!(le(&applied, &d(available)), "{result}");
        }

        let (paid, expenditure) = sorted_dec(rng.pay(), rng.pay());
        let contribution = rng.pay();
        let method = if rng.bool() {
            "external"
        } else {
            PROPERTY_RULES[rng.int(0, 5) as usize]
        };
        let mut facts = json!({"method": method, "recipients_expenditure": expenditure,
                               "amount_paid": paid, "employee_contribution": contribution,
                               "year_ended": year, "scope_confirmed": true});
        // s 136(1): the recipient's portion, the expenditure less the payment
        // net of the contribution.
        let portion = d(&expenditure)
            .sub(&d(&paid))
            .unwrap()
            .add(&d(&contribution))
            .unwrap();
        if method == "external" {
            facts["income_use"] = json!(share);
            let deduction = if rng.bool() {
                portion.to_string()
            } else {
                "0.00".into()
            };
            facts["recipients_portion_deduction"] = json!(deduction);
            let result = run("fbt-expense-payment", facts);
            check_benefit_reconciles(&result, "employee_contribution", &d(&contribution));
        } else {
            add_rule_facts(&mut rng, method, &mut facts);
            let result = run("fbt-expense-payment", facts);
            assert!(
                eq(&amount(&result, "recipients_portion"), &portion),
                "{result}"
            );
            check_benefit_reconciles(&result, "recipients_portion", &portion);
        }
    }
}

/// A residual or board result: the contribution applied and its excess make up
/// the contribution, and the taxable value is the value after it less the
/// otherwise deductible reduction and any in-house reduction, from nil to the
/// gross value.
fn check_deductible_reconciles(result: &Value, contribution: &str) {
    let gross = amount(result, "gross_taxable_value");
    let applied = amount(result, "employee_contribution_applied");
    let excess = amount(result, "excess_employee_contribution");
    assert!(
        eq(&applied.add(&excess).unwrap(), &d(contribution)),
        "{result}"
    );
    let value = amount(result, "value_after_contribution");
    assert!(eq(&gross.sub(&applied).unwrap(), &value), "{result}");
    let reduction = amount(result, "reduction_applied");
    assert!(
        le(&reduction, &amount(result, "notional_deduction")),
        "{result}"
    );
    let in_house = match result["amounts"].get("in_house_reduction_applied") {
        Some(_) => amount(result, "in_house_reduction_applied"),
        None => n(0),
    };
    let taxable = amount(result, "taxable_value");
    let left = value.sub(&reduction).unwrap().sub(&in_house).unwrap();
    assert!(eq(&left, &taxable), "{result}");
    assert!(le(&n(0), &taxable) && le(&taxable, &gross), "{result}");
}

/// The residual, housing, living-away-from-home allowance, board and
/// tax-exempt body entertainment taxable values are never negative and never
/// exceed the value they start from, whatever the contribution or reduction.
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "property test exercising statutory calculation invariants"
)]
fn second_fbt_benefit_values_reconcile_and_never_fall_below_nil() {
    let mut rng = Rng(0xFB7_2B26);
    let methods = [
        ("in_house_salary_packaging", "notional_value", false),
        ("in_house_public_price", "lowest_price", true),
        ("in_house_other", "notional_value", true),
        ("external_cost_price", "cost_price", false),
        ("external_expenditure", "employer_expenditure", false),
        ("external_notional_value", "notional_value", false),
    ];
    for _ in 0..RUNS {
        let year = rng.int(2026, 2027);
        let (deduction, contribution) = sorted_dec(rng.pay(), rng.pay());
        let income_use = format!("0.{:04}", rng.int(0, 9999));
        let (method, input, reduces) = *rng.pick(&methods);
        let mut facts = json!({"method": method,
                               "employee_contribution": contribution, "income_use": income_use,
                               "contribution_deduction": deduction,
                               "year_ended": year, "scope_confirmed": true});
        facts[input] = json!(rng.pay());
        if reduces {
            facts["in_house_reduction_available"] = json!(rng.cents(100_000));
        }
        check_deductible_reconciles(&run("fbt-residual", facts), &contribution);
        let result = run(
            "fbt-board",
            json!({"adult_meals": rng.int(0, 2000), "child_meals": rng.int(0, 2000),
                   "employee_contribution": contribution, "income_use": income_use,
                   "contribution_deduction": deduction,
                   "year_ended": year, "scope_confirmed": true}),
        );
        check_deductible_reconciles(&result, &contribution);

        let rent = rng.pay();
        let state = *rng.pick(&["NSW", "VIC", "QLD", "SA", "WA", "TAS", "NT", "ACT"]);
        let result = run(
            "fbt-housing",
            json!({"method": "indexed", "prior_statutory_annual_value": rng.pay(),
                   "state": state, "base_year_ended": year - rng.int(1, 9),
                   "tenancy_days": rng.int(0, 365), "employee_contribution": rent,
                   "year_ended": year, "scope_confirmed": true}),
        );
        // Housing rent reduces the value as a car parking payment does.
        check_parking_reconciles(&result, &rent, true);
        let value = rng.pay();
        let result = run(
            "fbt-housing",
            json!({"method": "base_year", "market_value": value,
                   "tenancy_days": rng.int(1, 365), "employee_contribution": rent,
                   "year_ended": year, "scope_confirmed": true}),
        );
        check_parking_reconciles(&result, &rent, true);
        // The year's value is the market value, within a cent of annualising.
        let gap = amount(&result, "gross_taxable_value")
            .sub(&d(&value))
            .unwrap();
        assert!(le(&d("-0.01"), &gap) && le(&gap, &d("0.01")), "{result}");

        // Components as whole percentages of the allowance, in cents, together
        // at most all of it.
        let allowance = rng.int(0, 10_000_000);
        let (low, high) = sorted(rng.int(0, 100), rng.int(0, 100));
        let money = |cents: i64| format!("{}.{:02}", cents / 100, cents % 100);
        let (accommodation, food) = (allowance * low / 100, allowance * (high - low) / 100);
        let (allowance, accommodation, food) =
            (money(allowance), money(accommodation), money(food));
        let result = run(
            "fbt-lafha",
            json!({"method": *rng.pick(&["maintains_home", "fly_in_fly_out"]),
                   "allowance": allowance, "accommodation_component": accommodation,
                   "accommodation_expenses": rng.pay(), "food_component": food,
                   "food_expenses": rng.pay(), "normal_food_amount": rng.pay(),
                   "adult_days": rng.int(0, 3000), "child_days": rng.int(0, 3000),
                   "year_ended": year, "scope_confirmed": true}),
        );
        let taxable = amount(&result, "taxable_value");
        assert!(
            le(&n(0), &taxable) && le(&taxable, &d(&allowance)),
            "{result}"
        );

        let total = rng.int(1, 1000);
        let expenditure = rng.money();
        let result = run(
            "fbt-tax-exempt-body-entertainment",
            json!({"method": "per_head", "entertainment_expenditure": expenditure,
                   "employee_heads": rng.int(0, total), "total_heads": total,
                   "year_ended": year, "scope_confirmed": true}),
        );
        let taxable = amount(&result, "taxable_value");
        assert!(
            le(&n(0), &taxable) && le(&taxable, &d(&expenditure)),
            "{result}"
        );
    }
}

/// Random entertainment lines under each valuation method: each line's class
/// costs add up to its cost, every cost is either classified or undetermined,
/// no class's deduction and GST credit together exceed its cost, a cost
/// without GST gives no credit, and an elected method's expenditure is the
/// meal entertainment lines' cost.
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "property test exercising statutory calculation invariants"
)]
fn entertainment_classes_add_up_and_never_exceed_their_cost() {
    let mut rng = Rng(0xE27_1997);
    let provided = [
        "food_or_drink",
        "recreation",
        "accommodation_or_travel_for_food_or_drink",
        "accommodation_or_travel_for_recreation",
    ];
    let occasions = [
        None,
        Some("social_function"),
        Some("business_meal"),
        Some("with_other_entertainment"),
        Some("light_refreshments"),
        Some("travel_meal"),
    ];
    let venues = [
        "business_premises_working_day",
        "business_premises_other_day",
        "elsewhere",
    ];
    let methods = ["actual", "50_50_split", "12_week_register"];
    let sum = |a: &Decimal, b: &Decimal| a.add(b).unwrap();
    for _ in 0..RUNS {
        let method = *rng.pick(&methods);
        let mut lines = Vec::new();
        for _ in 0..rng.int(1, 4) {
            let what = *rng.pick(&provided);
            let mut heads = [0, 0, 0].map(|_| rng.int(0, 5));
            if heads == [0, 0, 0] {
                heads[rng.int(0, 2) as usize] = rng.int(1, 5);
            }
            let mut line = json!({
                "cost": rng.cents(100_000_000),
                "gst_status": if rng.bool() { "includes_gst" } else { "no_gst" },
                "provided": what, "venue": rng.pick(&venues),
                "paid_by": if rng.bool() { "employer" } else { "reimbursed" },
                "attendees": {"employees": heads[0], "associates": heads[1], "others": heads[2]},
                "infrequent_and_irregular": rng.bool(),
            });
            if let (true, Some(occasion)) = (what.ends_with("food_or_drink"), rng.pick(&occasions))
            {
                line["occasion"] = json!(occasion);
            }
            lines.push(line);
        }
        let mut input = json!({"lines": lines, "income_tax_exempt": false, "method": method,
            "year_ended": rng.int(2026, 2027), "scope_confirmed": true});
        if method == "12_week_register" {
            input["income_tax_register_percentage"] = json!(rng.int(0, 100).to_string());
        }
        let result = run("fbt-entertainment-classifier", input);
        let mut costs = n(0);
        let mut meal = n(0);
        let (mut deductible, mut credit) = (n(0), n(0));
        for (given, out) in lines.iter().zip(result["lines"].as_array().unwrap()) {
            let cost = d(given["cost"].as_str().unwrap());
            costs = sum(&costs, &cost);
            if out["entertainment"] == "meal_entertainment" {
                meal = sum(&meal, &cost);
            }
            let Some(classes) = out["classes"].as_array() else {
                continue;
            };
            let mut parts = n(0);
            for class in classes {
                let part = d(class["cost"].as_str().unwrap());
                parts = sum(&parts, &part);
                let (Some(deducted), Some(credited)) =
                    (class["deductible"].as_str(), class["gst_credit"].as_str())
                else {
                    continue;
                };
                let (deducted, credited) = (d(deducted), d(credited));
                assert!(le(&n(0), &deducted) && le(&n(0), &credited), "{result}");
                assert!(le(&sum(&deducted, &credited), &part), "{result}");
                if given["gst_status"] == "no_gst" {
                    assert!(eq(&credited, &n(0)), "{result}");
                }
                deductible = sum(&deductible, &deducted);
                credit = sum(&credit, &credited);
            }
            assert!(eq(&parts, &cost), "{given} {result}");
        }
        let classified = sum(
            &amount(&result, "cost"),
            &amount(&result, "undetermined_cost"),
        );
        assert!(eq(&classified, &costs), "{result}");
        assert!(eq(&amount(&result, "deductible"), &deductible), "{result}");
        assert!(eq(&amount(&result, "gst_credit"), &credit), "{result}");
        if method != "actual" {
            let expenditure = amount(&result, "meal_entertainment_expenditure");
            assert!(eq(&expenditure, &meal), "{result}");
        }
    }
}

/// Random alternating lived and absent runs, income use on some days and
/// choice periods after some lived runs. Inputs the worksheet refuses as out
/// of scope are skipped; the market value basis is retried when it applies.
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "property test exercising statutory calculation invariants"
)]
fn main_residence_shares_reconcile_and_stay_within_the_gain() {
    let mut rng = Rng(20_261_101);
    let mut checked = 0;
    for _ in 0..300 {
        let start = 10_000 + rng.int(0, 3000); // days from 1970: 1997 to 2005
        let mut day = start;
        let (mut lived, mut income, mut chosen) = (vec![], vec![], vec![]);
        let mut was_lived = false;
        for _ in 0..rng.int(1, 6) {
            let len = rng.int(1, 3000);
            let (a, b) = (day, day + len - 1);
            let is_lived = !was_lived && rng.bool();
            if is_lived {
                lived.push(json!({"start": civil(a), "end": civil(b)}));
                if rng.int(0, 3) == 0 {
                    income.push(json!({"start": civil(a), "end": civil(b), "floor_area": "0.25"}));
                }
            } else {
                if was_lived && rng.bool() {
                    chosen.push(json!({"start": civil(a), "end": civil(b)}));
                }
                if rng.bool() {
                    income.push(json!({"start": civil(a), "end": civil(b), "floor_area": "1"}));
                }
            }
            was_lived = is_lived;
            day = b + 1;
        }
        let end = day.max(20_271) - 1; // 2025-07-01 or later
        let gain = rng.money();
        let mut input = json!({
            "capital_gain": gain, "capital_loss": "0.00", "market_value_basis": false,
            "ownership_start": civil(start), "ownership_end": civil(end),
            "lived_periods": lived, "income_use_periods": income, "absence_choice_periods": chosen,
            "new_home_acquired": if rng.bool() { json!(civil(end - rng.int(0, 400))) } else { json!(null) },
            "year": "2025-26", "scope_confirmed": true,
        });
        let mut outcome = api::evaluate("main-residence", &input);
        if matches!(&outcome, Err(m) if m.contains("market value on")) {
            input["market_value_basis"] = json!(true);
            outcome = api::evaluate("main-residence", &input);
        }
        let Ok(r) = outcome else { continue };
        let envelope = json!({"command": "main-residence", "input": input});
        let doc = api::evaluate("derive", &envelope).unwrap();
        assert_eq!(doc["result"].to_string(), r.to_string(), "derive {input}");
        let (taxable, exempt) = (
            amount(&r, "assessable_capital_gain"),
            amount(&r, "exempt_capital_gain"),
        );
        assert!(eq(&taxable.add(&exempt).unwrap(), &d(&gain)), "{input}");
        assert!(le(&n(0), &taxable) && le(&taxable, &d(&gain)), "{input}");
        let days = d(r["rates"]["ownership_period_days"].as_str().unwrap());
        let weighted = d(r["rates"]["non_main_residence_days"].as_str().unwrap());
        assert!(le(&n(0), &weighted) && le(&weighted, &days), "{input}");
        checked += 1;
    }
    assert!(checked > 150, "only {checked} accepted inputs");
}

/// Loans whose whole period falls in 2024-25 to 2026-27, ended by the contract
/// or by repayment: each year's remaining expenditure is the last year's less
/// its maximum deduction (s 25-25(4) step 1), the maximums add up to the
/// expenditure, and no deduction exceeds its maximum.
#[test]
fn borrowing_expense_maximums_carry_forward_and_add_up() {
    let mut rng = Rng(20_261_104);
    let years = ["2024-25", "2025-26", "2026-27"];
    let year_of = |day: i64| (day >= 20_270) as usize + (day >= 20_635) as usize;
    for _ in 0..300 {
        let start = rng.int(19_905, 20_999); // 2024-07-01 to 2027-06-30
        let end = rng.int(start, 20_999);
        let expenditure = format!("{}.{:02}", rng.int(500, 100_000_000), rng.int(0, 99));
        let repaid = rng.bool();
        let share = *rng.pick(&["1", "0.5", "0.25"]);
        let input = |year: &str| {
            json!({
                "borrowing_expenses": expenditure, "other_borrowing_expenses_in_year": "0.00",
                "income_use": share,
                "loan_start": civil(start),
                "loan_term_end": if repaid { json!(null) } else { json!(civil(end)) },
                "repaid_on": if repaid { json!(civil(end)) } else { json!(null) },
                "section_26_50_applies": false, "year": year, "scope_confirmed": true,
            })
        };
        let (mut carried, mut total) = (d(&expenditure), n(0));
        for year in &years[year_of(start)..=year_of(end)] {
            let facts = input(year);
            let r = run("borrowing-expenses", facts.clone());
            let maximum = amount(&r, "maximum_deduction");
            assert!(
                eq(&amount(&r, "remaining_expenditure"), &carried),
                "{facts}"
            );
            assert!(le(&amount(&r, "deduction"), &maximum), "{facts}");
            carried = amount(&r, "remaining_expenditure_after_year");
            total = total.add(&maximum).unwrap();
        }
        assert!(
            eq(&total, &d(&expenditure)) && eq(&carried, &n(0)),
            "{expenditure}"
        );
    }
}

/// Business capital expenditure (ITAA 1997 s 40-880), whatever the items:
/// each item's schedule adds up to its deductible expenditure, no year takes
/// more than a fifth of it unless s 40-880(2A) takes it all in the year
/// incurred, and the year's deduction and what remains after it are the
/// schedules' rows for and after that year, to the cent.
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "property test exercising statutory calculation invariants"
)]
fn business_capital_schedules_add_up_to_the_deductible_expenditure() {
    let mut rng = Rng(0x4088_0002);
    let years = supported_periods("business_capital_expenditure");
    for _ in 0..RUNS {
        let asked = rng.int(0, years.len() as i64 - 1) as usize;
        let items: Vec<Value> = (0..rng.int(1, 4))
            .map(|_| {
                let incurred = years[rng.int(0, asked as i64) as usize];
                let share = *rng.pick(&["1", "0.5", "0.875", "0.333", "0"]);
                let excluded = rng.int(0, 4) == 0;
                let mut item = json!({
                    "amount": rng.money(), "incurred_in": incurred, "capital": true,
                    "business": "current", "taxable_purpose": share,
                    "exclusions": if excluded { json!(["5(i)"]) } else { json!([]) },
                });
                if rng.bool() {
                    let kind = *rng.pick(&["advice_or_services", "government_fees", "neither"]);
                    item["business"] = json!("proposed");
                    item["carried_on_by"] = json!("you");
                    item["within_reasonable_time"] = json!(true);
                    item["start_up_expense"] = json!(kind);
                    if kind != "neither" {
                        let test = *rng.pick(&["small_business_entity", "covered_by_2b", "none"]);
                        item["entity_test"] = json!(test);
                    }
                }
                item
            })
            .collect();
        let facts = json!({"items": items, "year": years[asked], "scope_confirmed": true});
        let r = run("business-capital-expenditure", facts.clone());
        let (mut deduction, mut remaining) = (n(0), n(0));
        for row in r["items"].as_array().unwrap() {
            let deductible = d(row["deductible_expenditure"].as_str().unwrap());
            let fifth = deductible.div(&n(5)).unwrap();
            let at_once = row["method"]
                .as_str()
                .is_some_and(|m| m.starts_with("ITAA 1997 s 40-880(2A)"));
            let mut total = n(0);
            for entry in row["schedule"].as_array().unwrap() {
                let value = d(entry["deduction"].as_str().unwrap());
                assert!(at_once || le(&value, &fifth), "{facts}");
                total = total.add(&value).unwrap();
                let year = entry["income_year"].as_str().unwrap();
                if year == years[asked] {
                    deduction = deduction.add(&value).unwrap();
                    assert!(
                        eq(&d(row["deduction"].as_str().unwrap()), &value),
                        "{facts}"
                    );
                } else if year > years[asked] {
                    remaining = remaining.add(&value).unwrap();
                }
            }
            assert!(eq(&total, &deductible), "{facts}");
        }
        let cents = |v: Decimal| v.quantize(-2, Rounding::HalfUp).unwrap();
        assert!(eq(&amount(&r, "deduction"), &cents(deduction)), "{facts}");
        assert!(
            eq(
                &amount(&r, "remaining_expenditure_after_year"),
                &cents(remaining)
            ),
            "{facts}"
        );
    }
}

/// A balancing adjustment (ITAA 1997 ss 40-285 and 40-290), whatever the
/// years held: at most one of the assessable and deductible amounts is more
/// than nil, and it is the balancing adjustment amount less the reduction for
/// non-taxable use to within a cent; that reduction is the amount's share of
/// the sum of reductions over the total decline, so a year's whole decline
/// deducted leaves nothing to reduce and no CGT event K7 amount.
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "property test exercising statutory calculation invariants"
)]
fn balancing_adjustment_less_its_reduction_is_what_is_assessable_or_deductible() {
    let mut rng = Rng(0x4029_0001);
    let periods = supported_periods("balancing_adjustment");
    for _ in 0..RUNS {
        let year = *rng.pick(&periods);
        let event: i64 = year[..4].parse().unwrap();
        let cost = rng.int(1, 10_000_000);
        let mut left = cost;
        let mut whole = true;
        let years: Vec<Value> = (0..rng.int(1, 5))
            .map(|k| {
                let decline = rng.int(if k == 0 { 1 } else { 0 }, left.max(1));
                left -= decline.min(left);
                let deduction = *rng.pick(&[decline, decline / 2, 0, decline * 3 / 10]);
                whole &= deduction == decline;
                let first = event - k;
                json!({
                    "income_year": format!("{first}-{:02}", (first + 1) % 100),
                    "decline_in_value": format!("{decline}.00"),
                    "deduction": format!("{deduction}.00"),
                })
            })
            .collect();
        let declined: i64 = years
            .iter()
            .map(|r| {
                r["decline_in_value"]
                    .as_str()
                    .unwrap()
                    .trim_end_matches(".00")
                    .parse::<i64>()
                    .unwrap()
            })
            .sum();
        if declined == 0 || declined > cost {
            continue;
        }
        let facts = json!({
            "cost": format!("{cost}.00"), "termination_value": rng.cents(cost * 200),
            "asset": "other", "years": years, "year": year, "scope_confirmed": true,
        });
        let r = run("balancing-adjustment", facts.clone());
        let [assessable, deductible, amount_, reduction, gain, loss] = [
            "assessable_amount",
            "deductible_amount",
            "balancing_adjustment_amount",
            "reduction_for_non_taxable_use",
            "capital_gain",
            "capital_loss",
        ]
        .map(|key| amount(&r, key));
        assert!(eq(&assessable, &n(0)) || eq(&deductible, &n(0)), "{facts}");
        let moved = assessable.add(&deductible).unwrap();
        let expected = amount_.sub(&reduction).unwrap();
        let gap = moved.sub(&expected).unwrap();
        assert!(le(&gap, &d("0.01")) && le(&d("-0.01"), &gap), "{facts}");
        if whole {
            for zero in [&reduction, &gain, &loss] {
                assert!(eq(zero, &n(0)), "{facts}");
            }
        }
    }
}

/// A hire purchase schedule adds up: the months' interest to the total
/// charges, each closing balance to the next opening and the last to nil, and
/// each month's interest is within 2 cents, and a trillionth of what it
/// accrues on, of the implicit rate on that amount (ITAA 1997 s 240-60(1)).
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "property test exercising statutory calculation invariants"
)]
fn hire_purchase_interest_adds_up_to_the_charges_and_the_balance_to_nil() {
    let mut rng = Rng(0x2406_0060);
    let cents = |c: i64| format!("{}.{:02}", c / 100, c % 100);
    for _ in 0..RUNS {
        let count = rng.int(1, 360);
        let financed = rng.int(100, 100_000_000_000);
        let monthly = rng.int(0, 50_000) as f64 / 1e6;
        let advance = rng.bool();
        let balloon = rng.int(0, financed / 2);
        // The level instalment near that rate, rounded up to the cent so the
        // payments repay at least the amount financed.
        let v = (1.0 + monthly).powi(-(count as i32));
        let annuity = if monthly == 0.0 {
            count as f64
        } else if advance {
            (1.0 - v) / monthly * (1.0 + monthly)
        } else {
            (1.0 - v) / monthly
        };
        let instalment = ((financed as f64 - balloon as f64 * v) / annuity).ceil() as i64;
        let facts = json!({
            "amount_financed": cents(financed), "instalment": cents(instalment.max(1)),
            "instalments": count, "balloon": cents(balloon),
            "timing": if advance { "in_advance" } else { "in_arrears" },
            "start_date": "2026-07-01", "year": "2026-27", "scope_confirmed": true,
        });
        let r = run("hire-purchase-schedule", facts.clone());
        let rate = d(r["rates"]["implicit_monthly_rate"].as_str().unwrap());
        let rows = r["schedule"].as_array().unwrap();
        assert_eq!(rows.len() as i64, count, "{facts}");
        let field = |row: &Value, key: &str| d(row[key].as_str().unwrap());
        let (mut interest, mut opening) = (n(0), d(&cents(financed)));
        for row in rows {
            let charged = field(row, "interest");
            let payment = field(row, "payment").add(&field(row, "balloon")).unwrap();
            assert!(eq(&field(row, "opening"), &opening), "{facts}");
            assert!(
                eq(&field(row, "principal"), &payment.sub(&charged).unwrap()),
                "{facts}"
            );
            let closing = opening.sub(&field(row, "principal")).unwrap();
            assert!(eq(&field(row, "closing"), &closing), "{facts}");
            let base = if advance {
                opening.sub(&d(&cents(instalment.max(1)))).unwrap()
            } else {
                opening.clone()
            };
            let off = charged.sub(&base.mul(&rate).unwrap()).unwrap();
            let within = d("0.02")
                .add(&base.mul(&d("0.000000000001")).unwrap())
                .unwrap();
            assert!(
                le(&off, &within) && le(&within.neg().unwrap(), &off),
                "{facts}: {row}"
            );
            interest = interest.add(&charged).unwrap();
            opening = closing;
        }
        assert!(eq(&opening, &n(0)), "{facts}");
        assert!(eq(&interest, &amount(&r, "total_interest")), "{facts}");
        let charges = amount(&r, "total_payments").sub(&amount(&r, "amount_financed"));
        assert!(eq(&interest, &charges.unwrap()), "{facts}");
    }
}

// Metamorphic relations: how the answer must move when one fact moves.

fn decline(cost: &str, life: &str, days: i64, method: &str) -> Value {
    run(
        "depreciation",
        json!({"cost": cost, "effective_life": life, "days": days, "taxable_use": "0.75",
               "method": method, "scope_confirmed": true, "year": "2025-26"}),
    )
}

#[test]
fn holding_an_asset_longer_never_lowers_its_decline_and_its_value_is_conserved() {
    let mut rng = Rng(0xDEC1);
    for _ in 0..RUNS {
        let cost = rng.cents(100_000_000);
        let life = rng.int(1, 40).to_string();
        let fewer = rng.int(0, 365);
        let more = rng.int(fewer, 365);
        for method in ["prime_cost", "diminishing_value"] {
            let low = decline(&cost, &life, fewer, method);
            let high = decline(&cost, &life, more, method);
            assert!(le(
                &amount(&low, "decline_in_value"),
                &amount(&high, "decline_in_value")
            ));
            for result in [&low, &high] {
                let taken = amount(result, "decline_in_value");
                let kept = amount(result, "closing_adjustable_value");
                assert!(le(&taken, &d(&cost)), "{cost} {result}");
                assert!(le(&amount(result, "deduction"), &taken), "{cost} {result}");
                let gap = taken.add(&kept).unwrap().sub(&d(&cost)).unwrap();
                assert!(
                    le(&gap, &d("0.01")) && le(&d("-0.01"), &gap),
                    "{cost} {result}"
                );
            }
        }
        let prime = decline(&cost, &life, more, "prime_cost");
        let diminishing = decline(&cost, &life, more, "diminishing_value");
        assert!(le(
            &amount(&prime, "decline_in_value"),
            &amount(&diminishing, "decline_in_value")
        ));
    }
}

/// Rolling an asset forward, each closing value opening the next year: every
/// year's decline and closing value add back to its opening value to the cent,
/// so the declines never sum to more than cost. $10,001 over 8 years by prime
/// cost declines $1,250.125 a year, a half cent each time.
#[test]
fn rolling_an_asset_forward_never_writes_off_more_than_its_cost() {
    let mut rng = Rng(0xDEC2);
    let mut assets = vec![("10001.00".to_string(), "8".to_string(), "prime_cost", true)];
    for _ in 0..RUNS {
        let method = *rng.pick(&["prime_cost", "diminishing_value"]);
        assets.push((
            rng.cents(100_000_000),
            rng.int(1, 20).to_string(),
            method,
            rng.bool(),
        ));
    }
    for (cost, life, method, whole_years) in assets {
        let mut opening: Option<String> = None;
        let mut total = n(0);
        for _ in 0..25 {
            let days = if whole_years { 365 } else { rng.int(0, 365) };
            let mut facts = json!({"cost": cost, "effective_life": life, "days": days,
                "taxable_use": "1", "method": method, "scope_confirmed": true, "year": "2026-27"});
            if let Some(value) = &opening {
                facts["opening_adjustable_value"] = json!(value);
            }
            let result = run("depreciation", facts);
            let taken = amount(&result, "decline_in_value");
            let kept = amount(&result, "closing_adjustable_value");
            let start = d(opening.as_deref().unwrap_or(&cost));
            assert!(
                eq(&taken.add(&kept).unwrap(), &start),
                "{cost} {life} {result}"
            );
            total = total.add(&taken).unwrap();
            assert!(le(&total, &d(&cost)), "{cost} {life} {result}");
            opening = Some(
                result["amounts"]["closing_adjustable_value"]
                    .as_str()
                    .unwrap()
                    .into(),
            );
        }
    }
}

fn quarter(earnings: &str, paid: &str) -> Value {
    run(
        "quarterly-sg",
        json!({"ordinary_time_earnings": earnings, "qualifying_contributions": paid,
               "year": "2025-26", "quarter": 1, "scope_confirmed": true}),
    )
}

#[test]
fn paying_more_super_never_raises_the_amount_still_owing() {
    let mut rng = Rng(0xDEC2);
    for _ in 0..RUNS {
        let earnings = rng.cents(10_000_000);
        let (paid_less, paid_more) = sorted_dec(rng.cents(2_000_000), rng.cents(2_000_000));
        let low = quarter(&earnings, &paid_less);
        let high = quarter(&earnings, &paid_more);
        let still_low = amount(&low, "additional_contribution");
        let still_high = amount(&high, "additional_contribution");
        assert!(le(&still_high, &still_low), "{earnings} {low} {high}");
        assert!(le(&still_low, &amount(&low, "minimum_sg")), "{low}");
        assert!(eq(
            &amount(&quarter(&earnings, "0.00"), "additional_contribution"),
            &amount(&low, "minimum_sg")
        ));
    }
}

#[test]
fn more_ordinary_earnings_never_lower_the_minimum_and_the_base_caps_it() {
    let mut rng = Rng(0xDEC3);
    for _ in 0..RUNS {
        let (less, more) = sorted_dec(rng.cents(10_000_000), rng.cents(10_000_000));
        let low = amount(&quarter(&less, "0.00"), "minimum_sg");
        let high = amount(&quarter(&more, "0.00"), "minimum_sg");
        assert!(le(&low, &high), "{less} {more}");
        assert!(le(&high, &d("7500.00")), "{more}");
    }
}

#[test]
fn a_worked_quarter_and_asset_hold() {
    // Worked by hand: 12% of 10,000.00 is 1,200.00, less 200.00 paid. The base
    // caps 100,000.00 at 62,500.00, and 12% of that is 7,500.00.
    let result = quarter("10000.00", "200.00");
    assert_eq!(result["amounts"]["minimum_sg"], "1200.00");
    assert_eq!(result["amounts"]["additional_contribution"], "1000.00");
    let capped = quarter("100000.00", "0.00");
    assert_eq!(capped["amounts"]["earnings_used"], "62500.00");
    assert_eq!(capped["amounts"]["minimum_sg"], "7500.00");
    // 10,000.00 over 5 years for a full year: prime cost 2,000.00, diminishing
    // value twice that, and 75% of each is the deduction.
    let prime = decline("10000.00", "5", 365, "prime_cost");
    assert_eq!(prime["amounts"]["decline_in_value"], "2000.00");
    assert_eq!(prime["amounts"]["deduction"], "1500.00");
    assert_eq!(prime["amounts"]["closing_adjustable_value"], "8000.00");
    let diminishing = decline("10000.00", "5", 365, "diminishing_value");
    assert_eq!(diminishing["amounts"]["decline_in_value"], "4000.00");
}

/// Division 296 tax never falls as the balance rises with the same earnings,
/// never exceeds 25% of them (15% plus 10%, each of at most all the earnings),
/// and is nil when the earnings are nil or less.
#[test]
fn division_296_tax_rises_with_the_balance_and_stays_within_a_quarter() {
    let mut rng = Rng(20_261_113);
    let tax = |balance: &str, earnings: &str| {
        let r = run(
            "division-296",
            json!({
                "total_super_balance_end_of_year": balance, "total_super_earnings": earnings,
                "child_recipient": false, "structured_settlement_contribution": false,
                "died_in_year": false, "year": "2026-27", "scope_confirmed": true,
            }),
        );
        amount(&r, "division_296_tax")
    };
    for _ in 0..RUNS {
        let (low, high) = sorted_dec(rng.money(), rng.money());
        let earnings = rng.cents(1_000_000_000);
        let higher = tax(&high, &earnings);
        assert!(
            le(&tax(&low, &earnings), &higher),
            "{low} {high} {earnings}"
        );
        let quarter = d(&earnings).mul(&d("0.25")).unwrap();
        assert!(
            le(&higher, &quarter.add(&d("0.005")).unwrap()),
            "{high} {earnings}"
        );
        assert!(eq(&tax(&high, &format!("-{earnings}")), &n(0)), "{high}");
    }
}

/// A termination payment's parts add back to what was paid, each part stays
/// within its cap and the 2 within the ETP cap, the withholding lies between
/// 17% and 47% of the taxable components but for a dollar of rounding, and
/// more other taxable payments never lower it.
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "property test exercising statutory calculation invariants"
)]
fn termination_payment_parts_add_up_and_withholding_rises_with_other_income() {
    let mut rng = Rng(20_261_114);
    let add = |a: &Decimal, b: &Decimal| a.add(b).unwrap();
    for _ in 0..RUNS {
        let (redundancy, excluded) = (rng.cents(50_000_000), rng.cents(40_000_000));
        let mut facts = json!({
            "redundancy_payment": redundancy, "completed_years_of_service": rng.int(0, 45),
            "excluded_payment": excluded, "non_excluded_payment": rng.cents(40_000_000),
            "other_taxable_payments": rng.cents(30_000_000),
            "date_of_birth": *rng.pick(&["1955-03-01", "1967-06-30", "1967-07-01", "1990-01-15"]),
            "year": "2026-27", "scope_confirmed": true,
        });
        let r = run("termination-payment", facts.clone());
        let a = |key: &str| amount(&r, key);
        assert!(
            eq(
                &add(
                    &a("tax_free_redundancy_amount"),
                    &a("excluded_taxable_component")
                ),
                &add(&d(&redundancy), &d(&excluded))
            ),
            "{facts}"
        );
        for part in ["excluded", "non_excluded"] {
            let split = add(
                &a(&format!("{part}_within_cap")),
                &a(&format!("{part}_above_cap")),
            );
            assert!(
                eq(&split, &a(&format!("{part}_taxable_component"))),
                "{facts}"
            );
        }
        let cap = a("non_excluded_cap");
        assert!(le(&a("non_excluded_within_cap"), &cap), "{facts}");
        assert!(le(&cap, &a("remaining_etp_cap")) && le(&cap, &a("whole_of_income_cap")));
        let within = add(&a("excluded_within_cap"), &a("non_excluded_within_cap"));
        assert!(le(&within, &n(270_000)), "{facts}");
        let taxable = add(
            &a("excluded_taxable_component"),
            &a("non_excluded_taxable_component"),
        );
        let withheld = a("total_withholding");
        let lowest = taxable.mul(&d("0.17")).unwrap().sub(&n(1)).unwrap();
        let highest = add(&taxable.mul(&d("0.47")).unwrap(), &n(1));
        assert!(le(&lowest, &withheld) && le(&withheld, &highest), "{facts}");
        let more = add(
            &d(facts["other_taxable_payments"].as_str().unwrap()),
            &d(&rng.cents(10_000_000)),
        );
        facts["other_taxable_payments"] = json!(more.to_string());
        let after = run("termination-payment", facts.clone());
        assert!(
            le(&withheld, &amount(&after, "total_withholding")),
            "{facts}"
        );
    }
}

/// Schedule 5 Methods A and B(ii): the withholding from an additional payment
/// is never negative or more than 47% of it, and the total is that plus the
/// withholding from the normal earnings.
#[test]
fn schedule_5_withholding_stays_within_the_47_percent_limit() {
    let mut rng = Rng(20_261_114);
    for _ in 0..RUNS {
        let pay = *rng.pick(&["weekly", "fortnightly", "monthly"]);
        let scale = *rng.pick(&[1, 2, 3, 5, 6]);
        let earnings = rng.pay();
        let additional = rng.cents(100_000_000);
        let common = json!({
            "earnings": earnings, "additional_payment": additional, "pay_period": pay,
            "scale": scale, "study_loan": rng.bool(), "year": "2026-27", "scope_confirmed": true,
        });
        let most = match pay {
            "weekly" => 52,
            "fortnightly" => 26,
            _ => 12,
        };
        let mut method_a = common.clone();
        method_a["pay_periods"] = json!(rng.int(2, most));
        let mut method_b_ii = common;
        method_b_ii["year_to_date_earnings"] = json!(rng.money());
        method_b_ii["pay_periods_to_date"] = json!(rng.int(1, most));
        method_b_ii["earlier_additional_payments"] = json!(rng.pay());
        method_b_ii["earlier_additional_withholding"] = json!(rng.pay());
        let limit = d(&additional).mul(&d("0.47")).unwrap();
        for (command, facts) in [
            ("schedule-5-method-a", method_a),
            ("schedule-5-method-b-ii", method_b_ii),
        ] {
            let result = run(command, facts.clone());
            let extra = amount(&result, "withholding_on_additional_payment");
            assert!(le(&extra, &limit), "{command} {facts}");
            let total = amount(&result, "withholding_on_earnings")
                .add(&extra)
                .unwrap();
            assert!(
                eq(&amount(&result, "withholding"), &total),
                "{command} {facts}"
            );
        }
    }
}

/// Schedule 15: a registered employer's withholding from a working holiday
/// maker who gave a TFN never falls as the payment rises, nor as the payments
/// before it rise for a payment over $19, and never exceeds 45% of the
/// payment. Up to $19, column 5's ignored cents can withhold a dollar less than
/// column 4's rounding ($2: $1 at 37%, $0 at 45%).
#[test]
fn working_holiday_maker_withholding_rises_and_stays_within_45_percent() {
    let mut rng = Rng(20_261_114);
    let withholding = |payment: &str, before: i64| {
        let r = run(
            "working-holiday-maker-withholding",
            json!({
                "payment": payment, "payments_before": format!("{before}.00"),
                "employer_registered": true, "tfn_quoted": true,
                "pay_period": "fortnightly", "year": "2026-27", "scope_confirmed": true,
            }),
        );
        amount(&r, "withholding")
    };
    for _ in 0..RUNS {
        let (low, high) = sorted_dec(rng.pay(), rng.pay());
        let (fewer, more) = sorted(rng.dollars(), rng.dollars());
        let top = withholding(&high, more);
        assert!(le(&withholding(&low, more), &top), "{low} {high} {more}");
        assert!(
            le(&d(&high), &n(19)) || le(&withholding(&high, fewer), &top),
            "{high} {fewer} {more}"
        );
        let limit = d(&high).mul(&d("0.45")).unwrap().add(&d("0.5")).unwrap();
        assert!(le(&top, &limit), "{high} {more}");
    }
}

/// Schedule 9: for each status, withholding never falls as whole-dollar weekly
/// earnings rise past the last coefficient step ($3,653), and a full Medicare
/// levy exemption never withholds more than a half one, nor a half one more
/// than none.
#[test]
fn seniors_pensioners_withholding_rises_and_exemptions_never_raise_it() {
    for year in ["2024-25", "2025-26", "2026-27"] {
        for status in ["single", "illness_separated", "couple"] {
            let mut previous = [n(0), n(0), n(0)];
            for dollars in 0..3_700 {
                let withholding = ["full", "half", "none"].map(|exemption| {
                    let r = run(
                        "seniors-pensioners-withholding",
                        json!({"earnings": dollars.to_string(), "pay_period": "weekly",
                               "status": status, "medicare_levy_exemption": exemption,
                               "year": year, "scope_confirmed": true}),
                    );
                    amount(&r, "withholding")
                });
                let [full, half, none] = &withholding;
                assert!(
                    le(full, half) && le(half, none),
                    "{year} {status} {dollars}"
                );
                for (before, now) in previous.iter().zip(&withholding) {
                    assert!(le(before, now), "{year} {status} {dollars}");
                }
                previous = withholding;
            }
        }
    }
}

/// The seniors and pensioners tax offset never rises as rebate income rises,
/// for each status, with the spouse's rebate income held fixed and no
/// transfer, starting from the base rebate amount and reaching nil.
#[test]
fn seniors_pensioners_tax_offset_never_rises_with_rebate_income() {
    for year in ["2024-25", "2025-26", "2026-27"] {
        for (status, base) in [
            ("single", 2230),
            ("illness_separated", 2040),
            ("couple", 1602),
        ] {
            let mut previous = n(base);
            for income in (20_000..62_000).step_by(7) {
                let mut facts = json!({"rebate_income": income.to_string(), "status": status,
                                       "year": year, "scope_confirmed": true});
                if status != "single" {
                    facts["spouse_rebate_income"] = json!("40000");
                }
                let result = run("seniors-pensioners-tax-offset", facts);
                let offset = amount(&result, "seniors_pensioners_tax_offset");
                assert!(le(&offset, &previous), "{year} {status} {income}");
                previous = offset;
            }
            assert!(eq(&previous, &n(0)), "{year} {status} reaches nil");
        }
    }
}

/// Howard Hinnant's civil_from_days, for generating dates (`YYYY-MM-DD`).
fn civil(day: i64) -> String {
    let z = day + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

/// One generated person's `personal-tax-estimate` input, with SAPTO, a study
/// loan and Division 293 each present or not.
fn estimate_input(rng: &mut Rng, year: &str) -> Value {
    let income = rng.dollars();
    let fringe = rng.int(0, 30_000);
    let mut facts = json!({
        "year": year, "scope_confirmed": true, "residency": "full_year_resident",
        "taxable_income": income.to_string(),
        "medicare-levy": {"section_9a_adjustment_applies": false},
        "medicare-levy-surcharge": {"reportable_fringe_benefits": fringe.to_string(),
            "income_for_surcharge_purposes": (income + fringe).to_string(),
            "days_without_cover": rng.int(0, 365)},
    });
    if rng.bool() {
        facts["seniors-pensioners-tax-offset"] =
            json!({"rebate_income": rng.int(0, 60_000).to_string(), "status": "single"});
    }
    if rng.bool() {
        facts["study-loan-repayment"] = json!({"repayment_income": (income + fringe).to_string()});
    }
    if rng.bool() {
        facts["division-293"] = json!({"division_293_income": (income + fringe).to_string(),
            "low_tax_contributions": rng.cents(5_000_000)});
    }
    facts
}

/// A part's amount when called alone with the inputs `out`, the estimate for
/// `facts`, gave it, checking the estimate kept that part's result unchanged;
/// nil for an optional part not given.
fn part_alone(facts: &Value, out: &Value, command: &str, key: &str) -> Decimal {
    let shared_only = matches!(command, "resident-tax" | "low-income-tax-offset");
    if facts.get(command).is_none() && !shared_only {
        assert!(
            out["components"].get(command).is_none(),
            "{command} {facts}"
        );
        return n(0);
    }
    let mut input = facts.get(command).cloned().unwrap_or_else(|| json!({}));
    input["year"] = facts["year"].clone();
    input["scope_confirmed"] = json!(true);
    if shared_only || command.starts_with("medicare") {
        input["taxable_income"] = facts["taxable_income"].clone();
    }
    let sapto = &out["components"]["seniors-pensioners-tax-offset"];
    if command == "medicare-levy" && !sapto.is_null() {
        let offset = amount(sapto, "seniors_pensioners_tax_offset");
        input["sapto_entitled"] = json!(!eq(&offset, &n(0)));
    }
    let result = run(command, input);
    assert_eq!(out["components"][command], result, "{command} {facts}");
    amount(&result, key)
}

/// `personal-tax-estimate` keeps each part's result exactly as the part gives
/// it alone, and its total is the parts' sum: basic tax less SAPTO and then
/// LITO, each up to the tax left (ITAA 1997 s 63-10(1)), plus the levy, the
/// surcharge and the study loan repayment. Division 293 tax stays outside it.
#[test]
fn the_composed_estimate_is_the_sum_of_its_parts_called_alone() {
    let mut rng = Rng(0x0015_1126);
    for _ in 0..400 {
        let year = *rng.pick(&["2025-26", "2026-27"]);
        let facts = estimate_input(&mut rng, year);
        let out = run("personal-tax-estimate", facts.clone());
        let alone = |command: &str, key: &str| part_alone(&facts, &out, command, key);
        let basic = alone("resident-tax", "basic_income_tax");
        let sapto = alone(
            "seniors-pensioners-tax-offset",
            "seniors_pensioners_tax_offset",
        );
        let lito = alone("low-income-tax-offset", "low_income_tax_offset");
        let sapto = if le(&sapto, &basic) {
            sapto
        } else {
            basic.clone()
        };
        let left = basic.sub(&sapto).unwrap();
        let lito = if le(&lito, &left) { lito } else { left.clone() };
        let applied = amount(&out, "seniors_pensioners_tax_offset_applied");
        assert!(eq(&applied, &sapto), "SAPTO applies first: {facts}");
        let total = [
            alone("medicare-levy", "medicare_levy"),
            alone("medicare-levy-surcharge", "medicare_levy_surcharge"),
            alone("study-loan-repayment", "compulsory_repayment"),
        ]
        .iter()
        .fold(left.sub(&lito).unwrap(), |sum, part| sum.add(part).unwrap());
        assert!(eq(&amount(&out, "total_before_credits"), &total), "{facts}");
        let div293 = alone("division-293", "division_293_tax");
        assert!(eq(&amount(&out, "division_293_tax"), &div293), "{facts}");
    }
}

/// An ABN passes ABN Lookup's check digit test: subtract 1 from the first
/// digit, weight the digits and the sum divides by 89.
fn abn_valid(abn: &str) -> bool {
    let weights = [10, 1, 3, 5, 7, 9, 11, 13, 15, 17, 19];
    let digits = abn.bytes().map(|b| u32::from(b - b'0'));
    let sum: u32 = digits
        .zip(weights)
        .enumerate()
        .map(|(i, (d, w))| (d - u32::from(i == 0)) * w)
        .sum();
    abn.as_bytes()[0] != b'0' && sum.is_multiple_of(89)
}

/// `dgr-check` never reads an ABN in its data as absent, never reads one
/// absent as anything but not shown, and always leaves the gift, its
/// conditions and its record open: DGR status alone never makes a payment
/// deductible (ITAA 1997 s 30-15, s 30-228).
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "property test exercising statutory calculation invariants"
)]
fn dgr_check_keeps_its_data_and_never_calls_a_payment_deductible() {
    let data = include_str!("../data/dgr-register.jsonl");
    let rows: Vec<Vec<Value>> = data
        .lines()
        .skip(1)
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    let held: std::collections::HashSet<&str> =
        rows.iter().map(|r| r[0].as_str().unwrap()).collect();
    let mut rng = Rng(0x0016_1126);
    for _ in 0..300 {
        let row = rng.pick(&rows);
        let date = format!(
            "{}-{:02}-{:02}",
            rng.int(2000, 2026),
            rng.int(1, 12),
            rng.int(1, 28)
        );
        let date = if date.as_str() > "2026-11-11" {
            "2026-11-11".to_string()
        } else {
            date
        };
        let mut abn = String::new();
        while abn.is_empty() || !abn_valid(&abn) || held.contains(abn.as_str()) {
            abn = format!("{}", rng.int(10_000_000_000, 99_999_999_999));
        }
        let donations = json!([
            {"abn": row[0], "date": date, "amount": rng.pay()},
            {"abn": abn, "date": date},
        ]);
        let out = api::evaluate("dgr-check", &json!({"donations": donations})).unwrap();
        let [shown, absent] = [0, 1].map(|i| out["donations"][i].clone());
        assert_eq!(shown["register"], "shown_as_dgr", "{donations}");
        let reading = shown["on_payment_date"].as_str().unwrap();
        let expected: &[&str] = if row[1] == "CAN" && row[2].as_str().unwrap() <= date.as_str() {
            &["abn_cancelled"]
        } else {
            &["shown", "shown_for_a_fund", "not_shown"]
        };
        assert!(expected.contains(&reading), "{donations} {reading}");
        assert_eq!(absent["register"], "not_shown_as_dgr", "{donations}");
        for result in [&shown, &absent] {
            let first: Vec<&str> = result["conditions"].as_array().unwrap()[..3]
                .iter()
                .map(|c| c["condition"].as_str().unwrap())
                .collect();
            assert_eq!(
                first,
                ["a_gift", "gift_conditions", "record"],
                "{donations}"
            );
            assert!(
                result["conditions"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .all(|c| c["status"] != "met" || c["condition"] == "two_dollar_minimum")
            );
        }
        assert!(!out.to_string().contains("is deductible"), "{donations}");
    }
}

/// `date` (`YYYY-MM-DD`) plus `days`, by the days-from-civil algorithm.
fn add_days(date: &str, days: i64) -> String {
    let (y, m, d) = (
        date[0..4].parse::<i64>().unwrap(),
        date[5..7].parse::<i64>().unwrap(),
        date[8..10].parse::<i64>().unwrap(),
    );
    let (y0, m0) = if m <= 2 { (y - 1, m + 9) } else { (y, m - 3) };
    let era = y0.div_euclid(400);
    let yoe = y0 - era * 400;
    let doy = (153 * m0 + 2) / 5 + d - 1;
    let n = era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy + days;
    civil(n - 719_468)
}

/// Each line of a journal entry as (account, debit, credit).
fn journal_lines(entry: &Value) -> Vec<(String, Decimal, Decimal)> {
    entry["lines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| {
            (
                l["account"].as_str().unwrap().to_string(),
                d(l["debit"].as_str().unwrap()),
                d(l["credit"].as_str().unwrap()),
            )
        })
        .collect()
}

/// `lines` added into `totals` by account.
fn add_lines(totals: &mut Vec<(String, Decimal, Decimal)>, lines: Vec<(String, Decimal, Decimal)>) {
    for (account, debit, credit) in lines {
        match totals.iter_mut().find(|t| t.0 == account) {
            Some(t) => {
                t.1 = t.1.add(&debit).unwrap();
                t.2 = t.2.add(&credit).unwrap();
            }
            None => totals.push((account, debit, credit)),
        }
    }
}

/// Any regime of weekly to annual instalments, in dated segments with
/// holidays, a deposit, trade-in and GST, adds up (ITAA 1997 s 240-60(1)):
/// the periods' interest to the charges, each closing balance to the next
/// opening and the last to nil once the balloon is paid, the income years and
/// the periods spanning 30 June to the whole; the payments discount to the
/// amount financed at the rate shown; and every journal entry balances, the
/// income years' journals add up to the entries, the liability closes at nil
/// and a booked credit's share of the interest is used up.
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "property test exercising statutory calculation invariants"
)]
fn hire_purchase_regimes_add_up_and_their_journals_balance() {
    let mut rng = Rng(0x2407_0070);
    let cents = |c: i64| format!("{}.{:02}", c / 100, c % 100);
    for _ in 0..RUNS {
        let weeks = rng.bool();
        let frequencies: &[(&str, i64)] = if weeks {
            &[("weekly", 1), ("fortnightly", 2)]
        } else {
            &[("monthly", 1), ("quarterly", 3), ("annual", 12)]
        };
        let advance = rng.bool();
        let start = format!("2026-{:02}-{:02}", rng.int(7, 12), rng.int(1, 28));
        let mut segments = Vec::new();
        // (unit offset of each payment, cents)
        let mut flows: Vec<(i64, i64)> = Vec::new();
        let mut at = 0;
        for index in 0..rng.int(1, 4) {
            let (frequency, length) = *rng.pick(frequencies);
            let count = rng.int(1, if length == 12 { 3 } else { 24 });
            // Any segment after the first may be a payment holiday.
            let amount = if index > 0 && rng.int(0, 4) == 0 {
                0
            } else {
                rng.int(100, 5_000_000)
            };
            let first = if weeks {
                add_days(&start, 7 * at)
            } else {
                let index = start[5..7].parse::<i64>().unwrap() - 1 + at;
                format!(
                    "{}-{:02}-{}",
                    2026 + index / 12,
                    index % 12 + 1,
                    &start[8..10]
                )
            };
            segments.push(
                json!({"start": first, "count": count, "amount": cents(amount),
                                 "frequency": frequency}),
            );
            for j in 0..count {
                let paid = if advance {
                    at + j * length
                } else {
                    at + (j + 1) * length
                };
                flows.push((paid, amount));
            }
            at += count * length;
        }
        let balloon = if rng.bool() {
            rng.int(0, 10_000_000)
        } else {
            0
        };
        flows.push((at, balloon));
        // The amount financed: the payments' present value at a rate up to 3%
        // a unit, rounded down, so the rate found is at least that.
        let rate = rng.int(0, 3_000) as f64 / 1e5;
        let pv: f64 = flows
            .iter()
            .map(|(u, c)| *c as f64 / (1.0 + rate).powi(*u as i32))
            .sum();
        let financed = (pv.floor() as i64).max(1);
        let deposit = rng.int(0, 1_000_000);
        let trade_in = if rng.bool() { rng.int(0, 1_000_000) } else { 0 };
        let mut facts = json!({
            "amount_financed": cents(financed), "segments": segments,
            "balloon": cents(balloon), "timing": if advance { "in_advance" } else { "in_arrears" },
            "start_date": start, "deposit": cents(deposit), "trade_in": cents(trade_in),
            "year": "2026-27", "scope_confirmed": true,
        });
        let booked = rng.bool();
        if booked {
            facts["gst"] = json!({"registered": true, "accounting_basis": "accruals",
                                  "creditable_purpose": format!("0.{}", rng.int(1, 9)),
                                  "asset": "other"});
        }
        // Without GST facts the deposit and trade-in may be dated earlier in
        // the start's income year: each then has its own entry on its day.
        for (key, amount) in [("deposit_date", deposit), ("trade_in_date", trade_in)] {
            if !booked && amount > 0 && rng.bool() {
                let day = format!("2026-{:02}-{:02}", rng.int(7, 12), rng.int(1, 28));
                facts[key] = json!(if day <= start {
                    day
                } else {
                    "2026-07-01".into()
                });
            }
        }
        let r = run("hire-purchase-schedule", facts.clone());
        let rows = r["schedule"].as_array().unwrap();
        let field = |row: &Value, key: &str| d(row[key].as_str().unwrap());
        let (mut interest, mut opening) = (n(0), d(&cents(financed)));
        for row in rows {
            let paid = field(row, "payment").add(&field(row, "balloon")).unwrap();
            assert!(eq(&field(row, "opening"), &opening), "{facts}");
            let principal = paid.sub(&field(row, "interest")).unwrap();
            assert!(eq(&field(row, "principal"), &principal), "{facts}");
            opening = opening.sub(&principal).unwrap();
            assert!(eq(&field(row, "closing"), &opening), "{facts}");
            interest = interest.add(&field(row, "interest")).unwrap();
        }
        assert!(eq(&opening, &n(0)), "{facts}");
        assert!(eq(&interest, &amount(&r, "total_interest")), "{facts}");
        let last = rows.last().unwrap();
        assert!(eq(&field(last, "balloon"), &d(&cents(balloon))), "{facts}");
        // The income years and the spanning periods make up the whole.
        let mut parts = n(0);
        for part in r["interest_by_income_year"]
            .as_array()
            .unwrap()
            .iter()
            .chain(r["interest_across_30_june"].as_array().unwrap())
        {
            parts = parts.add(&d(part["interest"].as_str().unwrap())).unwrap();
        }
        assert!(eq(&parts, &interest), "{facts}");
        // The rate shown discounts the payments to the amount financed.
        let key = if weeks {
            "implicit_weekly_rate"
        } else {
            "implicit_monthly_rate"
        };
        let shown: f64 = r["rates"][key].as_str().unwrap().parse().unwrap();
        let discounted: f64 = flows
            .iter()
            .map(|(u, c)| *c as f64 / 100.0 / (1.0 + shown).powi(*u as i32))
            .sum();
        let financed_dollars = financed as f64 / 100.0;
        assert!(
            (discounted - financed_dollars).abs() <= 0.01 + financed_dollars * 1e-9,
            "{facts}: {discounted}"
        );
        // Journals: each entry balances, and the years and spanning periods
        // add up to every entry.
        let j = &r["journals"];
        let mut every: Vec<(String, Decimal, Decimal)> = Vec::new();
        let entries = std::iter::once(&j["start"])
            .chain(j["before_start"].as_array().into_iter().flatten())
            .chain(j["periods"].as_array().unwrap())
            .chain(j["payments"].as_array().unwrap());
        for entry in entries {
            let lines = journal_lines(entry);
            let debits = lines.iter().fold(n(0), |s, l| s.add(&l.1).unwrap());
            let credits = lines.iter().fold(n(0), |s, l| s.add(&l.2).unwrap());
            assert!(eq(&debits, &credits), "{facts}: {entry}");
            add_lines(&mut every, lines);
        }
        let mut grouped: Vec<(String, Decimal, Decimal)> = Vec::new();
        let groups = j["by_income_year"]
            .as_array()
            .unwrap()
            .iter()
            .chain(j["across_30_june"].as_array().unwrap());
        for group in groups {
            add_lines(&mut grouped, journal_lines(group));
        }
        every.sort_by(|a, b| a.0.cmp(&b.0));
        grouped.sort_by(|a, b| a.0.cmp(&b.0));
        assert_eq!(every.len(), grouped.len(), "{facts}");
        for (a, b) in every.iter().zip(&grouped) {
            assert!(a.0 == b.0 && eq(&a.1, &b.1) && eq(&a.2, &b.2), "{facts}");
        }
        for ledger in [
            "hire_purchase_liability",
            "deferred_interest_gst",
            "paid_before_start",
        ] {
            if let Some((_, debit, credit)) = every.iter().find(|t| t.0 == ledger) {
                assert!(eq(debit, credit), "{facts}: {ledger}");
            }
        }
        // What leaves the bank and the trade-in is what the agreement costs.
        let credited = |account: &str| {
            every
                .iter()
                .find(|t| t.0 == account)
                .map_or(n(0), |t| t.2.clone())
        };
        let paid = credited("bank")
            .add(&credited("trade_in_allowance"))
            .unwrap();
        let due = amount(&r, "total_payments")
            .add(&d(&cents(deposit)))
            .unwrap();
        assert!(
            eq(&paid, &due.add(&d(&cents(trade_in))).unwrap()),
            "{facts}"
        );
        assert_eq!(j["gst_booked"], json!(booked), "{facts}");
        // Each payment counts in the income year of the day it is made.
        let year_of = |date: &str| {
            let (y, m) = (
                date[0..4].parse::<i64>().unwrap(),
                date[5..7].parse::<i64>().unwrap(),
            );
            let first = if m >= 7 { y } else { y - 1 };
            format!("{first}-{:02}", (first + 1) % 100)
        };
        let mut bank: Vec<(String, Decimal)> = vec![(year_of(&start), d(&cents(deposit)))];
        for payment in j["payments"].as_array().unwrap() {
            let year = year_of(payment["date"].as_str().unwrap());
            let paid = journal_lines(payment)
                .into_iter()
                .find(|l| l.0 == "bank")
                .unwrap()
                .2;
            match bank.iter_mut().find(|b| b.0 == year) {
                Some(b) => b.1 = b.1.add(&paid).unwrap(),
                None => bank.push((year, paid)),
            }
        }
        for group in j["by_income_year"].as_array().unwrap() {
            let year = group["income_year"].as_str().unwrap();
            let shown = journal_lines(group)
                .into_iter()
                .find(|l| l.0 == "bank")
                .map_or(n(0), |l| l.2);
            let due = bank
                .iter()
                .find(|b| b.0 == year)
                .map_or(n(0), |b| b.1.clone());
            assert!(eq(&shown, &due), "{facts}: {year}");
        }
    }
}
