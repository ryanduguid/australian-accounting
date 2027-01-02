// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use super::*;

pub(super) const CAPITAL_GAINS: Worksheet = worksheet! {
    "capital-gains" => capital_gains(
        other_gains: Dec, discount_gains: Dec, current_losses: Dec, prior_losses: Dec,
        scope_confirmed, year,
    )
};

pub(super) const MAIN_RESIDENCE: Worksheet = worksheet! {
    "main-residence" => main_residence(
        capital_gain: Dec, capital_loss: Dec, market_value_basis, ownership_start,
        ownership_end, lived_periods: Json, income_use_periods: Json,
        absence_choice_periods: Json, new_home_acquired: Json, year, scope_confirmed,
    )
};

pub(super) const BORROWING_EXPENSES: Worksheet = Worksheet {
    name: "borrowing-expenses",
    params: args![
        borrowing_expenses: Dec, other_borrowing_expenses_in_year: Dec, income_use: Dec,
        loan_start, loan_term_end: Json, repaid_on: Json, section_26_50_applies, year,
        scope_confirmed,
    ],
    run: |sheet, v| {
        let a = sheet.arguments(v)?;
        let loan = engine::LoanDates {
            start: &a[3],
            term_end: &a[4],
            repaid_on: &a[5],
        };
        engine::borrowing_expenses(&a[0], &a[1], &a[2], loan, &a[6], &a[7], &a[8])
            .map_err(engine_error)
    },
};

pub(super) const BORROWING_EXPENSES_SCHEDULE: Worksheet = Worksheet {
    name: "borrowing-expenses-schedule",
    params: args![loans: Json, year, scope_confirmed],
    run: |sheet, v| {
        let a = sheet.arguments(v)?;
        // Optional: the income-producing share of borrowing expenses on
        // loans not listed, by income year.
        let other = optional(v, "other_borrowing_expenses", Json)?;
        engine::borrowing_expenses_schedule(&a[0], other.as_ref(), &a[1], &a[2])
            .map_err(engine_error)
    },
};

pub(super) const HIRE_PURCHASE_SCHEDULE: Worksheet = worksheet! {
    annual "hire-purchase-schedule" => hire_purchase_schedule(HirePurchaseArgs) {
        amount_financed: Dec, balloon: Dec, timing, start_date,
    }
    // Optional: the level regime's instalment, their number and
    // frequency, or segments in their place; a deposit, trade-in,
    // the days they were paid or credited, payout and GST facts.
    optional {
        instalment: Dec, deposit: Dec, trade_in: Dec, instalments, frequency, deposit_date,
        trade_in_date, segments: Json, payout: Json, gst: Json,
    }
};

pub(super) const CHATTEL_MORTGAGE_SCHEDULE: Worksheet = worksheet! {
    annual "chattel-mortgage-schedule" => chattel_mortgage_schedule(ChattelMortgageArgs) {
        amount_financed: Dec, instalments, balloon: Dec, timing, start_date,
    }
    // Optional: the instalment or the annual rate (one of them), the
    // frequency, a deposit, trade-in, the days they were paid or
    // credited, GST facts, a substituted accounting period, fees,
    // stamp duty and the Division 40 cost.
    optional {
        frequency, deposit_date, trade_in_date, gst: Json,
        substituted_accounting_period: Json, instalment: Dec, annual_rate: Dec, deposit: Dec,
        trade_in: Dec, fees: Json, stamp_duty: Json, division_40_cost: Json,
    }
};

pub(super) const LOAN_TRANSACTIONS: Worksheet = worksheet! {
    annual "loan-transactions" => loan_transactions(LoanTransactionsArgs) {
        opening_balance: Dec, annual_rate: Dec, start_date, end_date, transactions: Json,
    }
    // Optional: the dated rate changes.
    optional {
        rate_changes: Json,
    }
};

pub(super) const BUSINESS_CAPITAL_EXPENDITURE: Worksheet = worksheet! {
    "business-capital-expenditure" => business_capital_expenditure(
        items: Json, year, scope_confirmed,
    )
};

pub(super) const CGT_PARCELS: Worksheet = worksheet! {
    annual "cgt-parcels" => cgt_parcels(CgtParcelsArgs) {
        entity, identification, parcels: Json, disposals: Json,
        other_discount_capital_gains: Dec, other_capital_gains: Dec,
        other_capital_losses: Dec, prior_net_capital_losses: Dec,
    }
};

pub(super) const CGT_CRYPTO: Worksheet = worksheet! {
    annual "cgt-crypto" => cgt_crypto(CgtParcelsArgs) {
        entity, identification, parcels: Json, disposals: Json,
        other_discount_capital_gains: Dec, other_capital_gains: Dec,
        other_capital_losses: Dec, prior_net_capital_losses: Dec,
    }
};

pub(super) const CGT_ROLLOVER: Worksheet = worksheet! {
    annual "cgt-rollover" => cgt_rollover(CgtRolloverArgs) {
        rollover, facts: Json,
    }
};

pub(super) const CGT_COST_BASE_ADJUSTMENTS: Worksheet = worksheet! {
    annual "cgt-cost-base-adjustments" => cgt_cost_base_adjustments(CgtCostBaseArgs) {
        entity, parcels: Json, events: Json,
    }
};

