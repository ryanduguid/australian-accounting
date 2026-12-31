// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! `personal-tax-estimate`: one person's income tax and levies for a year,
//! composed from the worksheets that work out each part. Each part comes from
//! its own command through [`evaluate_coded`], unchanged, with its own scope,
//! sources and warnings; this module only applies the offsets against basic
//! income tax and adds the parts up. It can work out taxable income from
//! labour income and deductions first, and compare the total with the tax
//! withheld, given or worked out from one employer's regular pay.
use crate::api::{Refusal, evaluate_coded, optional_decimal, signal, takes};
use crate::decimal::{Decimal, Signal};
use crate::engine;
use crate::metadata::STUDY_LOAN_WITHHOLDING_FROM;
use serde_json::{Map, Value, json};

const COMMAND: &str = "personal-tax-estimate";

/// The inputs taxable income is worked out from, in place of
/// `taxable_income`: the first is required for it, the others optional.
const INCOME_INPUTS: [&str; 4] = [
    "assessable_labour_income",
    "other_assessable_income",
    "work_related_deductions",
    "other_deductions",
];

/// The year from which ITAA 1997 s 25-130 gives the standard deduction for
/// work-related expenses: Act No. 49 of 2026 Sch 4 item 17(1) applies it to
/// assessments for the 2026-27 income year and later years.
const STANDARD_DEDUCTION_FROM: &str = "2026-27";

/// The year from which ITAA 1997 Subdivision 61-E gives a resident the working
/// Australians tax offset: Act No. 49 of 2026 Sch 3 item 4 applies it to
/// assessments for the 2027-28 income year and later years.
const WATO_FROM: &str = "2027-28";

/// The offset's limit (ITAA 1997 s 61-160(a)).
const WATO_MAXIMUM: i64 = 250;

/// The working Australians tax offset's lines, after `basic_income_tax`: net
/// labour income as given or worked out, the offset and the part applied.
const WATO_WORKING: [(&str, &str); 3] = [
    (
        "net_labour_income",
        "net_labour_income: labour amounts less labour deductions (ITAA 1997 s 61-155(2)), as established",
    ),
    (
        "working_australians_tax_offset",
        "min(250, resident-tax: basic_income_tax on net_labour_income) (ITAA 1997 s 61-160); nil unless net_labour_income exceeds the tax-free threshold (s 61-155(1)(b)), where that tax is nil",
    ),
    (
        "working_australians_tax_offset_applied",
        "working_australians_tax_offset, up to basic_income_tax (ITAA 1997 s 63-10(1) item 3)",
    ),
];

/// `net_labour_income`'s line when it is worked out from the labour inputs.
const NET_LABOUR_WORKED: &str = "assessable_labour_income - work_related_deductions - standard_deduction: labour amounts less labour deductions (ITAA 1997 s 61-155(2)), with other_assessable_income and other_deductions taken to hold none";

/// The offset lines that follow, with the working Australians tax offset
/// applied first (ITAA 1997 s 63-10(1) item 3).
const WATO_PART_WORKING: [(&str, &str); 3] = [
    (
        "seniors_pensioners_tax_offset_applied",
        "seniors-pensioners-tax-offset: seniors_pensioners_tax_offset, up to basic_income_tax - working_australians_tax_offset_applied (ITAA 1997 s 63-10(1) item 5); nil when not composed",
    ),
    (
        "low_income_tax_offset_applied",
        "low-income-tax-offset: low_income_tax_offset, up to basic_income_tax - working_australians_tax_offset_applied - seniors_pensioners_tax_offset_applied (ITAA 1997 s 63-10(1) item 20)",
    ),
    (
        "income_tax_after_offsets",
        "basic_income_tax - working_australians_tax_offset_applied - seniors_pensioners_tax_offset_applied - low_income_tax_offset_applied",
    ),
];

/// Where each amount worked out before the parts comes from.
const INCOME_WORKING: [(&str, &str); 4] = [
    (
        "total_assessable_income",
        "assessable_labour_income + other_assessable_income",
    ),
    (
        "standard_deduction",
        "max(0, min(1000, assessable_labour_income) - work_related_deductions) for a resident from 2026-27 (ITAA 1997 s 25-130(1) and (2)); nil for a foreign resident and before 2026-27",
    ),
    (
        "total_deductions",
        "work_related_deductions + standard_deduction + other_deductions",
    ),
    (
        "taxable_income",
        "total_assessable_income - total_deductions, nil where the deductions equal or exceed it (ITAA 1997 s 4-15(1)); any tax loss is not worked out",
    ),
];

/// Where each amount compared with the tax withheld comes from.
const CREDIT_WORKING: [(&str, &str); 3] = [
    (
        "tax_withheld",
        "tax_withheld: the amounts withheld from withholding payments in the year, a credit once assessed (TAA 1953 Sch 1 s 18-15(1))",
    ),
    ("refund", "max(0, tax_withheld - total_before_credits)"),
    (
        "amount_payable",
        "max(0, total_before_credits - tax_withheld)",
    ),
];

/// The commands that work out the withholding from one regular pay, from which
/// the estimate works out the year's tax withheld in place of `tax_withheld`.
const PAY_PARTS: [&str; 3] = [
    "payg-withholding",
    "study-loan-withholding",
    "seniors-pensioners-withholding",
];

/// Schedule 5 Method A, for one bonus, commission or back payment paid with a
/// regular pay. That pay's part gives it these inputs.
const BONUS: &str = "schedule-5-method-a";
const BONUS_FROM_PAY: [&str; 8] = [
    "earnings",
    "pay_period",
    "scale",
    "status",
    "medicare_levy_exemption",
    "schedule_9_declaration_confirmed",
    "study_loan",
    "pay_date",
];
/// The regular pay's declared Schedule 1 adjustments, which Method A here does
/// not take.
const DECLARED: [&str; 3] = [
    "tax_offsets",
    "medicare_adjustment_children",
    "extra_pay_withholding",
];

/// The most pays of each period in an income year: Schedule 1 provides for 53
/// weekly or 27 fortnightly pays ('When there are 53 pays in a financial year'
/// and 'When there are 27 pays in a financial year').
const MOST_PAYS: [(&str, i64); 4] = [
    ("weekly", 53),
    ("fortnightly", 27),
    ("monthly", 12),
    ("quarterly", 4),
];

/// The inputs given once, for every part that takes them.
const SHARED: [&str; 3] = ["year", "scope_confirmed", "taxable_income"];

/// The parts in the order they are worked out: command, whether its input is
/// required, whether it takes `taxable_income`, and the amount it contributes.
/// `resident-tax` and `low-income-tax-offset` take only the shared inputs;
/// [`part_for`] gives the part that runs for a foreign resident.
const PARTS: [(&str, bool, bool, &str); 7] = [
    ("resident-tax", true, true, "basic_income_tax"),
    (SAPTO, false, false, "seniors_pensioners_tax_offset"),
    ("low-income-tax-offset", true, true, "low_income_tax_offset"),
    ("medicare-levy", true, true, "medicare_levy"),
    (
        "medicare-levy-surcharge",
        true,
        true,
        "medicare_levy_surcharge",
    ),
    ("study-loan-repayment", false, false, "compulsory_repayment"),
    ("division-293", false, false, "division_293_tax"),
];

const SAPTO: &str = "seniors-pensioners-tax-offset";

/// The private health insurance rebate: composed outside [`PARTS`], after
/// them, with its income figures from the surcharge part.
const PHI: &str = "private-health-insurance-rebate";

/// The surcharge part's inputs the rebate part takes from it: the estimate
/// describes one family for the whole year, so the person married on 30 June
/// is the one married all year.
const PHI_FROM_SURCHARGE: [&str; 3] = [
    "income_for_surcharge_purposes",
    "spouse_income_for_surcharge_purposes",
    "dependent_children",
];

/// The rebate part's lines, before `total_before_credits`, and the total's
/// line when it is composed.
const PHI_WORKING: [(&str, &str); 3] = [
    (
        "private_health_insurance_offset",
        "private-health-insurance-rebate: private_health_insurance_offset, refundable (ITAA 1997 s 67-23 item 5), so it can take the total below nil",
    ),
    (
        "excess_private_health_reduction",
        "private-health-insurance-rebate: excess_private_health_reduction, payable with the year's income tax (Private Health Insurance Act 2007 s 282-18(6))",
    ),
    (
        "total_before_credits",
        "income_tax_after_offsets + medicare_levy + medicare_levy_surcharge + study_loan_repayment + excess_private_health_reduction - private_health_insurance_offset",
    ),
];

const BENEFICIARY: &str = "beneficiary-tax-offset";

/// The zone or overseas forces tax offset, whose relevant rebate amount counts
/// the invalid and invalid carer tax offset (ITAA 1936 s 79A(4)).
const ZONE: &str = "zone-tax-offset";

