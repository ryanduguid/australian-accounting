// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use super::*;

/// The parameters of the worksheets that take taxable income alone.
const TAXABLE_INCOME_ARGS: &[(&str, Kind)] = &[
    ("taxable_income", Dec),
    ("year", Raw),
    ("scope_confirmed", Raw),
];

pub(super) const RESIDENT_TAX: Worksheet = Worksheet {
    name: "resident-tax",
    params: TAXABLE_INCOME_ARGS,
    run: |sheet, v| {
        let a = sheet.arguments(v)?;
        // Optional: a part-year resident's months, with the eligible
        // pensioner test that can undo them.
        let [months, pensioner] = RESIDENT_PART_YEAR.map(|key| optional(v, key, Raw));
        let (months, pensioner) = (months?, pensioner?);
        engine::resident_tax_part_year(&a[0], &a[1], &a[2], months.as_ref(), pensioner.as_ref())
            .map_err(engine_error)
    },
};

pub(super) const FOREIGN_RESIDENT_TAX: Worksheet = Worksheet {
    name: "foreign-resident-tax",
    params: TAXABLE_INCOME_ARGS,
    run: |sheet, v| {
        let a = sheet.arguments(v)?;
        engine::foreign_resident_tax(&a[0], &a[1], &a[2]).map_err(engine_error)
    },
};

pub(super) const HELP_INDEXATION: Worksheet = Worksheet {
    name: "help-indexation",
    params: args![location_preferred, year, scope_confirmed],
    run: |sheet, v| {
        let a = sheet.arguments(v)?;
        // Optional: the balance (refused with its own code when absent),
        // the dated debts and repayments, and the other step amounts.
        let given = engine::HELP_INDEXATION_OPTIONAL
            .iter()
            .map(|key| {
                let kind = match *key {
                    "earlier_debts" | "current_debts" | "voluntary_repayments" => Json,
                    "debts_already_reduced" => Raw,
                    _ => Dec,
                };
                optional(v, key, kind)
            })
            .collect::<Result<Vec<_>>>()?;
        engine::help_indexation(&engine::HelpIndexationArgs {
            location_preferred: &a[0],
            year: &a[1],
            scope_confirmed: &a[2],
            optional: std::array::from_fn(|i| given[i].as_ref()),
        })
        .map_err(engine_error)
    },
};

pub(super) const FOREIGN_PENSION_UPP: Worksheet = Worksheet {
    name: "foreign-pension-upp",
    params: args![method, annuity_derived: Dec, year, scope_confirmed],
    run: |sheet, v| {
        let a = sheet.arguments(v)?;
        // Optional: the inputs of the formula method and the UK category.
        let given = engine::FOREIGN_PENSION_UPP_OPTIONAL
            .iter()
            .map(|key| {
                let kind = match *key {
                    "undeducted_purchase_price"
                    | "residual_capital_value"
                    | "total_annuity_derived" => Dec,
                    "relevant_number" => Json,
                    _ => Raw,
                };
                optional(v, key, kind)
            })
            .collect::<Result<Vec<_>>>()?;
        engine::foreign_pension_upp(&engine::ForeignPensionUppArgs {
            method: &a[0],
            annuity_derived: &a[1],
            year: &a[2],
            scope_confirmed: &a[3],
            optional: std::array::from_fn(|i| given[i].as_ref()),
        })
        .map_err(engine_error)
    },
};

pub(super) const SCHOLARSHIP_EXEMPTION: Worksheet = worksheet! {
    annual "scholarship-exemption" => scholarship_exemption(ScholarshipExemptionArgs) {
        payment_type, full_time_student, employment_condition, labour_contract_condition,
        principally_educational, commonwealth_payment, friendly_society_plan,
    }
};

