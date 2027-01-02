// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use super::super::Example::{Flag, Json, Text, Whole};
use super::Periods::Fixed;
use super::{
    Worksheet, YEARS_2017_TO_2027, YEARS_2020_TO_2027, YEARS_2024_TO_2027, YEARS_2025_TO_2027,
    evidence,
};

pub(crate) static GST: Worksheet = Worksheet {
    kind: "gst",
    // The GST rate (GST Act s 9-70) has no year; the years are those read.
    periods: Fixed(&["2025-26", "2026-27", "2027-28"]),
    review: ("2026-09-10", "GST fast facts: Charging GST"),
    evidence: evidence(
        "tax-examples-gst-and-other-indirect-taxes",
        "12-020",
        "2026-06-30",
        "2026-09-15",
    ),
    required: &[fields! {
        amount: "AUD",
        gst_inclusive: "boolean",
    }],
    optional: &[],
    examples: fields! {
        amount: Text("1100.00"),
        gst_inclusive: Flag(true),
    },
};
pub(crate) static GST_MARGIN_SCHEME: Worksheet = Worksheet {
    kind: "gst_margin_scheme",
    // Division 75 sets no figure by year; the years are gst's.
    periods: Fixed(&["2025-26", "2026-27", "2027-28"]),
    review: (
        "2026-11-19",
        "GST Act ss 9-90, 11-5, 75-5, 75-10, 75-11, 75-12, 75-13, 75-14, 75-15, 75-20, 75-35 and 195-1 ('approved valuation', 'long-term lease', 'margin scheme'), from the ATO's legal database; GSTR 2006/8 (paras 15 to 39F: the agreement, a conditional agreement, ineligible supplies and examples 1 and 2); the ATO's 'GST and the margin scheme' (last updated 19 August 2021)",
    ),
    evidence: evidence(
        "tax-examples-gst-and-other-indirect-taxes",
        "12-200",
        "2026-06-30",
        "2026-11-19",
    ),
    required: &[fields! {
        interest: "freehold_interest, stratum_unit, long_term_lease (at least 50 years, GST Act s 195-1) or other: what the supply sells or grants (s 75-5(1))",
        agreement: "written_on_or_before_supply, written_in_further_period_allowed (within a further period the Commissioner allowed) or none: the written agreement between you and the recipient that the margin scheme is to apply (s 75-5(1) and (1A))",
        acquisition: "how you acquired the entire interest, unit or lease: taxable_supply_under_margin_scheme, taxable_supply_without_margin_scheme (ineligible: s 75-5(3)(a)), other_supply_from_1_july_2000 (a supply on or after 1 July 2000 that was not a taxable supply, such as a purchase from a seller not registered for GST) or before_1_july_2000 (acquired, or contracted to acquire, before 1 July 2000: GSTR 2006/8 para 39A, and not through a taxable supply on which the GST was worked out without the margin scheme, such as a pre-1 July 2000 contract settled later as a fully taxable supply, which is taxable_supply_without_margin_scheme); refused with the provisions that apply: gst_group_member, joint_venture_operator, inheritance, gst_free_going_concern, gst_free_farm_land, associate, gst_free_government_land and part_through_ineligible_supply",
        consideration: "AUD, the consideration for the supply, the GST-inclusive price (s 75-10(2))",
        recipient_associate: "boolean, true when the recipient is your associate at the time of the supply; refused, as s 75-13 then works the margin from the GST inclusive market value",
        method: "consideration (the consideration for your acquisition: s 75-10(2)) or approved_valuation (for an interest acquired before 1 July 2000 only: s 75-10(3)). For an interest acquired before 1 July 2000, consideration states that no approved valuation as at the day s 75-10(3) fixes has been made: once one has, s 75-10(3) works the margin from it",
    }],
    optional: &[fields! {
        acquisition_consideration: "AUD, with method consideration and then required: the consideration you gave for acquiring the entire interest, unit or lease, without improvements, development work, legal fees, stamp duty or other acquisitions in relation to the property (GST Act ss 75-10(2) and 75-14)",
        unpaid_acquisition_consideration: "AUD, with method consideration and then required: the part of acquisition_consideration not yet paid when you make the supply, 0.00 when paid in full (s 75-12)",
        approved_valuation: "AUD, with method approved_valuation and then required: a valuation of the entire interest, unit or lease made in accordance with the Commissioner's requirements (s 75-35), as at valuation_day",
        valuation_day: "YYYY-MM-DD date, with method approved_valuation and then required: the day the valuation is as at, which s 75-10(3) fixes: 1 July 2000 (items 1 and 3), the date of effect of your registration or the earlier day you applied (item 2), or the day of the supply (item 4)",
        registered_on_1_july_2000: "boolean, with method approved_valuation and then required: true when you were registered or required to be registered for GST on 1 July 2000 (s 75-10(3) item 2)",
        government_unimproved_on_1_july_2000: "boolean, with method approved_valuation and then required: true when you are the Commonwealth, a State or a Territory and there were no improvements on the land or premises on 1 July 2000 (s 75-10(3) item 4)",
        improved_on_1_july_2000: "boolean, required for later registration under item 2: true if the land or premises had improvements on 1 July 2000. Overlapping items 2 and 3 need separate review",
        registration_effective_day: "YYYY-MM-DD date, required for later registration under item 2: the date your GST registration took effect",
        applied_for_registration: "boolean, required for later registration under item 2: true if you applied for GST registration, false if you did not apply",
        registration_application_day: "YYYY-MM-DD date, required under item 2 when applied_for_registration is true: the day you applied for GST registration, which may be on or before 1 July 2000",
        supply_day: "YYYY-MM-DD date, required for government land under item 4: the day the taxable supply took place, in year",
        subdivision_share: "decimal, more than 0 and at most subdivision_whole, with subdivision_whole: for a supply of part of the land you acquired, its measure on a reasonable basis such as area or expected sale price (s 75-15)",
        subdivision_whole: "decimal, with subdivision_share: the same measure of all the land you acquired (s 75-15)",
    }],
    // The Library's Joanne Black example (Tax Examples, GST, 12-200):
    // land bought in January 2000, worth $448,000 on 1 July 2000, sold
    // with a house in January 2026 for $640,000.
    examples: fields! {
        interest: Text("freehold_interest"),
        agreement: Text("written_on_or_before_supply"),
        acquisition: Text("before_1_july_2000"),
        consideration: Text("640000.00"),
        method: Text("approved_valuation"),
        recipient_associate: Flag(false),
        approved_valuation: Text("448000.00"),
        valuation_day: Text("2000-07-01"),
        registered_on_1_july_2000: Flag(true),
        government_unimproved_on_1_july_2000: Flag(false),
    },
};
pub(crate) static GST_CREDITABLE_PURPOSE_CHANGE: Worksheet = Worksheet {
    kind: "gst_creditable_purpose_change",
    // GST Act Divisions 129, 131 and 189 read the same in compilation 82
    // (in force on 1 July 2020) and compilation 96 (from 1 January 2026,
    // current on 22 November 2026, with no unincorporated amendments).
    periods: Fixed(YEARS_2020_TO_2027),
    review: (
        "2026-11-22",
        "GST Act ss 129-5, 129-10, 129-15, 129-20, 129-25, 129-40, 129-70, 129-75, 129-80 and 129-90 and the s 195-1 definition of GST exclusive value, compilation 96 (C2026C00081, from 1 January 2026), against compilation 82 (C2020C00143, in force on 1 July 2020); GSTR 2000/24 paras 12 to 83",
    ),
    evidence: evidence(
        "GSTR 2000/24",
        "Bill's computer ($300 x (90% - 60%) = $90, paras 57 to 71), the XYZ Credit Union's $1,000 decrease (paras 64 to 72), Elizabeth's $960 (paras 75 to 78) and the adjustment periods of Farmco and Isabelle (paras 30 to 42)",
        "2000-06-28",
        "2026-11-22",
    ),
    required: &[fields! {
        gst_exclusive_value: "AUD: the GST exclusive value of the thing acquired (GST Act s 195-1: 10/11 of the price, for a luxury car excluding the luxury car tax payable on the supply), each thing separately (GSTR 2000/24 para 18)",
        relates_to_business_finance: "boolean: at the acquisition the thing related solely or partly to making financial supplies and was not solely or partly of a private or domestic nature (s 129-10(3))",
        full_input_tax_credit: "AUD: the input tax credit had the acquisition been solely for a creditable purpose (ss 129-70 and 129-75), taking into account Division 19, 21, 133 and 134 adjustments for it (s 129-80; GSTR 2000/24 para 74)",
        intended_or_former_application: "fraction, decimal string from 0 to 1: the extent the thing was acquired for a creditable purpose or, after an earlier Division 129 adjustment, the actual application at the last one (s 129-40(1) step 2)",
        actual_application: "fraction, decimal string from 0 to 1: the extent the thing was applied for a creditable purpose from its acquisition to the end of this tax period (s 129-40(1) step 1)",
        application_basis: "text of 1 to 200 characters: the method and records the 2 applications rest on, such as kilometres or floor area (GSTR 2000/24 paras 50 to 52); echoed, never judged",
        attributed_period_end: "YYYY-MM-DD, the last day of a month: the end of the tax period the acquisition is attributable to, or would be if it were creditable (s 129-20(1)(a))",
        tax_period_months: "integer 1, 3 or 12: your tax periods are calendar months, quarters or the financial year, so one ends on 30 June each year",
    }],
    optional: &[fields! {
        ended_on: "YYYY-MM-DD: the day the thing was disposed of, lost, stolen or destroyed, or the period it was acquired for expired (GST Act s 129-25); refused when it falls in a tax period that itself ends on 30 June, and for the year whose 30 June tax period would be the last one when that period ends before the first adjustment period s 129-20(1) allows",
        division_132_disposal: "boolean, with ended_on only, default false: the disposal gave rise to a Division 132 decreasing adjustment, so the last adjustment period is the last to end before it (s 129-25(2))",
    }],
    // GSTR 2000/24's Bill (paras 57 to 71), 20 years on: a $3,300
    // computer attributable to the quarter to 31 March 2021, 90% intended
    // and 60% actual by 30 June 2022.
    examples: fields! {
        year: Text("2021-22"),
        gst_exclusive_value: Text("3000.00"),
        relates_to_business_finance: Flag(false),
        full_input_tax_credit: Text("300.00"),
        intended_or_former_application: Text("0.9"),
        actual_application: Text("0.6"),
        application_basis: Text("Hours of business use in a computer log"),
        attributed_period_end: Text("2021-03-31"),
        tax_period_months: Whole(3),
    },
};
pub(crate) static GST_ANNUAL_APPORTIONMENT: Worksheet = Worksheet {
    kind: "gst_annual_apportionment",
    periods: Fixed(YEARS_2020_TO_2027),
    review: (
        "2026-11-22",
        "GST Act ss 11-15, 11-30, 131-5, 131-10, 131-15, 131-20, 131-40, 131-50, 131-55 and 131-60, compilation 96 (C2026C00081, from 1 January 2026), against compilation 82 (C2020C00143, in force on 1 July 2020); GST Regulations 2019 compilation 5 (F2025C01015), which specify no other threshold or kind; the ATO's 'Annual private apportionment of GST: Eligibility' (last updated 14 September 2026)",
    ),
    evidence: evidence(
        "GST Act s 131-55 example and the ATO's eligibility page",
        "A $1,100 acquisition at 10% creditable purpose: a $100 credit and, after a $10 Division 19 and a $60 Division 21 adjustment, a $45 increasing adjustment",
        "2026-09-14",
        "2026-11-22",
    ),
    required: &[fields! {
        small_business_entity: "boolean: you are a small business entity (ITAA 1997 s 328-110), other than because of s 328-110(4), for the income year",
        carries_on_business: "boolean: you carry on a business",
        instalment_election: "boolean: an election to pay GST by instalments (GST Act s 162-15) is in effect",
        annual_tax_period_election: "boolean: an annual tax period election (s 151-10) is in effect",
        election_made: "boolean: you have made an annual apportionment election (s 131-10) that has effect at the end of the tax period the credit is attributable to; true with the entity test of s 131-5(1)(a) failing is refused, as whether the election ceased turns on s 131-20(1)(c) or (d); a later instalment or annual tax period election does not end it",
        gst_on_acquisition: "AUD: the GST payable on the supply of the thing acquired, the full input tax credit, taking into account Division 19, 21 and 134 adjustments for it (s 131-55(3) and (4))",
        creditable_purpose: "fraction, decimal string above 0 and at most 1: the extent of creditable purpose (s 11-15); 1 only with part of the consideration",
        car: "boolean: the acquisition is of a car (s 131-50); true is refused",
        reduced_credit_acquisition: "boolean: the acquisition is to any extent a reduced credit acquisition (s 131-40(5)); true is refused",
    }],
    optional: &[fields! {
        gst_turnover: "AUD, required for an entity that is not a small business entity and does not carry on a business, and refused otherwise: its GST turnover (s 188-10), against the $2 million annual apportionment turnover threshold (s 131-5(1)(a)(ii))",
        non_input_taxed_extent: "fraction, decimal string from 0 to 1, default 1: the extent the acquisition does not relate to making input taxed supplies (s 131-40(2)), at least creditable_purpose",
        consideration_extent: "fraction, decimal string above 0 and at most 1, default 1: the extent you provide, or are liable to provide, the consideration (ss 11-30(3) and 131-40(2))",
    }],
    // The GST Act's s 131-55 example: $1,100 at 10% creditable purpose.
    examples: fields! {
        year: Text("2025-26"),
        small_business_entity: Flag(true),
        carries_on_business: Flag(true),
        instalment_election: Flag(false),
        annual_tax_period_election: Flag(false),
        election_made: Flag(true),
        gst_on_acquisition: Text("100.00"),
        creditable_purpose: Text("0.1"),
        car: Flag(false),
        reduced_credit_acquisition: Flag(false),
    },
};
pub(crate) static GST_FINANCIAL_ACQUISITIONS_THRESHOLD: Worksheet = Worksheet {
    kind: "gst_financial_acquisitions_threshold",
    periods: Fixed(YEARS_2020_TO_2027),
    review: (
        "2026-11-22",
        "GST Act ss 11-15(4), 129-5(2), 189-5, 189-10 and 189-15, compilation 96 (C2026C00081, from 1 January 2026), against compilation 82 (C2020C00143, in force on 1 July 2020); GST Regulations 2019 compilation 5 (F2025C01015), which specify no other amount; GSTR 2003/9 paras 12 to 20C and 103 to 118",
    ),
    evidence: evidence(
        "GSTR 2003/9",
        "Cedar's current and future tests (Examples 1A and 2A: $104,550 of $1,100,000, then $131,000 of $1,220,000) and the ABC group (Examples 13 and 14: $3,600 of $69,000, then $10,200 of $99,000)",
        "2003-05-14",
        "2026-11-22",
    ),
    required: &[fields! {
        current_financial_credits: "AUD: the input tax credits for the financial acquisitions (s 189-15: relating to financial supplies other than borrowings) made or likely in the 12 months ending at the end of the month, as if solely for a creditable purpose (s 189-5)",
        current_total_credits: "AUD: the input tax credits for all acquisitions and importations of those 12 months, the financial acquisitions included as if solely for a creditable purpose",
        future_financial_credits: "AUD: the same credits for the financial acquisitions made or likely in the month and the next 11 months (s 189-10)",
        future_total_credits: "AUD: the input tax credits for all acquisitions and importations of those 12 months, the financial acquisitions included",
        gst_group: "boolean: you are a GST group member and the 4 amounts are every member's, counting only acquisitions made, or likely to be made, whilst each was a member (ss 189-5(2) and 189-10(2); GSTR 2003/9 para 108)",
    }],
    optional: &[],
    // GSTR 2003/9's Cedar, Examples 1A and 2A.
    examples: fields! {
        year: Text("2025-26"),
        current_financial_credits: Text("104550.00"),
        current_total_credits: Text("1100000.00"),
        future_financial_credits: Text("131000.00"),
        future_total_credits: Text("1220000.00"),
        gst_group: Flag(false),
    },
};
pub(crate) static GST_FOOD_RETAILER_SAM: Worksheet = Worksheet {
    kind: "gst_food_retailer_sam",
    // GST Act s 38-325, Subdivision 66-A, Division 21 and Subdivision
    // 136-A read the same in compilations 82 and 96.
    // Tax periods from 28 September 2017, when the 2017 food retailer
    // determination (F2017L01274) commenced; the supermarket (F2025L01055)
    // and restaurant (F2026L01275) methods from their own commencement.
    periods: Fixed(YEARS_2017_TO_2027),
    review: (
        "2026-11-24",
        "GST Act Div 123 (ss 123-5, 123-7, 123-10 and 123-15), compilation 96 (C2026C00081, from 1 January 2026); Simplified Accounting Methods Determination 2017 for Retailers who sell Food (F2017L01274, as made); Simplified Accounting Methods - Supermarket and Convenience Stores Determination 2025 (F2025L01055); Simplified Accounting Method for Restaurants, Cafes and Caterers Determination 2026 (F2026L01275), each from the Federal Register of Legislation",
    ),
    evidence: evidence(
        "ATO 'GST for food retailers - simplified accounting methods'",
        "Carlo (business norms), Connie (every tax period), Andrew (two 4-week samples), Valda and Lee (5% basis), Anita (sales percentage) and Anil (purchases snapshot)",
        "2019-10-23",
        "2026-11-24",
    ),
    required: &[fields! {
        method: "business_norms, stock_purchases_every_period, stock_purchases_two_samples, stock_purchases_five_percent, snapshot_every_period, snapshot_two_samples, snapshot_five_percent (F2017L01274), supermarket_sales_percentage (F2025L01055) or restaurant_purchases_snapshot (F2026L01275): the method the retailer has chosen under GST Act s 123-10",
        tax_period_start: "YYYY-MM-DD in the year: the first day of the tax period",
        tax_period_end: "YYYY-MM-DD in the year: the last day of the tax period",
        trading_stock_purchases: "AUD: total trading stock acquisitions for the tax period (on a cash basis, the consideration provided; otherwise, as each determination counts them)",
        eligibility: "object of stated facts: the 2017 methods take same_premises_taxable_and_gst_free_food, sam_turnover and adequate_point_of_sale_equipment, plus projected_gst_free_at_most_5_percent for the 5% methods and retailer_type_definition_met for business_norms; supermarket_sales_percentage takes registered_throughout, mainly_supermarket_or_convenience_range, converted_taxable_sales_under_5_percent, gst_turnover, adequate_point_of_sale_equipment, mainly_sells_fuel and section_7_3_goods_left_out; restaurant_purchases_snapshot takes registered_throughout, restaurant_cafe_or_catering and gst_turnover",
    }],
    optional: &[fields! {
        total_sales: "AUD: total trading sales for the tax period (F2017L01274 s 8 'trading sales'); for supermarket_sales_percentage the total consideration for all goods sold in the period; required except for restaurant_purchases_snapshot",
        retailer_type: "business_norms only: cake_shop, continental_delicatessen, convenience_store, fresh_fish_shop, health_food_shop, hot_bread_shop, rural_convenience_store or pharmacy, as F2017L01274 s 8 defines each",
        stock_role: "converter or reseller (F2017L01274 s 8): required for a convenience store or rural convenience store under business_norms and for the stock purchases methods, which take resellers only",
        fuel_and_post_sales: "AUD, rural_convenience_store only: trading sales for fuel and the Australia Post agency business, deducted first (s 5(2))",
        fuel_and_post_purchases: "AUD, rural_convenience_store only: trading stock acquisitions for fuel and the Australia Post agency business",
        pbs_sales: "AUD, pharmacy only: PBS prescription sales",
        non_pbs_sales: "AUD, pharmacy only: non-PBS prescription sales",
        otc_sales: "AUD, pharmacy only: over-the-counter sales; the 3 sales components add up to total_sales",
        non_pbs_purchases: "AUD, pharmacy only: non-PBS prescription trading stock purchases",
        otc_purchases: "AUD, pharmacy only: over-the-counter trading stock purchases; the 2 purchase components add up to trading_stock_purchases",
        gst_free_purchases: "AUD: actual GST-free trading stock acquisitions for the tax period, for the every tax period and 5% methods (for snapshot_five_percent, this or purchases_sample)",
        gst_free_sales: "AUD, supermarket_sales_percentage only: the total consideration for goods sold as GST-free supplies, from the point-of-sale equipment",
        purchases_sample: "object {start, end, gst_free, total}: a continuous 4-week (28-day) sample of trading stock acquisitions, total and GST-free, in 1 June to 31 July for a tax period in July to December or 1 December to 31 January for one in January to June; under restaurant_purchases_snapshot (F2026L01275 s 7), taken for the first tax period in the 6-month half (or the tax period of trading_started or method_started) and required only then",
        first_tax_period_sample: "object {start, end, gst_free, total}, restaurant_purchases_snapshot only: for a later tax period in the same 6-month half, the 4-week sample already worked out for the first tax period in that half (F2026L01275 s 7 applies that first tax period's GST-free proportion to every tax period in the half)",
        sales_sample: "object {start, end, gst_free, total}, snapshot_two_samples and snapshot_every_period only: a continuous 2-week (14-day) sample of trading sales in the same windows",
        product_lines: "list of 1 to 50 {gst_free_purchases, markup_percent}, the 5% methods only: each product line bought GST-free and resold GST-free in the tax period, with its mark-up as a percentage of cost",
        trading_started: "YYYY-MM-DD, for a business that started trading in the financial year (the 2017 sampled methods and restaurant_purchases_snapshot): under the 2017 methods, replaces only the July to December sample window (1 June to 31 July) with the first 2 months of trading; a January to June tax period for a July to December starter uses 1 December to 31 January (never before trading_started, so an August starter uses a December to January sample rather than September), and a business starting in January to June is refused. Under restaurant_purchases_snapshot, when no 28-day sample fits in 1 June to 31 July or 1 December to 31 January from trading_started, opens the first 2 months of trading when trading starts during the tax period (F2026L01275 s 7(c)), and later tax periods in that half reuse that first tax period's established proportion via first_tax_period_sample (trading starting before the half's first eligible tax period, such as 1 October 2026, is refused unless method_started applies); otherwise uses that ordinary window from trading_started",
        method_started: "YYYY-MM-DD, restaurant_purchases_snapshot only (F2026L01275 s 7(d)): when the retailer started using this method on or after 24 September 2026 in the year. When no 28-day sample fits in the ordinary window from method_started, opens any continuous 4-week period within the tax period in which the method starts (s 7(d)) for purchases_sample, and later tax periods in that half reuse that first tax period's established proportion via first_tax_period_sample (a start before the half's first eligible tax period is refused); omit only when paragraphs (a) and (b) were not prevented by starting to use the method",
    }],
    // The ATO's Andrew: a September quarter with a sample from 1 to 28 June.
    examples: fields! {
        year: Text("2025-26"),
        method: Text("stock_purchases_two_samples"),
        tax_period_start: Text("2025-07-01"),
        tax_period_end: Text("2025-09-30"),
        total_sales: Text("219000.00"),
        trading_stock_purchases: Text("203000.00"),
        stock_role: Text("reseller"),
        purchases_sample: Json(r#"{"start": "2025-06-01", "end": "2025-06-28", "gst_free": "29400.00", "total": "60000.00"}"#),
        eligibility: Json(r#"{"same_premises_taxable_and_gst_free_food": true, "sam_turnover": "850000.00", "adequate_point_of_sale_equipment": false}"#),
    },
};
pub(crate) static GST_GOING_CONCERN: Worksheet = Worksheet {
    kind: "gst_going_concern",
    periods: Fixed(YEARS_2020_TO_2027),
    review: (
        "2026-11-22",
        "GST Act ss 38-325, 38-480, 135-5 and 135-10 and the s 195-1 definition of supply of a going concern, compilation 96 (C2026C00081, from 1 January 2026), against compilation 82 (C2020C00143, in force on 1 July 2020); GSTR 2002/5 paras 13, 14, 168, 169 and 182",
    ),
    evidence: evidence(
        "GSTR 2002/5",
        "The 5 conditions of s 38-325, the written agreement on or before the day of the supply (para 182) and the apportionment of a supply partly outside the arrangement (paras 168 and 169)",
        "2002-10-16",
        "2026-11-22",
    ),
    required: &[fields! {
        for_consideration: "boolean: the supply is for consideration (GST Act s 38-325(1)(a))",
        recipient_registration: "registered, required_to_be_registered or neither: the recipient's GST registration status (s 38-325(1)(b))",
        written_agreement: "on_or_before_supply_day, after_supply_day or none: when the supplier and the recipient agreed in writing that the supply is of a going concern (s 38-325(1)(c); GSTR 2002/5 para 182)",
        all_things_necessary: "boolean: under the arrangement the supplier supplies all of the things necessary for the continued operation of the enterprise (s 38-325(2)(a))",
        carried_on_until_supply: "boolean: the supplier carries on, or will carry on, the enterprise until the day of the supply (s 38-325(2)(b))",
        farm_land: "boolean: the supply is of farm land for farming (Subdivision 38-O); true is refused",
        part_outside_arrangement: "boolean: part of the supply is not under the arrangement (GSTR 2002/5 paras 168 and 169); true is refused",
    }],
    optional: &[],
    // The 5 conditions of GST Act s 38-325 all met.
    examples: fields! {
        year: Text("2025-26"),
        for_consideration: Flag(true),
        recipient_registration: Text("registered"),
        written_agreement: Text("on_or_before_supply_day"),
        all_things_necessary: Flag(true),
        carried_on_until_supply: Flag(true),
        farm_land: Flag(false),
        part_outside_arrangement: Flag(false),
    },
};
pub(crate) static GST_SECOND_HAND_GOODS: Worksheet = Worksheet {
    kind: "gst_second_hand_goods",
    periods: Fixed(YEARS_2020_TO_2027),
    review: (
        "2026-11-22",
        "GST Act ss 66-5, 66-10, 66-15, 66-17 and 66-40 and the s 195-1 definitions of second-hand goods and valuable metal, compilation 96 (C2026C00081, from 1 January 2026), against compilation 82 (C2020C00143, in force on 1 July 2020); GSTD 2012/6 paras 1 to 13",
    ),
    evidence: evidence(
        "GSTD 2012/6",
        "Finance Co's $5,500 vehicle: a notional credit of $500, 1/11 of the consideration (para 7)",
        "2012-08-01",
        "2026-11-22",
    ),
    required: &[fields! {
        consideration: "AUD: the consideration you provide, or are liable to provide, for the acquisition (GST Act s 66-10)",
        acquired_for_sale_or_exchange: "boolean: the goods are acquired for sale or exchange, not manufacture, in the ordinary course of business (s 66-5(1))",
        animals_or_plants: "boolean: the goods are animals or plants, which are not second-hand goods (s 195-1)",
        supply_to_you: "neither, taxable or gst_free: the supply of the goods to you (s 66-5(2)(a))",
        imported: "boolean: you imported the goods (s 66-5(2)(b))",
        by_way_of_hire: "boolean: the supply to you was by way of hire (s 66-5(2)(c))",
        resupply_taxable: "boolean: your supply of the goods is a taxable supply (s 66-5(2)(e))",
        divided_for_resupply: "boolean: you can reasonably be expected to divide the goods before supplying them in 2 or more supplies (s 66-40); true is refused",
        valuable_metal: "boolean: the goods consist to any extent of gold, silver or platinum (s 195-1); true is refused",
        leased_before_sale: "boolean: you lease the goods before you sell them (GSTD 2012/6); true is refused",
    }],
    optional: &[fields! {
        resupply_gst: "AUD, required when consideration is more than $300 and refused otherwise: the GST on your taxable supply of the goods, which caps the credit (GST Act s 66-10(1)(b))",
    }],
    // GSTD 2012/6's $5,500 vehicle, resold for $8,800.
    examples: fields! {
        year: Text("2025-26"),
        consideration: Text("5500.00"),
        acquired_for_sale_or_exchange: Flag(true),
        animals_or_plants: Flag(false),
        supply_to_you: Text("neither"),
        imported: Flag(false),
        by_way_of_hire: Flag(false),
        resupply_taxable: Flag(true),
        resupply_gst: Text("800.00"),
        divided_for_resupply: Flag(false),
        valuable_metal: Flag(false),
        leased_before_sale: Flag(false),
    },
};
pub(crate) static GST_ERROR_CORRECTION: Worksheet = Worksheet {
    kind: "gst_error_correction",
    // Returns lodged from 1 July 2024, under F2023L01284 and the GST Act
    // compilation read on 24 November 2026.
    periods: Fixed(YEARS_2024_TO_2027),
    review: (
        "2026-11-24",
        "F2023L01284 ss 4, 6, 7 and 8 (as made, read on the Federal Register of Legislation); TAA 1953 Sch 1 ss 105-65 and 155-35(2); GST Act Division 93, compilation 96 (C2026C00081, from 1 January 2026); Acts Interpretation Act 1901 ss 2G and 36, compilation 39, applied by Legislation Act 2003 s 13(1)(a)",
    ),
    evidence: evidence(
        "A New Tax System (Goods and Services Tax) (Correcting GST Errors) Determination 2023",
        "Sections 4, 6, 7 and 8 and the s 7 table of debit error time and value limits by current GST turnover; the ATO's 'Types of GST errors' examples (last updated 14 September 2026) give the 18-month day without the s 36(2) move",
        "2023-09-06",
        "2026-11-30",
    ),
    required: &[fields! {
        error_kind: "credit or debit: a mistake that overstated (credit) or understated (debit) the earlier period's assessed net amount (F2023L01284 s 4)",
        earlier_period_start: "YYYY-MM-DD: the first day of the tax period in which the error was made",
        earlier_return_due: "YYYY-MM-DD: the due date of the GST return for that tax period",
        lodged: "YYYY-MM-DD: the day the later GST return correcting the error is lodged, in year",
        current_gst_turnover: "AUD: your current GST turnover (the group's for a GST group member), which picks the s 7 table row; read for a debit error only",
        net_debit_errors: "AUD: the debit error amounts less the credit error amounts you include in the later period (s 4 'net sum of the debit errors'); read for a debit error only",
        within_period_of_review: "boolean: the later return is lodged within the period of review for the earlier assessment (s 6(c); TAA 1953 Sch 1 s 155-35)",
        compliance_activity: "boolean: at lodgment the error relates to a matter, or the earlier period is, subject to a compliance activity you were notified of (s 6(d)(i))",
        commissioner_permits: "boolean: the Commissioner has notified you in writing that the error can be corrected under the determination (s 6(d)(ii))",
        already_corrected: "boolean: you have corrected the error, to any extent, in another tax period (s 6(e))",
        reckless_or_intentional: "boolean: the error resulted from recklessness as to, or intentional disregard of, a GST law (s 7(a)); read for a debit error only",
        credit_ceased_under_division_93: "boolean: the mistake relates to an input tax credit whose entitlement ceased under Division 93, which is not an error (s 4(a))",
        unrefundable_under_section_105_65: "boolean: the mistake relates to an amount the Commissioner need not refund under TAA 1953 Sch 1 s 105-65 (continuing to apply to overpaid GST for tax periods starting on or before 30 May 2014), which is not an error (s 4(b))",
    }],
    optional: &[fields! {
        holidays: "list of at most 100 YYYY-MM-DD dates: holidays under Acts Interpretation Act 1901 s 36(3) where the return may be lodged. For debit errors only. Default none",
    }],
    // A debit error of $4,000 by a small business, corrected 10 months
    // after the earlier return was due.
    examples: fields! {
        year: Text("2025-26"),
        error_kind: Text("debit"),
        earlier_period_start: Text("2024-10-01"),
        earlier_return_due: Text("2025-02-28"),
        lodged: Text("2025-12-28"),
        current_gst_turnover: Text("1500000"),
        net_debit_errors: Text("4000.00"),
        within_period_of_review: Flag(true),
        compliance_activity: Flag(false),
        commissioner_permits: Flag(false),
        already_corrected: Flag(false),
        reckless_or_intentional: Flag(false),
        credit_ceased_under_division_93: Flag(false),
        unrefundable_under_section_105_65: Flag(false),
    },
};
pub(crate) static GST_CREDIT_TIME_LIMIT: Worksheet = Worksheet {
    kind: "gst_credit_time_limit",
    periods: Fixed(YEARS_2024_TO_2027),
    review: (
        "2026-11-24",
        "GST Act ss 29-10(1) to (6), 29-80(1), 93-5, 93-10 and 93-15, compilation 96 (C2026C00081, from 1 January 2026); GST Regulations 2019 reg 29-80.01, compilation 5 (F2025C01015)",
    ),
    evidence: evidence(
        "GST Act Division 93 and s 29-10(3)",
        "Sections 29-10(3), 29-80(1), 93-5(1), 93-10(1), (4) and (5) and 93-15, with reg 29-80.01; no ATO example was read",
        "2026-01-01",
        "2026-11-24",
    ),
    required: &[fields! {
        supply_value: "AUD: the value (GST exclusive) of the taxable supply the acquisition relates to; $75 or less needs no tax invoice (GST Act s 29-80(1), reg 29-80.01)",
        return_due: "YYYY-MM-DD: the day the GST return was required for the tax period the credit is attributable to apart from s 29-10(3) (s 93-5(1))",
        tax_invoice_held_from: "YYYY-MM-DD, or not_held: the day you first held the tax invoice",
        return_given: "YYYY-MM-DD: the day you give the GST return that takes the credit into account, in year",
        assessment_date: "YYYY-MM-DD: the day of the assessment that takes the credit into account, not before return_given",
        earlier_attributable_return_given: "boolean: before this return, you already gave a GST return for an earlier tax period to which the credit (with a tax invoice where required) would otherwise have been attributable under GST Act s 29-10(1), (2) or (3)(b) — e.g. an intervening return given whilst holding the tax invoice",
        section_29_10_5_election: "boolean: you notified the Commissioner in the approved form under GST Act s 29-10(4) and (5) electing for the credit (not taken into account in that earlier assessment) to be attributable to this later specified tax period",
        supplier_review_ended_without_invoice: "boolean: the period of review under TAA 1953 Sch 1 s 155-35 for the assessment of the supplier's net amount for the tax period to which GST on the related supply is attributable had ended when you first held a tax invoice (GST Act s 93-15(a) and (b))",
        supplier_gst_accounted_for: "none, partial or full: whether GST on the related supply has been taken into account in the assessment of the supplier's net amount for that tax period (GST Act s 93-15; full means s 93-15 does not bar the credit, none bars it when supplier_review_ended_without_invoice is true, and partial with review ended is refused)",
        special_attribution: "boolean: a Commissioner's determination under s 29-25, or under s 29-10(3) that no tax invoice is required, applies (s 93-10(1)); true is refused",
        section_93_10_exception: "boolean: an exception under s 93-10(4) (amended assessment reversing input-taxed treatment) or s 93-10(5) (timely s 29-70(1B) request to treat a document as a tax invoice agreed after 4 years) applies; true is refused",
    }],
    optional: &[],
    // A $550 acquisition's tax invoice held before the return is given.
    examples: fields! {
        year: Text("2025-26"),
        supply_value: Text("500.00"),
        return_due: Text("2025-10-28"),
        tax_invoice_held_from: Text("2025-09-15"),
        return_given: Text("2025-10-20"),
        assessment_date: Text("2025-10-20"),
        earlier_attributable_return_given: Flag(false),
        section_29_10_5_election: Flag(false),
        supplier_review_ended_without_invoice: Flag(false),
        supplier_gst_accounted_for: Text("none"),
        special_attribution: Flag(false),
        section_93_10_exception: Flag(false),
    },
};
pub(crate) static TOURIST_REFUND: Worksheet = Worksheet {
    kind: "tourist_refund",
    // Departures from 1 November 2025, the GST Regulations 2019 compilation 5
    // read, to 30 June 2027.
    periods: Fixed(YEARS_2025_TO_2027),
    review: (
        "2026-11-24",
        "GST Act s 168-5(1) and (2), compilation 96 (C2026C00081, from 1 January 2026); GST Regulations 2019 regs 168-5.01 to 168-5.11 and 168-5.14, compilation 5 (F2025C01015, from 1 November 2025); WET Act ss 25-5(1) and (2) and 31-10(3), compilation 32 (C2026C00149, from 1 April 2026); WET Regulations 2019 regs 25-5.01 to 25-5.04 (F2019L01154, as made)",
    ),
    evidence: evidence(
        "GST Regulations 2019 Division 168 and WET Regulations 2019 Division 25",
        "Regs 168-5.02 to 168-5.10 (goods, registered supplier, $300, tax invoice, departure, accompanied baggage, 60 days, 30 and 60 minutes), 168-5.11 and 168-5.14 (cash), and 25-5.01 to 25-5.04 (29% of half the price); no ATO or ABF worked example with figures was found",
        "2025-11-01",
        "2026-11-24",
    ),
    required: &[fields! {
        departure_date: "YYYY-MM-DD: the actual day the traveller and every item leave the indirect tax zone (not a scheduled or booked date), from 1 November 2025 and in year; a later actual export day is refused by stating that day",
        departing_by: "aircraft or ship: sets the 30 or 60 minutes of reg 168-5.10(3)",
        crew_or_in_charge_in_employment: "boolean: the traveller leaves in the course of employment as the person in charge or command of, or a member of the crew of, the aircraft or ship (reg 168-5.06); off-duty crew travelling otherwise state false",
        trs_port: "boolean: the traveller leaves at an airport or seaport at which the tourist refund scheme is administered (reg 168-5.07)",
        accompanied_baggage: "boolean: the goods leave with the traveller as accompanied baggage (s 168-5(1)(c))",
        minutes_before_departure: "integer, 0 to 10,080 (a software limit): how many minutes before the scheduled departure the traveller completed compliance with reg 168-5.10(1) or (2) (reg 168-5.10(3))",
        verification_complied: "boolean: the traveller presented the tax invoice and what an officer requested, or lodged a completed claim with the tax invoice where the facility allows it, and for goods checked in holds the tax invoice endorsed as checked in, requested beforehand in the approved manner (reg 168-5.10(1), (2), (4) and (5))",
        acquired_by_traveller: "boolean: the traveller made the acquisition (s 168-5(1)(a))",
        supplier_registered: "boolean: the supplier, one entity for every item (a software limit), was registered for GST when the goods were acquired (reg 168-5.03)",
        items: "list of 1 to 1,000 objects, the goods acquired from that supplier, each with date (YYYY-MM-DD, the day of acquisition, not after departure_date), price (AUD, the GST-inclusive price paid), taxable_supply (boolean: the supply is a taxable supply), gst (AUD, the established GST payable on that supply after the invoice's rounding under GST Act s 9-90, at most one eleventh of price; nil only where it rounds to nil or the supply is not taxable), goods (general, wine, other_alcohol or tobacco, which covers tobacco products; wine as the WET Act defines it), wine_tax_borne and wine_tax_refunded_or_credited (booleans, with wine only: wine tax is taken to have been borne, and none of it was refunded, credited or the basis of a wine tax credit entitlement, WET Act s 31-10; true for the second is refused), tax_invoice (boolean: a valid tax invoice) and partly_consumed (boolean)",
    }],
    optional: &[],
    // An aircraft passenger 45 minutes early with $330 of goods and $100 of
    // wine from one supplier: $39.09 of GST and $14.50 of wine tax.
    examples: fields! {
        year: Text("2025-26"),
        departure_date: Text("2026-03-20"),
        departing_by: Text("aircraft"),
        crew_or_in_charge_in_employment: Flag(false),
        trs_port: Flag(true),
        accompanied_baggage: Flag(true),
        minutes_before_departure: Whole(45),
        verification_complied: Flag(true),
        acquired_by_traveller: Flag(true),
        supplier_registered: Flag(true),
        items: Json(r#"[{"date": "2026-03-10", "price": "330.00", "taxable_supply": true, "gst": "30.00", "goods": "general", "tax_invoice": true, "partly_consumed": false}, {"date": "2026-03-10", "price": "100.00", "taxable_supply": true, "gst": "9.09", "goods": "wine", "wine_tax_borne": true, "wine_tax_refunded_or_credited": false, "tax_invoice": true, "partly_consumed": false}]"#),
    },
};
pub(crate) static GST_BAD_DEBT: Worksheet = Worksheet {
    kind: "gst_bad_debt",
    periods: Fixed(YEARS_2020_TO_2027),
    review: (
        "2026-11-22",
        "GST Act ss 21-5, 21-10, 21-15, 21-20, 136-5, 136-10 and 136-30 and the s 195-1 definition of overdue, compilation 96 (C2026C00081, from 1 January 2026), against compilation 82 (C2020C00143, in force on 1 July 2020); GSTR 2000/2 paras 49AA to 75",
    ),
    evidence: evidence(
        "GSTR 2000/2",
        "Marcus's $50 on a $550 debt overdue 12 months (paras 49AA to 53), ABC Pty Ltd's $24 at 40% taxable (para 55), Isabella's $60 at 60% creditable purpose (paras 69 and 70) and Y's $100 at a 25% extent of consideration (para 72)",
        "2000-03-29",
        "2026-11-22",
    ),
    required: &[fields! {
        party: "supplier or recipient: you made the supply (ss 21-5 and 21-10) or the acquisition (ss 21-15 and 21-20)",
        event: "written_off, overdue_12_months or recovered: the debt, or part of it, is written off as bad (by the supplier), has been overdue for 12 months or more, or is recovered by the supplier or paid by the recipient after the earlier adjustment",
        amount: "AUD, GST inclusive: the amount written off, overdue for 12 months or more, recovered or paid",
        taxable_or_creditable: "boolean: for a supplier, the supply was a taxable supply (s 21-5(1)(a)); for a recipient, a creditable acquisition for consideration (s 21-15(1)(a))",
        cash_basis: "boolean: you account on a cash basis (ss 21-5(2) and 21-15(2)); Division 159 on changing basis is not applied",
        special_rule: "none, taxable_at_less_than_one_eleventh (Subdivision 136-B, such as the margin scheme), gambling_supply (Division 126), debt_assigned (GSTR 2000/2 para 47), transition_act_s15g (GST Transition Act s 15G) or incapacitated_entity_representative (Division 58): any but none is refused",
    }],
    optional: &[fields! {
        attributed: "boolean, required with event written_off or overdue_12_months and refused with recovered: the GST on the supply (supplier) or the input tax credit (recipient) was attributed to an earlier tax period, or is attributed to the one in which the debt is written off or you become aware of it (GSTR 2000/2 paras 15 and 21)",
        overdue_from: "YYYY-MM-DD, required with event overdue_12_months and refused otherwise: the first day the debt was overdue (GST Act s 195-1)",
        as_at: "YYYY-MM-DD, required with event overdue_12_months and refused otherwise: the day the debt is tested; overdue for 12 months or more from 12 months after overdue_from",
        prior_adjustment: "boolean, required with event recovered and refused otherwise: you had the s 21-5 or s 21-15 adjustment for the debt (ss 21-10(a) and 21-20(a))",
        taxable_proportion: "fraction, decimal string from 0 to 1, supplier only: the taxable proportion of a partly taxable supply (s 136-5); omit for a wholly taxable supply",
        creditable_purpose: "fraction, decimal string from 0 to 1, recipient only: the extent of creditable purpose last used for the credit or a Division 129 adjustment (s 136-10(1)); omit for a wholly creditable acquisition",
        consideration_extent: "fraction, decimal string from 0 to 1, recipient only: the extent you are liable to provide the consideration (s 136-10(1)); for part of a debt, your share of what remains outstanding (GSTR 2000/2 para 71)",
        reduced_credit_acquisition: "boolean, required for a recipient and refused for a supplier: the acquisition is a reduced credit acquisition (s 136-10(2)); true is refused",
        annual_apportionment: "boolean, required for a recipient and refused for a supplier: the credit was worked out under Division 131 (s 136-10(3)); true is refused",
    }],
    // GSTR 2000/2's Marcus (paras 49AA to 53), 20 years on.
    examples: fields! {
        year: Text("2021-22"),
        party: Text("supplier"),
        event: Text("overdue_12_months"),
        amount: Text("550.00"),
        taxable_or_creditable: Flag(true),
        cash_basis: Flag(false),
        special_rule: Text("none"),
        attributed: Flag(true),
        overdue_from: Text("2021-04-16"),
        as_at: Text("2022-04-16"),
    },
};