/// The non-refundable offsets composed outside [`PARTS`] when given: command,
/// its amount, the line of the amount applied, that line's working, and the
/// line it goes before, in the order ITAA 1997 s 63-10(1) applies them.
const OFFSETS: [(&str, &str, &str, &str, &str); 3] = [
    (
        BENEFICIARY,
        "beneficiary_tax_offset",
        "beneficiary_tax_offset_applied",
        "beneficiary-tax-offset: beneficiary_tax_offset, up to the basic_income_tax the offsets above leave (ITAA 1997 s 63-10(1) item 15); what item 15 does with any excess is not worked out",
        "low_income_tax_offset_applied",
    ),
    (
        "invalid-carer-tax-offset",
        "invalid_carer_tax_offset",
        "invalid_carer_tax_offset_applied",
        "invalid-carer-tax-offset: invalid_carer_tax_offset, up to the basic_income_tax the offsets above leave (ITAA 1997 s 63-10(1) item 20, with the low income tax offset; any excess is lost)",
        "income_tax_after_offsets",
    ),
    (
        ZONE,
        "tax_offset",
        "zone_tax_offset_applied",
        "zone-tax-offset: tax_offset (ITAA 1936 s 79A or 79B), up to the basic_income_tax the offsets above leave (ITAA 1997 s 63-10(1) item 20, with the low income and the invalid and invalid carer tax offsets; any excess is lost)",
        "income_tax_after_offsets",
    ),
];

/// Added to the scope when [`ZONE`] is composed.
const ZONE_SCOPE: &str = "With its inputs it also composes zone-tax-offset, the zone or overseas forces tax offset (ITAA 1936 ss 79A and 79B). It takes year and scope_confirmed from the estimate and the invalid and invalid carer entitlement from invalid-carer-tax-offset, nil when omitted. It refuses unsupported years, dependants for a full-year foreign resident, sole parent claims and a couple's Medicare levy count below the number of positive dependant offsets. It applies the offset after the invalid and invalid carer tax offset (ITAA 1997 s 63-10(1) item 20), against basic income tax only and never below nil.";

/// Replaces 'for one dependant' in [`OFFSETS_SCOPE`] when
/// `invalid-carer-tax-offset` is a list.
const DEPENDANTS_SCOPE: &str = "for each dependant listed, one individual each, adding their offsets (ITAA 1997 s 61-10(5)), testing each dependant's income limit on its own (s 61-20(1)), and refusing more than one spouse (ss 61-15 and 61-20(3)) or dependants that give different adjusted taxable incomes for the person or the spouse";

/// The end of the low income tax offset's line, after which an offset applied
/// before it is named.
const LITO_ITEM: &str = " (ITAA 1997 s 63-10(1) item 20)";

/// Added to [`SCOPE`] when either of the first 2 offsets in [`OFFSETS`] is
/// composed.
const OFFSETS_SCOPE: &str = "With their inputs it also composes beneficiary-tax-offset and invalid-carer-tax-offset for one dependant, each taking year and scope_confirmed from the estimate and the rest, including adjusted taxable incomes, as given, and refusing a year its worksheet does not support. It applies the beneficiary tax offset after the seniors and pensioners tax offset and before the low income tax offset (ITAA 1997 s 63-10(1) item 15), and the invalid and invalid carer tax offset after the low income tax offset (item 20), against basic income tax only and never below nil. It refuses the beneficiary tax offset beside the seniors and pensioners tax offset: a person entitled to both gets only one, the greater where they differ (ITAA 1936 s 160AAA(4)), which neither worksheet compares.";

/// A foreign resident's basic tax, in place of `resident-tax`.
const FOREIGN_TAX: &str = "foreign-resident-tax";

/// The parts not composed for a foreign resident: command, the code a caller
/// who gives its input gets, and why.
const NOT_FOR_FOREIGN: [(&str, &str, &str); 8] = [
    (
        PHI,
        "input.field_unknown",
        "the offset needs every person insured to be an eligible person (ITAA 1997 s 61-205(1)(c); Health Insurance Act 1973 s 3), which the estimate does not test for a foreign resident",
    ),
    (
        "low-income-tax-offset",
        "input.field_unknown",
        "ITAA 1997 s 61-110(1)(a) gives the offset only to a person resident at some time in the year",
    ),
    (
        "medicare-levy",
        "input.field_unknown",
        "ITAA 1936 s 251S(1)(a) levies the Medicare levy only on a person resident at some time in the year",
    ),
    (
        "medicare-levy-surcharge",
        "input.field_unknown",
        "the surcharge increases the Medicare levy, which ITAA 1936 s 251S(1)(a) levies only on a person resident at some time in the year",
    ),
    (
        SAPTO,
        "estimate.residency_unsupported",
        "a foreign resident with a pension assessable in Australia is not a prescribed non-resident (Income Tax Rates Act 1986 s 3(1)) and pays resident rates, which foreign-resident-tax excludes, so the estimate composes the offset for a full-year resident only",
    ),
    (
        "study-loan-repayment",
        "estimate.residency_unsupported",
        "a foreign resident's repayment includes the overseas levy on worldwide income, which study-loan-repayment excludes",
    ),
    (
        "study-loan-withholding",
        "estimate.residency_unsupported",
        "its study and training support loan component goes towards a foreign resident's repayment, which includes the overseas levy on worldwide income that study-loan-repayment excludes",
    ),
    (
        "seniors-pensioners-withholding",
        "estimate.residency_unsupported",
        "Schedule 9 is for payees who declare that they are Australian residents for tax purposes",
    ),
];

/// A part-year resident's inputs to `resident-tax`, for the pro-rated tax-free
/// threshold (Income Tax Rates Act 1986 ss 18 and 20(1)).
const PART_YEAR_INPUTS: [&str; 2] = ["part_year_residency_months", "eligible_pensioner"];

/// `medicare-levy`'s days a part-year resident was a non-resident prescribed
/// person (ITAA 1936 s 251U(1)(d) and (2)).
const NON_RESIDENT_DAYS: &str = "non_resident_days";

/// Why a part-year resident's PAYG withholding is not composed.
const ONE_SCALE: &str = "the tax withheld is worked out from one regular pay at one scale for the whole year, and a part-year resident's pays can fall under resident and foreign resident scales; give tax_withheld";

/// The parts not composed for a part-year resident, and why.
const NOT_FOR_PART_YEAR: [(&str, &str); 8] = [
    (
        "medicare-levy-surcharge",
        "the surcharge worksheet's scope is a full-year resident",
    ),
    (
        SAPTO,
        "the estimate composes the seniors and pensioners tax offset for a full-year resident only",
    ),
    (
        PHI,
        "the offset needs every person insured to be an eligible person (ITAA 1997 s 61-205(1)(c); Health Insurance Act 1973 s 3), which the estimate does not test for a part-year resident",
    ),
    (
        "study-loan-repayment",
        "the estimate composes a study loan repayment for a full-year resident only",
    ),
    (
        "study-loan-withholding",
        "its study and training support loan component goes towards the repayment, which the estimate composes for a full-year resident only",
    ),
    (
        "seniors-pensioners-withholding",
        "Schedule 9 is for payees who declare that they are Australian residents for tax purposes, and a part-year resident's pays can fall on both sides of the change; give tax_withheld",
    ),
    ("payg-withholding", ONE_SCALE),
    (BONUS, ONE_SCALE),
];

/// A part-year resident's line that differs from [`WORKING`].
const PART_YEAR_WORKING: [(&str, &str); 1] = [(
    "medicare_levy_surcharge",
    "nil: not composed for a part-year resident, as the surcharge worksheet's scope is a full-year resident",
)];

fn part_year(v: &Value) -> bool {
    v["residency"] == "part_year_resident"
}

const PART_YEAR_WATO: &str = "from 2027-28 the working Australians tax offset is the lesser of $250 and the basic income tax liability there would be on net labour income alone (ITAA 1997 s 61-160), whilst entitlement compares net labour income with the $18,200 tax-free threshold (s 61-155(1)(b); Income Tax Rates Act 1986 s 3(1)); Income Tax Rates Act 1986 s 20(1) applies the pro-rated threshold to the person's year, but no ATO guidance read on 24 November 2026 confirms that it applies to the s 61-160 liability, so the estimate does not choose";

fn part_year_unsupported(reason: String) -> Result<(), Refusal> {
    Err(Refusal::new(
        "estimate.residency_unsupported",
        format!("{COMMAND} does not compose this for a part-year resident: {reason}"),
    ))
}

