// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use super::super::Example::{Flag, Json, Text};
use super::Periods::Fixed;
use super::{NO_EVIDENCE, Worksheet, evidence};

pub(crate) static AML_CDD_REVIEW: Worksheet = Worksheet {
    kind: "aml_cdd_review",
    // The year of the registration, possession or attachment, or
    // agreement: the fees are unchanged since 1 August 2018 and the law
    // read is in force from 14 October 2024 (PPSA), and the Corporations
    // Act's ss 9 and 588FL to 588FN read the same from 1 July 2025 with no
    // enacted amendment; critical times are taken within the same years.
    periods: Fixed(&["2026-27"]),
    review: (
        "2026-12-15",
        "Anti-Money Laundering and Counter-Terrorism Financing Act 2006 ss 5, 11, 26C, 28, 30, 31 and 32, compilation 64 (C2026C00520, 27 November 2026, incorporating Act No. 106 of 2026 Sch 3 items 1 to 13); Anti-Money Laundering and Counter-Terrorism Financing Rules 2025 ss 5-2, 6-7(1)-(1C), 6-8, 6-16 and 6-20 to 6-24, compilation 1 (31 March 2026); AUSTRAC Step 2: Identify and assess your risks (country risk Basel AML Index bands and FATF/sanctions overrides); AUSTRAC Accountant program starter kit: Step 2 - Use your accounting program; AUSTRAC Determining ownership and control structures; AUSTRAC Reviewing and updating customers' ML/TF risk and KYC information (29 October 2026)",
    ),
    // No Library volume covers the PPSR; the Acts themselves were read.
    evidence: evidence(
        "AML/CTF Act 2006 compilation 64 (C2026C00520) and Act No. 106 of 2026 Sch 3; AML/CTF Rules 2025 compilation 1; AUSTRAC Step 2 country risk and Accountant program starter kit",
        "AUSTRAC Country A (Basel 5.75 medium), Country B (Basel 5.25 + override high), 25% indirect ownership chain, statutory ECDD (including pre/post-27 November 2026 s 32(c) commencement) and starter-kit vs statutory cadence",
        "2026-11-27",
        "2026-12-15",
    ),
    required: &[fields! {
        question: "country_risk (Basel AML Index band and FATF/sanctions override), beneficial_ownership (25% indirect chain and s 11 control test) or cdd_review (statutory CDD tier, ECDD/SoW-SoF/immediate triggers and periodic review cadence)",
    }],
    optional: &[fields! {
        basel_aml_score: "decimal string 0.00 to 10.00 (at most 2 decimal places), country_risk only and required: the jurisdiction's Basel AML Index score",
        fatf_call_for_action: "boolean, country_risk only and required: true if the jurisdiction is on the FATF Call-for-Action list (blacklist; statutory ECDD under s 32(d))",
        fatf_increased_monitoring: "boolean, country_risk only and required: true if the jurisdiction is on the FATF increased monitoring list (grey list; AUSTRAC guidance high-risk override)",
        australian_sanctioned_jurisdiction: "boolean, country_risk only and required: true if the jurisdiction is subject to an Australian sanctions regime (country/regime sanctions only, never individual screening)",
        entity_kind: "beneficial_ownership only and required: body_corporate or non_body_corporate (AML/CTF Act 2006 s 11(1) vs s 11(2))",
        customer_exemption: "beneficial_ownership only and required: none, listed_public_company (Rules s 6-7(1), body_corporate only), government_body (Rules s 6-7(1A)), controlled_by_listed_or_government (Rules s 6-7(1B)) or owned_through_listed_or_government_only (Rules s 6-7(1C))",
        ownership_chains: "JSON list of up to 16 chains, beneficial_ownership only and required: each chain is a list of 1 to 8 percentage strings (>0 to 100, at most 4 decimal places) from one natural person down to the customer",
        board_control: "boolean, beneficial_ownership only and required: capacity to control board or governing body composition (s 11(1)(c) or s 11(2)(a))",
        financial_operating_policy_control: "boolean, beneficial_ownership only and required: capacity to determine financial and operating policy decisions (s 11(1)(d) or s 11(2)(b))",
        voting_power_over_50: "boolean, beneficial_ownership with entity_kind body_corporate only and required: capacity to cast or control more than 50% of votes (s 11(1)(a))",
        issued_share_capital_over_50: "boolean, beneficial_ownership with entity_kind body_corporate only and required: directly or indirectly holds more than 50% of qualifying issued share capital (s 11(1)(b))",
        last_cdd_date: "YYYY-MM-DD in 2026-07-01 to 2027-06-30, cdd_review only and required: date of initial CDD or the last periodic review",
        service_commencement_date: "YYYY-MM-DD on or before 2027-06-30, cdd_review only, optional unless acting_representative_foreign_pep is true: date the reporting entity commenced providing the designated service; Act No. 106 of 2026 Sch 3 items 5 and 6 removed persons acting on behalf of the customer from s 32(c) only for designated services commenced on or after 27 November 2026",
        customer_risk: "cdd_review only and required: low, medium or high (customer ML/TF risk rating under ss 28(3)(b) and 30(1))",
        simplified_cdd_policy_in_place: "boolean, cdd_review only and required: true if the reporting entity's AML/CTF policies deal with simplified CDD measures (s 31(c) and Rules s 6-16)",
        pep_status: "cdd_review only and required: none, foreign, domestic or international_organisation (for the customer, a beneficial owner or a person on whose behalf the service is received; Rules ss 6-23 and 6-24)",
        acting_representative_foreign_pep: "boolean, cdd_review only and required: true if a person acting on behalf of the customer is a foreign PEP (requires service_commencement_date when true; triggers ECDD under s 32(c) only for designated services commenced before 27 November 2026 under Act No. 106 of 2026 Sch 3 items 5 and 6, and never triggers Rules ss 6-23 or 6-24)",
        smr_continue_relationship: "boolean, cdd_review only and required: true if a suspicious matter reporting obligation arose and designated services continue (s 32(b))",
        unusual_smr_behaviour: "boolean, cdd_review only and required: true if unusual transactions or behaviours may give rise to a suspicious matter reporting obligation even before an obligation arises or continuation is decided (s 30(2)(b)(ii))",
        fatf_call_for_action_jurisdiction: "boolean, cdd_review only and required: true if the customer, beneficial owner or acting/behalf person is present or formed in a FATF Call-for-Action jurisdiction (s 32(d))",
        nested_services_relationship: "boolean, cdd_review only and required: true if the designated service is provided as part of a nested services relationship (s 32(e))",
        unusual_service_request: "boolean, cdd_review only and required: true if the requested service has no apparent economic or legal purpose or involves unusually complex, large or patterned transactions (s 32(f) and Rules s 6-20)",
        virtual_asset_physical_currency: "boolean, cdd_review only and required: true if physical currency is deposited or received in an item 50A virtual asset service (s 32(f) and Rules s 6-22)",
        kyc_veracity_doubt: "boolean, cdd_review only and required: true if there are reasonable grounds for the reporting entity to doubt the adequacy or veracity of previously collected KYC information (s 30(2)(c)(i), as amended by Act No. 106 of 2026 Sch 3 item 3)",
        significant_risk_change: "boolean, cdd_review only and required: true if there is a significant change to the s 28(4) risk matters (s 30(2)(b)(i))",
        new_pep_status_change: "boolean, cdd_review only and required: true if the PEP status was newly acquired during the ongoing relationship (Rules s 6-24(1))",
        cadence_basis: "cdd_review only and required: austrac_accountant_starter_kit (12/24/36-month guidance defaults), custom_policy (requires policy_review_months) or statutory_only (no fixed interval)",
        policy_review_months: "integer 1 to 60, cdd_review with cadence_basis custom_policy only and required: periodic review interval set by the reporting entity's AML/CTF policies",
    }],
    // TR 97/17 example 1.1 (paras 49 to 52): an end of financial year
    // function on the employer's premises, valued per head.
    // The Library's birthday flowers (Tax Examples, FBT, 3-060): an $80
    // bouquet on the employee's birthday, a property benefit.
    // Constructed: consumer goods described by serial number, registered
    // on 2 March 2026 with no end date asked for.
    examples: fields! {
        question: Text("country_risk"),
        basel_aml_score: Text("5.75"),
        fatf_call_for_action: Flag(false),
        fatf_increased_monitoring: Flag(false),
        australian_sanctioned_jurisdiction: Flag(false),
    },
};
pub(crate) static ATO_INTEREST_PENALTIES: Worksheet = Worksheet {
    kind: "ato_interest_penalties",
    // The question's end date. GIC days run back to 1 July 1999 and SIC
    // days to 1 April 2005; the penalty unit holds at $364 until the next
    // indexation day, 1 July 2029 (Crimes Act s 4AA(3)); GIC days after
    // 31 March 2027 need an assumed rate.
    periods: Fixed(&[
        "2020-21", "2021-22", "2022-23", "2023-24", "2024-25", "2025-26", "2026-27", "2027-28",
    ]),
    review: (
        "2026-11-22",
        "TAA 1953 ss 8AAC and 8AAD and Sch 1 ss 280-100, 280-105, 284-75, 284-80, 284-85, 284-90, 284-220, 284-224, 284-225, 286-75, 286-80 and 298-20, ITAA 1997 s 5-15 and Crimes Act 1914 s 4AA at the ATO's legal database; Taxation (Interest on Overpayments and Early Payments) Act 1983 ss 3, 3C, 8A to 8C, 9, 10, 12D and 12E (compilation 58, 14 October 2024, at the Federal Register of Legislation, and the ATO's legal database); the ATO's 'General interest charge (GIC) rates' and 'Shortfall interest charge (SIC) rates' (quarterly tables updated 7 December 2026), 'Credit interest rates and calculation' (QC58284, 19 June 2026), 'Penalty units' (QC71196, 26 June 2026) and 'Significant global entities - penalties' (1 July 2026); PS LA 2006/8, PS LA 2011/19 paras 15 to 30, PS LA 2011/23 para 4, PS LA 2012/5 paras 95 to 137, MT 2008/2 paras 33 and 55 to 63 and MT 2012/3 paras 35 and 88 to 89",
    ),
    evidence: NO_EVIDENCE,
    required: &[fields! {
        question: "gic, sic, failure_to_lodge, statement_penalty, early_payment_interest or overpayment_interest; remission and scheme_penalty are refused",
    }],
    optional: &[fields! {
        amount: "AUD: gic, the unpaid amount; sic, the additional income tax from the amendment; early_payment_interest, the payment (no more than the amount due)",
        due_date: "YYYY-MM-DD: gic, the day the amount was due, the first day of GIC (ITAA 1997 s 5-15); sic, the day the first assessment's tax was due (or the earlier amended assessment's for a reinstated liability, s 280-100(3)); failure_to_lodge, the day the document was due (the deferred day if deferred); early_payment_interest, the day the amount is due and payable",
        to: "YYYY-MM-DD, gic only and required: the last day of GIC, the day before payment in full or an as-at day",
        payments: "gic: optional list of objects with date (YYYY-MM-DD, from due_date to to) and amount (AUD), each applied before that day's charge; overpayment_interest: required list of objects with paid_on and amount, each instalment of the relevant tax paid",
        assumed_annual_rate: "percentage above 0 and at most 100, gic only: the annual rate for days after 31 March 2027, the last published quarter; without it such days are refused",
        notice_date: "YYYY-MM-DD, sic only and required: the day the Commissioner gave notice of the amended assessment; SIC runs to the day before",
        given_on: "YYYY-MM-DD, failure_to_lodge only and required: the day the document was given, or an as-at day for one not yet given (s 286-80(6))",
        size: "failure_to_lodge only and required: small, medium (x2, s 286-80(3)), large (x5, s 286-80(4)) or significant_global (x500, s 286-80(4A) or (4C)), as established",
        statement_date: "YYYY-MM-DD, statement_penalty only and required: the day the statement was made; it sets the penalty unit for a statement with no shortfall amount",
        significant_global_entity: "boolean, statement_penalty only and required: true when s 284-90(1A) doubles the base penalty amount, as established",
        trust_or_partnership: "boolean, statement_penalty only: true for a trust or partnership, whose not reasonably arguable positions (items 5 and 6) are refused",
        other_disclosed_before_examination: "AUD, statement_penalty with a part with a shortfall_amount disclosed before_examination only, and then required (0.00 when none): the shortfall amounts for the same accounting period disclosed before an examination in other statements, added to these parts' for s 284-225(3) (MT 2012/3 para 35)",
        income_tax_payable: "AUD, statement_penalty with a not_reasonably_arguable part only, and then required: the income tax payable for the year on the basis of the return (s 284-90(3)(a))",
        parts: "list of 1 to 100 objects, statement_penalty only and required: the matters in one statement for one accounting period, whose before-examination disclosures are added for s 284-225(3) (a statement for another period is its own question), one matter each, with shortfall_amount (AUD, or null for a false or misleading statement with no shortfall amount), behaviour (intentional_disregard, recklessness, failure_to_take_reasonable_care or reasonable_care) and optionally not_reasonably_arguable (boolean), accepted_way_amount (AUD, the part of the shortfall from treating the law in an accepted way, s 284-224), increase (boolean, a s 284-220 ground) and disclosure (none, before_examination or during_examination, the latter for one that saved significant time or resources, s 284-225)",
        liability: "early_payment_interest only and required: income_tax, shortfall_interest_charge, compulsory_study_loan_repayment or fs_assessment_debt (Overpayments Act s 8A(1)(a))",
        paid_on: "YYYY-MM-DD, early_payment_interest only and required: the day the payment was made",
        full_self_assessment: "boolean, early_payment_interest only and required: true for a full self-assessment taxpayer (ITAA 1936 s 6(1)), such as a company",
        notice_issued: "YYYY-MM-DD: early_payment_interest when full_self_assessment is false, and then required, the day the notice of the amount was issued; overpayment_interest, required, the day the notice of the assessment, determination or decision the decision was made about was issued (s 10(1)(a)(i))",
        refunded: "AUD, overpayment_interest only and required: the one amount refunded or applied as a result of the decision, attributed to the payments in reverse order, no more than the payments (a later refund of the same payments is not worked)",
        refunded_on: "YYYY-MM-DD, overpayment_interest only and required: the day it was refunded or applied",
        relevant_tax: "boolean, overpayment_interest only and required: true when the amount paid is relevant tax (Overpayments Act s 3C); false is refused",
        decision_to_which_act_applies: "boolean, overpayment_interest only and required: true when the overpayment results from a decision to which the Act applies (s 3(1)); false is refused",
    }],
    // The site's GIC payment plan oracle, hand-worked: $1,000 due 1 October
    // 2026, 2 instalments of $336.56 and a final $336.56 on 1 December.
    examples: fields! {
        question: Text("gic"),
        year: Text("2026-27"),
        amount: Text("1000.00"),
        due_date: Text("2026-10-01"),
        to: Text("2026-11-30"),
        payments: Json(r#"[{"date": "2026-10-01", "amount": "336.56"}, {"date": "2026-11-01", "amount": "336.56"}]"#),
    },
};
pub(crate) static OBJECTION_DEADLINE: Worksheet = Worksheet {
    kind: "objection_deadline",
    periods: Fixed(&["2026-27"]),
    review: (
        "2026-11-26",
        "TAA 1953 s 14ZW(1)(aa), (aaa) and (c), (1B), (1BA), (1C), (2) and (3) (compilation no. 227); ITAA 1936 s 170(1) items 1, 2, 3 and 3A (compilation no. 193); Acts Interpretation Act 1901 ss 2G and 36 (compilation no. 39); the site's objectionDeadline and its 8 cases",
    ),
    evidence: NO_EVIDENCE,
    required: &[fields! {
        decision: "assessment, amended_assessment, fbt_assessment, amended_fbt_assessment or other: the decision objected to; other is a decision for which s 14ZW sets no other period (paragraph (1)(c))",
        notice_date: "YYYY-MM-DD: the day notice of the decision, the amended assessment's if amended, was given or served",
    }],
    optional: &[fields! {
        s170_item: "1, 2, 3, 3A or none, required for an income tax assessment and refused otherwise: the item of the ITAA 1936 s 170(1) table that applies to the assessment, as established",
        original_notice_date: "YYYY-MM-DD, required for an amended assessment and refused otherwise: the day notice of the assessment this one amends was served (s 14ZW(1B)(c) and (1BA)(c)); not after notice_date",
        amended_before: "boolean, required for an amended assessment and refused otherwise: the assessment this one amends had itself been amended, so this is a later amendment",
        first_notice_date: "YYYY-MM-DD, required under subsection (1B) where amended_before is true and refused otherwise: the day notice of the first assessment for the year was served (s 14ZW(1C)); not after original_notice_date",
        holidays: "list of at most 100 YYYY-MM-DD dates: public holidays where the objection is lodged, or days the office is closed all day (AIA s 36(3)); default none",
    }],
    // The site's example: notice given on 18 November 2026.
    examples: fields! {
        year: Text("2026-27"),
        decision: Text("assessment"),
        notice_date: Text("2026-11-18"),
        s170_item: Text("1"),
    },
};
pub(crate) static ENDORSEMENT_REVIEW: Worksheet = Worksheet {
    kind: "endorsement_review",
    // The provisions as read on 24 November 2026.
    periods: Fixed(&["2026-27"]),
    review: (
        "2026-11-24",
        "ITAA 1997 ss 30-15 item 1, 30-125, 30-130, 30-228, 50-5, 50-47, 50-50, 50-52 and 50-110 and TAA 1953 Sch 1 ss 426-45 and 426-55 on the ATO's legal database; ATO worksheets NAT 74110-02.2021, NAT 11685-02.2021 and NAT 11686-02.2021",
    ),
    evidence: evidence(
        "ATO endorsement review worksheets NAT 74110, NAT 11685 and NAT 11686",
        "every question and its outcome",
        "2021-05-03",
        "2026-11-24",
    ),
    required: &[fields! {
        worksheet: "income_tax_exempt_charity (NAT 74110), dgr_whole (Worksheet 1, NAT 11685) or dgr_fund (Worksheet 2, NAT 11686)",
        answers: "object of booleans, the worksheet's yes or no answers: income_tax_exempt_charity {abn_current, registered_charity, meets_a_test, meets_both_conditions}; dgr_whole {abn_current, within_category, winding_up_clause (true too for an entity established by an Act that does not provide for its winding up, s 30-125(1)(c)), in_australia, receipts_correct}; dgr_fund {abn_current, within_category, gift_fund_maintained, in_australia, receipts_correct}",
    }],
    optional: &[],
    examples: fields! {
        worksheet: Text("dgr_whole"),
        answers: Json(r#"{"abn_current": true, "within_category": true, "winding_up_clause": true, "in_australia": true, "receipts_correct": true}"#),
    },
};
