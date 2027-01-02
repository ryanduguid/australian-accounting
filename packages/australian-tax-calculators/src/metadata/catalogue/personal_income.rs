// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use super::super::Example::{Flag, Json, Text, Whole};
use super::super::{
    FOREIGN_RESIDENT_TAX_SCALES, LOW_INCOME_TAX_OFFSET_YEARS, MEDICARE_LOW_INCOME_THRESHOLDS,
    PHI_EARLIER_THRESHOLDS, PRIOR_RESIDENT_TAX_SCALES, RESIDENT_TAX_SCALES,
    STUDY_LOAN_WITHHOLDING_COEFFICIENTS, SURCHARGE_THRESHOLDS, keys,
};
use super::Periods::{Fixed, FromTable};
use super::{
    GROSS_EARNINGS, PAYG_PERIOD, STANDARD_SCALE, Worksheet, YEARS_2020_TO_2027, YEARS_2024_TO_2027,
    evidence,
};

pub(crate) static RESIDENT_TAX: Worksheet = Worksheet {
    kind: "resident_tax",
    // 2019-20 to 2023-24 from PRIOR_RESIDENT_TAX_SCALES, checked against
    // the Rates Act compilations in force in those years.
    periods: FromTable(|| {
        [PRIOR_RESIDENT_TAX_SCALES, RESIDENT_TAX_SCALES]
            .into_iter()
            .flat_map(keys)
            .filter(|year| *year >= "2019-20")
            .collect()
    }),
    review: (
        "2026-11-26",
        "Income Tax Rates Act 1986, Schedule 7 Part I clause 1; ss 3(1), 16, 18 and 20 for a part-year resident's tax-free threshold (compilation 66, compared with the compilations of 1 July 2024 and 28 March 2025); for 2019-20 to 2023-24, compilations 54 (6 July 2019), 57 (15 October 2020) and 62 (1 April 2024), whose s 20(1) and $18,200 threshold read the same, with the ATO's myTax 'Part-year tax-free threshold' pages for 2020 to 2024 ($13,464 plus $4,736 pro-rated by months)",
    ),
    evidence: evidence(
        "tax-examples-individuals",
        "7-010",
        "2025-06-30",
        "2026-09-15",
    ),
    required: &[fields! {
        taxable_income: "AUD, whole dollars",
    }],
    optional: &[fields! {
        part_year_residency_months: "integer from 1 to 12, for a person resident for part of the year only: the number of months in the year of income during which there is a part-year residency period (Income Tax Rates Act 1986 ss 18(1) and 20(1)), counting the month the person became or ceased to be a resident; pro-rates the tax-free threshold. s 18(1) gives no period when residency begins and ends within one month, or when a person resident on 1 July ceases to be one during July; omit both inputs then, and the full threshold applies",
        eligible_pensioner: "boolean, required with part_year_residency_months and taken only with it: the person is an eligible pensioner for the year (s 16), so no period is a part-year residency period (s 18(2)(a)) and the full threshold applies",
    }],
    // resident_tax's first year is 2019-20; its example stays in 2024-25.
    examples: fields! {
        year: Text("2024-25"),
        taxable_income: Text("45000"),
    },
};
pub(crate) static FOREIGN_RESIDENT_TAX: Worksheet = Worksheet {
    kind: "foreign_resident_tax",
    periods: FromTable(|| keys(FOREIGN_RESIDENT_TAX_SCALES)),
    review: (
        "2026-11-14",
        "Income Tax Rates Act 1986 s 3(1) (prescribed non-resident, second and third resident personal tax rates) and Schedule 7 Parts I and II clause 1, compilations 63, 65 and 66; ATO Tax rates - foreign resident, 2024-25 and 2025-26; ITAA 1936 s 251S(1); ITAA 1997 s 61-110(1)",
    ),
    evidence: evidence(
        "ATO Tax rates - foreign resident",
        "foreign resident tax rates 2024-25 and 2025-26",
        "2026-06-01",
        "2026-11-14",
    ),
    required: &[fields! {
        taxable_income: "AUD, whole dollars",
    }],
    optional: &[],
    examples: fields! {
        taxable_income: Text("45000"),
    },
};
pub(crate) static STUDY_LOAN_WITHHOLDING: Worksheet = Worksheet {
    kind: "study_loan_withholding",
    periods: FromTable(|| keys(STUDY_LOAN_WITHHOLDING_COEFFICIENTS)),
    review: (
        "2026-11-14",
        "Schedule 8 (NAT 3539) for payments from 1 July 2026, and Schedule 8 of the Taxation Administration (Withholding Schedules) Instrument (No. 2) 2025 (F2025L01016) for payments from 24 September 2025: study and training support loans component rates, calculating fortnightly, monthly and quarterly amounts, examples 1 to 3, rounding",
    ),
    evidence: evidence(
        "ATO Schedule 8 statement of formulas for STSL components, and F2025L01016 Schedule 8 for 2025-26",
        "component rates, examples 1 to 3 in each",
        "2026-06-17",
        "2026-11-14",
    ),
    required: &[fields! {
        earnings: GROSS_EARNINGS,
        pay_period: PAYG_PERIOD,
        scale: STANDARD_SCALE,
    }],
    optional: &[fields! {
        pay_date: "YYYY-MM-DD date the payment is made, within the income year; required for 2025-26, whose Schedule 8 coefficients apply from 24 September 2025",
    }],
    examples: fields! {
        year: Text("2026-27"),
        earnings: Text("2000.00"),
        pay_period: Text("weekly"),
        scale: Whole(2),
    },
};
pub(crate) static MEDICARE_LEVY: Worksheet = Worksheet {
    kind: "medicare_levy",
    periods: FromTable(|| keys(MEDICARE_LOW_INCOME_THRESHOLDS)),
    review: (
        "2026-11-24",
        "Medicare Levy Act 1986 ss 3(1) and (3), 6(1), 7(1) and (2) and 8, compilations 52 (2024-25) and 53; Treasury Laws Amendment (More Cost of Living Relief) Act 2025 Sch 2 item 14 (2024-25 and later years); Treasury Laws Amendment (Delivering an Efficient and Trusted Tax System) Act 2026 Sch 5 item 14 (2025-26 and later years); ATO Medicare levy reduction for low-income earners and Medicare levy reduction - family income, with the Ashton example (2025-26); myTax 2025 tables 2 and 3 and worksheet 2 (2024-25); exemptions: Medicare Levy Act 1986 s 9(1), ITAA 1936 ss 251T and 251U(1) to (3), ATO Medical exemption from Medicare levy (the Paul example), Not entitled to Medicare benefits (the Priya example) and M1 Medicare levy reduction or exemption 2026, part B; non-resident days (read 24 November 2026): ITAA 1936 ss 251S(1)(a) and 251U(1)(d), (2) and (3), and M1 2026, category 2",
    ),
    evidence: evidence(
        "ATO Medicare levy reduction for low-income earners; Medicare levy reduction - family income; Not entitled to Medicare benefits",
        "table of single thresholds, example (Angie); family taxable income thresholds, example (Ashton); claiming an exemption, example (Priya)",
        "2026-06-30",
        "2026-11-14",
    ),
    required: &[fields! {
        taxable_income: "AUD, whole dollars",
        section_9a_adjustment_applies: "boolean, whether Medicare Levy Act 1986 s 9A removes lump sums in arrears; true is refused",
    }],
    optional: &[fields! {
        sapto_entitled: "boolean, whether the person is entitled to the seniors and pensioners tax offset for the year at more than nil; true applies the s 3(1) and s 8(7) thresholds; omit for false",
        spouse_taxable_income: "AUD, whole dollars, the taxable income of the person's spouse on the last day of the year as s 3(3) reads it (not one living separately and apart, but one living apart only because of illness counts, as does one who died in the year); omit for no spouse",
        spouse_sapto_entitled: "boolean, required with spouse_taxable_income and taken only with it: whether the spouse is entitled to the seniors and pensioners tax offset at more than nil",
        dependant_offset_entitled: "boolean, for a person without a spouse only: whether they are entitled to the invalid and invalid carer tax offset for their child (ITAA 1997 Subdivision 61-A) or the sole parent notional tax offset (Subdivision 961-B), without which s 8 does not apply to them; omit for false",
        dependent_children: "integer, the dependent children and students (ITAA 1997 s 961-5(1)(c)) for whom the person or their spouse is entitled to the Subdivision 961-A notional tax offset; without a spouse, only those for whom family tax benefit was payable to the person (s 8(5) and (6)), and only with dependant_offset_entitled true; omit for none",
        medicare_levy_exemption_full_days: "integer from 0 to the days in the year, the days the person qualified for a full exemption (myTax 'Full 2% levy exemption - number of days', return label M1 V): a prescribed person under ITAA 1936 s 251U(1) in the medical category or as one not entitled to Medicare benefits, not as a foreign resident; omit for none",
        medicare_levy_exemption_half_days: "integer from 0 to the days in the year, the days the person qualified for a half exemption (label M1 W): in the medical category, but with a dependant outside the exemption categories (s 251U(3)); a day in both counts once, as a full day; omit for none",
        non_resident_days: "integer from 0 to the days in the year less 1, for a part-year resident: the days the person was not an Australian resident and so a prescribed person (ITAA 1936 s 251U(1)(d); ATO M1 category 2, counted at label V), only those on which every dependant was also a prescribed person (s 251U(2)); each a whole day (s 251U(3) gives no half), counted once and not also as a full or half exemption day; omit for none",
    }],
    examples: fields! {
        taxable_income: Text("30000"),
        section_9a_adjustment_applies: Flag(false),
    },
};
pub(crate) static PRIVATE_HEALTH_INSURANCE_REBATE: Worksheet = Worksheet {
    kind: "private_health_insurance_rebate",
    // The years whose thresholds and percentages the ATO publishes, from
    // 2020-21; the percentages from 1 April 2027 are refused line by line.
    periods: FromTable(|| [keys(PHI_EARLIER_THRESHOLDS), keys(SURCHARGE_THRESHOLDS)].concat()),
    review: (
        "2026-11-22",
        "Private Health Insurance Act 2007 ss 22-5, 22-15, 22-20, 22-25, 22-30, 22-35, 22-40, 22-45 and 282-18, compilation 42 (19 September 2026); ITAA 1997 ss 61-205, 61-210, 61-215 and 67-23, compilation 268 (1 October 2026); ATO Income thresholds and rates for the private health insurance rebate (22 June 2026) and its 2021 to 2024 pages (14 May 2025), with the Narelle, Peta, Mike and Elle, and Zoe and Charlie examples; Claiming the private health insurance rebate (QC72945), with the Toby and Donna examples; Your private health insurance statement (benefit codes)",
    ),
    evidence: evidence(
        "ATO Income thresholds and rates for the private health insurance rebate; Claiming the private health insurance rebate",
        "thresholds and rates for 2020-21 to 2026-27, examples (Narelle, Peta, Mike and Elle, Zoe and Charlie); examples (Toby, Donna)",
        "2026-06-22",
        "2026-11-22",
    ),
    required: &[fields! {
        income_for_surcharge_purposes: "AUD, the person's own income for surcharge purposes (ITAA 1997 s 995-1), as income-tests works it out for 2024-25 to 2026-27",
        lines: "list of 1 to 100 lines of the private health insurance statement, each an object with premiums_eligible (AUD decimal string, label J: the person's share of the premiums paid, without lifetime health cover loading), rebate_received (AUD decimal string, label K: the person's share of the premium reduction received, \"0\" for none) and benefit_code (integer, label L: 30, 35 or 40 for premiums paid 1 July to 31 March, 31, 36 or 41 for 1 April to 30 June, with the oldest insured person under 65, 65 to 69 or 70 or over)",
    }],
    optional: &[fields! {
        spouse_income_for_surcharge_purposes: "AUD, the income for surcharge purposes of the person's spouse, for a person married on 30 June (PHI Act s 22-30(1)(a) and (2); the ATO counts a spouse who died in the year); tests the combined income against the family thresholds; omit for a person without a spouse on 30 June",
        dependent_children: "integer from 0, the dependants who are children (Fringe Benefits Act meaning: under 21, or a full-time student under 25, maintained by the person); each after the first raises the family thresholds by $1,500 (s 22-40(4)); only with spouse_income_for_surcharge_purposes or maintained_dependent_person true; omit for none",
        maintained_dependent_person: "boolean, true when on any day in the year the person contributed in a substantial way to the maintenance of a dependent person (PHI Act Schedule 1: a person under 18 without a partner; a person aged 18 to 31 without a partner who is either in full-time education and a dependent student under the insurer's rules, or not in full-time education and a dependent non-student under the insurer's rules; or a person 18 or over, partnered or not, with a disability as the Private Health Insurance (Complying Product) Rules or the insurer's rules define it) who is their child or a sibling dependent on them; puts a person without a spouse on 30 June on the family thresholds (s 22-30(1)(b)); omit or false otherwise",
    }],
    // The ATO's Narelle example, 2025-26 (Income thresholds and rates for
    // the private health insurance rebate).
    examples: fields! {
        year: Text("2025-26"),
        income_for_surcharge_purposes: Text("83000"),
        lines: Json(r#"[{"premiums_eligible": "900", "rebate_received": "146", "benefit_code": 30}, {"premiums_eligible": "300", "rebate_received": "48", "benefit_code": 31}]"#),
    },
};
pub(crate) static MEDICARE_LEVY_SURCHARGE: Worksheet = Worksheet {
    kind: "medicare_levy_surcharge",
    // 2027-28 only with no day without cover, whose surcharge is nil
    // whatever the thresholds, which are not yet published.
    periods: FromTable(|| [keys(SURCHARGE_THRESHOLDS), vec!["2027-28"]].concat()),
    review: (
        "2026-11-14",
        "Medicare Levy Act 1986 ss 3(1), (3) and (3A), 3A, 8B and 8D, compilations 52 (2024-25) and 53; A New Tax System (Medicare Levy Surcharge - Fringe Benefits) Act 1999 ss 3, 6, 7, 12, 15 and 16, compilations 41 (2024-25) and 42; ATO Medicare levy surcharge income, thresholds and rates, with the Tom example (2026-27); M2 Medicare levy surcharge 2026, with the Josh, Jacinta and Jill and Kevin examples (2025-26)",
    ),
    evidence: evidence(
        "ATO Medicare levy surcharge income, thresholds and rates; M2 Medicare levy surcharge 2026",
        "thresholds and rates for 2024-25 to 2026-27, example (Tom); examples (Josh, Jacinta, Jill and Kevin)",
        "2026-06-22",
        "2026-11-14",
    ),
    required: &[fields! {
        taxable_income: "AUD, whole dollars, including any amount on which family trust distribution tax was paid (s 3(2A))",
        reportable_fringe_benefits: "AUD, the reportable fringe benefits total",
        income_for_surcharge_purposes: "AUD, the person's income for surcharge purposes, as the ATO's thresholds page lists it: taxable income without any assessable first home super saver released amount, plus reportable fringe benefits, total net investment loss, reportable super contributions, any amount on which family trust distribution tax was paid and, if taxable income is $1 or more, any exempt foreign employment income",
        days_without_cover: "integer from 0 to the days in the year, the days on which the person or, for a person with a spouse, the person, the spouse or a dependent child had no appropriate private patient hospital cover (s 3(5)), not counting a spouse or child who was then a prescribed person, or would have been but for ITAA 1936 s 251U(2) (s 8D(1)(b)); the days in the year for none",
    }],
    optional: &[fields! {
        spouse_income_for_surcharge_purposes: "AUD, the income for surcharge purposes of the person's spouse, for a person married for the whole year (s 3(3): not one living separately and apart; one who died in the year counts, s 3(3A)), including the spouse's share of trust net income on which the trustee is assessed under ITAA 1936 s 98 (s 8D(5)); omit for a person without a spouse or dependants all year",
        dependent_children: "integer, the MLS dependent children (Australian residents the person maintained: under 21, or 21 to 24 and studying full time), only with spouse_income_for_surcharge_purposes; each after the first raises the family thresholds; omit for none",
    }],
    // The ATO's Tom example, 2026-27.
    examples: fields! {
        year: Text("2026-27"),
        taxable_income: Text("90000"),
        reportable_fringe_benefits: Text("27000.00"),
        income_for_surcharge_purposes: Text("117000.00"),
        days_without_cover: Whole(365),
    },
};
pub(crate) static LOW_INCOME_TAX_OFFSET: Worksheet = Worksheet {
    kind: "low_income_tax_offset",
    periods: Fixed(&LOW_INCOME_TAX_OFFSET_YEARS),
    review: (
        "2026-10-15",
        "ITAA 1997 ss 61-110 and 61-115, compilation 266 (1 July 2026); ATO Low income tax offset page",
    ),
    evidence: evidence(
        "ATO low and middle income earner tax offsets",
        "example: taxable income over $37,000 but under $48,000",
        "2025-06-16",
        "2026-10-15",
    ),
    required: &[fields! {
        taxable_income: "AUD, whole dollars",
    }],
    optional: &[],
    examples: fields! {
        taxable_income: Text("40000"),
    },
};
pub(crate) static MINORS_INCOME: Worksheet = Worksheet {
    kind: "minors_income",
    // Part 2-42 reads the same in compilations 210 (1 July 2020), 223
    // (1 July 2021) and 268 (1 October 2026).
    // Division 6AA and ITRA ss 13 and 15 and Schedule 11 read the same in the
    // 1 July 2020 and current compilations; the ordinary scales it reuses
    // (RESIDENT_TAX_SCALES, FOREIGN_RESIDENT_TAX_SCALES) start at 2024-25.
    periods: Fixed(YEARS_2024_TO_2027),
    review: (
        "2026-11-22",
        "ITAA 1936 Division 6AA (ss 102AA to 102AGA), compilation 193 (1 October 2026), against compilation 169 (1 July 2020), which reads the same; Income Tax Rates Act 1986 ss 3, 13 and 15 and Schedules 7 and 11, compilation 66 (1 July 2026), against compilation 55 (1 July 2020), the same but for editorial changes; ITAA 1997 ss 61-115 and 995-1 (apportionable deductions), compilation 268 (1 October 2026); the ATO's 'Tax rates if you're under 18 years old' (last updated 1 June 2026) and 'A1 Under 18 2026' (30 May 2026)",
    ),
    evidence: evidence(
        "ATO Tax rates if you're under 18 years old",
        "tables 1 to 4: nil to $416, then 66% of the excess to $1,307 and 45% of the whole above it for a resident; 30% of the whole to $416, $124.80 plus 66% of the excess to $713 and 45% of the whole above it for a foreign resident",
        "2026-06-01",
        "2026-11-22",
    ),
    required: &[fields! {
        taxable_income: "AUD, whole dollars: your taxable income for the income year, from ordinary taxable income only",
        residency: "resident (an Australian resident for the whole year) or foreign_resident (a foreign resident for the whole year and a prescribed non-resident, as foreign-resident-tax takes)",
        under_18_on_30_june: "boolean: you were under 18 on 30 June, the last day of the income year (ITAA 1936 s 102AC(1)(a))",
        excepted_person: "none or the ITAA 1936 s 102AC(2) ground: full_time_occupation (b), carer_allowance (c)(i), disability_support_pension (c)(ii), disability_certificate (d), special_disability_trust (da), double_orphan_pension (e), double_orphan_pension_s1003 (f) or permanent_disability_certificate (g)",
        excepted_income: "list of up to 50 objects, each {ground, amount} with amount in AUD: excepted assessable income (ITAA 1936 s 102AE(2)) other than trust shares, ground employment, business, damages_or_compensation, death_benefit, public_fund, family_breakdown, deceased_estate, lottery_prize, partnership or accumulations, as limited by s 102AE(3) and (5) to (10); [] for none",
        trust_shares: "list of up to 50 objects, each {amount, division_6aa_part} in AUD: a share of a trust's net income included under s 97 or 100, and the part of it to which Division 6AA applies, attributable to trust income that is not excepted trust income (s 102AG); [] for none",
        other_assessable_income: "AUD: all other assessable income, which is eligible assessable income (s 102AE(1)), such as interest, dividends with franking credits, rent and net capital gains not from excepted property; nil for none",
        deductions_exclusive: "AUD: deductions that relate exclusively to eligible assessable income (s 102AD(a))",
        deductions_related: "AUD: the part of your other deductions, not apportionable deductions, that may appropriately be related to eligible assessable income (s 102AD(b))",
        apportionable_deductions: "AUD: your apportionable deductions (ITAA 1997 s 995-1: gifts under s 30-15 items 1, 2, 7 and 8 and rates and land tax under s 25-75), apportioned by s 102AD(c)",
        special_income_component: "boolean: your taxable income includes a special income component (an abnormal income amount, Income Tax Rates Act 1986 s 3(1)); true is refused",
    }],
    optional: &[fields! {
        full_time_occupation: "object of 4 booleans, for excepted_person full_time_occupation only, and then required: engaged_on_last_day (engaged in a full-time occupation on 30 June), three_months_in_year (for periods totalling at least 3 months in the year, ignoring a period followed later in the year by full-time education), intends_full_time_occupation_next_year and intends_full_time_education_next_year (on 30 June, for the next income year): ITAA 1936 s 102AC(6) to (8)",
        dependent_on_relatives: "boolean, for excepted_person double_orphan_pension, double_orphan_pension_s1003 or permanent_disability_certificate only, and then required: wholly or substantially dependent on relatives for support for the whole period, taken to be so whilst living with relatives unless the contrary is established (ITAA 1936 s 102AC(3) to (5)); true means not excepted",
    }],
    // TR 2022/3 example 20: Joe installs ducts to plans with his own tools
    // and is liable for defects; the amount is the site's.
    // The ATO's table 1 row 3 (Tax rates if you're under 18 years old):
    // part-time wages of $28,000 and $2,000 of dividends; figures fabricated.
    examples: fields! {
        year: Text("2025-26"),
        taxable_income: Text("30000"),
        residency: Text("resident"),
        under_18_on_30_june: Flag(true),
        excepted_person: Text("none"),
        excepted_income: Json(r#"[{"ground": "employment", "amount": "28000.00"}]"#),
        trust_shares: Json("[]"),
        other_assessable_income: Text("2000.00"),
        deductions_exclusive: Text("0.00"),
        deductions_related: Text("0.00"),
        apportionable_deductions: Text("0.00"),
        special_income_component: Flag(false),
    },
};
pub(crate) static RESIDENCY_TESTS: Worksheet = Worksheet {
    kind: "residency_tests",
    // ITAA 1936 s 6(1) 'resident' reads the same in compilations 169
    // (1 July 2020) and 193 (1 October 2026).
    periods: Fixed(YEARS_2020_TO_2027),
    review: (
        "2026-11-22",
        "ITAA 1936 s 6(1), 'resident or resident of Australia' paragraph (a), compilation 193 (1 October 2026), against compilation 169 (1 July 2020), which reads the same; TR 2023/1 paragraphs 3, 55, 63 to 65, 83 to 87 and footnote 51, 96, 105 to 108 and examples 5, 7, 10, 11, 13, 14, 15, 16 and 18",
    ),
    evidence: evidence(
        "TR 2023/1",
        "Examples 5 (Conchita), 7 (Mark), 10 (Brian), 11 (Stuart), 13 (Aiko), 14 (Alani), 15 (Grace), 16 (Megan) and 18 (Ryan); paragraph 86 and footnote 51 for the day count",
        "2023-06-07",
        "2026-11-22",
    ),
    required: &[fields! {
        resides: "boolean, your judgement: you resided in Australia according to the ordinary meaning of the word at some time in the income year (s 6(1), resident (a); TR 2023/1 paragraphs 12 and 17 to 54); never inferred from the dates",
        domicile_in_australia: "boolean, your judgement: your domicile (of origin, dependence or choice, under the common law and the Domicile Act 1982) was in Australia (s 6(1)(a)(i); TR 2023/1 paragraphs 56 to 62)",
        permanent_place_of_abode_outside: "boolean, your judgement: your permanent place of abode was outside Australia, having definitely abandoned residence in Australia and begun living permanently in one other country (s 6(1)(a)(i); TR 2023/1 paragraphs 63 to 82); read only when domicile_in_australia is true",
        presence: "list of up to 400 objects {from, to}, each a YYYY-MM-DD date: the periods you were in Australia, both days counted; the days inside the income year are counted once each, part days as whole days (TR 2023/1 paragraphs 86 and 87); an empty list for none",
        usual_place_of_abode_outside: "boolean, your judgement: your usual place of abode was outside Australia (s 6(1)(a)(ii); TR 2023/1 paragraphs 88 to 91); read only at 183 days or more (184 in 2023-24)",
        intends_to_take_up_residence: "boolean, your judgement: you intended to take up residence in Australia (s 6(1)(a)(ii); TR 2023/1 paragraphs 92 to 95); read only at 183 days or more (184 in 2023-24)",
        commonwealth_super: "none, pss_member (a member of the PSS, the scheme established by deed under the Superannuation Act 1990), css_eligible_employee (an eligible employee for the Superannuation Act 1976), partner_of_member (the spouse, including a de facto partner, of either) or child_under_16_of_member (s 6(1)(a)(iii)); TR 2023/1 paragraph 96: active members only",
        resident_elsewhere: "boolean: you were also a resident of another country under that country's law; with a resident result this is refused, as a tax treaty's tie-breaker may apply (TR 2023/1 paragraph 108)",
    }],
    optional: &[],
    // TR 2023/1 example 5: Conchita holidays in Australia for 9 months;
    // the dates are fabricated to fit.
    examples: fields! {
        year: Text("2025-26"),
        resides: Flag(false),
        domicile_in_australia: Flag(false),
        permanent_place_of_abode_outside: Flag(false),
        presence: Json(r#"[{"from": "2025-08-01", "to": "2026-04-30"}]"#),
        usual_place_of_abode_outside: Flag(true),
        intends_to_take_up_residence: Flag(false),
        commonwealth_super: Text("none"),
        resident_elsewhere: Flag(false),
    },
};
pub(crate) static LODGMENT_REQUIRED: Worksheet = Worksheet {
    kind: "lodgment_required",
    // Each year's lodgment instrument, read on the register; none for the
    // 2027 year yet.
    periods: Fixed(&[
        "2020-21", "2021-22", "2022-23", "2023-24", "2024-25", "2025-26",
    ]),
    review: (
        "2026-11-22",
        "Notices of Requirement to Lodge a Return for the Income Year Ended 30 June 2021 (F2021L00577), 2022 (F2022L00508) and 2023 (F2023L00533), Tables A, B, J, K and P and sections 3.3 and 4; Taxation Laws (Requirement to Lodge a Return for the 2024 Year) Instrument 2024 (F2024L00550), 2025 Year (F2025L00570) and 2026 Year (F2026L00618), ss 6(2), 6(3), 6(10), 7(1)(f), 7(2), 7(3) and 8(1); the 2024 explanatory statement, paragraph 17",
    ),
    evidence: evidence(
        "Each year's lodgment instrument",
        "The thresholds of s 6(2)(i) and (o), 6(3)(a), 6(10)(b), 7(1)(f)(ii), 7(2)(b) and 7(3)(b), and Tables A, B, J, K and P of the Notices",
        "2026-05-22",
        "2026-11-22",
    ),
    required: &[fields! {
        residency: "object: {status: whole_year}, {status: part_year, months: 1 to 12, counting the months you became and stopped being a resident} or {status: none, taxable_australian_income: boolean, income including capital gains taxable in Australia other than the withholding payments s 6(3)(b) excludes}; residency-tests gives the status",
        taxable_income: "AUD: your taxable income for the year",
        dividends_and_franking_credits: "AUD: your assessable income from dividends or distributions and franking credits (s 6(2)(i) and (o))",
        under_18: "null, or for a person under 18 at all times in the year {income_excluding_work: AUD, income other than salary, wages or other payments for work personally performed} (s 6(2)(i))",
        triggers: "list of the conditions that applied in the year, each a stated fact: payg_withheld (s 6(2)(a), other than the payments it excludes), tax_loss, net_capital_loss, business, primary_production_trust, primary_production_partnership, exempt_overseas_income (s 23AF or 23AG income and $1 or more of other income), payg_instalment, special_professional, private_health_offset (s 6(2)(m)), reportable_amounts (s 6(2)(n)), co_contribution, contributions_cap and super_lump_sum (s 6(2)(r))",
        study_loan: "null, or with an accumulated HELP, TSL or AASL, or VSL debt on the 1 June before the year {income: AUD, income including foreign-sourced income} (s 6(10)); read only for a foreign resident at some time in the year",
        working_holiday_maker: "null, or when you derived assessable income from Australian sources as a working holiday maker {other_assessable_income: boolean, taxable_income_excluding_remainders: AUD} (s 7(1)(f))",
        listed_payment: "null, or when your assessable income included a payment the year's instrument lists, such as jobseeker or austudy payment {other_assessable_income: boolean} (s 7(2))",
        sapto: "null, or when you qualified for the seniors and pensioners tax offset {rebate_income: AUD, category: single (single, widowed or separated at any time), apart (otherwise, living apart from your spouse due to illness, or either of you in a nursing home, at any time) or together} (s 7(3))",
        child_support_parent: "boolean: you were a parent liable for or entitled to child support; refused when this instrument does not require a return, as the separate instrument for parents may",
    }],
    optional: &[],
    // A resident employee for the whole of 2025-26 whose employer withheld
    // PAYG; the figures are fabricated.
    examples: fields! {
        year: Text("2025-26"),
        residency: Json(r#"{"status": "whole_year"}"#),
        taxable_income: Text("15000.00"),
        dividends_and_franking_credits: Text("0.00"),
        under_18: Json("null"),
        triggers: Json(r#"["payg_withheld"]"#),
        study_loan: Json("null"),
        working_holiday_maker: Json("null"),
        listed_payment: Json("null"),
        sapto: Json("null"),
        child_support_parent: Flag(false),
    },
};