/// A part-year resident: `resident-tax`'s inputs given, no part listed in
/// [`NOT_FOR_PART_YEAR`], a year before the working Australians tax offset, and
/// no more non-resident days than the residency months leave: the person was
/// resident on at least 1 day of each (s 18(1)).
fn check_part_year(v: &Value) -> Result<(), Refusal> {
    if let Some(key) = PART_YEAR_INPUTS.iter().find(|k| v.get(**k).is_none()) {
        return Err(Refusal::new(
            "input.missing_field",
            format!("{key} is required for a part_year_resident"),
        ));
    }
    if let Some((command, why)) = NOT_FOR_PART_YEAR.iter().find(|(c, _)| v.get(*c).is_some()) {
        return part_year_unsupported(format!("{command}: {why}"));
    }
    let year = v["year"]
        .as_str()
        .filter(|y| y.len() == 7 && y[..4].parse::<u16>().is_ok());
    if year.is_some_and(|y| y >= WATO_FROM) {
        return part_year_unsupported(PART_YEAR_WATO.into());
    }
    let months = v["part_year_residency_months"].as_i64();
    let days = v["medicare-levy"][NON_RESIDENT_DAYS].as_i64();
    if let (Some(year), Some(months @ 1..=12), Some(days)) = (year, months, days) {
        let days_in_year = engine::income_year_days(year);
        let most = days_in_year - months;
        if days > most {
            return Err(Refusal::new(
                "input.day_count_invalid",
                format!(
                    "medicare-levy: non_resident_days must be no more than {most}: the person was resident on at least 1 day in each of the {months} part_year_residency_months (Income Tax Rates Act 1986 s 18(1))"
                ),
            ));
        }
        let max_resident = if months == 12 {
            days_in_year
        } else {
            (31 * months).min(30 * months + 7)
        };
        let least = days_in_year - max_resident;
        if days < least {
            return Err(Refusal::new(
                "input.day_count_invalid",
                format!(
                    "medicare-levy: non_resident_days must be at least {least}: {months} part_year_residency_months hold at most {max_resident} days of a {days_in_year}-day year (Income Tax Rates Act 1986 s 18(1)); omit non_resident_days if none qualify under ITAA 1936 s 251U(2)"
                ),
            ));
        }
    }
    Ok(())
}

/// A full-year resident or foreign resident gives no part-year input.
fn not_part_year(v: &Value, residency: &str) -> Result<bool, Refusal> {
    let given = PART_YEAR_INPUTS
        .iter()
        .find(|k| v.get(**k).is_some())
        .map(|k| k.to_string())
        .or_else(|| {
            v["medicare-levy"]
                .get(NON_RESIDENT_DAYS)
                .map(|_| format!("medicare-levy {NON_RESIDENT_DAYS}"))
        });
    match given {
        Some(key) => Err(Refusal::new(
            "input.field_unknown",
            format!(
                "{key} is not an input of {COMMAND} for a {residency}: it is for a part_year_resident"
            ),
        )),
        None => Ok(false),
    }
}

/// The part that runs for `command` (a [`PARTS`] entry), or `None` when it is
/// not composed for this residency.
fn part_for(command: &'static str, foreign: bool) -> Option<&'static str> {
    match command {
        "resident-tax" if foreign => Some(FOREIGN_TAX),
        _ if foreign && NOT_FOR_FOREIGN.iter().any(|(c, ..)| *c == command) => None,
        _ => Some(command),
    }
}

/// The parts a caller gives an object of inputs for.
fn takes_object(command: &str) -> bool {
    !matches!(
        command,
        "resident-tax" | FOREIGN_TAX | "low-income-tax-offset"
    )
}

const SCOPE: &str = "One individual who was an Australian resident for the full income year or part of it and not a working holiday maker, or a foreign resident for the full year, with established whole-dollar taxable income, or with established whole-dollar assessable labour income (ITAA 1997 s 25-130(4)), other assessable income, work-related deductions of the kinds s 25-130(2)(c) to (g) count and other deductions, from which taxable income is worked out (s 4-15(1)), with the standard deduction for work-related expenses (s 25-130) for a resident from 2026-27. For a resident, composes resident-tax, low-income-tax-offset, medicare-levy and medicare-levy-surcharge, and seniors-pensioners-tax-offset, study-loan-repayment, division-293 and private-health-insurance-rebate when their inputs are given; confirming scope confirms the scope each of them states under components, where each keeps its own sources and warnings. For a foreign resident, composes foreign-resident-tax and, when its inputs are given, division-293: a foreign resident has no low income tax offset (ITAA 1997 s 61-110(1)(a)) and pays no Medicare levy or surcharge (ITAA 1936 s 251S(1)(a)); the estimate refuses the private health insurance rebate for one, whose offset needs every person insured to be an eligible person (s 61-205(1)(c)), the seniors and pensioners tax offset, and a study loan repayment, which for a foreign resident includes the overseas levy on worldwide income that no worksheet here works out. Applies the seniors and pensioners tax offset, then the low income tax offset, against basic income tax only, never below nil (ITAA 1997 s 63-10(1) items 5 and 20); neither reduces the Medicare levy or the surcharge. For a resident from 2027-28, first applies the working Australians tax offset (s 63-10(1) item 3): the lesser of $250 and the basic income tax at the resident rates on net labour income (ss 61-155 and 61-160), given as net_labour_income or, with assessable_labour_income, worked out as it less work_related_deductions and the standard deduction, taking other_assessable_income and other_deductions to hold no labour amounts or labour deductions under s 61-155(2), such as business or personal services income, or the union fees and income protection premiums s 25-130(3) leaves out of work-related deductions; give net_labour_income where they do. From 2027-28 the scope excludes a minimum tax capital gain: the extra income tax on one (s 119-10, for CGT events from 1 July 2027) is not worked out. private-health-insurance-rebate takes income_for_surcharge_purposes, spouse_income_for_surcharge_purposes and dependent_children from medicare-levy-surcharge, the person married on 30 June being the spouse of the whole year; when it is composed, the total takes off its private health insurance tax offset, which is refundable (ITAA 1997 s 67-23 item 5) and can take the total below nil, and adds its excess premium reduction (Private Health Insurance Act 2007 s 282-18). The total is before PAYG withholding and other credits, every other refundable offset, every other tax offset (such as the franking and foreign income tax offsets), the transfer of unused SAPTO to a spouse and any refund or amount payable. Division 293 tax is shown but left out of the total, because it is assessed on its own notice. When tax_withheld is given, or worked out from one employer's regular pays, the total is compared with it (TAA 1953 Sch 1 s 18-15(1)) to give a refund or an amount payable before every other credit, refundable offset and amount owed. The tax withheld worked out is the withholding payg-withholding, study-loan-withholding or seniors-pensioners-withholding gives for one pay, times the established number of pays in the year at that same pay, plus Schedule 5 Method A's withholding on one bonus, commission or back payment paid with one of them; pays of other amounts, other payers' withholding and withholding variations are not in it. Classifying income and deductions, any tax loss and the limits on deductions that would create one are the operator's. For a part-year resident before 2027-28, composes resident-tax with the tax-free threshold pro-rated by the residency months (Income Tax Rates Act 1986 ss 18 and 20(1); part_year_residency_months and eligible_pensioner), the low income tax offset in full (ITAA 1997 s 61-110(1)(a)), medicare-levy less the share of the days not resident on which every dependant was also a prescribed person (ITAA 1936 s 251U(1)(d) and (2); Medicare Levy Act 1986 s 9(1)), and division-293; it refuses for a part-year resident the Medicare levy surcharge, whose worksheet is for a full-year resident, the seniors and pensioners tax offset, the private health insurance rebate, a study loan repayment and tax withheld worked out from a regular pay (give tax_withheld), and from 2027-28 the whole estimate, as no ATO guidance confirms whether the pro-rated threshold applies to the working Australians tax offset's tax on net labour income (s 61-160). Refuses working holiday makers, and parts that describe different families: a spouse in one part but not another, 2 spouse taxable incomes, or dependants without a spouse, whom the surcharge worksheet excludes.";

const SOURCES: [&str; 12] = [
    "https://www.ato.gov.au/law/view/document?docid=PAC/19970038/4-15",
    "https://www.ato.gov.au/law/view/document?docid=PAC/19970038/25-130",
    "https://www.legislation.gov.au/C2026A00049/asmade/text",
    "https://www.ato.gov.au/law/view/document?docid=PAC/19530001/Sch1-12-35",
    "https://www.ato.gov.au/law/view/document?docid=PAC/19530001/Sch1-18-15",
    "https://www.ato.gov.au/law/view/document?docid=PAC/19970038/63-10",
    "https://www.ato.gov.au/law/view/document?docid=PAC/19970038/61-155",
    "https://www.ato.gov.au/law/view/document?docid=PAC/19970038/61-160",
    "https://www.ato.gov.au/law/view/document?docid=PAC/19970038/61-110",
    "https://www.ato.gov.au/law/view/document?docid=PAC/19360027/251S",
    "https://www.ato.gov.au/individuals-and-families/income-deductions-offsets-and-records/tax-offsets/low-income-tax-offset",
    "https://www.ato.gov.au/individuals-and-families/super-for-individuals-and-families/super/growing-and-keeping-track-of-your-super/caps-limits-and-tax-on-super-contributions/division-293-tax-on-concessional-contributions-by-high-income-earners",
];

/// Where each amount comes from, in the amounts' order.
const WORKING: [(&str, &str); 9] = [
    ("basic_income_tax", "resident-tax: basic_income_tax"),
    (
        "seniors_pensioners_tax_offset_applied",
        "seniors-pensioners-tax-offset: seniors_pensioners_tax_offset, up to basic_income_tax (ITAA 1997 s 63-10(1) item 5); nil when not composed",
    ),
    (
        "low_income_tax_offset_applied",
        "low-income-tax-offset: low_income_tax_offset, up to basic_income_tax - seniors_pensioners_tax_offset_applied (ITAA 1997 s 63-10(1) item 20)",
    ),
    (
        "income_tax_after_offsets",
        "basic_income_tax - seniors_pensioners_tax_offset_applied - low_income_tax_offset_applied",
    ),
    ("medicare_levy", "medicare-levy: medicare_levy"),
    (
        "medicare_levy_surcharge",
        "medicare-levy-surcharge: medicare_levy_surcharge",
    ),
    (
        "study_loan_repayment",
        "study-loan-repayment: compulsory_repayment; nil when not composed",
    ),
    (
        "total_before_credits",
        "income_tax_after_offsets + medicare_levy + medicare_levy_surcharge + study_loan_repayment",
    ),
    (
        "division_293_tax",
        "division-293: division_293_tax; nil when not composed; assessed on its own notice, so not in total_before_credits",
    ),
];

/// A foreign resident's lines that differ from [`WORKING`].
const FOREIGN_WORKING: [(&str, &str); 4] = [
    ("basic_income_tax", "foreign-resident-tax: basic_income_tax"),
    (
        "low_income_tax_offset_applied",
        "nil: ITAA 1997 s 61-110(1)(a) gives the offset only to a person resident at some time in the year",
    ),
    (
        "medicare_levy",
        "nil: ITAA 1936 s 251S(1)(a) levies the Medicare levy only on a person resident at some time in the year",
    ),
    (
        "medicare_levy_surcharge",
        "nil: the surcharge increases the Medicare levy, which a foreign resident does not pay",
    ),
];

/// `residency`: whether the person is a foreign resident, who gives no input
/// for a part not composed for one; a part-year resident's inputs are checked
/// ([`check_part_year`]) and working holiday makers are refused.
fn check_residency(v: &Value) -> Result<bool, Refusal> {
    let reason = match v.get("residency").map(|r| r.as_str()) {
        None => return Err(Refusal::new("input.missing_field", "residency is required")),
        Some(Some("full_year_resident")) => return not_part_year(v, "full_year_resident"),
        Some(Some("part_year_resident")) => return check_part_year(v).map(|()| false),
        Some(Some("foreign_resident")) => {
            not_part_year(v, "foreign_resident")?;
            return match NOT_FOR_FOREIGN.iter().find(|(c, ..)| v.get(*c).is_some()) {
                Some((command, code, why)) => Err(Refusal::new(
                    code,
                    format!("{command} is not composed for a foreign resident: {why}"),
                )),
                None => Ok(true),
            };
        }
        Some(Some("working_holiday_maker")) => {
            "a working holiday maker's income is taxed at the working holiday maker rates, which no worksheet here works out"
        }
        Some(_) => {
            return Err(Refusal::new(
                "input.residency_invalid",
                "residency must be full_year_resident, part_year_resident, working_holiday_maker or foreign_resident",
            ));
        }
    };
    Err(Refusal::new(
        "estimate.residency_unsupported",
        format!(
            "{COMMAND} composes a full-year or part-year resident or a full-year foreign resident only: {reason}"
        ),
    ))
}

/// Refuse a field the composition does not take, a shared input given again
/// inside a part, and a field a part does not take, before any part runs.
#[expect(
    clippy::too_many_lines,
    reason = "cohesive statutory calculation routine keeping rule branches together"
)]
fn check_fields(v: &Value) -> Result<(), Refusal> {
    let taken = |key: &str| {
        matches!(
            key,
            "residency" | "tax_withheld" | "pays_in_year" | BONUS | "net_labour_income"
        ) || INCOME_INPUTS.contains(&key)
            || PART_YEAR_INPUTS.contains(&key)
            || SHARED.contains(&key)
            || PAY_PARTS.contains(&key)
            || PARTS.iter().any(|(c, ..)| *c == key && takes_object(c))
            || OFFSETS.iter().any(|(c, ..)| *c == key)
            || key == PHI
    };
    let object = v.as_object().into_iter().flatten();
    if let Some((key, _)) = object.clone().find(|(k, _)| !taken(k)) {
        return Err(Refusal::new(
            "input.field_unknown",
            format!("{key} is not an input of {COMMAND}"),
        ));
    }
    for (command, input) in object {
        let entries = match input.as_array() {
            Some(list) if command == OFFSETS[1].0 => list.iter().collect(),
            _ => vec![input],
        };
        let keys = || {
            entries
                .iter()
                .filter_map(|e| e.as_object())
                .flat_map(|o| o.keys())
        };
        let given_once = |k: &String| {
            SHARED.contains(&k.as_str()) || (command == "medicare-levy" && k == "sapto_entitled")
        };
        if let Some(key) = keys().find(|k| given_once(k)) {
            return Err(Refusal::new(
                "input.field_unknown",
                format!(
                    "{key} is not an input of {command} within {COMMAND}: it is given once, for every part"
                ),
            ));
        }
        if command == PHI
            && let Some(key) = keys().find(|k| PHI_FROM_SURCHARGE.contains(&k.as_str()))
        {
            return Err(Refusal::new(
                "input.field_unknown",
                format!(
                    "{key} is not an input of {PHI} within {COMMAND}: it comes from medicare-levy-surcharge"
                ),
            ));
        }
        if command == ZONE
            && let Some(key) = keys().find(|k| *k == OFFSETS[1].1)
        {
            return Err(Refusal::new(
                "input.field_unknown",
                format!(
                    "{key} is not an input of {ZONE} within {COMMAND}: it comes from {}",
                    OFFSETS[1].0
                ),
            ));
        }
        if command == BONUS
            && let Some(key) = keys().find(|k| BONUS_FROM_PAY.contains(&k.as_str()))
        {
            return Err(Refusal::new(
                "input.field_unknown",
                format!(
                    "{key} is not an input of {BONUS} within {COMMAND}: it comes from the regular pay's part"
                ),
            ));
        }
        if let Some(key) = keys().find(|k| !takes(command, k)) {
            return Err(Refusal::new(
                "input.field_unknown",
                format!("{key} is not an input of {command}"),
            ));
        }
    }
    Ok(())
}

