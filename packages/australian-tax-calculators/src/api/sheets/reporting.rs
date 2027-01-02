// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use super::*;

/// `thin-capitalisation`'s optional inputs: those of tax EBITDA, the group
/// ratio test, the assets threshold and the carry-forward.
const THIN_CAPITALISATION_OPTIONAL: [(&str, Kind); 50] = [
    ("interest_and_equivalent_income", Dec),
    ("taxable_income", Dec),
    ("franking_credits", Dec),
    ("associate_dividends", Dec),
    ("rd_notional_deductions", Dec),
    ("division_40_43_deductions", Dec),
    ("forestry_deductions", Dec),
    ("section_70_120_deductions", Dec),
    ("excess_tax_ebitda_amount", Dec),
    ("frt_disallowed_amounts", Json),
    ("gr_group_net_third_party_interest_expense", Dec),
    ("gr_group_net_profit", Dec),
    ("gr_group_adjusted_net_third_party_interest_expense", Dec),
    ("gr_group_depreciation_and_amortisation", Dec),
    ("gr_group_negative_member_ebitda", Json),
    ("average_australian_assets", Dec),
    ("average_total_assets", Dec),
    ("whole_year", Raw),
    ("inward_investment_vehicle", Raw),
    ("foreign_controlled_australian_entity", Raw),
    ("average_debt_capital", Dec),
    ("average_associate_entity_debt", Dec),
    ("average_pe_associate_entity_debt", Dec),
    ("average_controlled_foreign_entity_debt", Dec),
    ("average_borrowed_securities_amount", Dec),
    ("average_cost_free_debt_capital", Dec),
    ("average_assets", Dec),
    ("average_excluded_equity_interests", Dec),
    ("average_associate_entity_equity", Dec),
    ("average_controlled_foreign_entity_equity", Dec),
    ("average_non_debt_liabilities", Dec),
    ("average_zero_capital_amount", Dec),
    ("average_associate_entity_excess_amount", Dec),
    ("average_on_lent_amount", Dec),
    ("average_worldwide_debt", Dec),
    ("average_worldwide_equity", Dec),
    ("statement_worldwide_debt", Dec),
    ("statement_worldwide_equity", Dec),
    ("statement_worldwide_assets", Dec),
    ("statement_average_australian_assets", Dec),
    ("audited_consolidated_statements", Raw),
    ("average_adi_equity_capital", Dec),
    ("average_interest_free_pe_loans", Dec),
    ("average_risk_weighted_assets", Dec),
    ("average_tier_1_prudential_capital_deductions", Dec),
    ("worldwide_capital_risk_weighted_assets", Dec),
    (
        "worldwide_capital_tier_1_prudential_capital_deductions",
        Dec,
    ),
    ("group_average_tier_1_capital", Dec),
    ("group_average_risk_weighted_assets", Dec),
    ("arm_length_capital_amount", Dec),
];

pub(super) const DEFERRED_REVENUE: Worksheet = worksheet! {
    annual "deferred-revenue" => deferred_revenue(DeferredRevenueArgs) {
        contract_amount: Dec, start, end, pattern, period_ends: Json, billed: Json,
        received: Json, variable_consideration, significant_financing_component,
        estimate_changed,
    }
    // Optional: the milestones, taken only with pattern milestones.
    optional {
        milestones: Json,
    }
};

pub(super) const WIP_LOCKUP: Worksheet = worksheet! {
    annual "wip-lockup" => wip_lockup(WipLockupArgs) {
        entries: Json, as_at, fee_revenue: Dec, receivables: Dec, billings: Dec,
    }
    // Optional: the ageing buckets and the days the flows cover.
    optional {
        bucket_days: Json, days,
    }
};

pub(super) const BREAK_EVEN: Worksheet = worksheet! {
    annual "break-even" => break_even(BreakEvenArgs) {
        fixed_costs: Dec, price: Dec, variable_cost: Dec,
    }
};

