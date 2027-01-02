// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use super::*;

/// The FBT benefit worksheets' positional parameters. Their other inputs depend
/// on the method, so [`benefit_inputs`] passes them by name.
const FBT_YEAR_ARGS: &[(&str, Kind); 2] = &[("year_ended", Raw), ("scope_confirmed", Raw)];
const FBT_METHOD_ARGS: &[(&str, Kind); 3] = &[
    ("method", Raw),
    ("year_ended", Raw),
    ("scope_confirmed", Raw),
];

pub(super) const FBT: Worksheet = worksheet! {
    "fbt" => fbt(
        type_one_value: Dec, type_two_value: Dec, year_ended, scope_confirmed,
    )
};

pub(super) const FBT_CAR_STATUTORY: Worksheet = Worksheet {
    name: "fbt-car-statutory",
    params: args![
        cost_price: Dec, later_accessories: Dec, one_third_reduction, days_available,
        employee_contribution: Dec, electric_car_exempt, year_ended, scope_confirmed,
    ],
    run: |sheet, v| {
        let a = sheet.arguments(v)?;
        let first_use = optional(v, "first_use_date", Raw)?;
        engine::fbt_car_statutory(
            &a[0],
            &a[1],
            &a[2],
            &a[3],
            &a[4],
            &a[5],
            &a[6],
            &a[7],
            first_use.as_ref(),
        )
        .map_err(engine_error)
    },
};

pub(super) const FBT_CAR_OPERATING_COST: Worksheet = Worksheet {
    name: "fbt-car-operating-cost",
    params: args![
        running_costs: Dec, lease_charges: Dec, depreciated_value: Dec,
        effective_life_years: Dec, days_held, business_use: Dec, employee_contribution: Dec,
        statutory_formula_taxable_value: Dec, electric_car_exempt, year_ended,
        scope_confirmed,
    ],
    run: |sheet, v| {
        let a = sheet.arguments(v)?;
        let first_use = optional(v, "first_use_date", Raw)?;
        engine::fbt_car_operating_cost(
            &a[0],
            &a[1],
            &a[2],
            &a[3],
            &a[4],
            &a[5],
            &a[6],
            &a[7],
            &a[8],
            &a[9],
            &a[10],
            first_use.as_ref(),
        )
        .map_err(engine_error)
    },
};

pub(super) const FBT_INSTALMENT: Worksheet = Worksheet {
    name: "fbt-instalment",
    params: args![quarter, year_ended, scope_confirmed],
    run: |sheet, v| {
        let a = sheet.arguments(v)?;
        // Optional: F1, or the variation's facts.
        let given = optional_array(engine::FBT_INSTALMENT_OPTIONAL, |key| {
            let kind = if key == "reason_code" { Raw } else { Dec };
            optional(v, key, kind)
        })?;
        engine::fbt_instalment(&engine::FbtInstalmentArgs {
            quarter: &a[0],
            year_ended: &a[1],
            scope_confirmed: &a[2],
            optional: given.each_ref().map(Option::as_ref),
        })
        .map_err(engine_error)
    },
};

pub(super) const FBT_EV_EXEMPTION_CHECK: Worksheet = Worksheet {
    name: "fbt-ev-exemption-check",
    params: args![
        vehicle, car, current_employee, first_held_and_used, first_retail_sale,
        luxury_car_tax_value: Dec, luxury_car_tax_on_other_supply, year_ended,
        scope_confirmed,
    ],
    run: |sheet, v| {
        let a = sheet.arguments(v)?;
        // Optional: a plug-in hybrid's transitional facts.
        let [before, new, exempt] = [
            "commitment_before_1_april_2025",
            "new_commitment_from_1_april_2025",
            "exempt_benefit_before_1_april_2025",
        ]
        .map(|key| optional(v, key, Raw));
        let hybrid = [before?, new?, exempt?];
        engine::fbt_ev_exemption_check(&engine::EvExemptionArgs {
            vehicle: &a[0],
            car: &a[1],
            current_employee: &a[2],
            first_held_and_used: &a[3],
            first_retail_sale: &a[4],
            luxury_car_tax_value: &a[5],
            luxury_car_tax_on_other_supply: &a[6],
            hybrid: hybrid.each_ref().map(Option::as_ref),
            year_ended: &a[7],
            scope_confirmed: &a[8],
        })
        .map_err(engine_error)
    },
};

pub(super) const FBT_LOAN: Worksheet = Worksheet {
    name: "fbt-loan",
    params: FBT_YEAR_ARGS,
    run: |_, v| by_year(v, engine::fbt_loan),
};

pub(super) const FBT_MEAL_ENTERTAINMENT: Worksheet = Worksheet {
    name: "fbt-meal-entertainment",
    params: FBT_METHOD_ARGS,
    run: |_, v| with_method(v, engine::fbt_meal_entertainment),
};

pub(super) const FBT_CAR_PARKING: Worksheet = Worksheet {
    name: "fbt-car-parking",
    params: FBT_METHOD_ARGS,
    run: |_, v| with_method(v, engine::fbt_car_parking),
};

pub(super) const FBT_DEBT_WAIVER: Worksheet = Worksheet {
    name: "fbt-debt-waiver",
    params: FBT_YEAR_ARGS,
    run: |_, v| by_year(v, engine::fbt_debt_waiver),
};