fn family_mismatch(message: String) -> Result<(), Refusal> {
    Err(Refusal::new("estimate.family_mismatch", message))
}

/// An amount given as a JSON string or number, or `None`.
fn given_amount(x: &Value) -> Option<Decimal> {
    let text = x.as_str().map_or_else(|| x.to_string(), str::to_owned);
    Decimal::parse(&text).ok()
}

/// The invalid carer dependants listed describe one person and one family:
/// the same adjusted taxable income for the person (ITAA 1997 s 61-20(1)(a)),
/// the same spouse income and days for each dependant who is not the spouse
/// (s 61-20(1)(b) and (2)), and that income whenever the spouse is listed too,
/// equal to the spouse's own when maintained all year (s 61-45(a)).
fn check_dependants(list: &[Value], year_days: i64) -> Result<(), Refusal> {
    let command = OFFSETS[1].0;
    let differ = |a: &Value, b: &Value| match (given_amount(a), given_amount(b)) {
        (Some(a), Some(b)) => matches!(a.equals(&b), Ok(false)),
        _ => a != b,
    };
    let key = "adjusted_taxable_income";
    if list.iter().any(|d| differ(&d[key], &list[0][key])) {
        return family_mismatch(format!(
            "{command} gives different {key} for the same person (ITAA 1997 s 61-20(1)(a))"
        ));
    }
    let (spouse, others): (Vec<&Value>, Vec<&Value>) =
        list.iter().partition(|d| d["dependant"] == "spouse");
    // Each worksheet has already checked the day counts. Omission means all year.
    let days = |value: &Value| value.as_i64().unwrap_or(year_days);
    for key in ["spouse_adjusted_taxable_income", "spouse_days"] {
        if others.iter().skip(1).any(|d| match key {
            "spouse_days" => days(&d[key]) != days(&others[0][key]),
            _ => differ(&d[key], &others[0][key]),
        }) {
            return family_mismatch(format!(
                "{command} gives different {key} for the dependants who are not the spouse (ITAA 1997 s 61-20(1)(b) and (2))"
            ));
        }
    }
    if let (Some(spouse), Some(other)) = (spouse.first(), others.first()) {
        let income = &other["spouse_adjusted_taxable_income"];
        let maintained = days(&spouse["days"]);
        if maintained > days(&other["spouse_days"]) {
            return family_mismatch(format!(
                "{command} gives more days maintaining the spouse than spouse_days for the other dependants"
            ));
        }
        if income.is_null()
            || (maintained == year_days
                && differ(income, &spouse["dependant_adjusted_taxable_income"]))
        {
            return family_mismatch(format!(
                "{command} lists the spouse, so each other dependant gives the spouse's adjusted taxable income for the year as spouse_adjusted_taxable_income (ITAA 1997 ss 61-20(1)(b) and 61-45(a))"
            ));
        }
    }
    Ok(())
}

