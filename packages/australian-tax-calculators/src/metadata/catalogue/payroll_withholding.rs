// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use super::super::Example::{Flag, Json, Text, Whole};
use super::super::{
    PAYG_WITHHOLDING_COEFFICIENTS, PAYG_WITHHOLDING_SOURCE_REVIEW, SCHEDULE_5_YEARS,
    SENIORS_PENSIONERS_COEFFICIENTS, WORKING_HOLIDAY_MAKER_YEARS, keys,
};
use super::Periods::{Fixed, FromTable};
use super::{
    GROSS_EARNINGS, PAYG_INPUTS, PAYG_OPTIONS, PAYG_PERIOD, PAYG_SCALE, SCALE_FOUR_RESIDENCY,
    SCHEDULE_FIVE, STANDARD_PAY_PERIOD, WITHHOLDING_PAY_DATE, Worksheet, evidence,
};

pub(crate) static PAYG_WITHHOLDING: Worksheet = Worksheet {
    kind: "payg_withholding",
    periods: FromTable(|| keys(PAYG_WITHHOLDING_COEFFICIENTS)),
    review: PAYG_WITHHOLDING_SOURCE_REVIEW,
    evidence: evidence(
        "ATO Schedule 1 sample data",
        "withholding amounts, Medicare levy adjustment scale 2 and Medicare half-levy adjustment scale 6: weekly, fortnightly and monthly tables",
        "2026-06-17",
        "2026-11-14",
    ),
    required: &[PAYG_INPUTS],
    optional: &[PAYG_OPTIONS],
    // The current schedule, which the 2026 sample data in the evidence checks.
    examples: fields! {
        year: Text("2026-27"),
        earnings: Text("1000.00"),
        pay_period: Text("weekly"),
        scale: Whole(2),
    },
};
pub(crate) static PAYG_GROSS_UP: Worksheet = Worksheet {
    kind: "payg_gross_up",
    periods: FromTable(|| keys(PAYG_WITHHOLDING_COEFFICIENTS)),
    review: (
        "2026-11-16",
        "Schedule 1 (NAT 1004) and Schedule 8 (NAT 3539) for payments from 1 July 2026: Schedule 1's weekly coefficients, Schedule 8's component rates and its coefficients with the component, examples 1 to 3, calculating fortnightly, monthly and quarterly amounts, rounding and software; earlier payments as payg_withholding and study_loan_withholding record",
    ),
    evidence: evidence(
        "ATO Schedule 1 sample data; ATO Schedule 8 statement of formulas for STSL components, and F2025L01016 Schedule 8 for 2025-26",
        "withholding amounts: weekly, fortnightly and monthly tables, each row's net pay grossed up; Schedule 8 examples 1 to 3, each pay's net after the Schedule 1 amount and the component grossed up",
        "2026-06-17",
        "2026-11-16",
    ),
    required: &[fields! {
        net_pay: "AUD, the pay for the pay period after Schedule 1 withholding",
        pay_period: PAYG_PERIOD,
        scale: PAYG_SCALE,
    }],
    // Scale 4's residency, which payg_withholding lists first, then a
    // study loan, with the pay date as seniors_pensioners_withholding takes it.
    optional: &[fields! {
        foreign_resident: SCALE_FOUR_RESIDENCY,
        study_loan: "boolean, whether the payee declared a study and training support loan debt and claimed no Medicare levy reduction for a spouse or dependants and low family income; true grosses up study-loan-withholding's amount, which adds Schedule 8's component, for 2026-27 and 2025-26 pays made from 24 September 2025; not with scale 4 or foreign_resident; omit for false",
        pay_date: WITHHOLDING_PAY_DATE,
    }],
    // The net of the payg_withholding example, whose gross is its only one.
    examples: fields! {
        year: Text("2026-27"),
        net_pay: Text("862.00"),
        pay_period: Text("weekly"),
        scale: Whole(2),
    },
};
pub(crate) static SCHEDULE_5_METHOD_A: Worksheet = Worksheet {
    kind: "schedule_5_method_a",
    periods: Fixed(&SCHEDULE_5_YEARS),
    review: (
        "2026-11-14",
        "Schedule 5 (NAT 3348) for payments from 1 July 2026, from 1 July 2025 to 30 June 2026 and from 1 July 2024 to 30 June 2025: about this schedule, working out the withholding amount (Methods A, B(i) and B(ii), the withholding limit, study and training support loans) and withholding amounts examples 1 to 4; Schedule 8's coefficients for the pay date",
    ),
    evidence: evidence(
        "ATO Schedule 5 (NAT 3348) withholding amounts examples",
        "examples 1 to 4",
        "2026-06-17",
        "2026-11-14",
    ),
    required: &[fields! {
        earnings: "AUD, the pay's gross earnings excluding additional payments; cents are ignored",
        additional_payment: "AUD, the back payments, commissions, bonuses and similar payments made in this pay",
        pay_periods: "integer, 52 weekly, 26 fortnightly or 12 monthly pay periods; fewer, from 2, only for a commission, bonus or similar payment for a defined period of less than 12 months: the pay periods it relates to",
        pay_period: STANDARD_PAY_PERIOD,
        study_loan: "boolean, whether the payee declared a study and training support loan debt; true adds the Schedule 8 component for the pay date to each table amount, for 2026-27 and 2025-26 pays made from 24 September 2025",
    }],
    optional: &[fields! {
        scale: "integer 1, 2, 3, 5 or 6, the Schedule 1 scale used for the employee's normal earnings; give either scale or Schedule 9 inputs (status, medicare_levy_exemption and schedule_9_declaration_confirmed), not both",
        status: "single, illness_separated or couple: for a senior or pensioner using Schedule 9 (NAT 4466) instead of Schedule 1; requires medicare_levy_exemption and schedule_9_declaration_confirmed: true; refused alongside scale",
        medicare_levy_exemption: "none, full or half: the Schedule 9 Medicare levy exemption claimed on a Medicare levy variation declaration; required with status; refused alongside scale",
        schedule_9_declaration_confirmed: "boolean, required (true) when using Schedule 9, confirming the payee provided a valid Withholding declaration claiming Australian residency, the tax-free threshold and SAPTO and meets Schedule 9's eligibility conditions; refused alongside scale",
        pay_date: "YYYY-MM-DD date this pay is made, within the income year, with study_loan true only; required with it for 2025-26, whose Schedule 8 coefficients apply from 24 September 2025",
    }],
    // Schedule 5's examples 1 to 3 (Jarrod, Robyn and Laura), for payments from 1 July 2026.
    examples: fields! {
        year: Text("2026-27"),
        earnings: Text("1400.00"),
        additional_payment: Text("900.00"),
        pay_periods: Whole(52),
        pay_period: Text("weekly"),
        scale: Whole(2),
        study_loan: Flag(true),
    },
};
pub(crate) static SCHEDULE_5_METHOD_B_I: Worksheet = Worksheet {
    kind: "schedule_5_method_b_i",
    periods: Fixed(&SCHEDULE_5_YEARS),
    review: (
        "2026-11-14",
        "Schedule 5 (NAT 3348) for payments from 1 July 2026, from 1 July 2025 to 30 June 2026 and from 1 July 2024 to 30 June 2025: about this schedule, working out the withholding amount (Methods A, B(i) and B(ii), the withholding limit, study and training support loans) and withholding amounts examples 1 to 4; Schedule 8's coefficients for the pay date",
    ),
    evidence: evidence(
        "ATO Schedule 5 (NAT 3348) withholding amounts examples",
        "examples 1 to 4",
        "2026-06-17",
        "2026-11-14",
    ),
    required: &[
        fields! {
            earnings: "AUD, the current pay's gross earnings excluding additional payments",
            back_payment_periods: "list of {earnings, back_payment, withheld} decimal strings, one for each earlier pay period in the current financial year the back payment applies to: the normal earnings paid for it, including back payments already applied to it by Method B(i), the part of the back payment for it, and the amount withheld from it, including any study and training support loan component; at most 52 weekly, 26 fortnightly or 11 monthly periods",
        },
        SCHEDULE_FIVE,
    ],
    optional: &[fields! {
        pay_date: "YYYY-MM-DD date this pay is made, within the income year, with study_loan true only; required with it for 2025-26, whose Schedule 8 coefficients apply from 24 September 2025; Method B(i) refuses a 2025-26 study loan",
    }],
    examples: fields! {
        year: Text("2026-27"),
        earnings: Text("1700.00"),
        back_payment_periods: Json(r#"[{"earnings": "1600.00", "back_payment": "100.00", "withheld": "371.00"}, {"earnings": "1600.00", "back_payment": "100.00", "withheld": "371.00"}, {"earnings": "1600.00", "back_payment": "100.00", "withheld": "371.00"}, {"earnings": "1600.00", "back_payment": "100.00", "withheld": "371.00"}, {"earnings": "1600.00", "back_payment": "100.00", "withheld": "371.00"}, {"earnings": "1600.00", "back_payment": "100.00", "withheld": "371.00"}, {"earnings": "1600.00", "back_payment": "100.00", "withheld": "371.00"}, {"earnings": "1600.00", "back_payment": "100.00", "withheld": "371.00"}]"#),
        pay_period: Text("weekly"),
        scale: Whole(2),
        study_loan: Flag(true),
    },
};
pub(crate) static SCHEDULE_5_METHOD_B_II: Worksheet = Worksheet {
    kind: "schedule_5_method_b_ii",
    periods: Fixed(&SCHEDULE_5_YEARS),
    review: (
        "2026-11-14",
        "Schedule 5 (NAT 3348) for payments from 1 July 2026, from 1 July 2025 to 30 June 2026 and from 1 July 2024 to 30 June 2025: about this schedule, working out the withholding amount (Methods A, B(i) and B(ii), the withholding limit, study and training support loans) and withholding amounts examples 1 to 4; Schedule 8's coefficients for the pay date",
    ),
    evidence: evidence(
        "ATO Schedule 5 (NAT 3348) withholding amounts examples",
        "examples 1 to 4",
        "2026-06-17",
        "2026-11-14",
    ),
    required: &[
        fields! {
            earnings: "AUD, the current pay's gross earnings excluding additional payments",
            additional_payment: "AUD, the additional payment in this pay worked out by Method B(ii)",
            year_to_date_earnings: "AUD, normal earnings paid in the financial year to date, including the current pay, plus current-year back payments for which Method B(i) was used",
            pay_periods_to_date: "integer, pay periods in the financial year to date, including the current one: at most 53 weekly, 27 fortnightly or 12 monthly",
            earlier_additional_payments: "AUD, additional payments made earlier in the financial year for which Method B(ii) was used",
            earlier_additional_withholding: "AUD, the amounts withheld from those earlier additional payments, including any study and training support loan component",
        },
        SCHEDULE_FIVE,
    ],
    optional: &[fields! {
        pay_date: "YYYY-MM-DD date this pay is made, within the income year, with study_loan true only; required with it for 2025-26, whose Schedule 8 coefficients apply from 24 September 2025; Method B(i) refuses a 2025-26 study loan",
    }],
    examples: fields! {
        year: Text("2026-27"),
        earnings: Text("1800.00"),
        additional_payment: Text("2480.00"),
        year_to_date_earnings: Text("18000.00"),
        pay_periods_to_date: Whole(10),
        earlier_additional_payments: Text("0.00"),
        earlier_additional_withholding: Text("0.00"),
        pay_period: Text("fortnightly"),
        scale: Whole(2),
        study_loan: Flag(false),
    },
};
pub(crate) static WORKING_HOLIDAY_MAKER_WITHHOLDING: Worksheet = Worksheet {
    kind: "working_holiday_maker_withholding",
    periods: Fixed(&WORKING_HOLIDAY_MAKER_YEARS),
    review: (
        "2026-11-14",
        "Schedule 15 (working holiday makers) for payments from 1 July 2026 and for payments from 1 July 2024 to 30 June 2026: using this schedule, working out the withholding amount, registered and unregistered employers, using a formula, Table A, examples 1 and 2, rounding and TFN declarations",
    ),
    evidence: evidence(
        "ATO Schedule 15 tax table for working holiday makers",
        "withholding lookup tool example, examples 1 and 2",
        "2026-06-17",
        "2026-11-14",
    ),
    required: &[fields! {
        payment: "AUD, the total payments to the working holiday maker for the pay period: salary, wages, allowances, back payments, bonuses and other payments Schedule 15 covers",
        payments_before: "AUD, the total payments made to them in the income year before this payment",
        employer_registered: "boolean, whether the employer is registered with the ATO to withhold at working holiday maker rates",
        tfn_quoted: "boolean, true when the payee quoted a TFN, or advised on their TFN declaration that they applied for one or made an enquiry with the ATO and 28 days have not passed; false when they did neither, or 28 days passed without a TFN",
        pay_period: "weekly, fortnightly or monthly; for an unregistered employer it selects the Schedule 1 foreign resident amounts",
    }],
    optional: &[],
    // Schedule 15's example 2, for payments from 1 July 2026.
    examples: fields! {
        year: Text("2026-27"),
        payment: Text("8173.20"),
        payments_before: Text("47000.00"),
        employer_registered: Flag(true),
        tfn_quoted: Flag(true),
        pay_period: Text("monthly"),
    },
};
pub(crate) static SENIORS_PENSIONERS_WITHHOLDING: Worksheet = Worksheet {
    kind: "seniors_pensioners_withholding",
    periods: FromTable(|| keys(SENIORS_PENSIONERS_COEFFICIENTS)),
    review: (
        "2026-11-15",
        "Schedule 9 (NAT 4466, seniors and pensioners) for payments from 1 July 2026 and for payments from 1 July 2024 to 30 June 2026: using this schedule, working out the withholding amount and its example, calculating fortnightly or monthly withholding amounts, using a formula and the coefficients for scales 1 to 9, rounding, claiming tax offsets, Medicare levy exemptions and adjustments, study and training support loan debts, and the weekly tax table; the study and training support loans weekly tax table it refers to (NAT 2173, from 1 July 2026 and from 24 September 2025) with Schedule 8's component rates and conversions",
    ),
    evidence: evidence(
        "ATO Schedule 9 tax table for seniors and pensioners (NAT 4466)",
        "the worked example ($662.95 a week) and every row of the weekly tax table; with a study loan, the tax-free threshold column of every row of the study and training support loans weekly tax table (NAT 2173) from 1 July 2026",
        "2026-06-17",
        "2026-11-15",
    ),
    required: &[fields! {
        earnings: GROSS_EARNINGS,
        pay_period: STANDARD_PAY_PERIOD,
        status: "single, illness_separated or couple: the payee's status on their Withholding declaration, which selects column 2, 3 or 4 of the tax table",
        medicare_levy_exemption: "none, full or half: the Medicare levy exemption the payee claimed on a Medicare levy variation declaration",
    }],
    optional: &[fields! {
        study_loan: "boolean, whether the payee declared a study and training support loan debt and claimed no Medicare levy reduction for a spouse or dependants and low family income; true adds Schedule 8's tax-free threshold component for the pay date, for 2026-27 and 2025-26 pays made from 24 September 2025; omit for false",
        pay_date: WITHHOLDING_PAY_DATE,
    }],
    // Schedule 9's worked example, for payments from 1 July 2026.
    examples: fields! {
        year: Text("2026-27"),
        earnings: Text("662.95"),
        pay_period: Text("weekly"),
        status: Text("single"),
        medicare_levy_exemption: Text("none"),
    },
};
pub(crate) static HORTICULTURE_SHEARING_WITHHOLDING: Worksheet = Worksheet {
    kind: "horticulture_shearing_withholding",
    // The years payg_withholding's Schedule 1 holds: Schedules 6 and 14 and
    // the daily and casual table use it, and Schedules 2, 3, 4 and 10 and
    // s 12-190 were read for the same years only.
    periods: FromTable(|| keys(PAYG_WITHHOLDING_COEFFICIENTS)),
    review: (
        "2026-11-22",
        "Schedule 2 (NAT 1013, horticultural or shearing industry) of F2024L00664, F2025L00647, F2025L01016 and F2026L00716: using this schedule, working out the withholding amount and its example, resident and foreign resident workers, pay period, using a formula, Table A, rounding and TFN declarations",
    ),
    evidence: evidence(
        "ATO Schedule 2 tax table for the horticultural or shearing industry (NAT 1013)",
        "Example: earnings of $231.50, $30, $108, $69 and $103 by residency and TFN",
        "2026-06-17",
        "2026-11-22",
    ),
    required: &[fields! {
        earnings: "AUD: the worker's total earnings for the pay period, whatever its length",
        tfn_quoted: "boolean: the worker has given a valid TFN (false when no TFN, exemption or application has been given, or 28 days have passed since an application)",
        foreign_resident: "boolean: the worker answered that they are a foreign resident for tax purposes",
        tax_free_threshold_claimed: "boolean: the worker's TFN declaration claims the tax-free threshold; false with a TFN is refused (Schedule 1 applies)",
        working_holiday_maker: "boolean: the worker is a working holiday maker; true is refused (Schedule 15)",
        labour_mobility_scheme: "boolean: the worker is employed under the Seasonal Worker Programme, Pacific Labour Scheme or Pacific Australia Labour Mobility scheme; true is refused",
    }],
    optional: &[],
    // Schedule 2's example: a resident with a TFN earning $231.50.
    examples: fields! {
        year: Text("2026-27"),
        earnings: Text("231.50"),
        tfn_quoted: Flag(true),
        foreign_resident: Flag(false),
        tax_free_threshold_claimed: Flag(true),
        working_holiday_maker: Flag(false),
        labour_mobility_scheme: Flag(false),
    },
};
pub(crate) static UPWARD_VARIATION_WITHHOLDING: Worksheet = Worksheet {
    kind: "upward_variation_withholding",
    periods: FromTable(|| keys(PAYG_WITHHOLDING_COEFFICIENTS)),
    review: (
        "2026-11-22",
        "Schedule 14 (NAT 5441, an agreement to increase withholding) of F2024L00664, F2025L00647, F2025L01016 and F2026L00716: using this schedule, how to work out the withholding amount and its example; Schedule 1 as payg_withholding records",
    ),
    evidence: evidence(
        "ATO Schedule 14 table of additional amounts to withhold (NAT 5441)",
        "Example: $563.00 weekly, $33 plus $50, $83 (2026-27); $39 plus $50 in the 2024 and 2025 schedules",
        "2026-06-17",
        "2026-11-22",
    ),
    required: &[
        PAYG_INPUTS,
        fields! {
            additional_amount: "AUD: the additional amount for the pay period the payee asked, in writing, to have withheld",
        },
    ],
    optional: &[
        PAYG_OPTIONS,
        fields! {
            study_loan: "boolean, whether the payee declared a study and training support loan debt and claimed no Medicare levy reduction for a spouse or dependants and low family income; true adds Schedule 8's component (for scale 1, no tax-free threshold, and scales 2, 3, 5 and 6) for 2026-27 and 2025-26 pays made from 24 September 2025; not with scale 4 or medicare_adjustment_children; omit for false",
            pay_date: WITHHOLDING_PAY_DATE,
        },
    ],
    // Schedule 14's example: $563.00 weekly on scale 2 and $50 more.
    examples: fields! {
        year: Text("2026-27"),
        earnings: Text("563.00"),
        pay_period: Text("weekly"),
        scale: Whole(2),
        additional_amount: Text("50.00"),
    },
};
