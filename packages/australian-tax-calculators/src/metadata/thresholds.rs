// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

/// (general concessional cap, general transfer balance cap) per income year.
pub const CONTRIBUTION_CAPS: &[(&str, (&str, &str))] = &[
    ("2024-25", ("30000", "1900000")),
    ("2025-26", ("30000", "2000000")),
    ("2026-27", ("32500", "2100000")),
];

/// The general concessional contributions cap (ITAA 1997 s 291-20(2)) for the
/// earlier income years whose unused cap `contribution_caps` carries forward,
/// from 2018-19 (s 291-20(7)): Table 1.1 of the ATO's 'Contributions caps'
/// page (last updated 11 September 2026), read on 16 November 2026 at 17:23
/// AEDT. Later years' caps are in [`CONTRIBUTION_CAPS`].
pub const EARLIER_CONCESSIONAL_CAPS: &[(&str, &str)] = &[
    ("2018-19", "25000"),
    ("2019-20", "25000"),
    ("2020-21", "25000"),
    ("2021-22", "27500"),
    ("2022-23", "27500"),
    ("2023-24", "27500"),
];

/// The general transfer balance cap (ITAA 1997 s 294-35(3)) for the years
/// before [`CONTRIBUTION_CAPS`] begins: $1,600,000 for 2017-18, indexed in
/// $100,000 steps (s 960-285), as the CCH note to s 294-35 at the ATO's legal
/// database and the ATO's 'Contributions caps' page (last updated
/// 11 September 2026) give them, read on 22 November 2026.
pub const EARLIER_TRANSFER_BALANCE_CAPS: &[(&str, &str)] = &[
    ("2017-18", "1600000"),
    ("2018-19", "1600000"),
    ("2019-20", "1600000"),
    ("2020-21", "1600000"),
    ("2021-22", "1700000"),
    ("2022-23", "1700000"),
    ("2023-24", "1900000"),
];

/// Study loan repayment thresholds: minimum, step, printed base, flat-from.
pub const STUDY_LOAN_REPAYMENT_THRESHOLDS: &[(&str, [(&str, &str); 4])] = &[
    (
        "2025-26",
        [
            ("minimum", "67000"),
            ("step", "125000"),
            ("printed_base", "8700"),
            ("flat_from", "179286"),
        ],
    ),
    (
        "2026-27",
        [
            ("minimum", "69528"),
            ("step", "129717"),
            ("printed_base", "9028"),
            ("flat_from", "186051"),
        ],
    ),
];
pub const STUDY_LOAN_REPAYMENT_RATES: [(&str, &str); 3] =
    [("lower", "0.15"), ("upper", "0.17"), ("flat", "0.10")];

/// Medicare levy (threshold amount, phase-in limit) for a single person. Act
/// No. 58, 2026, Sch 5 item 14 applies the s 3(1) figures to 2025-26 and later
/// years, so 2026-27 and 2027-28 have the 2025-26 figures until an amendment
/// changes them.
pub const MEDICARE_LOW_INCOME_THRESHOLDS: &[(&str, (&str, &str))] = &[
    ("2024-25", ("27222", "34027")),
    ("2025-26", ("28011", "35013")),
    ("2026-27", ("28011", "35013")),
    ("2027-28", ("28011", "35013")),
];
/// The same for a person entitled to the seniors and pensioners tax offset:
/// s 3(1) as Act No. 28, 2025, Sch 2 (2024-25 and later years) and Act No. 58,
/// 2026, Sch 5 (2025-26 and later years) set it.
pub const MEDICARE_SAPTO_THRESHOLDS: &[(&str, (&str, &str))] = &[
    ("2024-25", ("43020", "53775")),
    ("2025-26", ("44268", "55335")),
    ("2026-27", ("44268", "55335")),
    ("2027-28", ("44268", "55335")),
];
/// s 8(5) and (7), from the same Acts: the family income threshold, the
/// threshold for a person entitled to the seniors and pensioners tax offset,
/// and the increase for each dependent child or student.
pub const MEDICARE_FAMILY_THRESHOLDS: &[(&str, (&str, &str, &str))] = &[
    ("2024-25", ("45907", "59886", "4216")),
    ("2025-26", ("47238", "61623", "4338")),
    ("2026-27", ("47238", "61623", "4338")),
    ("2027-28", ("47238", "61623", "4338")),
];
/// s 6(1), s 7(2) and the 0.08 in the s 8(2) formula.
pub const MEDICARE_LEVY_RATES: [(&str, &str); 3] = [
    ("levy", "0.02"),
    ("shade_in", "0.10"),
    ("family_shade_out", "0.08"),
];