/// The parts describe one family: a spouse in each part or in none, one spouse
/// taxable income, and no dependants without a spouse, a case the surcharge
/// worksheet excludes (Medicare Levy Act 1986 s 8C). Each part's scope already
/// rules out a change of spouse during the year.
fn check_family(v: &Value) -> Result<(), Refusal> {
    let levy = &v["medicare-levy"];
    let mut spouse = vec![
        ("medicare-levy", levy.get("spouse_taxable_income").is_some()),
        (
            "medicare-levy-surcharge",
            v["medicare-levy-surcharge"]
                .get("spouse_income_for_surcharge_purposes")
                .is_some(),
        ),
    ];
    if let Some(status) = v[SAPTO]["status"].as_str() {
        spouse.push((SAPTO, status != "single"));
    }
    if let Some((other, _)) = spouse.iter().find(|(_, s)| *s != spouse[0].1) {
        let (with, without) = if spouse[0].1 {
            (spouse[0].0, *other)
        } else {
            (*other, spouse[0].0)
        };
        return family_mismatch(format!(
            "{with} states a spouse and {without} does not: the parts must describe the same family"
        ));
    }
    let dependants = levy["dependant_offset_entitled"] == json!(true)
        || levy["dependent_children"].as_i64().is_some_and(|n| n > 0);
    if dependants && !spouse[0].1 {
        return family_mismatch(
            "medicare-levy states dependants without a spouse, which medicare-levy-surcharge excludes (Medicare Levy Act 1986 s 8C)".into(),
        );
    }
    let spouse_income = |part: &Value| given_amount(&part["spouse_taxable_income"]);
    if let (Some(a), Some(b)) = (spouse_income(levy), spouse_income(&v[SAPTO]))
        && matches!(a.equals(&b), Ok(false))
    {
        return family_mismatch(format!(
            "medicare-levy and {SAPTO} give different spouse_taxable_income: {a} and {b}"
        ));
    }
    Ok(())
}

/// Check the zone worksheet's validated dependants against the shared facts.
/// Section 8(5) of the Medicare Levy Act counts either spouse's dependants.
/// For a single person s 8(6) also requires family tax benefit, which the
/// zone worksheet does not establish. The surcharge has its own test.
fn check_zone_family(v: &Value, zone: &Value) -> Result<(), Refusal> {
    let dependants = zone["dependants"].as_array().expect("zone dependant lines");
    if v["residency"] == "foreign_resident" && !dependants.is_empty() {
        return Err(Refusal::new(
            "estimate.residency_unsupported",
            "zone-tax-offset: a full-year foreign resident cannot claim dependant notional offsets (ITAA 1997 s 961-5(1)(b))",
        ));
    }
    if v[ZONE]["sole_parent_days"].as_i64().is_some_and(|n| n > 0) {
        return family_mismatch(
            "zone-tax-offset: sole parent days require no spouse under this worksheet (ITAA 1997 s 961-55) and the estimate excludes sole parents entitled to the family levy test".into(),
        );
    }
    let levy = &v["medicare-levy"];
    if levy.get("spouse_taxable_income").is_some() {
        let mut count = 0;
        for line in dependants {
            let amount = line["notional_tax_offset"]
                .as_str()
                .expect("dependant amount");
            if !Decimal::parse(amount).map_err(signal)?.is_zero() {
                count += 1;
            }
        }
        if count > levy["dependent_children"].as_i64().unwrap_or(0) {
            return family_mismatch(format!(
                "zone-tax-offset gives {count} positive dependant offsets, more than the couple's medicare-levy dependent_children (Medicare Levy Act 1986 s 8(5))"
            ));
        }
    }
    Ok(())
}

/// The surcharge worksheet's scope excludes anyone in a Medicare levy
/// exemption category at any time in the year.
fn check_exemption(v: &Value) -> Result<(), Refusal> {
    let exempt = [
        "medicare_levy_exemption_full_days",
        "medicare_levy_exemption_half_days",
    ]
    .iter()
    .any(|key| {
        v["medicare-levy"][key]
            .as_i64()
            .is_some_and(|days| days > 0)
    });
    if exempt && v.get("medicare-levy-surcharge").is_some() {
        return Err(Refusal::new(
            "estimate.surcharge_with_exemption",
            "medicare-levy-surcharge excludes a person in a Medicare levy exemption category at any time in the year, and medicare-levy gives exemption days",
        ));
    }
    Ok(())
}

/// One part's input: its own inputs, if any, with the shared ones added.
fn part_input(v: &Value, command: &str, with_income: bool) -> Value {
    let mut input = if takes_object(command) {
        v[command].clone()
    } else {
        json!({})
    };
    if let Some(object) = input.as_object_mut() {
        for key in SHARED {
            if key != "taxable_income" || with_income {
                object.insert(key.into(), v[key].clone());
            }
        }
    }
    input
}

/// Run each part in turn: its result, or the part's own refusal under its name.
fn run_parts(v: &Value, foreign: bool) -> Result<Map<String, Value>, Refusal> {
    let mut results = Map::new();
    for (command, required, with_income, _) in PARTS {
        let Some(command) = part_for(command, foreign) else {
            continue;
        };
        if (!required && v.get(command).is_none())
            || (command == "medicare-levy-surcharge" && part_year(v))
        {
            continue;
        }
        if required && takes_object(command) && v.get(command).is_none() {
            return Err(Refusal::new(
                "input.missing_field",
                format!("{command} is required"),
            ));
        }
        let mut input = part_input(v, command, with_income);
        // A part-year resident's tax-free threshold (Income Tax Rates Act 1986
        // s 20(1)): only a part-year resident gives these.
        if command == "resident-tax"
            && let Some(object) = input.as_object_mut()
        {
            for key in PART_YEAR_INPUTS {
                if let Some(value) = v.get(key) {
                    object.insert(key.into(), value.clone());
                }
            }
        }
        // The Medicare levy's SAPTO thresholds follow the final offset worked
        // out above: an actual SAPTO entitlement of at least $1, not merely
        // passing the s 160AAAA joint income test.
        if command == "medicare-levy"
            && let (Some(object), Some(sapto)) = (input.as_object_mut(), results.get(SAPTO))
        {
            let amount = sapto["amounts"]["seniors_pensioners_tax_offset"].as_str();
            let entitled = amount
                .and_then(|a| Decimal::parse(a).ok())
                .is_some_and(|a| Decimal::from_int(1).le(&a).unwrap_or(false));
            object.insert("sapto_entitled".into(), json!(entitled));
        }
        let result = run_part(command, &input)?;
        results.insert(command.into(), result);
    }
    Ok(results)
}

/// The rebate part, when given: its own inputs, the shared ones and the
/// surcharge part's income figures.
fn run_private_health(v: &Value, results: &mut Map<String, Value>) -> Result<(), Refusal> {
    let Some(given) = v.get(PHI) else {
        return Ok(());
    };
    let mut input = given.clone();
    if let Some(object) = input.as_object_mut() {
        for key in ["year", "scope_confirmed"] {
            object.insert(key.into(), v[key].clone());
        }
        for key in PHI_FROM_SURCHARGE {
            if let Some(value) = v["medicare-levy-surcharge"].get(key) {
                object.insert(key.into(), value.clone());
            }
        }
    }
    let result = evaluate_coded(PHI, &input)
        .map_err(|r| Refusal::new(r.code, format!("{PHI}: {}", r.message)))?;
    results.insert(PHI.into(), result);
    Ok(())
}

/// Each offset in [`OFFSETS`] given, with the shared inputs other than taxable income,
/// refusing the beneficiary tax offset beside SAPTO (ITAA 1936 s 160AAA(4)).
fn run_offsets(v: &Value, results: &mut Map<String, Value>) -> Result<(), Refusal> {
    if v.get(BENEFICIARY).is_some() && v.get(SAPTO).is_some() {
        return Err(Refusal::new(
            "estimate.offsets_exclusive",
            format!(
                "{BENEFICIARY} is not composed beside {SAPTO}: a person entitled to both gets only one, the greater where they differ (ITAA 1936 s 160AAA(4)), which neither worksheet compares"
            ),
        ));
    }
    for (command, ..) in OFFSETS {
        if v.get(command).is_none() {
            continue;
        }
        let mut input = part_input(v, command, false);
        // The zone offset's base counts the invalid carer offset worked out
        // above, the entitlement rather than the part applied (s 79A(4)).
        let (carer, key, ..) = OFFSETS[1];
        if command == ZONE
            && let (Some(object), Some(result)) = (input.as_object_mut(), results.get(carer))
        {
            let entitlement = if result.is_array() {
                json!(amount(results, carer, key)?.to_string())
            } else {
                result["amounts"][key].clone()
            };
            object.insert(key.into(), entitlement);
        }
        let result = match v[command].as_array() {
            Some(list) if command == carer => run_dependants(v, list)?,
            _ => run_part(command, &input)?,
        };
        if command == ZONE {
            check_zone_family(v, &result)?;
        }
        results.insert(command.into(), result);
    }
    Ok(())
}

/// The invalid carer offset for each dependant listed, one individual each
/// (ITAA 1997 s 61-10(5)), with the estimate's year and scope. Each runs the
/// worksheet unchanged, so each has its own income limit (s 61-20(1)). It
/// refuses an empty list and more than one spouse: s 61-15 counts one spouse
/// at a time, and for successive spouses s 61-20(3) adds each other spouse's
/// income, which the worksheet does not take.
fn run_dependants(v: &Value, list: &[Value]) -> Result<Value, Refusal> {
    let command = OFFSETS[1].0;
    let spouses = list.iter().filter(|d| d["dependant"] == "spouse").count();
    if list.is_empty() || spouses > 1 {
        return Err(Refusal::new(
            "estimate.carer_dependants_invalid",
            format!(
                "{command} takes a list of one or more dependants, at most one of them the spouse: ITAA 1997 s 61-15 counts one spouse at a time, and for successive spouses s 61-20(3) adds each other spouse's adjusted taxable income, which the worksheet does not take"
            ),
        ));
    }
    let mut results = Vec::new();
    for (n, given) in list.iter().enumerate() {
        let mut input = given.clone();
        if let Some(object) = input.as_object_mut() {
            for key in ["year", "scope_confirmed"] {
                object.insert(key.into(), v[key].clone());
            }
        }
        let result = evaluate_coded(command, &input).map_err(|r| {
            Refusal::new(
                r.code,
                format!("{command} dependant {}: {}", n + 1, r.message),
            )
        })?;
        results.push(result);
    }
    let year = v["year"].as_str().expect("validated income year");
    check_dependants(list, engine::income_year_days(year))?;
    Ok(Value::Array(results))
}

