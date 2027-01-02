// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use super::*;

pub(super) const FOREIGN_PURCHASER_SURCHARGE: Worksheet = worksheet! {
    annual "foreign-purchaser-surcharge" => foreign_purchaser_surcharge(ForeignPurchaserSurchargeArgs) {
        jurisdiction, property_use, dutiable_value: Dec, foreign_purchaser, land_value: Dec,
        foreign_owner, owner,
    }
};

pub(super) const TRANSFER_DUTY: Worksheet = worksheet! {
    annual "transfer-duty" => transfer_duty(TransferDutyArgs) {
        jurisdiction, dutiable_value: Dec, buyer, residential,
    }
};

pub(super) const PAYROLL_TAX: Worksheet = worksheet! {
    annual "payroll-tax" => payroll_tax(PayrollTaxArgs) {
        jurisdiction, taxable_wages: Dec, australian_wages: Dec, group_member,
        employed_all_year,
    }
    // Optional: whether a Victorian employer is a regional employer,
    // and the year's periodic returns for the annual reconciliation.
    optional {
        regional_employer, periodic_tax: Dec, periodic_levy: Dec, other_refunds: Dec,
    }
};

pub(super) const PAYROLL_TAX_GROUP: Worksheet = worksheet! {
    annual "payroll-tax-group" => payroll_tax_group(PayrollTaxGroupArgs) {
        jurisdiction, employer, persons: Json, employed_all_year,
    }
    // Optional: each list of stated facts.
    optional {
        related_bodies_corporate: Json, common_employees: Json, controlling_interests: Json,
        voting_interests: Json, exclusions: Json, designated_group_employers: Json,
        excess_deduction_order: Json, annual_calculation_allowed,
    }
};

pub(super) const PAYROLL_TAX_MONTHLY: Worksheet = worksheet! {
    annual "payroll-tax-monthly" => payroll_tax_monthly(PayrollTaxMonthlyArgs) {
        jurisdiction, month, taxable_wages: Dec, interstate_wages: Dec,
        estimated_taxable_wages: Dec, estimated_interstate_wages: Dec, group_member,
        employed_all_year,
    }
    // Optional: each jurisdiction's own facts.
    optional {
        regional_employer, previous_interstate_wage_payer, stated_deduction: Dec,
        stated_primary_threshold: Dec, stated_additional_threshold: Dec,
    }
};

pub(super) const LAND_TAX: Worksheet = worksheet! {
    annual "land-tax" => land_tax(LandTaxArgs) {
        jurisdiction, taxable_value: Dec, trust_rates, foreign_owner,
    }
    // Optional: the separate surcharge value (nsw and tas) and
    // whether the land is in the Perth metropolitan region (wa).
    optional {
        surcharge_value: Dec, metropolitan_region,
    }
};

pub(super) const WORKERS_COMPENSATION_PREMIUM: Worksheet = worksheet! {
    annual "workers-compensation-premium" => workers_compensation_premium(WorkersCompensationArgs) {
        jurisdiction, wages: Dec, rate: Dec, group_member,
    }
    // Optional: apprentice and actual wages, and each scheme's own facts.
    optional {
        apprentice_wages: Dec, actual_wages: Dec, actual_apprentice_wages: Dec,
        dust_diseases_rate: Dec, safe_employer_reward: Dec, claims_costs: Dec, employer,
        days_registered, excess_buy_out, policy_start, new_employer,
    }
};

pub(super) const MOTOR_VEHICLE_DUTY: Worksheet = worksheet! {
    annual "motor-vehicle-duty" => motor_vehicle_duty(MotorVehicleDutyArgs) {
        jurisdiction, vehicle_class, dutiable_value: Dec, duty_date,
    }
    // Optional: each jurisdiction's own facts, required there only.
    optional {
        engine, green_car, primary_producer, emissions_category, new_vehicle, fleet_discount,
        electric,
    }
};

