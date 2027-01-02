// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use super::super::Example::{Flag, Text, Whole};
use super::Periods::Fixed;
use super::{NO_EVIDENCE, Worksheet, YEARS_2024_TO_2027};

pub(crate) static SALARY_DIVIDEND: Worksheet = Worksheet {
    kind: "salary_dividend",
    // The years the site page covers whose individual tax parts
    // (resident-tax, low-income-tax-offset, medicare-levy and
    // medicare-levy-surcharge) are held: 2024-25 to 2026-27.
    periods: Fixed(YEARS_2024_TO_2027),
    review: (
        "2026-11-26",
        "ITAA 1997 ss 25-130, 202-60, 207-20 and 293-20, SGAA 1992 ss 10A and 17A and Income Tax Rates Act 1986 ss 23 and 26 on the ATO's legal database; the ATO's 'Super guarantee' page (QC18123, last updated 17 April 2026), Tables 21, 23 and 24; the site's salary and dividends page and its 10 cases (checked 19 November 2026)",
    ),
    evidence: NO_EVIDENCE,
    required: &[fields! {
        profit: "AUD: the company's profit before the owner's salary, its super guarantee and company tax, all paid out",
        base_rate_entity: "boolean: the company is a base rate entity for the year and its corporate tax rate for imputation purposes is 25% (Income Tax Rates Act 1986 s 23(2)); false for 30%",
        salary: "AUD: the owner's salary, whose super guarantee the profit also pays",
        other_taxable_income: "AUD: the owner's other taxable income; the cents are dropped",
        year: "income year: 2024-25, 2025-26 or 2026-27",
    }],
    optional: &[],
    examples: fields! {
        year: Text("2026-27"),
        profit: Text("200000.00"),
        base_rate_entity: Flag(true),
        salary: Text("100000.00"),
        other_taxable_income: Text("0.00"),
    },
};
pub(crate) static SOLE_TRADER_SET_ASIDE: Worksheet = Worksheet {
    kind: "sole_trader_set_aside",
    periods: Fixed(YEARS_2024_TO_2027),
    review: (
        "2026-11-26",
        "ITAA 1997 ss 25-130, 328-360 and 328-365 on the ATO's legal database; the ATO's 'Registering for GST' (last updated 14 September 2026) and 'Starting PAYG instalments' (last updated 17 December 2024); the site's sole trader page and its 7 cases (checked 19 November 2026)",
    ),
    evidence: NO_EVIDENCE,
    required: &[fields! {
        business_income: "AUD, exclusive of GST: the business's assessable income for the year",
        business_expenses: "AUD, exclusive of GST: the business's deductions, no more than business_income",
        wages: "AUD: salary and wages from a job (assessable labour income, ITAA 1997 s 25-130(4))",
        other_deductions: "AUD: deductions that are not the business's and not work-related (s 25-130(2)(c) to (g) would reduce the standard deduction by those), such as tax agent fees and gifts",
        personal_super_deducted: "AUD: personal super contributions claimed as a deduction, reportable super contributions",
        small_business_offset: "boolean: the individual is a small business entity whose net small business income is the profit (ITAA 1997 ss 328-355 and 328-365)",
        study_loan: "boolean: the individual has a study or training loan; refused for 2024-25",
        hospital_cover: "boolean: private patient hospital cover all year; false for none all year",
        gst_registered: "boolean: the business is registered for GST",
        gst_credits: "AUD: the year's GST credits, 0 unless registered and no more than the GST on business_income",
        invoice: "AUD, with GST: one invoice to split into the set-aside and the rest",
        year: "income year: 2024-25, 2025-26 or 2026-27",
    }],
    optional: &[],
    examples: fields! {
        year: Text("2026-27"),
        business_income: Text("22000.00"),
        business_expenses: Text("2000.00"),
        wages: Text("60000.00"),
        other_deductions: Text("0.00"),
        personal_super_deducted: Text("0.00"),
        small_business_offset: Flag(true),
        study_loan: Flag(false),
        hospital_cover: Flag(true),
        gst_registered: Flag(false),
        gst_credits: Text("0.00"),
        invoice: Text("1000.00"),
    },
};
pub(crate) static SALARY_PACKAGING: Worksheet = Worksheet {
    kind: "salary_packaging",
    periods: Fixed(YEARS_2024_TO_2027),
    review: (
        "2026-11-26",
        "FBTAA ss 5B(1D) to (1M), 57A, 135P and 135Q and ITAA 1997 s 25-130 on the ATO's legal database; the ATO's 'Fringe benefits tax - rates and thresholds' (last updated 20 May 2026) and Fringe benefits tax - a guide for employers, chapter 6 and its example at 6.10; the site's salary packaging page and its 12 cases (checked 19 November 2026)",
    ),
    evidence: NO_EVIDENCE,
    required: &[fields! {
        residency: "resident or foreign_resident: for the full year",
        employer: "charity (a registered public benevolent institution or health promotion charity, $30,000 cap) or hospital (a public or not-for-profit hospital or public ambulance service, $17,000 cap)",
        salary: "AUD in whole dollars: the year's salary before packaging",
        type_two_benefits: "AUD: the taxable value of benefits packaged that are not GST-creditable (Type 2)",
        type_one_benefits: "AUD: the taxable value of GST-creditable benefits packaged (Type 1)",
        meal_entertainment: "AUD: the taxable value of salary packaged meal entertainment (FBTAA s 5B(1M))",
        meal_entertainment_type_one: "boolean: the meal entertainment is GST-creditable (Type 1)",
        study_loan: "boolean: the employee has a study or training loan; refused for a foreign resident and for 2024-25",
        hospital_cover: "boolean: private patient hospital cover all year; false for none all year",
        year: "income year: 2024-25, 2025-26 or 2026-27",
    }],
    optional: &[],
    examples: fields! {
        year: Text("2026-27"),
        residency: Text("resident"),
        employer: Text("charity"),
        salary: Text("80000"),
        type_two_benefits: Text("9000.00"),
        type_one_benefits: Text("7700.00"),
        meal_entertainment: Text("3300.00"),
        meal_entertainment_type_one: Flag(false),
        study_loan: Flag(false),
        hospital_cover: Flag(true),
    },
};
pub(crate) static NOVATED_LEASE: Worksheet = Worksheet {
    kind: "novated_lease",
    periods: Fixed(YEARS_2024_TO_2027),
    review: (
        "2026-11-26",
        "FBTAA ss 8A, 9 and 135P on the ATO's legal database; the ATO's 'Fringe benefits tax - rates and thresholds' (last updated 20 May 2026), 'Luxury car tax rate and thresholds' (QC38161, last updated 1 June 2026) and 'FBT on plug-in hybrid electric vehicles'; Fringe benefits tax - a guide for employers, chapter 7; the site's novated lease page and its 13 cases (checked 19 November 2026)",
    ),
    evidence: NO_EVIDENCE,
    required: &[fields! {
        residency: "resident or foreign_resident: for the full year",
        salary: "AUD in whole dollars: the year's salary before the lease",
        study_loan: "boolean: the employee has a study or training loan; refused for a foreign resident and for 2024-25",
        hospital_cover: "boolean: private patient hospital cover all year; false for none all year",
        car: "bev, fcev, phev or other: a battery electric, hydrogen fuel cell or plug-in hybrid electric car, or any other car (FBTAA s 8A(2) to (4))",
        first_used: "date, YYYY-MM-DD: when the car was first held and used, no later than 31 March of the FBT year",
        commitment: "boolean: a plug-in hybrid was used before 1 April 2025 under a financially binding commitment that continues unchanged",
        first_sale_year: "income year, 2021-22 to 2026-27: the year of the car's first retail sale, for the fuel-efficient luxury car tax threshold",
        cost_price: "AUD, more than 0: the car's cost price (FBTAA s 136(1)), including GST",
        other_lct_supply: "boolean: luxury car tax became payable on another supply, lease or hire, or an importation of the car",
        lct_timing: "before_all, after_all, mixed_or_unknown or null: when luxury car tax first became payable against the year's benefits; required as before_all or after_all where the year needs one treatment",
        one_third_reduction: "boolean: the base value is reduced by one-third (FBTAA s 9(2)(c))",
        days_available: "integer: the days in the FBT year the car was available for private use, from first use",
        costs_with_gst: "AUD: the year's car costs that include GST and for which the employer is entitled to a full GST credit, such as lease payments, fuel or charging, servicing and tyres",
        costs_without_gst: "AUD: the year's car costs without GST, such as registration and insurance stamp duty",
        year: "income year: 2024-25, 2025-26 or 2026-27",
    }],
    optional: &[],
    examples: fields! {
        year: Text("2026-27"),
        residency: Text("resident"),
        salary: Text("100000"),
        study_loan: Flag(false),
        hospital_cover: Flag(true),
        car: Text("bev"),
        first_used: Text("2026-04-01"),
        commitment: Flag(false),
        first_sale_year: Text("2025-26"),
        cost_price: Text("60000.00"),
        other_lct_supply: Flag(false),
        lct_timing: Text("mixed_or_unknown"),
        one_third_reduction: Flag(false),
        days_available: Whole(365),
        costs_with_gst: Text("15000.00"),
        costs_without_gst: Text("1000.00"),
    },
};
pub(crate) static STAFF_COST: Worksheet = Worksheet {
    kind: "staff_cost",
    // The years the ATO's 'Super guarantee' tables 21, 23 and 24 give both
    // the percentage and the maximum contribution base for (read on
    // 26 November 2026).
    periods: Fixed(&[
        "2021-22", "2022-23", "2023-24", "2024-25", "2025-26", "2026-27",
    ]),
    review: (
        "2026-11-26",
        "ATO 'Super guarantee' (QC18123, last updated 17 April 2026), tables 21, 23 and 24; SGAA compilation 78 (1 July 2026), s 17A(2) 'charge percentage'; the site's staff cost page (tools/business-calculators/staff) and its test vectors",
    ),
    evidence: NO_EVIDENCE,
    required: &[fields! {
        wages: "AUD from 0: annual wages, paid leave included",
        other_costs: "AUD from 0: other annual costs (insurance, recruitment, relief staff, equipment), not paid leave already in wages",
    }],
    optional: &[fields! {
        super_amount: "AUD from 0: the super paid for the year, as the site's page takes it; give this or super_base, not both",
        super_base: "AUD from 0: the year's ordinary time earnings (to 2025-26) or qualifying earnings (2026-27) the super guarantee is worked on, at the year's percentage; to 2025-26 at most one quarter's maximum contribution base, in 2026-27 capped at the annual base; give this or super_amount, not both",
        payroll_tax_rate: "per cent from 0 to 100, at most 4 dp, default 0: the operator's effective payroll tax rate on wages plus super (payroll-tax works the statutory figure)",
        workers_compensation_rate: "per cent from 0 to 100, at most 4 dp, default 0: the operator's effective workers compensation premium rate on wages plus super (workers-compensation-premium works the statutory figure)",
    }],
    // Fabricated: $80,000.00 of wages, all ordinary time earnings.
    examples: fields! {
        year: Text("2026-27"),
        wages: Text("80000.00"),
        super_base: Text("80000.00"),
        other_costs: Text("1000.00"),
    },
};
pub(crate) static SUPER_PROJECTION: Worksheet = Worksheet {
    kind: "super_projection",
    // Mirrors of the site's pages: the first projected year's caps and
    // base, and s 14ZW as compiled on 1 October 2026; AASB 16 compilation
    // no. 8 applies to annual periods from 1 January 2024.
    periods: Fixed(&["2026-27"]),
    review: (
        "2026-11-26",
        "ASIC Corporations (Superannuation Calculators and Retirement Estimates) Instrument 2022/603 (F2022L00895, compilation no. 1) s 4 'assumed retirement age' and 'present value'; ITAA 1997 s 295-160 item 1; Income Tax Rates Act 1986 s 26(1)(a) (compilation no. 66); ATO 'Super guarantee' Table 23 and 'Contributions caps' Tables 1.1 and 4; ATO 'When you can withdraw your super' (preservation age); the site's assets/super-projection.mjs and its 13 cases",
    ),
    evidence: NO_EVIDENCE,
    required: &[fields! {
        age: "whole number from 15 to 74: the member's age now",
        balance: "AUD from 0: the account balance now",
        salary: "whole AUD from 0: 2026-27 salary before salary sacrifice, the qualifying earnings",
        employer_rate: "decimal fraction from 0 to 0.3, at most 4 places: employer contributions as a share of salary up to the maximum contribution base; 0.12 is the super guarantee, 0 if self-employed",
        salary_sacrifice: "AUD from 0: 2026-27 salary sacrifice and personal deductible contributions",
        after_tax_contributions: "AUD from 0: 2026-27 non-concessional contributions",
        return_rate: "decimal fraction from 0 to 0.2, at most 4 places: the yearly return after investment fees and tax on earnings",
        percent_fee: "decimal fraction from 0 to 0.05, at most 4 places: the administration fee as a share of the balance a year",
        admin_fee: "AUD from 0: the 2026-27 administration fee in dollars",
        insurance: "AUD from 0: 2026-27 insurance premiums",
        wage_growth: "decimal fraction from 0 to 0.1, at most 4 places: yearly growth after 2026-27 of the salary, contributions, the dollar fee, premiums and the maximum contribution base",
    }],
    optional: &[fields! {
        retirement_age: "whole number from 15 to 75: the retirement age entered, taken as the greater of it and the preservation age, 60 (Instrument 2022/603 s 4); default 67, or the next birthday's age from 67",
        discount_rate: "decimal fraction from 0 to 0.1, at most 4 places: the present value rate; default 0.037, the Instrument's",
    }],
    // The site's default projection.
    examples: fields! {
        year: Text("2026-27"),
        age: Whole(30),
        balance: Text("50000.00"),
        salary: Text("80000"),
        employer_rate: Text("0.12"),
        salary_sacrifice: Text("0"),
        after_tax_contributions: Text("0"),
        return_rate: Text("0.061"),
        percent_fee: Text("0.0011"),
        admin_fee: Text("59"),
        insurance: Text("599"),
        wage_growth: Text("0.037"),
    },
};
