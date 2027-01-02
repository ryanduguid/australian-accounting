// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! The command catalogue in public CLI order. A worksheet owns both its input schema
//! and the call that consumes it.
use super::*;
use crate::metadata::catalogue;

pub(super) struct Worksheet {
    pub(super) name: &'static str,
    pub(super) params: &'static [(&'static str, Kind)],
    pub(super) run: fn(&Worksheet, &Value) -> Result<Value>,
}

impl Worksheet {
    fn arguments(&self, v: &Value) -> Result<Vec<Arg>> {
        let credit = self.name == "gst-error-correction"
            && v.get("error_kind").and_then(Value::as_str) == Some("credit");
        self.params
            .iter()
            .map(|&(key, kind)| {
                let kind = if credit && matches!(key, "current_gst_turnover" | "net_debit_errors") {
                    Raw
                } else {
                    kind
                };
                argument(v, key, kind)
            })
            .collect()
    }
}

macro_rules! args {
    (@kind) => { Raw };
    (@kind $kind:ident) => { $kind };
    ($($field:ident $(: $kind:ident)?),+ $(,)?) => {
        &[$((stringify!($field), args!(@kind $($kind)?))),+]
    };
}

/// Read required arguments in engine order, then optional arguments in refusal order.
/// Annual worksheets take year and scope confirmation after the listed required fields.
macro_rules! worksheet {
    ($name:literal => $function:ident($($key:ident $(: $kind:ident)?,)+)) => {
        Worksheet {
            name: $name,
            params: args![$($key $(: $kind)?,)+],
            run: |_, v| {
                let [$($key,)+] = &required(v, args![$($key $(: $kind)?,)+])?;
                engine::$function($($key,)+).map_err(engine_error)
            },
        }
    };
    (annual $name:literal => $function:ident($input:ident) {
        $($key:ident $(: $kind:ident)?,)+
    } $(optional { $($opt:ident $(: $type:ident)?,)+ })?) => {
        Worksheet {
            name: $name,
            params: args![$($key $(: $kind)?,)+ year, scope_confirmed],
            run: |_, v| {
                let [$($key,)+ year, scope_confirmed] =
                    &required(v, args![$($key $(: $kind)?,)+ year, scope_confirmed])?;
                $(let [$($opt,)+] = &optional_array(
                    *args![$($opt $(: $type)?,)+], |(key, kind)| optional(v, key, kind),
                )?;)?
                engine::$function(&engine::$input {
                    $($key,)+ year, scope_confirmed,
                    $($($opt: $opt.as_ref(),)+)?
                }).map_err(engine_error)
            },
        }
    };
}

mod assets;
mod benefits;
mod business;
mod gst;
mod individuals;
mod reporting;
mod states;
mod superannuation;
mod support;
mod withholding;

pub(crate) struct Entry {
    pub(super) command: &'static Worksheet,
    pub(crate) details: &'static catalogue::Worksheet,
}

impl Entry {
    pub(super) fn accepts(&self, key: &str) -> bool {
        self.command.params.iter().any(|&(name, _)| name == key) || self.details.accepts(key)
    }
}

// Both sides use the same identifier. Preserve public CLI order.
macro_rules! catalogue {
    ($($group:ident::$id:ident),+ $(,)?) => {
        pub(crate) static ALL: &[Entry] = &[
            $(Entry { command: &$group::$id, details: &catalogue::$id }),+
        ];
    };
}

