// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use super::super::Example::{Flag, Json, Text, Whole};
use super::Periods::Fixed;
use super::{NO_EVIDENCE, Worksheet, YEARS_2020_TO_2027, evidence};

pub(crate) static TOFA_ACCRUALS: Worksheet = Worksheet {
    kind: "tofa_accruals",
    // ITAA 1997 Division 230 as compiled on 1 October 2026, read on 26
    // November 2026: the year the taxpayer starts to have the arrangement.
    periods: Fixed(YEARS_2020_TO_2027),
    review: (
        "2026-11-26",
        "ITAA 1997 compilation no. 268 (1 October 2026), volume 5, and the ATO legal database, ss 230-15, 230-40, 230-45, 230-100 to 230-140, 230-150, 230-170, 230-445, 230-450 and 230-455; the ATO's Guide to the taxation of financial arrangements, Default methods (zero coupon bond and impairment on a loan examples)",
    ),
    evidence: NO_EVIDENCE,
    required: &[fields! {
        start: "YYYY-MM-DD: the day the taxpayer starts to have the arrangement, in the year (s 230-130(1)(a))",
        end: "YYYY-MM-DD: the day it will cease to have it, the last day of a whole number of intervals from start, at most 360 (s 230-130(1)(b))",
        interval_months: "whole number from 1 to 12: each interval's length (s 230-135(4))",
        financial_benefits: "list of 2 to 361 objects {date, amount}: each sufficiently certain financial benefit (s 230-115), dated start or an interval's last day, amount AUD received positive and provided negative, at most 2 dp",
        method: "compounding (s 230-135(2)(a)) or straight_line (s 230-135(2)(b)); effective_interest is refused",
        approximation_confirmed: "boolean: the operator has established that a straight line's results approximate compounding accruals over this period (s 230-135(2)(b)); needed for straight_line",
        accruals_chosen: "boolean: the taxpayer chooses the accruals method for the overall gain or loss (s 230-100(2)(c))",
        entity_type: "individual, super_or_scheme, adi_or_securitisation or other: s 230-455(1)(a)(i) to (iv)",
        qualifying_security: "boolean: the arrangement is a qualifying security (s 230-455(1)(e)(ii), s 230-100(4)(b))",
        threshold_failed_earlier: "boolean: the entity, not an individual, failed its s 230-455 subsection for an earlier income year (s 230-455(9))",
        division_230_election: "boolean: a s 230-455(7) election applies to the arrangement (s 230-455(6))",
        elections: "list of the elective methods applying to the arrangement: fair_value, foreign_exchange_retranslation, hedging, financial_reports or portfolio_fees; any is refused; [] for none",
    }],
    optional: &[fields! {
        aggregated_turnover: "AUD from 0, other than for an individual (required then): the aggregated turnover s 230-455(3) and (4) test, for the year the arrangement starts if the entity came into existence in it, otherwise for the year before, each worked out at that year's end",
        assets: "AUD from 0, other than for an individual (required then): the value of the entity's assets s 230-455(2) and (4) test, for the same year, valued under s 230-455(5)",
        financial_assets: "AUD from 0, other than for an individual (required then): the value of the entity's financial assets s 230-455(4) tests, for the same year, valued under s 230-455(5)",
    }],
    // The ATO guide's loan example (Chris Co), moved to 2021-22.
    examples: fields! {
        year: Text("2021-22"),
        start: Text("2021-07-01"),
        end: Text("2025-06-30"),
        interval_months: Whole(12),
        financial_benefits: Json(r#"[{"date": "2021-07-01", "amount": "-10000.00"}, {"date": "2025-06-30", "amount": "20736.00"}]"#),
        method: Text("compounding"),
        approximation_confirmed: Flag(false),
        accruals_chosen: Flag(true),
        entity_type: Text("other"),
        aggregated_turnover: Text("150000000"),
        assets: Text("400000000"),
        financial_assets: Text("120000000"),
        qualifying_security: Flag(true),
        threshold_failed_earlier: Flag(false),
        division_230_election: Flag(false),
        elections: Json("[]"),
    },
};
pub(crate) static THIN_CAPITALISATION: Worksheet = Worksheet {
    kind: "thin_capitalisation",
    // Subdivision 820-AA applies to income years starting on or after
    // 1 July 2023 (Act No. 23, 2024 Schedule 2 item 144); Division 245 reads
    // the same for every year shown (s 245-145 last amended by No. 93, 2011).
    periods: Fixed(&["2023-24", "2024-25", "2025-26", "2026-27"]),
    review: (
        "2026-11-27",
        "ITAA 1997 compilation 268 (C2026C00471, from 1 October 2026, still the latest on 27 November 2026) ss 820-1 to 820-60, Subdivisions 820-B to 820-E (ss 820-65 to 820-420, with the formulas in ss 820-90(3), 820-115(3), 820-190(2), 820-220(3), 820-325 and 820-415 read from the compilation's images) and ss 820-427 to 820-427E with the endnotes' amendment history (Subdivisions 820-AA and 820-EAB added by No. 23, 2024 and not amended since); Treasury Laws Amendment (Making Multinationals Pay Their Fair Share—Integrity and Transparency) Act 2024 (C2024A00023) Schedule 2 items 144 to 146; Income Tax Assessment (1997 Act) Regulations 2021 compilation 16 (F2026C00602), which makes no regulation for ss 820-40(1)(a)(iv), 820-50(3)(b)(iii) or 820-52(1)(d); the ATO's fixed ratio test (12 December 2025), group ratio test (24 July 2024) and third party debt test (24 July 2024) pages",
    ),
    evidence: NO_EVIDENCE,
    required: &[fields! {
        test: "for a general class investor (or an entity no Subdivision covers): fixed_ratio (no choice made, s 820-46(1)(b)(i)), group_ratio (a choice under s 820-46(3)) or third_party_debt (a choice under s 820-46(4), or taken to be made under s 820-46(5) and s 820-48); for a financial entity (non-ADI): maximum_allowable_debt (ss 820-90 and 820-190) or third_party_debt (a choice under s 820-85(2C) or 820-185(2C)); for an ADI: minimum_capital_amount (ss 820-305 and 820-400)",
        entity_class: "general_class_investor (s 820-46(2)), outward_investing_financial_entity (s 820-85(2), Subdivision 820-B), inward_investing_financial_entity (s 820-185(2), and not also outward, Subdivision 820-C), outward_investing_adi (s 820-300(2), Subdivision 820-D), inward_investing_adi (s 820-395(2), Subdivision 820-E) or not_covered (no Subdivision of Division 820 applies); a stated fact",
        plantation_forestry_entity: "boolean: an Australian plantation forestry entity for all or part of the year, kept under the older law (Act No. 23, 2024 Schedule 2 item 146); true is refused",
        special_purpose_entity: "boolean: the entity meets the conditions in s 820-39(3) throughout the income year",
        outward_investor_only: "boolean: assuming it were a financial entity all year, the entity would be an outward investing financial entity (non-ADI) and not an inward investing one (s 820-37(1)(a)(ii) and (b)); true needs average_australian_assets and average_total_assets",
        associate_inclusive_debt_deductions: "AUD from 0: the total debt deductions of the entity and all its associate entities for the year (s 820-35)",
        debt_deductions: "list of 1 to 200 objects {label, amount} and, under the third party debt test, third_party: the year's debt deductions (s 820-40) after any disallowed under Subdivision 820-EAA (s 820-31), amounts in AUD from 0; third_party true where the deduction is attributable to a debt interest satisfying the third party debt conditions (s 820-427A(1) to (3))",
    }],
    optional: &[fields! {
        interest_and_equivalent_income: "AUD from 0: interest, amounts in the nature of interest or economically equivalent to it, and the other amounts in s 820-50(3)(b), included in assessable income; needed by the fixed ratio and group ratio tests",
        taxable_income: "AUD that may be negative: taxable income or a tax loss (negative), disregarding Division 820 other than Subdivision 820-EAA, with all tax losses of earlier loss years deducted (s 820-52(1)(a) and (1A)) and s 820-52(6), (6B) and (8) applied; needed by the fixed ratio and group ratio tests",
        franking_credits: "AUD from 0: franking credits included in assessable income under Division 207, which s 820-52(2) disregards; default nil",
        associate_dividends: "AUD from 0: dividends and non-share dividends from associate entities (s 820-52(9)) included under ITAA 1936 s 44, which s 820-52(3) disregards; default nil",
        rd_notional_deductions: "AUD from 0: Division 355 notional deductions, which s 820-52(10) subtracts; default nil",
        division_40_43_deductions: "AUD from 0: Division 40 and 43 deductions other than for the entire amount of an expense (s 820-52(1)(c)(ii)); needed by the fixed ratio and group ratio tests",
        forestry_deductions: "AUD from 0: general deductions for forestry establishment and preparation costs, other than for clearing native forests (s 820-52(1)(c)(i)); default nil",
        section_70_120_deductions: "AUD from 0: deductions under s 70-120 (s 820-52(1)(c)(iii)); default nil",
        excess_tax_ebitda_amount: "AUD from 0: the excess tax EBITDA amount worked out under s 820-60(3) for a controlling entity; fixed ratio test only; default nil",
        frt_disallowed_amounts: "list of at most 15 objects {year, amount, available}: each earlier income year's fixed ratio test disallowed amount (s 820-57) not yet applied under s 820-56, year from 2023-24 and within the 15 years before this one, available false where s 820-58 or s 820-59 treats it as nil; fixed ratio test only",
        gr_group_net_third_party_interest_expense: "AUD from 0: the GR group net third party interest expense (s 820-54(1) and (2)); group ratio test",
        gr_group_net_profit: "AUD that may be negative: the GR group's net profit disregarding tax expenses (s 820-55(2)(a) and (4)); group ratio test",
        gr_group_adjusted_net_third_party_interest_expense: "AUD that may be negative: the GR group's adjusted net third party interest expense (s 820-54(4)(b)); group ratio test",
        gr_group_depreciation_and_amortisation: "AUD from 0: the GR group's depreciation and amortisation expenses (s 820-55(2)(c)); group ratio test",
        gr_group_negative_member_ebitda: "list of at most 200 decimal strings below nil: each GR group member's entity EBITDA that is less than zero, which s 820-55(3) disregards; group ratio test; default none",
        average_australian_assets: "AUD from 0: the average Australian assets of the entity and its associates (s 820-37(1)); with outward_investor_only true",
        average_total_assets: "AUD above 0: the average total assets of the entity and its associates (s 820-37(1)); with outward_investor_only true",
        whole_year: "boolean, needed for a financial entity or ADI: the entity is in its stated class for all of the income year; false is refused, as the part-year rules (ss 820-120, 820-225, 820-330 and 820-420) are not applied",
        inward_investment_vehicle: "boolean, needed for a financial entity under maximum_allowable_debt: for an outward investing financial entity, it is also an inward investment vehicle (financial) for all or part of the year (ss 820-90(2) and 820-111); for an inward investing one, true is an inward investment vehicle (financial), a foreign controlled Australian entity (ss 820-200 and 820-217), and false an inward investor (financial), a foreign entity (ss 820-210 and 820-219)",
        foreign_controlled_australian_entity: "boolean, needed for an outward investing ADI: it is also a foreign controlled Australian entity throughout the year, so it has no worldwide capital amount (s 820-320(1))",
        average_debt_capital: "AUD from 0, needed for a financial entity or ADI: the average value (Subdivision 820-G) of debt capital giving rise to debt deductions (s 820-85(3) or 820-185(3) step 1, s 820-325 or s 820-415 'average debt'), less any attributable to overseas permanent establishments for an outward entity and, for an inward ADI, any giving rise to allowable OB deductions",
        average_associate_entity_debt: "AUD from 0, needed for a financial entity: average associate entity debt (ss 820-85(3) step 2, 820-100 and 820-200); for an inward investor (financial), the associate entity debt arising because of the Australian investments (s 820-210)",
        average_pe_associate_entity_debt: "AUD from 0, needed for an inward investor (financial): average associate entity debt attributable to its Australian permanent establishments (s 820-185(3) step 2(b))",
        average_controlled_foreign_entity_debt: "AUD from 0, needed for an outward investing financial entity: average controlled foreign entity debt (ss 820-85(3) step 3 and 820-100)",
        average_borrowed_securities_amount: "AUD from 0, needed for a financial entity: the average borrowed securities amount (s 820-85(3) step 4 or 820-185(3) step 3)",
        average_cost_free_debt_capital: "AUD from 0, needed for a financial entity: average cost-free debt capital (s 820-85(3) step 5 or 820-185(3) step 4)",
        average_assets: "AUD from 0, needed for a financial entity: average value of all the entity's assets, other than those attributable to overseas permanent establishments for an outward entity (ss 820-100 and 820-200 step 1); for an inward investor (financial), its Australian investments (s 820-210 step 1)",
        average_excluded_equity_interests: "AUD from 0, needed for a financial entity: average excluded equity interests in the entity (step 1A)",
        average_associate_entity_equity: "AUD from 0, needed for a financial entity: average associate entity equity (for an inward investor (financial), arising because of the Australian investments)",
        average_controlled_foreign_entity_equity: "AUD from 0, needed for an outward investing financial entity or ADI: average controlled foreign entity equity (ss 820-100 and 820-300(3)(b)), other than any attributable to overseas permanent establishments for an ADI",
        average_non_debt_liabilities: "AUD from 0, needed for a financial entity: average non-debt liabilities (for an inward investor (financial), arising because of the Australian investments)",
        average_zero_capital_amount: "AUD from 0, needed for a financial entity: the average zero-capital amount (for an outward entity, other than any attributable to overseas permanent establishments; for an inward investor (financial), arising because of the Australian investments)",
        average_associate_entity_excess_amount: "AUD from 0, needed for a financial entity: the average associate entity excess amount",
        average_on_lent_amount: "AUD from 0, needed for a financial entity: the average on-lent amount (for an outward entity, other than controlled foreign entity debt; for an inward investor (financial), to the extent it is the value of the Australian investments)",
        average_worldwide_debt: "AUD from 0, with average_worldwide_equity, for an outward investing financial entity that is not also an inward investment vehicle: average worldwide debt (s 820-110 step 1); without both, an excess over the safe harbour debt amount is refused",
        average_worldwide_equity: "AUD that may be negative: average worldwide equity (s 820-110 step 1); nil or negative leaves no worldwide gearing debt amount (s 820-90(1)(c))",
        statement_worldwide_debt: "AUD from 0, with the other statement figures and audited_consolidated_statements, for a financial entity that is or is also an inward investment vehicle, or an inward investor (financial): statement worldwide debt (ss 820-111, 820-217 and 820-219); without them, an excess over the safe harbour debt amount is refused",
        statement_worldwide_equity: "AUD that may be negative: statement worldwide equity; nil or negative leaves no worldwide gearing debt amount (ss 820-90(3)(a) and 820-190(2)(a))",
        statement_worldwide_assets: "AUD that may be negative: statement worldwide assets after any reduction under s 820-90(5) or 820-190(4); nil or negative leaves no worldwide gearing debt amount",
        statement_average_australian_assets: "AUD from 0: average Australian assets for the statement period (ss 820-90(3) and (4) and 820-190(2) and (3)); above half of statement worldwide assets leaves no worldwide gearing debt amount",
        audited_consolidated_statements: "boolean, needed with the statement figures: audited consolidated financial statements for the entity exist for the income year; false leaves no worldwide gearing debt amount (ss 820-90(3)(b) and 820-190(2)(b))",
        average_adi_equity_capital: "AUD from 0, needed for an ADI: average ADI equity capital, other than any attributable to overseas permanent establishments and with s 820-300(4)'s treasury shares (outward, s 820-300(3)(a)); for an inward ADI, that attributable to its Australian permanent establishments and not allocated to OB activities (s 820-395(3)(a))",
        average_interest_free_pe_loans: "AUD from 0, needed for an inward ADI: average amounts the entity makes available to its Australian permanent establishments as loans giving rise to no debt deductions (s 820-395(3)(b))",
        average_risk_weighted_assets: "AUD from 0, needed for an ADI: for an outward ADI, average risk-weighted assets and capitalised software intangibles after the exclusions in s 820-310(1) step 1; for an inward ADI, average risk-weighted assets of the Australian permanent establishments not attributable to OB activities (s 820-405)",
        average_tier_1_prudential_capital_deductions: "AUD from 0, needed for an outward ADI: average tier 1 prudential capital deductions after the exclusions in s 820-310(1) step 3",
        worldwide_capital_risk_weighted_assets: "AUD from 0, with the other 3 worldwide capital inputs, for an outward ADI that is not a foreign controlled Australian entity: average risk-weighted assets after the exclusions in s 820-320(2) step 1; without them, a capital shortfall is refused",
        worldwide_capital_tier_1_prudential_capital_deductions: "AUD from 0: average tier 1 prudential capital deductions after the exclusions in s 820-320(2) step 4",
        group_average_tier_1_capital: "AUD from 0: the average tier 1 capital of the entity's consolidated group under the prudential standards (s 820-320(3) step 1)",
        group_average_risk_weighted_assets: "AUD above 0: the average risk-weighted assets of that group under the prudential standards (s 820-320(3) step 2)",
        arm_length_capital_amount: "AUD from 0, for an ADI: the arm's length capital amount the entity worked out under s 820-315 or 820-410 (records under s 820-980); the worksheet does not work it out, and without it a capital shortfall is refused",
    }],
    // The ATO's fixed ratio test example (corporate tax entity) scaled by
    // 100,000, dated in 2025-26.
    examples: fields! {
        year: Text("2025-26"),
        test: Text("fixed_ratio"),
        entity_class: Text("general_class_investor"),
        plantation_forestry_entity: Flag(false),
        special_purpose_entity: Flag(false),
        outward_investor_only: Flag(false),
        associate_inclusive_debt_deductions: Text("5000000.00"),
        debt_deductions: Json(r#"[{"label": "Interest", "amount": "5000000.00"}]"#),
        interest_and_equivalent_income: Text("1000000.00"),
        taxable_income: Text("0.00"),
        division_40_43_deductions: Text("2000000.00"),
        excess_tax_ebitda_amount: Text("4000000.00"),
    },
};
pub(crate) static DEBT_FORGIVENESS: Worksheet = Worksheet {
    kind: "debt_forgiveness",
    periods: Fixed(YEARS_2020_TO_2027),
    review: (
        "2026-11-26",
        "ITAA 1997 compilation 268 (C2026C00471) Division 245, ss 245-1 to 245-265, with the endnotes' amendment history (substituted by No. 79, 2010; s 245-145 amended by No. 93, 2011, nothing since); the ATO's Company tax return 2022 instructions, Appendix 1 (19 December 2023)",
    ),
    evidence: NO_EVIDENCE,
    required: &[fields! {
        debts: "list of 1 to 200 objects {label, commercial_debt, excluded, value} with optional amount_offset, debtors, assessable_income, deductions_reduced, cost_bases_reduced, forgone_by_creditor and section_245_90_agreement: commercial_debt whether s 245-10 or s 245-15 applies; excluded whether s 245-40 applies; value the debt's value when forgiven (ss 245-55, 245-60 and 245-61), amount_offset the amount offset (s 245-65), assessable_income, deductions_reduced and cost_bases_reduced the amounts in s 245-85(1)(a) to (c) and forgone_by_creditor the amount agreed under s 245-90, each in AUD from 0 (default nil); section_245_90_agreement true or false (default false), required true with any forgone_by_creditor: debtor and creditor are companies under common ownership from when the debt was incurred until it was forgiven (s 245-90(1)), the creditor would otherwise have a capital loss or a deduction under s 8-1 or s 25-35 of at least the agreed amount (s 245-90(2) and (3)) and the agreement meets s 245-90(4); debtors the number of entities liable (s 245-77), a whole number from 1 to 100, default 1",
        tax_losses: "list of at most 200 objects {label, amount}: tax losses deductible in the forgiveness income year or later (s 245-115), in the order chosen (s 245-120), AUD from 0",
        net_capital_losses: "list of at most 200 objects {label, amount}: net capital losses of earlier income years (s 245-130(2)), in the order chosen, AUD from 0",
        expenditures: "list of at most 200 objects {label, item, amount}: expenditure in the table in s 245-145 incurred before the forgiveness income year and not covered by s 245-145(2), item its row from 1 to 8, amount the most it may be reduced (the base amount less what was deductible before the year, s 245-155(2), or the undeducted balance, s 245-157), in the order chosen, AUD from 0",
        cost_bases: "list of at most 200 objects {label, amount} with optional associate: CGT assets not excluded by s 245-175(2), amount the most its cost base and reduced cost base may be reduced (s 245-190(3)), associate true for an investment in an associate, reduced last (s 245-185), in the order chosen, AUD from 0",
        partnership: "boolean: the debtor is a partnership (Subdivision 245-F); true is refused",
        attributable_income: "boolean: the calculation is of the attributable income of a non-resident trust estate or a CFC (s 245-100); true is refused",
    }],
    optional: &[],
    // Section 245-50's example: Samara accepts $60 for Daniel's $100 debt.
    examples: fields! {
        year: Text("2025-26"),
        debts: Json(r#"[{"label": "Owed to Samara", "commercial_debt": true, "excluded": false, "value": "100.00", "amount_offset": "60.00"}]"#),
        tax_losses: Json(r#"[{"label": "2023-24 tax loss", "amount": "25.00"}]"#),
        net_capital_losses: Json(r#"[{"label": "2022-23 net capital loss", "amount": "10.00"}]"#),
        expenditures: Json(r#"[{"label": "Plant", "item": 1, "amount": "3.00"}]"#),
        cost_bases: Json(r#"[{"label": "Shares in a listed company", "amount": "50.00"}]"#),
        partnership: Flag(false),
        attributable_income: Flag(false),
    },
};
pub(crate) static FOREIGN_INCOME_TAX_OFFSET: Worksheet = Worksheet {
    kind: "foreign_income_tax_offset",
    periods: Fixed(YEARS_2020_TO_2027),
    review: (
        "2026-11-22",
        "ITAA 1997 Division 770 (ss 770-5 to 770-80) and s 63-10(1) item 22, compilation 268 (1 October 2026), against compilation 210 (1 July 2020); Income Tax Rates Act 1986 ss 3(1), 16, 18 and 20, compilation 66 (1 July 2026), against compilation 55 (1 July 2020); the ATO's Guide to foreign income tax offset rules 2024, 2025 and 2026 and its part-year tax-free threshold pages",
    ),
    evidence: evidence(
        "ATO Guide to foreign income tax offset rules 2026, 2025 and 2024 and the part-year tax-free threshold pages",
        "Anna's offset limit ($2,198.80 for 2025-26, $2,321.00 for 2024-25, $2,769.60 for 2023-24), Karen's ($6,400 and $6,900) and the thresholds of John ($14,648) and Britney ($15,832)",
        "2026-06-03",
        "2026-11-22",
    ),
    required: &[fields! {
        foreign_tax_paid: "AUD: the foreign income tax you paid, or are treated as paying, on amounts included in your assessable income for the year that counts towards the offset (ITAA 1997 s 770-10(1), after s 770-10(3) to (6), s 770-130 and s 770-140), translated into AUD",
        nane_foreign_tax: "AUD: foreign income tax paid on s 23AI or 23AK non-assessable non-exempt income that counts towards the offset (s 770-10(2)); nil for none",
        limit_method: "default ($1,000, for a claim of no more than $1,000 or without working out s 770-75(2)(b)), stated (from your 2 income tax payable figures) or worked (a resident individual's, 2024-25 to 2026-27)",
    }],
    optional: &[fields! {
        tax_payable: "AUD, for limit_method stated only, and then required: your income tax payable for the year disregarding tax offsets, with the Medicare levy and surcharge and without penalties or interest (s 770-75(2)(b)(i) and (3); the ATO guide's step 1)",
        tax_payable_assumed: "AUD, for limit_method stated only, and then required: the same on the s 770-75(4) assumptions (the guide's step 2)",
        taxable_income: "AUD, whole dollars, for limit_method worked only, and then required: your taxable income for the year",
        disregarded_income: "AUD, for limit_method worked only, and then required: the assessable income s 770-75(4)(a) leaves out: amounts on which foreign income tax that counts was paid, and other foreign-source ordinary or statutory income",
        disregarded_deductions: "AUD, for limit_method worked only, and then required: the deductions s 770-75(4)(b) leaves out: debt deductions attributable to an overseas permanent establishment and other deductions reasonably related to the disregarded income (not, for example, gifts or tax agent fees), and the foreign loss component of any tax losses deducted in the year (the note to s 770-75(4); Income Tax (Transitional Provisions) Act 1997 s 770-35)",
        medicare_levy: "AUD, for limit_method worked only, and then required: the Medicare levy and Medicare levy surcharge on your taxable income, such as medicare-levy and medicare-levy-surcharge give",
        medicare_levy_assumed: "AUD, for limit_method worked only, and then required: the Medicare levy and surcharge on the income under the s 770-75(4) assumptions",
        residency_periods: "list of 1 to 12 objects {from, to}, YYYY-MM-DD dates inside the income year, for limit_method worked only: the periods you were an Australian resident when you were one for part of the year; omit for a resident for the whole year (Income Tax Rates Act 1986 ss 18 and 20)",
        eligible_pensioner: "boolean, with residency_periods only: you were an eligible pensioner for the year (s 16 as it applies to the year; in compilation 66: paid a taxable pension, allowance or benefit under the Veterans' Entitlements Act 1986, the Military Rehabilitation and Compensation Act 2004 or the Social Security Act 1991 other than Youth Allowance, JobSeeker Payment or Special Benefit), so the full $18,200 applies (s 18(2)(a))",
    }],
    // Ex 16 of the ATO's Guide to foreign income tax offset rules 2026:
    // Anna's $3,400 of foreign tax limited to $2,198.80.
    examples: fields! {
        year: Text("2025-26"),
        foreign_tax_paid: Text("3400.00"),
        nane_foreign_tax: Text("0.00"),
        limit_method: Text("worked"),
        taxable_income: Text("31130"),
        disregarded_income: Text("12000.00"),
        disregarded_deductions: Text("700.00"),
        medicare_levy: Text("390.80"),
        medicare_levy_assumed: Text("0.00"),
    },
};
pub(crate) static FOREIGN_INCOME_CONVERSION: Worksheet = Worksheet {
    kind: "foreign_income_conversion",
    // ITAA 1997 s 960-50 and ss 770-70 to 770-80 read the same in
    // compilations 210 (1 July 2020) and 268 (1 October 2026); the worked
    // limit takes only the years of RESIDENT_TAX_SCALES.
    periods: Fixed(YEARS_2020_TO_2027),
    review: (
        "2026-11-22",
        "ITAA 1997 ss 960-49 to 960-55, compilation 268 (1 October 2026), against compilation 210 (1 July 2020); Income Tax Assessment (1997 Act) Regulations 2021 s 960-50.01, Schedule 2 and s 1000-1.02, compilation 16 (27 June 2026); Income Tax Assessment Regulations 1997 reg 960-50.01 and Schedule 2, compilation 85 (in force 1 July 2020); the ATO's Translation (conversion) rules, General information on average rates and Foreign exchange rates pages",
    ),
    evidence: evidence(
        "ATO Translation of foreign currency rental expenses and rental income",
        "NZD1,000 and NZD1,500 at 1.10, NZD600 at 1.20 and an NZD2,000 asset held and paid for on the day of 1.05: AUD909, AUD1,364, AUD500 and AUD1,905 in whole dollars",
        "2016-03-01",
        "2026-11-22",
    ),
    required: &[fields! {
        items: "list of 1 to 200 objects: kind (ordinary_income, statutory_income, deduction, depreciating_asset_cost, cgt_event or foreign_tax_paid); currency (a 3-letter code other than AUD); amount (a decimal string in that currency, at most 4dp); the kind's YYYY-MM-DD dates (derived, and received if received; included, and received if received; deductible, and paid if paid; held, and satisfied if the obligation was satisfied; event; paid); rate (the foreign currency equal to 1 AUD, as the ATO publishes rates, above zero, at most 6dp); rate_source (text of 1 to 200 characters: where the rate comes from); basis: specific with rate_date, the day the kind's rule translates on, or average with average_from and average_to, a period of at most 12 months containing that day",
    }],
    optional: &[],
    // The ATO's rental expense example: NZD1,500 of interest paid on
    // the day the rate was 1.10.
    examples: fields! {
        year: Text("2025-26"),
        items: Json(r#"[{"kind": "deduction", "currency": "NZD", "amount": "1500.00", "deductible": "2025-07-01", "paid": "2025-07-01", "rate": "1.10", "rate_source": "the ATO's rental expense example", "basis": "specific", "rate_date": "2025-07-01"}]"#),
    },
};
pub(crate) static FOREIGN_PENSION_UPP: Worksheet = Worksheet {
    kind: "foreign_pension_upp",
    // ITAA 1936 s 27H reads the same in the compilation of 11 May 2007, as
    // amended for 1 July 2007, and on 24 November 2026.
    periods: Fixed(&[
        "2007-08", "2008-09", "2009-10", "2010-11", "2011-12", "2012-13", "2013-14", "2014-15",
        "2015-16", "2016-17", "2017-18", "2018-19", "2019-20", "2020-21", "2021-22", "2022-23",
        "2023-24", "2024-25", "2025-26", "2026-27",
    ]),
    review: (
        "2026-11-24",
        "ITAA 1936 s 27H on the ATO's legal database, against the compilation of 11 May 2007 (C2007C00325), which reads the same; Income Tax Assessment (1936 Act) Regulations 2025 s 7 (Life Tables); ATO individual supplementary tax return instructions 2026, D11 (last updated 30 May 2026); ATO 'Undeducted purchase price of a foreign pension or annuity' and NAT 16543",
    ),
    evidence: evidence(
        "ATO individual supplementary tax return instructions 2026, D11",
        "British pensions (category A or B widow's 8%, C or D nil) and Dutch pensions (25% when the amount cannot be determined)",
        "2026-05-30",
        "2026-11-24",
    ),
    required: &[fields! {
        method: "formula (s 27H(2)), uk_state_pension or dutch_svb_fallback (the ATO's 2026 D11 shortcuts, 2025-26 only; dutch_svb_fallback only when the deductible amount cannot be determined)",
        annuity_derived: "AUD: your foreign pension or annuity derived in the income year, gross, in Australian dollars",
    }],
    optional: &[fields! {
        undeducted_purchase_price: "AUD, formula only and required there: B in s 27H(2), the undeducted purchase price; for a foreign pension, contributions made by you or another person to obtain it, not an employer's (s 27H(4) 'purchase price' and (5))",
        residual_capital_value: "AUD, formula only and required there: C, the capital amount payable when the annuity ends, if the agreement specifies it or it can be worked out from the agreement when the annuity is first derived; otherwise 0.00",
        relevant_number: "object, formula only and required there: {basis: term_years, years: the term of years certain} or {basis: life_expectation_factor, years: the complete expectation of life from the Life Tables the Income Tax Assessment (1936 Act) Regulations 2025 s 7 prescribes, at the start of the period the first payment relates to}; years a decimal string above 0, with at most 10 decimal places and 27 significant digits",
        total_annuity_derived: "AUD, formula only: the whole annuity derived in the year by you and others who share it; A is then your whole dollars over its whole dollars (s 27H(4) 'relevant share')",
        commuted: "boolean, formula only and required there: part of the annuity has been commuted; true is refused (s 27H(3A))",
        whole_year: "boolean, formula only and required there: the annuity was derived for the whole income year; false is refused",
        uk_category: "a, b_widow, c or d, uk_state_pension only and required there: the UK State Pension category",
    }],
    // The ATO's UK State Pension shortcut on a fabricated pension.
    examples: fields! {
        year: Text("2025-26"),
        method: Text("uk_state_pension"),
        annuity_derived: Text("10000.00"),
        uk_category: Text("a"),
    },
};
