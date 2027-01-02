// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use super::super::Example::{Flag, Json, Text, Whole};
use super::Periods::Fixed;
use super::{NO_EVIDENCE, Worksheet, YEARS_2022_TO_2027, YEARS_2024_TO_2027, YEARS_2025_TO_2027};

pub(crate) static CHATTEL_MORTGAGE_SCHEDULE: Worksheet = Worksheet {
    kind: "chattel_mortgage_schedule",
    periods: Fixed(YEARS_2022_TO_2027),
    review: (
        "2026-12-06",
        "ITAA 1997 ss 8-1, 240-10 and 995-1 'hire purchase agreement', compilation 268 (1 October 2026); GST Act ss 9-75, 9-90, 11-25, 11-30, 29-10, 40-5 and 69-10, compilation 96 (1 January 2026); the ATO's GST issues register 'Financial services - questions and answers' (issues 1.1, 1.14 and 1.19 to 1.21, updated to 2 May 2013), TR 93/16 (paras 2, 18 and 28 to 31) and 'Purchasing a motor vehicle' (last updated 3 June 2026: the 2026-27 car limit and Darren's example); for the earlier contracts, ITAA 1997 compilations 234 and 243, GST Act compilations 89 and 90, and the ATO's 'Assets and exclusions', Table 2; for a substituted accounting period, ITAA 1936 ss 18 and 18A (compilations 179A, 1 July 2022, and 193, 1 October 2026), ITAA 1997 s 4-10(2) and the ATO's PS LA 2007/21 para 4A (amended to 18 July 2024); for fees, stamp duty and the Division 40 cost, ITAA 1997 ss 25-25, 27-80, 40-175, 40-180, 40-185 and 40-230 on the ATO's legal database, ATO ID 2002/933 and the ATO's 'Guide to depreciating assets 2026' (car limit), read on 6 December 2026; for deposit and trade-in dates, GST Act s 99-5, GSTR 2000/29 (paras 54 to 57) and GSTR 2006/2 (paras 31 and 36), read on 6 December 2026",
    ),
    evidence: [
        "GST: Transport, Travel and Vehicles",
        "12-110 (the car limit on input tax credits)",
        "2025-06-03",
        "2026-11-19",
    ],
    required: &[fields! {
        amount_financed: "AUD, the amount lent: paid to the supplier for the goods (the price less any deposit or trade-in), with any fees and stamp duty given as financed",
        instalments: "integer, the number of instalments: 1 to 360 monthly, 1,565 weekly, 782 fortnightly, 120 quarterly or 30 annual",
        balloon: "AUD, paid at the end of the term; 0.00 for none",
        timing: "in_arrears (each instalment at its period's end) or in_advance (at its start)",
        start_date: "YYYY-MM-DD, the day of the purchase and the loan, within the income year",
    }],
    optional: &[fields! {
        instalment: "AUD, the level instalment, from which the rate is found; give it or annual_rate, not both",
        annual_rate: "decimal fraction from 0 to 1, the stated annual rate, charged annual_rate / 12 a month or / 52 a week, from which the instalment is worked out; for monthly or weekly instalments in arrears only; give it or instalment, not both",
        frequency: "weekly, fortnightly, monthly, quarterly or annual, the instalments' frequency; monthly when omitted",
        deposit: "AUD, paid at or before the purchase towards the price (see deposit_date), beside the amount financed; 0.00 when omitted",
        deposit_date: "the day the deposit was paid (YYYY-MM-DD), on or before start_date and in its income year (or substituted accounting period); start_date when omitted. An earlier day changes no amount and is listed in paid_before_start; with gst other than registered false it is refused, as the tax period of the input tax credit (GST Act s 29-10) then turns on facts not given. Refused without a deposit above nil",
        trade_in: "AUD, the trade-in allowance credited at or before the purchase towards the price (see trade_in_date); 0.00 when omitted",
        trade_in_date: "the day the trade-in was handed over and credited (YYYY-MM-DD), on or before start_date and in its income year (or substituted accounting period); start_date when omitted. An earlier day changes no amount and is listed in paid_before_start; with gst other than registered false it is refused, as the tax period of the input tax credit (GST Act s 29-10) then turns on facts not given. Refused without a trade_in above nil",
        gst: "object of GST facts, for the purchaser's input tax credit on the price: as hire_purchase_schedule takes them. A passenger_car worth more than the car limit and not quoted for has its credit capped at 1/11 of the limit (GST Act s 69-10(1)). tax_invoices: one or separate gives the same figures, as the loan is a separate, input taxed supply (s 40-5(1))",
        substituted_accounting_period: "object of start and end (YYYY-MM-DD): the substituted accounting period (ITAA 1936 s 18) that start_date falls in, the 12 months ending on a day other than in June or on 28 or 29 February, in lieu of the income year given (PS LA 2007/21 para 4A); later periods end on the same day each year. The interest is then totalled by these periods; the ordinary 1 July to 30 June year when omitted",
        fees: "list of 1 to 20 objects of date (YYYY-MM-DD), amount (AUD above nil) and financed (boolean, true when amount_financed includes it): each a fee for borrowing the money, incurred in the income year (or substituted accounting period) the loan is made. A fee without a date, or dated after the term's last day, is refused. They are set apart as borrowing expenses (ITAA 1997 s 25-25) with the loan's start and term end, and a financed fee is taken out of the price",
        stamp_duty: "object of date (YYYY-MM-DD), amount (AUD above nil) and financed (boolean): stamp duty paid in relation to starting to hold the goods, such as duty on a vehicle's transfer, incurred in the income year (or substituted accounting period) the loan is made. It is in the goods' cost (ITAA 1997 s 40-180(3)), and taken out of the price when financed",
        division_40_cost: "object of car_limit (boolean, true for a car designed mainly for carrying passengers that s 40-230(2) does not except): asks for the goods' Division 40 cost, the price and stamp duty less the input tax credit (ITAA 1997 ss 40-180 and 27-80(1)), reduced for a car to the car limit for the financial year of start_date (s 40-230(1)). Needs the gst facts; refused with a trade-in, or with car_limit true when the gst asset is other",
    }],
    examples: fields! {
        year: Text("2026-27"),
        amount_financed: Text("45000.00"),
        annual_rate: Text("0.0799"),
        instalments: Whole(60),
        balloon: Text("5000.00"),
        timing: Text("in_arrears"),
        start_date: Text("2026-07-15"),
    },
};
pub(crate) static LOAN_TRANSACTIONS: Worksheet = Worksheet {
    kind: "loan_transactions",
    periods: Fixed(YEARS_2024_TO_2027),
    review: (
        "2026-11-19",
        "ITAA 1997 s 8-1, compilation 268 (1 October 2026)",
    ),
    evidence: [
        "ITAA 1997, compilation 268",
        "s 8-1",
        "2026-10-01",
        "2026-11-19",
    ],
    required: &[fields! {
        opening_balance: "AUD, the balance owing at the start of start_date; 0.00 for a new loan",
        annual_rate: "decimal fraction from 0 to 1, the annual interest rate from start_date",
        start_date: "YYYY-MM-DD, the statement's first day, within the income year",
        end_date: "YYYY-MM-DD, the statement's last day, on or after start_date and less than 30 years after it",
        transactions: "list of at most 5,000 objects in date order, each with date (YYYY-MM-DD, from start_date to end_date), kind (drawing or repayment) and amount (AUD); [] for none",
    }],
    optional: &[fields! {
        rate_changes: "list of objects in date order, each with date (YYYY-MM-DD, after start_date and by end_date, one change a day) and annual_rate (decimal fraction from 0 to 1), the rate from that day",
    }],
    examples: fields! {
        year: Text("2026-27"),
        opening_balance: Text("0.00"),
        annual_rate: Text("0.073"),
        start_date: Text("2026-07-01"),
        end_date: Text("2026-09-30"),
        transactions: Json(r#"[{"date": "2026-07-01", "kind": "drawing", "amount": "10000.00"}, {"date": "2026-08-31", "kind": "repayment", "amount": "1000.00"}]"#),
    },
};
pub(crate) static HIRE_PURCHASE_SCHEDULE: Worksheet = Worksheet {
    kind: "hire_purchase_schedule",
    periods: Fixed(YEARS_2022_TO_2027),
    review: (
        "2026-12-06",
        "ITAA 1997 Division 240 (ss 240-17, 240-20, 240-25, 240-55, 240-60, 240-65, 240-70, 240-75, 240-85, 240-105 and 240-110), s 40-230 and s 995-1 'termination amount', compilation 268 (1 October 2026); GST Act ss 9-70, 9-75, 9-90, 11-5, 11-25, 11-30, 29-10, 69-10 and 158-5, compilation 96 (1 January 2026); the ATO's 'GST – Hire purchase and leasing' (last updated 6 April 2017), 'Purchasing a motor vehicle' (last updated 3 June 2026: the 2026-27 car limit), 'Assets and exclusions' (last updated 27 May 2026: the 2022-23 to 2025-26 car limits) and the GST issues register 'Financial services - questions and answers' (issues 1.1, 1.3, 1.9, 1.15 and 1.17, updated to 7 September 2012 and 2 May 2013); for the earlier contracts, ITAA 1997 compilations 234 and 243, GST Act compilations 89 and 90, and the ATO's 'Assets and exclusions', Table 2; for deposit and trade-in dates and separate tax invoices, GST Act s 99-5 and GSTR 2000/29 (paras 54 to 57 and 104A) and GSTR 2006/2 (paras 31 and 36), read on 6 December 2026",
    ),
    evidence: [
        "ATO Legal database, ITAA 1997 Division 240",
        "s 240-60(1) steps 1 to 4, with s 240-60 as amended by No 79 of 2010",
        "2026-11-15",
        "2026-11-15",
    ],
    required: &[fields! {
        amount_financed: "AUD, the notional loan principal: the price of the goods less any deposit or trade-in",
        balloon: "AUD, paid at the end of the term (with the last instalment in arrears, at the end of its period in advance) and shown as the last period's balloon; 0.00 for none",
        timing: "in_arrears (each instalment at its period's end) or in_advance (at its start)",
        start_date: "YYYY-MM-DD, the day the agreement starts, within the income year",
    }],
    optional: &[fields! {
        instalment: "AUD, the level instalment; required without segments and refused with them",
        instalments: "integer, the number of instalments: 1 to 360 monthly, 1,565 weekly, 782 fortnightly, 120 quarterly or 30 annual; required without segments and refused with them",
        frequency: "weekly, fortnightly, monthly, quarterly or annual, the level instalments' frequency; monthly when omitted; omit with segments",
        segments: "list of objects in place of instalment, instalments and frequency, each with start (YYYY-MM-DD: the first segment's is the start_date, each later one's the end of the segment before it), count (integer of 1 or more), amount (AUD, 0.00 for a payment holiday) and frequency (all weekly or fortnightly, or all monthly, quarterly or annual), ending within 30 years",
        deposit: "AUD, paid at or before the start for the cost of the goods, beside the amount financed (ITAA 1997 s 240-25(3)); 0.00 when omitted",
        deposit_date: "the day the deposit was paid (YYYY-MM-DD), on or before start_date and in its income year; start_date when omitted. An earlier day changes no amount and is listed in paid_before_start; with gst other than registered false it is refused, as the tax period of the input tax credit (GST Act s 29-10) then turns on facts not given. Refused without a deposit above nil",
        trade_in: "AUD, credited by the financier as paid at or before the start for the cost of the goods (s 240-25(3)); 0.00 when omitted",
        trade_in_date: "the day the trade-in was handed over and credited (YYYY-MM-DD), on or before start_date and in its income year; start_date when omitted. An earlier day changes no amount and is listed in paid_before_start; with gst other than registered false it is refused, as the tax period of the input tax credit (GST Act s 29-10) then turns on facts not given. Refused without a trade_in above nil",
        payout: "object with date (YYYY-MM-DD, the end of an arrangement payment period before the end of the term), amount (AUD) and known_at_start (boolean: false states the payout was neither known nor expected at the start, so the reasonable estimate then was no payout; true is refused): an early payout replacing every payment due on or after its date; refused with gst",
        gst: "object of GST facts, for an input tax credit: registered (boolean: true for a hirer registered or required to be registered for GST, false for one neither registered nor required to be registered for GST, GST Act s 11-5(d)); when true, accounting_basis (cash or accruals), creditable_purpose (decimal fraction from 0 to 1) and asset (passenger_car, a car GST Act s 69-10 applies to, or other); for a passenger_car, first_used_year (2022-23 to 2026-27), gst_inclusive_market_value (AUD), luxury_car_tax (AUD) and quotes_abn_for_luxury_car_tax (boolean). A missing fact gives no GST figure. For a passenger_car above the car limit where the hirer may not quote an ABN for luxury car tax, give separate_tax_invoice with the held invoice's goods and finance consideration and GST amounts, or see gst.review. tax_invoices: one (the default) or separate, beside registered true or false; separate tax invoices for the goods and the credit are refused unless registered is false, when the hirer, neither registered nor required to be registered, has no input tax credit (GST Act s 11-5(d)) and the figures are those of one invoice. separate_tax_invoice is one held tax invoice that separately identifies the goods and finance supplies, not tax_invoices separate, which is refused beside it for a registered hirer",
    }],
    examples: fields! {
        year: Text("2026-27"),
        amount_financed: Text("45000.00"),
        instalment: Text("850.00"),
        instalments: Whole(60),
        balloon: Text("5000.00"),
        timing: Text("in_arrears"),
        start_date: Text("2026-07-15"),
    },
};
pub(crate) static PPSR_TIMING: Worksheet = Worksheet {
    kind: "ppsr_timing",
    // The year of the registration, possession or attachment, or
    // agreement: the fees are unchanged since 1 August 2018 and the law
    // read is in force from 14 October 2024 (PPSA), and the Corporations
    // Act's ss 9 and 588FL to 588FN read the same from 1 July 2025 with no
    // enacted amendment; critical times are taken within the same years.
    periods: Fixed(YEARS_2025_TO_2027),
    review: (
        "2026-11-20",
        "Personal Property Securities Act 2009 ss 10 ('business day'), 62, 153 and 294, compilation 22 (14 October 2024); Personal Property Securities Regulations 2010, compilation 6 (1 July 2022), which prescribe no day for the s 10 definition; Personal Property Securities (Fees) Determination 2018 ss 2, 4, 5 and 6, as made (from 1 August 2018); Corporations Act 2001 ss 9 ('business day'), 588FL and 588FM, compilation 149 (19 September 2026), the same text in compilation 142 (1 July 2025) and unamended by the Acts listed for its versions from 1 December 2026 to 1 July 2027 (Nos. 61, 35, 38 and 57 of 2026 and 72 of 2025); the Registrar's 'Fees for using the PPSR' page",
    ),
    // No Library volume covers the PPSR; the Acts themselves were read.
    evidence: [
        "Personal Property Securities Act 2009, compilation 22; Corporations Act 2001, compilation 149",
        "PPSA ss 10, 62 and 153; Corporations Act ss 9 and 588FL",
        "2026-09-19",
        "2026-11-20",
    ],
    required: &[fields! {
        question: "registration (end time and fee), pmsi (registration deadline for super-priority) or company_grantor (Corporations Act s 588FL time)",
    }],
    optional: &[fields! {
        registration_time: "YYYY-MM-DDTHH:MM, ACT legal time (PPSA s 294): for registration, required, the registration time; for pmsi and company_grantor, optional, a registration time to test",
        collateral: "registration only and required: consumer or commercial (PPSA s 153 item 4(a))",
        serial_numbered: "boolean, registration only and required: true when the collateral is described by serial number",
        end_date: "YYYY-MM-DD, registration only: the requested end date (the registration ends at the end of that day); absent for no stated end time",
        inventory: "boolean, pmsi only and required: true when the collateral is inventory (PPSA s 10)",
        goods: "boolean, pmsi only and required: true when the collateral is goods",
        trigger_time: "YYYY-MM-DDTHH:MM, pmsi only and required: for goods, when the grantor, or another person at its request, obtained possession; otherwise when the interest attached (PPSA s 62(2)(b) and (3)(b))",
        excluded_days: "list of YYYY-MM-DD, pmsi on collateral that is not inventory, and then required: every day from the trigger to the deadline that is a public holiday for the whole of any State, the ACT or the NT, or a day the Registrar refused access to or suspended the register (PPSA s 10 'business day' (b) and (d)); weekends and the days between Christmas Day and New Year's Day are excluded without listing",
        pmsi_stated: "boolean, pmsi with registration_time and then required: true when the registration states that the interest is a purchase money security interest (PPSA s 153 item 7)",
        agreement_in_force_time: "YYYY-MM-DDTHH:MM, company_grantor only and required: when the security agreement came into force (Corporations Act s 588FL(2)(b)(ii))",
        place_holidays: "list of YYYY-MM-DD, company_grantor only and required: every public or bank holiday in the place concerned within the count (Corporations Act s 9 'business day')",
        foreign_law_agreement: "boolean, company_grantor only and required: true when the agreement came into force under the law of a foreign jurisdiction (s 588FL(2)(b)(iii)), which is refused",
        critical_time: "YYYY-MM-DDTHH:MM, company_grantor only: the critical time (s 588FL(7)), from 1 July 2025 to 30 June 2027",
        court_ordered_time: "YYYY-MM-DDTHH:MM, company_grantor with critical_time only: a later time the Court ordered (ss 588FL(2)(b)(iv) and 588FM)",
    }],
    // Constructed: consumer goods described by serial number, registered
    // on 2 March 2026 with no end date asked for.
    examples: fields! {
        question: Text("registration"),
        registration_time: Text("2026-03-02T10:30"),
        collateral: Text("consumer"),
        serial_numbered: Flag(true),
    },
};
pub(crate) static FIRST_HOME_OWNER_GRANT: Worksheet = Worksheet {
    kind: "first_home_owner_grant",
    // Contracts from 1 July 2025 to 30 June 2027, the last commencement
    // date SRO Tasmania publishes an amount for.
    periods: Fixed(YEARS_2025_TO_2027),
    review: (
        "2026-12-23",
        "The First Home Owner Grant Acts of New South Wales (current from 10 July 2026), Victoria (version 053), Queensland (22 October 2026), Western Australia (22 October 2026), South Australia (4.12.2025), Tasmania (14 October 2026), the Northern Territory (1 July 2026) and the ACT (republication 37); Revenue NSW, SRO Victoria, QRO, DTF WA, RevenueSA, SRO Tasmania, NT Government and ACT Revenue Office pages; the site's grant page and its 26 cases (checked 23 November 2026)",
    ),
    evidence: [
        "Not a Library document: each First Home Owner Grant Act and revenue office page",
        "RevenueSA's $10,000 example; the site page's 26 cases",
        "2026-10-22",
        "2026-11-23",
    ],
    required: &[fields! {
        jurisdiction: "nsw, vic, qld, wa, sa, tas, act or nt",
        contract_date: "date, YYYY-MM-DD, within year: the date the contract to buy or build was made (the commencement date)",
        home: "bought (a new home, including off the plan), built (under a comprehensive home building contract, including a house and land package) or established",
        total_value: "AUD, whole dollars from 1 to 1,000,000,000, the value tested against the cap, alone unless cap_value is given or, in vic, contract_price. For a home bought, the price, which is also the consideration that limits the grant. For a home built, the land and the building contract with its variations; there the consideration is the building contract alone (Qld schedule, WA s 14AB, s 13 in NSW, Vic, SA, Tas, ACT and NT), which contract_price gives or building_contract states is at least the grant, so the land never limits the grant",
        facts: "object of booleans, each your statement, not tested: person (every applicant is a person aged 18 or over), citizen (an applicant is an Australian citizen or permanent resident), first_home (no applicant or spouse is excluded by the prior grant and ownership rules) and residence (the residence requirement will be met), all 4 required; building_contract (a home built: the contract price without the land is at least the grant); nt_no_replacement (nt: the contract replaces none signed before 1 October 2024); tas_conditions (tas: the completion and replacement conditions of s 18L or 18M)",
    }],
    optional: &[fields! {
        north_of_26th: "boolean, for wa only, and then required: the home is north of the 26th parallel of South latitude (all of Perth is south of it)",
        cap_value: "AUD, whole dollars from 1 to 1,000,000,000, for nsw, qld and wa only, at least contract_price: the value the Act tests against the cap where it differs from total_value. For a home bought, the unencumbered value of the home and land at the contract date (NSW s 13B(1)(a), Qld s 5(7), WA s 14AC), tested with the price: the greater of the 2 is tested. For a home built, the consideration for the building contract plus the land's unencumbered value (NSW s 13B(1)(b) and (2) and Qld s 5(8): at the contract date; WA s 14AC), tested in nsw and wa with total_value, the greater of the 2, and in qld in place of it. It never changes the consideration that limits the grant; without it total_value is tested, and a grant has a warning",
        contract_price: "AUD, whole dollars from 1 to 1,000,000,000, for a home built only, at most total_value: the total consideration payable for the building work under the comprehensive home building contract (in nt, the amount of it actually paid, s 18(1)(a)), the consideration that limits the grant (NSW s 18(4) and s 13(7)(b), Qld s 20(1) and schedule 'consideration' (b), Vic s 18(1A) and s 13(7)(b), WA s 19(2CA) and s 14AB(b), SA, Tas and NT s 18(1) with s 13(7)(b) or (8)(b)): below the amount, the grant is the contract price; in vic it is also the value tested against the $750,000 cap (s 13(1A)). It replaces building_contract, which must not be stated with a price below the grant. An owner builder has no contract price and is outside the command",
    }],
    // The site page's opening example: a new home bought in New South
    // Wales at the $600,000 cap.
    examples: fields! {
        year: Text("2026-27"),
        jurisdiction: Text("nsw"),
        contract_date: Text("2026-08-01"),
        home: Text("bought"),
        total_value: Text("600000"),
        facts: Json(r#"{"person": true, "citizen": true, "first_home": true, "residence": true}"#),
    },
};
pub(crate) static HELP_TO_BUY: Worksheet = Worksheet {
    kind: "help_to_buy",
    // Help to Buy: the Program Directions from 14 June 2025 and the
    // 2026-27 thresholds.
    periods: Fixed(YEARS_2025_TO_2027),
    review: (
        "2026-12-23",
        "Help to Buy Act 2024 compilation 1 (21 February 2025), s 24; Help to Buy Program Directions 2025 (F2025L00682) as made, in force from 14 June 2025 with no compilation or amending instrument on the register, ss 7 to 9, 16, 17, 19 to 21, 25, 34, 36, 37 and 43; Housing Australia's 'Help to Buy income and threshold updates 2026-27' page; firsthomebuyers.gov.au for the day applications opened",
    ),
    evidence: NO_EVIDENCE,
    required: &[fields! {
        area: "nsw_capital_regional, nsw_other, vic_capital_regional, vic_other, qld_capital_regional, qld_other, wa_capital, wa_other, sa_capital, sa_other, tas_capital, tas_other, act, nt, jervis_bay_norfolk or christmas_cocos: the Program Directions s 7 area the property is in, which you establish (a capital city is the Greater Capital City Statistical Area; the regional centres are the SA4 areas s 7(2) lists)",
        property: "new or existing: a new home or an existing dwelling (s 16(1))",
        purchase_price: "AUD, whole dollars from 1 to 1,000,000,000: the purchase price, for a home built the land price plus the construction contract price (s 5)",
        agreed_percentage: "percentage above 0 and at most 100, at most 2 decimal places: the percentage of the purchase price Housing Australia agreed to contribute (s 16(3))",
        deposit: "AUD, whole dollars from 0: the applicants' deposit",
        lender_valuation: "AUD, whole dollars from 1: the participating lender's valuation of the property for settlement (ss 16(2) and 25(3))",
        applicants: "single, single_parent or joint (s 19)",
        taxable_income: "AUD, whole dollars from 0: taxable income on the most recent notice of assessment, the 2 applicants' combined for joint (s 19)",
        application_date: "date, YYYY-MM-DD, within year, from 2025-12-05, when applications opened: the day of application, whose financial year sets the threshold",
        facts: "object of booleans, each your statement, not tested: citizen, financial_capacity, principal_residence, no_other_assistance, no_property_interest, costs_covered, sole_owners and participating_jurisdiction (ss 17 and 20; Act s 10), every one required true",
    }],
    optional: &[],
    // Fabricated: a single applicant buying an existing home in Melbourne.
    examples: fields! {
        year: Text("2026-27"),
        area: Text("vic_capital_regional"),
        property: Text("existing"),
        purchase_price: Text("700000"),
        agreed_percentage: Text("30"),
        deposit: Text("14000"),
        lender_valuation: Text("700000"),
        applicants: Text("single"),
        taxable_income: Text("95000"),
        application_date: Text("2026-08-03"),
        facts: Json(r#"{"citizen": true, "financial_capacity": true, "principal_residence": true, "no_other_assistance": true, "no_property_interest": true, "costs_covered": true, "sole_owners": true, "participating_jurisdiction": true}"#),
    },
};
pub(crate) static HELP_TO_BUY_REVIEW: Worksheet = Worksheet {
    kind: "help_to_buy_review",
    periods: Fixed(YEARS_2025_TO_2027),
    review: (
        "2026-12-23",
        "Help to Buy Act 2024 compilation 1 (21 February 2025), s 24; Help to Buy Program Directions 2025 (F2025L00682) as made, in force from 14 June 2025 with no compilation or amending instrument on the register, ss 7 to 9, 16, 17, 19 to 21, 25, 34, 36, 37 and 43; Housing Australia's 'Help to Buy income and threshold updates 2026-27' page; firsthomebuyers.gov.au for the day applications opened",
    ),
    evidence: NO_EVIDENCE,
    required: &[fields! {
        applicants: "single, single_parent or joint (s 34)",
        taxable_income: "AUD, whole dollars: taxable income for the most recent income year with a notice of assessment, combined for joint participants (s 34)",
        previous_taxable_income: "AUD, whole dollars: taxable income for the income year before it (s 34)",
        share_percentage: "percentage above 0 and at most 100, at most 2 decimal places: the Commonwealth share percentage now (s 25)",
        property_value: "AUD above 0: the property's value Housing Australia accepts now (s 58)",
        capacity_to_repay: "boolean: the participating lender assessed the participant able to repay 5% of the value, or the whole share where it is 5% or less (s 37(2))",
        repayment_triggers_lmi: "boolean: repaying the required amount would make the participant bear the cost of lenders' mortgage insurance (s 37(7) and (10))",
    }],
    optional: &[],
    // Fabricated: a single participant over the threshold in both years.
    examples: fields! {
        year: Text("2026-27"),
        applicants: Text("single"),
        taxable_income: Text("110000"),
        previous_taxable_income: Text("104000"),
        share_percentage: Text("30"),
        property_value: Text("800000.00"),
        capacity_to_repay: Flag(true),
        repayment_triggers_lmi: Flag(false),
    },
};
pub(crate) static HOME_GUARANTEE: Worksheet = Worksheet {
    kind: "home_guarantee",
    // Guarantees issued from 1 October 2025.
    periods: Fixed(YEARS_2025_TO_2027),
    review: (
        "2026-12-23",
        "Housing Australia Investment Mandate Direction 2018, compilations 20 (from 7 February 2026, the text in force from 1 October 2025 to 30 June 2026) and 24 (28 November 2026, the same in these sections as compilation 22 of 18 July 2026), ss 4A, 28ZF, 29C, 29D, 29F, 44 and 46; the Investment Mandate Amendment (2026 Measures No. 2) Direction 2026 (F2026L00542) as made",
    ),
    evidence: NO_EVIDENCE,
    required: &[fields! {
        stream: "first_home or family_home: the First Home Guarantee (s 29I) or the Family Home Guarantee (s 29IB)",
        area: "nsw_capital_regional, nsw_other, vic_capital_regional, vic_other, qld_capital_regional, qld_other, wa_capital, wa_other, sa_capital, sa_other, tas_capital, tas_other, act, nt (before 1 July 2026), nt_capital or nt_other (from 1 July 2026), jervis_bay_norfolk or christmas_cocos: the s 29F(1) area the property is in, which you establish (s 4A)",
        issue_date: "date, YYYY-MM-DD, within year, from 2025-10-01: the day Housing Australia approved the guarantee's issue (s 44(2)(a))",
        property_value: "AUD above 0: the value of the residential property (s 29C(2)(g))",
        loan_amount: "AUD: the loan amount, giving the loan-to-value ratio (s 29C(2)(i))",
        borrowers: "integer from 1: the borrowers under the loan agreement",
        facts: "object of booleans, each your statement, not tested: for first_home no_property_10_years and adult_citizen_or_resident; for family_home single_with_dependant (which includes that the borrower will be the only registered owner), property_interest_allowed, no_relevant_interest and adult_citizen_or_resident; for both eligible_lender, owner_occupied, principal_and_interest and term_30_years; every one required true",
    }],
    optional: &[],
    // Fabricated: a first home buyer in Brisbane with a 5% deposit.
    examples: fields! {
        year: Text("2026-27"),
        stream: Text("first_home"),
        area: Text("qld_capital_regional"),
        issue_date: Text("2026-08-03"),
        property_value: Text("800000.00"),
        loan_amount: Text("760000.00"),
        borrowers: Whole(2),
        facts: Json(r#"{"no_property_10_years": true, "adult_citizen_or_resident": true, "eligible_lender": true, "owner_occupied": true, "principal_and_interest": true, "term_30_years": true}"#),
    },
};