catalogue! {
    gst::GST,
    gst::FUEL_TAX_CREDITS,
    gst::ALCOHOL_EXCISE,
    business::ASIC_FEES,
    gst::GST_FOOD_RETAILER_SAM,
    gst::GST_MARGIN_SCHEME,
    individuals::RESIDENT_TAX,
    individuals::FOREIGN_RESIDENT_TAX,
    assets::CAPITAL_GAINS,
    assets::MAIN_RESIDENCE,
    assets::BORROWING_EXPENSES,
    assets::BORROWING_EXPENSES_SCHEDULE,
    assets::HIRE_PURCHASE_SCHEDULE,
    assets::CHATTEL_MORTGAGE_SCHEDULE,
    assets::LOAN_TRANSACTIONS,
    assets::BUSINESS_CAPITAL_EXPENDITURE,
    assets::CGT_PARCELS,
    assets::CGT_CRYPTO,
    assets::CGT_ROLLOVER,
    assets::CGT_COST_BASE_ADJUSTMENTS,
    individuals::HELP_INDEXATION,
    superannuation::DEFINED_BENEFIT_INCOME_CAP,
    individuals::FOREIGN_PENSION_UPP,
    individuals::SCHOLARSHIP_EXEMPTION,
    superannuation::SUPER_CRYSTALLISATION,
    business::ENDORSEMENT_REVIEW,
    assets::BALANCING_ADJUSTMENT,
    business::FRANKING_ACCOUNT,
    states::FOREIGN_PURCHASER_SURCHARGE,
    superannuation::DASP_TAX,
    superannuation::SUPER_WITHHOLDING,
    superannuation::SUPER_BENEFIT_TAX,
    assets::TRADE_IN,
    states::TRANSFER_DUTY,
    states::PAYROLL_TAX,
    states::PAYROLL_TAX_GROUP,
    states::PAYROLL_TAX_MONTHLY,
    states::LAND_TAX,
    states::WORKERS_COMPENSATION_PREMIUM,
    states::MOTOR_VEHICLE_DUTY,
    states::INSURANCE_DUTY,
    states::PORTABLE_LSL_LEVY,
    gst::WINE_EQUALISATION_TAX,
    gst::GST_ERROR_CORRECTION,
    gst::GST_CREDIT_TIME_LIMIT,
    gst::TOURIST_REFUND,
    states::VIC_PROPERTY_TAXES,
    benefits::FBT,
    benefits::FBT_CAR_STATUTORY,
    benefits::FBT_CAR_OPERATING_COST,
    benefits::FBT_INSTALMENT,
    benefits::FBT_EV_EXEMPTION_CHECK,
    benefits::FBT_LOAN,
    benefits::FBT_MEAL_ENTERTAINMENT,
    benefits::FBT_CAR_PARKING,
    benefits::FBT_DEBT_WAIVER,
    benefits::FBT_EXPENSE_PAYMENT,
    benefits::FBT_PROPERTY,
    assets::DEPRECIATION,
    assets::DEPRECIATION_LOW_VALUE_POOL,
    assets::DEPRECIATION_SMALL_BUSINESS_POOL,
    assets::CAPITAL_WORKS,
    assets::INSTANT_ASSET_WRITE_OFF,
    withholding::HORTICULTURE_SHEARING_WITHHOLDING,
    withholding::UPWARD_VARIATION_WITHHOLDING,
    withholding::DAILY_CASUAL_WITHHOLDING,
    withholding::NO_ABN_WITHHOLDING,
    withholding::ENTERTAINER_WITHHOLDING,
    withholding::RETURN_TO_WORK_WITHHOLDING,
    withholding::ANNUITY_WITHHOLDING,
    withholding::VOLUNTARY_AGREEMENT_WITHHOLDING,
    business::RD_TAX_OFFSET,
    business::ESIC,
    superannuation::QUARTERLY_SG,
    withholding::PAYG_WITHHOLDING,
    withholding::PAYG_GROSS_UP,
    withholding::STUDY_LOAN_WITHHOLDING,
    individuals::MEDICARE_LEVY,
    individuals::MEDICARE_LEVY_SURCHARGE,
    individuals::LOW_INCOME_TAX_OFFSET,
    individuals::SENIORS_PENSIONERS_TAX_OFFSET,
    individuals::BENEFICIARY_TAX_OFFSET,
    individuals::INVALID_CARER_TAX_OFFSET,
    individuals::ZONE_TAX_OFFSET,
    individuals::NET_MEDICAL_EXPENSES_TAX_OFFSET,
    individuals::LUMP_SUM_ARREARS_TAX_OFFSET,
    superannuation::DIVISION_293,
    superannuation::DIVISION_296,
    superannuation::TERMINATION_PAYMENT,
    superannuation::ETP_TAX_FREE_COMPONENT,
    superannuation::UNUSED_LEAVE_PAYMENT,
    withholding::SCHEDULE_5_METHOD_A,
    withholding::SCHEDULE_5_METHOD_B_I,
    withholding::SCHEDULE_5_METHOD_B_II,
    withholding::WORKING_HOLIDAY_MAKER_WITHHOLDING,
    withholding::SENIORS_PENSIONERS_WITHHOLDING,
    individuals::STUDY_LOAN_REPAYMENT,
    superannuation::CONTRIBUTION_CAPS,
    superannuation::PENSION_MINIMUM,
    benefits::FBT_RESIDUAL,
    benefits::FBT_HOUSING,
    benefits::FBT_LAFHA,
    benefits::FBT_BOARD,
    benefits::FBT_TAX_EXEMPT_BODY_ENTERTAINMENT,
    benefits::FBT_MEAL_ENTERTAINMENT_REGISTER,
    business::AML_CDD_REVIEW,
    business::PPSR_TIMING,
    benefits::FBT_MINOR_BENEFIT_CHECK,
    superannuation::FHSS,
    benefits::FBT_ENTERTAINMENT_CLASSIFIER,
    gst::LUXURY_CAR_TAX,
    business::ATO_INTEREST_PENALTIES,
    superannuation::TRANSFER_BALANCE,
    superannuation::EXCESS_CONTRIBUTIONS,
    assets::RENTAL_PROPERTY,
    states::RESIDENTIAL_VACANCY_FEE,
    withholding::FOREIGN_RESIDENT_WITHHOLDING,
    withholding::NON_RESIDENT_WITHHOLDING,
    assets::SB_CGT_CONCESSIONS,
    individuals::SMALL_BUSINESS_INCOME_OFFSET,
    business::TRADING_STOCK,
    business::PREPAYMENTS,
    business::NON_COMMERCIAL_LOSSES,
    states::FIRST_HOME_OWNER_GRANT,
    support::HELP_TO_BUY,
    support::HELP_TO_BUY_REVIEW,
    support::HOME_GUARANTEE,
    support::AGE_PENSION,
    support::FTB_PART_A,
    support::FTB_PART_B,
    support::RENT_ASSISTANCE,
    support::JOBSEEKER_PAYMENT,
    support::DISABILITY_SUPPORT_PENSION,
    support::CARER_PAYMENT,
    support::SALARY_DIVIDEND,
    business::SOLE_TRADER_SET_ASIDE,
    business::SALARY_PACKAGING,
    business::NOVATED_LEASE,
    business::PSI_TEST,
    business::PAYG_INSTALMENT,
    business::PCG_2021_4,
    superannuation::SMSF_MEMBER_ALLOCATION,
    superannuation::SMSF_TAX,
    business::NOTICE_PERIOD,
    individuals::WORK_EXPENSES,
    individuals::PRIVATE_HEALTH_INSURANCE_REBATE,
    individuals::RESIDENCY_TESTS,
    individuals::LODGMENT_REQUIRED,
    gst::GST_CREDITABLE_PURPOSE_CHANGE,
    gst::GST_ANNUAL_APPORTIONMENT,
    gst::GST_FINANCIAL_ACQUISITIONS_THRESHOLD,
    gst::GST_GOING_CONCERN,
    gst::GST_SECOND_HAND_GOODS,
    gst::GST_BAD_DEBT,
    reporting::DEFERRED_REVENUE,
    reporting::WIP_LOCKUP,
    reporting::BREAK_EVEN,
    reporting::CASH_FORECAST,
    reporting::HOURLY_RATE,
    reporting::FIXED_FEE,
    reporting::STAFF_COST,
    superannuation::SUPER_PROJECTION,
    business::OBJECTION_DEADLINE,
    reporting::LESSEE_LEASE,
    reporting::LEASE_REMEASUREMENT,
    reporting::CPI_INDEXATION,
    reporting::IMPAIRMENT_TEST,
    reporting::CONSOLIDATION_ELIMINATIONS,
    reporting::TOFA_ACCRUALS,
    reporting::THIN_CAPITALISATION,
    reporting::DEBT_FORGIVENESS,
    reporting::LEAVE_PROVISIONS,
    reporting::LONG_SERVICE_LEAVE,
    reporting::DEFERRED_TAX,
    reporting::BOOK_TO_TAX,
    reporting::FOREIGN_INCOME_CONVERSION,
    individuals::FOREIGN_INCOME_TAX_OFFSET,
    individuals::INCOME_TESTS,
    individuals::ESS_DISCOUNT,
    superannuation::GOVERNMENT_SUPER_AMOUNTS,
    individuals::MINORS_INCOME,
}

pub(super) fn find(command: &str) -> Option<&'static Entry> {
    ALL.iter().find(|entry| entry.command.name == command)
}
