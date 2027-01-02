// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use super::*;

/// Schedule 3's parameters and Schedule 2's after the first 2. The daily and
/// casual table takes those the 2 schedules share.
const PAYEE_ARGS: &[(&str, Kind)] = &[
    ("performances_per_week", Raw),
    ("performances_per_day", Raw),
    ("earnings", Dec),
    ("tfn_quoted", Raw),
    ("foreign_resident", Raw),
    ("tax_free_threshold_claimed", Raw),
    ("working_holiday_maker", Raw),
    ("year", Raw),
    ("scope_confirmed", Raw),
    ("labour_mobility_scheme", Raw),
];

pub(super) const HORTICULTURE_SHEARING_WITHHOLDING: Worksheet = Worksheet {
    name: "horticulture-shearing-withholding",
    params: PAYEE_ARGS.split_at(2).1,
    run: |sheet, v| {
        let a = sheet.arguments(v)?;
        engine::horticulture_shearing_withholding(
            &a[0], &a[1], &a[2], &a[3], &a[4], &a[5], &a[6], &a[7],
        )
        .map_err(engine_error)
    },
};

pub(super) const UPWARD_VARIATION_WITHHOLDING: Worksheet = Worksheet {
    name: "upward-variation-withholding",
    params: args![
        earnings: Dec, pay_period, scale, additional_amount: Dec, year, scope_confirmed,
    ],
    run: |sheet, v| {
        let a = sheet.arguments(v)?;
        let pay_date = v.get("pay_date").map(arg);
        let o = payg_option_args(v)?;
        let study_loan = v.get("study_loan").map_or(Arg::Bool(false), arg);
        engine::upward_variation_withholding(
            &a[0],
            &a[1],
            &a[2],
            &a[3],
            &a[4],
            &a[5],
            &payg_options(&o),
            (&study_loan, pay_date.as_ref()),
        )
        .map_err(engine_error)
    },
};

pub(super) const DAILY_CASUAL_WITHHOLDING: Worksheet = Worksheet {
    name: "daily-casual-withholding",
    params: PAYEE_ARGS.split_at(9).0.split_at(2).1,
    run: |sheet, v| {
        let a = sheet.arguments(v)?;
        // Optional: absent unless the payee claimed tax offsets.
        let offsets = optional(v, "tax_offsets", Dec)?;
        engine::daily_casual_withholding(
            &a[0],
            &a[1],
            &a[2],
            &a[3],
            &a[4],
            &a[5],
            &a[6],
            offsets.as_ref(),
        )
        .map_err(engine_error)
    },
};

pub(super) const NO_ABN_WITHHOLDING: Worksheet = worksheet! {
    "no-abn-withholding" => no_abn_withholding(
        payment: Dec, gst_included: Dec, supply_total_excluding_gst: Dec, year,
        scope_confirmed,
    )
};

pub(super) const ENTERTAINER_WITHHOLDING: Worksheet = Worksheet {
    name: "entertainer-withholding",
    params: PAYEE_ARGS.split_at(9).0,
    run: |sheet, v| {
        let a = sheet.arguments(v)?;
        // Optional: absent unless the performer claimed tax offsets.
        let offsets = optional(v, "tax_offsets", Dec)?;
        engine::entertainer_withholding(
            [&a[0], &a[1], &a[2]],
            &a[3],
            &a[4],
            &a[5],
            &a[6],
            &a[7],
            &a[8],
            offsets.as_ref(),
        )
        .map_err(engine_error)
    },
};

pub(super) const RETURN_TO_WORK_WITHHOLDING: Worksheet = worksheet! {
    "return-to-work-withholding" => return_to_work_withholding(
        payment: Dec, tfn_quoted, foreign_resident, working_holiday_maker, year,
        scope_confirmed,
    )
};

