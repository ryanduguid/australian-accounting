// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use super::super::Example::{Flag, Text, Whole};
use super::super::{
    PAYG_WITHHOLDING_COEFFICIENTS, TERMINATION_PAYMENT_YEARS, UNUSED_LEAVE_PAYMENT_YEARS, keys,
};
use super::Periods::{Fixed, FromTable};
use super::{PAYG_OPTIONS, STANDARD_PAY_PERIOD, Worksheet, evidence};

pub(crate) static TERMINATION_PAYMENT: Worksheet = Worksheet {
    kind: "termination_payment",
    periods: Fixed(&TERMINATION_PAYMENT_YEARS),
    review: (
        "2026-11-14",
        "ATO Schedule 11, tax table for employment termination payments (from 1 July 2026), Table A and examples 1 to 4; ATO Key superannuation rates, tables 17 and 20; ITAA 1997 ss 82-10, 82-130 to 82-160 and 83-170 to 83-180, compilation 268 (1 October 2026); SISR reg 6.01(2), compilation 159 (1 July 2026)",
    ),
    evidence: evidence(
        "ATO Schedule 11 tax table for employment termination payments",
        "examples 1 to 4",
        "2026-06-17",
        "2026-11-14",
    ),
    required: &[fields! {
        redundancy_payment: "AUD, the genuine redundancy payment (s 83-175) or early retirement scheme payment (s 83-180): the part of the termination payment above what voluntary termination would have paid, excluding salary, wages, unused annual and long service leave and payments in lieu of superannuation; 0.00 for none",
        completed_years_of_service: "integer from 0 to 150, the whole years in the period of employment the redundancy payment relates to (s 83-170(3))",
        excluded_payment: "AUD, the taxable component of any other excluded payment in the termination payment: one that would be a genuine redundancy payment but for the pension age condition, or compensation in a genuine dispute for personal injury, unfair dismissal, harassment or discrimination (s 82-10(6)); not an invalidity payment",
        non_excluded_payment: "AUD, the taxable component of the rest of the termination payment, such as a golden handshake, gratuity, payment in lieu of notice, unused sick leave or rostered days off, or a non-genuine redundancy payment",
        other_taxable_payments: "AUD, the taxable payments the payer made to the employee in the income year, excluding this termination payment, such as salary, wages and unused leave paid on termination (Schedule 11 step 1)",
        date_of_birth: "YYYY-MM-DD, the employee's, for their preservation age (SISR reg 6.01(2))",
    }],
    optional: &[],
    examples: fields! {
        redundancy_payment: Text("48000.00"),
        completed_years_of_service: Whole(5),
        excluded_payment: Text("0.00"),
        non_excluded_payment: Text("17678.00"),
        other_taxable_payments: Text("140000.00"),
        date_of_birth: Text("1996-09-01"),
    },
};
pub(crate) static ETP_TAX_FREE_COMPONENT: Worksheet = Worksheet {
    kind: "etp_tax_free_component",
    // ITAA 1997 ss 82-140 to 82-155 set no figure by year; the years whose
    // law was read as compiled on 19 November 2026.
    periods: Fixed(&["2026-27", "2027-28"]),
    review: (
        "2026-11-19",
        "ITAA 1997 ss 82-10(6), 82-140, 82-145, 82-150 and 82-155 and s 995-1(1) 'last retirement day', on the ATO's legal database; ATO 'Tax-free component of ETPs' (last updated 24 July 2025), Jackson's example; ATO Employment termination payment with an invalidity segment worksheet (NAT 71949, June 2014), steps 1 to 9",
    ),
    evidence: evidence(
        "superannuation-superannuation-benefits-termination-payments",
        "8-850",
        "2026-06-30",
        "2026-11-19",
    ),
    required: &[fields! {
        payment: "AUD, the whole life benefit employment termination payment (ITAA 1997 s 82-130), every part of it made because of the termination: such as a golden handshake, compensation, unused sick leave and rostered days off, but not unused annual or long service leave (s 82-135)",
        employment_start: "YYYY-MM-DD, the first day of the employment to which the payment relates, counted",
        termination_date: "YYYY-MM-DD, the day the employment was terminated, counted in the employment days",
        last_retirement_day: "YYYY-MM-DD, the employee's last retirement day (s 995-1(1)): the day the employment would have ended on reaching a particular age or completing a particular period of service, or otherwise the day they would turn 65",
        ill_health: "boolean, true when the payment was made because the employee stopped being gainfully employed, and they stopped because they suffered from ill-health, physical or mental (s 82-150(1)(a) and (b))",
        medical_certification: "boolean, true when 2 legally qualified medical practitioners have certified that, because of the ill-health, the employee is unlikely ever to be gainfully employed in a capacity for which they are reasonably qualified because of education, experience or training (s 82-150(1)(d))",
    }],
    optional: &[],
    // Shaped on the ATO's Jackson example: $102,000, terminated for
    // invalidity a year before the 65th birthday, moved into 2026-27.
    examples: fields! {
        payment: Text("102000.00"),
        employment_start: Text("2013-09-02"),
        termination_date: Text("2026-09-25"),
        last_retirement_day: Text("2027-09-25"),
        ill_health: Flag(true),
        medical_certification: Flag(true),
    },
};
pub(crate) static UNUSED_LEAVE_PAYMENT: Worksheet = Worksheet {
    kind: "unused_leave_payment",
    periods: Fixed(&UNUSED_LEAVE_PAYMENT_YEARS),
    review: (
        "2026-11-16",
        "ATO Schedule 7, tax table for unused leave payments on termination of employment (from 1 July 2026): using this schedule, working out the withholding amount, the rates and labels table, rounding, the marginal rate calculation, normal gross earnings, the long service leave example and when a TFN has not been provided; ITAA 1997 ss 83-10, 83-15 and 83-70 to 83-115, compilation 268 (1 October 2026); ATO STP Phase 2 employer reporting guidelines, 'When an employee transfers or leaves'; Superannuation Guarantee (Administration) Act 1992 ss 6(1) 'ordinary time earnings' and 10A(1), compilation 78 (1 July 2026); ATO 'What payments are qualifying earnings', table 13",
    ),
    evidence: evidence(
        "ATO Schedule 7 tax table for unused leave payments on termination of employment",
        "example: long service leave (Norman)",
        "2026-06-17",
        "2026-11-16",
    ),
    required: &[fields! {
        annual_leave: "AUD, the unused annual leave paid in consequence of the termination (s 83-10(3)(a) and (c)), excluding leave loading",
        leave_loading: "AUD, the leave loading, bonus or other additional payment for that unused annual leave (s 83-10(3)(b))",
        long_service_leave: "AUD, the unused long service leave paid in consequence of the termination (ss 83-70 and 83-75), all periods",
        leave_accrual_start: "YYYY-MM-DD, the first day of the earliest period over which the unused leave paid accrued: for long service leave, its long service leave employment period (s 83-90(4))",
        termination_reason: "normal (resignation, dismissal for inefficiency, retirement and every other reason), genuine_redundancy (s 83-175), early_retirement_scheme (s 83-180) or invalidity (an ETP or super benefit with an invalidity segment, s 82-150); death is refused",
        working_holiday_maker: "boolean, whether the employee is a working holiday maker; true is refused (Schedule 15 covers them)",
        earnings: "AUD, the employee's normal gross earnings: all payments except termination payments in the last full pay period, including taxable allowances, overtime and bonuses, or the year-to-date average pay where pay fluctuates significantly (Schedule 7, 'Normal gross earnings'); not used for scale 4",
        pay_period: STANDARD_PAY_PERIOD,
        scale: "integer 1, 2, 3, 5 or 6, the Schedule 1 scale used for the employee's normal earnings (3 for a foreign resident who gave a TFN), or 4 when no TFN was provided",
    }],
    optional: &[fields! {
        foreign_resident: "boolean, scale 4 only and required there: true for a payee who is a foreign resident (45% withheld), false for a resident (47%)",
        annual_leave_before_18_august_1993: "AUD, the part of annual_leave in respect of employment before 18 August 1993 (s 83-15(b)); required, 0 if none, for a normal termination when leave_accrual_start is before that day and annual_leave is not nil; refused above nil when it is not before that day",
        leave_loading_before_18_august_1993: "AUD, the part of leave_loading in respect of employment before 18 August 1993; required and refused as annual_leave_before_18_august_1993 is",
        long_service_leave_before_16_august_1978: "AUD, the part of long_service_leave attributable to the pre-16/8/78 period (ss 83-90(1) and 83-95 to 83-115); required, 0 if none, when leave_accrual_start is before 16 August 1978 and long_service_leave is not nil, whatever the reason; refused above nil otherwise",
        long_service_leave_16_august_1978_to_17_august_1993: "AUD, the part of long_service_leave attributable to the pre-18/8/93 period, 16 August 1978 to 17 August 1993 (ss 83-90(2) and 83-95 to 83-115); required, 0 if none, for a normal termination when leave_accrual_start is before 18 August 1993 and long_service_leave is not nil; refused above nil when it is not before that day",
    }],
    // Schedule 7's example (Norman), which gives no accrual start: any day
    // before 16 August 1978 gives its 3 long service leave periods.
    examples: fields! {
        annual_leave: Text("0.00"),
        leave_loading: Text("0.00"),
        long_service_leave: Text("22020.00"),
        long_service_leave_before_16_august_1978: Text("780.00"),
        long_service_leave_16_august_1978_to_17_august_1993: Text("6420.00"),
        leave_accrual_start: Text("1977-01-01"),
        termination_reason: Text("normal"),
        working_holiday_maker: Flag(false),
        earnings: Text("1155.00"),
        pay_period: Text("weekly"),
        scale: Whole(2),
    },
};
pub(crate) static DAILY_CASUAL_WITHHOLDING: Worksheet = Worksheet {
    kind: "daily_casual_withholding",
    periods: FromTable(|| keys(PAYG_WITHHOLDING_COEFFICIENTS)),
    review: (
        "2026-11-22",
        "Schedule 1, 'Calculating withholding amounts for payments made on a daily or casual basis', of F2024L00664, F2025L01016 and F2026L00716; the tax table for daily and casual workers (NAT 1024) from 1 July 2024 and from 1 July 2026: using this tax table, working out the withholding amount and its example, using a formula, TFN declarations, claiming tax offsets and foreign residents",
    ),
    evidence: evidence(
        "ATO Tax table for daily and casual workers (NAT 1024)",
        "Example: $193.62 with $500 of tax offsets, $25 less $2 (2026-27); $26 less $2 from 1 July 2024",
        "2026-06-17",
        "2026-11-22",
    ),
    required: &[fields! {
        earnings: "AUD: the payee's earnings for the day",
        tfn_quoted: "boolean: the payee has given a valid TFN",
        foreign_resident: "boolean: the payee answered that they are a foreign resident; true with a TFN is refused",
        tax_free_threshold_claimed: "boolean: the payee has claimed the tax-free threshold, which this table requires when a TFN is quoted",
        working_holiday_maker: "boolean: the payee is a working holiday maker; true is refused (Schedule 15)",
    }],
    optional: &[fields! {
        tax_offsets: "AUD, with a TFN only: the yearly total the payee claimed at the tax offsets questions on their Withholding declaration; the daily value is 0.38% of it",
    }],
    // The daily and casual table's example, without its tax offsets.
    examples: fields! {
        year: Text("2026-27"),
        earnings: Text("193.62"),
        tfn_quoted: Flag(true),
        foreign_resident: Flag(false),
        tax_free_threshold_claimed: Flag(true),
        working_holiday_maker: Flag(false),
    },
};
pub(crate) static NO_ABN_WITHHOLDING: Worksheet = Worksheet {
    kind: "no_abn_withholding",
    periods: FromTable(|| keys(PAYG_WITHHOLDING_COEFFICIENTS)),
    review: (
        "2026-11-22",
        "TAA 1953 Sch 1 ss 12-190 and 15-10 (ATO legal database); Taxation Administration Regulations 2017 ss 4 ('top rate'), 26 and 38, compilations 12 (1 July 2024) and 18 (14 November 2026); A New Tax System (Goods and Services Tax) Regulations 2019 s 29-80.01, compilations 4 and 5; ATO Payments you don't withhold from (last updated 11 June 2025); Rental expenses (Rental properties 2025)",
    ),
    evidence: evidence(
        "ATO Rental expenses (Rental properties 2025) and Payments you don't withhold from",
        "Derek's $1,800 cash job, $846 withheld; Ana's $150 sign and $40 flowers",
        "2025-06-11",
        "2026-11-22",
    ),
    required: &[fields! {
        payment: "AUD: the payment for the supply, including any GST in it",
        gst_included: "AUD: the GST included in the payment, 0.00 for none; at most the payment",
        supply_total_excluding_gst: "AUD: the total of all payments made or to be made for the supply, this one included, disregarding GST (TAA 1953 Sch 1 s 12-190(4)(b))",
    }],
    optional: &[],
    // Rental expenses: Derek's $1,800 cash job with no ABN quoted.
    examples: fields! {
        year: Text("2025-26"),
        payment: Text("1800.00"),
        gst_included: Text("0.00"),
        supply_total_excluding_gst: Text("1800.00"),
    },
};
pub(crate) static ENTERTAINER_WITHHOLDING: Worksheet = Worksheet {
    kind: "entertainer_withholding",
    periods: FromTable(|| keys(PAYG_WITHHOLDING_COEFFICIENTS)),
    review: (
        "2026-11-22",
        "Schedule 3 (NAT 1023, actors, variety artists and other entertainers) of F2024L00664, F2025L00647, F2025L01016 and F2026L00716: using this schedule, working out the withholding amount and its example, using a formula, Tables A and B and Sandra's example, TFN declarations, foreign residents and claiming tax offsets",
    ),
    evidence: evidence(
        "ATO Schedule 3 tax table for actors, variety artists and other entertainers (NAT 1023)",
        "Sandra's 2 performances at $500.35, $42 each (2026-27), $44 in the 2024 and 2025 schedules; $279.35 a day, 3 performances and $500 of tax offsets, $17 ($18)",
        "2026-06-17",
        "2026-11-22",
    ),
    required: &[fields! {
        performances_per_week: "integer from 1: the performer's performances for the week",
        performances_per_day: "integer from 1 to performances_per_week: the performances on the day this payment covers; 1 when each performance is paid separately",
        earnings: "AUD: the performer's earnings for one performance",
        tfn_quoted: "boolean: the performer has given a valid TFN",
        foreign_resident: "boolean: the performer answered that they are a foreign resident; true with a TFN is refused",
        tax_free_threshold_claimed: "boolean: the performer has claimed the tax-free threshold (Table A); false uses Table B",
        working_holiday_maker: "boolean: the performer is a working holiday maker; true is refused (Schedule 15)",
    }],
    optional: &[fields! {
        tax_offsets: "AUD, with a TFN and the tax-free threshold only, and one performance a day: the yearly total the performer claimed on their Withholding declaration",
    }],
    // Schedule 3's example: Sandra's 2 performances at $500.35, one a day.
    examples: fields! {
        year: Text("2026-27"),
        performances_per_week: Whole(2),
        performances_per_day: Whole(1),
        earnings: Text("500.35"),
        tfn_quoted: Flag(true),
        foreign_resident: Flag(false),
        tax_free_threshold_claimed: Flag(true),
        working_holiday_maker: Flag(false),
    },
};
pub(crate) static RETURN_TO_WORK_WITHHOLDING: Worksheet = Worksheet {
    kind: "return_to_work_withholding",
    periods: FromTable(|| keys(PAYG_WITHHOLDING_COEFFICIENTS)),
    review: (
        "2026-11-22",
        "Schedule 4 (return to work payments) of F2024L00664, F2025L00647, F2025L01016 and F2026L00716: using this schedule, working out the withholding amount and George's example, rounding and TFN declarations; TAA 1953 Sch 1 s 12-50 (ATO legal database)",
    ),
    evidence: evidence(
        "ATO Schedule 4 tax table for return to work payments",
        "George's $18,000 return to work payment, $5,760 withheld",
        "2026-06-17",
        "2026-11-22",
    ),
    required: &[fields! {
        payment: "AUD: the return to work payment",
        tfn_quoted: "boolean: the payee has given a valid TFN",
        foreign_resident: "boolean: the payee is a foreign resident; it matters only without a TFN",
        working_holiday_maker: "boolean: the payee is a working holiday maker; true is refused (Schedule 15)",
    }],
    optional: &[],
    // Schedule 4's example: George's $18,000 return to work payment.
    examples: fields! {
        year: Text("2026-27"),
        payment: Text("18000.00"),
        tfn_quoted: Flag(true),
        foreign_resident: Flag(false),
        working_holiday_maker: Flag(false),
    },
};
pub(crate) static ANNUITY_WITHHOLDING: Worksheet = Worksheet {
    kind: "annuity_withholding",
    periods: FromTable(|| keys(PAYG_WITHHOLDING_COEFFICIENTS)),
    review: (
        "2026-11-22",
        "Schedule 6 (NAT 1005, annuities) of F2024L00664, F2025L00647, F2025L01016 and F2026L00716: using this schedule, working out the withholding amount, rounding, Barbara's and Kenneth's examples and TFN declarations; TAA 1953 Sch 1 s 12-80 (ATO legal database); Schedule 1 as payg_withholding records",
    ),
    evidence: evidence(
        "ATO Schedule 6 tax table for annuities (NAT 1005)",
        "Barbara's $1,000 a week less $5,200 over 52, $106 on $900 (2026-27), $111 in the 2024 and 2025 schedules; Kenneth's $850 a fortnight less $1,000 over 10, $4 on $750",
        "2026-06-17",
        "2026-11-22",
    ),
    required: &[fields! {
        payment: "AUD: the annuity payment",
        deductible_amount: "AUD: the deductible amount for the income year (ITAA 1936 s 27H), the payee's share where 2 or more people hold the annuity",
        instalments: "integer 1 to 366: the instalments of the annuity payable in the income year",
        pay_period: "weekly, fortnightly, monthly or quarterly: how often the annuity is paid",
        scale: "integer 1 to 6, as payg_withholding; scale 4 (no TFN) also needs foreign_resident",
    }],
    optional: &[PAYG_OPTIONS],
    // Schedule 6's example 1: Barbara's $1,000 a week, $5,200 over 52.
    examples: fields! {
        year: Text("2026-27"),
        payment: Text("1000.00"),
        deductible_amount: Text("5200.00"),
        instalments: Whole(52),
        pay_period: Text("weekly"),
        scale: Whole(2),
    },
};
pub(crate) static VOLUNTARY_AGREEMENT_WITHHOLDING: Worksheet = Worksheet {
    kind: "voluntary_agreement_withholding",
    periods: FromTable(|| keys(PAYG_WITHHOLDING_COEFFICIENTS)),
    review: (
        "2026-11-22",
        "Schedule 10 (voluntary agreements) of F2024L00664, F2025L00647, F2025L01016 and F2026L00716: using this schedule, how to work out the withholding amount, the CIR and GST rules, Francesca's example and rounding; TAA 1953 Sch 1 s 12-55 (ATO legal database)",
    ),
    evidence: evidence(
        "ATO Schedule 10 tax table for payments made under voluntary agreements",
        "Francesca's CIR of 16.44% applied by agreement, otherwise 20%",
        "2026-06-17",
        "2026-11-22",
    ),
    required: &[fields! {
        payment: "AUD: the payment, including any GST in it",
        gst_included: "AUD: the GST included in the payment, 0.00 for none; at most the payment",
        agreement_in_force: "boolean: a voluntary agreement in the approved form covering the payment is in force (not terminated under s 12-55(3)); false is refused",
        abn_quoted: "boolean: the payee has an ABN in force and it is quoted in the agreement; false is refused",
        agreement_applies_instalment_rate: "boolean: the agreement says the payee's Commissioner's instalment rate applies; true needs instalment_rate",
    }],
    optional: &[fields! {
        instalment_rate: "decimal string from 0 to 100: the payee's Commissioner's instalment rate as a percentage, absent when they have told you they have none",
    }],
    // Schedule 10's example without the term applying Francesca's CIR: 20%.
    examples: fields! {
        year: Text("2026-27"),
        payment: Text("1000.00"),
        gst_included: Text("0.00"),
        agreement_in_force: Flag(true),
        abn_quoted: Flag(true),
        agreement_applies_instalment_rate: Flag(false),
    },
};
