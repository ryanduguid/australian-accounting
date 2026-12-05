// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! A chattel mortgage's dated fees and stamp duty, and the goods' Division 40
//! cost. Fees for borrowing the money are borrowing expenses under ITAA 1997
//! s 25-25, set apart because the s 25-25(6) $100 test takes every borrowing
//! expense of the income year. Duty paid in relation to starting to hold the
//! goods is in the first element of their cost (s 40-180(3)), which is reduced
//! by the input tax credit (s 27-80(1)) and then, for a car designed mainly
//! for carrying passengers, to the car limit for the financial year the
//! purchaser started to hold it (s 40-230(1); ATO ID 2002/933). Sources: ITAA
//! 1997 ss 25-25, 27-80, 40-175, 40-180, 40-185 and 40-230 on the ATO's legal
//! database, and the ATO's 'Guide to depreciating assets 2026', all read on 6
//! December 2026.

use serde_json::{Value, json};

use super::income_year;
use crate::dates;
use crate::decimal::{Decimal, Rounding};
use crate::engine::trade_in::CAR_LIMITS;
use crate::engine::{Arg, Result, Step, d, int, money, py_min, refuse, step};

/// The most fees one schedule takes.
const MOST_FEES: usize = 20;

pub(super) const FINANCED_CHARGES: &str = "As established: the fees and stamp duty that the amount financed includes, which the lender pays for the purchaser and which are not part of the price of the goods";
pub(super) const PRICE_NET: &str = "The price of the goods: the amount financed less the fees and duty it finances, which is paid to the supplier at the purchase, with the deposit and the trade-in allowance (the consideration for the supply, GST Act s 9-75(1))";
const DUTY: &str = "As established: stamp duty paid in relation to starting to hold the goods and directly connected with holding them, so in the first element of their cost (ITAA 1997 s 40-180(3)); nil when none is given";
const FIRST: &str = "ITAA 1997 ss 40-180(1) and (3) and 40-185(1) items 1 and 2: the first element of cost, worked out when the purchaser began to hold the goods, is the price paid or owed for them and the duty";
const CREDIT_REDUCTION: &str = "ITAA 1997 s 27-80(1): the cost is reduced by the input tax credit for the acquisition of the goods (nil when no credit is due)";
const CAR_LIMITED: &str = "ITAA 1997 s 40-230(1): the first element of the cost of a car designed mainly for carrying passengers, after Subdivision 27-B, is reduced to the car limit for the financial year the purchaser started to hold it if it exceeds that limit (ATO ID 2002/933)";
const NOT_LIMITED: &str = "ITAA 1997 s 40-175: the cost, with no car limit, as the operator establishes that s 40-230 does not apply to the goods";
const FEES_APART: &str = "Fees for borrowing the money: not interest and not part of the price, so they are not in the schedule's interest or the GST credit (a fee the amount financed includes is in the balance the schedule repays, and interest runs on it). They are deductible under ITAA 1997 s 25-25 to the extent the money is used to produce assessable income, spread by days over the period of the loan (s 25-25(4)): the shortest of the contract's period (loan_start to loan_term_end, each day counted, so loan_term_end is the day before balloon_date, or balloon_date itself when the last month lacks the start's day of the month, as borrowing-expenses counts months), the period to an earlier repayment and 5 years from loan_start (s 25-25(5)). Under s 25-25(6) they are instead deducted in full when the income year's borrowing expenses, at their income-producing proportion, total $100 or less. That test takes every borrowing expense of the year, which this worksheet does not see, so the deduction is set apart: borrowing-expenses-schedule works it out for 1 July to 30 June income years.";
const DUTY_APART: &str = "Stamp duty paid in relation to starting to hold the goods: not interest, not part of the price and not a borrowing expense. It is in the first element of the goods' cost (ITAA 1997 s 40-180(3)), which division_40_cost works out.";

/// One fee, or the duty, as given.
struct Charge {
    date: i64,
    amount: Decimal,
    financed: bool,
}

impl Charge {
    fn json(&self) -> Value {
        json!({
            "date": dates::format(self.date),
            "amount": self.amount.fixed(2, false),
            "financed": self.financed,
        })
    }
}

/// The fees, the duty and, when the cost is asked for, whether the car limit
/// applies.
pub(super) struct Charges {
    fees: Vec<Charge>,
    duty: Option<Charge>,
    car_limit: Option<bool>,
}