pub(super) const ANNUITY_WITHHOLDING: Worksheet = Worksheet {
    name: "annuity-withholding",
    params: args![
        payment: Dec, deductible_amount: Dec, instalments, pay_period, scale, year,
        scope_confirmed,
    ],
    run: |sheet, v| {
        let a = sheet.arguments(v)?;
        let o = payg_option_args(v)?;
        engine::annuity_withholding(
            &a[0],
            &a[1],
            &a[2],
            &a[3],
            &a[4],
            &a[5],
            &a[6],
            &payg_options(&o),
        )
        .map_err(engine_error)
    },
};

pub(super) const VOLUNTARY_AGREEMENT_WITHHOLDING: Worksheet = Worksheet {
    name: "voluntary-agreement-withholding",
    params: args![
        payment: Dec, gst_included: Dec, agreement_in_force, abn_quoted,
        agreement_applies_instalment_rate, year, scope_confirmed,
    ],
    run: |sheet, v| {
        let a = sheet.arguments(v)?;
        // Optional: absent when the payee has no Commissioner's instalment rate.
        let cir = optional(v, "instalment_rate", Dec)?;
        engine::voluntary_agreement_withholding(
            &a[0],
            &a[1],
            &a[2],
            &a[3],
            &a[4],
            &a[5],
            &a[6],
            cir.as_ref(),
        )
        .map_err(engine_error)
    },
};

pub(super) const PAYG_WITHHOLDING: Worksheet = Worksheet {
    name: "payg-withholding",
    params: PAY_ARGS,
    run: |_, v| payg(v),
};

pub(super) const PAYG_GROSS_UP: Worksheet = Worksheet {
    name: "payg-gross-up",
    params: args![net_pay: Dec, pay_period, scale, year, scope_confirmed],
    run: |sheet, v| {
        let a = sheet.arguments(v)?;
        let pay_date = v.get("pay_date").map(arg);
        // Optional: scale 4's residency, as payg-withholding takes it, and
        // a study loan with its pay date, as study-loan-withholding takes it.
        let foreign = v.get("foreign_resident").map(arg);
        let study_loan = v.get("study_loan").map_or(Arg::Bool(false), arg);
        engine::payg_gross_up(
            &a[0],
            &a[1],
            &a[2],
            &a[3],
            &a[4],
            foreign.as_ref(),
            (&study_loan, pay_date.as_ref()),
        )
        .map_err(engine_error)
    },
};

pub(super) const STUDY_LOAN_WITHHOLDING: Worksheet = Worksheet {
    name: "study-loan-withholding",
    params: PAY_ARGS,
    run: |sheet, v| {
        let a = sheet.arguments(v)?;
        let pay_date = v.get("pay_date").map(arg);
        engine::study_loan_withholding(&a[0], &a[1], &a[2], &a[3], &a[4], pay_date.as_ref())
            .map_err(engine_error)
    },
};

pub(super) const SCHEDULE_5_METHOD_A: Worksheet = Worksheet {
    name: "schedule-5-method-a",
    params: args![
        earnings: Dec, additional_payment: Dec, pay_periods, pay_period, study_loan, year,
        scope_confirmed,
    ],
    run: |sheet, v| {
        let a = sheet.arguments(v)?;
        let pay_date = v.get("pay_date").map(arg);
        let o = [
            optional(v, "scale", Raw)?,
            optional(v, "status", Raw)?,
            optional(v, "medicare_levy_exemption", Raw)?,
            optional(v, "schedule_9_declaration_confirmed", Raw)?,
        ];
        let table = engine::Schedule5TableArgs {
            scale: o[0].as_ref(),
            status: o[1].as_ref(),
            medicare_levy_exemption: o[2].as_ref(),
            schedule_9_declaration_confirmed: o[3].as_ref(),
        };
        engine::schedule_5_method_a(
            &a[0],
            &a[1],
            &a[2],
            &a[3],
            &table,
            (&a[4], pay_date.as_ref()),
            &a[5],
            &a[6],
        )
        .map_err(engine_error)
    },
};

