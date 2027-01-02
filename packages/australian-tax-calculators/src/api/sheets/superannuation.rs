// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use super::*;

pub(super) const DEFINED_BENEFIT_INCOME_CAP: Worksheet = worksheet! {
    annual "defined-benefit-income-cap" => defined_benefit_income_cap(DefinedBenefitIncomeCapArgs) {
        tax_free_and_taxed: Dec, untaxed: Dec, other_defined_benefit_income: Dec,
    }
    // Optional: the first day in the year the concessional treatment applied.
    optional {
        first_day,
    }
};

pub(super) const SUPER_CRYSTALLISATION: Worksheet = worksheet! {
    annual "super-crystallisation" => super_crystallisation(SuperCrystallisationArgs) {
        eligible_service_start, interest_value: Dec, concessional_component: Dec,
        post_june_1994_invalidity_component: Dec, cgt_exempt_component: Dec,
        undeducted_contributions: Dec, untaxed_source, income_stream_before_july_2007,
    }
};

pub(super) const DASP_TAX: Worksheet = worksheet! {
    annual "dasp-tax" => dasp_tax(DaspTaxArgs) {
        tax_free_component: Dec, taxed_element: Dec, untaxed_element: Dec,
        working_holiday_maker_contributions, unclaimed_money_rollover,
    }
};

pub(super) const SUPER_WITHHOLDING: Worksheet = Worksheet {
    name: "super-withholding",
    params: args![
        benefit: Dec, interest_value: Dec, interest_tax_free_component: Dec,
        untaxed_element: Dec, recipient, payment_date, tfn_provided, foreign_resident, year,
        scope_confirmed,
    ],
    run: super_benefit,
};

pub(super) const SUPER_BENEFIT_TAX: Worksheet = Worksheet {
    name: "super-benefit-tax",
    params: args![
        benefit: Dec, interest_value: Dec, interest_tax_free_component: Dec,
        untaxed_element: Dec, recipient, payment_date, year, scope_confirmed,
    ],
    run: super_benefit,
};

pub(super) const QUARTERLY_SG: Worksheet = worksheet! {
    "quarterly-sg" => quarterly_sg(
        ordinary_time_earnings: Dec, qualifying_contributions: Dec, year, quarter,
        scope_confirmed,
    )
};

pub(super) const DIVISION_293: Worksheet = worksheet! {
    "division-293" => division_293(
        division_293_income: Dec, low_tax_contributions: Dec, year, scope_confirmed,
    )
};

pub(super) const DIVISION_296: Worksheet = Worksheet {
    name: "division-296",
    params: args![
        total_super_balance_end_of_year: Dec, total_super_earnings: Dec, child_recipient,
        structured_settlement_contribution, died_in_year, year, scope_confirmed,
    ],
    run: |sheet, v| {
        let a = sheet.arguments(v)?;
        engine::division_296(&a[0], &a[1], [&a[2], &a[3], &a[4]], &a[5], &a[6])
            .map_err(engine_error)
    },
};

pub(super) const TERMINATION_PAYMENT: Worksheet = worksheet! {
    "termination-payment" => termination_payment(
        redundancy_payment: Dec, completed_years_of_service, excluded_payment: Dec,
        non_excluded_payment: Dec, other_taxable_payments: Dec, date_of_birth, year,
        scope_confirmed,
    )
};

pub(super) const ETP_TAX_FREE_COMPONENT: Worksheet = worksheet! {
    "etp-tax-free-component" => etp_tax_free_component(
        payment: Dec, employment_start, termination_date, last_retirement_day, ill_health,
        medical_certification, year, scope_confirmed,
    )
};