pub(super) const CASH_FORECAST: Worksheet = worksheet! {
    annual "cash-forecast" => cash_forecast(CashForecastArgs) {
        opening: Dec, buffer: Dec, weeks: Json,
    }
    // Optional: one receipt moved later, and week 1's first day.
    optional {
        delayed_receipt: Json, start_date,
    }
};

pub(super) const HOURLY_RATE: Worksheet = worksheet! {
    annual "hourly-rate" => hourly_rate(HourlyRateArgs) {
        annual_costs: Dec, target_profit: Dec, billable_hours: Dec,
    }
};

pub(super) const FIXED_FEE: Worksheet = worksheet! {
    annual "fixed-fee" => fixed_fee(FixedFeeArgs) {
        hours: Dec, rate: Dec, margin_percent: Dec, round_to, add_gst, instalments,
    }
};

pub(super) const STAFF_COST: Worksheet = worksheet! {
    annual "staff-cost" => staff_cost(StaffCostArgs) {
        wages: Dec, other_costs: Dec,
    }
    // Optional: the super paid or its base, and the stated on-cost rates.
    optional {
        super_amount: Dec, super_base: Dec, payroll_tax_rate: Dec,
        workers_compensation_rate: Dec,
    }
};

pub(super) const LESSEE_LEASE: Worksheet = worksheet! {
    annual "lessee-lease" => lessee_lease(LesseeLeaseArgs) {
        payment: Dec, payments, frequency, timing, discount_rate: Dec, commencement,
        ownership_transfers, remeasurement,
    }
    // Optional: the residual, the amounts at commencement, the useful
    // life and a purchase option; each amount absent is nil.
    optional {
        residual: Dec, prepaid: Dec, incentives: Dec, initial_direct_costs: Dec,
        restoration: Dec, useful_life_months, purchase_option,
    }
};

pub(super) const LEASE_REMEASUREMENT: Worksheet = worksheet! {
    annual "lease-remeasurement" => lease_remeasurement(LeaseRemeasurementArgs) {
        payment: Dec, payments, frequency, timing, discount_rate: Dec, commencement,
        ownership_transfers, review_period, basis, floating_rate_or_modification,
    } optional {
        base_index: Dec, current_index: Dec, change_rate: Dec, revised_payment: Dec,
        residual: Dec, prepaid: Dec, incentives: Dec, initial_direct_costs: Dec,
        restoration: Dec, useful_life_months, purchase_option,
    }
};

pub(super) const CPI_INDEXATION: Worksheet = worksheet! {
    annual "cpi-indexation" => cpi_indexation(CpiIndexationArgs) {
        mode,
    } optional {
        current_indices: Json, base_indices: Json, base_amount: Dec, floor_at_one,
        rounding_multiple: Dec, rounding_mode, amount: Dec, base_index: Dec,
        target_index: Dec, series: Json, base_position, target_base: Dec, nominal_rate: Dec,
        real_rate: Dec, inflation_rate: Dec,
    }
};

pub(super) const IMPAIRMENT_TEST: Worksheet = worksheet! {
    annual "impairment-test" => impairment_test(ImpairmentTestArgs) {
        cash_flows: Json, discount_rate: Dec, assets: Json, revalued,
        non_controlling_interest,
    }
    // Optional: the terminal value, and fair value less costs of
    // disposal where it can be measured.
    optional {
        terminal_value: Dec, fair_value_less_costs_of_disposal: Dec,
    }
};

pub(super) const CONSOLIDATION_ELIMINATIONS: Worksheet = worksheet! {
    annual "consolidation-eliminations" => consolidation_eliminations(ConsolidationEliminationsArgs) {
        parent: Json, subsidiaries: Json, intra_group_balances: Json,
        intra_group_transactions: Json, unrealised_profits: Json, tax_rate: Dec,
        acquired_in_period, fair_value_adjustments, previously_held_interest,
        ownership_changed, intra_group_dividends,
    }
};

