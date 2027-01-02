// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

/// Resident tax rates for the income years before [`RESIDENT_TAX_SCALES`](super::RESIDENT_TAX_SCALES), in
/// its form, for the recent accrual years of `lump_sum_arrears_tax_offset`
/// and, from 2019-20, for `resident_tax`: the ATO's "Tax rates – Australian
/// resident" (last updated 13 August 2026), read on 16 November 2026, for a
/// full-year resident entitled to the whole tax-free threshold. The 2019-20 to
/// 2023-24 rows equal Income Tax Rates Act 1986 Schedule 7 Part I clause 1's
/// tables in compilations 54 (6 July 2019, in force through 2019-20), 57
/// (15 October 2020) and 62 (1 April 2024), read on 26 November 2026. In 2014-15 to 2016-17, the temporary budget repair
/// levy years (Income Tax (Transitional Provisions) Act 1997 s 4-11(5)), the
/// last row is that levy: extra income tax of 2% on taxable income above
/// $180,000 (s 4-11(1) and Income Tax Rates Act 1986 s 34), which the ATO's
/// tables leave out and which overlaps the 45% row. 2011-12, with its flood
/// levy, and earlier years are not here.
pub const PRIOR_RESIDENT_TAX_SCALES: &[(&str, &[(i64, Option<i64>, &str)])] = &[
    ("2012-13", &SCALE_2012_13),
    ("2013-14", &SCALE_2012_13),
    ("2014-15", &SCALE_2014_15),
    ("2015-16", &SCALE_2014_15),
    (
        "2016-17",
        &[
            (18200, Some(37000), "0.19"),
            (37000, Some(87000), "0.325"),
            (87000, Some(180000), "0.37"),
            (180000, None, "0.45"),
            (180000, None, "0.02"),
        ],
    ),
    (
        "2017-18",
        &[
            (18200, Some(37000), "0.19"),
            (37000, Some(87000), "0.325"),
            (87000, Some(180000), "0.37"),
            (180000, None, "0.45"),
        ],
    ),
    ("2018-19", &SCALE_2018_19),
    ("2019-20", &SCALE_2018_19),
    ("2020-21", &SCALE_2020_21),
    ("2021-22", &SCALE_2020_21),
    ("2022-23", &SCALE_2020_21),
    ("2023-24", &SCALE_2020_21),
];
const SCALE_2012_13: [(i64, Option<i64>, &str); 4] = [
    (18200, Some(37000), "0.19"),
    (37000, Some(80000), "0.325"),
    (80000, Some(180000), "0.37"),
    (180000, None, "0.45"),
];
const SCALE_2014_15: [(i64, Option<i64>, &str); 5] = [
    (18200, Some(37000), "0.19"),
    (37000, Some(80000), "0.325"),
    (80000, Some(180000), "0.37"),
    (180000, None, "0.45"),
    (180000, None, "0.02"),
];
const SCALE_2018_19: [(i64, Option<i64>, &str); 4] = [
    (18200, Some(37000), "0.19"),
    (37000, Some(90000), "0.325"),
    (90000, Some(180000), "0.37"),
    (180000, None, "0.45"),
];
const SCALE_2020_21: [(i64, Option<i64>, &str); 4] = [
    (18200, Some(45000), "0.19"),
    (45000, Some(120000), "0.325"),
    (120000, Some(180000), "0.37"),
    (180000, None, "0.45"),
];

pub const CARRY_FORWARD_BALANCE_LIMIT: &str = "500000";

/// Statutory or benchmark interest rate by FBT year ended 31 March, for the
/// car operating cost method's deemed interest. Its keys are both car
/// worksheets' supported years; the 20% statutory rate applies in each.
pub const FBT_BENCHMARK_INTEREST_RATES: &[(&str, &str)] = &[("2026", "0.0862"), ("2027", "0.0827")];

/// Car parking threshold by FBT year ended 31 March, from the ATO's FBT rates
/// and thresholds page, read on 15 November 2026: the ATO publishes it there
/// and not in a taxation determination. Its keys are the car parking
/// worksheet's supported years.
pub const FBT_CAR_PARKING_THRESHOLDS: &[(&str, &str)] = &[("2026", "11.03"), ("2027", "11.48")];

