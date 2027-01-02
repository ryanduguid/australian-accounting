// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use super::super::Example::{Flag, Json, Text, Whole};
use super::super::{
    INVALID_CARER_OFFSET, NET_MEDICAL_LIMITS, PRIOR_RESIDENT_TAX_SCALES, RESIDENT_TAX_SCALES,
    STUDY_LOAN_REPAYMENT_THRESHOLDS, keys,
};
use super::Periods::{Fixed, FromTable};
use super::{Worksheet, YEARS_2017_TO_2027, YEARS_2020_TO_2027};

pub(crate) static STUDY_LOAN_REPAYMENT: Worksheet = Worksheet {
    kind: "study_loan_repayment",
    periods: FromTable(|| keys(STUDY_LOAN_REPAYMENT_THRESHOLDS)),
    review: (
        "2026-11-20",
        "Study and training loan repayment thresholds and rates: tables 1 and 2, repayment income, examples 1 and 2; Gazette C2026G00249 for the 2026-27 minimum repayment income and replacement indexable amount",
    ),
    evidence: [
        "ATO study and training loan repayment thresholds and rates",
        "tables 1 and 2, examples 1 and 2",
        "2026-06-30",
        "2026-11-20",
    ],
    required: &[fields! {
        repayment_income: "AUD, whole dollars, established repayment income for the year",
    }],
    optional: &[],
    examples: fields! {
        repayment_income: Text("86380"),
    },
};
pub(crate) static SENIORS_PENSIONERS_TAX_OFFSET: Worksheet = Worksheet {
    kind: "seniors_pensioners_tax_offset",
    // The years checked against the regulations; the thresholds follow each
    // year's Schedule 7 rates, but a new year needs its own review.
    periods: Fixed(&["2024-25", "2025-26", "2026-27", "2027-28"]),
    review: (
        "2026-11-14",
        "ITAA 1936 ss 6(1) (rebate income) and 160AAAA, compilation 193 (1 October 2026); Income Tax Assessment (1936 Act) Regulations 2025 ss 4 and 9 to 12 and 23 (F2025L01060), and the Income Tax Assessment (1936 Act) Regulation 2015 ss 4 and 9 to 12, compilation 8; ATO Seniors and pensioners tax offset: income limits, rates and thresholds for 2025-26, tax offset reduction and rounding, examples and transferring unused SAPTO with example 9; Do you need to lodge a tax return? 2025, reason 2",
    ),
    evidence: [
        "ATO Seniors and pensioners tax offset",
        "rates and thresholds for 2025-26, the examples (Clare and Roy, Deb and Ivan, Ying and Li Jun, Marko, Simon, José, Keith and Jean, Vanh and Mai) and example 9",
        "2026-10-02",
        "2026-11-14",
    ],
    required: &[fields! {
        rebate_income: "AUD, whole dollars: taxable income (disregarding an assessable FHSS released amount), reportable superannuation contributions, total net investment loss and adjusted fringe benefits total (ITAA 1936 s 6(1))",
        status: "single (not a spouse at any time in the year), illness_separated (a member of an illness-separated couple at any time in the year) or couple (a spouse for the whole year, never illness-separated)",
    }],
    optional: &[fields! {
        spouse_rebate_income: "AUD, whole dollars, required unless status is single and taken only then: the spouse's rebate income, less any amount in their assessable income under ITAA 1936 s 100, plus any amount a trustee is assessed on under s 98 for the spouse (s 160AAAA(4))",
        spouse_taxable_income: "AUD, whole dollars, not for a single person: to transfer the spouse's unused base rebate amount (regulations s 12), the spouse's taxable income for the year (requires spouse_sapto_eligible); give it only when the spouse's whole taxable income is ordinary taxable income taxed at the resident scale (Income Tax Rates Act 1986 Sch 7 Part I item table, with no superannuation or employment termination remainder taxed at 45%); omit for no transfer",
        spouse_exempt_pension_income: "AUD, whole dollars, with spouse_taxable_income only: any exempt disability support, carer, invalidity service or partner service pension added to the spouse's taxable income under regulations s 12(5)",
        spouse_sapto_eligible: "boolean, required with spouse_taxable_income and taken only then: whether the transferor spouse is themselves entitled to SAPTO under ITAA 1936 s 160AAAA (regulations s 12(1)(a)(i))",
    }],
    // The ATO's José example, for 2025-26.
    examples: fields! {
        year: Text("2025-26"),
        rebate_income: Text("39000"),
        status: Text("single"),
    },
};
pub(crate) static BENEFICIARY_TAX_OFFSET: Worksheet = Worksheet {
    kind: "beneficiary_tax_offset",
    // The years whose rates the ATO's return instructions publish (the
    // beneficiary and zone amounts are fixed in the law); the invalid carer
    // amount for 2026-27 is unpublished, and the net medical expenses
    // offset ran to 2018-19 (ITAA 1936 s 159P(1A)).
    periods: Fixed(YEARS_2020_TO_2027),
    review: (
        "2026-11-22",
        "ITAA 1936 s 160AAA(1) to (4), compilation 193 (1 October 2026); Income Tax Assessment (1936 Act) Regulations 2025 ss 4, 13 and 23 (F2025L01060) and Regulation 2015 s 13, compilation 8 (9 December 2022); Income Tax Rates Act 1986 Sch 7 Part I, compilations 61 (20 October 2023) and 66 (1 July 2026); ITAA 1997 s 63-10(1) item 15; ATO Beneficiary tax offset (QC72199, 8 June 2026)",
    ),
    evidence: [
        "Income Tax Assessment (1936 Act) Regulations 2025 s 13; ATO Beneficiary tax offset",
        "the formula and its rounding; no worked example is published",
        "2026-06-08",
        "2026-11-22",
    ],
    required: &[fields! {
        rebatable_benefit: "AUD: the rebatable benefit included in assessable income (ITAA 1936 s 160AAA(1)), such as a Social Security Act 1991 Part 2.11, 2.11A, 2.12, 2.15 or 2.23B benefit, as established",
    }],
    optional: &[],
    // Fabricated: $20,000 of a rebatable benefit in 2025-26.
    examples: fields! {
        year: Text("2025-26"),
        rebatable_benefit: Text("20000"),
    },
};
pub(crate) static INVALID_CARER_TAX_OFFSET: Worksheet = Worksheet {
    kind: "invalid_carer_tax_offset",
    periods: FromTable(|| keys(INVALID_CARER_OFFSET)),
    review: (
        "2026-11-22",
        "ITAA 1997 Subdivision 61-A, ss 61-10 to 61-45, compilation 268 (1 October 2026); ATO T5 Invalid and invalid carer, supplementary tax return instructions 2021 to 2026 (worksheets 1A to 3C, the amounts, daily rates and FTB Part B limits); Offset for maintaining an invalid or invalid carer (QC72202, 8 June 2026)",
    ),
    evidence: [
        "ATO T5 Invalid and invalid carer 2021 to 2026",
        "the amounts, daily rates, FTB Part B limits and worksheets 1A to 3C",
        "2026-05-30",
        "2026-11-22",
    ],
    required: &[fields! {
        dependant: "spouse, or other (a parent or the spouse's parent, or a child, brother or sister of you or your spouse aged 16 or over): the person maintained, who meets ITAA 1997 s 61-10(2), (3) or (4)",
        adjusted_taxable_income: "AUD: your adjusted taxable income for offsets for the year, as income-tests works it out for 2024-25 to 2026-27",
        dependant_adjusted_taxable_income: "AUD: the dependant's adjusted taxable income for offsets, including their pension or carer payment, for the period you maintained them",
    }],
    optional: &[fields! {
        days: "integer from 0 to the days in the year: the days that count for part of the year (ITAA 1997 s 61-40): for a spouse, days the spouse was an invalid or carer when neither of you was eligible for FTB Part B or received parental leave pay; for another dependant, days you maintained them while they qualified; omit for the whole year",
        spouse_adjusted_taxable_income: "AUD, the adjusted taxable income for offsets of a spouse who is not the dependant, added for the income limit (s 61-20(1)(b)); not taken when dependant is spouse; omit for no spouse",
        spouse_days: "integer, with spouse_adjusted_taxable_income only: the days you had that spouse, which scale their income (s 61-20(2)); omit for the whole year",
        maintained_by_others: "boolean: another person also contributed to the dependant's maintenance; true is refused (s 61-40(1)(b))",
        ftb_b_shared_care: "boolean: you or your spouse were eligible for FTB Part B at a shared-care rate while the spouse was the dependant; true is refused (s 61-35)",
        different_spouses: "boolean: you had a different spouse during different parts of the year; true is refused (s 61-20(3))",
    }],
    // Fabricated: a parent on a disability support pension, 2025-26.
    examples: fields! {
        year: Text("2025-26"),
        dependant: Text("other"),
        adjusted_taxable_income: Text("80000"),
        dependant_adjusted_taxable_income: Text("4282"),
    },
};
pub(crate) static ZONE_TAX_OFFSET: Worksheet = Worksheet {
    kind: "zone_tax_offset",
    periods: Fixed(YEARS_2020_TO_2027),
    review: (
        "2026-11-22",
        "ITAA 1936 ss 79A and 79B and Schedule 2, compilation 193 (1 October 2026); ITAA 1997 Subdivisions 961-A and 961-B, compilation 268; ATO T4 Zone or overseas forces, supplementary tax return instructions 2021 to 2026 (tables 1 to 3, worksheets 1 to 7, the Garry and Sharon examples); Zone tax offset (QC105018, 8 June 2026, the Narendra example); Australian zone list (1 July 2026)",
    ),
    evidence: [
        "ATO T4 Zone or overseas forces 2021 to 2026; Zone tax offset",
        "tables 1 to 3, worksheets 1 to 7, examples (Garry, Sharon, Narendra)",
        "2026-05-30",
        "2026-11-22",
    ],
    required: &[fields! {
        area: "special_area, zone_a or zone_b (the zone of your usual place of residence: ITAA 1936 Schedule 2 and the ATO's Australian zone list), or overseas_forces",
        days: "integer from 0 to the days in the year: days your usual place of residence was in the area, or for overseas_forces days of service as a Defence Force member at overseas localities, counting service in the prescribed area (s 79B(3)) and not service whose income s 23AD or 23AG exempts",
    }],
    optional: &[fields! {
        prior_year: "income year string, zones only, with prior_days: the immediately preceding year (ITAA 1936 s 79A(3B)(d)) or a relevant preceding year 2 to 4 years before (s 79A(3B)(e)) in which you were not a resident of the area",
        prior_days: "integer, with prior_year: the days your usual place of residence was in the area in prior_year, not more than one-half of it, without days in a period s 23AB(8) or 79B(3) applied to",
        continuous_residence: "boolean, with a relevant preceding year only: your usual place of residence was in the area continuously from the start of prior_days' period to the end of this year's (s 79A(3B)(e)(v))",
        includes_first_day: "boolean, with a relevant preceding year only: this year's period in the area included 1 July (s 79A(3B)(e)(i))",
        dependants: "list of up to 50 objects, each with kind (\"student\": full-time, under 25; \"child\": not a student, under 21), adjusted_taxable_income (AUD decimal string, for the period you maintained them) and optional days (integer, days you maintained them while they qualified; omit for the whole year): your dependants under ITAA 1997 Subdivision 961-A, non-student children oldest first; a dependant also maintained by another person is refused",
        sole_parent_days: "integer: the days you had sole care of a dependant listed in dependants, with no spouse in the year (ITAA 1997 s 961-55)",
        invalid_carer_tax_offset: "AUD: the invalid and invalid carer tax offset you are entitled to for the year (ITAA 1997 Subdivision 61-A), as invalid-carer-tax-offset works it out",
        remote_area_allowance: "AUD, zones only: the remote area allowance paid to you for the year under the Social Security Act 1991 or the Veterans' Entitlements Act 1986 (s 79A(2A))",
    }],
    // The ATO's Narendra example (Zone tax offset, QC105018): Lord Howe
    // Island for 100 days in 2024-25 and 124 in 2025-26.
    examples: fields! {
        year: Text("2025-26"),
        area: Text("special_area"),
        days: Whole(124),
        prior_year: Text("2024-25"),
        prior_days: Whole(100),
    },
};
pub(crate) static NET_MEDICAL_EXPENSES_TAX_OFFSET: Worksheet = Worksheet {
    kind: "net_medical_expenses_tax_offset",
    periods: FromTable(|| keys(NET_MEDICAL_LIMITS)),
    review: (
        "2026-11-22",
        "ITAA 1936 ss 159P and 159Q, compilation 161 (6 April 2019); ATO T5 Total net medical expenses for disability aids, attendant care or aged care, supplementary tax return instructions 2017, 2018 and 2019 (tables 1 and 2); Medical expenses tax offset (16 June 2025)",
    ),
    evidence: [
        "ATO T5 Total net medical expenses for disability aids, attendant care or aged care 2017 to 2019",
        "tables 1 and 2: the phase-in limits and thresholds",
        "2019-05-30",
        "2026-11-22",
    ],
    required: &[fields! {
        net_medical_expenses: "AUD: expenses paid in the year for disability aids, attendant care or aged care for you or a resident dependant, less refunds from the NDIS, a private health insurer or another government, public authority, society, association or fund (ITAA 1936 s 159P(1) and (1B))",
        adjusted_taxable_income: "AUD: your adjusted taxable income for rebates for the year",
    }],
    optional: &[fields! {
        spouse_adjusted_taxable_income: "AUD, for a person married on 30 June, or on the day the person died for one who died in the year (s 159Q(2)): the spouse's adjusted taxable income for rebates, added and tested against the family threshold (ITAA 1936 s 159Q(1) item 1)",
        dependent_children: "integer from 0: dependent children (A New Tax System (Medicare Levy Surcharge - Fringe Benefits) Act 1999 meaning) on any day; one or more puts a person on the family threshold, raised by $1,500 for each after the first",
    }],
    // Fabricated: $10,000 of net aged care expenses in 2018-19.
    examples: fields! {
        year: Text("2018-19"),
        net_medical_expenses: Text("10000"),
        adjusted_taxable_income: Text("90000"),
    },
};
pub(crate) static LUMP_SUM_ARREARS_TAX_OFFSET: Worksheet = Worksheet {
    kind: "lump_sum_arrears_tax_offset",
    // The years of receipt with rates for an earlier, recent accrual year,
    // to 2026-27: later years have not been checked against their law.
    periods: FromTable(|| {
        [&PRIOR_RESIDENT_TAX_SCALES[1..], RESIDENT_TAX_SCALES]
            .into_iter()
            .flat_map(keys)
            .filter(|year| *year <= "2026-27")
            .collect()
    }),
    review: (
        "2026-11-16",
        "ITAA 1936 Part III Division 17 Subdivision AB, ss 159ZR to 159ZRD, compilation 193 (1 October 2026), with the endnotes' amendment history (ss 159ZRA to 159ZRD as added by Act No. 153, 1988; s 159ZR last amended by Act No. 112, 2015); ATO Lump sum payment in arrears: qualifying payments, multiple payments in one income year and the Yan example, the 10% threshold test, the LSPIA tax offset and the Sudeep, Anthony and Heather examples, the Medicare levy exemption and the MLS tax offset; ATO Tax rates – Australian resident, 2012-13 to 2026-27; Income Tax (Transitional Provisions) Act 1997 s 4-11, compilation 104 (1 October 2026), and the Income Tax Rates Amendment (Temporary Budget Repair Levy) Act 2014, as made",
    ),
    evidence: [
        "ATO Lump sum payment in arrears",
        "the 10% threshold test and the Sudeep, Anthony, Heather and Yan examples",
        "2026-06-08",
        "2026-11-16",
    ],
    required: &[fields! {
        taxable_income: "AUD, whole dollars: the taxable income of the year of receipt, including the total arrears amount (ITAA 1936 s 159ZRB)",
        net_capital_gain: "AUD, whole dollars: the net capital gain included in that taxable income (ITAA 1997 s 102-5), which normal taxable income leaves out (ITAA 1936 s 159ZR(1)); 0 for none",
        accrual_years: "list of objects, one for each earlier income year in which part of the eligible lump sums accrued, each year once: year (such as \"2023-24\") and arrears (AUD, whole dollars, more than nil: the annual arrears amount, every payer's amount for that year added together); for a recent accrual year (the 2 latest when there are 3 or more, otherwise each one) also taxable_income (AUD, whole dollars, as assessed for that year) and, where they apply, rebate_year_arrears (the total arrears amount of that year, when it was itself a rebate year: ITAA 1936 s 159ZRC(b)), earlier_rebate_arrears (what accrued in that year of the total arrears amount of an earlier rebate year: s 159ZRC(c)) and, when there are distant accrual years, net_capital_gain (that year's, left out of its normal taxable income for s 159ZRD); a distant accrual year takes year and arrears only",
    }],
    optional: &[],
    // The ATO's Yan example's combined breakdown, received in 2025-26, with
    // made-up taxable incomes.
    examples: fields! {
        year: Text("2025-26"),
        taxable_income: Text("100000"),
        net_capital_gain: Text("0"),
        accrual_years: Json(r#"[{"year": "2023-24", "arrears": "3000", "taxable_income": "30000"}, {"year": "2022-23", "arrears": "2500", "taxable_income": "17000"}, {"year": "2021-22", "arrears": "1400"}, {"year": "2020-21", "arrears": "1700"}, {"year": "2019-20", "arrears": "1400"}, {"year": "2018-19", "arrears": "1000"}]"#),
    },
};
pub(crate) static WORK_EXPENSES: Worksheet = Worksheet {
    kind: "work_expenses",
    // Each year's rates were read at the ATO, the Commissioner's
    // instruments and PCG 2023/1 on 22 November 2026; 2027-28 has no cents
    // per kilometre rate yet.
    periods: Fixed(YEARS_2020_TO_2027),
    review: (
        "2026-11-24",
        "ITAA 1997 s 25-130 (ATO legal database, and Act No. 49, 2026, Schedule 4 items 3 and 17 as made) with the explanatory memorandum's paras 4.11 to 4.19; ITAA 1997 ss 28-12, 28-25, 28-90, 28-95, 28-100, 28-110, 28-115, 28-120 and 28-125 (ATO legal database); the cents per kilometre instruments of 2020 (F2020L00676), 2022 (F2022L00813), 2023 (F2023L00767), 2024 (F2024L00697) and 2026 (F2026L00785); PCG 2023/1 as updated 16 April 2025, paras 14 to 28, 45 to 89 and Table 1; the ATO's 52 cent fixed rate, shortcut (PCG 2020/3), fixed rate, actual cost, cents per kilometre, log book and self-education pages; the 2022 D4 instructions; TR 98/9 paras 25 to 30 and 119 to 155 on ITAA 1936 s 82A; Act No. 84, 2022, Schedule 3 items 26 and 33",
    ),
    evidence: [
        "ATO working from home, car and self-education pages; PCG 2023/1; TR 98/9",
        "Keisha, Yang and Wanda (fixed rate method), PCG 2023/1 examples 1 (Gerry) and 8 (Piruntha), Johan (cents per kilometre), Lana (log book), Maureen (self-education reduction), TR 98/9 paras 145 to 155 (Con), the explanatory memorandum's examples 4.1 to 4.4 (Nicky) and the ATO's standard deduction examples (Simon and Yui)",
        "2026-08-12",
        "2026-11-24",
    ],
    required: &[fields! {
        method: "home_office, car_cents_per_kilometre, car_log_book or self_education",
        reimbursed: "boolean: any of the expenses was reimbursed or paid for by an employer or anyone else; true is refused, so an unknown reimbursement is too",
        allowance_received: "boolean: an allowance was received for the expenses; true is refused",
    }],
    optional: &[fields! {
        hours: "hours, at most 2 decimal places, for home_office only, and then required unless hours_diary is given: the actual hours worked from home in the year, from a record kept at the time (PCG 2023/1 paras 56 to 59), at most 24 x the days in the year",
        energy: "AUD, for home_office only, and then required: the work-related portion of electricity and gas for heating, cooling, lighting and electronic items used whilst working from home; the 52c rate before 2022-23 is taken to cover all of it, as the ATO lists no energy claimed beside that rate",
        phone: "AUD, for home_office only, and then required: the work-related portion of mobile and home phone usage",
        internet: "AUD, for home_office only, and then required: the work-related portion of home and mobile internet and data",
        stationery: "AUD, for home_office only, and then required: the work-related portion of stationery and computer consumables",
        cleaning: "AUD, for home_office only, and then required: the work-related portion of cleaning a dedicated home office",
        furniture_decline: "AUD, for home_office only, and then required: the work-related decline in value (or immediate deduction at $300 or less) of home office furniture and furnishings",
        asset_decline: "AUD, for home_office only, and then required: the work-related decline in value of other depreciating assets used whilst working from home, such as computers and phones",
        repairs: "AUD, for home_office only, and then required: the work-related portion of repairs to those depreciating assets",
        running_expenses_incurred: "boolean, for home_office only, and then required: the taxpayer paid or became liable for at least one additional running expense as a result of working from home, which every hourly rate needs; from 2022-23 it must be energy, phone, internet, stationery or computer consumables, the kinds the fixed rate covers (PCG 2023/1 paras 14, 18(b) and 49 to 55), and before then any running expense (the ATO's 52 cent and shortcut pages); false leaves only the actual cost, and conflicts with an amount for such an expense",
        dedicated_home_office: "boolean, for home_office in 2020-21 or 2021-22 only, and then required: the taxpayer had a dedicated home office, which the 52c fixed rate needs",
        owned_or_leased: "boolean, for car_cents_per_kilometre and car_log_book only, and then required: the taxpayer owned or leased the car (ITAA 1997 s 28-12(1)); false is refused",
        business_kilometres: "kilometres, at most 2 decimal places, for car_cents_per_kilometre and car_log_book only, and then required (for car_log_book, unless log_book is given): the reasonable estimate of business kilometres the car travelled in the year, or for car_log_book in the period held in the year (ss 28-25(3) and 28-90(5))",
        total_kilometres: "kilometres above 0, for car_log_book only, and then required: the total kilometres the car travelled in the period held in the year, from odometer records (s 28-90(3))",
        car_expenses: "AUD, for car_log_book only, and then required: the car expenses for the period held in the year that are deductible outside Division 28, decline in value included (s 28-90(2))",
        log_book_year: "income year YYYY-YY, for car_log_book only, and then required: the year the log book was kept for, the year claimed or one of the 4 before it (s 28-115(2))",
        log_book_weeks: "integer, for car_log_book only, and then required unless log_book is given: the continuous weeks the log book covers, at least 12 (s 28-120(1))",
        log_book_representative: "boolean, for car_log_book only, and then required: the log book still represents the car's business use in the year claimed; false, as after a change of job or home, is refused (ATO 'Logbook method')",
        connection: "for self_education only, and then required: maintains_or_improves_skills, increases_income, general_only or new_employment, the self-education's connection to current employment when incurred (TR 2024/3)",
        employed_when_incurred: "boolean, for self_education only, and then required: the taxpayer was employed when the expenses were incurred",
        prescribed_course: "boolean, for self_education in 2020-21 or 2021-22 only, and then required: the expenses were for a course of education at a school, college, university or other place of education, which ITAA 1936 s 82A reduces; a short-term refresher or staff development course, seminar, conference or workshop is not one (TR 98/9 para 129)",
        category_a: "AUD, for self_education only, and then required: category A, deductible general expenses such as fees, textbooks, stationery, fares and log book car expenses other than decline in value",
        category_b: "AUD, for self_education only, and then required: category B, decline in value of depreciating assets used for the self-education",
        category_c: "AUD, for self_education only, and then required: category C, repairs to assets used for the self-education, not car repairs",
        category_d: "AUD, for self_education only, and then required: category D, car expenses by the cents per kilometre method",
        log_book_car_in_category_a: "boolean, for self_education with category_d above 0 only, and then required: category_a includes log book car expenses; true is refused, as a car's expenses take one method",
        category_e: "AUD, for self_education with prescribed_course true only, and then required: category E, expenses incurred for the course that are not deductible, such as child care for attendance or the capital cost of a computer",
        assessable_labour_income: "AUD, for 2026-27 only, with the other 2 standard deduction facts or none: the year's assessable labour income (ITAA 1997 s 25-130(4): salary and wages, director and office holder payments, payments to religious practitioners, return to work payments, termination and retirement payments, and parental leave pay)",
        other_work_related_deductions: "AUD, for 2026-27 only, with the other 2 standard deduction facts or none: the other deductions the return claims for the year that s 25-130(2)(c) to (g) covers (not expenses left unclaimed), besides this method's (other work expenses under s 8-1, car expenses, travel between workplaces, repairs, decline in value and balancing adjustments for assets used for work, COVID-19 tests); not income protection, sickness or accident premiums or union and association fees (s 25-130(3))",
        australian_resident: "boolean, for 2026-27 only, with the other 2 standard deduction facts or none: an Australian resident at any time in the year (s 25-130(1)(b))",
        hours_diary: "list, for home_office from 2022-23 only, instead of hours: 1 to 3,000 rows {date YYYY-MM-DD inside the year, hours above 0 at most 2 decimal places}, at most 24 hours on any date; their total is the year's hours (PCG 2023/1 paras 26(a) and 58)",
        log_book: "object, for car_log_book only, instead of log_book_weeks and business_kilometres: {period_start, period_end (YYYY-MM-DD, at least 84 days and including part of log_book_year), odometer_start, odometer_end, journeys: 1 to 3,000 rows {start, end, odometer_start, odometer_end, purpose}} (ITAA 1997 ss 28-120 and 28-125); the year's business kilometres are total_kilometres x the log book percentage (s 28-90(5))",
    }],
    // Keisha, the ATO's fixed rate method example: 843 hours in 2025-26.
    // Her actual expenses are fabricated.
    examples: fields! {
        year: Text("2025-26"),
        method: Text("home_office"),
        reimbursed: Flag(false),
        allowance_received: Flag(false),
        hours: Text("843"),
        energy: Text("180.00"),
        phone: Text("240.00"),
        internet: Text("300.00"),
        stationery: Text("0.00"),
        cleaning: Text("0.00"),
        furniture_decline: Text("0.00"),
        asset_decline: Text("0.00"),
        repairs: Text("0.00"),
        running_expenses_incurred: Flag(true),
    },
};
pub(crate) static HELP_INDEXATION: Worksheet = Worksheet {
    kind: "help_indexation",
    // HESA Division 140 as compilation 105 (17 October 2026) and the 2024 and
    // 2025 amending Acts give it; the ATO has published a factor for 1 June
    // 2020 to 2026 and none yet for 1 June 2027.
    periods: Fixed(&[
        "2019-20", "2020-21", "2021-22", "2022-23", "2023-24", "2024-25", "2025-26",
    ]),
    review: (
        "2026-11-22",
        "HESA ss 137-19A, 140-5, 140-10, 140-20, 140-25, 140-26 and 140-30, compilation 105 (17 October 2026); Universities Accord (Student Support and Other Measures) Act 2024 (No. 108, 2024) Sch 1 items 18, 19 and 56; Universities Accord (Cutting Student Debt by 20 Per Cent) Act 2025 (No. 30, 2025) Sch 2 items 33 and 37; the ATO's 'Study and training loan indexation rates' (last updated 17 April 2026), 'View your study loan account online' Examples 1 and 2 (last updated 3 June 2026) and 'Voluntary repayments'",
    ),
    evidence: [
        "ATO View your study loan account online",
        "Examples 1 (Maylin) and 2 (Asha)",
        "2026-06-03",
        "2026-11-22",
    ],
    required: &[fields! {
        location_preferred: "boolean: the Secretary has determined that your indexation or debt is reduced as a location-preferred HELP debtor (HESA ss 140-10(1)(a), 142-10, 142-15, 144-5 and 144-10); true is refused",
    }],
    optional: &[fields! {
        previous_accumulated_debt: "AUD, required (refused with its own code when absent): the accumulated HELP debt incurred on the preceding 1 June as the Act works it out; nil for none (HESA s 140-5(1) step 1). For 2024-25 give the 1 June 2024 debt, which the command reduces by 20% (s 140-26); for 2025-26 give the 1 June 2025 debt after that reduction, as your ATO account now shows it",
        earlier_debts: "list of up to 100 objects {incurred (YYYY-MM-DD, 1 January to 30 June of the preceding financial year), amount (AUD, as incurred, before any 20% reduction), group (text, required when the list has more than one debt: debts with the same group are one step 2 group, such as one course with one provider)} (HESA s 140-5(1) steps 2 to 2C; s 137-19A reduces a debt incurred from 1 January to 1 June 2025)",
        voluntary_repayments: "list of up to 100 objects {date (YYYY-MM-DD, from 1 June of the preceding financial year to 31 May), amount (AUD)}: voluntary repayments of the debts above (HESA s 140-5(1) step 3)",
        compulsory_repayments: "AUD: the step 4 total of HESA s 140-5(1): compulsory repayment amounts assessed from the preceding 1 June to 31 May, except any assessed from a return given before that preceding 1 June, plus any assessed after 31 May from a return given by 31 May; an assessment is dated by its notice's date of issue (s 140-5(2)); nil for none",
        assessment_increases: "AUD: increases to compulsory repayment amounts by amended assessments made in that period (step 5); nil for none",
        assessment_reductions: "AUD: reductions to compulsory repayment amounts by amended assessments made in that period (step 6); nil for none",
        current_debts: "list of up to 100 objects {incurred (YYYY-MM-DD, 1 July to 31 December of the financial year), amount (AUD, as incurred), group (text, required when the list has more than one debt, as for earlier_debts)}: HELP debts added after indexation (HESA s 140-25(1) and (1A))",
        current_repayments: "AUD: voluntary repayments of those current debts made on or after 1 July and before 1 June (HESA s 140-25(1)); nil for none",
        proposed_repayment: "AUD: a voluntary repayment to compare made before 1 June and on or after it; the command adds the two resulting debts and the saving from paying before 1 June",
        debts_already_reduced: "boolean: the amounts the command reduces by 20% (every amount for 2024-25 under HESA s 140-26, and earlier_debts incurred from 1 January to 1 June 2025 under s 137-19A) already include that reduction; true is then refused, as the command applies it itself, and has no effect otherwise",
    }],
    // The ATO's Maylin (View your study loan account online, Example 1):
    // $90,000 on 1 July 2024 and an $11,000 debt in November 2024.
    examples: fields! {
        year: Text("2024-25"),
        location_preferred: Flag(false),
        previous_accumulated_debt: Text("90000.00"),
        current_debts: Json(r#"[{"incurred": "2024-11-15", "amount": "11000.00"}]"#),
    },
};
pub(crate) static SCHOLARSHIP_EXEMPTION: Worksheet = Worksheet {
    kind: "scholarship_exemption",
    // s 51-10 item 2.1A and s 51-35 read the same in compilations 170
    // (1 July 2017) and 268 (1 October 2026).
    periods: Fixed(YEARS_2017_TO_2027),
    review: (
        "2026-11-24",
        "ITAA 1997 s 51-10 item 2.1A and s 51-35, compilation 268 (1 October 2026), against compilation 170 (1 July 2017), which reads the same; ATO 'Scholarship payments' (last updated 8 June 2026) and 'Is my scholarship taxable?' (last updated 1 July 2026)",
    ),
    evidence: [
        "ATO Scholarship payments",
        "examples: Jenny, Henry, Kirra, AAA University, Megan and Diego",
        "2026-06-08",
        "2026-11-24",
    ],
    required: &[fields! {
        payment_type: "scholarship, bursary, educational_allowance or educational_assistance (ITAA 1997 s 51-10 item 2.1A)",
        full_time_student: "boolean: you studied a full-time load at a school, college or university (attendance in person is not needed)",
        employment_condition: "boolean: the payment is conditional on you becoming or continuing as the payer's employee, or doing so if required (s 51-35(c))",
        labour_contract_condition: "boolean: the payment is conditional on a contract with the payer wholly or principally for your labour, now or if required (s 51-35(d))",
        principally_educational: "boolean: the scholarship is provided principally for educational purposes; work experience counts when your education, not your output, is the main factor (s 51-35(e))",
        commonwealth_payment: "none, secondary_or_isolated_children, education_or_training_payment or education_entry_payment: the Commonwealth payments s 51-35(a), (b) and (f) exclude, each refused; none for any other payment, including a scholarship the Commonwealth funds or pays",
        friendly_society_plan: "boolean: an education benefit under a friendly society scholarship plan; true is refused",
    }],
    optional: &[],
    // The ATO's example of Jenny's 'Fearless Journalist' award.
    examples: fields! {
        payment_type: Text("scholarship"),
        full_time_student: Flag(true),
        employment_condition: Flag(false),
        labour_contract_condition: Flag(false),
        principally_educational: Flag(true),
        commonwealth_payment: Text("none"),
        friendly_society_plan: Flag(false),
    },
};