/// A part's amount, or nil when the part was not composed; for a list of
/// results, the sum of their amounts.
fn amount(results: &Map<String, Value>, command: &str, key: &str) -> Result<Decimal, Refusal> {
    let Some(result) = results.get(command) else {
        return Ok(Decimal::from_int(0));
    };
    let parse = |one: &Value| {
        let text = one["amounts"][key]
            .as_str()
            .expect("a composed part gives its amount");
        Decimal::parse(text).map_err(signal)
    };
    let Some(list) = result.as_array() else {
        return parse(result);
    };
    let mut total = Decimal::from_int(0);
    for one in list {
        total = total.add(&parse(one)?).map_err(signal)?;
    }
    Ok(total)
}

fn calc(r: Result<Decimal, Signal>) -> Result<Decimal, Refusal> {
    r.map_err(signal)
}

fn lesser(a: Decimal, b: Decimal) -> Result<Decimal, Refusal> {
    Ok(if a.lt(&b).map_err(signal)? { a } else { b })
}

/// The composed amounts, in [`WORKING`]'s order, the working Australians tax
/// offset applied: `wato` up to basic income tax, before every other offset
/// (ITAA 1997 s 63-10(1) item 3), and each of [`OFFSETS`] applied, nil when
/// not composed.
fn compose_amounts(
    results: &Map<String, Value>,
    foreign: bool,
    wato: &Decimal,
) -> Result<([Decimal; 9], Decimal, [Decimal; 3]), Refusal> {
    let part = |i: usize| match part_for(PARTS[i].0, foreign) {
        Some(command) => amount(results, command, PARTS[i].3),
        None => Ok(Decimal::from_int(0)),
    };
    let offset = |i: usize| amount(results, OFFSETS[i].0, OFFSETS[i].1);
    let basic = part(0)?;
    let wato = lesser(wato.clone(), basic.clone())?;
    let less_wato = calc(basic.sub(&wato))?;
    let sapto = lesser(part(1)?, less_wato.clone())?;
    let less_sapto = calc(less_wato.sub(&sapto))?;
    let beneficiary = lesser(offset(0)?, less_sapto.clone())?;
    let less_beneficiary = calc(less_sapto.sub(&beneficiary))?;
    let lito = lesser(part(2)?, less_beneficiary.clone())?;
    let less_lito = calc(less_beneficiary.sub(&lito))?;
    let carer = lesser(offset(1)?, less_lito.clone())?;
    let less_carer = calc(less_lito.sub(&carer))?;
    let zone = lesser(offset(2)?, less_carer.clone())?;
    let after = calc(less_carer.sub(&zone))?;
    let (levy, surcharge, loan) = (part(3)?, part(4)?, part(5)?);
    let total = calc(calc(calc(after.add(&levy))?.add(&surcharge))?.add(&loan))?;
    let amounts = [
        basic,
        sapto,
        lito,
        after,
        levy,
        surcharge,
        loan,
        total,
        part(6)?,
    ];
    Ok((amounts, wato, [beneficiary, carer, zone]))
}

/// Each offset in [`OFFSETS`] composed: its applied line, and its name in the
/// lines it reduces.
fn add_offset_lines(
    parts: &mut Vec<(&'static str, String, Decimal)>,
    results: &Map<String, Value>,
    applied: [Decimal; 3],
) {
    for ((command, _, key, line, before), applied) in OFFSETS.into_iter().zip(applied) {
        if !results.contains_key(command) {
            continue;
        }
        for (k, working, _) in parts.iter_mut() {
            if *k == "income_tax_after_offsets" {
                *working = if before == *k {
                    format!("{working} - {key}")
                } else {
                    working.replacen(before, &format!("{key} - {before}"), 1)
                };
            } else if *k == "low_income_tax_offset_applied" && before == *k {
                *working = working.replacen(LITO_ITEM, &format!(" - {key}{LITO_ITEM}"), 1);
            }
        }
        let line = if results[command].is_array() {
            line.replacen(": ", ": the sum of each dependant's ", 1)
        } else {
            line.into()
        };
        let at = parts.iter().position(|(k, ..)| *k == before);
        parts.insert(at.expect("a WORKING line"), (key, line, applied));
    }
}

/// For a resident from 2027-28, net labour income (given, or worked out from
/// `income`'s labour inputs) and the working Australians tax offset on it,
/// with the line saying where net labour income came from; `None` otherwise,
/// when `net_labour_income` is refused.
fn working_australians_offset(
    v: &Value,
    foreign: bool,
    income: Option<&[Decimal; 4]>,
) -> Result<Option<(Decimal, Decimal, &'static str)>, Refusal> {
    let applies = !foreign && v["year"].as_str().is_some_and(|year| year >= WATO_FROM);
    let given = signed_whole_dollars(v, "net_labour_income")?;
    if !applies {
        return match given {
            Some(_) => Err(Refusal::new(
                "input.field_unknown",
                format!(
                    "net_labour_income is not an input of {COMMAND} here: the working Australians tax offset (ITAA 1997 s 61-155) is for a resident from 2027-28"
                ),
            )),
            None => Ok(None),
        };
    }
    let (net, line) = match (given, income) {
        (Some(net), _) => (net, WATO_WORKING[0].1),
        (None, Some(lines)) => {
            let labour = amount_input(v, "assessable_labour_income", false)?.expect("given");
            let work = amount_input(v, "work_related_deductions", false)?
                .unwrap_or_else(|| Decimal::from_int(0));
            let net = calc(calc(labour.sub(&work))?.sub(&lines[1]))?;
            (net, NET_LABOUR_WORKED)
        }
        (None, None) => {
            return Err(Refusal::new(
                "input.missing_field",
                "net_labour_income is required with taxable_income for a resident from 2027-28: the working Australians tax offset (ITAA 1997 s 61-160) is worked out on it",
            ));
        }
    };
    // Net labour income can be negative (s 61-155(2)); the tax on it is then
    // nil, as it is up to the tax-free threshold.
    let taxed = greater(Decimal::from_int(0), net.clone())?;
    let facts = json!({"taxable_income": taxed.to_string(), "year": v["year"],
        "scope_confirmed": v["scope_confirmed"]});
    let tax = evaluate_coded("resident-tax", &facts)
        .map_err(|r| Refusal::new(r.code, format!("resident-tax: {}", r.message)))?;
    let tax = Decimal::parse(
        tax["amounts"]["basic_income_tax"]
            .as_str()
            .expect("an amount"),
    )
    .map_err(signal)?;
    let offset = lesser(Decimal::from_int(WATO_MAXIMUM), tax)?;
    Ok(Some((net, offset, line)))
}

/// An optional whole-dollar amount that may be negative, as net labour income
/// can be (ITAA 1997 s 61-155(2) sets no floor).
fn signed_whole_dollars(v: &Value, key: &str) -> Result<Option<Decimal>, Refusal> {
    let refused = |e: engine::Error| Refusal::new(e.code(), e.to_string());
    let Some(given) = optional_decimal(v, key)? else {
        return Ok(None);
    };
    let amount = engine::signed_money(&given).map_err(refused)?;
    engine::whole_dollars(&amount, key).map_err(refused)?;
    Ok(Some(amount))
}

/// An optional amount input, refused as every worksheet refuses an amount,
/// and as a whole number of dollars unless `cents`.
fn amount_input(v: &Value, key: &str, cents: bool) -> Result<Option<Decimal>, Refusal> {
    let refused = |e: engine::Error| Refusal::new(e.code(), e.to_string());
    let Some(given) = optional_decimal(v, key)? else {
        return Ok(None);
    };
    let amount = engine::money(&given).map_err(refused)?;
    if !cents {
        engine::whole_dollars(&amount, key).map_err(refused)?;
    }
    Ok(Some(amount))
}

fn greater(a: Decimal, b: Decimal) -> Result<Decimal, Refusal> {
    Ok(if a.lt(&b).map_err(signal)? { b } else { a })
}

/// Taxable income worked out from `assessable_labour_income` and the inputs
/// beside it, as [`INCOME_WORKING`]'s amounts; `None` when `taxable_income`
/// is given instead, which excludes them.
fn income_from_labour(v: &Value, foreign: bool) -> Result<Option<[Decimal; 4]>, Refusal> {
    let given = |key: &str| v.get(key).is_some();
    if given("taxable_income") {
        if let Some(key) = INCOME_INPUTS.iter().find(|k| given(k)) {
            return Err(Refusal::new(
                "input.field_unknown",
                format!(
                    "{key} is not an input of {COMMAND} beside taxable_income: give taxable_income, or assessable_labour_income to work it out"
                ),
            ));
        }
        return Ok(None);
    }
    if !given(INCOME_INPUTS[0]) {
        if let Some(key) = INCOME_INPUTS[1..].iter().find(|k| given(k)) {
            return Err(Refusal::new(
                "input.missing_field",
                format!("assessable_labour_income is required with {key}"),
            ));
        }
        return Err(Refusal::new(
            "input.missing_field",
            "taxable_income or assessable_labour_income is required",
        ));
    }
    let mut inputs = Vec::new();
    for key in INCOME_INPUTS {
        inputs.push(amount_input(v, key, false)?.unwrap_or_else(|| Decimal::from_int(0)));
    }
    let [labour, other_income, work, other] = <[Decimal; 4]>::try_from(inputs).expect("4 inputs");
    let nil = Decimal::from_int(0);
    let from_2026_27 = v["year"]
        .as_str()
        .is_some_and(|year| year >= STANDARD_DEDUCTION_FROM);
    let standard = if foreign || !from_2026_27 {
        nil.clone()
    } else {
        let limit = lesser(Decimal::from_int(1000), labour.clone())?;
        greater(nil.clone(), calc(limit.sub(&work))?)?
    };
    let assessable = calc(labour.add(&other_income))?;
    let deductions = calc(calc(work.add(&standard))?.add(&other))?;
    let taxable = greater(nil, calc(assessable.sub(&deductions))?)?;
    Ok(Some([assessable, standard, deductions, taxable]))
}

/// The refund and amount payable when the total is compared with the tax
/// withheld, as [`CREDIT_WORKING`]'s amounts.
fn credit_lines(withheld: Decimal, total: &Decimal) -> Result<[Decimal; 3], Refusal> {
    let nil = Decimal::from_int(0);
    let refund = greater(nil.clone(), calc(withheld.sub(total))?)?;
    let payable = greater(nil, calc(total.sub(&withheld))?)?;
    Ok([withheld, refund, payable])
}

/// A field the estimate does not take beside another input.
fn beside(key: &str, other: &str, why: &str) -> Refusal {
    Refusal::new(
        "input.field_unknown",
        format!("{key} is not an input of {COMMAND} beside {other}: {why}"),
    )
}

/// The regular pay's part, when the tax withheld is to be worked out from it,
/// after checking the inputs that go with it: `pays_in_year`, at most one pay
/// part and Method A for a bonus, a scale for the residency given and, when
/// the withholding includes a study and training support loan component, the
/// repayment it goes towards.
fn check_pay(v: &Value, foreign: bool) -> Result<Option<&'static str>, Refusal> {
    let Some(pay) = given_pay(v)? else {
        return Ok(None);
    };
    check_bonus(v, pay)?;
    check_scale(&v[pay], pay, foreign)?;
    check_study_loan(v, pay)?;
    Ok(Some(pay))
}

