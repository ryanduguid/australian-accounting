// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! The cents the Victorian, Queensland and South Australian Acts disregard: an
//! amount in a formula, or that a formula gives, is taken in whole dollars.
//! Each clause was read on 24 December 2026. The New South Wales, Western
//! Australian, Tasmanian, ACT and Northern Territory Acts have no such rule
//! for payroll tax.

use super::{Result, Step, int, py_max, step};
use crate::decimal::{Decimal, Rounding, with_precision};

const VIC_CENTS: &str = "Payroll Tax Act 2007 (Vic) Sch 2 cl 23 (authorised version 041, read on 24 December 2026): where the Act works out a proportion of 2 amounts or an amount under a formula, the cents of those amounts, and of an amount in the formula, are disregarded, so they are dropped, not rounded";
const QLD_CENTS: &str = "Payroll Tax Act 1971 (Qld) s 95 (current as at 22 October 2026, read on 24 December 2026): where the Act reduces an amount by a fixed sum for each fixed sum of another, or works out a proportion or an amount using a formula, the cents of those amounts, and of an amount in the formula, are disregarded, so they are dropped, not rounded";
const SA_CENTS: &str = "Payroll Tax Act 2009 (SA) Sch 2 cl 21 (version 31.3.2026, read on 24 December 2026): where the Act works out a proportion of 2 amounts or an amount under a formula, the cents of those amounts, and of an amount in the formula, are disregarded, so they are dropped, not rounded";

/// The provision by which `place`'s Act disregards cents in its formulas, if
/// it has one.
pub(super) fn cents_clause(place: &str) -> Option<&'static str> {
    match place {
        "vic" => Some(VIC_CENTS),
        "qld" => Some(QLD_CENTS),
        "sa" => Some(SA_CENTS),
        _ => None,
    }
}

/// `amount`, not below nil, with its cents dropped. As in `cents`, rounding to
/// 24 places first keeps a whole dollar that a recurring share left just short.
pub(super) fn floor(amount: &Decimal) -> Result<Decimal> {
    let settled = with_precision(64, || amount.quantize(-24, Rounding::HalfEven))?;
    Ok(settled.quantize(0, Rounding::Down)?)
}

/// `amount` as `place`'s formulas take it: itself, unless it has cents that the
/// Act drops.
pub(super) fn in_formula(place: &str, amount: &Decimal) -> Result<Decimal> {
    let whole = floor(amount)?;
    let kept = cents_clause(place).is_none() || whole.equals(amount)?;
    Ok(if kept { amount.clone() } else { whole })
}

/// `s`, an amount a formula gives, with its cents dropped.
pub(super) fn whole(s: Step) -> Result<Step> {
    Ok(Step {
        value: floor(&s.value)?,
        formula: format!("floor({})", s.formula),
        operands: format!("floor({})", s.operands),
        ..s
    })
}

/// Names each amount in `steps` that one of `dropped` took the cents from by that
/// step, `whole_taxable_wages` for `taxable_wages`. An amount a step takes as
/// stated, cents and all, keeps its name.
pub(super) fn name_whole(steps: &mut [Step], dropped: &[Step]) {
    let ends = |c: char| matches!(c, ' ' | '(' | ')' | ',');
    for s in steps {
        // The operands are the formula with a value for each name.
        let named = s.formula.split_inclusive(ends);
        let valued = s.operands.split_inclusive(ends);
        let words = named.zip(valued).map(|(name, value)| {
            let whole = format!("whole_{name}");
            let is_whole = dropped.iter().any(|d| {
                d.id == whole.trim_end_matches(ends)
                    && d.value.to_string() == value.trim_end_matches(ends)
            });
            if is_whole { whole } else { name.to_string() }
        });
        s.formula = words.collect();
    }
}

/// The jurisdiction's taxable wages and the employer's Australian wages, as
/// its Act's formulas take them, with both as stated.
#[derive(Clone)]
pub(super) struct Wages {
    pub(super) taxable: Decimal,
    pub(super) australian: Decimal,
    pub(super) stated: [Decimal; 2],
    /// The taxable wages the rate applies to: Queensland's s 29 applies it to
    /// the wages less the deduction outside any formula, so their cents stay.
    pub(super) taxed: Decimal,
    /// Whether the shared deduction is an amount of its own (Vic Sch 1 cll 5
    /// and 7A, Qld ss 29 and 33), not a term of the tax formula.
    pub(super) whole_deduction: bool,
    /// Whether `australian` is the stated total without its cents.
    pub(super) in_total: bool,
}

impl Wages {
    /// The stated wages; a formula takes the taxable and the interstate wages
    /// apart, so the cents of each are dropped apart.
    pub(super) fn of(place: &str, taxable: Decimal, australian: Decimal) -> Result<Wages> {
        let in_state = in_formula(place, &taxable)?;
        let in_all = match cents_clause(place) {
            Some(_) => in_state.add(&floor(&australian.sub(&taxable)?)?)?,
            None => australian.clone(),
        };
        let taxed = if place == "qld" { &taxable } else { &in_state };
        Ok(Wages {
            taxed: taxed.clone(),
            australian: in_all,
            taxable: in_state,
            stated: [taxable, australian],
            whole_deduction: matches!(place, "vic" | "qld"),
            in_total: false,
        })
    }

    /// The wages with the Australian wages taken as 1 total, whose cents are
    /// dropped once, as D in Qld s 43I is.
    pub(super) fn in_total(&self) -> Result<Wages> {
        Ok(Wages {
            australian: floor(&self.stated[1])?,
            in_total: true,
            ..self.clone()
        })
    }

    /// A step for each of the wages whose cents `place`'s Act drops.
    pub(super) fn dropped(&self, place: &str) -> Result<Vec<Step>> {
        let Some(clause) = cents_clause(place) else {
            return Ok(Vec::new());
        };
        let [taxable, australian] = &self.stated;
        let mut steps = Vec::new();
        if !self.taxable.equals(taxable)? {
            let value = self.taxable.clone();
            let formula = "floor(taxable_wages)";
            steps.push(step(
                "whole_taxable_wages",
                clause,
                formula,
                &[taxable],
                value,
            ));
        }
        if !self.australian.equals(australian)? {
            steps.push(step(
                "whole_australian_wages",
                clause,
                "floor(taxable_wages) + floor(australian_wages - taxable_wages)",
                &[taxable, australian, taxable],
                self.australian.clone(),
            ));
        }
        Ok(steps)
    }

    /// max(0, australian_wages - threshold).
    pub(super) fn above(&self, threshold: &Decimal) -> Result<Decimal> {
        Ok(py_max(int(0), self.australian.sub(threshold)?)?)
    }
}