pub(super) const TOFA_ACCRUALS: Worksheet = worksheet! {
    annual "tofa-accruals" => tofa_accruals(TofaAccrualsArgs) {
        start, end, interval_months, financial_benefits: Json, method,
        approximation_confirmed, accruals_chosen, entity_type, qualifying_security,
        threshold_failed_earlier, division_230_election, elections: Json,
    }
    // Optional: the s 230-455 figures, which an individual omits.
    optional {
        aggregated_turnover: Dec, assets: Dec, financial_assets: Dec,
    }
};

pub(super) const THIN_CAPITALISATION: Worksheet = Worksheet {
    name: "thin-capitalisation",
    params: args![
        test, entity_class, plantation_forestry_entity, special_purpose_entity,
        outward_investor_only, associate_inclusive_debt_deductions: Dec,
        debt_deductions: Json, year, scope_confirmed,
    ],
    run: |sheet, v| {
        let a = sheet.arguments(v)?;
        // Optional: the inputs each test, exemption or carry-forward uses.
        let mut given = Vec::new();
        for (key, kind) in THIN_CAPITALISATION_OPTIONAL {
            if let Some(arg) = optional(v, key, kind)? {
                given.push((key, arg));
            }
        }
        engine::thin_capitalisation(&engine::ThinCapitalisationArgs {
            test: &a[0],
            entity_class: &a[1],
            plantation_forestry_entity: &a[2],
            special_purpose_entity: &a[3],
            outward_investor_only: &a[4],
            associate_inclusive_debt_deductions: &a[5],
            debt_deductions: &a[6],
            year: &a[7],
            scope_confirmed: &a[8],
            given: &given,
        })
        .map_err(engine_error)
    },
};

pub(super) const DEBT_FORGIVENESS: Worksheet = worksheet! {
    annual "debt-forgiveness" => debt_forgiveness(DebtForgivenessArgs) {
        debts: Json, tax_losses: Json, net_capital_losses: Json, expenditures: Json,
        cost_bases: Json, partnership, attributable_income,
    }
};

pub(super) const LEAVE_PROVISIONS: Worksheet = worksheet! {
    annual "leave-provisions" => leave_provisions(LeaveProvisionsArgs) {
        lines: Json, defined_benefit_plan, plan_assets,
    }
};

pub(super) const LONG_SERVICE_LEAVE: Worksheet = worksheet! {
    annual "long-service-leave" => long_service_leave(LongServiceLeaveArgs) {
        jurisdiction, start, end, excluded_days, leave_taken: Dec, status, weekly_pay: Dec,
    }
    // Optional: why employment ends, and the hours a week for the hours.
    optional {
        reason, hours_per_week: Dec,
    }
};

pub(super) const DEFERRED_TAX: Worksheet = worksheet! {
    annual "deferred-tax" => deferred_tax(DeferredTaxArgs) {
        items: Json, unused_tax_losses: Dec, opening_unused_tax_losses: Dec,
        unrecognised_deductible: Dec, opening_unrecognised_deductible: Dec,
        unrecognised_used: Dec, accounting_profit: Dec, non_deductible_expenses: Dec,
        non_assessable_income: Dec, taxable_income: Dec, tax_offsets: Dec, base_rate_entity,
        expected_rate, opening_expected_rate, business_combination, uncertain_tax_treatment,
        tax_consolidated_group, outside_profit_or_loss,
    }
};

pub(super) const BOOK_TO_TAX: Worksheet = worksheet! {
    annual "book-to-tax" => book_to_tax(BookToTaxArgs) {
        accounting_profit: Dec, adjustments: Json, net_exempt_income: Dec,
        opening_tax_losses: Dec, tax_losses_deducted: Dec, loss_carry_back,
        excess_franking_offsets, subdivision_165_b, tax_consolidated_group,
    }
};

pub(super) const FOREIGN_INCOME_CONVERSION: Worksheet = worksheet! {
    "foreign-income-conversion" => foreign_income_conversion(
        items: Json, year, scope_confirmed,
    )
};
