// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use super::super::Example::{Flag, Json, Text, Whole};
use super::super::{FBT_BENCHMARK_INTEREST_RATES, FBT_CAR_PARKING_THRESHOLDS, keys};
use super::Periods::{Fixed, FromTable};
use super::{FBT_2026_TO_2027, Worksheet, evidence};

pub(crate) static FBT_INSTALMENT: Worksheet = Worksheet {
    kind: "fbt_instalment",
    // The car worksheets' years. The year ended 31 March 2028 is refused:
    // the change announced for 1 April 2027 was not law on 19 November
    // 2026.
    // FBTAA ss 101 to 112A, compilation 97 (1 July 2026), the same for
    // both years; the ATO's labels page was last updated 1 May 2025.
    periods: Fixed(FBT_2026_TO_2027),
    review: (
        "2026-11-22",
        "FBTAA ss 101 to 112B, compilation 97 (1 July 2026), with the formula images' text; the ATO's 'Fringe benefits tax (FBT) instalment' page (last updated 1 May 2025: labels F1 to F4, 6A and 6B, the reason codes and the varying example); Fringe benefits tax - a guide for employers, chapter 3 (the variation examples)",
    ),
    evidence: evidence(
        "ATO 'Fringe benefits tax (FBT) instalment' page; Fringe benefits tax - a guide for employers, chapter 3",
        "the varying example ($28,000 estimate at the December quarter after $20,000: $1,000, code 31) and the guide's $3,000, $4,000 and $600 varied instalments",
        "2025-05-01",
        "2026-11-22",
    ),
    required: &[fields! {
        quarter: "integer from 1 to 4: the instalment for the quarter ending 30 June, 30 September, 31 December or 31 March of the FBT year (FBTAA ss 103 and 109)",
    }],
    optional: &[fields! {
        ato_instalment: "AUD, without estimated_tax and then required: the ATO instalment amount the activity statement shows at label F1",
        estimated_tax: "AUD, to vary the instalment: the employer's estimate of the FBT payable for the year (label F2, FBTAA s 112(1))",
        previous_instalments: "AUD, with estimated_tax only, and then required for quarters 2 to 4: the instalments for the year that fell due before this one (FBTAA s 111(1A))",
        previous_credits: "AUD, with estimated_tax only; nil when not given: the credits claimed at 6B under FBTAA s 112A for earlier instalments of the year (s 111(1A))",
        reason_code: "integer, with estimated_tax only, and then required: the label F4 reason code, 22, 30, 31 or 32",
    }],
    // The Library's Cleancut example (Tax Examples, FBT, 3-045): an
    // electric car bought for $72,000 plus GST on 1 July 2025.
    // The ATO's varying example: the December quarter, a $28,000
    // estimate after $20,000 of instalments, reason code 31.
    examples: fields! {
        quarter: Whole(3),
        estimated_tax: Text("28000.00"),
        previous_instalments: Text("20000.00"),
        previous_credits: Text("0.00"),
        reason_code: Whole(31),
    },
};
pub(crate) static FBT_EV_EXEMPTION_CHECK: Worksheet = Worksheet {
    kind: "fbt_ev_exemption_check",
    periods: Fixed(FBT_2026_TO_2027),
    review: (
        "2026-11-19",
        "FBTAA ss 7(1), 8A, 53(1), 135P and 136(1), compilation 97 (1 July 2026); Treasury Laws Amendment (Electric Car Discount) Act 2022 (No. 86 of 2022), as made, s 8A(2)(c) and (5) as inserted, Schedule 1 item 7 and Schedule 2 item 5; A New Tax System (Luxury Car Tax) Act 1999 ss 5-20 and 25-1, compilation of 1 April 2025; the ATO's 'Electric cars exemption' (last updated 1 April 2026: its Shelly, John and GHI Co examples), 'FBT on plug-in hybrid electric vehicles' (last updated 14 March 2025: its Sonia, Simon, Tony, Courtney and pool car examples), 'Luxury car tax rate and thresholds' (last updated 1 June 2026) and 'Electric car discount – more sustainable fringe benefits tax treatment of electric cars' (last updated 3 November 2026: not yet law)",
    ),
    evidence: evidence(
        "tax-examples-fringe-benefits-tax-fbt",
        "3-045",
        "2026-06-30",
        "2026-11-19",
    ),
    required: &[fields! {
        vehicle: "battery_electric (only an electric motor for propulsion, no fuel cell or internal combustion engine: FBTAA s 8A(3)), hydrogen_fuel_cell_electric (an electric motor and a fuel cell converting hydrogen, no internal combustion engine: s 8A(4)), plug_in_hybrid_electric (an electric motor, energy taken and stored from an external source and an internal combustion engine: s 8A(5) as made) or other",
        car: "boolean, true when the vehicle is a car: a motor vehicle, except a motor cycle or similar vehicle, designed to carry a load of less than 1 tonne and fewer than 9 passengers (FBTAA s 136(1), ITAA 1997 s 995-1)",
        current_employee: "boolean, true when the benefit is provided in respect of the employment of a current employee (FBTAA s 8A(1)(a))",
        first_held_and_used: "YYYY-MM-DD date, the earliest day on which any person both held the car (owned it, including under hire purchase, leased it or had it made available) and used it or had it available for use (Electric Car Discount Act 2022 Sch 1 item 7(2)); not after the FBT year ends",
        first_retail_sale: "YYYY-MM-DD date of the car's first retail sale, whose financial year sets the fuel-efficient luxury car tax threshold (2012-13 to 2026-27); a sale after the FBT year comes after every benefit in it, so no threshold applies to it (FBTAA s 8A(1)(c))",
        luxury_car_tax_value: "AUD, the car's luxury car tax value at its first retail sale: its price including GST and customs duty, excluding luxury car tax and other Australian taxes, fees and charges such as registration and stamp duty, and including accessories supplied with it (LCT Act s 5-20)",
        luxury_car_tax_on_other_supply: "boolean, true when luxury car tax became payable on any other supply or importation of the car before the benefit (FBTAA s 8A(1)(c))",
    }],
    optional: &[fields! {
        commitment_before_1_april_2025: "boolean, for a plug_in_hybrid_electric vehicle only and then required: true when, before 1 April 2025, the employer, the employee or an associate of either committed (a financially binding commitment, not an option to extend) to the car's application or availability, in respect of the employee's employment by the employer, for a period that began before 1 April 2025 and includes the benefit (Electric Car Discount Act 2022 Sch 2 item 5(2)(b))",
        new_commitment_from_1_april_2025: "boolean, for a plug_in_hybrid_electric vehicle only and then required: true when, on or after 1 April 2025 and before or at the benefit, any of them committed again to the car's application or availability for a period that includes the benefit, as an exercised extension, a break in a novation, a change to the lease payments or residual value, or a change of employer does (item 5(2)(c); the ATO's 'FBT on plug-in hybrid electric vehicles')",
        exempt_benefit_before_1_april_2025: "boolean, for a plug_in_hybrid_electric vehicle only and then required: true when a car benefit relating to the car was provided before 1 April 2025 and was exempt under s 8A as it then read (item 5(2)(d) and (e))",
    }],
    examples: fields! {
        vehicle: Text("battery_electric"),
        car: Flag(true),
        current_employee: Flag(true),
        first_held_and_used: Text("2025-07-01"),
        first_retail_sale: Text("2025-07-01"),
        luxury_car_tax_value: Text("79200.00"),
        luxury_car_tax_on_other_supply: Flag(false),
    },
};
pub(crate) static FBT: Worksheet = Worksheet {
    kind: "fbt",
    periods: Fixed(FBT_2026_TO_2027),
    review: (
        "2026-11-04",
        "Calculating your FBT, steps 3 to 7 and the MantCo example; FBT return 2026 instructions, items 14A to 16; FBT rates and thresholds, the FBT rate and gross-up rates for years ending 31 March 2023 to 2027",
    ),
    evidence: evidence(
        "tax-examples-fringe-benefits-tax-fbt",
        "3-000, 3-020",
        "2026-06-30",
        "2026-09-15",
    ),
    required: &[fields! {
        type_one_value: "AUD",
        type_two_value: "AUD",
    }],
    optional: &[],
    examples: fields! {
        type_one_value: Text("1000.00"),
        type_two_value: Text("1000.00"),
    },
};
pub(crate) static FBT_CAR_STATUTORY: Worksheet = Worksheet {
    kind: "fbt_car_statutory",
    periods: FromTable(|| keys(FBT_BENCHMARK_INTEREST_RATES)),
    review: (
        "2026-10-29",
        "Fringe benefits tax - a guide for employers, 7.8 statutory formula method and examples 23 and 26; FBT return 2026 instructions, item 23A and example 6; Electric cars exemption, reportable fringe benefits",
    ),
    evidence: evidence(
        "tax-examples-fringe-benefits-tax-fbt",
        "3-020",
        "2026-06-30",
        "2026-10-29",
    ),
    required: &[fields! {
        cost_price: "AUD, the part of the base value the one-third reduction applies to: for a car the provider or an associate owned at the earliest holding time, its cost price with dealer delivery and accessories fitted at acquisition, excluding registration, tax on registration, insurance and extended warranty; otherwise its leased car value then, the lessor's cost price only if the lease began then and the lessor bought the car at or about that time, else its arm's-length purchase price",
        later_accessories: "AUD, non-business accessories fitted after the earliest holding time and still fitted in the year",
        one_third_reduction: "boolean",
        days_available: "integer from 0 to the days in the FBT year",
        employee_contribution: "AUD, the recipient's payment under FBTAA s 9(2)(e), net of any reimbursement",
        electric_car_exempt: "boolean",
    }],
    optional: &[fields! {
        first_use_date: "YYYY-MM-DD date the car was first held and used or available for use by anyone; when given, must be on or before 31 March of the FBT year and caps the private-use or holding days to the days remaining in the FBT year from that date inclusive (FBTAA s 9(1))",
    }],
    examples: fields! {
        cost_price: Text("32000.00"),
        later_accessories: Text("0.00"),
        one_third_reduction: Flag(false),
        days_available: Whole(274),
        employee_contribution: Text("0.00"),
        electric_car_exempt: Flag(false),
    },
};
pub(crate) static FBT_CAR_OPERATING_COST: Worksheet = Worksheet {
    kind: "fbt_car_operating_cost",
    periods: FromTable(|| keys(FBT_BENCHMARK_INTEREST_RATES)),
    review: (
        "2026-11-06",
        "Fringe benefits tax - a guide for employers, 7.9 operating cost method and example 31; FBT return 2026 instructions, item 23B and example 7; FBT rates and thresholds, benchmark interest rate; Electric cars exemption, reportable fringe benefits; Income Tax Assessment (Effective Life of Depreciating Assets) Determination 2025 (LI 2025/20, F2025L01097) and TR 2022/1, Table B, effective lives of cars",
    ),
    evidence: evidence(
        "tax-examples-fringe-benefits-tax-fbt",
        "3-020",
        "2026-06-30",
        "2026-10-29",
    ),
    required: &[fields! {
        running_costs: "AUD, GST-inclusive car expenses for the holding period under FBTAA s 10(3), including those the employee paid: repairs, maintenance and fuel, and registration and insurance attributable to the period; excluding insured repair expenses, an owned car's registration and insurance incurred before the provider owned it, and expenses the lessor bears under the lease",
        lease_charges: "AUD, for the holding period; 0 for an owned car",
        depreciated_value: "AUD, an owned car's FBTAA s 12 depreciated value at the start of the FBT year (cost price less earlier FBT deemed depreciation, not the income tax value), or its cost price if acquired in the year; a hire purchase car is owned; 0 for a leased car",
        effective_life_years: "years from 2, the car's effective life in the Commissioner's determination in effect when the provider last became its owner (FBTAA s 11(1AA)): 8 for cars generally, 5 for rental cars and 4 for taxis in Table B of the 2025 determination (LI 2025/20, F2025L01097) and TR 2022/1; 0 for a leased car or an owned car with no depreciated value left",
        days_held: "integer, the days in the holding period the car was owned or leased, from 0 to the days in the FBT year",
        business_use: "decimal fraction from 0 to 1",
        employee_contribution: "AUD, the recipient's payment under FBTAA s 10(3)(c), net of any reimbursement",
        statutory_formula_taxable_value: "AUD, the same car's s 9 value for the same holding period: fbt_car_statutory's taxable_value_before_exemption",
        electric_car_exempt: "boolean",
    }],
    optional: &[fields! {
        first_use_date: "YYYY-MM-DD date the car was first held and used or available for use by anyone; when given, must be on or before 31 March of the FBT year and caps the private-use or holding days to the days remaining in the FBT year from that date inclusive (FBTAA s 9(1))",
    }],
    examples: fields! {
        running_costs: Text("5200.00"),
        lease_charges: Text("0.00"),
        depreciated_value: Text("50000.00"),
        effective_life_years: Text("8"),
        days_held: Whole(365),
        business_use: Text("0.3636"),
        employee_contribution: Text("1500.00"),
        statutory_formula_taxable_value: Text("8500.00"),
        electric_car_exempt: Flag(false),
    },
};
pub(crate) static FBT_LOAN: Worksheet = Worksheet {
    kind: "fbt_loan",
    periods: FromTable(|| keys(FBT_BENCHMARK_INTEREST_RATES)),
    review: (
        "2026-11-15",
        "FBTAA ss 16 to 19 and s 136(1), notional amount of interest and statutory interest rate, compilation 97 (1 July 2026); Fringe benefits tax - a guide for employers, 8.5 and 8.8 and their examples; FBT return 2026 instructions, item 23C and example 8; FBT rates and thresholds, statutory or benchmark interest rate; Loan and debt waiver fringe benefits",
    ),
    evidence: evidence(
        "tax-examples-fringe-benefits-tax-fbt",
        "3-100",
        "2026-06-30",
        "2026-11-15",
    ),
    required: &[fields! {
        daily_balance_total: "AUD, the loan's balance at the end of each day in the FBT year on which the employee owed it, added together (a balance of $20,000 for 182 days is 3640000.00)",
        interest_accrued: "AUD, the interest that accrued on the loan in respect of the FBT year (FBTAA s 18(1)); 0.00 for an interest-free loan",
        income_use: "decimal fraction from 0 to 1, the share of the notional interest that would have been a once-only income tax deduction to the employee had they paid it (FBTAA s 19(1)(b)); 0 for a loan used only privately",
        accrued_interest_deduction: "AUD, the once-only deduction that would have been allowable to the employee for the interest accrued (FBTAA s 19(1)(ba), RD), at most interest_accrued; 0.00 when no interest accrued",
    }],
    optional: &[],
    examples: fields! {
        daily_balance_total: Text("7300000.00"),
        interest_accrued: Text("0.00"),
        income_use: Text("0"),
        accrued_interest_deduction: Text("0.00"),
    },
};
pub(crate) static FBT_MEAL_ENTERTAINMENT: Worksheet = Worksheet {
    kind: "fbt_meal_entertainment",
    // The methods use no published rate; the years are those the ATO's
    // return instructions and rates page were read for.
    periods: Fixed(FBT_2026_TO_2027),
    review: (
        "2026-11-16",
        "FBTAA ss 37AB, 37BA, 37CB and 37CD, compilation 97 (1 July 2026); Fringe benefits tax - a guide for employers, 14.8 methods of valuing meal entertainment; FBT return 2026 instructions, item 23P and example 18",
    ),
    evidence: evidence(
        "tax-examples-fringe-benefits-tax-fbt",
        "3-220",
        "2026-06-30",
        "2026-11-15",
    ),
    required: &[fields! {
        method: "50_50_split or 12_week_register",
        meal_entertainment_expenditure: "AUD, the employer's total expenses for providing meal entertainment in the FBT year to all persons, excluding amounts employees paid (FBTAA ss 37AB and 37CB(3))",
    }],
    optional: &[fields! {
        register_fringe_benefits_value: "AUD, 12_week_register only and required there: the total value of the meal entertainment fringe benefits in the 12 week register (FBTAA s 37CB(2))",
        register_meal_entertainment_value: "AUD, 12_week_register only and required there: the total value of all meal entertainment in the register, more than nil and at least register_fringe_benefits_value",
        register_first_year: "integer, 12_week_register only and required there: the FBT year ended 31 March the register was first valid for, from 4 years before year_ended to year_ended (FBTAA s 37CD); whether a later register replaced it is the operator's to establish",
        register_years_expenditure: "list of AUD decimal strings, 12_week_register only and required there when year_ended is after register_first_year: the employer's total meal entertainment expenses, excluding amounts employees paid as for meal_entertainment_expenditure (FBTAA ss 37AB and 37CB(3)), for each FBT year from register_first_year to the year before year_ended, oldest first; omit it, or give it empty, when they are the same year; the register ceased to be valid at the end of a year whose expenses were more than 20% higher than its first valid year's (s 37CD(3))",
    }],
    examples: fields! {
        method: Text("50_50_split"),
        meal_entertainment_expenditure: Text("4000.00"),
    },
};
pub(crate) static FBT_MEAL_ENTERTAINMENT_REGISTER: Worksheet = Worksheet {
    kind: "fbt_meal_entertainment_register",
    periods: Fixed(FBT_2026_TO_2027),
    review: (
        "2026-11-19",
        "FBTAA ss 37CA to 37CF, on the ATO's legal database; Fringe benefits tax - a guide for employers, 14.8 (chapter 14 last updated January 2020), 'Valid register' and 'Details to be included in register'",
    ),
    evidence: evidence(
        "ATO Fringe benefits tax - a guide for employers, chapter 14",
        "14.8, Valid register and Details to be included in register",
        "2020-01-01",
        "2026-11-19",
    ),
    required: &[fields! {
        register_start: "YYYY-MM-DD, the first day of the continuous period the 12 week register was kept for (FBTAA s 37CC(1))",
        register_end: "YYYY-MM-DD, its last day; at least 83 days after register_start",
        entries: "list of at most 10000 objects, one for each provision of meal entertainment the register records in its period, each with date (YYYY-MM-DD, within the period), recipients (an object of whole-number counts of employees, associates of employees and others), cost (AUD), kind (text, such as dinner or a corporate box), location (text), on_premises (boolean: on the employer's premises), in_house_dining_facility (boolean, for on_premises only: in an in-house dining facility under ITAA 1997 s 32-55) and fringe_benefits_value (AUD, required with cost: the part of the cost that is meal entertainment fringe benefits to employees and their associates, at most the cost and 0.00 when none received any). A detail the register does not record is left out or null, and the check reports it (FBTAA s 37CE(1))",
    }],
    optional: &[fields! {
        register_years_expenditure: "list of decimal strings, required when year_ended is a later year of the register's validity and refused otherwise: the meal entertainment expenses (FBTAA s 37CB(3)) of each FBT year from the register's first valid year to the year before year_ended, oldest first (s 37CD(3))",
    }],
    // A 12 week register kept from 1 May to 23 July 2025, so first valid
    // for the FBT year ended 31 March 2026, checked for that year.
    examples: fields! {
        register_start: Text("2025-05-01"),
        register_end: Text("2025-07-23"),
        entries: Json(r#"[{"date": "2025-05-14", "recipients": {"employees": 3, "associates": 0, "others": 2}, "cost": "500.00", "kind": "client dinner", "location": "restaurant", "on_premises": false, "fringe_benefits_value": "300.00"}, {"date": "2025-07-02", "recipients": {"employees": 10, "associates": 2, "others": 0}, "cost": "1200.00", "kind": "end of year party", "location": "the employer's office", "on_premises": true, "in_house_dining_facility": false, "fringe_benefits_value": "1200.00"}]"#),
    },
};
pub(crate) static FBT_CAR_PARKING: Worksheet = Worksheet {
    kind: "fbt_car_parking",
    periods: FromTable(|| keys(FBT_CAR_PARKING_THRESHOLDS)),
    review: (
        "2026-11-16",
        "FBTAA ss 39A, 39C, 39D, 39DA, 39E, 39FA to 39FE and 39GB to 39GF, compilation 97 (1 July 2026); Fringe benefits tax - a guide for employers, chapter 16, 16.2.5, 16.2.8, examples 12, 13, 15, 17 and 18 and the 12 week register steps; FBT return 2026 instructions, item 23N and example 17; FBT rates and thresholds, car parking threshold; Car parking and FBT",
    ),
    evidence: evidence(
        "tax-examples-fringe-benefits-tax-fbt",
        "3-055",
        "2026-06-30",
        "2026-11-15",
    ),
    required: &[fields! {
        method: "commercial_parking_station, market_value, average_cost, spaces or 12_week_register",
        first_business_day_fee: "AUD, every method but spaces, which takes it for each group of spaces: the highest of the lowest all-day fees the commercial parking stations within 1 km each charged on the first business day of the FBT year: car parking benefits arise only when one station's lowest fee is more than the car parking threshold (FBTAA s 39A(1)(a)(iii); the employer's guide, example 12), and benefits are valued at their own fee, which can be lower",
    }],
    optional: &[fields! {
        benefits: "integer from 0, commercial_parking_station, market_value and average_cost only and required there: the car parking fringe benefits provided in the FBT year",
        lowest_fee: "AUD, commercial_parking_station only and required there: the lowest all-day fee any commercial parking station within 1 km charged on each day a benefit was provided (FBTAA s 39C), the same on every one of those days; a fee for another period is converted under s 39E",
        market_value: "AUD, market_value only and required there: the amount the recipient could reasonably be expected to have paid the provider for each benefit at arm's length (FBTAA s 39D(2)(a)), the same for every benefit, as a suitably qualified valuer at arm's length reported it before the declaration date in the approved form (s 39D(3))",
        first_day_fee: "AUD above nil, average_cost only and required there: the lowest all-day fee any commercial parking station within 1 km charged on the day a car parking benefit was first provided in the FBT year (FBTAA s 39DA(3), A)",
        last_day_fee: "AUD above nil, average_cost only and required there: the lowest all-day fee any commercial parking station within 1 km charged on the day a car parking benefit was last provided in the FBT year (FBTAA s 39DA(3), B)",
        employee_contribution: "Required for commercial_parking_station, market_value, average_cost and spaces. AUD net of reimbursements. For the first 3 methods, give the amount for one benefit, or a total no greater than one benefit's value. For a larger combined amount, give an object with capped_total (decimal string, up to 3 decimal places to retain half-cents in average cost), the total after limiting each payment to its own benefit's value (FBTAA ss 39C, 39D and 39DA). For spaces give every relevant recipients contribution for the employees the election covers, for the FBT year (s 39FE)",
        space_groups: "list, spaces only and required there: one object for each group of spaces with at least one car parking benefit in the FBT year for an employee the election covers and the same daily rate amount and availability period, with first_business_day_fee (AUD, as above, for the stations within 1 km of the spaces' premises; more than the car parking threshold), daily_rate_amount (AUD above nil, a benefit's value for the space by the commercial parking station, market value or average cost method, as if there were no recipients contribution; FBTAA s 39FC), availability_days (integer from 1, the days from the first to the last day in the FBT year with a car parking benefit for the space; s 39FD) and spaces (integer from 1)",
        employees_at_start: "integer from 1, spaces only and required there: the employees the election covers at the start of the parking period, the first day in the FBT year a covered space gave rise to a car parking fringe benefit for one of them (FBTAA s 39FB(3) and (5))",
        employees_at_end: "integer from 1, spaces only and required there: the employees the election covers at the end of the parking period, the last such day (FBTAA s 39FB(3) and (5))",
        eligible_spaces_at_start: "integer from 1, spaces only and required there: the spaces with an availability period at the start of the parking period (FBTAA s 39FB(1), (4) and (5))",
        eligible_spaces_at_end: "integer from 1, spaces only and required there: the spaces with an availability period at the end of the parking period (FBTAA s 39FB(1), (4) and (5))",
        register_value: "AUD, 12_week_register only and required there: the total value of car parking benefits (register) under FBTAA s 39GC, the register period's benefits valued by the commercial parking station, market value or average cost method, net of recipients' payments",
        availability_days: "integer from 1 to the days in the FBT year, 12_week_register only and required there: the days in the car parking availability period (FBTAA s 39GD), from the first to the last day in the FBT year with a car parking benefit for an employee the election covers",
        register_first_year: "integer, 12_week_register only and required there: the FBT year ended 31 March the register was first valid for, from 4 years before year_ended to year_ended (FBTAA s 39GF); whether it has since ceased to be valid is the operator's to establish",
    }],
    examples: fields! {
        method: Text("commercial_parking_station"),
        first_business_day_fee: Text("18.00"),
        benefits: Whole(230),
        lowest_fee: Text("18.00"),
        employee_contribution: Json(r#"{"capped_total":"1000.00"}"#),
    },
};
