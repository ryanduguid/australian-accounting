// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use super::super::Example::{Flag, Json, Text, Whole};
use super::Periods::Fixed;
use super::{Worksheet, YEARS_2017_TO_2027, YEARS_2020_TO_2027, YEARS_2024_TO_2027, evidence};

pub(crate) static BORROWING_EXPENSES: Worksheet = Worksheet {
    kind: "borrowing_expenses",
    // ITAA 1997 s 25-25 sets no figure by year; its step 1 was last
    // substituted by Act No 15 of 2017 from 1 April 2017. From 2027-28 the
    // result is flagged for s 26-155, which it does not apply.
    periods: Fixed(&[
        "2017-18", "2018-19", "2019-20", "2020-21", "2021-22", "2022-23", "2023-24", "2024-25",
        "2025-26", "2026-27", "2027-28",
    ]),
    review: (
        "2026-11-19",
        "ITAA 1997 s 25-25 with its history notes, s 26-50 and s 26-155 on the ATO's legal database; Acts Interpretation Act 1901 ss 2G and 36, compilation 39 (28 March 2026); Borrowing expenses (last updated 22 May 2026): the Peter and the Fiona and Max examples",
    ),
    evidence: evidence(
        "tax-examples-deductions",
        "4-160",
        "2026-06-30",
        "2026-11-19",
    ),
    required: &[fields! {
        borrowing_expenses: "AUD, this loan's expenditure for borrowing the money, such as establishment, valuation and mortgage document fees and stamp duty on the mortgage, but not interest; incurred in the income year the loan began",
        other_borrowing_expenses_in_year: "AUD, the income-producing share of the taxpayer's other borrowing expenses incurred in that income year, for the s 25-25(6) $100 test",
        income_use: "decimal fraction from 0 to 1, the extent the borrowed money is used to produce assessable income, the same in every income year of the loan",
        loan_start: "YYYY-MM-DD, the first day the money was borrowed",
        loan_term_end: "YYYY-MM-DD or null, the last day of the period the original loan contract specifies",
        repaid_on: "YYYY-MM-DD or null, the day the loan was repaid",
        section_26_50_applies: "boolean, false only when the property is not a leisure facility, or s 26-50(3) applies to it at all times in the income year (such as a holiday home held mainly to produce rent)",
    }],
    optional: &[],
    examples: fields! {
        borrowing_expenses: Text("1600.00"),
        other_borrowing_expenses_in_year: Text("0.00"),
        income_use: Text("1"),
        loan_start: Text("2024-07-03"),
        loan_term_end: Text("2049-07-02"),
        repaid_on: Json("null"),
        section_26_50_applies: Flag(false),
        year: Text("2024-25"),
    },
};
pub(crate) static RENTAL_PROPERTY: Worksheet = Worksheet {
    kind: "rental_property",
    // ITAA 1997 ss 8-1, 26-31, 40-27 and Division 43 read the same from
    // 2020-21 (no amendment after Act No. 126 of 2017 in compilation 264's
    // history but s 43-145's build to rent manner, out of scope); the tax
    // effect is refused before 2024-25, the first year resident-tax holds.
    periods: Fixed(YEARS_2020_TO_2027),
    review: (
        "2026-11-22",
        "ITAA 1997 ss 6-5, 8-1, 26-31, 26-102, 40-27, 43-10, 43-15, 43-20, 43-25, 43-80, 43-140, 43-145, 43-210, 43-215, 43-220, 43-230, 43-235 and 43-240 on the ATO's legal database, with the amendment history of compilation 264 (21 May 2026); Treasury Laws Amendment (Housing Tax Integrity) Act 2017 (No. 126, 2017) Schedule 1 and Schedule 2 item 13; TR 2000/2 paragraphs 13 to 26; TR 93/32 paragraphs 6 and 11 to 13; ATO Rental properties guide 2026 (NAT 1729-06.2026, current at 1 June 2026): the time-based method, Tables 1 and 2 and Examples 1, 2, 12, 20 to 23, 29, 33, 34 and 40; s 25-25 through borrowing-expenses-schedule (checked 19 November 2026) and the resident scale through resident-tax",
    ),
    evidence: evidence(
        "ATO Rental properties guide 2026 (NAT 1729-06.2026)",
        "Examples 1, 2, 12, 20 to 23, 29, 33, 34 and 40 and Tables 1 and 2",
        "2026-05-30",
        "2026-11-22",
    ),
    required: &[fields! {
        ownership_share: "decimal fraction above 0 and at most 1 with at most 10 decimal places as written (trailing zeros count): your legal interest in the property (TR 93/32); income, expenses, decline in value and construction expenditure are the whole property's and are multiplied by it",
        acquired: "YYYY-MM-DD: when you acquired the property, on or before the last day of the year",
        disposed: "YYYY-MM-DD or null: when you stopped holding it, in the year",
        days_available: "integer: the days in the year you held it that it was let, or available for rent on commercial terms (Rental properties guide 2026, 'Time-based method')",
        section_26_50_applies: "boolean: s 26-50 denies the costs of owning it as a holiday home; true is refused",
        income: "object of AUD amounts, the whole property's: rental_income and other_rental_income (ITAA 1997 s 6-5)",
        expenses: "object of AUD amounts, the whole property's, for expenses relating to it for the whole period held, which the time-based share apportions, by line: advertising_for_tenants, body_corporate_fees, cleaning, council_rates, gardening, insurance, land_tax, legal_expenses, pest_control, property_agent_fees, repairs_and_maintenance, stationery_telephone_postage, travel (denied, s 26-31), water_charges and sundry",
        rental_only_expenses: "object of AUD amounts by the same lines, for expenses relating solely to renting (agent commission, advertising for tenants), which are not apportioned",
        loans: "list of objects, your own share of each loan, each with interest (AUD charged in the year), principal_for_rental and principal_total (AUD, the outstanding principal used for the rental and in total, TR 2000/2 paragraph 16) and redrawn_in_year (boolean; true is refused)",
        borrowing_loans: "list of objects as borrowing-expenses-schedule takes loans, your own borrowing expenses only; empty for none",
        capital_works: "list of objects, the whole property's, each with construction_expenditure (AUD, given, never derived), kind (building or structural_improvement), began and first_used (YYYY-MM-DD) and taken_to_begin_before_16_september_1987 (boolean, s 43-220(1)(a) or (b); required for a building begun after 15 September 1987)",
        depreciating_assets: "list of objects, the whole property's, each with decline_in_value (AUD from its start time to the end of the days held, before any private use reduction), acquired (YYYY-MM-DD, when you acquired it or entered into the contract under which you did, if earlier: Act No. 126 of 2017 Schedule 2 item 13), first_used (YYYY-MM-DD, its start time, first used or installed ready for use), held_when_first_used, residence_or_private_use and low_value_pool (booleans), and new_premises_exception (boolean, for an asset not held when first used) and deductible_in_2016_17 (boolean, for an asset acquired before 9 May 2017) where needed (s 40-27)",
    }],
    optional: &[fields! {
        other_taxable_income: "AUD, whole dollars, 2024-25 to 2026-27 only: the taxable income apart from this property, for the tax at the resident scale without and with the net rent",
    }],
    // Peter's loan (ATO, Borrowing expenses) from 3 July 2024, refinanced
    // on 2 March 2026 by a second loan whose money is half used to produce
    // income from 2026-27.
    // The ATO's Rental properties guide 2026, Example 34: a holiday home
    // let mainly for rent, held all year and available 330 days, owned in
    // equal shares; the $37,000 of costs is entered on one line.
    examples: fields! {
        year: Text("2025-26"),
        ownership_share: Text("0.5"),
        acquired: Text("2024-07-01"),
        disposed: Json("null"),
        days_available: Whole(330),
        section_26_50_applies: Flag(false),
        income: Json(r#"{"rental_income": "50000.00"}"#),
        expenses: Json(r#"{"sundry": "37000.00"}"#),
        rental_only_expenses: Json(r#"{"property_agent_fees": "3000.00"}"#),
        loans: Json("[]"),
        borrowing_loans: Json("[]"),
        capital_works: Json("[]"),
        depreciating_assets: Json("[]"),
    },
};
pub(crate) static NON_RESIDENT_WITHHOLDING: Worksheet = Worksheet {
    kind: "non_resident_withholding",
    // TAA Sch 1 Subdivs 12-F, 12-H and 12-FB, IT(DIRWHT)A 1974 s 7,
    // IT(MITWHT)A 2008 s 4, TAR 2017 ss 26, 31 to 34, 39 to 45 and 48 to 51
    // (sunsets 1 October 2027) and ITRA 1986 s 23(2) and Sch 7 Pt II cl 1
    // (table for 2024-25 onwards) share the same rates across these years.
    periods: Fixed(YEARS_2024_TO_2027),
    review: (
        "2026-11-24",
        "TAA 1953 Sch 1 Subdivs 12-F (ss 12-210 to 12-300), 12-FB (ss 12-315 to 12-319), 12-H (ss 12-383 to 12-450) and ss 12-1, 15-10 and 15-15, compilation 227 (C2026C00468, 1 October 2026); ITAA 1936 Div 11A ss 128B to 128D, compilation 193 (C2026C00454, 1 October 2026); Income Tax (Dividends, Interest and Royalties Withholding Tax) Act 1974 s 7 (C2007C00596, 24 September 2007); Income Tax (Managed Investment Trust Withholding Tax) Act 2008 s 4, compilation 3 (C2019C00219, 1 July 2019); Taxation Administration Regulations 2017 ss 26, 31 to 34, 39 to 45 and 48 to 51, compilation 18 (F2026C01210, 14 November 2026); Income Tax Rates Act 1986 s 23(2) and Sch 7 Pt II cl 1, compilation 66 (C2026C00300, 1 July 2026); Act No. 138 of 2024 Sch 1 (active build to rent exclusion in s 12-450(5) from 1 January 2025)",
    ),
    evidence: evidence(
        "TAA 1953 Sch 1, ITAA 1936 s 128B, IT(DIRWHT)A 1974, IT(MITWHT)A 2008, TAR 2017 and ITRA 1986",
        "statutory rate schedules across Subdivisions 12-F, 12-H and 12-FB, TAR 2017 s 26 whole-dollar truncation and s 12-300(b) ceiling cases",
        "2026-11-14",
        "2026-11-24",
    ),
    required: &[fields! {
        payment_type: "dividend, interest, royalty (Subdivision 12-F), mit_fund_payment (Subdivision 12-H), gaming_junket, entertainment_or_sports or construction (Subdivision 12-FB / s 12-315); capital_gains is refused (use foreign-resident-withholding)",
        payment: "AUD: the gross monetary payment dealt with under the Subdivision (excluding non-cash benefits under Division 14 and LAFHA or expense payment benefits disregarded under TAA Sch 1 s 12-1(2) and (3))",
    }],
    optional: &[fields! {
        franked_amount: "AUD, payment_type dividend only, and then required: the franked part of the dividend exempt from withholding tax under ITAA 1936 s 128B(3)(ga)(i)",
        conduit_foreign_income: "AUD, payment_type dividend only, and then required: the unfranked part declared to be conduit foreign income (ITAA 1997 ss 802-15 and 802-17)",
        treaty_rate: "null or decimal string from 0 to the domestic rate (0.30 for dividend or royalty, 0.10 for interest), Subdivision 12-F types only, and then required: the maximum rate under an applicable double tax agreement or international tax sharing treaty (TAR 2017 ss 40 and 42; TAA Sch 1 s 12-300); pass null where domestic rates apply or TAR 2017 s 40(3) excludes the treaty rate for a US tax-exempt dividend",
        information_exchange_country: "boolean, payment_type mit_fund_payment only, and then required: whether the recipient's address or place for payment (ss 12-385(3)(a) and 12-390(3)(a)), or residency for a non-custodian intermediary (s 12-390(6)(a)), is in an information exchange country listed in TAR 2017 s 34",
        clean_building_mit_amount: "AUD, payment_type mit_fund_payment only, and then required: the part of payment attributable to a clean building MIT (s 12-425) and not non-concessional MIT income (s 12-385(3)(a)(ii))",
        non_concessional_mit_income: "AUD, payment_type mit_fund_payment only, and then required: the part of payment attributable to non-concessional MIT income (s 12-435, excluding affordable housing under s 12-450(3) and active build to rent income under s 12-450(5) from 1 January 2025)",
        company_not_acting_as_agent: "boolean, payment_type mit_fund_payment only, and then required: true where the entity withholding under s 12-390 is a company not acting in the capacity as agent for the recipient (apart from s 12-420), which s 12-390(10)(a) exempts from withholding; false for a withholding MIT under s 12-385, a non-company entity, or a company acting as agent",
        payee_entity: "individual or company, payment_type entertainment_or_sports only, and then required (TAR 2017 s 50(2)); trusts, partnerships and other entities are refused",
        base_rate_entity: "boolean when payee_entity is company (25% if true, 30% if false, ITRA 1986 s 23(2)), or null when payee_entity is individual; payment_type entertainment_or_sports only, and then required",
        contract_date: "YYYY-MM-DD, payment_type construction only, and then required: date the contract for works or related activities was entered into; contracts on or before 30 June 2004 are refused (TAR 2017 s 33(1))",
        variation_rate: "null or decimal string from 0 to 1, Subdivision 12-FB types only, and then required: a Commissioner's varied withholding rate under TAA Sch 1 s 15-15 (individual written notice or class variation)",
        exempt: "boolean, all payment types, required: whether a statutory exemption makes no withholding tax payable (s 12-300(a) for Subdivision 12-F; ss 12-385(5) and 12-390(10)(b) for Subdivision 12-H) or a Commissioner's written exemption under s 12-319(1) is in force for Subdivision 12-FB",
        already_withheld: "AUD, Subdivisions 12-F and 12-FB only, and then required: amounts already withheld from this payment under the same Subdivision (TAA Sch 1 s 12-300(b); TAR 2017 s 48(2)); 0.00 for none",
    }],
    // An unfranked dividend of $10,000.00 ($4,000.00 franked, $1,000.00
    // conduit foreign income, $5,000.00 unfranked non-CFI) paid to a
    // resident of a 15% treaty country: $750.00 withheld.
    examples: fields! {
        year: Text("2025-26"),
        payment_type: Text("dividend"),
        payment: Text("10000.00"),
        franked_amount: Text("4000.00"),
        conduit_foreign_income: Text("1000.00"),
        treaty_rate: Text("0.15"),
        exempt: Flag(false),
        already_withheld: Text("0.00"),
    },
};
pub(crate) static RESIDENTIAL_VACANCY_FEE: Worksheet = Worksheet {
    kind: "residential_vacancy_fee",
    // TAA Sch 1 s 14-200 from 1 July 2017 (Act No. 57 of 2017) to 30 June
    // 2027; 15% and no threshold from 1 January 2025 (Act No. 135 of 2024).
    // FATA 1975 Part 6A (ss 115A to 115T) and Fees Imposition Regulations
    // 2020 Part 3 (commenced 1 January 2021, s 62): vacancy years starting
    // in 2020-21 to 2026-27 (each ending on or after 30 June 2021), with
    // doubled fees for vacancy years starting on or after 9 April 2024
    // (Act No. 17 of 2024 Sch 2, Regs s 67(2)).
    periods: Fixed(YEARS_2020_TO_2027),
    review: (
        "2026-11-24",
        "FATA 1975 Part 6A (ss 115A to 115T), compilation 35 (C2025C00672, 5 December 2025); FATR 2015 Div 4A (ss 43C and 43D), compilation 20 (F2025C01038, 1 November 2025); Fees Imposition Act 2015 ss 5 to 9, compilations 4 to 6 (C2021C00021, C2022C00334, C2024C00141); Fees Imposition Amendment Act 2024 (No. 17, 2024, C2024A00017); Fees Imposition Regulations 2020 Part 2 Div 2, Part 3 (ss 42 to 46), ss 53, 57, 59 to 61A and 67, compilations 1, 2 and 4 (F2021C00683, F2022C00757, F2024C01252); ATO Vacancy fee return for foreign owners and Residential fees for a foreign person pages; Treasury Guidance Note 6 (v5, 1 July 2026), Guidance Note 10 (v12, 18 September 2026) and Schedule of Fees (v8, June 2026)",
    ),
    evidence: evidence(
        "ATO Vacancy fee return for foreign owners and Residential fees for a foreign person pages; Treasury Guidance Notes 6 (v5) and 10 (v12)",
        "Myeong ($13,200 pre-9 April 2024, $26,400 from 1 August 2024), Edmond (vacancy year and 30-day due date), Rishi ($62,600 for 2026-27 exemption certificate), Sara (25% tenant in common), GN10 Example 34 ($88,500 to $177,000 established dwelling) and GN6 Examples 23 to 27 (short-stay exclusion and late-return deemed liability)",
        "2026-09-18",
        "2026-11-24",
    ),
    required: &[fields! {
        vacancy_year_start: "YYYY-MM-DD inside the stated financial year: the first day of this 12-month vacancy year (occupation day or its anniversary, FATA 1975 s 115C(2) and (3))",
        held_full_vacancy_year: "boolean: whether the owner continuously held the residential land interest as a foreign person for the entire 12-month vacancy year (false if sold, transferred, deceased or ceased to be a foreign person during the year)",
        residentially_occupied_days: "JSON integer from 0 to days in the vacancy year (365 or 366): distinct days the dwelling was residentially occupied by the owner or a relative, occupied under a lease or licence of at least 30 days, or genuinely available on the rental market for terms of at least 30 days (FATA s 115C(4); excludes short-term stays under 30 days)",
        return_lodged_on_time: "boolean: whether the annual vacancy fee return was lodged within 30 days after the end of the vacancy year (FATA s 115D(1); false deems liability under s 115D(3) and overrides FATR s 43D exemptions)",
        exemption: "null, or the FATR 2015 s 43D(2) exemption ground supported by evidence: damaged_unsafe_or_unsuitable, substantial_repairs_or_renovations, legal_restriction_or_court_order or medical_or_residential_care",
        acquisition_basis: "notifiable_action (Fees Regulations s 43), developer_exemption_certificate (s 44), other_exemption_certificate (s 45), no_notice_order (s 46) or build_to_rent (refused)",
        ownership: "sole, joint_tenants (FATA s 115D(4), Fees Regulations s 57(1)) or tenants_in_common (s 57(2))",
        application_fee_waiver: "none, full (Fees Regulations ss 43(b) and 46(b)) or partial (refused)",
        vacancy_fee_waiver_or_remission: "boolean: true if relying on a discretionary Treasurer or Commissioner waiver or remission under FATA s 115H (refused)",
    }],
    optional: &[fields! {
        application_fee_payable: "AUD above nil: the original foreign investment application fee payable by this owner (Fees Regulations ss 43(a), 45(a) or 46(a), already apportioned if tenants_in_common); omit when deriving from consideration or when application_fee_waiver is full",
        consideration: "AUD above nil: consideration for acquiring the residential land interest, used with dwelling_kind and application_date to derive the statutory application fee under Fees Regulations Part 2 Div 2 and s 53 (required for developer_exemption_certificate; omit with application_fee_payable or full waiver)",
        dwelling_kind: "new_or_near_new or established (required when deriving from consideration or for a post-9 April 2024 full waiver; established is refused for developer_exemption_certificate)",
        application_date: "YYYY-MM-DD from 2021-01-01 to 2027-06-30: date the notice or application was given (or date of acquisition for developer_exemption_certificate); required when deriving from consideration or for a post-9 April 2024 full waiver",
        ownership_share: "decimal string strictly between 0 and 1: this tenant in common's share of the interest (Fees Regulations s 57(2)); required for tenants_in_common when deriving from the schedule or under a full waiver, omitted otherwise",
    }],
    // The ATO's multiple vendor example: Zac (foreign resident, no
    // document) and Jen (clearance certificate) sell a $1 million property
    // in equal shares under a contract of 1 February 2025.
    // The ATO's Myeong example (Vacancy fee return for foreign owners):
    // $850,000 new townhouse settled 1 August 2022, $13,200 application fee,
    // vacancy year 1 August 2024 to 31 July 2025 -> doubled fee $26,400.
    examples: fields! {
        year: Text("2024-25"),
        vacancy_year_start: Text("2024-08-01"),
        held_full_vacancy_year: Flag(true),
        residentially_occupied_days: Whole(120),
        return_lodged_on_time: Flag(true),
        exemption: Json("null"),
        acquisition_basis: Text("notifiable_action"),
        ownership: Text("sole"),
        application_fee_waiver: Text("none"),
        vacancy_fee_waiver_or_remission: Flag(false),
        application_fee_payable: Text("13200.00"),
    },
};
pub(crate) static FOREIGN_RESIDENT_WITHHOLDING: Worksheet = Worksheet {
    kind: "foreign_resident_withholding",
    periods: Fixed(YEARS_2017_TO_2027),
    review: (
        "2026-11-22",
        "TAA 1953 Sch 1 ss 14-200, 14-210, 14-215, 14-220 and 14-235, compilation 227 (1 October 2026), against compilations 148 (1 July 2017) and 215 (11 December 2024) and the compilation of 1 January 2025; Acts No. 57 of 2017 and No. 135 of 2024 Sch 1; ITAA 1997 ss 108-7 and 109-5; F2016L01123 and LI 2026/38 (F2026L01231); the ATO's foreign resident capital gains withholding pages (last updated 22 June to 9 October 2026)",
    ),
    evidence: evidence(
        "ATO foreign resident capital gains withholding pages",
        "the rate examples (Jane and Toni), the clearance certificate examples (Willow and Stanley, Maisie and Max) and the multiple vendor examples (Zac and Jen, Kim)",
        "2026-10-09",
        "2026-11-22",
    ),
    required: &[fields! {
        payment: "capital_gains: foreign resident capital gains withholding (TAA Sch 1 s 14-200); any other payment is refused",
        acquisition_date: "YYYY-MM-DD in the year given: when the contract was entered into or, if none, when the vendor stopped being the owner (ITAA 1997 s 109-5(2) item A1); it sets the rate",
        asset: "taxable_australian_real_property or company_title_interest (s 14-210(1)(e)); anything else is refused",
        market_value: "AUD: the asset's market value just after the transaction; for taxable Australian real property, an interest in real property, add any similar interests in the same property (s 14-215(2), (3)); a company title interest is the shares, valued alone; before 1 January 2025 a value under $750,000 excludes the transaction",
        cost_base_first_element: "AUD: the first element of the asset's cost base just after the acquisition: the price, or market value where you do not deal at arm's length, GST inclusive less any input tax credit you are entitled to (s 14-200(3)(a)(i))",
        option_payments: "AUD: what you paid, and the market value of property you gave, for an option you exercised to acquire the asset, or to renew or extend it (s 14-200(3)(a)(ii)); nil for none",
        sale_price: "AUD: the sale price as the contract states it, GST inclusive where GST applies, with no input tax credit or option payment taken off, or the market value where you do not deal at arm's length; a notice of variation does not apply when this exceeds its maximum sale price",
        vendors: "list of 1 to 50 objects {interest, document}: interest, a positive decimal string, is the vendor's share of the asset just before the acquisition relative to the others (equal for joint tenants); document is none, clearance_certificate (given before you pay, its period covering the contract date) or variation with rate (the notice's varied rate, 0 to 1) and maximum_price (AUD)",
        exclusion: "null, or the s 14-215 exclusion that applies: approved_stock_exchange, crossing_system, already_withheld, securities_lending, insolvent_company or bankruptcy",
        class_variation_to_nil: "boolean: a class variation under s 14-235(5) varies the amount to nil, such as LI 2026/38 ss 7 to 10 (death, exempt entity, relationship breakdown, mortgagee sale with no residue)",
    }],
    optional: &[],
    examples: fields! {
        year: Text("2024-25"),
        payment: Text("capital_gains"),
        acquisition_date: Text("2025-02-01"),
        asset: Text("taxable_australian_real_property"),
        market_value: Text("1000000.00"),
        cost_base_first_element: Text("1000000.00"),
        option_payments: Text("0.00"),
        sale_price: Text("1000000.00"),
        vendors: Json(r#"[{"interest": "1", "document": "none"}, {"interest": "1", "document": "clearance_certificate"}]"#),
        exclusion: Json("null"),
        class_variation_to_nil: Flag(false),
    },
};
pub(crate) static BORROWING_EXPENSES_SCHEDULE: Worksheet = Worksheet {
    kind: "borrowing_expenses_schedule",
    periods: Fixed(&[
        "2017-18", "2018-19", "2019-20", "2020-21", "2021-22", "2022-23", "2023-24", "2024-25",
        "2025-26", "2026-27", "2027-28",
    ]),
    review: (
        "2026-11-19",
        "ITAA 1997 s 25-25 with its history notes, s 26-50 and s 26-155 on the ATO's legal database; Acts Interpretation Act 1901 ss 2G and 36, compilation 39 (28 March 2026); Borrowing expenses (last updated 22 May 2026): the Peter and the Fiona and Max examples",
    ),
    evidence: evidence(
        "tax-examples-deductions",
        "4-160",
        "2026-06-30",
        "2026-11-19",
    ),
    required: &[fields! {
        loans: "list of objects, one for each loan, each stating: borrowing_expenses (AUD, as for borrowing_expenses, incurred in the income year the loan began); loan_start (YYYY-MM-DD, the first day the money was borrowed, from 1 July 2017 to the end of the year asked about); loan_term_end and repaid_on (YYYY-MM-DD or null, as for borrowing_expenses); income_use (a decimal fraction from 0 to 1 for every income year of the loan, or an object giving one for each income year from the year the loan began to the year its period ends, such as {\"2025-26\": \"1\", \"2026-27\": \"0.5\"}); section_26_50_applies (boolean, as for borrowing_expenses; true is refused); and optionally refinances (the number, from 1, of an earlier loan in the list that this loan repaid on its loan_start, which must be that loan's repaid_on)",
    }],
    optional: &[fields! {
        other_borrowing_expenses: "object of income years (such as \"2025-26\") and AUD amounts: the income-producing share of borrowing expenses incurred that year on loans not in loans, for the s 25-25(6) $100 test",
    }],
    examples: fields! {
        year: Text("2026-27"),
        loans: Json(r#"[{"borrowing_expenses": "1600.00", "loan_start": "2024-07-03", "loan_term_end": "2049-07-02", "repaid_on": "2026-03-02", "income_use": "1", "section_26_50_applies": false}, {"borrowing_expenses": "900.00", "loan_start": "2026-03-02", "loan_term_end": null, "repaid_on": null, "income_use": {"2025-26": "1", "2026-27": "0.5", "2027-28": "0.5", "2028-29": "0.5", "2029-30": "0.5", "2030-31": "0.5"}, "section_26_50_applies": false, "refinances": 1}]"#),
    },
};