pub(super) const MEDICARE_LEVY: Worksheet = Worksheet {
    name: "medicare-levy",
    params: args![
        taxable_income: Dec, section_9a_adjustment_applies, year, scope_confirmed,
    ],
    run: |sheet, v| {
        let a = sheet.arguments(v)?;
        // Optional: each absent for a person without SAPTO, spouse,
        // dependants or exemption.
        let o = [
            optional(v, "sapto_entitled", Raw)?,
            optional(v, "spouse_taxable_income", Dec)?,
            optional(v, "spouse_sapto_entitled", Raw)?,
            optional(v, "dependant_offset_entitled", Raw)?,
            optional(v, "dependent_children", Raw)?,
            optional(v, "medicare_levy_exemption_full_days", Raw)?,
            optional(v, "medicare_levy_exemption_half_days", Raw)?,
            optional(v, "non_resident_days", Raw)?,
        ];
        let family = engine::MedicareFamily {
            sapto_entitled: o[0].as_ref(),
            spouse_taxable_income: o[1].as_ref(),
            spouse_sapto_entitled: o[2].as_ref(),
            dependant_offset_entitled: o[3].as_ref(),
            dependent_children: o[4].as_ref(),
        };
        let exemption = engine::MedicareExemption {
            full_days: o[5].as_ref(),
            half_days: o[6].as_ref(),
            non_resident_days: o[7].as_ref(),
        };
        engine::medicare_levy(&a[0], &a[1], &a[2], &a[3], family, exemption).map_err(engine_error)
    },
};

pub(super) const MEDICARE_LEVY_SURCHARGE: Worksheet = Worksheet {
    name: "medicare-levy-surcharge",
    params: args![
        taxable_income: Dec, reportable_fringe_benefits: Dec,
        income_for_surcharge_purposes: Dec, days_without_cover, year, scope_confirmed,
    ],
    run: |sheet, v| {
        let a = sheet.arguments(v)?;
        // Optional: absent for a person without a spouse or dependants all year.
        let o = [
            optional(v, "spouse_income_for_surcharge_purposes", Dec)?,
            optional(v, "dependent_children", Raw)?,
        ];
        let family = engine::SurchargeFamily {
            spouse_income: o[0].as_ref(),
            dependent_children: o[1].as_ref(),
        };
        engine::medicare_levy_surcharge(&a[0], &a[1], &a[2], &a[3], &a[4], &a[5], family)
            .map_err(engine_error)
    },
};

pub(super) const LOW_INCOME_TAX_OFFSET: Worksheet = Worksheet {
    name: "low-income-tax-offset",
    params: TAXABLE_INCOME_ARGS,
    run: |sheet, v| {
        let a = sheet.arguments(v)?;
        engine::low_income_tax_offset(&a[0], &a[1], &a[2]).map_err(engine_error)
    },
};

pub(super) const SENIORS_PENSIONERS_TAX_OFFSET: Worksheet = Worksheet {
    name: "seniors-pensioners-tax-offset",
    params: args![rebate_income: Dec, status, year, scope_confirmed],
    run: |sheet, v| {
        let a = sheet.arguments(v)?;
        // Optional: absent for a single person, and the transfer without a spouse's.
        let o = [
            optional(v, "spouse_rebate_income", Dec)?,
            optional(v, "spouse_taxable_income", Dec)?,
            optional(v, "spouse_exempt_pension_income", Dec)?,
            optional(v, "spouse_sapto_eligible", Raw)?,
        ];
        let spouse = engine::SaptoSpouse {
            rebate_income: o[0].as_ref(),
            taxable_income: o[1].as_ref(),
            exempt_pension_income: o[2].as_ref(),
            sapto_eligible: o[3].as_ref(),
        };
        engine::seniors_pensioners_tax_offset(&a[0], &a[1], &a[2], &a[3], spouse)
            .map_err(engine_error)
    },
};

pub(super) const BENEFICIARY_TAX_OFFSET: Worksheet = worksheet! {
    "beneficiary-tax-offset" => rebatable_benefit_offset(
        rebatable_benefit: Dec, year, scope_confirmed,
    )
};

pub(super) const INVALID_CARER_TAX_OFFSET: Worksheet = worksheet! {
    annual "invalid-carer-tax-offset" => invalid_carer_tax_offset(InvalidCarerArgs) {
        dependant, adjusted_taxable_income: Dec, dependant_adjusted_taxable_income: Dec,
    }
    // Optional: the part-year days, a spouse who is not the dependant
    // and the refused shared cases.
    optional {
        days, spouse_adjusted_taxable_income: Dec, spouse_days, maintained_by_others,
        ftb_b_shared_care, different_spouses,
    }
};

pub(super) const ZONE_TAX_OFFSET: Worksheet = worksheet! {
    annual "zone-tax-offset" => zone_tax_offset(ZoneArgs) {
        area, days,
    }
    // Optional: the days carried from an earlier year, the base
    // amount's parts and the remote area allowance.
    optional {
        prior_year, prior_days, continuous_residence, includes_first_day, dependants: Json,
        sole_parent_days, invalid_carer_tax_offset: Dec, remote_area_allowance: Dec,
    }
};

