// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use super::super::Example::{Flag, Json, Text, Whole};
use super::super::historical::{FBT_ARMS_LENGTH_PRICE, FBT_IN_HOUSE_REDUCTION, FBT_LOWEST_PRICE};
use super::super::{FBT_HOUSING_INDEXATION, keys};
use super::Periods::{Fixed, FromTable};
use super::{FBT_2026_TO_2027, NO_EVIDENCE, Worksheet};

pub(crate) static FBT_DEBT_WAIVER: Worksheet = Worksheet {
    kind: "fbt_debt_waiver",
    // No published rate; the years are those the ATO's return
    // instructions and guide were read for.
    periods: Fixed(FBT_2026_TO_2027),
    review: (
        "2026-11-15",
        "FBTAA ss 14 and 15, compilation 97 (1 July 2026); Fringe benefits tax - a guide for employers, 8.1 and 8.2; FBT return 2026 instructions, item 23D and example 9; Loan and debt waiver fringe benefits",
    ),
    evidence: [
        "ATO FBT return 2026 instructions, item 23",
        "item 23D, example 9",
        "2026-04-01",
        "2026-11-15",
    ],
    required: &[fields! {
        amount_waived: "AUD, the amounts whose payment or repayment the employer or an associate waived in the FBT year for the employee or an associate, principal and interest together (FBTAA ss 14 and 15); not a genuine bad debt written off for reasons unrelated to the employment",
    }],
    optional: &[],
    examples: fields! {
        amount_waived: Text("500.00"),
    },
};
pub(crate) static FBT_EXPENSE_PAYMENT: Worksheet = Worksheet {
    kind: "fbt_expense_payment",
    periods: Fixed(FBT_2026_TO_2027),
    review: (
        "2026-11-16",
        "FBTAA ss 20, 22A, 23, 24, 48, 49 and 62 and s 136(1), providers portion and recipients portion, compilation 97 (1 July 2026); Fringe benefits tax - a guide for employers, 9.2 to 9.4 and their examples, 17.3, 18.4 and its example and 19.5; FBT return 2026 instructions, item 23E and example 10",
    ),
    evidence: [
        "tax-examples-fringe-benefits-tax-fbt",
        "3-240, 3-340",
        "2026-06-30",
        "2026-11-15",
    ],
    required: &[fields! {
        method: "external, in_house_salary_packaging, in_house_trade_price, in_house_public_price, in_house_produced_other, in_house_acquired, in_house_other, in_house_residual_salary_packaging, in_house_residual_public_price or in_house_residual_other",
        recipients_expenditure: "AUD, the expenditure the recipient incurred that the payment or reimbursement relates to (FBTAA s 136(1), recipients expenditure)",
        amount_paid: "AUD, the employer's or an associate's payment to a third party discharging the recipient's obligation (FBTAA s 20(a)), or its reimbursement of the recipient (s 20(b)), at most recipients_expenditure",
        employee_contribution: "AUD, the recipient's contribution: what the recipient or employee paid the provider or employer for the benefit (FBTAA s 136(1)), which arises only for a payment under s 20(a); 0.00 for a reimbursement",
    }],
    optional: &[fields! {
        income_use: "decimal fraction from 0 to 1, external only and required there: the share of recipients_expenditure that would have been a once-only income tax deduction to the employee had they incurred and paid it unreimbursed (FBTAA s 24(1)(b)(ii), the gross deduction); 0 for an associate or private expenditure",
        recipients_portion_deduction: "AUD, external only and required there: the once-only deduction allowable to the employee for the expenditure they bore themselves (FBTAA s 24(1)(ba), RD), at most the recipient's portion, recipients_expenditure less amount_paid net of employee_contribution; 0.00 when they bore none",
        lowest_price: "AUD, in_house_trade_price, in_house_public_price and in_house_residual_public_price only and required there: for the property methods, as for fbt-property (FBTAA s 42(1)(a)); for in_house_residual_public_price, the lowest price at which the provider provided an identical benefit, or for a period benefit an identical overall benefit, to a member of the public in the ordinary course of business under an arm's length transaction, at or about the comparison time, in similar circumstances and on identical terms other than price (s 48(a), s 49(a) and s 22A(3)(a))",
        notional_value: "AUD, in_house_salary_packaging, in_house_produced_other, in_house_acquired, in_house_other, in_house_residual_salary_packaging and in_house_residual_other only and required there: the amount the recipient could reasonably be expected to have paid to obtain the property, or the residual benefit (for a period benefit, the recipient's overall benefit; s 22A(3)(b)), from its provider under an arm's length transaction, at the provision or comparison time (FBTAA s 136(1))",
        arms_length_price: FBT_ARMS_LENGTH_PRICE,
        in_house_reduction_available: "AUD from 0 to 1000.00, every in-house method but in_house_salary_packaging and in_house_residual_salary_packaging and required there: the part of the employee's $1,000 in-house reduction for the FBT year (FBTAA s 62) their other in-house fringe benefits have not used; 1000.00 for their only in-house fringe benefit",
    }],
    examples: fields! {
        method: Text("external"),
        recipients_expenditure: Text("1200.00"),
        amount_paid: Text("1200.00"),
        employee_contribution: Text("0.00"),
        income_use: Text("0.6"),
        recipients_portion_deduction: Text("0.00"),
    },
};
pub(crate) static FBT_PROPERTY: Worksheet = Worksheet {
    kind: "fbt_property",
    periods: Fixed(FBT_2026_TO_2027),
    review: (
        "2026-11-15",
        "FBTAA ss 40, 42, 43, 44 and 62 and s 136(1), notional value, compilation 97 (1 July 2026); Fringe benefits tax - a guide for employers, 17.2 to 17.5 and their examples and 19.5; FBT return 2026 instructions, item 23K and example 14",
    ),
    evidence: [
        "tax-examples-fringe-benefits-tax-fbt",
        "3-260",
        "2026-06-30",
        "2026-11-15",
    ],
    required: &[fields! {
        method: "in_house_salary_packaging, in_house_trade_price, in_house_public_price, in_house_produced_other, in_house_acquired, in_house_other, external_cost_price, external_expenditure or external_notional_value",
        employee_contribution: "AUD, the recipient's contribution: the consideration the recipient or employee paid the provider or employer for the property, less any reimbursement of it (FBTAA s 136(1))",
        income_use: "decimal fraction from 0 to 1, the share of the value before the contribution that would have been a once-only income tax deduction to the employee had they bought the property for that amount (FBTAA s 44(1)(b), the gross deduction); 0 for an associate, private use or property whose cost would be deducted over more than one year",
        contribution_deduction: "AUD, the once-only deduction that would have been allowable to the employee for their contribution had they paid it at the provision time (FBTAA s 44(1)(ba), RD), at most employee_contribution; 0.00 when there is no contribution",
    }],
    optional: &[fields! {
        lowest_price: FBT_LOWEST_PRICE,
        notional_value: "AUD, in_house_salary_packaging, in_house_produced_other, in_house_acquired, in_house_other and external_notional_value only and required there: the amount the recipient could reasonably be expected to have paid to obtain the property from the provider under an arm's length transaction, at the provision time (FBTAA s 136(1))",
        arms_length_price: FBT_ARMS_LENGTH_PRICE,
        cost_price: "AUD, external_cost_price only and required there: the cost price to the employer or its associate, as the provider, of property it bought under an arm's length transaction at or about the provision time (FBTAA s 43(a))",
        employer_expenditure: "AUD, external_expenditure only and required there: the expenditure the employer or an associate incurred under an arm's length transaction to a provider that is neither, in respect of providing the property (FBTAA s 43(b))",
        in_house_reduction_available: FBT_IN_HOUSE_REDUCTION,
    }],
    examples: fields! {
        method: Text("in_house_public_price"),
        lowest_price: Text("1200.00"),
        employee_contribution: Text("600.00"),
        income_use: Text("0"),
        contribution_deduction: Text("0.00"),
        in_house_reduction_available: Text("0.00"),
    },
};
pub(crate) static FBT_RESIDUAL: Worksheet = Worksheet {
    kind: "fbt_residual",
    // The years the ATO's return instructions and employer's guide were
    // read for; housing's indexed method also takes the year's factors.
    periods: Fixed(FBT_2026_TO_2027),
    review: (
        "2026-11-15",
        "FBTAA ss 45, 48 to 52 and 62 and s 136(1), notional value and recipients contribution, compilation 97 (1 July 2026); Fringe benefits tax - a guide for employers, chapter 18, 18.4 and 18.7 and their examples; FBT return 2026 instructions, item 23M and example 16",
    ),
    evidence: NO_EVIDENCE,
    required: &[fields! {
        method: "in_house_salary_packaging, in_house_public_price, in_house_other, external_cost_price, external_expenditure or external_notional_value",
        employee_contribution: "AUD, the recipients contribution (FBTAA s 136(1)): consideration the recipient or employee paid for the benefits, net of any reimbursement, each benefit's counted only up to its value: it cannot take the value below nil, and an excess on one benefit reduces no other",
        income_use: "decimal fraction from 0 to 1, the share of the gross taxable value, before the contribution, that would have been a once-only income tax deduction to the employee had they paid it (FBTAA s 52(1)(b)); 0 for a benefit used only privately or provided to an associate",
        contribution_deduction: "AUD, at most employee_contribution: the deduction that would have been allowable to the employee for the contribution (FBTAA s 52(1)(ba), RD); 0.00 when there is none",
    }],
    optional: &[fields! {
        notional_value: "AUD, in_house_salary_packaging, in_house_other and external_notional_value only and required there: the amount the recipient could reasonably be expected to have paid the provider for the benefit under an arm's length transaction (FBTAA s 136(1)), for the part of a period benefit provided in the FBT year",
        lowest_price: "AUD, in_house_public_price only and required there: the lowest price at which the provider sold an identical benefit to the public in the ordinary course of business, at or about the comparison time and on identical terms other than price (FBTAA s 48(a) and s 49(a)), for the part of a period benefit provided in the FBT year",
        cost_price: "AUD, external_cost_price only and required there: the amount the provider, being the employer or its associate, paid or is to pay for the benefit under an arm's length transaction (FBTAA s 50(a) and s 51(a))",
        employer_expenditure: "AUD, external_expenditure only and required there: the expenditure the employer or its associate incurred under an arm's length transaction to a provider that is neither (FBTAA s 50(b) and s 51(b))",
        in_house_reduction_available: "AUD from 0 to 1000.00, in_house_public_price and in_house_other only and required there: the part of the employee's $1,000 in-house reduction for the FBT year (FBTAA s 62) their other in-house fringe benefits have not used; 1000.00 when this is their only one",
    }],
    // FBT return 2026 instructions, item 23M example 16.
    examples: fields! {
        method: Text("external_notional_value"),
        notional_value: Text("8000.00"),
        employee_contribution: Text("0.00"),
        income_use: Text("0.75"),
        contribution_deduction: Text("0.00"),
    },
};
pub(crate) static FBT_HOUSING: Worksheet = Worksheet {
    kind: "fbt_housing",
    periods: FromTable(|| keys(FBT_HOUSING_INDEXATION)),
    review: (
        "2026-11-15",
        "FBTAA ss 25 to 28 and 58ZC and s 136(1), recipients rent and tenancy period, compilation 97 (1 July 2026); Fringe benefits tax - a guide for employers, chapter 10, 10.4 and 10.5 and their examples; FBT return 2026 instructions, item 23F and example 11; FBT rates and thresholds, Table 11, housing indexation",
    ),
    evidence: [
        "tax-examples-fringe-benefits-tax-fbt",
        "3-120",
        "2026-06-30",
        "2026-11-15",
    ],
    required: &[fields! {
        method: "outside_australia, accommodation_business, base_year or indexed",
        employee_contribution: "AUD, the recipients rent (FBTAA s 136(1)): rent or other consideration the recipient or employee paid for the housing right in the FBT year, net of any reimbursement; it cannot take the value below nil",
    }],
    optional: &[fields! {
        market_value: "AUD, outside_australia, accommodation_business and base_year only and required there: the market value of the recipient's current housing right, the right to occupy the unit for the tenancy period in the FBT year, disregarding any right to have the occupant's expenses paid and onerous conditions of employment (FBTAA s 27)",
        in_house: "boolean, accommodation_business only and required there: true when the benefit, were it not a housing fringe benefit, would be an in-house residual fringe benefit, so 75% of the market value applies (FBTAA s 26(1)(b)(iv))",
        tenancy_days: "integer, base_year and indexed only and required there: the whole days in the FBT year the housing right subsisted (FBTAA s 136(1), tenancy period), from 1 under base_year and from 0 under indexed, up to the days in the year",
        prior_statutory_annual_value: "AUD, indexed only and required there: the statutory annual value for the year before for this housing right or an equivalent one, or the weighted average of those values where that year was a base year for 2 or more (FBTAA s 26(2)(b))",
        state: "string, indexed only and required there: NSW, VIC, QLD, SA, WA, TAS, NT or ACT, where the unit is; the Jervis Bay Territory is part of NSW, and Christmas Island and the Cocos (Keeling) Islands part of NT (FBTAA s 28(5))",
        base_year_ended: "integer, indexed only and required there: the last FBT year ended 31 March that was a base year for this housing right or an equivalent one, from 9 years before year_ended to the year before (FBTAA s 26(3))",
    }],
    // Item 23F example 11.
    examples: fields! {
        method: Text("base_year"),
        market_value: Text("41600.00"),
        tenancy_days: Whole(365),
        employee_contribution: Text("5200.00"),
    },
};
pub(crate) static FBT_LAFHA: Worksheet = Worksheet {
    kind: "fbt_lafha",
    periods: Fixed(FBT_2026_TO_2027),
    review: (
        "2026-11-15",
        "FBTAA ss 30 to 31H and s 136(1), accommodation component, food component and statutory food amount, compilation 97 (1 July 2026); Fringe benefits tax - a guide for employers, chapter 11, 11.4 to 11.6 and their examples; FBT return 2026 instructions, item 23G and example 12",
    ),
    evidence: [
        "tax-examples-fringe-benefits-tax-fbt",
        "3-160, 3-180",
        "2026-06-30",
        "2026-11-15",
    ],
    required: &[fields! {
        method: "maintains_home, fly_in_fly_out or other",
        allowance: "AUD, the living-away-from-home allowance fringe benefit for the period: the allowance, or the part of it, in the nature of compensation for the employee's additional non-deductible expenses, and other disadvantages, of living away from the normal residence (FBTAA s 30)",
    }],
    optional: &[fields! {
        accommodation_component: "AUD, maintains_home and fly_in_fly_out only and required there: the part of the allowance reasonably concluded to compensate for the eligible family members' accommodation expenses in the period (FBTAA s 136(1))",
        accommodation_expenses: "AUD, maintains_home and fly_in_fly_out only and required there: the accommodation expenses the employee incurred for eligible family members in the period, substantiated under FBTAA s 31G",
        food_component: "AUD, maintains_home and fly_in_fly_out only and required there: the part of the allowance reasonably concluded to compensate for the eligible family members' food or drink expenses in the period (FBTAA s 136(1))",
        food_expenses: "AUD, maintains_home and fly_in_fly_out only and required there: the food or drink expenses the employee incurred for eligible family members in the period, substantiated under FBTAA s 31G where they exceed the Commissioner's reasonable amount (where they do not, the ATO accepts the lesser of the food component and that amount: the employer's guide, 11.6); 0.00 for days the employee resumed living at the normal residence (s 31(3))",
        normal_food_amount: "AUD, maintains_home and fly_in_fly_out only and required there: the amount reasonably expected to be the eligible family members' normal food or drink expenses at home in the period that was taken into account in working out the food component (FBTAA s 31H(2)); 0.00 when the food component is for total food costs",
        adult_days: "integer from 0 to 1,000,000, maintains_home and fly_in_fly_out only and required there: the days in the period of each eligible family member who was 12 or older before the FBT year began, added together; each has a statutory food amount of $42 a week (FBTAA s 136(1))",
        child_days: "integer from 0 to 1,000,000, maintains_home and fly_in_fly_out only and required there: the days in the period of each other eligible family member, added together; each has a statutory food amount of $21 a week (FBTAA s 136(1))",
    }],
    // Item 23G example 12's first 40 weeks.
    examples: fields! {
        method: Text("maintains_home"),
        allowance: Text("23640.00"),
        accommodation_component: Text("14000.00"),
        accommodation_expenses: Text("14000.00"),
        food_component: Text("9640.00"),
        food_expenses: Text("9640.00"),
        normal_food_amount: Text("0.00"),
        adult_days: Whole(280),
        child_days: Whole(0),
    },
};
pub(crate) static FBT_BOARD: Worksheet = Worksheet {
    kind: "fbt_board",
    periods: Fixed(FBT_2026_TO_2027),
    review: (
        "2026-11-15",
        "FBTAA ss 35 to 37 and s 136(1), board meal and recipients contribution, compilation 97 (1 July 2026); Fringe benefits tax - a guide for employers, chapter 13 and its example; FBT return 2026 instructions, item 23J and example 13",
    ),
    evidence: NO_EVIDENCE,
    required: &[fields! {
        adult_meals: "integer from 0 to 100,000,000: the board meals provided in the FBT year to recipients who were 12 or older before it began (FBTAA s 36(a))",
        child_meals: "integer from 0 to 100,000,000: the board meals provided in the FBT year to other recipients (FBTAA s 36(b))",
        employee_contribution: "AUD, the recipients contribution (FBTAA s 136(1)): consideration the recipient or employee paid for the benefits, net of any reimbursement, each benefit's counted only up to its value: it cannot take the value below nil, and an excess on one benefit reduces no other",
        income_use: "decimal fraction from 0 to 1, the share of the gross taxable value, before the contribution, that would have been a once-only income tax deduction to the employee had they paid it (FBTAA s 37(b)); 0 for a benefit used only privately or provided to an associate",
        contribution_deduction: "AUD, at most employee_contribution: the deduction that would have been allowable to the employee for the contribution (FBTAA s 37(c), RD); 0.00 when there is none",
    }],
    optional: &[],
    // Item 23J example 13.
    examples: fields! {
        adult_meals: Whole(10950),
        child_meals: Whole(0),
        employee_contribution: Text("0.00"),
        income_use: Text("0"),
        contribution_deduction: Text("0.00"),
    },
};
pub(crate) static FBT_TAX_EXEMPT_BODY_ENTERTAINMENT: Worksheet = Worksheet {
    kind: "fbt_tax_exempt_body_entertainment",
    periods: Fixed(FBT_2026_TO_2027),
    review: (
        "2026-11-15",
        "FBTAA ss 38 and 39 and s 136(1), non-deductible exempt entertainment expenditure, compilation 97 (1 July 2026); Fringe benefits tax - a guide for employers, chapter 15, 15.9 and its per head example; FBT return 2026 instructions, item 23L and example 15",
    ),
    evidence: NO_EVIDENCE,
    required: &[fields! {
        method: "actual or per_head",
        entertainment_expenditure: "AUD, non-deductible exempt entertainment expenditure (FBTAA s 136(1)): under actual, the part incurred in entertaining employees and their associates; under per_head, the whole function's",
    }],
    optional: &[fields! {
        employee_heads: "integer, per_head only and required there: the employees and their associates entertained, from 0 to total_heads",
        total_heads: "integer from 1, per_head only and required there: everyone entertained at the function, employees, their associates and others",
    }],
    // Item 23L example 15.
    examples: fields! {
        method: Text("actual"),
        entertainment_expenditure: Text("5000.00"),
    },
};
pub(crate) static FBT_MINOR_BENEFIT_CHECK: Worksheet = Worksheet {
    kind: "fbt_minor_benefit_check",
    // No published rate: s 58P(1)(e)'s $300 is the Act's own. The years
    // are those the other FBT benefit worksheets cover.
    periods: Fixed(FBT_2026_TO_2027),
    review: (
        "2026-11-19",
        "FBTAA ss 58P, 136(1) ('fringe benefit' para (g) and 'eligible premises') and 152B, from the ATO's legal database (s 58P(1)(b) repealed by Act No. 88 of 2013); TR 2007/12 (paras 8 to 23 and examples 1 to 13)",
    ),
    evidence: [
        "tax-examples-fringe-benefits-tax-fbt",
        "3-060",
        "2026-06-30",
        "2026-11-19",
    ],
    required: &[fields! {
        category: "expense_payment, property, residual, tax_exempt_body_entertainment (where the provider incurs non-deductible exempt entertainment expenditure for it), meal_entertainment, entertainment_facility_leasing or other (such as a car, loan or board benefit)",
        notional_taxable_value: "AUD, the benefit's notional taxable value in the current FBT year, for one benefit to one employee or associate (FBTAA s 58P(1)(e); TR 2007/12 paras 17 and 18)",
        salary_sacrifice: "boolean, true when the benefit is provided under a salary sacrifice arrangement (TR 2007/12 para 16)",
        frequency: "infrequent_and_irregular, infrequent_and_regular (such as each Christmas) or frequent: how often identical or similar benefits, or benefits provided with it, have been or can reasonably be expected to be provided (s 58P(1)(f)(i))",
        similar_benefits_substantial: "boolean, true when the sum of the notional taxable values of the benefit and identical or similar associated benefits, in this and other years, is substantial (s 58P(1)(f)(ii))",
        other_associated_benefits_substantial: "boolean, true when the sum of the notional taxable values of other associated benefits, such as those provided with it, in this and other years, is substantial (s 58P(1)(f)(iii))",
        valuation_difficult: "boolean, true when working out the notional taxable values of the benefit and its associated benefits (other than car benefits) is practically difficult (s 58P(1)(f)(iv))",
        unexpected_event: "boolean, true when the benefit was provided to help the employee deal with an unexpected event (s 58P(1)(f)(v)(A))",
        reward_for_services: "boolean, true when the benefit was provided wholly or principally as a reward for services rendered or to be rendered (s 58P(1)(f)(v)(B))",
    }],
    optional: &[fields! {
        in_house: "boolean, for an expense_payment, property or residual benefit and then required: true when, were it a fringe benefit of that kind, it would be an in-house fringe benefit (FBTAA s 58P(1)(c))",
        tax_exempt_body_exception: "for tax_exempt_body_entertainment and then required: incidental_to_outsiders_no_meal (incidental to entertaining outsiders, and neither a meal nor provided in connection with a meal, other than light refreshments: s 58P(1)(d)(i)), special_achievement_on_premises (on eligible premises of the employer, s 136(1): its premises, a related company's for a company, or a location at or next to a site where the employee works, solely to recognise the employee's special achievements in the employment: (d)(ii)) or none",
        fifty_fifty_split: "boolean, for meal_entertainment or entertainment_facility_leasing and then required: true when the employer elected the 50/50 split method, of Division 9A for meal entertainment or s 152B for entertainment facility leasing (TR 2007/12 para 14); false is refused, as the benefit is then screened under its own category",
    }],
    // The Library's birthday flowers (Tax Examples, FBT, 3-060): an $80
    // bouquet on the employee's birthday, a property benefit.
    examples: fields! {
        category: Text("property"),
        in_house: Flag(false),
        notional_taxable_value: Text("80.00"),
        salary_sacrifice: Flag(false),
        frequency: Text("infrequent_and_irregular"),
        similar_benefits_substantial: Flag(false),
        other_associated_benefits_substantial: Flag(false),
        valuation_difficult: Flag(false),
        unexpected_event: Flag(false),
        reward_for_services: Flag(false),
    },
};
pub(crate) static FBT_ENTERTAINMENT_CLASSIFIER: Worksheet = Worksheet {
    kind: "fbt_entertainment_classifier",
    periods: Fixed(FBT_2026_TO_2027),
    review: (
        "2026-11-16",
        "ITAA 1997 Division 32, s 27-5 and s 995-1, compilation 268 (1 October 2026); FBTAA ss 5E, 20, 37A to 37CF, 40, 41, 45, 58P and 135P(1) and s 136(1), compilation 97 (1 July 2026); Fringe Benefits Tax Assessment Regulations 2018, regulations 6 to 11, as made; ITAA 1936 ss 51AEA and 51AEB, compilation 193 (1 October 2026); GST Act s 69-5, compilation 96 (1 January 2026); TR 97/17, paras 7 to 143 and the Part A table, and TR 2007/12, paras 8 to 22 and examples 1 to 3, as the Commissioner's view",
    ),
    evidence: NO_EVIDENCE,
    required: &[fields! {
        lines: "list of 1 to 10,000 expense line objects, each with cost (AUD decimal string: the employer's expense, less any contribution from an employee or associate it does not reimburse, FBTAA s 37AB), gst_status (includes_gst or no_gst), provided (food_or_drink, recreation, accommodation_or_travel_for_food_or_drink or accommodation_or_travel_for_recreation), venue (business_premises_working_day, business_premises_other_day or elsewhere; business premises exclude a corporate box and premises used mainly for entertainment, FBTAA s 136(1)), paid_by (employer, including by corporate card, or reimbursed, where the employer reimbursed or paid for an attendee who incurred it) and attendees (an object of employees, associates and others, such as clients, each a head count from 0, or null where unknown; a line of more than one class needs every count); optionally occasion, food_or_drink and accommodation_or_travel_for_food_or_drink only, the food or drink's occasion (social_function, business_meal, with_other_entertainment, light_refreshments, or travel_meal where every attendee is travelling for work; without it the line is undetermined), and infrequent_and_irregular (boolean, whether identical or similar benefits are provided infrequently and irregularly, FBTAA s 58P(1)(f)(i))",
        income_tax_exempt: "boolean, whether the employer is exempt from income tax; true is refused, as fbt-tax-exempt-body-entertainment applies",
    }],
    optional: &[fields! {
        method: "actual, 50_50_split or 12_week_register: how the employer values meal entertainment for the FBT year (FBTAA Division 9A); required when a line is meal entertainment",
        income_tax_register_percentage: "decimal string from 0 to 100, 12_week_register only and required there when a line is meal entertainment: the register percentage of ITAA 1936 s 51AEB(2), the deductions that would be allowable for the register period's meal entertainment over its expenses, x 100",
    }],
    // TR 97/17 example 1.1 (paras 49 to 52): an end of financial year
    // function on the employer's premises, valued per head.
    examples: fields! {
        lines: Json(r#"[{"cost": "1100.00", "gst_status": "includes_gst", "provided": "food_or_drink", "occasion": "social_function", "venue": "business_premises_working_day", "paid_by": "employer", "attendees": {"employees": 6, "associates": 2, "others": 2}}]"#),
        income_tax_exempt: Flag(false),
        method: Text("actual"),
    },
};
