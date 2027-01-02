// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use super::super::Example::{Flag, Json, Text};
use super::super::{
    CONTRIBUTION_CAPS as CAPS_BY_YEAR, DIVISION_293_YEARS, DIVISION_296_YEARS, keys,
};
use super::Periods::{Fixed, FromTable};
use super::{
    INCOME_TEST_FIELDS, NO_EVIDENCE, Worksheet, YEARS_2017_TO_2027, YEARS_2020_TO_2027,
    YEARS_2024_TO_2027,
};

pub(crate) static CONTRIBUTION_CAPS: Worksheet = Worksheet {
    kind: "contribution_caps",
    periods: FromTable(|| keys(CAPS_BY_YEAR)),
    review: (
        "2026-11-16",
        "Contributions caps, tables 1.1, 2 and 4 and unused concessional cap carry forward; Concessional contributions cap, carry forward unused contribution cap amounts and the Sam example; ITAA 1997 s 291-20(1) to (7), compilation 268; Non-concessional contributions cap, bring-forward arrangement",
    ),
    evidence: [
        "tax-examples-individuals",
        "7-278",
        "2025-06-30",
        "2026-09-24",
    ],
    required: &[fields! {
        total_super_balance: "AUD, total super balance at 30 June before the income year",
        concessional_contributions: "AUD",
        unused_concessional_cap: "AUD, unexpired unused amounts from the previous 5 years",
        non_concessional_contributions: "AUD",
        under_75_in_year: "boolean, under 75 at any time in the income year",
    }],
    optional: &[fields! {
        earlier_concessional_contributions: "list instead of unused_concessional_cap: one object for each earlier income year, each year from the 5th before the year to the one before it and any earlier years back to 2018-19, without a gap: year (YYYY-YY), concessional_contributions (AUD) and, where they exceed that year's cap, total_super_balance (AUD, at the 30 June before that year)",
        defined_benefit_interest: "boolean, required with earlier_concessional_contributions: whether the person had a defined benefit interest in any year given; true is refused",
        proposed_concessional_contribution: "AUD, with earlier_concessional_contributions only: a further concessional contribution for the year; the unused cap it applies and what is left are worked out after it; omit for none",
        determination_date: "YYYY-MM-DD, 2024-25 and 2025-26: the day the Commissioner is assumed to make the first excess non-concessional contributions determination for the year; adds associated_earnings, total_release_amount and associated_earnings_tax_offset for excess_non_concessional (TAA 1953 Sch 1 ss 97-25 and 97-30, ITAA 1997 s 292-30); omit for none",
        july_2026_transitional_contributions: "AUD, 2026-27 only: qualifying non-sacrificed June-quarter 2026 SG or 1 to 28 July 2026 industrial instrument contributions included in concessional_contributions, disregarded up to the excess over the basic cap under IT(TP)A 1997 s 291-25 (Act No. 112 of 2026 Sch 6); 0 for none",
        downsizer_contribution: "AUD, with the other downsizer inputs or none of them: a contribution the person chose to treat as a downsizer contribution (ITAA 1997 s 292-102(1)(h) and (8)); the result adds downsizer_covered and downsizer_not_covered and leaves the other amounts unchanged",
        downsizer_contribution_date: "YYYY-MM-DD in the income year: the day the downsizer contribution was made",
        downsizer_age: "whole years at downsizer_contribution_date; at least 55 (s 292-102(1)(a), contributions from 1 January 2023)",
        downsizer_contract_date: "YYYY-MM-DD: the day the contract to dispose of the old interest was entered into; on or after 1 July 2018 (Act No. 132 of 2017 Sch 2 item 4)",
        downsizer_settlement_date: "YYYY-MM-DD: the day the change of ownership occurred; the contribution must be made within 90 days after it (s 292-102(1)(g))",
        downsizer_longer_period_allowed: "boolean: the Commissioner allowed a longer period under s 292-102(1)(g) that the contribution is within",
        downsizer_capital_proceeds: "AUD: the capital proceeds from the disposals of the old interest and any related spousal interest, as s 292-102(3)(b) and (3A) count them",
        downsizer_earlier_own: "AUD: other contributions already covered under s 292-102 for this person (s 292-102(3)(a)); 0.00 if none",
        downsizer_earlier_from_proceeds: "AUD: other contributions already covered under s 292-102 in relation to these disposals, for this person or their spouse (s 292-102(3)(b)); 0.00 if none",
        downsizer_conditions_met: "boolean: as the operator establishes, s 292-102(1)(b) to (f), (h) and (i) and the 10-year ownership condition of s 292-102(2) are met: an Australian dwelling that is not a mobile home, the main residence exemption, the choice given to the fund in the approved form, and no earlier downsizer contribution from another dwelling or interest",
    }],
    examples: fields! {
        total_super_balance: Text("450000.00"),
        concessional_contributions: Text("40000.00"),
        unused_concessional_cap: Text("15000.00"),
        non_concessional_contributions: Text("150000.00"),
        under_75_in_year: Flag(true),
    },
};
pub(crate) static DIVISION_293: Worksheet = Worksheet {
    kind: "division_293",
    periods: Fixed(&DIVISION_293_YEARS),
    review: (
        "2026-10-15",
        "ITAA 1997 ss 293-15 to 293-25, compilation 266 (1 July 2026); Imposition Act 2013 s 5; ATO Key superannuation rates, table 7",
    ),
    evidence: [
        "ATO Division 293 tax on concessional contributions by high-income earners",
        "example: Division 293 tax calculation",
        "2026-08-24",
        "2026-10-15",
    ],
    required: &[fields! {
        division_293_income: "AUD, income for surcharge purposes disregarding reportable super contributions",
        low_tax_contributions: "AUD, low tax contributed amounts less excess concessional contributions for the financial year",
    }],
    optional: &[],
    examples: fields! {
        division_293_income: Text("240000.00"),
        low_tax_contributions: Text("20000.00"),
    },
};
pub(crate) static DIVISION_296: Worksheet = Worksheet {
    kind: "division_296",
    periods: Fixed(&DIVISION_296_YEARS),
    review: (
        "2026-11-13",
        "ITAA 1997 ss 296-15 to 296-55, compilation 268 (1 October 2026); Imposition Act 2026 s 5; Income Tax (Transitional Provisions) Act 1997 s 296-1; Explanatory Memorandum examples 1.1 to 1.3; ATO Division 296 tax on large super balances",
    ),
    evidence: [
        "superannuation-contributions-to-superannuation-funds-and-rsas",
        "6-495",
        "2026-06-30",
        "2026-11-13",
    ],
    required: &[fields! {
        total_super_balance_end_of_year: "AUD, the total superannuation balance at the end of 30 June 2027 for Division 296, including reversionary retirement phase interests and Division 296 excluded interests, disregarding any LRBA amount (s 296-260) and foreign superannuation fund interests (s 307-230(1)(a))",
        total_super_earnings: "AUD, may be negative: total superannuation earnings for the income year (s 296-55), the relevant superannuation earnings for each interest, including one supporting a retirement phase income stream received because of another person's death (s 296-55(1)(b)), with foreign fund, excluded and prescribed amounts as nil",
        child_recipient: "boolean, whether the individual was a child recipient of a superannuation income stream at any time in the year (s 296-20)",
        structured_settlement_contribution: "boolean, whether a structured settlement contribution was made in respect of the individual in the year or an earlier income year (s 296-25)",
        died_in_year: "boolean, whether the individual died on or before 30 June 2027 (Income Tax (Transitional Provisions) Act 1997 s 296-1(3))",
    }],
    optional: &[],
    examples: fields! {
        total_super_balance_end_of_year: Text("4000000.00"),
        total_super_earnings: Text("100000.00"),
        child_recipient: Flag(false),
        structured_settlement_contribution: Flag(false),
        died_in_year: Flag(false),
    },
};
pub(crate) static FHSS: Worksheet = Worksheet {
    kind: "fhss",
    // The financial years of the determination day: determinations began
    // on 1 July 2018, and the last published SIC quarter ends on
    // 31 March 2027.
    periods: Fixed(&[
        "2018-19", "2019-20", "2020-21", "2021-22", "2022-23", "2023-24", "2024-25", "2025-26",
        "2026-27",
    ]),
    review: (
        "2026-11-20",
        "TAA 1953 Sch 1 ss 12-460, 131-5, 131-10, 138-10, 138-25, 138-30, 138-35, 138-40 and 280-105, and ITAA 1997 ss 313-20, 313-25, 313-50 and 313-60, from the ATO's legal database; Taxation Administration Regulations 2017 reg 53A, compilation 18 (14 November 2026); Treasury Laws Amendment (2023 Measures No. 3) Act 2023 Sch 4 items 28 and 30, as made; GN 2024/1 sections 1 to 7 and examples 6, 7 and 11 to 13; the ATO's 'About FHSS release amounts' (Mary), 'FHSS tax assessment' and 'Shortfall interest charge (SIC) rates' (quarterly tables updated 7 December 2026) pages",
    ),
    evidence: NO_EVIDENCE,
    required: &[fields! {
        determination_date: "YYYY-MM-DD, the day the Commissioner makes the first home super saver determination, from 1 July 2018 to 31 March 2027; associated earnings run to it (s 138-40(3))",
    }],
    optional: &[fields! {
        contributions: "list of objects, to estimate the determination; give this or determination: date (YYYY-MM-DD, from 1 July 2017 to the determination day), amount (AUD decimal string) and kind, employer_voluntary (salary sacrifice or another employer contribution that is not mandated: concessional) or personal (made by you: non-concessional unless deducted)",
        determination_requested: "YYYY-MM-DD, with contributions and then required: the day the determination was requested; before 1 July 2022 the limit in all is $30,000, otherwise $50,000 (GN 2024/1 section 3)",
        personal_deductions: "list of objects, with contributions: financial_year (such as \"2024-25\") and amount (AUD), the personal contributions deducted for that year, which makes them concessional; the year's latest personal contributions are taken to be the deducted ones (s 138-30(3)(b))",
        determination: "object, the determination's stated components; give this or contributions: concessional (the 85% amount it states), non_concessional and associated_earnings (AUD)",
        amount_requested: "AUD, the amount requested for release; the FHSS maximum release amount when left out, and never more (s 131-10(1) item 4)",
        estimated_marginal_rate: "fraction from 0 to 0.45, the marginal rate the Commissioner estimates; withholding is it plus 2% Medicare levy less 30%, not below nil (reg 53A(1)(a); GN 2024/1 section 7); required unless commissioner_cannot_estimate is true",
        commissioner_cannot_estimate: "boolean: true when the Commissioner cannot estimate the tax, so 17% is withheld (reg 53A(1)(b)); not with estimated_marginal_rate",
    }],
    // GN 2024/1 example 11 (Sue): the determination's components, released
    // in full, with no marginal rate estimate.
    examples: fields! {
        year: Text("2024-25"),
        determination_date: Text("2025-06-20"),
        determination: Json(r#"{"concessional": "8500", "non_concessional": "5000", "associated_earnings": "850"}"#),
        commissioner_cannot_estimate: Flag(true),
    },
};
pub(crate) static TRANSFER_BALANCE: Worksheet = Worksheet {
    kind: "transfer_balance",
    // The financial year of `to`: accounts start from 1 July 2017, and
    // the general cap for 2027-28 is not yet known.
    periods: Fixed(YEARS_2017_TO_2027),
    review: (
        "2026-11-22",
        "ITAA 1997 ss 294-15 to 294-55, 294-80, 294-85, 294-90, 294-230 and 294-235 (ATO legal database); IT(TP)A 1997 ss 294-30 and 294-55 (compilation 104); Superannuation (Excess Transfer Balance Tax) Imposition Act 2016 s 5; ATO Calculating your personal transfer balance cap (31 March 2026), its 6 examples; Transfer balance account (18 June 2025); Excess transfer balance (7 February 2025); GIC rates (quarterly table updated 7 December 2026)",
    ),
    evidence: NO_EVIDENCE,
    required: &[fields! {
        events: "list of 1 to 1000 objects, each date (YYYY-MM-DD, from 1 July 2017), kind and amount (AUD above nil): credits existing_income_stream (1 July 2017 only), new_income_stream and lrba_repayment; debits commutation, reduced_super, payment_split and stopped_retirement_phase; reversionary, child, capped defined benefit, structured settlement, regulation and Commissioner's events are refused",
        to: "YYYY-MM-DD: the last day worked, on or after every event; year is its financial year",
        previously_liable: "boolean: liable to excess transfer balance tax for an excess transfer balance period starting on or after 1 July 2018 before these events (Imposition Act 2016 s 5(2))",
    }],
    optional: &[],
    // The ATO's Leanne: $1 million from 1 October 2025, $200,000 commuted
    // on 13 May 2026; her cap is indexed by 50% of $100,000 to $2.05 million.
    examples: fields! {
        events: Json(r#"[{"date": "2025-10-01", "kind": "new_income_stream", "amount": "1000000.00"}, {"date": "2026-05-13", "kind": "commutation", "amount": "200000.00"}]"#),
        to: Text("2026-07-01"),
        previously_liable: Flag(false),
        year: Text("2026-27"),
    },
};
pub(crate) static EXCESS_CONTRIBUTIONS: Worksheet = Worksheet {
    kind: "excess_contributions",
    // The charge's or contributions' year: the charge runs from 2013-14 to
    // 2020-21, and the release needs every base rate of the year, published
    // to 31 March 2027.
    periods: Fixed(&[
        "2013-14", "2014-15", "2015-16", "2016-17", "2017-18", "2018-19", "2019-20", "2020-21",
        "2021-22", "2022-23", "2023-24", "2024-25", "2025-26",
    ]),
    review: (
        "2026-11-22",
        "TAA 1953 s 8AAD and Sch 1 ss 97-25 and 97-30 (compilation 227) and former Div 95 (compilation 180); Superannuation (Excess Concessional Contributions Charge) Act 2013 ss 4 and 5; Act No. 45 of 2021 Sch 2 item 14; ITAA 1997 ss 292-20, 292-25 and 292-30; ATO Contributions caps (11 September 2026), Tables 3 and 5",
    ),
    evidence: NO_EVIDENCE,
    required: &[fields! {
        question: "concessional_charge (2013-14 to 2020-21) or non_concessional_release (contributions years 2013-14 to 2025-26)",
    }],
    optional: &[fields! {
        additional_tax: "AUD, concessional_charge only and required: the tax for the income year less the tax disregarding the excess concessional contributions (TAA 1953 Sch 1 former s 95-10(1) and (2)), the amount the charge is on",
        tax_due_date: "YYYY-MM-DD, concessional_charge only and required: the day tax under the first notice of assessment for the year is or would be due; the charge runs to the day before (former s 95-10(3))",
        excess: "AUD above nil, non_concessional_release only and required: the excess of non-concessional contributions over the cap for the contributions year (s 97-25(1)(a)), such as contribution-caps' excess_non_concessional",
        determination_date: "YYYY-MM-DD, non_concessional_release only and required: the day the Commissioner makes, or is assumed to make, the first determination for the year, the last day of associated earnings (s 97-30(1)(b))",
    }],
    examples: fields! {
        question: Text("non_concessional_release"),
        year: Text("2024-25"),
        excess: Text("100000.00"),
        determination_date: Text("2025-09-15"),
    },
};
pub(crate) static GOVERNMENT_SUPER_AMOUNTS: Worksheet = Worksheet {
    kind: "government_super_amounts",
    // The ATO's co-contribution thresholds from 2020-21, under the Act's
    // compilation 28 (1 July 2018 to 30 June 2027); income-tests'
    // definitions read the same in the compilations of 1 July 2020.
    periods: Fixed(YEARS_2020_TO_2027),
    review: (
        "2026-11-22",
        "Superannuation (Government Co-contribution for Low Income Earners) Act 2003 ss 6 to 11, 12C and 12E, compilation 28 (1 July 2018 to 30 June 2027); its Regulations 2004 reg 24(2), compilation 8, and Regulations 2022 reg 15(2); ITAA 1997 ss 290-230 and 290-235, compilation 268 (1 October 2026), compared with compilation 210 (1 July 2020); income-tests' definitions in A New Tax System (Family Assistance) Act 1999 Sch 3 and ITAA 1997 s 995-1 compared with the 1 July 2020 compilations (101 and 210); Treasury Laws Amendment (Building a Stronger and Fairer Super System) Act 2026 Sch 4; ATO Government contributions (Table 25, 27 April 2026), Super co-contribution and Low income super tax offset (2 August 2023), Superannuation-related tax offsets (8 June 2026), myTax 2026 Government super contributions (1 June 2026) and the FBT rates pages (20 May 2026 and 1 April 2026)",
    ),
    evidence: [
        "ATO super pages",
        "Angelo (Super co-contribution), Julie (Low income super tax offset) and Examples 1 to 3 (Superannuation-related tax offsets)",
        "2026-06-08",
        "2026-11-22",
    ],
    required: &[
        INCOME_TEST_FIELDS,
        fields! {
            eligible_income: "AUD: the part of total income before business deductions attributable to activities that make the person an employee for super guarantee purposes or to carrying on a business (Co-contribution Act s 6(1)(b), (2) and s 8(3)): salary, wages, director fees and business income, not trust or non-business partnership distributions, interest, rent, dividends or lump sums for another year of employment",
            personal_contributions: "AUD: eligible personal superannuation contributions the fund received in the income year, not deducted and not a downsizer contribution (Co-contribution Act s 7)",
            concessional_contributions: "AUD: concessional contributions for the financial year, including super guarantee, salary sacrifice and deducted personal contributions (Co-contribution Act s 12C(1)(a) and s 12E(2)(a)); a person with contributions or amounts s 12E(3) disregards (constitutionally protected funds, ITAA 1997 s 291-370(1)(a), and other s 291-165(1)(c) amounts) is outside scope",
            return_lodged: "boolean: an income tax return for the year is lodged (Co-contribution Act s 6(1)(d))",
            under_71: "boolean: less than 71 years old at the end of the income year (Co-contribution Act s 6(1)(e))",
            temporary_visa_held: "boolean: held a temporary visa at any time in the income year; true is refused (Co-contribution Act s 6(1)(f))",
            non_concessional_within_cap: "boolean, or null if not established: non-concessional contributions for the financial year do not exceed the cap (Co-contribution Act s 6(1)(da)); null is refused where it decides the co-contribution",
            total_super_balance_below_cap: "boolean, or null if not established: total superannuation balance immediately before the start of the financial year is less than the general transfer balance cap (Co-contribution Act s 6(1)(db)); null is refused where it decides the co-contribution",
        },
    ],
    optional: &[fields! {
        spouse_contributions: "AUD, with the other spouse inputs: the contributions you made in the income year to a super fund or RSA for your spouse that s 290-230 counts: made whilst married or de facto, both Australian residents and not living separately and apart on a permanent basis, to a complying fund, not deductible under s 290-60 and not a Family Law Act payment (ITAA 1997 s 290-230(1) to (4))",
        spouse_assessable_income: "AUD, with the other spouse inputs: the spouse's assessable income for the year, including any assessable FHSS released amount",
        spouse_assessable_fhss_released_amount: "AUD, with the other spouse inputs: the spouse's assessable FHSS released amount (s 290-230(2)(c)(i))",
        spouse_reportable_fringe_benefits_total: "AUD, with the other spouse inputs: the spouse's reportable fringe benefits total (s 290-230(2)(c)(ii))",
        spouse_reportable_employer_super_contributions: "AUD, with the other spouse inputs: the spouse's reportable employer superannuation contributions (s 290-230(2)(c)(iii))",
        spouse_excess_concessional_contributions: "AUD, with the other spouse inputs: the spouse's excess concessional contributions for the financial year (s 290-230(5))",
        spouse_non_concessional_within_cap: "boolean, or null if not established, with the other spouse inputs: the spouse's non-concessional contributions for the financial year do not exceed the spouse's cap (s 290-230(4A)(a)); null is refused where it decides the offset",
        spouse_total_super_balance_below_cap: "boolean, or null if not established, with the other spouse inputs: the spouse's total superannuation balance immediately before the start of the financial year is less than the general transfer balance cap (s 290-230(4A)(b)); null is refused where it decides the offset",
    }],
    // The ATO's Angelo (Super co-contribution): $35,000 of salary and
    // $1,040 of personal contributions; the year is the page's.
    examples: fields! {
        year: Text("2023-24"),
        taxable_income: Text("35000"),
        assessable_fhss_released_amount: Text("0"),
        family_trust_distribution_amounts: Text("0"),
        reportable_fringe_benefits_section_57a: Text("0"),
        reportable_fringe_benefits_other: Text("0"),
        reportable_employer_super_contributions: Text("0"),
        deductible_personal_super_contributions: Text("0"),
        excess_concessional_contributions: Text("0"),
        net_financial_investment_loss: Text("0"),
        net_rental_property_loss: Text("0"),
        tax_free_government_pensions: Text("0"),
        target_foreign_income: Text("0"),
        exempt_foreign_employment_income: Text("0"),
        child_support_paid: Text("0"),
        assessable_income: Text("35000"),
        business_deductions: Text("0"),
        residency: Text("full_year_resident"),
        eligible_income: Text("35000"),
        personal_contributions: Text("1040"),
        concessional_contributions: Text("0"),
        return_lodged: Flag(true),
        under_71: Flag(true),
        temporary_visa_held: Flag(false),
        non_concessional_within_cap: Flag(true),
        total_super_balance_below_cap: Flag(true),
    },
};
pub(crate) static INCOME_TESTS: Worksheet = Worksheet {
    kind: "income_tests",
    // The years whose definitions were read: the 1 July 2024 compilations
    // define them as the current ones do, and the ATO's 2025 and 2026
    // return instructions and its current pages apply them.
    periods: Fixed(YEARS_2024_TO_2027),
    review: (
        "2026-11-16",
        "ITAA 1997 s 995-1 (income for surcharge purposes, reportable superannuation contributions, total net investment loss, adjusted taxable income for offsets, exempt foreign employment income, assessable FHSS released amount) and ss 4-15, 61-580, 291-15, 293-20, 301-20 and 313-20, compilation 268 (1 October 2026); Medicare Levy Act 1986 s 3(1), compilation 53 (1 July 2026); A New Tax System (Medicare Levy Surcharge—Fringe Benefits) Act 1999 s 3(1), compilation 42 (1 July 2026); ITAA 1936 s 6(1) (rebate income, adjusted taxable income for rebates, adjusted fringe benefits total) and s 251S, compilation 193 (1 October 2026); HESA ss 154-5, 154-16 and 154-17, compilation 105 (17 October 2026); A New Tax System (Family Assistance) Act 1999 Sch 3 cls 2, 4, 5, 7 and 8, compilation 124 (1 July 2026); FBTAA ss 135N, 135P and 135Q (1 July 2026); SISR reg 6.01(2) preservation age, compilation 159 (1 July 2026); Superannuation (Government Co-contribution for Low Income Earners) Act 2003 s 8, compilation 28 (1 July 2018); and the 1 July 2024 compilations of the ITAA 1997 (250), ITAA 1936 (184) and Family Assistance Act (119), compared; ATO Income tests (last updated 8 June 2026), Rebate income and Adjusted taxable income for you and your dependants for 2025 and 2026, IT1 Total reportable fringe benefits amounts 2025 and 2026, A3 Government super contributions 2025 and 2026, Medicare levy surcharge income, thresholds and rates (22 June 2026), When you must repay your loan (13 October 2026), Division 293 tax on concessional contributions by high-income earners (24 August 2026), Exempt income and other tax obligations (3 June 2026) and Fringe benefits tax - rates and thresholds (20 May 2026)",
    ),
    evidence: [
        "ATO income test pages",
        "Christina's repayment income (When you must repay your loan) and Tom's income for MLS purposes (Medicare levy surcharge income, thresholds and rates)",
        "2026-10-13",
        "2026-11-16",
    ],
    required: &[INCOME_TEST_FIELDS],
    optional: &[],
    // The ATO's Christina example for repayment income; the split of her
    // investment loss, fringe benefits and super contributions, her target
    // foreign income and her assessable income are fabricated.
    examples: fields! {
        year: Text("2025-26"),
        taxable_income: Text("50420"),
        assessable_fhss_released_amount: Text("0"),
        family_trust_distribution_amounts: Text("0"),
        reportable_fringe_benefits_section_57a: Text("0"),
        reportable_fringe_benefits_other: Text("4560"),
        reportable_employer_super_contributions: Text("15000"),
        deductible_personal_super_contributions: Text("0"),
        excess_concessional_contributions: Text("0"),
        net_financial_investment_loss: Text("1250"),
        net_rental_property_loss: Text("0"),
        tax_free_government_pensions: Text("0"),
        target_foreign_income: Text("2580"),
        exempt_foreign_employment_income: Text("2580"),
        child_support_paid: Text("0"),
        assessable_income: Text("50420"),
        business_deductions: Text("0"),
        residency: Text("full_year_resident"),
    },
};
