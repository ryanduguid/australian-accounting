// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use super::super::Example::{Flag, Json, Text, Whole};
use super::Periods::Fixed;
use super::{NO_EVIDENCE, Worksheet, YEARS_2020_TO_2027, YEARS_2024_TO_2027};

pub(crate) static LESSEE_LEASE: Worksheet = Worksheet {
    kind: "lessee_lease",
    // AASB 16 compilation no. 8 applies to annual periods from 1 January 2024.
    periods: Fixed(YEARS_2024_TO_2027),
    review: (
        "2026-11-26",
        "AASB 16 compilation no. 8 (F2024C00049, the latest on the Federal Register) paras 5, 23 to 27, 29 to 32, 36 to 39 and Appendix A 'short-term lease'; IFRS 16 Illustrative Examples, Example 13; the site's assets/lease.mjs and its 8 cases",
    ),
    evidence: NO_EVIDENCE,
    required: &[fields! {
        payment: "AUD above 0: the regular lease payment, excluding GST the lessee can claim",
        payments: "whole number from 1 to 50 years of payments at the frequency: the payments in the lease term",
        frequency: "weekly, fortnightly, monthly, quarterly or annual",
        timing: "arrears (each payment at the end of its period) or advance (at its start, the first at commencement)",
        discount_rate: "decimal fraction from 0 to 1, at most 6 places: the rate implicit in the lease or, if it cannot be readily determined, the lessee's incremental borrowing rate (para 26), nominal a year and divided by the payments a year",
        commencement: "YYYY-MM-DD: the commencement date, in the year",
        ownership_transfers: "boolean: ownership transfers by the end of the lease term or a purchase option is reasonably certain to be exercised (para 32)",
        remeasurement: "boolean: the liability has been or must be remeasured for a reassessment, modification, change in an index or rate or revised in-substance fixed payment (paras 36(c) and 39 to 46); true is refused",
    }],
    optional: &[fields! {
        residual: "AUD from 0: a residual value guarantee expected to be payable, or the price of a purchase option reasonably certain to be exercised (para 27(c) and (d)), due at the end of the lease term; default 0",
        prepaid: "AUD from 0: lease payments made before commencement (para 24(b)); default 0",
        incentives: "AUD from 0: lease incentives received at or before commencement (para 24(b)); incentives receivable later (para 27(a)) are outside the scope; default 0",
        initial_direct_costs: "AUD from 0: the lessee's initial direct costs (para 24(c)), paid at commencement; default 0",
        restoration: "AUD from 0: the estimated cost to dismantle, remove or restore (para 24(d)), as measured under AASB 137 by the operator, excluding costs incurred to produce inventories; default 0",
        useful_life_months: "whole number from 1 to 600, required when ownership_transfers is true: the underlying asset's useful life from commencement, in months; where absent the operator confirms it is not shorter than the lease term",
        purchase_option: "boolean: the lease contains a purchase option, reasonably certain or not, so it is not a short-term lease (Appendix A); default false",
    }],
    // The site's example: 5 years of equipment.
    examples: fields! {
        year: Text("2026-27"),
        payment: Text("1000.00"),
        payments: Whole(60),
        frequency: Text("monthly"),
        timing: Text("arrears"),
        discount_rate: Text("0.075"),
        commencement: Text("2026-07-01"),
        initial_direct_costs: Text("500.00"),
        ownership_transfers: Flag(false),
        remeasurement: Flag(false),
    },
};
pub(crate) static LEASE_REMEASUREMENT: Worksheet = Worksheet {
    kind: "lease_remeasurement",
    periods: Fixed(YEARS_2024_TO_2027),
    review: (
        "2026-12-18",
        "AASB 16 compilation no. 8 (F2024C00049) paras 24, 26, 27(b), 31, 32, 36 to 39, 42(b) and 43; IFRS 16 Illustrative Examples, Example 14A (CPI review at start of year 3 using unchanged original 5% discount rate)",
    ),
    evidence: NO_EVIDENCE,
    required: &[fields! {
        payment: "AUD above 0: original regular lease payment before the CPI or index review, excluding claimable GST",
        payments: "whole number from 2 to 50 years of payments at the frequency: total payments in the lease term",
        frequency: "weekly, fortnightly, monthly, quarterly or annual",
        timing: "arrears or advance",
        discount_rate: "decimal fraction from 0 to 1, at most 6 places: original discount rate, unchanged under AASB 16 para 43",
        commencement: "YYYY-MM-DD: lease commencement date in the year",
        ownership_transfers: "boolean: ownership transfers or purchase option is reasonably certain (para 32)",
        review_period: "whole number from 2 to payments: first payment number revised by the CPI or index change",
        basis: "index_ratio, percentage_change or revised_payment",
        floating_rate_or_modification: "boolean: true if the review is a floating interest rate reset, term/option reassessment or modification requiring a revised discount rate (paras 40, 41, 43, 45); true is refused",
    }],
    optional: &[fields! {
        base_index: "positive decimal up to 1e9 (at most 4dp): index at commencement or last review; required when basis is index_ratio",
        current_index: "positive decimal up to 1e9 (at most 4dp): index at the review date; required when basis is index_ratio",
        change_rate: "decimal fraction above -1 and at most 10 (at most 6dp): percentage change as a fraction (e.g. 0.035 for 3.5%); required when basis is percentage_change",
        revised_payment: "AUD above 0: revised periodic lease payment excluding claimable GST; required when basis is revised_payment",
        residual: "AUD from 0: residual value guarantee expected to be payable or purchase option price (para 27(c)-(d)); default 0",
        prepaid: "AUD from 0: lease payments made before commencement (para 24(b)); default 0",
        incentives: "AUD from 0: lease incentives received at or before commencement (para 24(b)); default 0",
        initial_direct_costs: "AUD from 0: initial direct costs paid at commencement (para 24(c)); default 0",
        restoration: "AUD from 0: estimated cost to dismantle, remove or restore (para 24(d)); default 0",
        useful_life_months: "whole number from 1 to 600, required when ownership_transfers or purchase_option is true: underlying asset useful life from commencement in months",
        purchase_option: "boolean: the lease contains a purchase option; default false",
    }],
    // IFRS 16 Illustrative Example 14A: 10 annual payments of $50,000 in advance at 5%,
    // CPI 125 -> 135 at start of year 3 ($54,000 revised payment, +$27,145.50 adjustment).
    examples: fields! {
        year: Text("2026-27"),
        payment: Text("50000.00"),
        payments: Whole(10),
        frequency: Text("annual"),
        timing: Text("advance"),
        discount_rate: Text("0.05"),
        commencement: Text("2026-07-01"),
        incentives: Text("5000.00"),
        initial_direct_costs: Text("20000.00"),
        ownership_transfers: Flag(false),
        review_period: Whole(3),
        basis: Text("index_ratio"),
        base_index: Text("125"),
        current_index: Text("135"),
        floating_rate_or_modification: Flag(false),
    },
};
pub(crate) static CPI_INDEXATION: Worksheet = Worksheet {
    kind: "cpi_indexation",
    periods: Fixed(YEARS_2020_TO_2027),
    review: (
        "2026-12-18",
        "ITAA 1997 compilation 268 (C2026C00471) Subdivision 960-M, ss 960-270(2), 960-275(1A) and (5), 960-280 and 960-285; ABS Consumer Price Index reference base (September 2025 = 100.0); Fisher real/nominal rate identity",
    ),
    evidence: NO_EVIDENCE,
    required: &[fields! {
        mode: "subdivision_960_m, escalate, deflate, rebase or fisher",
    }],
    optional: &[fields! {
        current_indices: "list of 1 or 4 positive decimal strings (at most 4dp): numerator CPI index numbers for subdivision_960_m (4 quarters ending 31 March under s 960-275(1A) or 1 single-period index)",
        base_indices: "list of 1 or 4 positive decimal strings (at most 4dp, matching current_indices length): denominator CPI index numbers for subdivision_960_m",
        base_amount: "AUD from 0: optional base amount to index in subdivision_960_m mode",
        floor_at_one: "boolean: apply ITAA 1997 s 960-270(2) floor so factors of 1.000 or less do not reduce the amount; default true",
        rounding_multiple: "positive decimal up to 1e9 (at most 2dp): rounding step for base_amount in subdivision_960_m (e.g. 1, 100, 1000, 5000); default 0.01",
        rounding_mode: "down (ITAA 1997 s 960-285(2)) or half_up: rounding rule when base_amount is supplied (applied to rounding_multiple, default 0.01); default down",
        amount: "AUD from 0: base amount to escalate or deflate in escalate/deflate mode",
        base_index: "positive decimal up to 1e9 (at most 4dp): starting CPI index in escalate/deflate mode",
        target_index: "positive decimal up to 1e9 (at most 4dp): ending CPI index in escalate/deflate mode",
        series: "list of 1 to 200 positive decimal strings (at most 4dp): index series to rebase in rebase mode",
        base_position: "whole number from 1 to the length of series: 1-based position whose value becomes target_base in rebase mode",
        target_base: "positive decimal up to 1e9 (at most 4dp): new reference base level in rebase mode; default 100.0",
        nominal_rate: "decimal fraction above -1 and at most 10 (at most 6dp): nominal rate in fisher mode (supply nominal_rate or real_rate, not both)",
        real_rate: "decimal fraction above -1 and at most 10 (at most 6dp): real rate in fisher mode (supply nominal_rate or real_rate, not both)",
        inflation_rate: "decimal fraction above -1 and at most 10 (at most 6dp): inflation rate in fisher mode",
    }],
    // ITAA 1997 Subdivision 960-M 4-quarter CPI indexation factor (s 960-275(1A) and (5)).
    examples: fields! {
        year: Text("2026-27"),
        mode: Text("subdivision_960_m"),
        current_indices: Json(r#"["137.4", "138.8", "139.1", "139.4"]"#),
        base_indices: Json(r#"["133.7", "135.3", "136.1", "137.4"]"#),
        base_amount: Text("100000.00"),
        rounding_multiple: Text("1"),
        rounding_mode: Text("down"),
    },
};
pub(crate) static CONSOLIDATION_ELIMINATIONS: Worksheet = Worksheet {
    kind: "consolidation_eliminations",
    // AASB 10 paras 19 to 24 and B86 to B96 were not amended after July
    // 2015 (the ACOMPnov24_01-26 compilation's table of amendments, read on
    // 26 November 2026).
    periods: Fixed(YEARS_2020_TO_2027),
    review: (
        "2026-11-26",
        "AASB 10 compilation ACOMPnov24_01-26 with its tables of standards and amendments, paras 19 to 24, B86 to B88, B92 and B94 to B96; AASB 3 compilation no. 5 (F2023C00389), paras 18, 19, 32, 34 to 36 and 42",
    ),
    evidence: NO_EVIDENCE,
    required: &[fields! {
        parent: "object {name, lines}: the parent's trial balance, lines a list of 1 to 500 objects {account, class, amount}, class asset, liability, equity, income or expense, amount AUD on the class's natural side (negative for a contra balance), at most 2 dp; the lines must balance",
        subsidiaries: "list of 1 to 20 objects {name, lines, ownership, investment_account, consideration, nci_at_acquisition, equity_at_acquisition}: each directly held subsidiary's trial balance; ownership the parent's interest, a fraction above 0 and at most 1; investment_account the parent's asset line carrying it; consideration and nci_at_acquisition in AUD (AASB 3 paras 19 and 32); equity_at_acquisition a list of {account, amount} naming its equity lines at acquisition",
        intra_group_balances: "list of up to 500 objects {receivable, payable, amount}: receivable and payable each {entity, account}, an asset line of one entity and a liability line of another, amount AUD above 0 (AASB 10 para B86(c))",
        intra_group_transactions: "list of up to 500 objects {income, expense, amount}: an income line of one entity and an expense line of another, each {entity, account}, amount AUD above 0 (para B86(c))",
        unrealised_profits: "list of up to 500 objects {seller, buyer, inventory_account, cost_of_sales_account, profit, income_tax_account, deferred_tax_account}: profit AUD above 0 in the buyer's closing inventory line, eliminated against the seller's cost of sales; the tax effect posts to the seller's income tax expense line and a deferred tax asset line (para B86(c); AASB 112)",
        tax_rate: "decimal fraction from 0 to below 1, at most 6 places: the stated rate for the deferred tax on eliminated unrealised profit, 0 where none is recognised",
        acquired_in_period: "boolean: a subsidiary was acquired during the period (AASB 10 para B88); true is refused",
        fair_value_adjustments: "boolean: a subsidiary's identifiable net assets at acquisition had fair values other than their carrying amounts (AASB 3 para 18); true is refused",
        previously_held_interest: "boolean: a combination was achieved in stages (AASB 3 para 42); true is refused",
        ownership_changed: "boolean: the parent's interest in a subsidiary changed without loss of control (AASB 10 para 23); true is refused",
        intra_group_dividends: "boolean: an entity declared or paid a dividend to another in the group; true is refused",
    }],
    optional: &[],
    // Fabricated: an 80% subsidiary selling inventory to its parent.
    examples: fields! {
        year: Text("2025-26"),
        parent: Json(r#"{"name": "P Ltd", "lines": [{"account": "Cash", "class": "asset", "amount": "46000.00"}, {"account": "Investment in S Ltd", "class": "asset", "amount": "80000.00"}, {"account": "Receivable from S Ltd", "class": "asset", "amount": "10000.00"}, {"account": "Inventory", "class": "asset", "amount": "30000.00"}, {"account": "Share capital", "class": "equity", "amount": "100000.00"}, {"account": "Retained earnings", "class": "equity", "amount": "50000.00"}, {"account": "Sales", "class": "income", "amount": "160000.00"}, {"account": "Cost of sales", "class": "expense", "amount": "120000.00"}, {"account": "Income tax expense", "class": "expense", "amount": "24000.00"}]}"#),
        subsidiaries: Json(r#"[{"name": "S Ltd", "ownership": "0.8", "investment_account": "Investment in S Ltd", "consideration": "80000.00", "nci_at_acquisition": "20000.00", "equity_at_acquisition": [{"account": "Share capital", "amount": "60000.00"}, {"account": "Retained earnings", "amount": "20000.00"}], "lines": [{"account": "Cash", "class": "asset", "amount": "33000.00"}, {"account": "Inventory", "class": "asset", "amount": "15000.00"}, {"account": "Plant", "class": "asset", "amount": "80000.00"}, {"account": "Payable to P Ltd", "class": "liability", "amount": "10000.00"}, {"account": "Share capital", "class": "equity", "amount": "60000.00"}, {"account": "Retained earnings", "class": "equity", "amount": "30000.00"}, {"account": "Sales", "class": "income", "amount": "100000.00"}, {"account": "Cost of sales", "class": "expense", "amount": "60000.00"}, {"account": "Income tax expense", "class": "expense", "amount": "12000.00"}]}]"#),
        intra_group_balances: Json(r#"[{"receivable": {"entity": "P Ltd", "account": "Receivable from S Ltd"}, "payable": {"entity": "S Ltd", "account": "Payable to P Ltd"}, "amount": "10000.00"}]"#),
        intra_group_transactions: Json(r#"[{"income": {"entity": "S Ltd", "account": "Sales"}, "expense": {"entity": "P Ltd", "account": "Cost of sales"}, "amount": "40000.00"}]"#),
        unrealised_profits: Json(r#"[{"seller": "S Ltd", "buyer": "P Ltd", "inventory_account": "Inventory", "cost_of_sales_account": "Cost of sales", "profit": "5000.00", "income_tax_account": "Income tax expense", "deferred_tax_account": "Deferred tax asset"}]"#),
        tax_rate: Text("0.3"),
        acquired_in_period: Flag(false),
        fair_value_adjustments: Flag(false),
        previously_held_interest: Flag(false),
        ownership_changed: Flag(false),
        intra_group_dividends: Flag(false),
    },
};
pub(crate) static IMPAIRMENT_TEST: Worksheet = Worksheet {
    kind: "impairment_test",
    // AASB 136 paras 6, 18 to 20, 30 to 33, 39, 50 to 57, 59 to 62, 104 and
    // 105 were not amended after 2015 (the compilation's tables of
    // amendments, read on 24 November 2026).
    periods: Fixed(YEARS_2020_TO_2027),
    review: (
        "2026-11-24",
        "AASB 136 compilations COMPjan26_07-26 (F2026C01108) and COMPdec22_01-23 with their tables of amendments, paras 6, 9 to 20, 30 to 33, 39 to 57, 59 to 62, 65 to 105, 109 to 125, A20, A21, Appendix C and Illustrative Example 2 (IE23 to IE32)",
    ),
    evidence: NO_EVIDENCE,
    required: &[fields! {
        cash_flows: "list of 1 to 50 decimal strings, AUD that may be negative: the stated pre-tax net cash flows of years 1 to n from continuing use, each at the end of its year (AASB 136 paras 33, 39(a) and (b), 50 and 51), excluding financing and tax",
        discount_rate: "decimal fraction above 0 and at most 1 (100%), at most 6 places, limits of this worksheet rather than AASB 136: the stated pre-tax rate (paras 55, 56 and A20)",
        assets: "list of 1 to 200 objects {label, carrying_amount, goodwill} and, other than on goodwill, optional floor: the asset tested, or the unit's assets with at most one goodwill line, which needs another asset beside it (para 81), carrying amounts in AUD from 0 (para 6); floor in AUD from 0, the higher of the asset's own fair value less costs of disposal and value in use where measurable (para 105(a) and (b)), default nil",
        revalued: "boolean: the asset is carried at a revalued amount (para 60); true is refused",
        non_controlling_interest: "boolean: the unit has a non-controlling interest; true with a goodwill line is refused, as Appendix C grosses the goodwill up",
    }],
    optional: &[fields! {
        terminal_value: "AUD that may be negative: the stated net cash flow at the end of year n, such as disposal at the end of useful life (paras 39(c) and 52) or the value of the years beyond n (para 33(c)); default nil",
        fair_value_less_costs_of_disposal: "AUD from 0: the stated fair value less costs of disposal of the asset or unit, omitted where it cannot be measured (para 20)",
    }],
    // AASB 136 Illustrative Example 2's Country A unit at the start of 20X2,
    // dated in 2025-26.
    examples: fields! {
        year: Text("2025-26"),
        cash_flows: Json(r#"["230", "253", "273", "290", "304", "313", "307", "289", "245", "184", "61"]"#),
        discount_rate: Text("0.15"),
        assets: Json(r#"[{"label": "Goodwill", "carrying_amount": "1000", "goodwill": true}, {"label": "Identifiable assets", "carrying_amount": "1833", "goodwill": false}]"#),
        revalued: Flag(false),
        non_controlling_interest: Flag(false),
    },
};
pub(crate) static BOOK_TO_TAX: Worksheet = Worksheet {
    kind: "book_to_tax",
    // ITAA 1997 ss 4-15, 36-10, 36-17 and 36-20 apply alike to these
    // years: their history notes, read on 26 November 2026, show only
    // s 36-17(1)'s note 2 (Acts No. 92 of 2020, No. 8 of 2022 and No. 71
    // of 2026) changed since 1 July 2020; the years match deferred_tax's.
    periods: Fixed(YEARS_2020_TO_2027),
    review: (
        "2026-11-26",
        "ITAA 1997 ss 4-15, 36-10, 36-17, 36-20, 36-55 and 160-10 with their history notes on the ATO's legal database; AASB 112 (September 2023 compilation) paras 5 and 17; the ATO's Company tax return 2025 instructions, worksheet 2: other reconciliation items (last updated 29 May 2025)",
    ),
    evidence: NO_EVIDENCE,
    required: &[fields! {
        accounting_profit: "AUD, may be negative: the company's profit or loss before income tax expense (AASB 112 para 5; the company tax return's item 6 label T)",
        adjustments: "list of 0 to 500 objects, each {label, difference, effect, amount}: label 1 to 200 characters; difference permanent (it never reverses: an expense never deductible, exempt or non-assessable non-exempt income, assessable income or a deduction with no amount in profit) or temporary (it reverses in another year: AASB 112 paras 5 and 17); effect add or subtract, its effect on accounting profit in reaching taxable income; amount in AUD from 0",
        net_exempt_income: "AUD: the company's net exempt income for the year under ITAA 1997 s 36-20, less 90% of any part directly relating to exempt shipping income under s 51-100 (ss 36-10(5) and 36-17(4A)), which absorbs earlier tax losses first (s 36-17(3)(a) and (4)) and reduces a tax loss (s 36-10(3))",
        opening_tax_losses: "AUD: the company's earlier tax losses not yet utilised that it can deduct this year, having passed the continuity of ownership or business continuity test (Subdivisions 165-A and 166-A)",
        tax_losses_deducted: "AUD: the tax losses the company chooses to deduct from the excess of assessable income over deductions (s 36-17(2) and (3)(b)), at most that excess and the losses left after net exempt income; 0.00 for none",
        loss_carry_back: "boolean: the company makes a loss carry back choice (Division 160); true is refused",
        excess_franking_offsets: "boolean: the company would have excess franking offsets for the year, disregarding tax losses or with the tax losses deducted (ss 36-17(5) and 36-55); true is refused",
        subdivision_165_b: "boolean: the company failed to maintain continuity of ownership and control during the year and does not satisfy the business continuity test (s 4-15(2) item 1); true is refused",
        tax_consolidated_group: "boolean: the company is a member of a consolidated group (Part 3-90); true is refused",
    }],
    optional: &[],
    // The deferred_tax example's year reconciled from accounting profit:
    // its plant, leave provision and prepayment differences.
    examples: fields! {
        year: Text("2025-26"),
        accounting_profit: Text("100000.00"),
        adjustments: Json(r#"[{"label": "Entertainment", "difference": "permanent", "effect": "add", "amount": "4000.00"}, {"label": "Plant: tax depreciation above accounting depreciation", "difference": "temporary", "effect": "subtract", "amount": "5000.00"}, {"label": "Leave provision: expense above leave paid", "difference": "temporary", "effect": "add", "amount": "2000.00"}, {"label": "Prepayment deducted before it is expensed", "difference": "temporary", "effect": "subtract", "amount": "1000.00"}]"#),
        net_exempt_income: Text("0.00"),
        opening_tax_losses: Text("0.00"),
        tax_losses_deducted: Text("0.00"),
        loss_carry_back: Flag(false),
        excess_franking_offsets: Flag(false),
        subdivision_165_b: Flag(false),
        tax_consolidated_group: Flag(false),
    },
};
pub(crate) static DEFERRED_TAX: Worksheet = Worksheet {
    kind: "deferred_tax",
    // AASB 112's applied paragraphs read the same for every reporting
    // period these years cover (compilations of March 2020 and September
    // 2023, AASB 18 Appendix D), and the s 23(2) rates are on the ATO's
    // tables for 2020-21 to 2025-26 and in compilation 66 for 2026-27.
    periods: Fixed(YEARS_2020_TO_2027),
    review: (
        "2026-11-22",
        "AASB 112 compilations of September 2023 (F2023C00930) and March 2020 (compilation no. 4) with their tables of amendments, paras 5, 7, 8, 15, 24, 34 to 36, 46 to 48, 53, 56, 58, 60, 61A to 63, 66 to 68, 74, 80, 81(c), 81(e), 85 and 86; AASB 2021-5; AASB 18 Appendix D (June 2024); AASB agenda decision on substantive enactment (December 2012); Income Tax Rates Act 1986 ss 23(2) and 23AA, compilation 66 (1 July 2026); ATO company tax rates for 2020-21 to 2025-26",
    ),
    evidence: NO_EVIDENCE,
    required: &[fields! {
        items: "list of 1 to 500 objects, each {label, class, carrying_amount, tax_base, opening_carrying_amount, opening_tax_base}: class is asset or liability, amounts in AUD at the end and start of the year (0.00 when the item did not exist), the tax base the amount attributed for tax purposes (AASB 112 paras 7 and 8)",
        unused_tax_losses: "AUD: tax losses carried forward at the end of the year (para 34)",
        opening_unused_tax_losses: "AUD: tax losses carried forward at the start of the year",
        unrecognised_deductible: "AUD: the deductible temporary differences and unused tax losses at the end of the year for which no deferred tax asset is recognised, as future taxable profit is not probable (paras 24, 34 to 36 and 81(e)); at most their total",
        opening_unrecognised_deductible: "AUD: the same amount at the start of the year",
        unrecognised_used: "AUD: the part of opening_unrecognised_deductible used in the year (losses deducted, deductible differences reversed) while it had no deferred tax asset, reducing current tax (para 80(e)); at most opening_unrecognised_deductible",
        accounting_profit: "AUD, may be negative: profit or loss before tax expense (para 5)",
        non_deductible_expenses: "AUD: expenses in accounting profit never deductible for tax",
        non_assessable_income: "AUD: income in accounting profit never assessable (exempt or non-assessable non-exempt)",
        taxable_income: "AUD: the company's taxable income for the year, after any tax losses deducted; 0.00 for a tax loss year, with the loss in unused_tax_losses",
        tax_offsets: "AUD: non-refundable tax offsets applied against the year's tax, at most the tax",
        base_rate_entity: "boolean: the company is a base rate entity for the year (Income Tax Rates Act 1986 s 23AA)",
        expected_rate: "base_rate_entity (25%) or standard (30%): the rate the company expects when the closing differences reverse (paras 47 and 48)",
        opening_expected_rate: "base_rate_entity or standard: the rate the opening balances were measured at; base_rate_entity is refused for 2020-21",
        business_combination: "boolean: deferred tax arises in a business combination; true is refused",
        uncertain_tax_treatment: "boolean: an uncertain tax treatment under AASB Interpretation 23 applies; true is refused",
        tax_consolidated_group: "boolean: the company is a member of a tax-consolidated group (AASB Interpretation 1052); true is refused",
        outside_profit_or_loss: "boolean: any tax relates to items recognised in other comprehensive income or equity (paras 61A to 63); true is refused",
    }],
    optional: &[],
    // Fabricated: plant, a leave provision and a prepayment of a company
    // that is not a base rate entity.
    examples: fields! {
        year: Text("2025-26"),
        items: Json(r#"[{"label": "Plant", "class": "asset", "carrying_amount": "70000.00", "tax_base": "50000.00", "opening_carrying_amount": "80000.00", "opening_tax_base": "65000.00"}, {"label": "Leave provision", "class": "liability", "carrying_amount": "12000.00", "tax_base": "0.00", "opening_carrying_amount": "10000.00", "opening_tax_base": "0.00"}, {"label": "Prepayment", "class": "asset", "carrying_amount": "3000.00", "tax_base": "0.00", "opening_carrying_amount": "2000.00", "opening_tax_base": "0.00"}]"#),
        unused_tax_losses: Text("0.00"),
        opening_unused_tax_losses: Text("0.00"),
        unrecognised_deductible: Text("0.00"),
        opening_unrecognised_deductible: Text("0.00"),
        unrecognised_used: Text("0.00"),
        accounting_profit: Text("100000.00"),
        non_deductible_expenses: Text("4000.00"),
        non_assessable_income: Text("0.00"),
        taxable_income: Text("100000.00"),
        tax_offsets: Text("0.00"),
        base_rate_entity: Flag(false),
        expected_rate: Text("standard"),
        opening_expected_rate: Text("standard"),
        business_combination: Flag(false),
        uncertain_tax_treatment: Flag(false),
        tax_consolidated_group: Flag(false),
        outside_profit_or_loss: Flag(false),
    },
};