/// The one regular pay's part given, with `pays_in_year` and without
/// `tax_withheld`.
fn given_pay(v: &Value) -> Result<Option<&'static str>, Refusal> {
    let mut given = PAY_PARTS.into_iter().filter(|c| v.get(*c).is_some());
    let Some(pay) = given.next() else {
        return match ["pays_in_year", BONUS]
            .into_iter()
            .find(|k| v.get(*k).is_some())
        {
            Some(key) => Err(Refusal::new(
                "input.missing_field",
                format!(
                    "payg-withholding, study-loan-withholding or seniors-pensioners-withholding is required with {key}"
                ),
            )),
            None => Ok(None),
        };
    };
    if let Some(second) = given.next() {
        return Err(beside(second, pay, "give the one regular pay"));
    }
    if v.get("tax_withheld").is_some() {
        return Err(beside(
            pay,
            "tax_withheld",
            "give tax_withheld, or a regular pay to work it out",
        ));
    }
    if v.get("pays_in_year").is_none() {
        return Err(Refusal::new(
            "input.missing_field",
            format!("pays_in_year is required with {pay}"),
        ));
    }
    Ok(Some(pay))
}

/// Method A here takes a Schedule 1, 8 or 9 pay with none of the payee's
/// declared Schedule 1 adjustments, so its amounts at steps 2 and 5 are the
/// regular pay's.
fn check_bonus(v: &Value, pay: &str) -> Result<(), Refusal> {
    if v.get(BONUS).is_none() {
        return Ok(());
    }
    let declared = DECLARED
        .into_iter()
        .find(|k| v[pay].get(*k).is_some_and(|value| *value != json!(false)));
    match declared {
        Some(key) => Err(beside(
            BONUS,
            &format!("{pay} with {key}"),
            "Method A here works the bonus out without the tax offsets, Medicare levy adjustment and extra pay amount a payee declares",
        )),
        None => Ok(()),
    }
}

/// A scale for the residency given: 3, or 4 with `foreign_resident`, for a
/// foreign resident, and the others for a resident.
fn check_scale(part: &Value, pay: &str, foreign: bool) -> Result<(), Refusal> {
    let Some(scale) = part["scale"].as_i64().filter(|s| (1..=6).contains(s)) else {
        return Ok(());
    };
    let foreign_scale = scale == 3 || (scale == 4 && part["foreign_resident"] == json!(true));
    if foreign_scale == foreign {
        return Ok(());
    }
    let (payee, residency) = if foreign_scale {
        ("a foreign resident", "full_year_resident")
    } else {
        ("an Australian resident", "foreign_resident")
    };
    Err(Refusal::new(
        "estimate.scale_mismatch",
        format!("{pay} scale {scale} is for {payee} payee, and residency is {residency}"),
    ))
}

/// A pay with a study loan: a year whose Schedule 8 coefficients applied from
/// 1 July, so one pay stands for every pay, and the repayment its component
/// goes towards.
fn check_study_loan(v: &Value, pay: &str) -> Result<(), Refusal> {
    if pay != "study-loan-withholding" && v[pay]["study_loan"] != json!(true) {
        return Ok(());
    }
    let changed = STUDY_LOAN_WITHHOLDING_FROM
        .iter()
        .find(|(year, _)| v["year"] == *year)
        .filter(|(_, from)| !from.ends_with("-07-01"));
    if let Some((year, from)) = changed {
        return Err(Refusal::new(
            "period.unsupported",
            format!(
                "{pay} with a study loan does not give the tax withheld for {year}: its Schedule 8 coefficients changed on {from}, and this estimate takes no year whose coefficients changed after 1 July; give tax_withheld"
            ),
        ));
    }
    if v.get("study-loan-repayment").is_none() {
        return Err(Refusal::new(
            "input.missing_field",
            format!(
                "study-loan-repayment is required with {pay}: the withholding includes a study and training support loan component"
            ),
        ));
    }
    Ok(())
}

/// A part's result, its refusal named by the part's command.
fn run_part(command: &str, input: &Value) -> Result<Value, Refusal> {
    evaluate_coded(command, input)
        .map_err(|r| Refusal::new(r.code, format!("{command}: {}", r.message)))
}

/// `pays_in_year`, at most the most pays of the regular pay's period, and all
/// of them with Schedule 1's additional amount for a year of 53 weekly or 27
/// fortnightly pays.
fn pays_in_year(v: &Value, pay: &str, regular: &Value) -> Result<i64, Refusal> {
    let period = regular["period"].as_str().and_then(|p| p.split(' ').nth(1));
    let most = MOST_PAYS
        .iter()
        .find(|(p, _)| Some(*p) == period)
        .map(|(_, n)| *n)
        .expect("a pay part gives its pay period");
    let pays = v["pays_in_year"]
        .as_i64()
        .filter(|n| (1..=most).contains(n));
    let Some(pays) = pays else {
        return Err(Refusal::new(
            "input.pay_periods_invalid",
            format!(
                "pays_in_year must be an integer from 1 to {most} for {} pays.",
                period.unwrap_or_default()
            ),
        ));
    };
    if v[pay]["extra_pay_withholding"] == json!(true) && pays != most {
        return Err(Refusal::new(
            "input.pay_periods_invalid",
            format!(
                "pays_in_year must be {most} with extra_pay_withholding, the additional amount for a year of {most} {} pays.",
                period.unwrap_or_default()
            ),
        ));
    }
    Ok(pays)
}

/// Method A's input: the bonus with the regular pay's earnings, period,
/// table selection (Schedule 1 scale or Schedule 9 status, Medicare levy
/// exemption and declaration confirmation), study loan and pay date.
fn bonus_input(v: &Value, pay: &str) -> Value {
    let mut input = part_input(v, BONUS, false);
    if !input.is_object() {
        // The part's own refusal says so.
        return input;
    }
    for key in BONUS_FROM_PAY {
        if let Some(value) = v[pay].get(key) {
            input[key] = value.clone();
        }
    }
    if pay == "seniors-pensioners-withholding" {
        input["study_loan"] = v[pay]
            .get("study_loan")
            .cloned()
            .unwrap_or_else(|| json!(false));
        input["schedule_9_declaration_confirmed"] = json!(true);
    } else {
        input["study_loan"] = json!(pay == "study-loan-withholding");
    }
    input
}