pub(super) const NET_MEDICAL_EXPENSES_TAX_OFFSET: Worksheet = worksheet! {
    annual "net-medical-expenses-tax-offset" => disability_expenses_offset(MedicalArgs) {
        net_medical_expenses: Dec, adjusted_taxable_income: Dec,
    }
    // Optional: a spouse on 30 June and dependent children.
    optional {
        spouse_adjusted_taxable_income: Dec, dependent_children,
    }
};

pub(super) const LUMP_SUM_ARREARS_TAX_OFFSET: Worksheet = worksheet! {
    "lump-sum-arrears-tax-offset" => lump_sum_arrears_tax_offset(
        taxable_income: Dec, net_capital_gain: Dec, accrual_years: Json, year,
        scope_confirmed,
    )
};

pub(super) const STUDY_LOAN_REPAYMENT: Worksheet = worksheet! {
    "study-loan-repayment" => study_loan_repayment(
        repayment_income: Dec, year, scope_confirmed,
    )
};

pub(super) const SMALL_BUSINESS_INCOME_OFFSET: Worksheet = Worksheet {
    name: "small-business-income-offset",
    params: args![
        taxable_income: Dec, basic_income_tax_liability: Dec, offsets_applied_first: Dec,
        net_small_business_income: Dec, shares: Json, prescribed_person, year,
        scope_confirmed,
    ],
    run: |sheet, v| {
        let a = sheet.arguments(v)?;
        // Optional: the facts only net small business income of your own calls for.
        let given = optional_array(engine::SBITO_OPTIONAL, |key| {
            let kind = if key.ends_with("_turnover") { Dec } else { Raw };
            optional(v, key, kind)
        })?;
        engine::small_business_income_offset(&engine::SmallBusinessIncomeOffsetArgs {
            taxable_income: &a[0],
            basic_income_tax_liability: &a[1],
            offsets_applied_first: &a[2],
            net_small_business_income: &a[3],
            shares: &a[4],
            prescribed_person: &a[5],
            year: &a[6],
            scope_confirmed: &a[7],
            optional: given.each_ref().map(Option::as_ref),
        })
        .map_err(engine_error)
    },
};

pub(super) const WORK_EXPENSES: Worksheet = Worksheet {
    name: "work-expenses",
    params: args![
        method,
        reimbursed,
        allowance_received,
        year,
        scope_confirmed
    ],
    run: |sheet, v| {
        let a = sheet.arguments(v)?;
        // The method's and the year's own inputs, by name.
        let mut given = Vec::new();
        for (key, decimal) in engine::WORK_EXPENSES_OPTIONAL {
            let kind = if decimal {
                Dec
            } else if engine::WORK_EXPENSES_RECORDS.contains(&key) {
                Json
            } else {
                Raw
            };
            if let Some(arg) = optional(v, key, kind)? {
                given.push((key.to_string(), arg));
            }
        }
        engine::work_expenses(&a[0], &a[1], &a[2], &given, &a[3], &a[4]).map_err(engine_error)
    },
};

pub(super) const PRIVATE_HEALTH_INSURANCE_REBATE: Worksheet = Worksheet {
    name: "private-health-insurance-rebate",
    params: args![income_for_surcharge_purposes: Dec, lines: Json, year, scope_confirmed],
    run: |sheet, v| {
        let a = sheet.arguments(v)?;
        // Optional: absent for a person without a spouse on 30 June or a
        // dependant.
        let o = [
            optional(v, "spouse_income_for_surcharge_purposes", Dec)?,
            optional(v, "dependent_children", Raw)?,
            optional(v, "maintained_dependent_person", Raw)?,
        ];
        engine::private_health_insurance_rebate(&engine::PhiRebateArgs {
            income_for_surcharge_purposes: &a[0],
            lines: &a[1],
            year: &a[2],
            scope_confirmed: &a[3],
            family: engine::SurchargeFamily {
                spouse_income: o[0].as_ref(),
                dependent_children: o[1].as_ref(),
            },
            maintained_dependent_person: o[2].as_ref(),
        })
        .map_err(engine_error)
    },
};