fn invalid<T>(what: &str) -> Result<T> {
    refuse(
        "chattel_mortgage.charge_invalid",
        format!(
            "{what} must be an object of date (YYYY-MM-DD), amount (a decimal string above nil, at most 2dp and 1e12) and financed (a boolean), and nothing else."
        ),
    )
}

fn cost_unsupported<T>(why: &str) -> Result<T> {
    refuse(
        "chattel_mortgage.cost_unsupported",
        format!("division_40_cost: {why}"),
    )
}

/// One charge, dated in the income year (or accounting period) `year` that
/// the loan is made in.
fn charge(
    value: &Value,
    what: &str,
    year: &str,
    year_of: &dyn Fn(i64) -> (String, i64),
) -> Result<Charge> {
    let Value::Object(fields) = value else {
        return invalid(what);
    };
    if matches!(fields.get("date"), None | Some(Value::Null)) {
        return refuse(
            "chattel_mortgage.charge_undated",
            format!("{what} has no date: a fee or duty is taken only with the day it is incurred."),
        );
    }
    let date = fields["date"].as_str().and_then(dates::parse);
    let amount = fields
        .get("amount")
        .and_then(Value::as_str)
        .and_then(|text| Decimal::parse_input(text).ok());
    let financed = fields.get("financed").and_then(Value::as_bool);
    let (Some(date), Some(amount), Some(financed), 3) = (date, amount, financed, fields.len())
    else {
        return invalid(what);
    };
    let amount = money(&Arg::Decimal(amount)).or_else(|_| invalid(what))?;
    if amount.is_zero() {
        return invalid(what);
    }
    let (incurred, _) = year_of(date);
    if incurred != year {
        return refuse(
            "chattel_mortgage.charge_outside_year",
            format!(
                "{what} is dated {}, in the {incurred} income year: this worksheet takes fees and duty incurred in the income year the loan is made, {year}.",
                dates::format(date)
            ),
        );
    }
    Ok(Charge {
        date,
        amount,
        financed,
    })
}

/// The cost after the credit, reduced for a car to the car limit for the
/// financial year of `start` (s 40-230(1)); refused with the car limit for
/// goods the GST facts say are not a car.
fn division_40_cost(after: &Decimal, car_limit: bool, not_a_car: bool, start: i64) -> Result<Step> {
    if car_limit && not_a_car {
        return cost_unsupported(
            "car_limit is true, but the gst facts give the asset as other, not a passenger_car.",
        );
    }
    if !car_limit {
        return Ok(step(
            "division_40_cost",
            NOT_LIMITED,
            "cost_less_input_tax_credit",
            &[after],
            after.clone(),
        ));
    }
    let year = income_year(start).0;
    let (_, limit) = CAR_LIMITS
        .iter()
        .find(|(y, _)| *y == year)
        .expect("a supported financial year");
    let limit = d(limit);
    Ok(step(
        "division_40_cost",
        CAR_LIMITED,
        "min(cost_less_input_tax_credit, car_limit)",
        &[after, &limit],
        py_min(after.clone(), limit.clone())?,
    ))
}

fn total<'a>(mut charges: impl Iterator<Item = &'a Charge>) -> Result<Decimal> {
    charges.try_fold(int(0), |sum, c| Ok(sum.add(&c.amount)?))
}

impl Charges {
    /// `fees`, `stamp_duty` and `division_40_cost` read and checked against
    /// the income year given.
    pub(super) fn read(
        fees: Option<&Arg>,
        duty: Option<&Arg>,
        cost: Option<&Arg>,
        year: &str,
        year_of: &dyn Fn(i64) -> (String, i64),
    ) -> Result<Self> {
        let fees = match fees {
            None => Vec::new(),
            Some(Arg::Json(Value::Array(items))) if (1..=MOST_FEES).contains(&items.len()) => items
                .iter()
                .enumerate()
                .map(|(n, item)| charge(item, &format!("fees: fee {}", n + 1), year, year_of))
                .collect::<Result<_>>()?,
            Some(_) => {
                return refuse(
                    "chattel_mortgage.charge_invalid",
                    "fees must be a list of 1 to 20 fees, each an object of date, amount and financed.",
                );
            }
        };
        let duty = match duty {
            None => None,
            Some(Arg::Json(value @ Value::Object(_))) => {
                Some(charge(value, "stamp_duty", year, year_of)?)
            }
            Some(_) => return invalid("stamp_duty"),
        };
        let car_limit = match cost {
            None => None,
            Some(Arg::Json(Value::Object(fields)))
                if fields.len() == 1 && fields.get("car_limit").is_some_and(Value::is_boolean) =>
            {
                fields["car_limit"].as_bool()
            }
            Some(_) => {
                return cost_unsupported(
                    "give an object of car_limit (a boolean) and nothing else.",
                );
            }
        };
        Ok(Self {
            fees,
            duty,
            car_limit,
        })
    }

