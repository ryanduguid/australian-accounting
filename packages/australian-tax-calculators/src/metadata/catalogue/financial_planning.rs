// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use super::super::Example::{Flag, Json, Text, Whole};
use super::Periods::Fixed;
use super::{NO_EVIDENCE, Worksheet, YEARS_2020_TO_2027};

pub(crate) static DEFERRED_REVENUE: Worksheet = Worksheet {
    kind: "deferred_revenue",
    // AASB 119 paras 8, 9, 11, 13, 15, 16, 67, 68, 70, 72, 75 to 87 and 153 to 156
    // read the same for every reporting period ending in these years: since
    // 2016 only para 3 (AASB 2021-7, an editorial reference), para 8 (insurance
    // definitions) and paras 57 and 156 (cross-references to para 122A, AASB
    // 2018-2, periods from 1 January 2019) changed, and AASB 2022-9 changes
    // footnote Aus1 alone. AASB 101 para 69(d) changed for periods beginning
    // from 1 January 2024 (AASB 2020-1); the caller's right to defer follows it.
    // AASB 15 paras 35 to 45, 105 to 108 and B14 to B18 were not amended
    // after 2014 (the compilation's table of amendments, read on
    // 24 November 2026), so they read the same for every year.
    periods: Fixed(YEARS_2020_TO_2027),
    review: (
        "2026-11-24",
        "AASB 15 compilations of December 2022 (COMPdec22_07-26 and COMPdec22_01-23) with the table of amendments to the Standard, paras 18 to 21, 35 to 45, 47 to 90, 91 to 104, 105 to 108 and B14 to B19; AASB 108 compilation no. 3 (F2023C00187), paras 36 to 38",
    ),
    evidence: NO_EVIDENCE,
    required: &[fields! {
        contract_amount: "AUD above 0: the transaction price allocated to the performance obligation (AASB 15 paras 47 to 90), established by the operator",
        start: "YYYY-MM-DD: the first day of the performance period, in the year",
        end: "YYYY-MM-DD: the last day of the performance period, on or after start, the period at most 120 months",
        pattern: "daily, monthly or milestones: the operator's measure of progress, time elapsed by day or by whole calendar month on a straight-line basis (paras B14 and B18, where the entity's efforts are expended evenly; monthly counts whole calendar months ended and needs start on a month's first day and end on a month's last day) or milestones reached (para B15)",
        period_ends: "list of 1 to 120 YYYY-MM-DD dates in strictly ascending order: the reporting dates the schedule shows",
        billed: "list of 0 to 500 objects {date, amount}: amounts that became unconditionally due on that date, as by an invoice (AASB 15 paras 106 and 108), in AUD above 0 totalling no more than contract_amount",
        received: "list of 0 to 500 objects {date, amount}: payments the customer made on that date, billed or not, in AUD above 0 totalling no more than contract_amount; receipts settle billings first",
        variable_consideration: "boolean: the price includes variable consideration (paras 50 to 59); true is refused",
        significant_financing_component: "boolean: the contract has a significant financing component (paras 60 to 65); true is refused",
        estimate_changed: "boolean: the measure of progress or an estimate in it changed over the periods shown (AASB 15 para 43; AASB 108 paras 36 to 38); true is refused",
    }],
    optional: &[fields! {
        milestones: "list of 1 to 100 objects {label, date, amount}, required with pattern milestones and refused otherwise: each milestone's label, its date in the performance period and the part of contract_amount the operator has established it depicts as progress, the amounts summing to contract_amount (AASB 15 para B15)",
    }],
    // Fabricated: a year's support contract paid in advance.
    examples: fields! {
        year: Text("2025-26"),
        contract_amount: Text("12000.00"),
        start: Text("2025-07-01"),
        end: Text("2026-06-30"),
        pattern: Text("daily"),
        period_ends: Json(r#"["2025-09-30", "2025-12-31", "2026-03-31", "2026-06-30"]"#),
        billed: Json(r#"[{"date": "2025-07-01", "amount": "12000.00"}]"#),
        received: Json(r#"[{"date": "2025-07-01", "amount": "12000.00"}]"#),
        variable_consideration: Flag(false),
        significant_financing_component: Flag(false),
        estimate_changed: Flag(false),
    },
};
pub(crate) static WIP_LOCKUP: Worksheet = Worksheet {
    kind: "wip_lockup",
    // A management measure with no statutory rate: the years the other
    // AASB worksheets take.
    periods: Fixed(YEARS_2020_TO_2027),
    review: (
        "2026-11-24",
        "Ozzit function reference v3.7.0 (oz.WIPDaysλ, oz.ReceivableDaysλ and oz.CashConversionCycleλ, with their examples), on duguid.com.au; the site's tools/wip-schedule page (construction WIP, no lock-up)",
    ),
    evidence: NO_EVIDENCE,
    required: &[fields! {
        entries: "list of 1 to 5,000 objects {label, date, amount}: unbilled work in progress, each dated when the work was done (on or before as_at), in AUD from 0 at the firm's valuation basis (charge-out value or cost)",
        as_at: "YYYY-MM-DD: the date the WIP is aged at, in the year",
        fee_revenue: "AUD above 0: fee revenue over the days, with WIP at charge-out value, or cost of sales with WIP at cost (oz.WIPDaysλ's RelatedFlow)",
        receivables: "AUD from 0: trade receivables, the closing balance or the average of opening and closing",
        billings: "AUD above 0: credit sales billed over the days, on the receivables' GST basis (oz.ReceivableDaysλ's Sales)",
    }],
    optional: &[fields! {
        bucket_days: "list of 1 to 6 strictly ascending whole numbers from 1 to 3,650: each ageing bucket's last day of age, the last bucket open; default [30, 60, 90]",
        days: "whole number from 1 to 3,660: the days fee_revenue and billings cover, 365 for a year, 90 for a rolling quarter; default 365",
    }],
    // Fabricated: a practice's WIP at 30 June 2026.
    examples: fields! {
        year: Text("2025-26"),
        as_at: Text("2026-06-30"),
        entries: Json(r#"[{"label": "Client A", "date": "2026-06-30", "amount": "5000.00"}, {"label": "Client B", "date": "2026-05-30", "amount": "2500.00"}, {"label": "Client C", "date": "2025-12-01", "amount": "1250.50"}]"#),
        fee_revenue: Text("300000.00"),
        receivables: Text("60000.00"),
        billings: Text("320000.00"),
    },
};
pub(crate) static BREAK_EVEN: Worksheet = Worksheet {
    kind: "break_even",
    // Planning arithmetic the site's pages mirror, with no statutory rate:
    // the years the other management worksheets take.
    periods: Fixed(YEARS_2020_TO_2027),
    review: (
        "2026-11-26",
        "The site's break-even page (tools/business-calculators/break-even), its engine and test vectors, on ryanduguid.github.io main; Business Queensland's break-even and profit page as the page cites it",
    ),
    evidence: NO_EVIDENCE,
    required: &[fields! {
        fixed_costs: "AUD from 0: fixed costs for the period",
        price: "AUD from 0: selling price a unit, above variable_cost, on the same GST basis",
        variable_cost: "AUD from 0: variable cost a unit",
    }],
    optional: &[],
    // The site's break-even example.
    examples: fields! {
        year: Text("2025-26"),
        fixed_costs: Text("1000.00"),
        price: Text("30.00"),
        variable_cost: Text("18.00"),
    },
};
pub(crate) static CASH_FORECAST: Worksheet = Worksheet {
    kind: "cash_forecast",
    periods: Fixed(YEARS_2020_TO_2027),
    review: (
        "2026-11-26",
        "The site's 13-week cash forecast page (tools/business-calculators/cash), its engine and test vectors, on ryanduguid.github.io main; business.gov.au's cash flow page as the page cites it",
    ),
    evidence: NO_EVIDENCE,
    required: &[fields! {
        opening: "AUD, may be negative: the bank balance at the start of week 1",
        buffer: "AUD from 0: the minimum cash to keep",
        weeks: "list of 13 objects {receipts, payments}, each in AUD from 0: the bank receipts and payments expected in each week, GST included where the cash includes it",
    }],
    optional: &[fields! {
        delayed_receipt: "object {week, amount, delay_weeks}: part of one week's receipts, already in that week's receipts, moved later by 0 to 13 whole weeks; week 1 to 13, amount in AUD from 0 up to that week's receipts; moved past week 13 it is reported as deferred_beyond_week_13 and leaves the balance",
        start_date: "YYYY-MM-DD: week 1's first day; each week then shows its start_date and end_date, 7 days each",
    }],
    // The site's cash page example: $600.00 of week 13's receipts moved 1 week.
    examples: fields! {
        year: Text("2025-26"),
        opening: Text("-50.00"),
        buffer: Text("100.00"),
        weeks: Json(r#"[{"receipts": "0", "payments": "0"}, {"receipts": "0", "payments": "0"}, {"receipts": "0", "payments": "0"}, {"receipts": "0", "payments": "0"}, {"receipts": "0", "payments": "0"}, {"receipts": "0", "payments": "0"}, {"receipts": "0", "payments": "0"}, {"receipts": "0", "payments": "0"}, {"receipts": "0", "payments": "0"}, {"receipts": "0", "payments": "0"}, {"receipts": "0", "payments": "0"}, {"receipts": "0", "payments": "0"}, {"receipts": "1000", "payments": "0"}]"#),
        delayed_receipt: Json(r#"{"week": 13, "amount": "600", "delay_weeks": 1}"#),
    },
};
pub(crate) static HOURLY_RATE: Worksheet = Worksheet {
    kind: "hourly_rate",
    periods: Fixed(YEARS_2020_TO_2027),
    review: (
        "2026-11-26",
        "The site's hourly pricing page (tools/business-calculators/hourly), its engine and test vectors, on ryanduguid.github.io main; Business Queensland's pricing page as the page cites it",
    ),
    evidence: NO_EVIDENCE,
    required: &[fields! {
        annual_costs: "AUD from 0: annual costs to cover, owner remuneration included where it must be covered before profit",
        target_profit: "AUD from 0: target annual profit",
        billable_hours: "hours from 0.01 to 8,784, at most 2 dp: annual billable hours",
    }],
    optional: &[],
    // The site's hourly page boundary case: $100 over 3 hours.
    examples: fields! {
        year: Text("2025-26"),
        annual_costs: Text("100.00"),
        target_profit: Text("0"),
        billable_hours: Text("3"),
    },
};
pub(crate) static FIXED_FEE: Worksheet = Worksheet {
    kind: "fixed_fee",
    periods: Fixed(YEARS_2020_TO_2027),
    review: (
        "2026-11-26",
        "The site's fixed fee page (tools/business-calculators/fixed-fee), its engine and test vectors, on ryanduguid.github.io main; GST Act s 9-70 on the ATO's legal database",
    ),
    evidence: NO_EVIDENCE,
    required: &[fields! {
        hours: "hours from 0.01 to 8,784, at most 2 dp: the estimated hours for the work",
        rate: "AUD from 0: the hourly rate, or the cost an hour with a margin, before GST",
        margin_percent: "per cent from 0 to 99.99, at most 2 dp: the margin as a share of the fee; 0 when the rate already includes profit",
        round_to: "0.01, 10, 50 or 100, as a string: the step the fee rounds up to",
        add_gst: "boolean: add GST at 10% of the fee",
        instalments: "whole number from 1 to 24: monthly instalments; the first carries the cents left over",
    }],
    optional: &[],
    // The site's fixed fee example.
    examples: fields! {
        year: Text("2025-26"),
        hours: Text("18.5"),
        rate: Text("95.00"),
        margin_percent: Text("40"),
        round_to: Text("10"),
        add_gst: Flag(true),
        instalments: Whole(12),
    },
};
