// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use super::super::Example::{Flag, Json, Text};
use super::Periods::Fixed;
use super::{Worksheet, YEARS_2020_TO_2027, YEARS_2025_TO_2027, evidence};

pub(crate) static FRANKING_ACCOUNT: Worksheet = Worksheet {
    kind: "franking_account",
    // ITAA 1997 Division 205 sets no figure by year; the years the
    // Act as compiled on 19 November 2026 and the ATO's Franking account
    // tax return 2026 instructions were read for, with the 25% and 30%
    // rates for imputation purposes.
    periods: Fixed(YEARS_2025_TO_2027),
    review: (
        "2026-11-19",
        "ITAA 1997 ss 202-60, 202-65, 202-75, 203-20 to 203-55, 204-70, 204-75, 205-15, 205-25, 205-30, 205-40, 205-45, 205-50, 205-70, 214-15 to 214-25, 214-150 and 214-155, on the ATO's legal database; New Business Tax System (Franking Deficit Tax) Act 2002 s 5 (C2004A00982) and (Over-franking Tax) Act 2002 s 5 (C2004A00981), latest versions on the Federal Register of Legislation; the ATO's Franking account tax return 2026 instructions (published 30 May 2026): How to get, About (example 2), How to lodge and pay, and sections A, B (examples 4 and 5) and C (examples 7 to 9)",
    ),
    evidence: evidence(
        "ATO Franking account tax return 2026 instructions",
        "About example 2; section B examples 4 and 5; section C examples 7 to 9",
        "2026-05-30",
        "2026-11-19",
    ),
    required: &[fields! {
        private_company: "boolean, true when the entity is a private company for the income year (ITAA 1997 s 995-1(1)): its franking period is then the income year (s 203-45)",
        benchmark_rule_exempt: "boolean, true when s 203-20 exempts the entity from the benchmark rule for the year's franking periods: a listed public company meeting s 203-20(1)(a) throughout, or its 100% subsidiary; false for a private company",
        corporate_tax_rate: "decimal string, 0.25 or 0.30: the entity's corporate tax rate for imputation purposes for the income year",
        opening_balance: "AUD, may be negative: the franking account balance at the end of the previous income year, a deficit as a negative amount, before the credit for that year's franking deficit tax",
        rd_deferred_debit_brought_forward: "AUD, 0.00 when none: the parts of refunds of income tax for earlier income years attributable to a refundable R&D tax offset (s 67-30), less the reductions of earlier credits under s 205-15(4)",
        last_benchmark: "null when no frankable distribution was made in a franking period before the income year, or an object with percentage (decimal string from 0 to 100, the benchmark franking percentage of the last such period) and periods_since (whole number from 1: the franking periods from the one after it to the income year's first, counted, for s 204-70)",
        events: "list of at most 10000 objects, each with date (YYYY-MM-DD in the income year; for income_tax_refund up to 3 months after it, s 205-50(2)), type and amount (AUD above nil, the credit or debit the provision gives, or for payg_instalment and income_tax_paid the payment): credits payg_instalment (s 205-15(1) item 1), income_tax_paid (item 2), franked_distribution_received (item 3: the franking credit), franked_distribution_flowed_indirectly (item 4: the share of the franking credit, dated the end of the last interposed entity's income year), tax_offset_refund_excess_paid (item 4A), prior_year_refund_fdt (item 5: additional deficit tax from a prior-year refund, on the date the liability arises), exploration_credit (item 7), dmt_paid (item 9); debits income_tax_refund (s 205-30(1) item 2, with rd_offset_part, AUD from 0.00 to the amount: the part attributable to a refundable R&D tax offset), linked_distribution (item 5), tax_exempt_bonus_shares (item 6), streaming_determination (item 7), share_capital_tainting (item 7A), untainting_choice (item 7B), on_market_buy_back (item 9), off_market_buy_back (item 9A), selective_capital_reduction (item 9B), dmt_refund (item 14)",
        distributions: "list of at most 10000 objects in date order, one for each frankable distribution the entity made in the income year, each with date (YYYY-MM-DD), amount (AUD above nil, the frankable distribution) and franking_credit (AUD, the franking credit its distribution statement allocates), and optional permitted_percentage (decimal string from 0 to 100: a franking percentage the Commissioner permitted for it under s 203-55; not for the first distribution in its franking period) and statement_after_distribution (boolean, a private company's only: the statement was given after the distribution, s 202-75(3))",
    }],
    optional: &[fields! {
        income_tax: "object, to apply the offset, and required for a private company whose offset reduction would otherwise apply: before_fdt_offset (AUD, the income tax for the year after every tax offset s 63-10 applies before this one, for s 205-70(5)(b) and (d)), offset_brought_forward (AUD, the offset left after s 63-10 the last year the entity was entitled to one, s 205-70(1)(c)) and, for a private company, earlier_year_liability (boolean, true when it had an income tax liability for an earlier income year, s 205-70(5)(c))",
        commissioner_determination: "boolean, true when the Commissioner has determined in writing under s 205-70(6) that the excess was due to events outside the entity's control, so the offset is not reduced",
    }],
    // Shaped on the ATO's EKW Ltd example (section B, example 4):
    // FDT $80,000 and an offset of $62,000.
    examples: fields! {
        private_company: Flag(false),
        benchmark_rule_exempt: Flag(false),
        corporate_tax_rate: Text("0.30"),
        opening_balance: Text("10000.00"),
        rd_deferred_debit_brought_forward: Text("0.00"),
        last_benchmark: Json("null"),
        events: Json(r#"[{"date": "2025-10-28", "type": "payg_instalment", "amount": "125000.00"}, {"date": "2026-02-28", "type": "payg_instalment", "amount": "125000.00"}, {"date": "2026-04-28", "type": "payg_instalment", "amount": "250000.00"}, {"date": "2025-11-15", "type": "income_tax_refund", "amount": "60000.00", "rd_offset_part": "0.00"}, {"date": "2026-03-31", "type": "streaming_determination", "amount": "20000.00"}]"#),
        distributions: Json(r#"[{"date": "2025-09-30", "amount": "1190000.00", "franking_credit": "510000.00"}]"#),
    },
};
pub(crate) static ESIC: Worksheet = Worksheet {
    kind: "esic",
    // Subdivision 360-A applies to shares issued from 1 July 2016; its
    // text was read to 2026-27 on 24 November 2026.
    periods: Fixed(&[
        "2016-17", "2017-18", "2018-19", "2019-20", "2020-21", "2021-22", "2022-23", "2023-24",
        "2024-25", "2025-26", "2026-27",
    ]),
    review: (
        "2026-11-24",
        "ITAA 1997 ss 360-10 to 360-50 with their history notes (ATO legal database): Act No. 54 of 2016 Sch 1 item 1, Act No. 8 of 2020 Sch 2 items 5 to 8, 12 and 13, Act No. 92 of 2020 Sch 5 item 37; Income Tax Assessment (1997 Act) Regulations 2021 compilation C16 (27 June 2026) and Income Tax Assessment Regulations 1997 (1 April 2020): nothing prescribed for Division 360; the ATO's early stage investor pages (16 August and 9 September 2024)",
    ),
    evidence: evidence(
        "ATO Calculating the early stage investor tax offset; Qualifying as an early stage innovation company; Limits for investors who don't meet the sophisticated investor test",
        "Thomas's $20,000; Savannah's $200,000 of $800,000; Georgia Co's affiliate cap; Jason's $150,000 of $190,000 with $50,000 carried forward; Tim's $10,000 and his $60,000",
        "2024-09-09",
        "2026-11-24",
    ),
    required: &[fields! {
        investor: "individual, company, widely_held_company (a widely held company or a 100% subsidiary of one), esvclp, trust or partnership; trust and partnership, and esvclp before 2018-19, are refused (ITAA 1997 s 360-15(1)(a))",
        affiliate_of_company: "boolean: the investor and the company are affiliates of each other when the shares are issued (s 360-15(1)(d)); true means not entitled",
        ess_interests: "boolean: the issue is an acquisition of ESS interests under an employee share scheme (s 360-15(1)(e)); true means not entitled",
        more_than_30_percent: "boolean: immediately after the issue the investor holds equity interests in the company or a connected entity carrying more than 30% of income, capital or voting rights (s 360-15(1)(f)); before 2018-19, more than 30% of the equity interests; true means not entitled",
        amount_paid: "AUD: the money paid to the company for issuing the shares to the investor in the year (s 360-25(1)(a); before 2018-19, 'the total amount paid'); money the company is entitled to but has not received goes in amount_receivable",
        non_cash_benefit: "AUD: the market value, when the shares were issued, of any non-cash benefit the company received or is entitled to receive for the issue (s 360-25(1)(b)); above nil is refused before 2018-19",
        disclosure_exemption: "boolean: s 708(8), (10) or (11) of the Corporations Act 2001 removed the need for a disclosure document for at least one offer of the company's shares issued to the investor in the year; false applies the $50,000 limit (s 360-20)",
        incorporated_year: "the income year the company was incorporated in Australia, such as 2024-25, or none (s 360-40(1)(a)(i), (ii))",
        abr_registered_year: "the income year the company was registered in the Australian Business Register, such as 2024-25, or none (s 360-40(1)(a)(iii))",
        expenses_three_prior_years: "AUD: total expenses of the company and its 100% subsidiaries across the 3 income years before the current year, used only for s 360-40(1)(a)(ii); 0.00 if not needed",
        total_expenses_previous_year: "AUD: total expenses of the company and its 100% subsidiaries in the previous income year (s 360-40(1)(b))",
        assessable_income_previous_year: "AUD: total assessable income of the company and its 100% subsidiaries in the previous income year, including any grant and clawback amount below (s 360-40(1)(c))",
        accelerating_commercialisation_grant: "AUD: the part of assessable_income_previous_year that is an Accelerating Commercialisation Grant, disregarded (s 360-40(2)(a)); 0.00 if none",
        rd_clawback_income: "AUD: the part of assessable_income_previous_year included in the company's own assessable income under s 355-450(1), not a 100% subsidiary's, disregarded from 2022-23 (s 360-40(2)(b)); above nil is refused for 2021-22; 0.00 if none",
        listed: "boolean: at the test time an equity interest of the company is listed for quotation on a stock exchange in Australia or a foreign country (s 360-40(1)(d))",
        foreign_company: "boolean: at the test time the company is a foreign company within the meaning of the Corporations Act 2001 (s 360-40(1)(f), from 2018-19; not a test before)",
        innovation_items: "list of the s 360-45(1) table items, whole numbers from 1 to 8, that apply to the company at the test time, as stated facts; items 1 and 3 together are refused, and item 7 scores nothing beside item 6",
        principles_test: "boolean: the company meets s 360-40(1)(e)(i) to (v), the principles-based innovation test, at the test time, as established (for example by an ATO private ruling); stated, not evaluated",
        other_offsets: "AUD: the early stage investor tax offsets for the income year to which the investor and its affiliates are entitled, other than this one (s 360-25(2)(a)); 0.00 if none",
        carried_forward_offsets: "AUD: the early stage investor tax offsets the investor and its affiliates carry forward to the income year (s 360-25(2)(b)); 0.00 if none",
    }],
    optional: &[fields! {
        amount_receivable: "AUD, optional, nil if absent: money the company is entitled to receive for issuing the shares to the investor in the year but has not been paid, such as an unpaid call on partly paid shares; counted from 2018-19 (s 360-25(1)(a)) and not before (the total amount paid); where counting it as paid decides the $50,000 limit, refused",
        other_companies_exempt: "boolean, with other_companies_paid: s 708(8), (10) or (11) of the Corporations Act 2001 removed the need for a disclosure document for an offer of another ESIC's shares to the investor in the year, which the ATO reads as lifting the $50,000 limit (s 360-20(1)(a) looks at this company's offers only); where the readings differ, refused",
        other_companies_paid: "AUD, required when disclosure_exemption is false and refused otherwise: the total paid in the income year for shares other companies issued to the investor, for the ATO's reading that the $50,000 limit counts investments in all ESICs (s 360-20(1)(b) counts this company's); where the readings differ the case is refused",
    }],
    // Calculating the early stage investor tax offset, Jason: $950,000 in
    // 2017-18 with $50,000 carried forward; the company facts are
    // fabricated.
    examples: fields! {
        year: Text("2017-18"),
        investor: Text("individual"),
        affiliate_of_company: Flag(false),
        ess_interests: Flag(false),
        more_than_30_percent: Flag(false),
        amount_paid: Text("950000.00"),
        non_cash_benefit: Text("0.00"),
        disclosure_exemption: Flag(true),
        incorporated_year: Text("2016-17"),
        abr_registered_year: Text("2016-17"),
        expenses_three_prior_years: Text("0.00"),
        total_expenses_previous_year: Text("400000.00"),
        assessable_income_previous_year: Text("50000.00"),
        accelerating_commercialisation_grant: Text("0.00"),
        rd_clawback_income: Text("0.00"),
        listed: Flag(false),
        foreign_company: Flag(false),
        innovation_items: Json("[1, 8]"),
        principles_test: Flag(false),
        other_offsets: Text("0.00"),
        carried_forward_offsets: Text("50000.00"),
    },
};
pub(crate) static RD_TAX_OFFSET: Worksheet = Worksheet {
    kind: "rd_tax_offset",
    // Act No. 92 of 2020's rates, cap and clawback rules, for income years
    // starting on or after 1 July 2021, are unchanged to 2026-27.
    periods: Fixed(&[
        "2021-22", "2022-23", "2023-24", "2024-25", "2025-26", "2026-27",
    ]),
    review: (
        "2026-11-22",
        "ITAA 1997 ss 355-100, 355-105, 355-115, 355-435, 355-440, 355-445, 355-450, 63-10(1) item 35, 67-30 and s 995-1 'corporate tax rate', and Income Tax Rates Act 1986 s 23(2) (ATO legal database); Act No. 92 of 2020 Sch 4 items 1 and 14 and Sch 5 items 29 and 56; ATO Rates of R&D tax incentive offset and Calculate the clawback adjustment (last updated 13 May 2026), its examples for Companies V, F, Y, Q, L and J; R&D tax incentive schedule 2022 instructions, Part E",
    ),
    evidence: evidence(
        "ATO Calculate the clawback adjustment",
        "Company F: $1,000,000 at 43.5% ($435,000), $500,000 reimbursed, adjusted offset $217,500, deduction amount $125,000, $370,000 included in assessable income",
        "2026-05-13",
        "2026-11-22",
    ),
    required: &[fields! {
        notional_deductions: "AUD: the total of the amounts the R&D entity can deduct for the year under ITAA 1997 ss 355-205, 355-305, 355-480, 355-520 and 355-580 (s 355-100(1)), as established",
        rsp_crc_expenditure: "AUD: the part of notional_deductions s 355-100(2) keeps when the total is under $20,000: s 355-205 expenditure incurred to a research service provider that is not an associate, for services within a research field it is registered for and applicable to the R&D activities, and s 355-580 CRC contributions; at most notional_deductions",
        aggregated_turnover: "AUD: the entity's aggregated turnover for the year (s 328-115)",
        exempt_entity_controlled: "boolean: exempt entities would control the entity at any time in the year as s 355-100(1) item 2 describes (s 328-125 at 50%, without s 328-125(6))",
        base_rate_entity: "boolean: Income Tax Rates Act 1986 s 23(2)(a) applies to the company for the year (a base rate entity to which ss 23(3) to (5) and 23A do not apply), so its corporate tax rate is 25%; otherwise 30% (ITAA 1997 s 995-1 'corporate tax rate')",
        total_expenses: "AUD: the entity's total expenses for the year under s 355-115, used for the premium tiers where item 1 does not apply",
        recoupment_clawback: "AUD: the s 355-440 amount attributable to this offset year, after repayments (s 355-440(3)) and the grant cap (s 355-440(4)); 0.00 if none",
        feedstock_revenue: "AUD: the feedstock revenue (s 355-445(4)) of feedstock outputs supplied or applied to own use in the present year; 0.00 if none",
        feedstock_expenditure: "AUD: the amounts deducted for this offset year that are reasonably attributable to producing those feedstock outputs (s 355-445(2)(b)); at most notional_deductions; 0.00 if none",
        present_year_base_rate_entity: "boolean: as base_rate_entity, for the present year, the year the clawback amount arises, whose corporate tax rate divides the s 355-450 amount",
    }],
    optional: &[],
    // Calculate the clawback adjustment, Company F; its turnover, given
    // only as under $20 million, is fabricated.
    examples: fields! {
        year: Text("2022-23"),
        notional_deductions: Text("1000000.00"),
        rsp_crc_expenditure: Text("0.00"),
        aggregated_turnover: Text("10000000.00"),
        exempt_entity_controlled: Flag(false),
        base_rate_entity: Flag(true),
        total_expenses: Text("0.00"),
        recoupment_clawback: Text("500000.00"),
        feedstock_revenue: Text("0.00"),
        feedstock_expenditure: Text("0.00"),
        present_year_base_rate_entity: Flag(true),
    },
};
pub(crate) static TRADING_STOCK: Worksheet = Worksheet {
    kind: "trading_stock",
    // Sections 70-35 to 70-50 and 328-285 to 328-295 of ITAA 1997 and
    // ss 82KZL to 82KZMF of ITAA 1936 read the same from these years'
    // compilations to the current ones, but for the $50 million entity
    // (trading stock from 2021-22; prepayments from 1 July 2020).
    periods: Fixed(YEARS_2020_TO_2027),
    review: (
        "2026-11-22",
        "ITAA 1997 ss 70-35, 70-40, 70-45, 70-50, 328-285 and 328-295, compilation 268 (1 October 2026), against compilations 210 (1 July 2020; s 328-285 without subsection (2)) and 223 (1 July 2021); Act No. 92 of 2020 Sch 3 item 40(8); the ATO's 'Simplified trading stock rules' (last updated 27 May 2026) and 'Valuing trading stock' (7 May 2025) pages",
    ),
    evidence: evidence(
        "ATO Simplified trading stock rules page and the s 328-295 example",
        "Colin's $6,800 and $7,820, Joel's $5,600 against $8,000 and $12,000, and Angela's $30,000 and $34,000",
        "2026-05-27",
        "2026-11-22",
    ),
    required: &[fields! {
        entity: "small_business_entity, medium_business_entity (not a small business entity, but one at $50 million: ITAA 1997 s 328-285(2)) or other: the entity's status for the income year, which the operator establishes (s 328-110)",
        opening_value: "AUD: the value of all trading stock on hand at the start of the year, the amount taken into account at the end of the last year; nil for none (ss 70-40 and 328-295(1))",
        items: "list of up to 500 objects, one per item or line of like items on hand at the end of the year, each {cost, market_selling_value, replacement_value} in AUD or null for a value not given, net of any input tax credit (s 70-45(1A)), and method: cost, market_selling_value, replacement_value, lowest (the least of all 3) or obsolescence, with obsolescence_value (AUD) for obsolescence only (s 70-50); [] for none",
        estimated_closing_value: "AUD, or null to use the items' total: your reasonable estimate of the value of all trading stock on hand at the end of the year (s 328-285(1)(b))",
        simplified_choice: "boolean: you choose not to account for changes in the value of trading stock (s 328-285); refused when the choice is not open",
    }],
    optional: &[],
    // Joel's knitwear store (ATO 'Simplified trading stock rules'): a
    // $12,000 stocktake against $5,600, without the choice; the items are
    // fabricated.
    examples: fields! {
        year: Text("2025-26"),
        entity: Text("small_business_entity"),
        opening_value: Text("5600.00"),
        items: Json(r#"[{"cost": "7000.00", "market_selling_value": "9000.00", "replacement_value": "7200.00", "method": "cost"}, {"cost": "5500.00", "market_selling_value": "5000.00", "replacement_value": "5600.00", "method": "lowest"}]"#),
        estimated_closing_value: Text("12000.00"),
        simplified_choice: Flag(false),
    },
};
pub(crate) static PREPAYMENTS: Worksheet = Worksheet {
    kind: "prepayments",
    periods: Fixed(YEARS_2020_TO_2027),
    review: (
        "2026-11-22",
        "ITAA 1936 ss 82KZL, 82KZM, 82KZMA, 82KZMD, 82KZME and 82KZMF, compilation 193 (1 October 2026), against compilations 169 (1 July 2020) and 175 (4 April 2021); Act No. 92 of 2020 Sch 3 item 40(5); Acts Interpretation Act 1901 s 2G, compilation 39 (28 March 2026); the ATO's Deductions for prepaid expenses 2021 (27 May 2021) and 2026 (30 May 2026)",
    ),
    evidence: evidence(
        "ATO Deductions for prepaid expenses 2021 and 2026",
        "Martin (2021), Tom Pty Ltd, Noel Pty Ltd, the Jacobs Trust, Marion, Jasmin, John and Maree (2026)",
        "2026-05-30",
        "2026-11-22",
    ),
    required: &[fields! {
        taxpayer: "small_business_entity, medium_business_entity (covered by ITAA 1936 s 82KZM(1A): a small business entity at $50 million) or other: the taxpayer's status for the expenditure year, which the operator establishes",
        individual: "boolean: the taxpayer is an individual",
        business_expenditure: "boolean: the expenditure is incurred in carrying on a business",
        chose_82kzmd: "boolean: a small or medium business chose to apply s 82KZMD to the expenditure (s 82KZMA(2)(b)); true is refused for other and for expenditure s 82KZMD cannot apply to",
        expenditure: "AUD: the amount ITAA 1997 s 8-1 would allow as a deduction in the year incurred, net of any input tax credit",
        incurred: "YYYY-MM-DD: the day the expenditure is incurred, in the income year",
        service_start: "YYYY-MM-DD: the first day on which the thing to be done under the agreement for the expenditure is required or permitted to start being done (s 82KZL(1) and (2))",
        service_end: "YYYY-MM-DD: the last day on which it is required or permitted to be done",
        agreement_date: "YYYY-MM-DD: the day the agreement was entered into; on or before 11 November 1999 is refused",
        exclusion: "none, law_or_court_order or contract_of_service: the excluded expenditure limb of s 82KZL(1) (b) or (c) the expenditure falls in; an amount under $1,000 is excluded without it",
        tax_shelter: "boolean: the operator has established that s 82KZME applies to the expenditure (subsections (2) and (3) met, none of (5), (8) or (9)); true is refused for excluded expenditure or a thing done by the end of the year",
    }],
    optional: &[],
    // Tom Pty Ltd (ATO Deductions for prepaid expenses 2026).
    examples: fields! {
        year: Text("2025-26"),
        taxpayer: Text("small_business_entity"),
        individual: Flag(false),
        business_expenditure: Flag(true),
        chose_82kzmd: Flag(false),
        expenditure: Text("15000.00"),
        incurred: Text("2026-05-31"),
        service_start: Text("2026-06-01"),
        service_end: Text("2027-06-30"),
        agreement_date: Text("2026-05-31"),
        exclusion: Text("none"),
        tax_shelter: Flag(false),
    },
};
pub(crate) static SMALL_BUSINESS_INCOME_OFFSET: Worksheet = Worksheet {
    kind: "small_business_income_offset",
    // The years whose definitions were read: the 1 July 2024 compilations
    // define them as the current ones do, and the ATO's 2025 and 2026
    // return instructions and its current pages apply them.
    // Subdivision 328-F reads the same in compilations 210 (1 July 2020),
    // 223 (1 July 2021) and 268 (1 October 2026) but for the rate.
    periods: Fixed(YEARS_2020_TO_2027),
    review: (
        "2026-11-22",
        "ITAA 1997 ss 328-110, 328-355 to 328-375, 4-10(3) and 63-10, compilation 268 (1 October 2026), against compilations 210 (1 July 2020; s 328-360(1) at 13%) and 223 (1 July 2021; 16%); the ATO's 'Small business income tax offset' page (last updated 7 May 2025)",
    ),
    evidence: evidence(
        "ATO Small business income tax offset page and the site's sole trader vectors",
        "the rate table (13% for 2020-21, 16% from 2021-22, $1,000 cap, $5 million turnover) and the offset as the proportion of the basic income tax liability",
        "2025-05-07",
        "2026-11-22",
    ),
    required: &[fields! {
        taxable_income: "AUD, whole dollars: your taxable income for the income year",
        basic_income_tax_liability: "AUD: your basic income tax liability for the year, the tax on your taxable income at your rates before tax offsets and without the Medicare levy (ITAA 1997 s 4-10(3) step 2)",
        offsets_applied_first: "AUD: the tax offsets you apply against that liability before this one (s 63-10), such as the low income tax offset; nil for none",
        net_small_business_income: "AUD: your net small business income for the year as a sole trader (s 328-365: business income less s 328-370 deductions, without net capital gains or personal services income not from a personal services business; nil for none or a loss); it counts only if you are a small business entity at $5 million",
        shares: "list of up to 50 objects, each {amount, deductions} in AUD: a share of a small business entity's net small business income, or an amount s 328-355(c) covers, included in your assessable income (s 328-355(b), (c)), and your deductions attributable to it that s 328-370 covers; [] for none",
        prescribed_person: "boolean: you are a prescribed person under s 102AC of the ITAA 1936 for the year (broadly, under 18 at its end); true is refused (s 328-375)",
    }],
    optional: &[fields! {
        business: "carried_on or winding_up, with net_small_business_income above nil only, and then required: your business in the income year (s 328-110(1)(a) and (5))",
        small_business_when_stopped: "boolean, for business winding_up only, and then required: you were a small business entity, at $5 million, for the income year in which you stopped carrying on the business (s 328-110(5)(b))",
        previous_year_turnover: "AUD, or null for no business carried on, with net_small_business_income above nil only, and then required: your aggregated turnover for the previous income year (s 328-110(1)(b)(i))",
        year_before_turnover: "AUD, or null for no business carried on, with net_small_business_income above nil only, and then required: your aggregated turnover for the income year before that (s 328-110(3))",
        likely_turnover: "AUD, with net_small_business_income above nil only, and then required: your likely aggregated turnover for the year, worked out as at its first day, or as at the day you started the business if that was during the year (s 328-110(1)(b)(ii) and (2))",
        year_turnover: "AUD, with net_small_business_income above nil only, and then required: your aggregated turnover for the year, worked out at its end (s 328-110(4))",
    }],
    // The site's sole trader vector for 2026-27 ($20,000 of profit on top
    // of $60,000 of wages); the turnovers are fabricated.
    examples: fields! {
        year: Text("2026-27"),
        taxable_income: Text("79000"),
        basic_income_tax_liability: Text("14220.00"),
        offsets_applied_first: Text("0.00"),
        net_small_business_income: Text("20000.00"),
        shares: Json("[]"),
        prescribed_person: Flag(false),
        business: Text("carried_on"),
        previous_year_turnover: Text("21000.00"),
        year_before_turnover: Text("18000.00"),
        likely_turnover: Text("22000.00"),
        year_turnover: Text("22000.00"),
    },
};
pub(crate) static NON_COMMERCIAL_LOSSES: Worksheet = Worksheet {
    kind: "non_commercial_losses",
    // Division 35 reads the same in compilations 210 (1 July 2020), 223
    // (1 July 2021) and 268 (1 October 2026), but for the defined term
    // real property, for income years starting on or after 1 October 2026.
    periods: Fixed(YEARS_2020_TO_2027),
    review: (
        "2026-11-22",
        "ITAA 1997 Division 35 (ss 35-10 to 35-55), compilation 268 (1 October 2026), against compilations 210 (1 July 2020) and 223 (1 July 2021), which read the same but for the defined term real property added by Act No. 86 of 2026 for income years starting on or after 1 October 2026; the ATO's non-commercial loss pages 'Four tests', 'The income requirement', 'Excepted business activities' and 'How to defer your losses' (each last updated 7 April 2025)",
    ),
    evidence: evidence(
        "ATO non-commercial loss pages",
        "Slaide's estimate, Nguyen's profits test, Joe's, Fred's and Alex's income requirement and Michael's deferred loss",
        "2025-04-07",
        "2026-11-22",
    ),
    required: &[fields! {
        activity: "other, primary_production or professional_arts: the business activity, or group of similar activities (s 35-10(3)), you carry on as an individual alone or in partnership (s 35-10(1), (4) and (5))",
        assessable_income: "AUD: your assessable income from the activity for the year, or your share as a partner without the parts s 35-25 ignores",
        deductions: "AUD: the deductions attributable to the activity for the year apart from s 35-10(2) and (2C), or your share as a partner (s 35-35)",
        brought_forward: "AUD: amounts from earlier years that s 35-10(2)(b) defers to this year, and pre-business amounts s 35-10(2C) brings into it; nil for none",
        part_year: "boolean: you started or stopped carrying on the activity during the year (s 35-30(b))",
        earlier_years: "list of the 4 income years before this one, latest first, each null for a year the activity was not carried on or {assessable_income, deductions} in AUD, the deductions apart from s 35-10(2) and (2C) (s 35-35)",
        real_property_value: "AUD: the total reduced cost bases, or market values where higher, of real property used on a continuing basis in the activity at the end of the year or when it stopped, without a private dwelling and its land or a tenant's fixtures, apportioned for other use (ss 35-40 and 35-50)",
        other_assets_value: "AUD: the total values of the assets s 35-45(2) counts used on a continuing basis in the activity, without real property and cars, motor cycles and similar vehicles, apportioned for other use (ss 35-45 and 35-50)",
        taxable_income: "AUD, may be negative: your taxable income for the year, or the loss as a negative amount, as worked out with business_losses deducted",
        business_losses: "AUD: the excesses of deductions over assessable income for each business activity that taxable_income deducts (s 35-10(2E), last sentence)",
        assessable_fhss_released_amount: "AUD: the assessable FHSS released amount included in taxable_income (s 35-10(2E)(a))",
        reportable_fringe_benefits: "AUD: your reportable fringe benefits total (s 35-10(2E)(b))",
        reportable_super_contributions: "AUD: your reportable superannuation contributions (s 35-10(2E)(c))",
        total_net_investment_loss: "AUD: your total net investment losses (s 35-10(2E)(d))",
        net_exempt_income: "AUD: your net exempt income for the year left after ss 36-10 and 36-15, which reduces an amount deferred (s 35-15); nil for none",
    }],
    optional: &[fields! {
        assessable_income_estimate: "AUD, with part_year true only, and then required: a reasonable estimate of the activity's assessable income had it been carried on for the whole year (s 35-30(b))",
        other_income: "AUD, for a primary_production or professional_arts activity only, and then required: your assessable income for the year from other sources not related to the activity, except net capital gain (s 35-10(4)(b))",
    }],
    // The ATO's Nguyen (profits test) with fabricated income, deductions,
    // assets and income requirement figures.
    examples: fields! {
        year: Text("2025-26"),
        activity: Text("primary_production"),
        assessable_income: Text("10000.00"),
        deductions: Text("17500.00"),
        brought_forward: Text("0.00"),
        part_year: Flag(false),
        earlier_years: Json(r#"[{"assessable_income": "40000.00", "deductions": "22500.00"}, {"assessable_income": "35000.00", "deductions": "20000.00"}, {"assessable_income": "20000.00", "deductions": "24000.00"}, {"assessable_income": "36000.00", "deductions": "20000.00"}]"#),
        real_property_value: Text("300000.00"),
        other_assets_value: Text("40000.00"),
        taxable_income: Text("52500.00"),
        business_losses: Text("7500.00"),
        assessable_fhss_released_amount: Text("0.00"),
        reportable_fringe_benefits: Text("0.00"),
        reportable_super_contributions: Text("0.00"),
        total_net_investment_loss: Text("0.00"),
        net_exempt_income: Text("0.00"),
        other_income: Text("60000.00"),
    },
};
pub(crate) static ESS_DISCOUNT: Worksheet = Worksheet {
    kind: "ess_discount",
    // Division 83A reads the same in compilations 234 (1 July 2022) and
    // 268 (1 October 2026); compilation 210 (1 July 2020) adds only the
    // cessation taxing point, applied before 1 July 2022.
    periods: Fixed(YEARS_2020_TO_2027),
    review: (
        "2026-11-22",
        "ITAA 1997 Division 83A (ss 83A-10 to 83A-45, 83A-105 to 83A-125, 83A-305 to 83A-315 and 83A-330), compilation 268 (1 October 2026), against compilations 234 (1 July 2022), the same, and 210 (1 July 2020), with the cessation of employment taxing point; Act No. 8 of 2022 Sch 10 items 3, 6 and 9; Income Tax Assessment (1997 Act) Regulations 2021 ss 83A-315.01 to 83A-315.09 and 1000-1.02, compilation 16 (27 June 2026), the tables checked against the ATO legal database's copy; the ATO's ESS pages on unlisted rights (27 June 2022), the $1,000 reduction and the start-up concession (21 December 2015), deferred taxing points (6 April 2022) and forfeiture (17 September 2020), and question 12 of the 2025 return instructions (27 May 2025)",
    ),
    evidence: evidence(
        "ATO employee share scheme pages",
        "Barry's unlisted rights at 120% and 48 months ($4,000), Lester's and Jane's $1,000 reduction ($500; $1,300), Sarah's start-up shares at a 15% discount, the 30-day rule and the forfeiture examples",
        "2022-06-27",
        "2026-11-22",
    ),
    required: &[fields! {
        interests: "list of 1 to 50 objects, each one parcel of identical ESS interests (a stapled security counts as a share, s 83A-335) with kind (share or right), acquired (date, from 2015-07-01), consideration (AUD, total paid to acquire), conditions (booleans for ss 83A-45(1), (2), (3), (4), (6), 83A-35(6), 83A-105(3) and (4) and, for a share, 83A-105(2), for a right, 83A-105(6)), start_up (null or the s 83A-33 company facts), market_value (AUD, total at acquisition) and, for a right, exercise_price, share_market_value, last_exercise_day and valuation (market_value or regulations); a deferred interest adds its dated facts and cost_base; a forfeited one takes kind, acquired and forfeiture only; see the README",
        income_test: "null, or an object of AUD amounts for s 83A-35(2)(b): taxable_income (without the reduction and any assessable FHSS released amount), reportable_fringe_benefits_total, reportable_super_contributions and total_net_investment_loss; required with an upfront discount eligible for the reduction",
        foreign_employment: "boolean: any discount relates to employment outside Australia, or you were a foreign or temporary resident from acquisition to the taxing point; true is refused",
    }],
    optional: &[],
    // Lester's figures (the ATO's $1,000 reduction example 1) in 2025-26;
    // the date and conditions are fabricated.
    examples: fields! {
        year: Text("2025-26"),
        interests: Json(r#"[{"kind": "share", "acquired": "2025-07-29", "consideration": "1500.00", "market_value": "3000.00", "conditions": {"employed": true, "ordinary_shares_only": true, "not_share_trading_company": true, "minimum_holding_period": true, "ten_percent_limit": true, "non_discriminatory": true, "real_risk_of_forfeiture": false, "broad_availability": true, "salary_sacrifice": false}, "start_up": null}]"#),
        income_test: Json(r#"{"taxable_income": "91000.00", "reportable_fringe_benefits_total": "0.00", "reportable_super_contributions": "0.00", "total_net_investment_loss": "0.00"}"#),
        foreign_employment: Flag(false),
    },
};
pub(crate) static PSI_TEST: Worksheet = Worksheet {
    kind: "psi_test",
    periods: Fixed(YEARS_2020_TO_2027),
    review: (
        "2026-11-22",
        "ITAA 1997 Part 2-42 (ss 84-5, 85-30, 85-35, 87-15 to 87-40, 87-60 and 87-65), compilation 268 (1 October 2026), against compilations 210 (1 July 2020) and 223 (1 July 2021), which read the same; TR 2022/3, examples 20, 29, 30 and 40 and paragraph 118; the site's PSI page and its 19 cases (checked 17 November 2026)",
    ),
    evidence: evidence(
        "TR 2022/3",
        "Example 20 (Joe's ducts, the results test), 29 (Tom's 23.07%), 30 (Ian's 18.57%) and 40 (Chris, an agent on 70% commission)",
        "2022-08-10",
        "2026-11-22",
    ),
    required: &[fields! {
        earner: "employee, religious_practitioner, sole_trader or entity: who receives the income: the individual as an employee or office holder (s 85-35(1)), as a religious practitioner paid under s 12-47 of Schedule 1 to the TAA 1953 (s 85-35(2)), or as a contractor, or a company, partnership or trust (a personal services entity)",
        mainly_personal_efforts: "boolean: the income is mainly a reward for the individual's personal efforts or skills (s 84-5(1))",
        determination_in_force: "boolean: a personal services business determination is in force for the individual's PSI (s 87-15(1)(a) or (b))",
        payers: "list of 1 to 50 objects, one for each payer with its associates, or for each contract when a payer's contracts differ: amount (AUD, the PSI from it in the year), associate (it is an associate of the individual or entity), offer (it engaged the individual or entity as a direct result of offers to the public, s 87-20), and result, tools and defects (the income is for producing a result, the individual or entity supplies the tools and is liable for defects, s 87-18), each a boolean; and source, an optional label of 1 to 100 characters: rows with the same source are one payer with its associates for the 80% rule (s 87-15(3)), so payers that are associates of each other share a source and rows with different sources are the operator's statement that their payers are not associates of each other; and client, an optional label of 1 to 100 characters for the unrelated clients test (s 87-20(1)(a)), on every row or none: the operator's statement that rows with the same client are one entity or associates of each other and rows with different clients are not associates of each other, each client within one source; without client labels rows sharing a source count once, and where that decides the outcome with 2 or more such rows won by offers the command refuses (psi_test.clients_needed)",
        agent: "boolean: the individual or entity is an agent of a principal, not its employee, paid for services to the principal's customers (s 87-40(2)); then commission and principal_payments are required",
        principal_work_by_others: "AUD: the market value of the principal work performed in the year by entities the individual or entity engaged, not counting associates that are not individuals and, for a personal services entity, individuals whose PSI is in its income; a partner's work counts for a partnership (s 87-25(1), (2) and (2A)); TR 2022/3 paragraph 118 measures it against the PSI",
        apprentice: "boolean: the individual or entity had one or more apprentices for at least half the year (s 87-25(3))",
        premises: "object of 5 booleans for the business premises test (s 87-30): at_all_times (maintained and used at all times in the year), mainly_for_psi, exclusive_use, separate_from_private and separate_from_clients",
    }],
    optional: &[fields! {
        commission: "AUD, with agent true only, and then required: the part of the principal's payments to you that is commissions or fees based on your performance (s 87-40(2)(c))",
        principal_payments: "AUD, with agent true only, and then required: the principal's payments to you for services to its customers (s 87-40(2)(b))",
    }],
    examples: fields! {
        year: Text("2025-26"),
        earner: Text("sole_trader"),
        mainly_personal_efforts: Flag(true),
        determination_in_force: Flag(false),
        payers: Json(r#"[{"amount": "18000.00", "associate": false, "offer": false, "result": true, "tools": true, "defects": true}]"#),
        agent: Flag(false),
        principal_work_by_others: Text("0.00"),
        apprentice: Flag(false),
        premises: Json(r#"{"at_all_times": false, "mainly_for_psi": false, "exclusive_use": false, "separate_from_private": false, "separate_from_clients": false}"#),
    },
};
pub(crate) static PAYG_INSTALMENT: Worksheet = Worksheet {
    kind: "payg_instalment",
    // Division 45 of Schedule 1 to the TAA 1953 reads the same for
    // ss 45-110 to 45-420 in compilations 219 (1 July 2025) and 227
    // (1 October 2026), apart from the Commissioner's notional tax.
    periods: Fixed(YEARS_2025_TO_2027),
    review: (
        "2026-11-23",
        "TAA 1953 Sch 1 ss 45-110, 45-112, 45-205, 45-215, 45-410 and 45-420, compilation 227 (C2026C00468, 1 October 2026; ss 45-110, 45-205 and 45-215 read again on 23 November 2026), against compilation 219 (C2025C00404, 1 July 2025), which reads the same for them; the ATO's 'How to vary your PAYG instalments' (last updated 23 June 2026) and 'PAYG instalments: how to complete your activity statement' (last updated 9 January 2023) pages; the site's PAYG instalments page and its 11 cases (checked 15 November 2026)",
    ),
    evidence: evidence(
        "ATO PAYG instalment pages",
        "Sophia's T1 x T2 ($341.70, entered as 341), Cari's varied amount (example 1), Harmander's varied rate (example 2, 12.27%) and Bill's credit at 5B",
        "2026-06-23",
        "2026-11-22",
    ),
    required: &[fields! {
        method: "amount, varied_amount, rate or varied_rate: option 1 (the T7 amount, s 45-112), option 1 varied from estimated tax (s 45-410), option 2 (T1 x T2, s 45-110) or option 2 at a varied rate (s 45-205); each takes only its own facts",
    }],
    optional: &[fields! {
        notified_amount: "AUD, method amount only, and then required: the instalment amount the ATO notifies at T7 (s 45-112(1)(a) or (c))",
        instalment_number: "integer 1 to 4, method varied_amount only, and then required: which of the year's instalments this is, counting from the first for which you are liable (s 45-410(2) to (5))",
        estimated_tax: "AUD, methods varied_amount and varied_rate only, and then required: your estimate of the tax on instalment income for the year (T8; the benchmark tax of s 45-415)",
        earlier_instalments: "AUD, methods varied_amount and varied_rate only, and then required: the year's earlier instalments as at 5A, even if unpaid; nil for the first instalment",
        credits_claimed: "AUD, method varied_rate only, and then required: the credits claimed at 5B for earlier quarters of the year under ss 45-215 and 45-420 (s 45-215(1), step 2)",
        instalment_income: "AUD, methods rate and varied_rate only, and then required: the quarter's instalment income at T1, generally gross business and investment income without GST",
        instalment_rate: "per cent, 0 to 100 at most 2 decimal places, method rate only, and then required: the rate at T2, the Commissioner's or your most recent varied rate (s 45-110(2))",
        estimated_instalment_income: "AUD, method varied_rate only, and then required: your estimate of instalment income for the year",
        earlier_instalment_income: "AUD, method varied_rate only, and then required: the instalment income of the year's earlier quarters (s 45-215(1), step 3)",
        credits_entitled: "AUD, method varied_amount only, and then required: each s 45-420 credit you were entitled to claim for the year's earlier quarters, claimed at 5B or not (s 45-410(4) and (5), step 2); nil before the third instalment",
        previous_rate: "per cent, 0 to 100 at most 2 decimal places, method varied_rate only, and then required: the instalment rate you used for the year's previous instalment quarter (s 45-215(1)(b)); usually the T2 rate, but not where the Commissioner gave a new rate after that quarter; in the year's first quarter give T2, as no credit arises without earlier instalments",
    }],
    // The ATO's Harmander (example 2 on 'How to vary your PAYG
    // instalments'), with fabricated quarterly and earlier figures.
    examples: fields! {
        year: Text("2026-27"),
        method: Text("varied_rate"),
        instalment_income: Text("20620.00"),
        previous_rate: Text("16.84"),
        estimated_tax: Text("10125.00"),
        estimated_instalment_income: Text("82480.00"),
        earlier_instalments: Text("6944.00"),
        credits_claimed: Text("0.00"),
        earlier_instalment_income: Text("41240.00"),
    },
};
pub(crate) static PCG_2021_4: Worksheet = Worksheet {
    kind: "pcg_2021_4",
    // The years the site's allocation form offers: 2020-21 for the
    // guideline's examples (paragraph 122) and 2022-23 onwards, as it
    // applies from 1 July 2022 (paragraph 17).
    periods: Fixed(&[
        "2020-21", "2022-23", "2023-24", "2024-25", "2025-26", "2026-27",
    ]),
    review: (
        "2026-11-24",
        "PCG 2021/4 (updated guideline of 19 June 2024) paragraphs 10 to 12, 17, 28, 71 to 73, 76 to 101 and 122, footnotes 6 and 7 and case studies 1 to 12, on the ATO legal database; the ATO's 'Tax rates – Australian resident' (last updated 13 August 2026) and company tax rates for 2020-21 and 2022-23 to 2025-26; Income Tax Rates Act 1986 s 23(2) (Compilation No. 66, 1 July 2026)",
    ),
    evidence: evidence(
        "PCG 2021/4",
        "Case studies 1 to 12 with their scores and zones; examples 4, 5 and 6 (paragraphs 87 to 99)",
        "2024-06-19",
        "2026-11-24",
    ),
    required: &[fields! {
        gateway_1: "boolean: the arrangement is commercially driven (Gateway 1, paragraphs 39 to 46); false is refused",
        gateway_2: "boolean: the arrangement has no high-risk features (Gateway 2, paragraphs 47 to 63); false is refused",
        factor_3: "boolean: score risk assessment factor 3 against a commercial benchmark too (paragraphs 77 to 80)",
    }],
    optional: &[fields! {
        recipients: "list of 1 to 6 objects, the IPP first and then each associated entity, for the allocation, in place of entitlement, returned and tax: kind (individual, an Australian resident aged 18 or over all year, the IPP's kind; base_rate_company; or company), firm_income (AUD, what it is entitled to from the whole of firm group, a franked dividend with its franking credit), firm_deductions (AUD, firm-related deductions) and other_income (AUD, other income less other deductions, negative for a loss)",
        entitlement: "AUD, for the scorer, with returned and tax: the income the IPP and associated entities are collectively entitled to from the whole of firm group (paragraphs 82 and 83)",
        returned: "AUD, for the scorer: the profit entitlement included in the IPP's assessable income (paragraph 82)",
        tax: "AUD, for the scorer: the total tax paragraph 85 counts for the IPP and associated entities on that firm income",
        remuneration: "AUD, for the scorer with factor_3 true only, and then required unless returned equals entitlement (paragraph 81): the remuneration returned in the IPP's hands (paragraphs 100 and 101)",
        benchmark: "AUD, with factor_3 true only, and then required unless the IPP returns all of the entitlement (paragraph 81): the commercial benchmark for the IPP's services (paragraph 101)",
    }],
    // Case study 1: Nicolas returns $330,000 of $600,000 and his
    // company pays $70,200 at 26%: 31.56%, scores 4 and 3, green.
    examples: fields! {
        year: Text("2020-21"),
        gateway_1: Flag(true),
        gateway_2: Flag(true),
        factor_3: Flag(false),
        recipients: Json(r#"[{"kind": "individual", "firm_income": "330000", "firm_deductions": "0", "other_income": "0"}, {"kind": "base_rate_company", "firm_income": "270000", "firm_deductions": "0", "other_income": "0"}]"#),
    },
};
