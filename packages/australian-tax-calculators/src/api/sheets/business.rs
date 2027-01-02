// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use super::*;

pub(super) const ASIC_FEES: Worksheet = worksheet! {
    annual "asic-fees" => asic_fees(AsicFeesArgs) {
        fee,
    }
    // Optional: the dates, taken with a late fee only.
    optional {
        due_date, received_date,
    }
};

pub(super) const ENDORSEMENT_REVIEW: Worksheet = worksheet! {
    "endorsement-review" => endorsement_review(
        worksheet, answers: Json, year, scope_confirmed,
    )
};

pub(super) const FRANKING_ACCOUNT: Worksheet = worksheet! {
    annual "franking-account" => franking_year(FrankingArgs) {
        private_company, benchmark_rule_exempt, corporate_tax_rate: Dec, opening_balance: Dec,
        rd_deferred_debit_brought_forward: Dec, last_benchmark: Json, events: Json,
        distributions: Json,
    }
    // Optional: the income tax facts s 205-70 applies the offset to,
    // and a Commissioner's determination under s 205-70(6).
    optional {
        income_tax: Json, commissioner_determination,
    }
};

pub(super) const RD_TAX_OFFSET: Worksheet = worksheet! {
    annual "rd-tax-offset" => rd_tax_offset(RdTaxOffsetArgs) {
        notional_deductions: Dec, rsp_crc_expenditure: Dec, aggregated_turnover: Dec,
        exempt_entity_controlled, base_rate_entity, total_expenses: Dec,
        recoupment_clawback: Dec, feedstock_revenue: Dec, feedstock_expenditure: Dec,
        present_year_base_rate_entity,
    }
};

pub(super) const ESIC: Worksheet = worksheet! {
    annual "esic" => esic(EsicArgs) {
        investor, affiliate_of_company, ess_interests, more_than_30_percent, amount_paid: Dec,
        non_cash_benefit: Dec, disclosure_exemption, incorporated_year, abr_registered_year,
        expenses_three_prior_years: Dec, total_expenses_previous_year: Dec,
        assessable_income_previous_year: Dec, accelerating_commercialisation_grant: Dec,
        rd_clawback_income: Dec, listed, foreign_company, innovation_items: Json,
        principles_test, other_offsets: Dec, carried_forward_offsets: Dec,
    }
    // Optional: money receivable, and what other companies were paid
    // and whether an offer of theirs was exempt, for the $50,000 limit.
    optional {
        other_companies_paid: Dec, amount_receivable: Dec, other_companies_exempt,
    }
};

pub(super) const AML_CDD_REVIEW: Worksheet = Worksheet {
    name: "aml-cdd-review",
    params: args![question, year, scope_confirmed],
    run: question,
};

pub(super) const PPSR_TIMING: Worksheet = Worksheet {
    name: "ppsr-timing",
    params: args![question, year, scope_confirmed],
    run: question,
};

pub(super) const ATO_INTEREST_PENALTIES: Worksheet = Worksheet {
    name: "ato-interest-penalties",
    params: args![question, year, scope_confirmed],
    run: |sheet, v| {
        let a = sheet.arguments(v)?;
        let params = sheet.params;
        // The question's own facts, by name, as JSON.
        let facts: serde_json::Map<String, Value> = v
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(key, _)| !params.iter().any(|(p, _)| p == key))
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect();
        engine::ato_interest_penalties(&a[0], &a[1], &a[2], &facts).map_err(engine_error)
    },
};

pub(super) const TRADING_STOCK: Worksheet = worksheet! {
    annual "trading-stock" => trading_stock(TradingStockArgs) {
        entity, opening_value: Dec, items: Json, estimated_closing_value: Dec,
        simplified_choice,
    }
};

pub(super) const PREPAYMENTS: Worksheet = worksheet! {
    annual "prepayments" => prepayments(PrepaymentsArgs) {
        taxpayer, individual, business_expenditure, chose_82kzmd, expenditure: Dec, incurred,
        service_start, service_end, agreement_date, exclusion, tax_shelter,
    }
};

pub(super) const NON_COMMERCIAL_LOSSES: Worksheet = Worksheet {
    name: "non-commercial-losses",
    params: args![
        activity, assessable_income: Dec, deductions: Dec, brought_forward: Dec, part_year,
        earlier_years: Json, real_property_value: Dec, other_assets_value: Dec,
        taxable_income: Dec, business_losses: Dec, assessable_fhss_released_amount: Dec,
        reportable_fringe_benefits: Dec, reportable_super_contributions: Dec,
        total_net_investment_loss: Dec, net_exempt_income: Dec, year, scope_confirmed,
    ],
    run: |sheet, v| {
        let a = sheet.arguments(v)?;
        // Optional: the estimate for a part year and the other income of
        // an excepted activity.
        let [estimate, other] = engine::NCL_OPTIONAL.map(|key| optional(v, key, Dec));
        let given = [estimate?, other?];
        engine::non_commercial_losses(&engine::NonCommercialLossesArgs {
            activity: &a[0],
            assessable_income: &a[1],
            deductions: &a[2],
            brought_forward: &a[3],
            part_year: &a[4],
            earlier_years: &a[5],
            real_property_value: &a[6],
            other_assets_value: &a[7],
            taxable_income: &a[8],
            business_losses: &a[9],
            assessable_fhss_released_amount: &a[10],
            reportable_fringe_benefits: &a[11],
            reportable_super_contributions: &a[12],
            total_net_investment_loss: &a[13],
            net_exempt_income: &a[14],
            year: &a[15],
            scope_confirmed: &a[16],
            optional: given.each_ref().map(Option::as_ref),
        })
        .map_err(engine_error)
    },
};