/// The Medicare levy surcharge singles tier 1, 2 and 3 thresholds (Private
/// Health Insurance Act 2007 s 22-35, indexed under s 22-45), from the ATO's
/// 'Medicare levy surcharge income, thresholds and rates' (last updated 22 June
/// 2026), read on 14 November 2026. Its family thresholds are double these.
pub const SURCHARGE_THRESHOLDS: &[(&str, [&str; 3])] = &[
    ("2024-25", ["97000", "113000", "151000"]),
    ("2025-26", ["101000", "118000", "158000"]),
    ("2026-27", ["105000", "123000", "164000"]),
];
/// Tiers 1 to 3: 1% (Medicare Levy Act s 8B(2)), raised by 0.25 and 0.5 of a
/// percentage point for tier 2 and tier 3 earners (s 8B(3) and (4)).
pub const SURCHARGE_RATES: [&str; 3] = ["0.01", "0.0125", "0.015"];
/// The increase in each family threshold for each dependent child after the
/// first, on the same ATO page for each year.
pub const SURCHARGE_CHILD_INCREASE: &str = "1500";

/// The same singles thresholds for the private health insurance rebate's
/// earlier years, from the ATO's 'Income thresholds and rates for the private
/// health insurance rebate' pages for 2021 to 2024 (published 14 May 2025) and
/// its Medicare levy surcharge pages, read on 22 November 2026. PHI Act s 22-35
/// states the 2021-22 and 2022-23 amounts; s 22-45 indexes them from 2023-24.
pub const PHI_EARLIER_THRESHOLDS: &[(&str, [&str; 3])] = &[
    ("2020-21", ["90000", "105000", "140000"]),
    ("2021-22", ["90000", "105000", "140000"]),
    ("2022-23", ["90000", "105000", "140000"]),
    ("2023-24", ["93000", "108000", "144000"]),
];

/// The private health insurance rebate percentages for each adjustment year,
/// keyed by the calendar year of the 1 April it starts on (PHI Act s 22-15(5A)
/// to (5D)): for the oldest insured person under 65, 65 to 69 and 70 or over,
/// the base tier, tier 1 and tier 2 percentages; tier 3 is nil (s 22-15(4)).
/// From the ATO's rates pages for 2020-21 to 2023-24 (published 14 May 2025)
/// and its current page (last updated 22 June 2026), read on 22 November 2026.
/// The percentages from 1 April 2027 were not published.
pub const PHI_REBATE_PERCENTAGES: &[(&str, [[&str; 3]; 3])] = &[
    (
        "2020",
        [
            ["25.059", "16.706", "8.352"],
            ["29.236", "20.883", "12.529"],
            ["33.413", "25.059", "16.706"],
        ],
    ),
    ("2021", PHI_2021_TO_2024),
    ("2022", PHI_2021_TO_2024),
    ("2023", PHI_2021_TO_2024),
    ("2024", PHI_2021_TO_2024),
    (
        "2025",
        [
            ["24.288", "16.192", "8.095"],
            ["28.337", "20.240", "12.143"],
            ["32.385", "24.288", "16.192"],
        ],
    ),
    (
        "2026",
        [
            ["24.118", "16.079", "8.038"],
            ["28.139", "20.098", "12.058"],
            ["32.158", "24.118", "16.079"],
        ],
    ),
];

/// Unchanged from 1 April 2021 to 31 March 2025.
const PHI_2021_TO_2024: [[&str; 3]; 3] = [
    ["24.608", "16.405", "8.202"],
    ["28.710", "20.507", "12.303"],
    ["32.812", "24.608", "16.405"],
];

/// ITAA 1997 s 61-115(1) table, in the Python dict's order.
pub const LOW_INCOME_TAX_OFFSET: [(&str, &str); 7] = [
    ("maximum", "700"),
    ("first_step", "37500"),
    ("first_rate", "0.05"),
    ("second_step", "45000"),
    ("second_amount", "325"),
    ("second_rate", "0.015"),
    ("cut_out", "66667"),
];
pub const LOW_INCOME_TAX_OFFSET_YEARS: [&str; 4] = ["2024-25", "2025-26", "2026-27", "2027-28"];

pub const DIVISION_293: [(&str, &str); 2] = [("threshold", "250000"), ("rate", "0.15")];
pub const DIVISION_293_YEARS: [&str; 4] = ["2024-25", "2025-26", "2026-27", "2027-28"];

/// ITAA 1997 ss 296-30 and 296-35 (2026-27 thresholds; later years are indexed)
/// and the Superannuation (Building a Stronger and Fairer Super System) Imposition
/// Act 2026 s 5.
pub const DIVISION_296: [(&str, &str); 4] = [
    ("large_threshold", "3000000"),
    ("very_large_threshold", "10000000"),
    ("rate", "0.15"),
    ("very_large_rate", "0.10"),
];
pub const DIVISION_296_YEARS: [&str; 1] = ["2026-27"];

