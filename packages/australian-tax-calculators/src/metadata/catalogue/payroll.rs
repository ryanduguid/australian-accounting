// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use super::super::Example::{Flag, Json, Text, Whole};
use super::Periods::Fixed;
use super::{NO_EVIDENCE, Worksheet, YEARS_2020_TO_2027, evidence};

pub(crate) static WORKERS_COMPENSATION_PREMIUM: Worksheet = Worksheet {
    kind: "workers_compensation_premium",
    // The premium period each scheme's 2026-27 method was read for on
    // 24 November 2026.
    periods: Fixed(&["2026-27"]),
    review: (
        "2026-11-24",
        "WorkCover Premiums Order (No. 34) 2026/2027 (Victoria Government Gazette P1, 29 April 2026) cl 5 to 12 and Gazette S 284 (2 June 2026) items 1 to 3; WorkCover Queensland Notice (No. 1) of 2026 (Queensland Government Gazette No. 43, 26 June 2026) ss 3, 4, 5, 8 and 10; Duties Act 2001 (Qld) ss 356, 361 and 362(3) (current as at 22 October 2026) and QRO public ruling DA356.1; icare's small employer premium formula and premium updates for 2026-27 (9 November 2026); ReturnToWorkSA's premium formula, 2026-27 booklet and premium calculator; NT WorkSafe's premium bulletin (SIRA's 2026 Guidelines and the SA Premium Order 2026-27 were not readable)",
    ),
    evidence: evidence(
        "Scheme premium pages: icare premium calculation for small employers; ReturnToWorkSA your premium explained; NT WorkSafe understanding workers compensation premiums",
        "icare's Rob's Restaurant; ReturnToWorkSA examples 1 to 3; NT WorkSafe's builder",
        "2026-11-09",
        "2026-11-24",
    ),
    required: &[fields! {
        jurisdiction: "nsw, vic, qld, wa, sa, tas, act or nt: the scheme that insures the workers",
        wages: "AUD: the wages (remuneration) estimated for the 2026-27 period as the scheme defines them, for the workers it covers",
        rate: "percentage of wages (the same as dollars per $100 of wages), above 0 to 100, to at most 4 decimal places: the industry or premium rate the insurer gives the employer's classification",
        group_member: "boolean, true when the employer is a member of a group for premium purposes; true is refused in nsw, vic, qld and sa",
    }],
    optional: &[fields! {
        apprentice_wages: "AUD, in qld and sa only (nil when absent; above nil elsewhere is refused, in nsw because icare's text does not settle whether its apprentice incentive comes off before or after GST): the wages of qualifying apprentices included in wages, which the scheme deducts at the rate (WorkCover Queensland Notice (No. 1) of 2026 s 8.3, ReturnToWorkSA's apprentice incentive); no more than wages",
        actual_wages: "AUD, outside qld (refused there: the 2026-27 notice sets no year-end adjustment for a new policy): the wages actually paid in the period; the premium is worked again on them with the same rate and scheme facts (in sa with actual_apprentice_wages), and the adjustment is the difference",
        dust_diseases_rate: "percentage from 0 to 10, to at most 4 decimal places, in nsw only and then required: the dust diseases rate for the WIC, including GST (icare's WIC rate table)",
        safe_employer_reward: "percentage from 0 to 100, to at most 4 decimal places, in nsw only and then required: the Safe Employer Reward on the renewal notice, 0 if none",
        employer: "new, small or other, in vic only and then required: new (first required to register on or after 1 July 2025, Premiums Order (No. 34) cl 12(5)) or small (total annualised remuneration for 2025-26 of $200,000 or less); other is refused, as its premium is performance rated (cl 12)",
        days_registered: "integer from 1 to 365, in vic only and then required: N in Premiums Order (No. 34) cl 11, the days in 2026-27 the employer is or is likely to be required to be registered",
        excess_buy_out: "boolean, in vic only and then required: true when the employer has made a buy-out election (Premiums Order (No. 34) cl 10)",
        policy_start: "YYYY-MM-DD, in qld only and then required: the day the policy commences to insure, from 1 July 2026 to 30 June 2027; a policy that commenced before 1 July 2026 is refused",
        new_employer: "boolean, in sa only and then required: true while the employer has not completed a full financial year registered with ReturnToWorkSA (its initial part year and first full year), when it pays the base premium with no discount or claims costs; false once it has, or when it took over a business whose history transfers",
        actual_apprentice_wages: "AUD, in sa with actual_wages and then required: the apprentice remuneration in the actual wages",
        claims_costs: "AUD, in sa when new_employer is false and then required: the income support paid in 2025-26 on claims with a date of injury in 2023-24 to 2025-26, as ReturnToWorkSA counts them",
    }],
    // NT WorkSafe's builder: $400,000 at 3.50%.
    examples: fields! {
        year: Text("2026-27"),
        jurisdiction: Text("nt"),
        wages: Text("400000.00"),
        rate: Text("3.5"),
        group_member: Flag(false),
    },
};
pub(crate) static PORTABLE_LSL_LEVY: Worksheet = Worksheet {
    kind: "portable_lsl_levy",
    // Coal LSL 2.7% applies from 1 July 2023 (F2023L00772); individual
    // state and territory schemes gate their own verified financial years.
    periods: Fixed(&["2023-24", "2024-25", "2025-26", "2026-27"]),
    review: (
        "2026-11-24",
        "Coal Mining Industry (Long Service Leave) Payroll Levy Collection Act 1992 s 3B (C2026C00364) and Payroll Levy Regulations 2018 s 6 (F2023C00557); NSW Long Service Corporation (BCI, CCI and CSI pages); LeavePlus (Vic) and Portable Long Service Authority (Vic); Building and Construction Industry (Portable Long Service Leave) Act 1991 (Qld) s 72 and Regulation 2024 ss 8, 9 and 11, Contract Cleaning Industry (Portable Long Service Leave) Act 2005 (Qld) s 83 and QLeave pages; SA Portable Long Service Leave (Construction and Community Services pages); MyLeave (WA) 2027 Employer Contribution Rate notice (4 November 2026); ACT Disallowable Instruments DI2024-12, DI2024-15, DI2024-16, DI2024-224 and DI2026-228; TasBuild Employers Information FAQ; NT Build Levy Payers guide and Construction Industry Long Service Leave and Benefits Act 2005 (NT) s 33",
    ),
    evidence: evidence(
        "Coal LSL eligible wages parity vectors (duguid.com.au/tools/coal-lsl-levy); NSW LSC, LeavePlus, PLSA, QLeave, SA Portable Long Service Leave, MyLeave, ACT Leave, TasBuild and NT Build levy pages and in-force legislation",
        "Coal LSL D1 to D12 and F1 to F8 vectors; statutory threshold and rounding checks across NSW, Vic, Qld, SA, WA, ACT, Tas and NT",
        "2026-11-24",
        "2026-11-24",
    ),
    required: &[fields! {
        jurisdiction: "cth, nsw, vic, qld, sa, wa, act, tas or nt",
        scheme: "coal, construction, community_services, contract_cleaning or security",
    }],
    optional: &[fields! {
        ordinary_wages: "AUD, required for payroll-based state and territory schemes: reportable gross ordinary wages, ordinary pay or remuneration for the return period (excluding levy-free apprentices and trainees where exempt)",
        paid_on_time: "boolean, required for Tasmania construction (TasBuild) only: true for the 1.8% on-time discounted rate, false for the 2.5% standard rate",
        project_cost: "AUD, required for NSW, Queensland and Northern Territory building and construction project-cost levies (inclusive of GST in NSW and NT; exclusive of GST in Queensland under s 73(1))",
        partial_exemption: "boolean, optional for NSW, Queensland and Northern Territory project-cost schemes: true is refused because owner-builder, non-profit, church, Crown and local government reductions are outside this worksheet",
        reporting_month: "YYYY-MM string, required for Coal LSL: reporting month from 2023-07 onwards falling inside the supplied financial year",
        branch: "base_rate, annual_salary or casual, required for Coal LSL: selects the s 3B(1), s 3B(2) or s 3B(3) eligible wages method",
        eligible_employee: "boolean, required for Coal LSL: true asserts the worker is an eligible employee under s 4 of the Administration Act; false is refused",
        base_rate_of_pay: "AUD, Coal LSL base_rate (required) or casual (s 3B(3)(a) and pre-2024)",
        annual_salary_paid: "AUD, Coal LSL annual_salary branch (required)",
        casual_loading: "AUD, Coal LSL casual s 3B(3)(a) branch from January 2024",
        ordinary_rate_of_pay: "AUD, Coal LSL casual s 3B(3)(b) branch and pre-2024 legacy casual",
        salary_sacrificed: "AUD, Coal LSL optional amount grossed up onto base rate, ordinary rate or annual salary under s 3B(4)(a), (aa) and (b)",
        overtime_and_penalty_rates: "AUD, Coal LSL base_rate branch Formula B input",
        allowances: "AUD, Coal LSL base_rate branch Formula B input (excluding expense reimbursements under s 3B(1)(b)(iii))",
        allowances_exclude_expense_reimbursements: "boolean, required to be true on Coal LSL base_rate whenever allowances are positive",
        bonuses: "list of {amount, frequency} objects for Coal LSL: weekly, fortnightly and monthly count; quarterly, half_yearly (or halfYearly) and annually are excluded",
        instrument_specifies_loading: "boolean, required for Coal LSL casual from January 2024: true when the industrial instrument specifies a casual loading",
        loading_quantifiable: "boolean, required for Coal LSL casual from January 2024: true when the casual loading can be quantified separately",
    }],
    examples: fields! {
        year: Text("2026-27"),
        jurisdiction: Text("cth"),
        scheme: Text("coal"),
        reporting_month: Text("2026-10"),
        branch: Text("base_rate"),
        eligible_employee: Flag(true),
        base_rate_of_pay: Text("6000.00"),
        overtime_and_penalty_rates: Text("3000.00"),
        allowances: Text("500.00"),
        allowances_exclude_expense_reimbursements: Flag(true),
    },
};
pub(crate) static PAYROLL_TAX: Worksheet = Worksheet {
    kind: "payroll_tax",
    periods: Fixed(&["2026-27"]),
    review: (
        "2026-11-19",
        "Payroll Tax Act 2007 (NSW) Sch 1 cl 1 (version current from 10 July 2026) and s 83 (AustLII consolidation as at 22 October 2026, read 27 November 2026); Payroll Tax Act 2007 (Vic) s 3A and Sch 1 cl 1, 1A, 1B and 5 (authorised version 041, 1 May 2026); Payroll Tax Act 1971 (Qld) ss 10, 29 and 43I (reprint current as at 22 October 2026); Pay-roll Tax Assessment Act 2002 (WA) ss 8 and 13 (04-d0-03) and Pay-roll Tax Act 2002 (WA) s 5(4) (00-d0-02); Payroll Tax Act 2009 (SA) Sch 1 cl 1, 4 and 5 (version 31.3.2026); Payroll Tax Act 2008 (Tas) Sch 1 cl 1 and 4; Payroll Tax Act 2011 (ACT) Sch 1 (R20) with DI2026-151 s 5; Payroll Tax Act 2009 (NT) s 7A and Sch 1 cl 1, 3 and 5 (as in force at 1 July 2026); and each revenue office's rates and thresholds page; for the annual reconciliation, read on 26 November 2026, s 83 of the Vic, SA, Tas, ACT and NT Acts, Payroll Tax Act 1971 (Qld) ss 29 to 31, 43H, 43J and 43K and Pay-roll Tax Assessment Act 2002 (WA) s 16",
    ),
    evidence: evidence(
        "Revenue office payroll tax pages: Revenue NSW thresholds and rates; SRO Victoria payroll tax surcharges; QRO payroll tax deductions; RevenueWA employer guide; SRO Tasmania annual adjustment return guideline",
        "Revenue NSW's 2 examples; SRO Victoria example 2; QRO's annual deduction example; RevenueWA's $1,104,000; SRO Tasmania examples 1 and 2",
        "2026-07-01",
        "2026-11-19",
    ),
    required: &[fields! {
        jurisdiction: "nsw, vic, qld, wa, sa, tas, act or nt",
        taxable_wages: "AUD, the employer's taxable wages in the jurisdiction for the financial year, after that jurisdiction's exemptions",
        australian_wages: "AUD, the employer's taxable wages and interstate wages for the financial year: all its wages taxable in any Australian jurisdiction, at least taxable_wages",
        group_member: "boolean, true when the employer is a member of a group for payroll tax; true is refused",
        employed_all_year: "boolean, true when the employer paid or was liable to pay wages on every day of the financial year; false is refused",
    }],
    optional: &[fields! {
        regional_employer: "boolean, for Victoria only and then required: true when the employer is a regional employer, one that pays at least 85% of its taxable wages to regional employees (Payroll Tax Act 2007 (Vic) s 3A)",
        periodic_tax: "AUD, for the annual reconciliation (refused for nsw): the payroll tax, with any Victorian surcharge, paid or payable on the year's periodic returns (in Queensland, the periodic liability, with no June return)",
        periodic_levy: "AUD, for Queensland only beside periodic_tax and then required: the combined periodic liability for the mental health levy (Payroll Tax Act 1971 (Qld) s 43H)",
        other_refunds: "AUD, beside periodic_tax for vic, sa, tas, act and nt and then required (nil if none): any other refund of payroll tax already made to the employer for the year, which reduces the annual refund (s 83(4); in the ACT s 83(5))",
    }],
    examples: fields! {
        year: Text("2026-27"),
        jurisdiction: Text("nsw"),
        taxable_wages: Text("900000.00"),
        australian_wages: Text("3000000.00"),
        group_member: Flag(false),
        employed_all_year: Flag(true),
    },
};
pub(crate) static PAYROLL_TAX_GROUP: Worksheet = Worksheet {
    kind: "payroll_tax_group",
    periods: Fixed(&["2026-27"]),
    review: (
        "2026-11-24",
        "Payroll Tax Act 2007 (Vic) Pt 5 (ss 67 to 80) and Sch 1 Pts 3 and 4 (authorised version 041, 1 May 2026); Payroll Tax Act 1971 (Qld) ss 32, 33 and 44 to 48 and Pt 4 (ss 67 to 75; current reprint); Pay-roll Tax Assessment Act 2002 (WA) s 17 and Pt 4 (ss 30 to 39; 04-d0-03); Payroll Tax Act 2009 (SA) Pt 5 and Sch 1 Pt 3 (31.3.2026); Payroll Tax Act 2011 (ACT) Pt 5 and Sch 1 Pts 1.3 and 1.4 (current republication); with SRO Victoria's 'Grouping' and QRO's 'Payroll tax deductions'; read on 27 November 2026, Payroll Tax Act 2007 (NSW) Pt 5 (ss 67 to 81) and Sch 1 Pts 3 and 4 (AustLII consolidation as at 22 October 2026, the formulas from its page images), Payroll Tax Act 2008 (Tas) Pt 5 and Sch 1 cl 1 and Pts 3 and 4 (current version, the formulas from its images) and Payroll Tax Act 2009 (NT) Pt 5 and Sch 1 Pts 3 and 4 (as in force at 1 July 2026); read on 30 November 2026, Payroll Tax Act 2007 (Vic) Sch 1 cl 8 (authorised version 041), Payroll Tax Act 2009 (SA) Sch 1 cl 8 (31.3.2026) and Payroll Tax Act 2011 (ACT) Sch 1 s 1.8 (republication R20)",
    ),
    evidence: evidence(
        "Revenue office grouping pages: SRO Victoria 'Grouping'; QRO 'Payroll tax deductions'",
        "The Acts' tracing examples (Payroll Tax Act 2007 (Vic) ss 77(5) and 78(3)); SRO Victoria's Ian and Lucy examples",
        "2026-05-01",
        "2026-11-24",
    ),
    required: &[fields! {
        jurisdiction: "nsw, vic, qld, wa, sa, tas, act or nt",
        employer: "the person id whose group is worked",
        persons: "list of objects: id, taxable_wages (AUD, in the jurisdiction, nil when absent), interstate_wages (AUD, required for each member of the group, \"0.00\" where it paid none, and nil when absent for a person outside it), and carries_on_business (boolean, whether the person carries on a business of its own; required for a person who holds a controlling interest alone)",
        employed_all_year: "boolean, true when at least one member paid or was liable to pay wages on every day of the financial year; false is refused",
    }],
    optional: &[fields! {
        related_bodies_corporate: "list of pairs of person ids, each 2 corporations that are related bodies corporate within the meaning of the Corporations Act 2001 s 50",
        common_employees: "list of pairs of person ids, each an employer and another person grouped by the use of common employees (Payroll Tax Act 2007 (Vic) s 71 and each other Act's equivalent), as established",
        controlling_interests: "list of objects: holders (person ids, together), business (the person id that carries it on), test (sole_owner, directors_obliged, board_composition, discretionary_object, director_votes, board_members, voting_shares, partnership_capital, partnership_profits or trust_interests) and, for the last 6, percent; more than 50% passes",
        voting_interests: "list of objects: holders (person ids, one entity: a person or associated persons), corporation (person id) and percent, the voting power of all voting shares the holders can exercise, control or substantially influence",
        exclusions: "list of person ids under an exclusion order in force for the year",
        designated_group_employers: "list of person ids, each designated (with the commissioner's approval where the Act needs it) as its group's designated group employer for the year",
        excess_deduction_order: "list of person ids, Queensland only and with a designated group employer, required when the deduction exceeds that employer's wages: the order, nominated by the DGE or determined by the commissioner, in which entitled group members share the excess (Payroll Tax Act 1971 (Qld) ss 44, 46 and 47)",
        annual_calculation_allowed: "boolean, Northern Territory only: true when the Commissioner has allowed the group, by writing, to calculate payroll tax under Payroll Tax Act 2009 (NT) Sch 1 cl 9 (cl 9(1)(c)); required for a group with a designated group employer above the group threshold amount, where false or absent is refused",
    }],
    examples: fields! {
        year: Text("2026-27"),
        jurisdiction: Text("qld"),
        employer: Text("A"),
        persons: Json(r#"[{"id": "A", "taxable_wages": "1000000.00", "interstate_wages": "0.00"}, {"id": "B", "taxable_wages": "400000.00", "interstate_wages": "0.00"}]"#),
        related_bodies_corporate: Json(r#"[["A", "B"]]"#),
        designated_group_employers: Json(r#"["A"]"#),
        excess_deduction_order: Json(r#"["B"]"#),
        employed_all_year: Flag(true),
    },
};
pub(crate) static PAYROLL_TAX_MONTHLY: Worksheet = Worksheet {
    kind: "payroll_tax_monthly",
    // Monthly returns for the months of 2026-27, under each Act read on 26
    // November 2026 (New South Wales's on 27 November 2026).
    periods: Fixed(&["2026-27"]),
    review: (
        "2026-11-26",
        "Payroll Tax Act 2007 (Vic) Sch 2 Pt 2 cll 1A to 6 (authorised version 041, 1 May 2026); Payroll Tax Act 1971 (Qld) ss 10, 17 to 21 and 43C to 43F (current as at 22 October 2026); Pay-roll Tax Assessment Act 2002 (WA) ss 8, 11, 12 and 15 (04-d0-03) and Pay-roll Tax Act 2002 (WA) s 5 (00-d0-02); Payroll Tax Act 2009 (SA) Sch 2 cll 2, 5 and 6 (version 31.3.2026); Payroll Tax Act 2008 (Tas) Sch 1 cl 4 and Sch 2 cll 2 and 3; Payroll Tax Act 2011 (ACT) Sch 2 Pt 2.1 (R20) with DI2026-151 s 5(b) and (d); Payroll Tax Act 2009 (NT) s 7A and Sch 2 cll 5 to 7 (as in force at 1 July 2026); Payroll Tax Act 2007 (NSW) Sch 1 cll 1, 4 and 5, Sch 2 cll 2, 3 and 3B to 3D and s 83 (AustLII consolidation as at 22 October 2026, read 27 November 2026; legislation.nsw.gov.au served a challenge) with Revenue NSW's 'Payroll tax thresholds and rates' (last updated 1 July 2026) and 'Calculate and pay your monthly payroll tax return' (last updated 26 October 2026)",
    ),
    evidence: evidence(
        "Each Act's monthly provisions at its official legislation site; QRO 'Payroll tax deductions' (its actual and fixed periodic deduction examples)",
        "QRO's actual periodic deduction on $158,521 ($101,163) and fixed periodic deduction on $387,524 of $1,500,000 ($27,373); cases worked by hand from each Act",
        "2026-07-01",
        "2026-11-26",
    ),
    required: &[fields! {
        jurisdiction: "nsw, vic, qld, wa, sa, tas, act or nt; in nsw the actual-wages method of Sch 2 cll 2 and 3 only, as the estimated method of cll 3B to 3D is not worked",
        month: "YYYY-MM, a month of 2026-27 from 2026-07 to 2027-06; 2027-06 is refused in Queensland",
        taxable_wages: "AUD, the employer's taxable wages in the jurisdiction paid or payable in the month, after that jurisdiction's exemptions",
        interstate_wages: "AUD, the employer's wages taxable in other Australian jurisdictions paid or payable in the month",
        estimated_taxable_wages: "AUD, more than nil: the employer's estimate of its taxable wages in the jurisdiction for the year, by which Victoria, Queensland, South Australia and the ACT share the deduction and Victoria phases it out",
        estimated_interstate_wages: "AUD, the employer's estimate of its interstate wages for the year; in Western Australia more than nil makes it an interstate non-group employer, and in Tasmania more than nil is refused",
        group_member: "boolean, true when the employer is a member of a group for payroll tax; true is refused",
        employed_all_year: "boolean, true when the employer paid or was liable to pay wages on every day of the financial year; false is refused",
    }],
    optional: &[fields! {
        regional_employer: "boolean, for Victoria and Queensland only and then required: true when the employer is a regional employer (Payroll Tax Act 2007 (Vic) s 3A; in Queensland, s 10A, true is refused)",
        previous_interstate_wage_payer: "boolean, for Queensland only when interstate_wages is nil and then required: true when the employer paid interstate wages in this or the last financial year and intends to resume (Payroll Tax Act 1971 (Qld) s 20(3)), which takes the fixed periodic deduction",
        stated_deduction: "AUD, required for the Northern Territory (the deductible amount determined in the manner the Commissioner approves, at most $208,333.33) and for an interstate non-group employer in Western Australia (the deduction the Commissioner nominated, nil if none, at most the month's taxable wages); optional in Queensland (the commissioner's s 21 determination), South Australia (the amount in the employer's notice or the Commissioner's determination, at most $50,000) and, for a month with interstate wages, Victoria (at most the cl 5(1) amount) and the ACT (at most $145,833.33), where it replaces the formula amount",
        stated_primary_threshold: "AUD, for Queensland only and optional: the primary periodic threshold the commissioner determined for the month (Payroll Tax Act 1971 (Qld) s 43E(1)(a)), which replaces the formula amount",
        stated_additional_threshold: "AUD, for Queensland only and optional: the additional periodic threshold the commissioner determined for the month (s 43E(1)(b)), which replaces the formula amount",
    }],
    // The QRO's actual periodic deduction example: $158,521 of monthly wages.
    examples: fields! {
        year: Text("2026-27"),
        jurisdiction: Text("qld"),
        month: Text("2026-07"),
        taxable_wages: Text("158521.00"),
        interstate_wages: Text("0.00"),
        estimated_taxable_wages: Text("1902252.00"),
        estimated_interstate_wages: Text("0.00"),
        regional_employer: Flag(false),
        previous_interstate_wage_payer: Flag(false),
        group_member: Flag(false),
        employed_all_year: Flag(true),
    },
};
pub(crate) static QUARTERLY_SG: Worksheet = Worksheet {
    kind: "quarterly_sg",
    periods: Fixed(&["2025-26"]),
    review: (
        "2026-09-10",
        "Super guarantee, tables 21 and 24, 2025-26 rows",
    ),
    evidence: evidence(
        "superannuation-instant-reference-rates-thresholds-and-checklists",
        "18-600, 18-620",
        "2026-06-30",
        "2026-09-15",
    ),
    required: &[fields! {
        ordinary_time_earnings: "AUD",
        qualifying_contributions: "AUD",
        quarter: "integer from 1 to 4",
    }],
    optional: &[],
    examples: fields! {
        ordinary_time_earnings: Text("80000.00"),
        qualifying_contributions: Text("2000.00"),
        quarter: Whole(1),
    },
};
pub(crate) static NOTICE_PERIOD: Worksheet = Worksheet {
    kind: "notice_period",
    // Each year's rates were read at the ATO, the Commissioner's
    // instruments and PCG 2023/1 on 22 November 2026; 2027-28 has no cents
    // per kilometre rate yet.
    // The financial year holding the notice day, from 27 March 2021, when
    // s 117(4) began (Act No. 25, 2021), to 30 June 2027; the Act's text
    // was read on 24 November 2026.
    periods: Fixed(YEARS_2020_TO_2027),
    review: (
        "2026-11-24",
        "Fair Work Act 2009 ss 18, 22, 117, 118 and 123, compilation 73 (C2026C00355, 7 July 2026), with endnote 4's amendment history; Fair Work Amendment (Supporting Australia's Jobs and Economic Recovery) Act 2021 (No. 25, 2021) s 2 and Schedule 1 item 19, as made, and the transitional Schedule 1 Part 10 clause 46(9) it inserts in the Fair Work Act; Acts Interpretation Act 1901 s 2G",
    ),
    evidence: evidence(
        "Fair Work Ombudsman: 'Dismissal', 'Notice of termination and redundancy pay' and 'Who doesn't get notice'",
        "Gunter (5 months, 1 week from the day after notice) and Joan (5 years and 3 months with unpaid parental leave, 4 weeks)",
        "2026-11-24",
        "2026-11-24",
    ),
    required: &[fields! {
        notice_date: "YYYY-MM-DD in the year given, from 2021-03-27: the day the employer gives the written notice (s 117(1))",
        service_start: "YYYY-MM-DD, on or before notice_date: the first day of continuous service with the employer, earlier service with a first employer included where s 22(5) counts it",
        excluded_days: "whole number from 0 to 36,500, fewer than the days from service_start to notice_date: the days that do not count towards continuous service for notice (unauthorised absence and prescribed periods, s 22(4); casual employment with the employer, s 117(4)), as the operator has established them; unpaid leave counts. The worksheet takes them off the end of the period",
        date_of_birth: "YYYY-MM-DD, before service_start: the employee's, for s 117(3)(b)",
        exclusion: "none, specified_period (s 123(1)(a)), serious_misconduct (s 123(1)(b)), casual (s 123(1)(c)), training_arrangement (s 123(1)(d), not an apprentice), prescribed_division (s 123(1)(e)), daily_hire_building (s 123(3)(b)), daily_hire_meat (s 123(3)(c)), weekly_hire_meat_seasonal (s 123(3)(d)) or prescribed_notice (s 123(3)(e)): the exclusion the operator has established",
    }],
    optional: &[fields! {
        to_avoid_division: "boolean, with exclusion specified_period only, and then required: a substantial reason for employing the employee for a specified period, task or season was to avoid the Division (s 123(2)); true keeps the notice",
        full_rate_of_pay: "AUD an hour, with weekly_hours or not at all: the employee's full rate of pay (s 18: with incentive payments and bonuses, loadings, monetary allowances, overtime and penalty rates and other separately identifiable amounts) as the operator has worked it out",
        weekly_hours: "hours above 0 to 168, to at most 2 decimal places, with full_rate_of_pay or not at all: the hours the employee would have worked in each week of the notice period, taken as the same each week",
    }],
    // The ATO's Christina example for repayment income; the split of her
    // investment loss, fringe benefits and super contributions, her target
    // foreign income and her assessable income are fabricated.
    // The Library's Neil Swan (Tax Examples ¶2-280): the days, his
    // birthday, the turnover 2 years back and the net value are fabricated.
    // Keisha, the ATO's fixed rate method example: 843 hours in 2025-26.
    // Her actual expenses are fabricated.
    // The Fair Work Ombudsman's Joan: 5 years and 3 months with unpaid
    // parental leave, 4 weeks.
    examples: fields! {
        year: Text("2026-27"),
        notice_date: Text("2026-08-01"),
        service_start: Text("2021-05-01"),
        excluded_days: Whole(0),
        date_of_birth: Text("1991-01-01"),
        exclusion: Text("none"),
    },
};
pub(crate) static LONG_SERVICE_LEAVE: Worksheet = Worksheet {
    kind: "long_service_leave",
    // The financial year holding the last day, from 1 July 2020 (and each
    // Act's text as read on 24 November 2026) to 30 June 2027.
    periods: Fixed(YEARS_2020_TO_2027),
    review: (
        "2026-11-24",
        "Long Service Leave Act 1955 (NSW) s 4(2)(a) and (a3), in force from 25 March 2021 and from 1 July 2025 (legislation.nsw.gov.au's text in the Internet Archive's captures of 1 February 2022 and 16 December 2025), with NSW Industrial Relations' long service leave page and short guide (February 2026); Long Service Leave Act 2018 (Vic), authorised version 006, ss 6, 9 and 10; Industrial Relations Act 2016 (Qld) s 95, as amended by Act No. 19 of 2020 s 134 (assent 22 June 2020); Long Service Leave Act 1958 (WA) s 8, as amended by Act No. 30 of 2021 (from 20 June 2022); Long Service Leave Act 1987 (SA) s 5, version of 1 July 2017; Long Service Leave Act 1976 (Tas) ss 8, 9 and Schedule 3; Long Service Leave Act 1976 (ACT) R29 ss 3, 4, 11A and 11C, against R28, with WorkSafe ACT's calculation guidelines; Long Service Leave Act 1981 (NT) ss 8 and 10, as in force at 14 October 2015",
    ),
    evidence: evidence(
        "Regulator long service leave guides: NSW Industrial Relations, WorkSafe ACT, Business Queensland, WorkSafe Tasmania, SafeWork SA, Wageline WA",
        "NSW Industrial Relations' Dean; WorkSafe ACT's 7 years at $560; Business Queensland's 18 years, 3 months and 16 days; WorkSafe Tasmania's examples 1 and 2; SafeWork SA's Aisha, Ajay and Liam; Wageline's Lee and Anastasia",
        "2026-11-19",
        "2026-11-24",
    ),
    required: &[fields! {
        jurisdiction: "nsw, vic, qld, wa, sa, tas, act or nt: the state or territory whose general long service leave Act applies",
        start: "YYYY-MM-DD from 1990-06-23: the first day of continuous service with the employer",
        end: "YYYY-MM-DD in the year given, on or after start: the last day of employment, or the day to work the leave out at while still employed",
        excluded_days: "whole number from 0 to 36,500, fewer than the days from start to end: the days the Act says do not count as service but do not break it, as the operator has established them; the worksheet takes them off the end of the period",
        leave_taken: "weeks from 0 to 1,000, to at most 4 decimal places: long service leave already taken or paid that the Act deducts from this entitlement; leave in advance is not covered",
        status: "employed or ends: whether the employee is still employed at end or employment ends on it",
        weekly_pay: "AUD, no more than 1,000,000: the ordinary pay for a week as the Act defines it, already averaged where the Act averages hours or pay",
    }],
    optional: &[fields! {
        reason: "with status ends only and then required: resign, pressing (illness, incapacity, or a domestic or other pressing necessity), no_notice (resignation without the notice the contract requires), retire (at or after the retiring age), redundancy (or another dismissal not about conduct, capacity or performance), illness_dismissal, performance (dismissal for conduct, capacity or performance short of the misconduct below), unfair_dismissal (a dismissal found unfair: qld only, s 95(4)(c)(iii); elsewhere give the employer's reason), misconduct (serious misconduct; serious and wilful in nsw, sa, tas and act), fixed_term or death",
        hours_per_week: "decimal above 0 to 168, to at most 2 decimal places: the ordinary hours a week as the Act measures them, which gives hours, the weeks left times it rounded half up to 2 places, for a leave-provisions line with leave long_service",
    }],
    // Fabricated: an annual leave line, and vested and unvested long service
    // leave lines.
    // NSW Industrial Relations' redundancy after 12 years and 6 months.
    examples: fields! {
        year: Text("2026-27"),
        jurisdiction: Text("nsw"),
        start: Text("2014-02-01"),
        end: Text("2026-07-31"),
        excluded_days: Whole(0),
        leave_taken: Text("0"),
        status: Text("ends"),
        reason: Text("redundancy"),
        weekly_pay: Text("1500.00"),
    },
};
pub(crate) static LEAVE_PROVISIONS: Worksheet = Worksheet {
    kind: "leave_provisions",
    periods: Fixed(YEARS_2020_TO_2027),
    review: (
        "2026-11-23",
        "AASB 119 compilations of December 2022 (COMPdec22_01-23, no. 5, and COMPdec22_07-26, F2026C01064) with their tables of standards and amendments, paras 3, 8, 9, 10, 11, 13, 15 to 18, 26, 57, 67, 68, 70, 72, 75 to 87, 113 to 119 and 153 to 157; AASB 2018-2, AASB 2021-7 and AASB 2022-9; AASB 101 compilations of December 2022 (COMPdec22_01-24, no. 6, and ACOMPdec22_01-23), December 2021, March 2020 and May 2019, paras 69, 70, 72A, 72B, 75A and 139U to 139W with the table of amendments; AASB 2020-1, AASB 2020-6 and AASB 2022-6",
    ),
    evidence: NO_EVIDENCE,
    required: &[fields! {
        lines: "list of 1 to 500 objects, each {label, leave, hours, hourly_rate, probability, settled_within_12_months} and, when settled_within_12_months is false, {years_to_settlement, salary_growth, discount_rate, can_defer_settlement}: leave is annual or long_service; hours the unused entitlement accumulated at the reporting date (AASB 119 paras 13(a) and 15); hourly_rate in AUD: on a short-term line the rate the entity expects to pay for the leave (para 16), on a long-term line the rate at the reporting date before future salary growth, which salary_growth projects (para 87(b)); probability from 0 to 1 that the entitlement vests and is paid (paras 15 and 72); settled_within_12_months whether the benefit the line belongs to is expected to be settled wholly before 12 months after the reporting date (para 8): the part of a benefit that is not, due within 12 months, is false; years_to_settlement a whole number from 1 to 50 (the part of a long-term benefit due within 12 months takes 1, the nearest whole year); salary_growth and discount_rate decimal fractions from 0 to 1 a year (paras 83 to 87); can_defer_settlement whether the entity has the right at the reporting date to defer settlement for at least 12 months (AASB 101 para 69(d)): for a period beginning before 1 January 2024 only an unconditional right counts (the earlier para 69(d)), and from 1 January 2024 a right with substance that exists at the reporting date (paras 72A and 75A, AASB 2020-1 and AASB 2022-6), so for every period ending in 2020-21 to 2023-24, and a 2024-25 period ending before 31 December 2024, a conditional right is false unless AASB 2020-1 and AASB 2022-6 were applied early",
        defined_benefit_plan: "boolean: the obligation includes a defined benefit plan or other post-employment benefit (AASB 119 paras 26 to 152); true is refused",
        plan_assets: "boolean: assets fund the long-term benefits or a reimbursement right exists (paras 113 to 119 and 155); true is refused",
    }],
    optional: &[],
    examples: fields! {
        year: Text("2025-26"),
        lines: Json(r#"[{"label": "Annual leave", "leave": "annual", "hours": "152.00", "hourly_rate": "45.50", "probability": "1", "settled_within_12_months": true}, {"label": "Long service leave, vested", "leave": "long_service", "hours": "400.00", "hourly_rate": "52.00", "probability": "1", "settled_within_12_months": false, "years_to_settlement": 2, "salary_growth": "0.03", "discount_rate": "0.045", "can_defer_settlement": false}, {"label": "Long service leave, unvested", "leave": "long_service", "hours": "120.00", "hourly_rate": "38.00", "probability": "0.4", "settled_within_12_months": false, "years_to_settlement": 5, "salary_growth": "0.035", "discount_rate": "0.0425", "can_defer_settlement": true}]"#),
        defined_benefit_plan: Flag(false),
        plan_assets: Flag(false),
    },
};