pub(super) const SOLE_TRADER_SET_ASIDE: Worksheet = worksheet! {
    annual "sole-trader-set-aside" => sole_trader_set_aside(SoleTraderSetAsideArgs) {
        business_income: Dec, business_expenses: Dec, wages: Dec, other_deductions: Dec,
        personal_super_deducted: Dec, small_business_offset, study_loan, hospital_cover,
        gst_registered, gst_credits: Dec, invoice: Dec,
    }
};

pub(super) const SALARY_PACKAGING: Worksheet = worksheet! {
    annual "salary-packaging" => packaged_benefits(SalaryPackagingArgs) {
        residency, employer, salary: Dec, type_two_benefits: Dec, type_one_benefits: Dec,
        meal_entertainment: Dec, meal_entertainment_type_one, study_loan, hospital_cover,
    }
};

pub(super) const NOVATED_LEASE: Worksheet = worksheet! {
    annual "novated-lease" => novated_lease(NovatedLeaseArgs) {
        residency, salary: Dec, study_loan, hospital_cover, car, first_used, commitment,
        first_sale_year, cost_price: Dec, other_lct_supply, lct_timing, one_third_reduction,
        days_available, costs_with_gst: Dec, costs_without_gst: Dec,
    }
};

pub(super) const PSI_TEST: Worksheet = Worksheet {
    name: "psi-test",
    params: args![
        earner, mainly_personal_efforts, determination_in_force, payers: Json, agent,
        principal_work_by_others: Dec, apprentice, premises: Json, year, scope_confirmed,
    ],
    run: |sheet, v| {
        let a = sheet.arguments(v)?;
        // Optional: an agent's commission and the principal's payments.
        let [commission, principal] = engine::PSI_OPTIONAL.map(|key| optional(v, key, Dec));
        let given = [commission?, principal?];
        engine::psi_test(&engine::PsiTestArgs {
            earner: &a[0],
            mainly_personal_efforts: &a[1],
            determination_in_force: &a[2],
            payers: &a[3],
            agent: &a[4],
            principal_work_by_others: &a[5],
            apprentice: &a[6],
            premises: &a[7],
            year: &a[8],
            scope_confirmed: &a[9],
            optional: given.each_ref().map(Option::as_ref),
        })
        .map_err(engine_error)
    },
};

pub(super) const PAYG_INSTALMENT: Worksheet = Worksheet {
    name: "payg-instalment",
    params: args![method, year, scope_confirmed],
    run: |sheet, v| {
        let a = sheet.arguments(v)?;
        // Optional: the facts of the chosen method, and only those.
        let given = optional_array(engine::PAYG_INSTALMENT_OPTIONAL, |key| {
            let kind = if key == "instalment_number" { Raw } else { Dec };
            optional(v, key, kind)
        })?;
        engine::payg_instalment(&engine::PaygInstalmentArgs {
            method: &a[0],
            year: &a[1],
            scope_confirmed: &a[2],
            optional: given.each_ref().map(Option::as_ref),
        })
        .map_err(engine_error)
    },
};

pub(super) const PCG_2021_4: Worksheet = Worksheet {
    name: "pcg-2021-4",
    params: args![gateway_1, gateway_2, factor_3, year, scope_confirmed],
    run: |sheet, v| {
        let a = sheet.arguments(v)?;
        // Optional: the scorer's totals or the allocation's recipients,
        // and factor 3's remuneration and benchmark.
        let read = |key: &str| optional(v, key, if key == "recipients" { Json } else { Dec });
        let given = optional_array(engine::PCG_OPTIONAL, read)?;
        engine::pcg_2021_4(&engine::PcgArgs {
            gateway_1: &a[0],
            gateway_2: &a[1],
            factor_3: &a[2],
            year: &a[3],
            scope_confirmed: &a[4],
            optional: given.each_ref().map(Option::as_ref),
        })
        .map_err(engine_error)
    },
};

pub(super) const NOTICE_PERIOD: Worksheet = worksheet! {
    annual "notice-period" => notice_period(NoticePeriodArgs) {
        notice_date, service_start, excluded_days, date_of_birth, exclusion,
    }
    // Optional: the avoidance fact with specified_period, and the pay.
    optional {
        to_avoid_division, full_rate_of_pay: Dec, weekly_hours: Dec,
    }
};

pub(super) const OBJECTION_DEADLINE: Worksheet = worksheet! {
    annual "objection-deadline" => objection_deadline(ObjectionDeadlineArgs) {
        decision, notice_date,
    }
    // Optional: the s 170(1) item for an income tax assessment, the
    // earlier notices for an amended one, and stated holidays.
    optional {
        s170_item, original_notice_date, amended_before, first_notice_date, holidays: Json,
    }
};

fn question(sheet: &Worksheet, v: &Value) -> Result<Value> {
    let a = sheet.arguments(v)?;
    let params = sheet.params;
    let command = sheet.name;
    // The question's own inputs, by name: arrays stay JSON, other values pass through `arg`.
    let named: Vec<(String, Arg)> = v
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(key, _)| !params.iter().any(|(p, _)| p == key))
        .map(|(key, value)| {
            let given = match value {
                Value::Array(_) => Arg::Json(value.clone()),
                other => arg(other),
            };
            (key.clone(), given)
        })
        .collect();
    if command == "aml-cdd-review" {
        engine::aml_cdd_review(&a[0], &a[1], &a[2], &named)
    } else {
        engine::ppsr_timing(&a[0], &a[1], &a[2], &named)
    }
    .map_err(engine_error)
}