    /// Whether the price is worked: the cost is asked for, or a fee or the
    /// duty is financed and so comes out of the price.
    pub(super) fn priced(&self) -> bool {
        self.car_limit.is_some() || self.fees.iter().chain(&self.duty).any(|c| c.financed)
    }

    /// The fees and duty the amount financed includes.
    pub(super) fn financed(&self) -> Result<Decimal> {
        total(self.fees.iter().chain(&self.duty).filter(|c| c.financed))
    }

    /// The Division 40 cost steps when asked for: refused with a trade-in,
    /// whose amount for the cost is its market value (s 40-185(1) item 4),
    /// without the GST facts that fix the credit reducing it, or with the car
    /// limit for goods the GST facts say are not a car.
    pub(super) fn cost_steps(
        &self,
        price: &Decimal,
        credit: Option<&Decimal>,
        trade_in: &Decimal,
        start: i64,
        not_a_car: bool,
    ) -> Result<Vec<Step>> {
        let Some(car_limit) = self.car_limit else {
            return Ok(Vec::new());
        };
        if !trade_in.is_zero() {
            return cost_unsupported(
                "a trade-in is in the cost at its market value when it is provided (ITAA 1997 s 40-185(1) item 4), not at the allowance, which this worksheet does not see.",
            );
        }
        let Some(credit) = credit else {
            return cost_unsupported(
                "give every GST fact (or registered false): the input tax credit reduces the cost (ITAA 1997 s 27-80(1)).",
            );
        };
        let duty = self
            .duty
            .as_ref()
            .map_or_else(|| int(0), |c| c.amount.clone());
        // The credit as shown, to the cent (0.5 up), so the cost and the
        // credit shown add back to the first element.
        let credit = &credit.quantize(-2, Rounding::HalfUp)?;
        let first = price.add(&duty)?;
        let after = first.sub(credit)?;
        let mut steps = vec![
            step("stamp_duty", DUTY, "stamp_duty", &[&duty], duty.clone()),
            step(
                "first_element_of_cost",
                FIRST,
                "price + stamp_duty",
                &[price, &duty],
                first.clone(),
            ),
            step(
                "cost_less_input_tax_credit",
                CREDIT_REDUCTION,
                "first_element_of_cost - input_tax_credit",
                &[&first, credit],
                after.clone(),
            ),
        ];
        steps.push(division_40_cost(&after, car_limit, not_a_car, start)?);
        Ok(steps)
    }

    /// The fees and duty, set apart in the result, with `term_end`, the last
    /// day of the contract's period, which `borrowing-expenses` takes as
    /// `loan_term_end`. A fee dated after it is refused as this worksheet's
    /// limit, not as a finding that it is not for borrowing (s 25-25(1)).
    pub(super) fn annotate(&self, out: &mut Value, start: i64, last_day: i64) -> Result<()> {
        let term_end = dates::format(last_day);
        if let Some(late) = self.fees.iter().find(|f| f.date > last_day) {
            return refuse(
                "chattel_mortgage.fee_after_term",
                format!(
                    "fees: a fee dated {} is after the loan's term ends on {term_end}: this worksheet takes fees for borrowing the money, incurred by the term's last day.",
                    dates::format(late.date)
                ),
            );
        }
        if !self.fees.is_empty() {
            out["fees"] = json!({
                "items": self.fees.iter().map(Charge::json).collect::<Vec<_>>(),
                "total": total(self.fees.iter())?.fixed(2, false),
                "loan_start": dates::format(start),
                "loan_term_end": term_end,
                "treatment": FEES_APART,
            });
        }
        if let Some(duty) = &self.duty {
            let mut shown = duty.json();
            shown["treatment"] = json!(DUTY_APART);
            out["stamp_duty"] = shown;
        }
        Ok(())
    }
}