pub(super) const BALANCING_ADJUSTMENT: Worksheet = Worksheet {
    name: "balancing-adjustment",
    params: args![
        cost: Dec, termination_value: Dec, asset, years: Json, year, scope_confirmed,
    ],
    run: |sheet, v| {
        let a = sheet.arguments(v)?;
        // Optional: a car's s 40-325 facts, or null; refused for any other asset.
        let car_limit = optional(v, "car_limit", Json)?;
        engine::balancing_adjustment(&a[0], &a[1], &a[2], &a[3], car_limit.as_ref(), &a[4], &a[5])
            .map_err(engine_error)
    },
};

pub(super) const TRADE_IN: Worksheet = worksheet! {
    annual "trade-in" => trade_in(TradeInArgs) {
        cost: Dec, asset, years: Json, trade_in_allowance: Dec, trade_in_taxable,
        replacement_price: Dec, replacement_asset, replacement_creditable_acquisition,
        arms_length, involuntary_disposal,
    }
    // Optional: a car's s 40-325 facts, the traded-in asset's input
    // tax credits for a taxable trade-in, a passenger car's luxury car
    // tax and a creditable acquisition's creditable purpose.
    optional {
        car_limit: Json, adjusted_input_tax_credit: Dec, full_input_tax_credit: Dec,
        replacement_luxury_car_tax: Dec, creditable_purpose: Dec,
    }
};

pub(super) const DEPRECIATION: Worksheet = Worksheet {
    name: "depreciation",
    params: args![
        cost: Dec, effective_life: Dec, days, taxable_use: Dec, method, scope_confirmed, year,
    ],
    run: |sheet, v| {
        let a = sheet.arguments(v)?;
        // Optional: present only for an income year after the asset's start time.
        let key = "opening_adjustable_value";
        let opening = match v.get(key) {
            None => None,
            Some(_) => Some(argument(v, key, Dec)?),
        };
        engine::depreciation(
            &a[0],
            &a[1],
            &a[2],
            &a[3],
            &a[4],
            &a[5],
            &a[6],
            opening.as_ref(),
        )
        .map_err(engine_error)
    },
};

pub(super) const DEPRECIATION_LOW_VALUE_POOL: Worksheet = worksheet! {
    "depreciation-low-value-pool" => depreciation_low_value_pool(
        previous_closing_pool_balance: Dec, low_cost_assets: Dec, low_value_assets: Dec,
        second_element_costs: Dec, termination_values: Dec, year, scope_confirmed,
    )
};

pub(super) const DEPRECIATION_SMALL_BUSINESS_POOL: Worksheet = worksheet! {
    "depreciation-small-business-pool" => depreciation_small_business_pool(
        opening_pool_balance: Dec, additions: Dec, cost_additions: Dec,
        termination_values: Dec, year, scope_confirmed,
    )
};

pub(super) const CAPITAL_WORKS: Worksheet = worksheet! {
    "capital-works" => capital_works(
        construction_expenditure: Dec, construction_start, four_percent_manner, days_used,
        taxable_use: Dec, undeducted_construction_expenditure: Dec, year, scope_confirmed,
    )
};

pub(super) const INSTANT_ASSET_WRITE_OFF: Worksheet = worksheet! {
    "instant-asset-write-off" => instant_asset_write_off(
        entity, acquired, first_used, cost: Dec, taxable_use: Dec, year, scope_confirmed,
    )
};

pub(super) const RENTAL_PROPERTY: Worksheet = worksheet! {
    annual "rental-property" => rental_property(RentalPropertyArgs) {
        ownership_share: Dec, acquired, disposed: Json, days_available, section_26_50_applies,
        income: Json, expenses: Json, rental_only_expenses: Json, loans: Json,
        borrowing_loans: Json, capital_works: Json, depreciating_assets: Json,
    }
    // Optional: other taxable income, for the effect on tax.
    optional {
        other_taxable_income: Dec,
    }
};

pub(super) const SB_CGT_CONCESSIONS: Worksheet = Worksheet {
    name: "sb-cgt-concessions",
    params: args![
        entity, share_or_trust_interest, acquired, event_date, partnership_asset,
        passively_held, business, previous_year_turnover: Dec, year_before_turnover: Dec,
        likely_turnover: Dec, year_turnover: Dec, net_asset_value: Dec, active_days,
        business_ceased, date_of_birth, retirement, permanently_incapacitated,
        last_rollover_event, earnout_latest_due, year, scope_confirmed,
    ],
    run: |sheet, v| {
        let a = sheet.arguments(v)?;
        // Optional: the facts only some answers call for.
        let given = optional_array(engine::SB_CGT_OPTIONAL, |key| {
            let kind = if key == "retirement_exemption_used" {
                Dec
            } else {
                Raw
            };
            optional(v, key, kind)
        })?;
        engine::sb_cgt_concessions(&engine::SbCgtConcessionsArgs {
            entity: &a[0],
            share_or_trust_interest: &a[1],
            acquired: &a[2],
            event_date: &a[3],
            partnership_asset: &a[4],
            passively_held: &a[5],
            business: &a[6],
            previous_year_turnover: &a[7],
            year_before_turnover: &a[8],
            likely_turnover: &a[9],
            year_turnover: &a[10],
            net_asset_value: &a[11],
            active_days: &a[12],
            business_ceased: &a[13],
            date_of_birth: &a[14],
            retirement: &a[15],
            permanently_incapacitated: &a[16],
            last_rollover_event: &a[17],
            earnout_latest_due: &a[18],
            year: &a[19],
            scope_confirmed: &a[20],
            optional: given.each_ref().map(Option::as_ref),
        })
        .map_err(engine_error)
    },
};