/// The year's tax withheld worked out from the regular pay's part: its
/// withholding for one pay, times `pays_in_year`, plus Method A's withholding
/// on a bonus. Returns the lines before `refund`, and adds each part's result
/// to `results`.
fn worked_withholding(
    v: &Value,
    pay: &'static str,
    results: &mut Map<String, Value>,
) -> Result<Vec<(&'static str, String, Decimal)>, Refusal> {
    let regular = run_part(pay, &part_input(v, pay, false))?;
    let pays = pays_in_year(v, pay, &regular)?;
    results.insert(pay.into(), regular);
    let per_pay = amount(results, pay, "withholding")?;
    let mut withheld = calc(per_pay.mul(&Decimal::from_int(pays)))?;
    let mut lines = vec![(
        "withholding_per_pay",
        format!("{pay}: withholding, for one of the pays_in_year regular pays"),
        per_pay,
    )];
    let mut working = "pays_in_year x withholding_per_pay".to_string();
    if v.get(BONUS).is_some() {
        results.insert(BONUS.into(), run_part(BONUS, &bonus_input(v, pay))?);
        let extra = amount(results, BONUS, "withholding_on_additional_payment")?;
        withheld = calc(withheld.add(&extra))?;
        lines.push((
            "additional_payment_withholding",
            format!(
                "{BONUS}: withholding_on_additional_payment, paid with one of the regular pays"
            ),
            extra,
        ));
        working.push_str(" + additional_payment_withholding");
    }
    lines.push((
        "tax_withheld",
        format!("{working}: the amounts withheld from salary, wages and bonuses (TAA 1953 Sch 1 s 12-35), a credit once assessed (s 18-15(1))"),
        withheld,
    ));
    Ok(lines)
}

/// `personal-tax-estimate`: the composed amounts, where each came from, and
/// every part's own result.
#[expect(
    clippy::too_many_lines,
    reason = "cohesive statutory calculation routine keeping rule branches together"
)]
pub fn compose(v: &Value) -> Result<Value, Refusal> {
    check_fields(v)?;
    let foreign = check_residency(v)?;
    check_family(v)?;
    check_exemption(v)?;
    let pay = check_pay(v, foreign)?;
    let income = income_from_labour(v, foreign)?;
    let wato = working_australians_offset(v, foreign, income.as_ref())?;
    let given_withheld = amount_input(v, "tax_withheld", true)?;
    let mut facts = v.clone();
    if let Some(lines) = &income {
        facts["taxable_income"] = json!(lines[3].to_string());
    }
    let mut results = run_parts(&facts, foreign)?;
    run_offsets(v, &mut results)?;
    run_private_health(v, &mut results)?;
    let offset = wato.as_ref().map_or(Decimal::from_int(0), |w| w.1.clone());
    let (mut composed, wato_applied, applied) = compose_amounts(&results, foreign, &offset)?;
    // The rebate's offset and excess, which move the total.
    let phi = if results.contains_key(PHI) {
        let offset = amount(&results, PHI, PHI_WORKING[0].0)?;
        let excess = amount(&results, PHI, PHI_WORKING[1].0)?;
        let total = composed[7].add(&excess).and_then(|t| t.sub(&offset));
        composed[7] = total.map_err(signal)?;
        Some((offset, excess))
    } else {
        None
    };
    // A worked-out tax withheld carries its own working, in place of the
    // first credit line's.
    let (pay_lines, withheld) = match pay {
        Some(pay) => {
            let lines = worked_withholding(v, pay, &mut results)?;
            let withheld = lines.last().expect("the tax withheld").2.clone();
            (lines, Some(withheld))
        }
        None => (Vec::new(), given_withheld),
    };
    let credits = match withheld {
        Some(withheld) => Some(credit_lines(withheld, &composed[7])?),
        None => None,
    };
    let mut part_working: Vec<(&str, &str)> = WORKING.to_vec();
    let overrides = match (foreign, &wato) {
        (true, _) => FOREIGN_WORKING.as_slice(),
        (false, Some(_)) => WATO_PART_WORKING.as_slice(),
        (false, None) if part_year(v) => PART_YEAR_WORKING.as_slice(),
        (false, None) => &[],
    };
    for (key, line) in overrides {
        let at = part_working.iter().position(|(k, _)| k == key);
        part_working[at.expect("a WORKING line")].1 = *line;
    }
    let mut parts: Vec<(&str, String, Decimal)> = part_working
        .into_iter()
        .zip(composed)
        .map(|((key, line), value)| (key, line.into(), value))
        .collect();
    if let Some((net, offset, net_line)) = wato {
        let [net_key, offset_line, applied_line] = WATO_WORKING;
        let wato_lines = [
            (net_key.0, net_line.into(), net),
            (offset_line.0, offset_line.1.into(), offset),
            (applied_line.0, applied_line.1.into(), wato_applied),
        ];
        parts.splice(1..1, wato_lines);
    }
    add_offset_lines(&mut parts, &results, applied);
    if let Some((offset, excess)) = phi {
        let at = parts
            .iter()
            .position(|(key, ..)| *key == PHI_WORKING[2].0)
            .expect("the total");
        parts[at].1 = PHI_WORKING[2].1.into();
        let [offset_line, excess_line, _] = PHI_WORKING;
        let phi_lines = [
            (offset_line.0, offset_line.1.into(), offset),
            (excess_line.0, excess_line.1.into(), excess),
        ];
        parts.splice(at..at, phi_lines);
    }
    let skip = usize::from(pay.is_some());
    let lines = income
        .into_iter()
        .flat_map(|lines| INCOME_WORKING.into_iter().zip(lines))
        .map(|((key, line), value)| (key, line.to_string(), value))
        .chain(parts)
        .chain(pay_lines)
        .chain(credits.into_iter().flat_map(|lines| {
            CREDIT_WORKING
                .into_iter()
                .zip(lines)
                .skip(skip)
                .map(|((key, line), value)| (key, line.to_string(), value))
        }));
    let (mut amounts, mut working) = (Map::new(), Map::new());
    for (key, line, value) in lines {
        let cents = value.cents().map_err(signal)?;
        amounts.insert(key.into(), json!(cents.to_string()));
        working.insert(key.into(), json!(line));
    }
    let not_composed: Vec<&str> = PARTS
        .iter()
        .map(|&(c, ..)| part_for(c, foreign).unwrap_or(c))
        .filter(|c| !results.contains_key(*c))
        .collect();
    let basic = &results[part_for("resident-tax", foreign).expect("basic tax")];
    let mut scope = if OFFSETS[..2].iter().any(|(c, ..)| results.contains_key(*c)) {
        format!("{SCOPE} {OFFSETS_SCOPE}")
    } else {
        SCOPE.into()
    };
    if results.get(OFFSETS[1].0).is_some_and(Value::is_array) {
        scope = scope.replacen("for one dependant", DEPENDANTS_SCOPE, 1);
    }
    if results.contains_key(ZONE) {
        scope = format!("{scope} {ZONE_SCOPE}");
    }
    Ok(json!({
        "ok": true,
        "engine": basic["engine"],
        "engine_version": basic["engine_version"],
        "calculation": "personal_tax_estimate",
        "period": basic["period"],
        "residency": v["residency"],
        "amounts": amounts,
        "working": working,
        "not_composed": not_composed,
        "components": results,
        "scope": scope,
        "sources": SOURCES,
        "source_checked": "2026-11-16",
        "warnings": [
            "Operator-confirmed facts and scope; eligibility is not independently verified.",
            "Worksheet only, not advice, an assessment or a lodgment. Obtain human review.",
            "Each part's own warnings are in its result under components.",
        ],
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_full_year_of_spouse_maintenance_can_be_366_days() {
        let scope = json!({"year": "2023-24", "scope_confirmed": true});
        let mut spouse = json!({"dependant": "spouse", "adjusted_taxable_income": "60000",
            "dependant_adjusted_taxable_income": "2282", "days": 365});
        let other = json!({"dependant": "other", "adjusted_taxable_income": "60000",
            "dependant_adjusted_taxable_income": "0", "spouse_adjusted_taxable_income": "3000"});
        run_dependants(&scope, &[spouse.clone(), other.clone()]).unwrap();
        spouse["days"] = json!(366);
        let refusal = run_dependants(&scope, &[spouse, other]).unwrap_err();
        assert_eq!(refusal.code, "estimate.family_mismatch");
    }

    #[test]
    fn a_decimal_signal_is_refused_with_its_code_and_name() {
        let refusal = signal(Signal::DivisionByZero);
        assert_eq!(refusal.code, "decimal.division_by_zero");
        assert_eq!(refusal.message, "decimal.DivisionByZero");
    }

    #[test]
    fn a_missing_part_object_stays_missing_for_the_part_to_refuse() {
        assert_eq!(part_input(&json!({}), "medicare-levy", false), Value::Null);
    }

    #[test]
    fn a_private_health_input_that_is_not_an_object_is_refused_by_its_part() {
        let refusal = run_private_health(&json!({PHI: 5}), &mut Map::new()).unwrap_err();
        assert!(
            refusal
                .message
                .starts_with("private-health-insurance-rebate: ")
        );
    }
}