/// 2026-27 life benefit termination payment figures: the ETP cap amount (ITAA
/// 1997 s 82-160, indexed), the whole-of-income cap (s 82-10(4)(c)), the
/// genuine redundancy and early retirement scheme base and service amounts
/// (s 83-170(3), indexed), all as the ATO publishes them, and Schedule 11
/// Table A's withholding rates, which include the 2% Medicare levy.
pub const TERMINATION_PAYMENT: [(&str, &str); 7] = [
    ("etp_cap", "270000"),
    ("whole_of_income_cap", "180000"),
    ("base_amount", "13598"),
    ("service_amount", "6801"),
    ("preservation_age_rate", "0.17"),
    ("under_preservation_age_rate", "0.32"),
    ("above_cap_rate", "0.47"),
];
pub const TERMINATION_PAYMENT_YEARS: [&str; 1] = ["2026-27"];

/// The low rate cap amount (ITAA 1997 s 307-345) for the years anyone can be
/// at or above preservation age and under 60: from 1 July 2024 the
/// preservation age is 60 for everyone born after 30 June 1964. The ATO's
/// 'Payments from super', Table 9 (last updated 16 September 2026).
pub const SUPER_LOW_RATE_CAP: [(&str, &str); 4] = [
    ("2020-21", "215000"),
    ("2021-22", "225000"),
    ("2022-23", "230000"),
    ("2023-24", "235000"),
];

/// The untaxed plan cap amount (ITAA 1997 s 307-350): the same page,
/// Table 10; Schedule 12 (2026) gives $1,935,000 for 2026-27.
pub const SUPER_UNTAXED_PLAN_CAP: [(&str, &str); 7] = [
    ("2020-21", "1565000"),
    ("2021-22", "1615000"),
    ("2022-23", "1650000"),
    ("2023-24", "1705000"),
    ("2024-25", "1780000"),
    ("2025-26", "1865000"),
    ("2026-27", "1935000"),
];

/// Unused leave paid on termination: Schedule 7's 32% rate for the parts a tax
/// offset caps at 30% (30% plus the 2% Medicare levy) and its $300 limit for a
/// small post-17 August 1993 payment, its 47% (45% for a foreign resident) of
/// the payment when no TFN is provided (payments from 1 July 2026), and the 5%
/// of pre-16 August 1978 long service leave that ITAA 1997 s 83-80(1) makes
/// assessable.
pub const UNUSED_LEAVE_PAYMENT: [(&str, &str); 5] = [
    ("flat_rate", "0.32"),
    ("pre_1978_assessable_rate", "0.05"),
    ("small_payment", "300"),
    ("no_tfn_rate", "0.47"),
    ("no_tfn_foreign_resident_rate", "0.45"),
];
pub const UNUSED_LEAVE_PAYMENT_YEARS: [&str; 1] = ["2026-27"];

/// Schedule 5 (NAT 3348): the schedules for payments from 1 July 2024, 1 July
/// 2025 and 1 July 2026 state the same methods and limit.
pub const SCHEDULE_5_YEARS: [&str; 3] = ["2024-25", "2025-26", "2026-27"];
/// Methods A and B(ii) limit withholding from an additional payment to 47% of it.
pub const SCHEDULE_5_LIMIT_RATE: &str = "0.47";

/// Schedule 15 (working holiday makers), columns 2 to 5, for a registered
/// employer's payment to a payee who gave a TFN: the payments made to them in
/// the income year before it that each column covers, lowest and highest
/// inclusive in cents ('less than $45,001', 'from $45,001 to $135,000', 'from
/// $135,001 to $190,000' and 'more than $190,000'), with Table A's rate. No
/// column covers $135,000.01 to $135,000.99. The schedules for payments from
/// 1 July 2024 and from 1 July 2026 give the same columns and rates.
pub const WORKING_HOLIDAY_MAKER_COLUMNS: [(Option<&str>, Option<&str>, &str); 4] = [
    (None, Some("45000.99"), "0.15"),
    (Some("45001"), Some("135000"), "0.30"),
    (Some("135001"), Some("190000"), "0.37"),
    (Some("190000.01"), None, "0.45"),
];
/// Schedule 15: 45% of payments to a working holiday maker who gave no TFN.
pub const WORKING_HOLIDAY_MAKER_NO_TFN_RATE: &str = "0.45";
pub const WORKING_HOLIDAY_MAKER_YEARS: [&str; 3] = ["2024-25", "2025-26", "2026-27"];