pub(super) const SCHEDULE_5_METHOD_B_I: Worksheet = Worksheet {
    name: "schedule-5-method-b-i",
    params: args![
        earnings: Dec, back_payment_periods: Json, pay_period, scale, study_loan, year,
        scope_confirmed,
    ],
    run: |sheet, v| {
        let a = sheet.arguments(v)?;
        let pay_date = v.get("pay_date").map(arg);
        engine::schedule_5_method_b_i(
            &a[0],
            &a[1],
            &a[2],
            &a[3],
            (&a[4], pay_date.as_ref()),
            &a[5],
            &a[6],
        )
        .map_err(engine_error)
    },
};

pub(super) const SCHEDULE_5_METHOD_B_II: Worksheet = Worksheet {
    name: "schedule-5-method-b-ii",
    params: args![
        earnings: Dec, additional_payment: Dec, year_to_date_earnings: Dec,
        pay_periods_to_date, earlier_additional_payments: Dec,
        earlier_additional_withholding: Dec, pay_period, scale, study_loan, year,
        scope_confirmed,
    ],
    run: |sheet, v| {
        let a = sheet.arguments(v)?;
        let pay_date = v.get("pay_date").map(arg);
        engine::schedule_5_method_b_ii(
            &a[0],
            &a[1],
            [&a[2], &a[3], &a[4], &a[5]],
            &a[6],
            &a[7],
            (&a[8], pay_date.as_ref()),
            &a[9],
            &a[10],
        )
        .map_err(engine_error)
    },
};

pub(super) const WORKING_HOLIDAY_MAKER_WITHHOLDING: Worksheet = worksheet! {
    "working-holiday-maker-withholding" => working_holiday_maker_withholding(
        payment: Dec, payments_before: Dec, employer_registered, tfn_quoted, pay_period, year,
        scope_confirmed,
    )
};

pub(super) const SENIORS_PENSIONERS_WITHHOLDING: Worksheet = Worksheet {
    name: "seniors-pensioners-withholding",
    params: args![
        earnings: Dec, pay_period, status, medicare_levy_exemption, year, scope_confirmed,
    ],
    run: |sheet, v| {
        let a = sheet.arguments(v)?;
        let pay_date = v.get("pay_date").map(arg);
        // Optional: absent for a payee who declared no study loan.
        let study_loan = v.get("study_loan").map_or(Arg::Bool(false), arg);
        engine::seniors_pensioners_withholding(
            &a[0],
            &a[1],
            &a[2],
            &a[3],
            &a[4],
            &a[5],
            (&study_loan, pay_date.as_ref()),
        )
        .map_err(engine_error)
    },
};

pub(super) const FOREIGN_RESIDENT_WITHHOLDING: Worksheet = worksheet! {
    annual "foreign-resident-withholding" => foreign_resident_withholding(ForeignResidentWithholdingArgs) {
        payment, acquisition_date, asset, market_value: Dec, cost_base_first_element: Dec,
        option_payments: Dec, sale_price: Dec, vendors: Json, exclusion,
        class_variation_to_nil,
    }
};

pub(super) const NON_RESIDENT_WITHHOLDING: Worksheet = Worksheet {
    name: "non-resident-withholding",
    params: args![payment_type, payment: Dec, year, scope_confirmed],
    run: |sheet, v| {
        let a = sheet.arguments(v)?;
        // Optional: the facts of the chosen payment_type, and only those.
        let given = optional_array(engine::NON_RESIDENT_WITHHOLDING_OPTIONAL, |key| {
            let kind = match key {
                "franked_amount"
                | "conduit_foreign_income"
                | "clean_building_mit_amount"
                | "non_concessional_mit_income"
                | "already_withheld" => Dec,
                _ => Raw,
            };
            optional(v, key, kind)
        })?;
        engine::non_resident_withholding(&engine::NonResidentWithholdingArgs {
            payment_type: &a[0],
            payment: &a[1],
            year: &a[2],
            scope_confirmed: &a[3],
            optional: given.each_ref().map(Option::as_ref),
        })
        .map_err(engine_error)
    },
};