pub(super) const RESIDENCY_TESTS: Worksheet = worksheet! {
    annual "residency-tests" => residency_tests(ResidencyTestsArgs) {
        resides, domicile_in_australia, permanent_place_of_abode_outside, presence: Json,
        usual_place_of_abode_outside, intends_to_take_up_residence, commonwealth_super,
        resident_elsewhere,
    }
};

pub(super) const LODGMENT_REQUIRED: Worksheet = worksheet! {
    annual "lodgment-required" => lodgment_required(LodgmentRequiredArgs) {
        residency: Json, taxable_income: Dec, dividends_and_franking_credits: Dec,
        under_18: Json, triggers: Json, study_loan: Json, working_holiday_maker: Json,
        listed_payment: Json, sapto: Json, child_support_parent,
    }
};

pub(super) const FOREIGN_INCOME_TAX_OFFSET: Worksheet = Worksheet {
    name: "foreign-income-tax-offset",
    params: args![
        foreign_tax_paid: Dec, nane_foreign_tax: Dec, limit_method, year, scope_confirmed,
    ],
    run: |sheet, v| {
        let a = sheet.arguments(v)?;
        // Optional: the facts only the stated or worked limit takes.
        let given = optional_array(engine::FITO_OPTIONAL, |key| {
            let kind = match key {
                "residency_periods" => Json,
                "eligible_pensioner" => Raw,
                _ => Dec,
            };
            optional(v, key, kind)
        })?;
        engine::foreign_income_tax_offset(&engine::ForeignIncomeTaxOffsetArgs {
            foreign_tax_paid: &a[0],
            nane_foreign_tax: &a[1],
            limit_method: &a[2],
            year: &a[3],
            scope_confirmed: &a[4],
            optional: given.each_ref().map(Option::as_ref),
        })
        .map_err(engine_error)
    },
};

pub(super) const INCOME_TESTS: Worksheet = Worksheet {
    name: "income-tests",
    params: args![
        taxable_income: Dec, assessable_fhss_released_amount: Dec,
        family_trust_distribution_amounts: Dec, reportable_fringe_benefits_section_57a: Dec,
        reportable_fringe_benefits_other: Dec, reportable_employer_super_contributions: Dec,
        deductible_personal_super_contributions: Dec, excess_concessional_contributions: Dec,
        net_financial_investment_loss: Dec, net_rental_property_loss: Dec,
        tax_free_government_pensions: Dec, target_foreign_income: Dec,
        exempt_foreign_employment_income: Dec, child_support_paid: Dec,
        assessable_income: Dec, business_deductions: Dec, residency, year, scope_confirmed,
    ],
    run: |sheet, v| {
        let a = sheet.arguments(v)?;
        let params = sheet.params;
        let named: Vec<(&str, &Arg)> = params.iter().map(|(key, _)| *key).zip(&a).collect();
        engine::income_tests(&named).map_err(engine_error)
    },
};

pub(super) const ESS_DISCOUNT: Worksheet = worksheet! {
    annual "ess-discount" => ess_discount(EssDiscountArgs) {
        interests: Json, income_test: Json, foreign_employment,
    }
};

pub(super) const MINORS_INCOME: Worksheet = Worksheet {
    name: "minors-income",
    params: args![
        taxable_income: Dec, residency, under_18_on_30_june, excepted_person,
        excepted_income: Json, trust_shares: Json, other_assessable_income: Dec,
        deductions_exclusive: Dec, deductions_related: Dec, apportionable_deductions: Dec,
        special_income_component, year, scope_confirmed,
    ],
    run: |sheet, v| {
        let a = sheet.arguments(v)?;
        // Optional: the facts some excepted person grounds call for.
        let [full_time, dependent] = engine::MINORS_OPTIONAL.map(|key| {
            optional(
                v,
                key,
                if key == "full_time_occupation" {
                    Json
                } else {
                    Raw
                },
            )
        });
        let given = [full_time?, dependent?];
        engine::minors_income(&engine::MinorsIncomeArgs {
            taxable_income: &a[0],
            residency: &a[1],
            under_18_on_30_june: &a[2],
            excepted_person: &a[3],
            excepted_income: &a[4],
            trust_shares: &a[5],
            other_assessable_income: &a[6],
            deductions_exclusive: &a[7],
            deductions_related: &a[8],
            apportionable_deductions: &a[9],
            special_income_component: &a[10],
            year: &a[11],
            scope_confirmed: &a[12],
            optional: given.each_ref().map(Option::as_ref),
        })
        .map_err(engine_error)
    },
};
