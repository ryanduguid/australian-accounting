// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use super::super::Example::{Flag, Json, Text, Whole};
use super::Periods::Fixed;
use super::{NO_EVIDENCE, Worksheet, YEARS_2025_TO_2027};

pub(crate) static AGE_PENSION: Worksheet = Worksheet {
    kind: "age_pension",
    // Days from 20 September 2025 to 19 March 2027.
    periods: Fixed(YEARS_2025_TO_2027),
    review: (
        "2026-11-27",
        "Social Security Act 1991 compilation 234 (20 September 2026), s 1064(4) to (7) and Modules A, BA, C, E, G and H, and s 1191, and compilation 236 (18 December 2026), s 915 (read on 22 December 2026); Social Security (Administration) Act 1999 compilation 164 (19 September 2026), s 43(5AA) and (5AB) (read on 22 December 2026); DSS Social Security Guide version 1.345 (3 November 2026), 4.2.1.10, 4.2.3, 4.4.1.10, 4.10.3, 5.1.8.10, 5.1.9.10, 5.1.10.20, 5.2.2.10 and 5.2.8.10; Services Australia's age pension income and assets test pages (cut-off points from 20 September 2026)",
    ),
    evidence: NO_EVIDENCE,
    required: &[fields! {
        date: "date, YYYY-MM-DD, within year, from 2025-09-20 to 2027-03-19: the day the fortnightly rate is for",
        relationship: "single or couple: a couple both receiving age pension",
        homeowner: "boolean: the person or partner is a homeowner (s 11)",
        ordinary_income: "AUD per fortnight: ordinary income other than from financial assets, after any work bonus (s 1073AA), the couple's combined for a couple",
        financial_assets: "AUD: the value of financial investments deemed under s 1082, the couple's combined",
        assets: "AUD: the value of assessable assets, financial assets included, the couple's combined (s 1118 disregards the home)",
        facts: "object of booleans, each your statement, not tested: in_australia, not_blind, not_transitional and no_rent_assistance, and for a couple partner_pensioner, every one required true; and each of underage_de_facto, advance_deduction, armed_services_payment, remote_area, pension_supplement_election and quarterly_energy_supplement true or false, with rate_before_november_1986 where armed_services_payment and remote_area_child where remote_area. True refuses underage_de_facto (s 1064(4)), advance_deduction (step 12(a) and (b)), rate_before_november_1986 (s 1064(5)(c)) and remote_area_child (H2); armed_services_payment limits the rate to $3,247.40 a year (s 1064(5)(d), (6) and (7)); remote_area adds the allowance (Module H); pension_supplement_election subtracts the minimum pension supplement amount (BA4) and, as it makes the energy supplement quarterly (s 915), leaves that out too, whatever quarterly_energy_supplement states; quarterly_energy_supplement leaves out the energy supplement (C2)",
    }],
    optional: &[],
    // Fabricated: a single homeowner with savings and a part pension.
    examples: fields! {
        year: Text("2026-27"),
        date: Text("2026-10-01"),
        relationship: Text("single"),
        homeowner: Flag(true),
        ordinary_income: Text("100.00"),
        financial_assets: Text("150000.00"),
        assets: Text("400000.00"),
        facts: Json(r#"{"in_australia": true, "not_blind": true, "not_transitional": true, "no_rent_assistance": true, "underage_de_facto": false, "advance_deduction": false, "armed_services_payment": false, "remote_area": false, "pension_supplement_election": false, "quarterly_energy_supplement": false}"#),
    },
};
pub(crate) static FTB_PART_A: Worksheet = Worksheet {
    kind: "ftb_part_a",
    // The 2025-26 and 2026-27 indexed amounts.
    periods: Fixed(YEARS_2025_TO_2027),
    review: (
        "2026-11-26",
        "A New Tax System (Family Assistance) Act 1999 compilation 124 (1 July 2026), Schedule 1 clauses 1 to 4, 7, 25, 25D, 26, 28, 38A, 38AA, 38AF and 38L to 38N; DSS rates list for 1 July 2026; Services Australia's 'A guide to Australian Government payments' for 20 September to 31 December 2026 (FTB Part A rates and income limits)",
    ),
    evidence: NO_EVIDENCE,
    required: &[fields! {
        children_under_13: "integer from 0 to 20: FTB children under 13 all year",
        children_13_plus: "integer from 0 to 20: FTB children aged 13 or over all year (to 15, or 16 to 19 in secondary study)",
        adjusted_taxable_income: "AUD: the family's adjusted taxable income for the year, a couple's combined (Schedule 3)",
        income_support: "boolean: the individual or partner receives a social security pension or benefit, a service pension, income support supplement or a veteran payment (clause 38L)",
        energy_supplement: "boolean: the family keeps the energy supplement, entitled to FTB on 19 September 2016 without a break since (clauses 6A and 25C)",
        facts: "object of booleans, each your statement, not tested: whole_year, no_maintenance, no_rent_assistance, no_newborn_or_multiple_birth and requirements_met; every one required true",
    }],
    optional: &[],
    // Fabricated: a couple with 2 children under 13.
    examples: fields! {
        year: Text("2026-27"),
        children_under_13: Whole(2),
        children_13_plus: Whole(0),
        adjusted_taxable_income: Text("95000.00"),
        income_support: Flag(false),
        energy_supplement: Flag(false),
        facts: Json(r#"{"whole_year": true, "no_maintenance": true, "no_rent_assistance": true, "no_newborn_or_multiple_birth": true, "requirements_met": true}"#),
    },
};
pub(crate) static FTB_PART_B: Worksheet = Worksheet {
    kind: "ftb_part_b",
    // The 2025-26 and 2026-27 indexed amounts.
    periods: Fixed(YEARS_2025_TO_2027),
    review: (
        "2026-11-26",
        "A New Tax System (Family Assistance) Act 1999 compilation 124 (1 July 2026), Schedule 1 clauses 28B, 28C, 28D, 29, 29AA, 30, 31A, 31B, 32 and 33 and Schedule 3 clause 3(2); DSS rates list for 1 July 2026; Services Australia's 'A guide to Australian Government payments' for 20 September to 31 December 2026 (FTB Part B rates and income limits)",
    ),
    evidence: NO_EVIDENCE,
    required: &[fields! {
        relationship: "single or couple: a couple counts both members' adjusted taxable incomes (Schedule 3 clause 3(2))",
        youngest_child_age: "integer from 0 to 18: the youngest FTB child's age all year (under 5 or 5 or over for the standard rate; 13 or over makes a couple's rate nil unless grandparent; 16 to 18 must be in senior secondary school)",
        adjusted_taxable_income: "AUD: the individual's adjusted taxable income for the year (Schedule 3 clause 2)",
        partner_adjusted_taxable_income: "AUD: the partner's adjusted taxable income for the year; 0.00 for a single individual",
        income_support: "boolean: the individual or partner receives a social security pension or benefit, a service pension, income support supplement or a veteran payment, which lifts the income limit (clause 28B(2))",
        grandparent: "boolean: the individual is a grandparent or great-grandparent of the youngest FTB child (clause 28D(2)); matters only for a couple whose youngest child is 13 or over",
        energy_supplement: "boolean: the family keeps the energy supplement (Part B), entitled to FTB on 19 September 2016 without a break since (clause 29AA)",
        facts: "object of booleans, each your statement, not tested: whole_year, no_parental_leave_pay and general_method, and senior_secondary where the youngest child is 16 or over; every one required true",
    }],
    optional: &[],
    // Fabricated: a couple, youngest child aged 3, secondary earner on $20,000.
    examples: fields! {
        year: Text("2026-27"),
        relationship: Text("couple"),
        youngest_child_age: Whole(3),
        adjusted_taxable_income: Text("95000.00"),
        partner_adjusted_taxable_income: Text("20000.00"),
        income_support: Flag(false),
        grandparent: Flag(false),
        energy_supplement: Flag(false),
        facts: Json(r#"{"whole_year": true, "no_parental_leave_pay": true, "general_method": true}"#),
    },
};
pub(crate) static RENT_ASSISTANCE: Worksheet = Worksheet {
    kind: "rent_assistance",
    // Days from 1 July 2026 to 19 March 2027.
    periods: Fixed(&["2026-27"]),
    review: (
        "2026-11-26",
        "Social Security Act 1991 compilation 234 (20 September 2026), Part 3.7 (ss 1070 to 1070C, 1070K, 1070L, 1070Q, 1070T to 1070X; the Rate A formulas in column 3 of the tables read from the WMF images of the compilation's Word download, Volume 3); DSS Social Security Guide 5.1.7.10 (as at 20 September 2026, read through Firecrawl); Services Australia's 'A guide to Australian Government payments' for 1 July to 19 September 2026 and 20 September to 31 December 2026 (Rent Assistance)",
    ),
    evidence: NO_EVIDENCE,
    required: &[fields! {
        date: "date, YYYY-MM-DD, within year, from 2026-07-01 to 2027-03-19: the day the fortnightly rate is for",
        situation: "single, single_sharer, couple (the partner has no rent increased pension, s 1070W, for a payment under Pension Rate Calculator A, or no rent increased benefit, s 1070X, under Benefit Rate Calculator B), couple_both_receive (the partner has one), illness_separated, respite_care, temporarily_separated or partner_in_gaol",
        fortnightly_rent: "AUD per fortnight: the rent paid or payable, for a couple living together or a separated couple the rent either pays (s 1070V)",
        facts: "object of booleans, each your statement, not tested: rate_calculator, pays_private_rent, no_dependent_children and partner_not_veteran; every one required true",
    }],
    optional: &[],
    // Fabricated: a single renter paying $400 a fortnight.
    examples: fields! {
        year: Text("2026-27"),
        date: Text("2026-10-01"),
        situation: Text("single"),
        fortnightly_rent: Text("400.00"),
        facts: Json(r#"{"rate_calculator": true, "pays_private_rent": true, "no_dependent_children": true, "partner_not_veteran": true}"#),
    },
};
pub(crate) static JOBSEEKER_PAYMENT: Worksheet = Worksheet {
    kind: "jobseeker_payment",
    // Days from 1 July 2026 to 19 March 2027.
    periods: Fixed(&["2026-27"]),
    review: (
        "2026-11-26",
        "Social Security Act 1991 compilation 234 (20 September 2026), s 1068 (Benefit Rate Calculator B) Modules A, B, C, D and G; Social Security (Administration) Act 1999 compilation 164 (19 September 2026), s 43(4) and (5) (read on 22 December 2026); DSS Social Security Guide 5.1.8.20 and 5.1.10.20; Services Australia's 'A guide to Australian Government payments' for 1 July to 19 September 2026 and 20 September to 31 December 2026 (JobSeeker Payment, Module D, Module I, Pharmaceutical Allowance); DSS 'Social Security Payment Parameters: 1 January 2027 indexation' (Pharmaceutical Allowance), read on 23 December 2026",
    ),
    evidence: NO_EVIDENCE,
    required: &[fields! {
        date: "date, YYYY-MM-DD, within year, from 2026-07-01 to 2027-03-19: the day the fortnightly rate is for",
        situation: "single, single_with_child, single_principal_carer, single_55_after_9_months, single_partial_capacity (0 to 14 hours) or partnered (Table B item 7; a member of an illness separated couple or with a partner in gaol, items 9 and 11, is not worked): the Table B family situation (point 1068-B1); a single principal carer's income reduction is 40% (point 1068-G17)",
        pharmaceutical_allowance: "boolean: the person qualifies for pharmaceutical allowance (Module D, Part 2.22)",
        ordinary_income: "AUD per fortnight: the person's ordinary income (s 8)",
        partner: "none (single), not_receiving (a partner aged 22 or over receiving no social security payment) or pension (a partner receiving a social security pension, service pension, income support supplement or veteran payment)",
        partner_income: "AUD per fortnight: the partner's ordinary income; 0.00 for a single person",
        facts: "object of booleans, each your statement, not tested: qualified, no_working_credit, no_rent_assistance, assets_within_limit, no_adjustments and energy_fortnightly; every one required true",
    }],
    optional: &[],
    // Fabricated: a single job seeker earning $400 a fortnight.
    examples: fields! {
        year: Text("2026-27"),
        date: Text("2026-10-01"),
        situation: Text("single"),
        pharmaceutical_allowance: Flag(false),
        ordinary_income: Text("400.00"),
        partner: Text("none"),
        partner_income: Text("0.00"),
        facts: Json(r#"{"qualified": true, "no_working_credit": true, "no_rent_assistance": true, "assets_within_limit": true, "no_adjustments": true, "energy_fortnightly": true}"#),
    },
};
pub(crate) static DISABILITY_SUPPORT_PENSION: Worksheet = Worksheet {
    kind: "disability_support_pension",
    // Days from 20 September 2025 to 19 March 2027, as age_pension.
    periods: Fixed(YEARS_2025_TO_2027),
    review: (
        "2026-11-27",
        "Social Security Act 1991 compilation 234 (20 September 2026), s 1064(1) and (2) and Modules A, BA, C, E, F and G, ss 1065 and 1066A (read for what they exclude); Social Security (Administration) Act 1999 compilation 164 (19 September 2026), s 43(5AA) and (5AB) (read on 22 December 2026); DSS Social Security Guide version 1.345 (3 November 2026), 5.1.8.10 (common pension rates for age pension, DSP at 21 or over or with a dependent child, and carer payment); the amounts are age_pension's, reviewed on 26 November 2026",
    ),
    evidence: NO_EVIDENCE,
    required: &[fields! {
        date: "date, YYYY-MM-DD, within year, from 2025-09-20 to 2027-03-19: the day the fortnightly rate is for",
        relationship: "single or couple: for a couple, the partner also receives a pension under Pension Rate Calculator A",
        homeowner: "boolean: the person or partner is a homeowner (s 11)",
        ordinary_income: "AUD per fortnight: ordinary income other than from financial assets, after any work bonus (s 1073AA), the couple's combined for a couple",
        financial_assets: "AUD: the value of financial investments deemed under s 1082, the couple's combined",
        assets: "AUD: the value of assessable assets, financial assets included, the couple's combined (s 1118 disregards the home)",
        facts: "object of booleans, each your statement, not tested: aged_21_or_with_child, not_blind, no_module_f_payment, in_australia, not_transitional, no_rent_assistance, no_quarterly_election, no_armed_services_cap, no_underage_relationship and no_adjustments, and for a couple partner_pensioner; every one required true",
    }],
    optional: &[],
    // Fabricated: a single non-homeowner aged 30 with part-time earnings.
    examples: fields! {
        year: Text("2026-27"),
        date: Text("2026-10-01"),
        relationship: Text("single"),
        homeowner: Flag(false),
        ordinary_income: Text("300.00"),
        financial_assets: Text("20000.00"),
        assets: Text("50000.00"),
        facts: Json(r#"{"aged_21_or_with_child": true, "not_blind": true, "no_module_f_payment": true, "in_australia": true, "not_transitional": true, "no_rent_assistance": true, "no_quarterly_election": true, "no_armed_services_cap": true, "no_underage_relationship": true, "no_adjustments": true}"#),
    },
};
pub(crate) static CARER_PAYMENT: Worksheet = Worksheet {
    kind: "carer_payment",
    periods: Fixed(YEARS_2025_TO_2027),
    review: (
        "2026-11-27",
        "Social Security Act 1991 compilation 234 (20 September 2026), s 1064(1)(d) and Modules A, BA, C, E and G; Social Security (Administration) Act 1999 compilation 164 (19 September 2026), s 43(5AA) and (5AB) (read on 22 December 2026); DSS Social Security Guide version 1.345 (3 November 2026), 5.1.8.10; Services Australia's carer payment rate and assets test pages (page last updated 20 September 2026); the amounts are age_pension's, reviewed on 26 November 2026",
    ),
    evidence: NO_EVIDENCE,
    required: &[fields! {
        date: "date, YYYY-MM-DD, within year, from 2025-09-20 to 2027-03-19: the day the fortnightly rate is for",
        relationship: "single or couple: for a couple, the partner also receives a pension under Pension Rate Calculator A",
        homeowner: "boolean: the person or partner is a homeowner (s 11)",
        ordinary_income: "AUD per fortnight: ordinary income other than from financial assets, after any work bonus (s 1073AA), the couple's combined for a couple",
        financial_assets: "AUD: the value of financial investments deemed under s 1082, the couple's combined",
        assets: "AUD: the value of assessable assets, financial assets included, the couple's combined (s 1118 disregards the home)",
        facts: "object of booleans, each your statement, not tested: carer_payment_only, in_australia, not_transitional, no_rent_assistance, no_quarterly_election, no_armed_services_cap, no_underage_relationship and no_adjustments, and for a couple partner_pensioner; every one required true",
    }],
    optional: &[],
    // Fabricated: a single homeowning carer with savings.
    examples: fields! {
        year: Text("2026-27"),
        date: Text("2026-10-01"),
        relationship: Text("single"),
        homeowner: Flag(true),
        ordinary_income: Text("150.00"),
        financial_assets: Text("80000.00"),
        assets: Text("380000.00"),
        facts: Json(r#"{"carer_payment_only": true, "in_australia": true, "not_transitional": true, "no_rent_assistance": true, "no_quarterly_election": true, "no_armed_services_cap": true, "no_underage_relationship": true, "no_adjustments": true}"#),
    },
};
