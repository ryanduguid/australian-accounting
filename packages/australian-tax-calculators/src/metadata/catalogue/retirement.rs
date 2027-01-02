// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use super::super::Example::{Flag, Json, Text, Whole};
use super::Periods::Fixed;
use super::{NO_EVIDENCE, Worksheet, YEARS_2017_TO_2027, YEARS_2020_TO_2027, YEARS_2024_TO_2027};

pub(crate) static SUPER_WITHHOLDING: Worksheet = Worksheet {
    kind: "super_withholding",
    // Schedule 12 as read covers payments from 13 October 2020; the
    // untaxed plan cap for 2027-28 is not yet published.
    periods: Fixed(YEARS_2020_TO_2027),
    review: (
        "2026-11-23",
        "Schedules 12 and 13 of the Taxation Administration (Withholding Schedules) Instruments 2024 (F2024L00664), 2025 (F2025L00647), (No. 2) 2025 (F2025L01016) and 2026 (F2026L00716), and the ATO's Schedule 12 from 13 October 2020 to 30 June 2024 (read 22 November 2026), with the super-benefit-tax sources for the components, treatments and caps; for income streams, Schedule 13 of those instruments and ITAA 1997 ss 301-10, 301-25 to 301-40, 301-100, 301-110, 302-65 to 302-90, 307-125, 307-145 and 307-150 from the ATO's legal database, read 23 November 2026",
    ),
    evidence: NO_EVIDENCE,
    required: &[fields! {
        benefit: "AUD, the superannuation lump sum, or for recipient rollover the amount rolled over",
        interest_value: "AUD, the value of the superannuation interest it is paid from (s 307-205), just before it is paid; at least the benefit. A commutation of an income stream is outside the command",
        interest_tax_free_component: "AUD, the interest's tax free component (s 307-210) at the same time",
        untaxed_element: "AUD, the element untaxed in the fund of the benefit's taxable component as the fund states it (ss 307-275 to 307-290)",
        recipient: "member, death_benefits_dependant (s 302-195), non_dependant, rollover (a member's roll-over) or deceased_estate_trustee",
        payment_date: "YYYY-MM-DD, the day the payee receives the payment, in the income year given and on or after 13 October 2020",
        tfn_provided: "boolean: the payee had given the payer their TFN before the payment; for an income stream, also true when the payee claimed an exemption from quoting a TFN or told the payer of a TFN application or enquiry within the last 28 days (Schedule 13)",
        foreign_resident: "boolean: the payee is a foreign resident for tax purposes and the payment is assessable in Australia",
    }],
    optional: &[fields! {
        date_of_birth: "YYYY-MM-DD, the member's, for recipient member only, and then required; for an income stream, the payee's, and required: sets the age on payment_date and the preservation age, as in super-benefit-tax",
        terminal_medical_condition: "boolean, for a lump sum to recipient member only, and then required: a terminal medical condition (s 303-10) exists when the payment is received",
        disability_superannuation_benefit: "boolean, for recipient member only, and then required: for a lump sum true is refused (s 307-145); for an income stream true is a disability super income stream (Schedule 13 Part A step 3, s 301-40(2))",
        service_before_july_1983: "boolean, for a lump sum, required with an untaxed_element above nil except for recipient deceased_estate_trustee, and refused otherwise: true is refused (s 307-150)",
        low_rate_cap_used: "AUD, with a TFN for a member at or above preservation age and under 60 (possible only to 2023-24), and then required: the amounts counted towards the low rate cap in earlier income years, as in super-benefit-tax",
        untaxed_plan_cap_used: "AUD, for a member benefit taxed by age with a TFN, or a roll-over, with an untaxed_element above nil, and then required: the total by which earlier lump sums from the same plan reduced the untaxed plan cap (each one's untaxed_plan_cap_counted in super-benefit-tax)",
        other_lump_sums_this_year: "boolean, with a TFN for a member at or above preservation age and under 60, and then required: true is refused while any of the low rate cap is left, as in super-benefit-tax",
        income_stream_period: "weekly, fortnightly, monthly or quarterly: makes the payment one income stream payment for that period under Schedule 13 Part A (2024-25 to 2026-27) instead of a lump sum under Schedule 12",
        tax_free_threshold_claimed: "boolean, for an income stream with a TFN, and then required: Schedule 1 scale 2 if true, scale 1 if false",
        capped_defined_benefit: "boolean, for an income stream, and then required: true is refused for a payee 60 or over (Schedule 13 Parts B to E)",
        deceased_aged_60_or_over: "boolean, for an income stream to recipient death_benefits_dependant, and then required: the deceased died aged 60 or over (ss 302-65, 302-85); true is refused for a recipient under 60",
    }],
    // Schedule 12 (2026): Chloe, 62, receives $300,000 with a $30,000
    // tax free component, a $190,000 element taxed in the fund and an
    // $80,000 element untaxed in the fund; $13,600 is withheld.
    examples: fields! {
        year: Text("2026-27"),
        benefit: Text("300000.00"),
        interest_value: Text("300000.00"),
        interest_tax_free_component: Text("30000.00"),
        untaxed_element: Text("80000.00"),
        recipient: Text("member"),
        payment_date: Text("2026-09-01"),
        tfn_provided: Flag(true),
        foreign_resident: Flag(false),
        date_of_birth: Text("1964-03-01"),
        terminal_medical_condition: Flag(false),
        disability_superannuation_benefit: Flag(false),
        service_before_july_1983: Flag(false),
        untaxed_plan_cap_used: Text("0.00"),
    },
};
pub(crate) static SUPER_BENEFIT_TAX: Worksheet = Worksheet {
    kind: "super_benefit_tax",
    // The years the map asks for; the untaxed plan cap for 2027-28 is not
    // yet published (s 307-350, indexed each February).
    periods: Fixed(YEARS_2020_TO_2027),
    review: (
        "2026-11-22",
        "ITAA 1997 ss 301-10 to 301-40, 301-90 to 301-115, 301-225, 302-60, 302-140, 302-145, 302-195, 303-10, 307-120, 307-125, 307-145, 307-150, 307-205, 307-275 to 307-290, 307-345, 307-350 and 960-285, from the ATO's legal database; the ATO's 'Payments from super' (last updated 16 September 2026, Tables 9, 10, 12 and 13), 'Tax on super benefits' (2 August 2023) and 'Tax rates – Australian resident' (13 August 2026); Schedule 12 of the Taxation Administration (Withholding Schedules) Instrument 2026 (F2026L00716) and the ATO's Schedule 12 from 13 October 2020 to 30 June 2024",
    ),
    evidence: NO_EVIDENCE,
    required: &[fields! {
        benefit: "AUD, the superannuation lump sum paid to the recipient, not rolled over",
        interest_value: "AUD, the value of the superannuation interest it is paid from (s 307-205) just before it is paid (s 307-125(3)(b)); at least the benefit. A commutation of an income stream, valued when the stream commenced (s 307-125(3)(c)), is outside the command",
        interest_tax_free_component: "AUD, the interest's tax free component (s 307-210: its contributions segment and crystallised segment) at the same time",
        untaxed_element: "AUD, the element untaxed in the fund of the benefit's taxable component as the fund states it under ss 307-275 to 307-290; 0.00 for a taxed fund that claims no s 295-465 or 295-470 deduction for a death benefit",
        recipient: "member, death_benefits_dependant (s 302-195, including any recipient where the deceased died in the line of duty) or non_dependant",
        payment_date: "YYYY-MM-DD, the day the recipient receives the benefit, in the income year given",
    }],
    optional: &[fields! {
        date_of_birth: "YYYY-MM-DD, the member's, for recipient member only, and then required: sets the age on payment_date (an age is reached on the birthday; 29 February falls on 1 March in a common year) and the preservation age (SISR reg 6.01(2))",
        terminal_medical_condition: "boolean, for recipient member only, and then required: a terminal medical condition (s 303-10: two registered medical practitioners' certificates, one a specialist, within their 24 month certification periods) exists when the benefit is received or within 90 days after",
        disability_superannuation_benefit: "boolean, for recipient member only, and then required: true is refused, as s 307-145 increases a disability superannuation benefit's tax free component",
        service_before_july_1983: "boolean, required with an untaxed_element above nil and refused otherwise: true (the benefit is attributable to an interest that existed before 1 July 2007 and its service period began before 1 July 1983) is refused, as s 307-150 then moves part of the element untaxed in the fund to the tax free component",
        low_rate_cap_used: "AUD, for a member at or above preservation age and under 60 (possible only to 2023-24), and then required: the amounts counted towards the s 301-20(2) and 301-105(4) offsets for lump sums in earlier income years (each year's low_rate_cap_counted), which reduce the cap for later years (s 307-345(2)); at most the year's low rate cap",
        untaxed_plan_cap_used: "AUD, for a member benefit with an untaxed_element above nil (a wholly tax free one too, as s 307-350 still reduces the cap), and then required: the total by which earlier lump sums from the same plan reduced the untaxed plan cap (each one's untaxed_plan_cap_counted: its element untaxed in the fund up to the cap left then, as s 307-350(2)(b) reduces the cap to nil rather than counting an excess), in this and earlier years; at most the year's untaxed plan cap",
        other_lump_sums_this_year: "boolean, for a member at or above preservation age and under 60, and then required: true (the member receives another superannuation lump sum in the same income year in that band) is refused while any of the low rate cap is left, as ss 301-20(3) and 301-105(5) and (6) share the year's low rate cap across them, the element taxed in the fund first",
    }],
    // The ATO's 'Tax on super benefits' example: Tony, 58 and retired,
    // receives $350,000 on 25 July 2021, a $100,000 tax free component
    // and a $250,000 element taxed in the fund; $25,000 is above the
    // 2021-22 low rate cap of $225,000.
    examples: fields! {
        year: Text("2021-22"),
        benefit: Text("350000.00"),
        interest_value: Text("350000.00"),
        interest_tax_free_component: Text("100000.00"),
        untaxed_element: Text("0.00"),
        recipient: Text("member"),
        payment_date: Text("2021-07-25"),
        date_of_birth: Text("1963-03-01"),
        terminal_medical_condition: Flag(false),
        disability_superannuation_benefit: Flag(false),
        low_rate_cap_used: Text("0.00"),
        other_lump_sums_this_year: Flag(false),
    },
};
pub(crate) static DASP_TAX: Worksheet = Worksheet {
    kind: "dasp_tax",
    // s 5 sets fixed rates; the temporary budget repair levy of s 6 ended
    // with 2016-17. The years are the other superannuation worksheets'.
    periods: Fixed(&["2025-26", "2026-27", "2027-28"]),
    review: (
        "2026-11-19",
        "Superannuation (Departing Australia Superannuation Payments Tax) Act 2007 ss 4 to 6 (compilation 5, 2 December 2016, Federal Register of Legislation); ITAA 1997 ss 301-170 and 301-175, from the ATO's legal database; the ATO's 'Payments from super' rates (last updated 16 September 2026) and 'Departing Australia superannuation payment (DASP)' (last updated 21 April 2026)",
    ),
    evidence: [
        "superannuation-superannuation-benefits-termination-payments",
        "8-420",
        "2026-06-30",
        "2026-11-19",
    ],
    required: &[fields! {
        tax_free_component: "AUD, the payment's tax free component, as the paying fund states it",
        taxed_element: "AUD, the element taxed in the fund of the payment's taxable component",
        untaxed_element: "AUD, the element untaxed in the fund of the payment's taxable component, 0.00 for most funds",
        working_holiday_maker_contributions: "boolean, true when the payment includes amounts attributable to superannuation contributions made whilst the person was a working holiday maker: the holder of a subclass 417 (Working Holiday) or 462 (Work and Holiday) visa or an associated bridging visa (DASP Tax Act s 5(3); Income Tax Rates Act 1986 s 3A). The 65% rate then applies to the whole taxable component, whatever visa the person held when other contributions were made",
        unclaimed_money_rollover: "boolean, true when the payment is a roll-over superannuation benefit paid under s 20H(2), (2AA) or (2A) of the Superannuation (Unclaimed Money and Lost Members) Act 1999; true with an element untaxed in the fund is refused, as s 5(2) taxes any excess untaxed roll-over amount in it at nil",
    }],
    optional: &[],
    // The Library's example (Superannuation Benefits, 8-420): a $42,000
    // benefit of a $25,000 tax free component and a $17,000 element
    // taxed in the fund, applied for on 1 August 2026.
    examples: fields! {
        tax_free_component: Text("25000.00"),
        taxed_element: Text("17000.00"),
        untaxed_element: Text("0.00"),
        working_holiday_maker_contributions: Flag(false),
        unclaimed_money_rollover: Flag(false),
    },
};
pub(crate) static PENSION_MINIMUM: Worksheet = Worksheet {
    kind: "pension_minimum",
    periods: Fixed(&["2024-25", "2025-26", "2026-27", "2027-28"]),
    review: (
        "2026-09-24",
        "Income stream (pension) rules and payments: how to calculate the minimum annual payment; SISR Schedule 7 clauses 1 to 5",
    ),
    evidence: [
        "superannuation-instant-reference-rates-thresholds-and-checklists",
        "18-500",
        "2026-06-30",
        "2026-09-24",
    ],
    required: &[fields! {
        account_balance: "AUD, at 1 July or on the commencement day in the first year",
        age: "integer years on the same day as the account balance",
        days: "integer days in the income year from and including the commencement day, or all days in the year for a pension running on 1 July",
    }],
    optional: &[fields! {
        transition_to_retirement: "boolean: the pension is a transition to retirement income stream whose pensioner has not satisfied another condition of release with a nil cashing restriction; true adds maximum_payment, 10% of account_balance (SISR reg 6.01(2)), for age under 65 and omits it from age 65 (SISR Schedule 1 item 106), leaving the minimum unchanged",
    }],
    examples: fields! {
        account_balance: Text("600000.00"),
        age: Whole(67),
        days: Whole(365),
    },
};
pub(crate) static SMSF_MEMBER_ALLOCATION: Worksheet = Worksheet {
    kind: "smsf_member_allocation",
    // SISR reg 5.03 and Schedule 7, Rates Act s 26(1)(a) and ITAA 1997
    // s 307-80 read the same for each year; the years pension_minimum and
    // smsf_tax (for the stated tax) share.
    periods: Fixed(YEARS_2024_TO_2027),
    review: (
        "2026-11-26",
        "SISR regs 5.03 and 6.01(2) and Schedule 7, compilation of 1 July 2026; ITAA 1997 ss 295-160, 295-385, 295-390 and 307-80, compilation 268 (1 October 2026); Income Tax Rates Act 1986 s 26(1)(a), compilation 66 (1 July 2026); the ATO's 'Income stream (pension) rules and payments' (last updated 30 April 2026) and 'Exception to minimum pension payment requirements' (5 November 2025)",
    ),
    evidence: NO_EVIDENCE,
    required: &[fields! {
        accounts: "list of 1 to 30 objects, one per member account (interest), each {label, kind, opening_balance} and optional transactions: kind accumulation, account_based_pension (in the retirement phase) or transition_to_retirement (not in it, ITAA 1997 s 307-80(3); refused once its recipient is 64 or older on 1 July, as attaining 65 ends that); opening_balance AUD from 0, the balance on 1 July, and for a pension SISR Schedule 7 cl 1(2)'s account balance (the withdrawal benefit if higher); a pension also takes age, a whole number from 0 to 150 on 1 July, and optional minimum_exception, a boolean: the trustee has self-assessed, or the ATO has allowed, the Commissioner's exception for a shortfall; transactions a list of at most 1,000 objects {date, type, amount}, date YYYY-MM-DD in the year, amount AUD above nil, type concessional_contribution (an assessable contribution, s 295-160), non_concessional_contribution, rollover_in, pension_payment (a pension only), lump_sum or rollover_out; contributions and roll-overs in are refused on a pension",
        net_earnings: "AUD that may be negative: the fund's investment return for the year after its costs and before income tax, to share by weighted balance",
        income_tax: "AUD that may be negative: the fund's income tax for the year as worked out (for example by smsf-tax, before the supervisory levy), contributions tax included",
        allocation_method: "text: daily_weighted_balance, the trustee's stated method under SISR reg 5.03(2); any other is refused",
    }],
    optional: &[],
    // Fabricated: one accumulation and one pension account in 2025-26.
    examples: fields! {
        year: Text("2025-26"),
        accounts: Json(r#"[{"label": "Member A accumulation", "kind": "accumulation", "opening_balance": "300000.00", "transactions": [{"date": "2025-10-01", "type": "concessional_contribution", "amount": "10000.00"}, {"date": "2026-01-15", "type": "non_concessional_contribution", "amount": "20000.00"}]}, {"label": "Member B pension", "kind": "account_based_pension", "opening_balance": "500000.00", "age": 68, "transactions": [{"date": "2025-12-31", "type": "pension_payment", "amount": "15000.00"}, {"date": "2026-06-15", "type": "pension_payment", "amount": "10000.00"}]}]"#),
        net_earnings: Text("60000.00"),
        income_tax: Text("6000.00"),
        allocation_method: Text("daily_weighted_balance"),
    },
};
pub(crate) static SMSF_TAX: Worksheet = Worksheet {
    kind: "smsf_tax",
    // Division 295's rules and the Rates Act's rates read the same for
    // each year (history notes and endnotes read on 22 November 2026);
    // s 295-545(2A) applies to income derived from 2018-19.
    periods: Fixed(YEARS_2020_TO_2027),
    review: (
        "2026-11-22",
        "ITAA 1997 ss 295-10, 295-160, 295-385, 295-387, 295-390, 295-545, 295-550, 295-605 and 295-610 on the ATO legal database with their history notes (s 295-545 last amended by Act No. 52 of 2024, whose Schedule 7 item 5 applies it to income derived from 2018-19); Income Tax Rates Act 1986 ss 26 and 29 and Schedule 7 Part I, compilation 66 (1 July 2026); Superannuation (Self Managed Superannuation Funds) Supervisory Levy Imposition Act 1991 s 6 and Regulations 2018 s 6; the ATO's Instructions to complete your SMSF annual return 2026 Sections B and D and Appendix 1 (30 May 2026), SAR 2021 levy questions (6 August 2024), Exempt current pension income (16 September 2025) and Tax rates - Australian residents (13 August 2026)",
    ),
    evidence: [
        "Instructions to complete your SMSF annual return 2026",
        "Appendix 1 examples 1 and 2 (proportionate and segregated ECPI, refunds of $44,176 and $56,611), Section D label B examples 1 and 2 (SMSF B and SMSF BB), the T2, T3 and T5 examples, the E2 no-TFN example and table 9 (supervisory levy)",
        "2026-05-30",
        "2026-11-22",
    ],
    required: &[fields! {
        complying_fund: "boolean: the fund is a complying superannuation fund for the year; false is refused",
        australian_superannuation_fund: "boolean: the fund is an Australian superannuation fund for the year; false is refused",
        assessable_contributions: "AUD, whole dollars: contributions included in assessable income under Subdivision 295-C (label R), including no-TFN-quoted ones",
        no_tfn_contributions: "AUD, whole dollars: the part of assessable_contributions that is no-TFN contributions income (s 295-610; label R3)",
        net_non_arms_length_income: "AUD, whole dollars: non-arm's length income under s 295-550(1), (2), (4) and (5) less the deductions attributable to it (label U); nil for none or a loss",
        general_expense_non_arms_length_income: "AUD: non-arm's length income under s 295-550(8) and (9), twice each general expense shortfall, which is not part of label U; nil for none",
        segregated_pension_income: "AUD, whole dollars: ordinary and statutory income from segregated current pension assets (s 295-385), other than non-arm's length income and contributions",
        unsegregated_income: "AUD, whole dollars: the other ordinary and statutory income to which the actuary's proportion applies (s 295-390), net capital gain included; not contributions, non-arm's length income or income from segregated assets",
        segregated_non_current_income: "AUD, whole dollars: income from segregated non-current assets, to which the proportion does not apply (s 295-390(2)(c))",
        exempt_proportion: "decimal fraction from 0 to 1: the actuary's certificate's proportion of average current pension liabilities to average superannuation liabilities (s 295-390(3)), 0.5 for 50%; 0 with no retirement phase interest",
        disregarded_small_fund_assets: "boolean: the fund's assets are disregarded small fund assets for the year (s 295-387); with true, segregated_pension_income above nil is refused (s 295-385(7))",
        deductions: "AUD, whole dollars: the fund's deductions (Section C), already apportioned for exempt income, other than those netted in net_non_arms_length_income",
        contribution_deductions: "AUD, whole dollars: the part of deductions attributable to assessable contributions (s 295-545(2A)(b)(ii)); at most assessable_contributions",
        non_refundable_offsets: "AUD: non-refundable non-carry forward tax offsets (label C: foreign income tax offset and other rebates)",
        carry_forward_offsets: "AUD: non-refundable carry forward tax offsets (label D: the early stage venture capital and early stage investor offsets)",
        refundable_offsets: "AUD: refundable tax offsets (label E: the complying fund's franking credits, no-TFN and NRAS tax offsets)",
        eligible_credits: "AUD: credits for amounts withheld and interest on no-TFN tax offsets (label H)",
        payg_instalments: "AUD: PAYG instalments raised for the year (label K)",
        interest_charge: "AUD: the s 102AAM interest charge (label G)",
        newly_registered: "boolean: this is the first annual return of a fund newly registered in the year (label N)",
        wound_up: "boolean: the fund was wound up in the year (label M)",
    }],
    optional: &[],
    // The ATO's SAR 2026 Appendix 1 example 1: $234,200 of income, an
    // actuary's 50% and $62,000 of franking credits, a $44,176 refund.
    examples: fields! {
        year: Text("2025-26"),
        complying_fund: Flag(true),
        australian_superannuation_fund: Flag(true),
        assessable_contributions: Text("0"),
        no_tfn_contributions: Text("0"),
        net_non_arms_length_income: Text("0"),
        general_expense_non_arms_length_income: Text("0"),
        segregated_pension_income: Text("0"),
        unsegregated_income: Text("234200"),
        segregated_non_current_income: Text("0"),
        exempt_proportion: Text("0.5"),
        disregarded_small_fund_assets: Flag(false),
        deductions: Text("0"),
        contribution_deductions: Text("0"),
        non_refundable_offsets: Text("0.00"),
        carry_forward_offsets: Text("0.00"),
        refundable_offsets: Text("62000.00"),
        eligible_credits: Text("0.00"),
        payg_instalments: Text("0.00"),
        interest_charge: Text("0.00"),
        newly_registered: Flag(false),
        wound_up: Flag(false),
    },
};
pub(crate) static DEFINED_BENEFIT_INCOME_CAP: Worksheet = Worksheet {
    kind: "defined_benefit_income_cap",
    // Subdivision 303-A applies from 1 July 2017 (LCR 2017/1); the
    // general transfer balance caps run to 2026-27.
    periods: Fixed(YEARS_2017_TO_2027),
    review: (
        "2026-11-24",
        "ITAA 1997 ss 301-10, 301-100, 302-65, 302-85, 303-2, 303-3, 303-4 and 294-35(3) on the ATO's legal database; LCR 2017/1 paragraphs 23 to 68 and Examples 2 to 6; ATO Schedule 13 supporting information (2025-26 cap $125,000); ATO transfer balance cap page (last updated 27 April 2026)",
    ),
    evidence: [
        "LCR 2017/1",
        "Examples 2 (Greg), 3 (Sally), 4 (Alastair), 5 (Mary) and 6 (Ann)",
        "2017-04-28",
        "2026-11-24",
    ],
    required: &[fields! {
        tax_free_and_taxed: "AUD: the tax free components and taxed elements of the year's defined benefit income (benefits from a capped defined benefit income stream) to which ITAA 1997 s 301-10 or 302-65 applies: you were 60 or over, or it is a death benefit from someone who died at 60 or over; from first_day only, when given",
        untaxed: "AUD: the untaxed elements of the year's defined benefit income to which s 301-100 or 302-85 applies, from first_day only when given",
        other_defined_benefit_income: "AUD: defined benefit income received in the year, or after first_day when given, to which none of ss 301-10, 301-100, 302-65 and 302-85 applies (s 303-4(3)); 0.00 for none",
    }],
    optional: &[fields! {
        first_day: "YYYY-MM-DD in the income year: the first day on which ITAA 1997 s 301-10, 301-100, 302-65 or 302-85 applied to your defined benefit income, such as the day you turned 60 or a reversionary pension began; leave it out when that day was in an earlier year (s 303-4(2))",
    }],
    // LCR 2017/1 Example 5: Mary turns 60 on 12 September 2017.
    examples: fields! {
        year: Text("2017-18"),
        tax_free_and_taxed: Text("120000.00"),
        untaxed: Text("0.00"),
        other_defined_benefit_income: Text("0.00"),
        first_day: Text("2017-09-12"),
    },
};
pub(crate) static SUPER_CRYSTALLISATION: Worksheet = Worksheet {
    kind: "super_crystallisation",
    // The crystallised segment is worked out just before 1 July 2007.
    periods: Fixed(&["2006-07"]),
    review: (
        "2026-11-24",
        "ITAA 1997 ss 307-210, 307-220 and 307-225 and ITTPA 1997 s 307-125 on the ATO's legal database; former ITAA 1936 s 27AA(1)(d), compilation of 19 February 2007 (C2007C00085); ATO 'Calculating components of a super benefit' (last updated 12 November 2025), example 9; ATO 'Super crystallisation calculator'",
    ),
    evidence: [
        "ATO Calculating components of a super benefit",
        "example 9 (Chris): the eligible service period's day count and the lesser of the 2 pre-July 1983 amounts",
        "2025-11-12",
        "2026-11-24",
    ],
    required: &[fields! {
        eligible_service_start: "YYYY-MM-DD, on or before 30 June 2007: the first day of the member's eligible service period (former ITAA 1936 s 27A(1)), counted",
        interest_value: "AUD: the value of the superannuation interest just before 1 July 2007; for a defined benefit interest, the value the ATO's 3 steps give (the greater of the retirement and resignation benefit values at 30 June 2007)",
        concessional_component: "AUD at 30 June 2007: the concessional component (former ITAA 1936 s 27A(1))",
        post_june_1994_invalidity_component: "AUD at 30 June 2007: the post-June 1994 invalidity component",
        cgt_exempt_component: "AUD at 30 June 2007: the CGT exempt component",
        undeducted_contributions: "AUD at 30 June 2007: the undeducted contributions",
        untaxed_source: "boolean: the interest is from an untaxed source; true is refused (ITAA 1997 s 307-225(3))",
        income_stream_before_july_2007: "boolean: the interest supports an income stream first paid before 1 July 2007; true is refused (ITTPA 1997 s 307-125)",
    }],
    optional: &[],
    // Fabricated: service from 1 July 1980, so 1,095 of 9,861 days fall
    // before 1 July 1983.
    examples: fields! {
        eligible_service_start: Text("1980-07-01"),
        interest_value: Text("500000.00"),
        concessional_component: Text("10000.00"),
        post_june_1994_invalidity_component: Text("5000.00"),
        cgt_exempt_component: Text("20000.00"),
        undeducted_contributions: Text("50000.00"),
        untaxed_source: Flag(false),
        income_stream_before_july_2007: Flag(false),
    },
};