pub(super) const INSURANCE_DUTY: Worksheet = worksheet! {
    annual "insurance-duty" => insurance_duty(InsuranceDutyArgs) {
        jurisdiction, class, premium: Dec, effected_date,
    }
    // Optional: the Northern Territory's policy term and New South
    // Wales Type C's taken-out date, each required there only.
    optional {
        term_over_one_year, policy_taken_out,
    }
};

pub(super) const PORTABLE_LSL_LEVY: Worksheet = worksheet! {
    annual "portable-lsl-levy" => portable_lsl_levy(PortableLslLevyArgs) {
        jurisdiction, scheme,
    } optional {
        ordinary_wages: Dec, paid_on_time, project_cost: Dec, partial_exemption,
        reporting_month, branch, eligible_employee, base_rate_of_pay: Dec,
        annual_salary_paid: Dec, casual_loading: Dec, ordinary_rate_of_pay: Dec,
        salary_sacrificed: Dec, overtime_and_penalty_rates: Dec, allowances: Dec,
        allowances_exclude_expense_reimbursements, bonuses: Json,
        instrument_specifies_loading, loading_quantifiable,
    }
};

pub(super) const VIC_PROPERTY_TAXES: Worksheet = worksheet! {
    annual "vic-property-taxes" => vic_property_taxes(VicPropertyTaxesArgs) {
        tax,
    }
    // Optional: each tax's own facts, required for that tax only.
    optional {
        capital_improved_value: Dec, residential_land, new_residential_concession,
        liable_previous_tax_year, liable_tax_year_before, entry_date, parcels: Json,
    }
};

pub(super) const RESIDENTIAL_VACANCY_FEE: Worksheet = Worksheet {
    name: "residential-vacancy-fee",
    params: args![
        vacancy_year_start,
        held_full_vacancy_year,
        residentially_occupied_days,
        return_lodged_on_time,
        exemption,
        acquisition_basis,
        ownership,
        application_fee_waiver,
        vacancy_fee_waiver_or_remission,
        year,
        scope_confirmed,
    ],
    run: |sheet, v| {
        let a = sheet.arguments(v)?;
        let given = optional_array(engine::RESIDENTIAL_VACANCY_FEE_OPTIONAL, |key| {
            let kind = match key {
                "application_fee_payable" | "consideration" => Dec,
                _ => Raw,
            };
            optional(v, key, kind)
        })?;
        engine::residential_vacancy_fee(&engine::ResidentialVacancyFeeArgs {
            vacancy_year_start: &a[0],
            held_full_vacancy_year: &a[1],
            residentially_occupied_days: &a[2],
            return_lodged_on_time: &a[3],
            exemption: &a[4],
            acquisition_basis: &a[5],
            ownership: &a[6],
            application_fee_waiver: &a[7],
            vacancy_fee_waiver_or_remission: &a[8],
            year: &a[9],
            scope_confirmed: &a[10],
            optional: given.each_ref().map(Option::as_ref),
        })
        .map_err(engine_error)
    },
};

pub(super) const FIRST_HOME_OWNER_GRANT: Worksheet = Worksheet {
    name: "first-home-owner-grant",
    params: args![
        jurisdiction, contract_date, home, total_value: Dec, facts: Json, year,
        scope_confirmed,
    ],
    run: |sheet, v| {
        let a = sheet.arguments(v)?;
        // Optional: the Western Australian home's location, the value
        // Queensland and Western Australia test against their caps, and a
        // home built's contract price.
        let [north, cap, price] = engine::FHOG_OPTIONAL;
        let given = [
            optional(v, north, Raw)?,
            optional(v, cap, Dec)?,
            optional(v, price, Dec)?,
        ];
        engine::first_home_owner_grant(&engine::FirstHomeOwnerGrantArgs {
            jurisdiction: &a[0],
            contract_date: &a[1],
            home: &a[2],
            total_value: &a[3],
            facts: &a[4],
            year: &a[5],
            scope_confirmed: &a[6],
            optional: given.each_ref().map(Option::as_ref),
        })
        .map_err(engine_error)
    },
};