/// The in-house property inputs the expense payment and property worksheets
/// share: they take them only under the in-house methods.
pub(super) const FBT_LOWEST_PRICE: &str = "AUD, in_house_trade_price and in_house_public_price only and required there: the lowest price at which the provider sold identical property it manufactured, produced, processed or treated, at or about the provision time under an arm's length transaction, to manufacturers, wholesalers or retailers (FBTAA s 42(1)(a)(i)), or failing any such sale the lowest it could reasonably be expected to have sold it for, or to members of the public in similar circumstances (s 42(1)(a)(ii))";
pub(super) const FBT_ARMS_LENGTH_PRICE: &str = "AUD, in_house_acquired only and required there: the provider's cost price for property it acquired in the ordinary course of business under an arm's length transaction, otherwise what it could reasonably be expected to have paid under one (FBTAA s 42(2))";
pub(super) const FBT_IN_HOUSE_REDUCTION: &str = "AUD from 0 to 1000.00, every in-house method but in_house_salary_packaging and required there: the part of the employee's $1,000 in-house reduction for the FBT year (FBTAA s 62) their other in-house fringe benefits have not used; 1000.00 for their only in-house fringe benefit";

/// Housing indexation factors by FBT year ended 31 March and State or
/// Territory (FBTAA s 28), from Table 11 of the ATO's FBT rates and thresholds
/// page (last updated 20 May 2026), read on 15 November 2026: the ATO
/// publishes them there and not in a taxation determination. Its keys are the
/// housing worksheet's supported years.
pub const FBT_HOUSING_INDEXATION: &[(&str, [(&str, &str); 8])] = &[
    (
        "2026",
        [
            ("NSW", "1.076"),
            ("VIC", "1.066"),
            ("QLD", "1.076"),
            ("SA", "1.060"),
            ("WA", "1.100"),
            ("TAS", "0.988"),
            ("NT", "1.031"),
            ("ACT", "1.010"),
        ],
    ),
    (
        "2027",
        [
            ("NSW", "1.040"),
            ("VIC", "1.044"),
            ("QLD", "1.051"),
            ("SA", "1.051"),
            ("WA", "1.073"),
            ("TAS", "0.999"),
            ("NT", "1.029"),
            ("ACT", "1.007"),
        ],
    ),
];

/// SISR Schedule 7 factors as (lowest age, factor), oldest band first.
pub const PENSION_MINIMUM_FACTORS: [(i64, &str); 7] = [
    (95, "0.14"),
    (90, "0.11"),
    (85, "0.09"),
    (80, "0.07"),
    (75, "0.06"),
    (65, "0.05"),
    (0, "0.04"),
];

/// The beneficiary tax offset's amounts (Income Tax Assessment (1936 Act)
/// Regulations 2025 s 13(2) and (3), and the 2015 Regulation s 13): $6,000,
/// and the threshold at the upper conclusion of the lowest marginal tax rate,
/// the top of item 1 of Income Tax Rates Act 1986 Sch 7 Part I, $45,000 for
/// each year 2020-21 to 2026-27 (compilations 61 and 66).
pub const BENEFICIARY_LOWER_THRESHOLD: i64 = 6_000;
pub const BENEFICIARY_UPPER_THRESHOLD: i64 = 45_000;

/// The invalid and invalid carer tax offset by year: the indexed amount
/// (ITAA 1997 s 61-30), the ATO's daily rate for part of the year and the
/// FTB Part B income limit (s 61-20), from the ATO's T5 Invalid and invalid
/// carer instructions for 2021 to 2026, read on 22 November 2026.
pub const INVALID_CARER_OFFSET: &[(&str, [&str; 3])] = &[
    ("2020-21", ["2816", "7.72", "100000"]),
    ("2021-22", ["2833", "7.76", "100900"]),
    ("2022-23", ["2943", "8.06", "104432"]),
    ("2023-24", ["3152", "8.61", "112578"]),
    ("2024-25", ["3300", "9.04", "117194"]),
    ("2025-26", ["3396", "9.30", "120007"]),
];

/// The net medical expenses tax offset's lower and higher phase-in limits
/// (ITAA 1936 s 159Q(5) and (6), indexed), from the ATO's T5 Total net medical
/// expenses instructions for 2017, 2018 and 2019, read on 22 November 2026.
pub const NET_MEDICAL_LIMITS: &[(&str, [&str; 2])] = &[
    ("2016-17", ["2299", "5423"]),
    ("2017-18", ["2333", "5504"]),
    ("2018-19", ["2377", "5609"]),
];
