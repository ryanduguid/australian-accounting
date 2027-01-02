// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use super::super::Example::{Flag, Json, Text, Whole};
use super::Periods::Fixed;
use super::{Worksheet, YEARS_2020_TO_2027, YEARS_2024_TO_2027, evidence};

pub(crate) static BUSINESS_CAPITAL_EXPENDITURE: Worksheet = Worksheet {
    kind: "business_capital_expenditure",
    // s 40-880 as amended by Act No 92 of 2020 applies to expenditure
    // incurred from 1 July 2020, unamended to compilation 268. It and
    // Subdivision 328-C set no figure by year, and the Register's one later
    // version (1 December 2026) changes neither, so 2027-28 is taken.
    periods: Fixed(&[
        "2020-21", "2021-22", "2022-23", "2023-24", "2024-25", "2025-26", "2026-27", "2027-28",
    ]),
    review: (
        "2026-11-16",
        "ITAA 1997 s 40-880, compilation 268 (1 October 2026), last amended by Act No 92 of 2020 (Schedule 3 items 25 to 27, applied by item 40(7) from 1 July 2020); TR 2011/6, the Commissioner's view, paras 10, 128 to 134, 160 to 212, 318A to 321 and examples 14, 16 to 18, 21 to 25, 40A and 41; Deductions for depreciating assets and capital expenses (last updated 28 August 2026), other capital expenses",
    ),
    evidence: evidence(
        "TR 2011/6",
        "examples 14, 16 to 18, 21 to 25, 40A and 41",
        "2011-11-30",
        "2026-11-16",
    ),
    required: &[fields! {
        items: "list of objects, one for each item of capital expenditure, each stating: amount (AUD); incurred_in (the income year incurred, from 2020-21 to the year asked about); capital (boolean, true: the operator establishes that the outlay is capital; false is refused); business (current, former, proposed or wind_up: s 40-880(2)(a) to (d)); taxable_purpose (decimal fraction from 0 to 1, the extent s 40-880(3) or (4)(a) allows, as the business is, was or is proposed to be carried on for a taxable purpose); exclusions (list of the paragraphs that exclude it, from \"5(a)\" to \"5(j)\", \"8\", \"9(a)\" and \"9(b)\", [] for none; 5(a) and 5(f) are refused). A former or proposed business also states carried_on_by (you or another_entity); another entity's, and wind_up, assessable_income_connection (boolean, s 40-880(4)(b)); a proposed business within_reasonable_time (boolean, s 40-880(7)) and start_up_expense (advice_or_services, government_fees or neither: s 40-880(2A)(b)), with entity_test for the income year incurred unless neither (small_business_entity, covered_by_2b, not_in_business_and_unconnected or none: s 40-880(2A)(c) and (2B)); and 5(d) or 5(f) goodwill_right (boolean, s 40-880(6))",
    }],
    optional: &[],
    examples: fields! {
        year: Text("2026-27"),
        items: Json(r#"[{"amount": "1500.00", "incurred_in": "2025-26", "capital": true, "business": "current", "taxable_purpose": "1", "exclusions": []}, {"amount": "576.00", "incurred_in": "2026-27", "capital": true, "business": "proposed", "carried_on_by": "another_entity", "assessable_income_connection": true, "within_reasonable_time": true, "start_up_expense": "government_fees", "entity_test": "not_in_business_and_unconnected", "taxable_purpose": "1", "exclusions": []}]"#),
    },
};
pub(crate) static BALANCING_ADJUSTMENT: Worksheet = Worksheet {
    kind: "balancing_adjustment",
    // Subdivision 40-D as compiled on 1 October 2026: ss 40-285, 40-325
    // and 40-370 unamended since 2015, s 40-290 given a note by Act No 49 of
    // 2026 pointing to the s 40-291A choice from 2026-27. 2027-28 is refused:
    // Schedule 1 to that Act changes capital gains from 1 July 2027.
    periods: Fixed(YEARS_2024_TO_2027),
    review: (
        "2026-11-18",
        "ITAA 1997 ss 40-25, 40-85, 40-230, 40-285, 40-290, 40-291A, 40-295, 40-300, 40-305, 40-325, 40-370, 104-235, 104-240, 118-5 and 118-10 (its example) and Subdivision 27-B, compilation 268 (1 October 2026), with the endnotes' amendment history; Treasury Laws Amendment (Tax Reform No. 1) Act 2026 (No 49 of 2026), Schedule 4 item 17 (s 40-291A from 2026-27); Guide to depreciating assets 2026, 'What happens if you no longer hold or use a depreciating asset?', its Bridget, Andrew and Louise examples and the car limit formula",
    ),
    evidence: evidence(
        "Guide to depreciating assets 2026; ITAA 1997 s 118-10(1)",
        "Bridget, Andrew and Louise examples; the Gayle example",
        "2026-06-01",
        "2026-11-18",
    ),
    required: &[fields! {
        cost: "AUD, the first and second elements of cost after Subdivision 27-B and, for a car, the car limit (s 40-230)",
        termination_value: "AUD, under ss 40-300 to 40-320 after Subdivision 27-B, before s 40-325",
        asset: "car (ITAA 1997 s 995-1), motor_cycle_or_similar or other",
        years: "list of objects, one for each income year held from the start time to the event, each with income_year (from 2001-02, and for a car from 2015-16, to the event's year), decline_in_value (AUD; for a cents per kilometre year the notional decline of s 40-370(3)) and deduction (AUD, the decline less the s 40-25 reductions); a car's rows also state method (log_book or cents_per_kilometre, which takes no deduction) and days_held (integer from 1 to the days in that income year, 366 when it includes 29 February)",
    }],
    optional: &[fields! {
        car_limit: "for a car only, and then required: null when s 40-230 did not reduce its cost to the car limit, or an object with limit (AUD, the car limit for the financial year in which the car was first used for any purpose), second_element_cost (AUD) and cost_ignoring_car_limit (AUD, the first and second elements ignoring the car limit, after Subdivision 27-B), cost then being limit plus second_element_cost: ITAA 1997 s 40-325",
    }],
    examples: fields! {
        year: Text("2026-27"),
        cost: Text("1000.00"),
        termination_value: Text("600.00"),
        asset: Text("other"),
        years: Json(r#"[{"income_year": "2025-26", "decline_in_value": "300.00", "deduction": "180.00"}, {"income_year": "2026-27", "decline_in_value": "0.00", "deduction": "0.00"}]"#),
    },
};
pub(crate) static DEPRECIATION: Worksheet = Worksheet {
    kind: "depreciation",
    // The pools' rates, the capital works rates and the single-asset
    // methods do not change in these years; the small business pool's low
    // pool value threshold and the instant asset write-off limit do, by year
    // and by date of first use.
    periods: Fixed(YEARS_2020_TO_2027),
    review: (
        "2026-11-23",
        "Decline in value: diminishing value and prime cost methods, with the later-year diminishing value example; taxable use; ITAA 1997 ss 40-70(1), 40-72 and 40-75(1) and (7), base value and the limit on decline in a later year; Guides to depreciating assets 2021 to 2026, the methods and days held in a leap year, with Laura's photocopier in the 2021 and 2024 guides and Paul's refrigerator in the 2023 guide; IT(TP)A 1997 Subdivisions 40-BA and 40-BB, flagged",
    ),
    evidence: evidence(
        "tax-examples-depreciation",
        "6-000, 6-020",
        "2025-06-30",
        "2026-09-15",
    ),
    required: &[fields! {
        cost: "AUD",
        effective_life: "years, decimal string from 0.01 to 1000",
        days: "integer from 0 to 365, or to 366 in 2023-24",
        taxable_use: "fraction, decimal string from 0 to 1",
        method: "method name",
    }],
    optional: &[fields! {
        opening_adjustable_value: "AUD, for a year after the start time only: cost less the decline in value of earlier years, not the deductions; omit in the start year",
    }],
    // 2025-26, the catalogue's example year before 2020-21 to 2024-25 were added.
    examples: fields! {
        year: Text("2025-26"),
        cost: Text("3000.00"),
        effective_life: Text("4"),
        days: Whole(146),
        taxable_use: Text("0.4"),
        method: Text("prime_cost"),
    },
};
pub(crate) static DEPRECIATION_LOW_VALUE_POOL: Worksheet = Worksheet {
    kind: "depreciation_low_value_pool",
    periods: Fixed(YEARS_2020_TO_2027),
    review: (
        "2026-11-22",
        "ITAA 1997 ss 40-425, 40-430, 40-435, 40-440 and 40-445 (ATO legal database); ATO Low-value pool (last updated 26 June 2025), examples 1 to 3 and the closing balance example; Guide to depreciating assets 2026, Working out the decline in value of depreciating assets in a low-value pool and its examples",
    ),
    evidence: evidence(
        "ATO Low-value pool page and Guide to depreciating assets 2026",
        "John's printer: $111 and $1,875, a $1,986 decline and a $3,608 closing balance; then $1,353, a $300 disposal and $1,955",
        "2025-06-26",
        "2026-11-22",
    ),
    required: &[fields! {
        previous_closing_pool_balance: "AUD: the pool's closing pool balance for the previous income year (ITAA 1997 s 40-440(1) step 3(a)); 0.00 in the year the pool starts",
        low_cost_assets: "AUD: the taxable use percentage of the cost of the low-cost assets (cost under $1,000, s 40-425(2)) allocated to the pool for the year",
        low_value_assets: "AUD: the taxable use percentage of the opening adjustable values of the low-value assets (s 40-425(5)) allocated to the pool for the year",
        second_element_costs: "AUD: the taxable use percentage of amounts included for the year in the second element of cost of assets allocated for an earlier year and of low-value assets allocated for the year",
        termination_values: "AUD: the taxable use percentage of the termination values of pooled assets for which a balancing adjustment event happened in the year (s 40-445)",
    }],
    optional: &[],
    // The Guide to depreciating assets 2026's John: $5,000 closing balance
    // for 2024-25 and a $990 printer used 60% for taxable purposes.
    examples: fields! {
        year: Text("2025-26"),
        previous_closing_pool_balance: Text("5000.00"),
        low_cost_assets: Text("594.00"),
        low_value_assets: Text("0.00"),
        second_element_costs: Text("0.00"),
        termination_values: Text("0.00"),
    },
};
pub(crate) static DEPRECIATION_SMALL_BUSINESS_POOL: Worksheet = Worksheet {
    kind: "depreciation_small_business_pool",
    periods: Fixed(YEARS_2020_TO_2027),
    review: (
        "2026-11-22",
        "ITAA 1997 ss 328-185, 328-190, 328-195, 328-200, 328-210 and 328-215 (ATO legal database); IT(TP)A 1997 ss 328-180(6) and 328-181(5); Treasury Laws Amendment (Tax Reform No. 2) Act 2026 (No. 71 of 2026) Sch 2 items 7 and 15; ATO Small business pool calculations (last updated 16 June 2025), examples 2 and 3; Instant asset write-off for eligible businesses (last updated 28 August 2026), table 1; LCR 2021/3, example 13",
    ),
    evidence: evidence(
        "ATO Small business pool calculations, s 328-210(3) and LCR 2021/3",
        "Loretta's 2018-19 pool ($30,000 and $4,200, closing $85,800), Cassidy's Gardens ($15,700 written off) and example 13 ($200,000 written off in 2020-21)",
        "2025-06-16",
        "2026-11-22",
    ),
    required: &[fields! {
        opening_pool_balance: "AUD: the general small business pool's opening pool balance (ITAA 1997 s 328-195), including any s 328-225 adjustment",
        additions: "AUD: the taxable purpose proportions of the adjustable values of assets first used, or installed ready for use, for a taxable purpose in the year and allocated to the pool (s 328-185(4)), not those written off under s 328-180 or temporary full expensing",
        cost_additions: "AUD: the taxable purpose proportion of cost addition amounts for the year for pooled assets (s 328-190(3))",
        termination_values: "AUD: the taxable purpose proportions of the termination values of pooled assets for which a balancing adjustment event happened in the year",
    }],
    optional: &[],
    // The ATO's Loretta (Small business pool calculations, example 2,
    // 2018-19) worked under the same rules in 2025-26.
    examples: fields! {
        year: Text("2025-26"),
        opening_pool_balance: Text("100000.00"),
        additions: Text("28000.00"),
        cost_additions: Text("0.00"),
        termination_values: Text("8000.00"),
    },
};
pub(crate) static INSTANT_ASSET_WRITE_OFF: Worksheet = Worksheet {
    kind: "instant_asset_write_off",
    periods: Fixed(YEARS_2020_TO_2027),
    review: (
        "2026-11-23",
        "ITAA 1997 ss 40-25, 40-82 and 328-180 (ATO legal database); IT(TP)A 1997 ss 40-145, 40-150, 40-160, 40-165, 40-190, 328-180 and 328-181; Treasury Laws Amendment (Tax Reform No. 2) Act 2026 (No. 71 of 2026) Sch 2 items 3 and 15; ATO Instant asset write-off for eligible businesses (last updated 28 August 2026), tables 1 and 2 and the examples; ATO TFE for small business entities using simplified depreciation, example 1",
    ),
    evidence: evidence(
        "ATO Instant asset write-off for eligible businesses; TFE for small business entities using simplified depreciation",
        "Fiona's $6,800 computer at 80% ($5,440) and $700 printer, Jack's $4,500 welder and $220,000 excavator, Daryl's $40,000 ute ($16,000 to the pool) and X Co's $35,000 van",
        "2026-08-28",
        "2026-11-23",
    ),
    required: &[fields! {
        entity: "small_business_simplified (a small business entity that chose the simplified depreciation rules, Subdivision 328-D, for the year it started to hold the asset and the year of first use), medium_business (not a small business entity, with aggregated turnover under $500 million under Subdivision 328-C's tests, for both years; ITAA 1997 s 40-82(4A)) or other",
        acquired: "YYYY-MM-DD: when you first acquired, or started to hold, the asset",
        first_used: "YYYY-MM-DD: when you first used the asset, or had it installed ready for use, for a taxable purpose; in the income year, and not before acquired",
        cost: "AUD: the asset's Division 40 cost at the end of the year of first use (for a medium_business, at the earlier of that and 31 December 2020), GST credits excluded",
        taxable_use: "fraction, decimal string from 0 to 1: the taxable purpose proportion",
    }],
    optional: &[],
    // Rental properties guide 2026, example 29; the day in August 1991 and
    // the undeducted construction expenditure are fabricated.
    // The ATO's Fiona: a $6,800 computer used 80% for business.
    examples: fields! {
        year: Text("2025-26"),
        entity: Text("small_business_simplified"),
        acquired: Text("2025-11-18"),
        first_used: Text("2025-11-18"),
        cost: Text("6800.00"),
        taxable_use: Text("0.8"),
    },
};
pub(crate) static CAPITAL_WORKS: Worksheet = Worksheet {
    kind: "capital_works",
    periods: Fixed(YEARS_2020_TO_2027),
    review: (
        "2026-11-22",
        "ITAA 1997 ss 43-140, 43-145, 43-210 and 43-215 (ATO legal database); ATO Rental properties guide 2026, Capital works deductions, tables 1 and 2 and example 29; Guide to depreciating assets 2026, days held in a leap year",
    ),
    evidence: evidence(
        "ATO Rental properties guide 2026",
        "Example 29: Greg and Suzie's $115,800 at 2.5% for 346 days, $2,744",
        "2026-06-30",
        "2026-11-22",
    ),
    required: &[fields! {
        construction_expenditure: "AUD: your construction expenditure attributable to the part of your area this deduction is for (ITAA 1997 s 43-210 'portion of your CE')",
        construction_start: "YYYY-MM-DD: when the capital works began, from 16 September 1987",
        four_percent_manner: "boolean: the part was used in the 4% manner (s 43-145, including the 4% build to rent manner); only for works begun after 26 February 1992",
        days_used: "integer from 0 to the days of the income year from the later of 1 July and construction_start (365, or 366 in 2023-24, for works begun before the year): the days in the year you owned or leased the part and used it in that manner (the denominator stays 365)",
        taxable_use: "fraction, decimal string from 0 to 1: the extent of the part's use for producing assessable income over those days; use for R&D activities counts too only at 2.5% for capital works other than a hotel or apartment building (s 43-210 step 4(b), s 43-215 step 3(b)), never in the 4% manner (s 43-210 step 2)",
        undeducted_construction_expenditure: "AUD: the undeducted construction expenditure for your area (s 43-235), at most construction_expenditure; the deduction cannot exceed it",
    }],
    optional: &[],
    examples: fields! {
        year: Text("2025-26"),
        construction_expenditure: Text("115800.00"),
        construction_start: Text("1991-08-01"),
        four_percent_manner: Flag(false),
        days_used: Whole(346),
        taxable_use: Text("1"),
        undeducted_construction_expenditure: Text("20000.00"),
    },
};