pub(super) const UNUSED_LEAVE_PAYMENT: Worksheet = Worksheet {
    name: "unused-leave-payment",
    params: args![
        annual_leave: Dec, leave_loading: Dec, long_service_leave: Dec, leave_accrual_start,
        termination_reason, working_holiday_maker, earnings: Dec, pay_period, scale, year,
        scope_confirmed,
    ],
    run: |sheet, v| {
        let a = sheet.arguments(v)?;
        // Optional: the parts accrued before the dates the Act splits leave
        // at, required where leave_accrual_start and the reason make them matter.
        let o = [
            optional(v, "annual_leave_before_18_august_1993", Dec)?,
            optional(v, "leave_loading_before_18_august_1993", Dec)?,
            optional(v, "long_service_leave_before_16_august_1978", Dec)?,
            optional(
                v,
                "long_service_leave_16_august_1978_to_17_august_1993",
                Dec,
            )?,
        ];
        let splits = engine::LeaveSplits {
            annual_leave_before_18_august_1993: o[0].as_ref(),
            leave_loading_before_18_august_1993: o[1].as_ref(),
            long_service_leave_before_16_august_1978: o[2].as_ref(),
            long_service_leave_16_august_1978_to_17_august_1993: o[3].as_ref(),
        };
        // Optional: scale 4's residency, as payg-withholding takes it.
        let foreign = v.get("foreign_resident").map(arg);
        let employee = engine::LeavePayee {
            foreign_resident: foreign.as_ref(),
            working_holiday_maker: &a[5],
            earnings: &a[6],
            pay_period: &a[7],
            scale: &a[8],
        };
        engine::unused_leave_payment(
            [&a[0], &a[1], &a[2]],
            &splits,
            (&a[3], &a[4]),
            &employee,
            &a[9],
            &a[10],
        )
        .map_err(engine_error)
    },
};

pub(super) const CONTRIBUTION_CAPS: Worksheet = Worksheet {
    name: "contribution-caps",
    params: args![
        total_super_balance: Dec, concessional_contributions: Dec,
        unused_concessional_cap: Dec, non_concessional_contributions: Dec, under_75_in_year,
        year, scope_confirmed,
    ],
    run: |sheet, v| {
        let a = sheet.arguments(v)?;
        // Optional: the determination date, downsizer inputs, and 2026-27 transitional relief.
        let date = optional(v, "determination_date", Raw)?;
        let transitional = optional(v, "july_2026_transitional_contributions", Dec)?;
        let given = downsizer_inputs(v)?;
        let downsizer = given.as_ref().map(|a| engine::DownsizerArgs {
            given: a.each_ref(),
        });
        engine::contribution_caps(
            &a[0],
            &a[1],
            &a[2],
            &a[3],
            &a[4],
            &a[5],
            &a[6],
            date.as_ref(),
            downsizer.as_ref(),
            transitional.as_ref(),
        )
        .map_err(engine_error)
    },
};

pub(super) const PENSION_MINIMUM: Worksheet = Worksheet {
    name: "pension-minimum",
    params: args![account_balance: Dec, age, days, year, scope_confirmed],
    run: |sheet, v| {
        let a = sheet.arguments(v)?;
        // Optional: whether the pension is a transition to retirement income stream.
        let ttr = optional(v, "transition_to_retirement", Raw)?;
        engine::pension_minimum(&a[0], &a[1], &a[2], &a[3], &a[4], ttr.as_ref())
            .map_err(engine_error)
    },
};

pub(super) const FHSS: Worksheet = worksheet! {
    annual "fhss" => fhss(FhssArgs) {
        determination_date,
    } optional {
        contributions: Json, determination_requested, personal_deductions: Json,
        determination: Json, amount_requested: Dec, estimated_marginal_rate: Dec,
        commissioner_cannot_estimate,
    }
};

pub(super) const TRANSFER_BALANCE: Worksheet = worksheet! {
    "transfer-balance" => transfer_balance(
        events: Json, to, previously_liable, year, scope_confirmed,
    )
};

pub(super) const EXCESS_CONTRIBUTIONS: Worksheet = Worksheet {
    name: "excess-contributions",
    params: args![question, year, scope_confirmed],
    run: |sheet, v| {
        let a = sheet.arguments(v)?;
        let params = sheet.params;
        let facts: serde_json::Map<String, Value> = v
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(key, _)| !params.iter().any(|(p, _)| p == key))
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect();
        engine::excess_contributions(&a[0], &a[1], &a[2], &facts).map_err(engine_error)
    },
};

pub(super) const SMSF_MEMBER_ALLOCATION: Worksheet = worksheet! {
    annual "smsf-member-allocation" => smsf_member_allocation(SmsfMemberAllocationArgs) {
        accounts: Json, net_earnings: Dec, income_tax: Dec, allocation_method,
    }
};