pub(super) const FBT_EXPENSE_PAYMENT: Worksheet = Worksheet {
    name: "fbt-expense-payment",
    params: FBT_METHOD_ARGS,
    run: |_, v| with_method(v, engine::fbt_expense_payment),
};

pub(super) const FBT_PROPERTY: Worksheet = Worksheet {
    name: "fbt-property",
    params: FBT_METHOD_ARGS,
    run: |_, v| with_method(v, engine::fbt_property),
};

pub(super) const FBT_RESIDUAL: Worksheet = Worksheet {
    name: "fbt-residual",
    params: FBT_METHOD_ARGS,
    run: |_, v| with_method(v, engine::fbt_residual),
};

pub(super) const FBT_HOUSING: Worksheet = Worksheet {
    name: "fbt-housing",
    params: FBT_METHOD_ARGS,
    run: |_, v| with_method(v, engine::fbt_housing),
};

pub(super) const FBT_LAFHA: Worksheet = Worksheet {
    name: "fbt-lafha",
    params: FBT_METHOD_ARGS,
    run: |_, v| with_method(v, engine::fbt_lafha),
};

pub(super) const FBT_BOARD: Worksheet = Worksheet {
    name: "fbt-board",
    params: FBT_YEAR_ARGS,
    run: |_, v| by_year(v, engine::fbt_board),
};

pub(super) const FBT_TAX_EXEMPT_BODY_ENTERTAINMENT: Worksheet = Worksheet {
    name: "fbt-tax-exempt-body-entertainment",
    params: FBT_METHOD_ARGS,
    run: |_, v| with_method(v, engine::fbt_tax_exempt_body_entertainment),
};

pub(super) const FBT_MEAL_ENTERTAINMENT_REGISTER: Worksheet = Worksheet {
    name: "fbt-meal-entertainment-register",
    params: args![
        register_start, register_end, entries: Json, year_ended, scope_confirmed,
    ],
    run: |sheet, v| {
        let a = sheet.arguments(v)?;
        // Optional: each earlier year's expenses, for the 20% rule in a
        // later year of the register's validity.
        let earlier = optional(v, "register_years_expenditure", Json)?;
        engine::fbt_meal_entertainment_register(&a[0], &a[1], &a[2], &a[3], &a[4], earlier.as_ref())
            .map_err(engine_error)
    },
};

pub(super) const FBT_MINOR_BENEFIT_CHECK: Worksheet = Worksheet {
    name: "fbt-minor-benefit-check",
    params: args![
        category, notional_taxable_value: Dec, salary_sacrifice, frequency,
        similar_benefits_substantial, other_associated_benefits_substantial,
        valuation_difficult, unexpected_event, reward_for_services, year_ended,
        scope_confirmed,
    ],
    run: |sheet, v| {
        let a = sheet.arguments(v)?;
        // Optional: the facts each category's exclusion needs.
        let [in_house, exception, fifty] =
            ["in_house", "tax_exempt_body_exception", "fifty_fifty_split"]
                .map(|key| optional(v, key, Raw));
        let [in_house, exception, fifty] = [in_house?, exception?, fifty?];
        engine::fbt_minor_benefit_check(&engine::MinorBenefitArgs {
            category: &a[0],
            notional_taxable_value: &a[1],
            salary_sacrifice: &a[2],
            frequency: &a[3],
            similar_benefits_substantial: &a[4],
            other_associated_benefits_substantial: &a[5],
            valuation_difficult: &a[6],
            unexpected_event: &a[7],
            reward_for_services: &a[8],
            in_house: in_house.as_ref(),
            tax_exempt_body_exception: exception.as_ref(),
            fifty_fifty_split: fifty.as_ref(),
            year_ended: &a[9],
            scope_confirmed: &a[10],
        })
        .map_err(engine_error)
    },
};

pub(super) const FBT_ENTERTAINMENT_CLASSIFIER: Worksheet = Worksheet {
    name: "fbt-entertainment-classifier",
    params: args![lines: Json, income_tax_exempt, year_ended, scope_confirmed],
    run: |sheet, v| {
        let a = sheet.arguments(v)?;
        // Optional: the meal entertainment method, required only when a
        // line is meal entertainment, and the 12 week register's income
        // tax register percentage.
        let method = optional(v, "method", Raw)?;
        let register = optional(v, "income_tax_register_percentage", Dec)?;
        engine::fbt_entertainment_classifier(
            &a[0],
            &a[1],
            &a[2],
            &a[3],
            method.as_ref(),
            register.as_ref(),
        )
        .map_err(engine_error)
    },
};

type Benefits = [(String, Arg)];

fn by_year(
    v: &Value,
    calculate: fn(&Benefits, &Arg, &Arg) -> engine::Result<Value>,
) -> Result<Value> {
    let [year, confirmed] = &required(v, FBT_YEAR_ARGS)?;
    calculate(&benefit_inputs(v, FBT_YEAR_ARGS)?, year, confirmed).map_err(engine_error)
}

fn with_method(
    v: &Value,
    calculate: fn(&Arg, &Benefits, &Arg, &Arg) -> engine::Result<Value>,
) -> Result<Value> {
    let [method, year, confirmed] = &required(v, FBT_METHOD_ARGS)?;
    calculate(
        method,
        &benefit_inputs(v, FBT_METHOD_ARGS)?,
        year,
        confirmed,
    )
    .map_err(engine_error)
}