pub(super) const SMSF_TAX: Worksheet = Worksheet {
    name: "smsf-tax",
    params: args![
        complying_fund, australian_superannuation_fund, assessable_contributions: Dec,
        no_tfn_contributions: Dec, net_non_arms_length_income: Dec,
        general_expense_non_arms_length_income: Dec, segregated_pension_income: Dec,
        unsegregated_income: Dec, segregated_non_current_income: Dec, exempt_proportion: Dec,
        disregarded_small_fund_assets, deductions: Dec, contribution_deductions: Dec,
        non_refundable_offsets: Dec, carry_forward_offsets: Dec, refundable_offsets: Dec,
        eligible_credits: Dec, payg_instalments: Dec, interest_charge: Dec, newly_registered,
        wound_up, year, scope_confirmed,
    ],
    run: |sheet, v| {
        let a = sheet.arguments(v)?;
        let params = sheet.params;
        let named: Vec<(&str, &Arg)> = params.iter().map(|(key, _)| *key).zip(&a).collect();
        engine::smsf_tax(&named).map_err(engine_error)
    },
};

pub(super) const SUPER_PROJECTION: Worksheet = worksheet! {
    annual "super-projection" => super_projection(SuperProjectionArgs) {
        age, balance: Dec, salary: Dec, employer_rate: Dec, salary_sacrifice: Dec,
        after_tax_contributions: Dec, return_rate: Dec, percent_fee: Dec, admin_fee: Dec,
        insurance: Dec, wage_growth: Dec,
    }
    // Optional: the retirement age (the Instrument's 67 by default)
    // and the present value rate (its 3.7% by default).
    optional {
        retirement_age, discount_rate: Dec,
    }
};

pub(super) const GOVERNMENT_SUPER_AMOUNTS: Worksheet = Worksheet {
    name: "government-super-amounts",
    params: args![
        taxable_income: Dec, assessable_fhss_released_amount: Dec,
        family_trust_distribution_amounts: Dec, reportable_fringe_benefits_section_57a: Dec,
        reportable_fringe_benefits_other: Dec, reportable_employer_super_contributions: Dec,
        deductible_personal_super_contributions: Dec, excess_concessional_contributions: Dec,
        net_financial_investment_loss: Dec, net_rental_property_loss: Dec,
        tax_free_government_pensions: Dec, target_foreign_income: Dec,
        exempt_foreign_employment_income: Dec, child_support_paid: Dec,
        assessable_income: Dec, business_deductions: Dec, residency, eligible_income: Dec,
        personal_contributions: Dec, concessional_contributions: Dec, return_lodged, under_71,
        temporary_visa_held, non_concessional_within_cap, total_super_balance_below_cap, year,
        scope_confirmed,
    ],
    run: |sheet, v| {
        let a = sheet.arguments(v)?;
        let params = sheet.params;
        // Optional: the spouse inputs, all or none.
        let spouse = engine::SPOUSE_INPUTS
            .iter()
            .map(|key| {
                let kind = if key.ends_with("_cap") { Raw } else { Dec };
                Ok(optional(v, key, kind)?.map(|arg| (*key, arg)))
            })
            .collect::<Result<Vec<_>>>()?;
        let mut named: Vec<(&str, &Arg)> = params.iter().map(|(key, _)| *key).zip(&a).collect();
        named.extend(spouse.iter().flatten().map(|(key, arg)| (*key, arg)));
        engine::government_super_amounts(&named).map_err(engine_error)
    },
};

fn super_benefit(sheet: &Worksheet, v: &Value) -> Result<Value> {
    let a = sheet.arguments(v)?;
    let command = sheet.name;
    // Optional: the facts only a member benefit, or only some, call
    // for; super-withholding takes the same.
    let given = optional_array(engine::SUPER_BENEFIT_OPTIONAL, |key| {
        let kind = if key.ends_with("_used") { Dec } else { Raw };
        optional(v, key, kind)
    })?;
    let withholding = command == "super-withholding";
    let (year, scope) = if withholding { (8, 9) } else { (6, 7) };
    let base = engine::SuperBenefitTaxArgs {
        benefit: &a[0],
        interest_value: &a[1],
        interest_tax_free_component: &a[2],
        untaxed_element: &a[3],
        recipient: &a[4],
        payment_date: &a[5],
        year: &a[year],
        scope_confirmed: &a[scope],
        optional: given.each_ref().map(Option::as_ref),
    };
    if withholding {
        // Optional: the facts only an income stream payment takes.
        let stream = optional_array(engine::STREAM_OPTIONAL, |key| optional(v, key, Raw))?;
        engine::super_withholding(&engine::SuperWithholdingArgs {
            base,
            tfn_provided: &a[6],
            foreign_resident: &a[7],
            stream: stream.each_ref().map(Option::as_ref),
        })
    } else {
        engine::super_benefit_tax(&base)
    }
    .map_err(engine_error)
}
