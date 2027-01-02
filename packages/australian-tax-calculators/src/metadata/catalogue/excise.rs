// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use super::super::Example::{Flag, Json, Text};
use super::Periods::Fixed;
use super::{NO_EVIDENCE, Worksheet, YEARS_2022_TO_2027, YEARS_2025_TO_2027, evidence};

pub(crate) static ALCOHOL_EXCISE: Worksheet = Worksheet {
    kind: "alcohol_excise",
    // The financial years holding the substituted rates bundled in
    // data/alcohol-excise-rates.json, 1 July 2022 to 31 January 2027, and
    // draught beer's to the end of 2026-27.
    periods: Fixed(YEARS_2022_TO_2027),
    review: (
        "2026-11-22",
        "Excise Tariff Act 1921 ss 6A and 6L and the Schedule (definitions, the note on non-commercial liquor, items 1 to 3), compilation 58 (1 July 2026), the Schedule's items 1 to 3 compared with compilations 54, 55 and 56; Excise Act 1901 ss 77FA and 78, compilation 69 (27 August 2026); Excise Regulation 2015 ss 8, 62 and 64 and Sch 1 cl 1(1) item 3 and cl 2(1) item 10, (2) to (4), compilation 6 (29 November 2025), compared with compilations 4 and 5; the Commissioner's Notices of Substituted Rates of Excise Duty No. 1 and 3 of 2022 to 2025 and No. 1 and 3 of 2026; the ATO's Historical Excise Rates workbook (data.gov.au, 1 September 2026); the ATO's Excise duty rates for alcohol (QC63605, 29 July 2026; for draught beer from 1 February 2027, as updated on 8 December 2026 and read on 23 December 2026), Calculating alcohol excise duty (QC63603, 15 May 2023), Remission scheme for alcohol manufacturers (QC65935, 18 November 2026) and Excise guidelines for the alcohol industry chapter 6",
    ),
    evidence: NO_EVIDENCE,
    required: &[fields! {
        lines: "list of 1 to 1,000 objects, each with date (YYYY-MM-DD, the day the goods are entered for home consumption: the day of delivery under a periodic settlement permission, otherwise the day of payment; inside the financial year and from 1 July 2022 to 31 January 2027, or to 30 June 2027 for draught beer, subitems 1.2, 1.6 and 1.11), product (beer, brandy, spirit for spirits not elsewhere included, or other_excisable_beverage, which includes a spirit beverage or RTD; wine, tobacco, fuel, concessional_spirit and non_commercial are refused), volume_litres (decimal string above 0, at most 4 decimal places, the dutiable volume at 20 degrees Celsius) and strength_percent (decimal string above 0 to 100, at most 3 decimal places, the alcoholic strength by volume at 20 degrees Celsius); for beer, container_litres (the individual container) with pressurised_system (boolean, required for a container of 8 to 48 litres: designed to connect to a pressurised gas or pump delivery system) unless brew_on_premises is true (produced for non-commercial purposes using commercial facilities, subitems 1.15 and 1.16); optionally labelled_strength_percent (Excise Act 1901 s 77FA: duty on it where higher; for goods entered unlabelled, the labelled strength of the same kind the manufacturer enters labelled, s 77FA(2)), remission (boolean: the goods meet Excise Regulation 2015 Sch 1 cl 2(1) item 10 (a), (b), (d) and (e)) and imported (boolean; true is refused)",
    }],
    optional: &[fields! {
        remission_used_this_year: "AUD, required with a line marked remission and refused otherwise: the remissions and refunds under Excise Regulation 2015 Sch 1 cl 2(1) item 10 and cl 2(2) already applied for goods entered earlier in the financial year; the cap left is the year's cap less it",
        manufacturer_from: "YYYY-MM-DD date, with a line marked remission: the day the entity first became an alcohol manufacturer (its manufacturer licence's start); after the financial year's start it pro-rates the cap by the eligible days / 365 (cl 2(3)); absent, the entity was an alcohol manufacturer at the start of the year",
        duty_paid: "boolean, with a line marked remission: true when the duty on those goods was paid, so the amount is a refund (Sch 1 cl 1(1) item 3 and cl 2(2), refund code ERRO) counted towards the same cap",
    }],
    // 10 cases of 24 x 375 ml cans and a 50 litre keg of 4.8% beer
    // delivered on 15 September 2026: $208.09 at subitem 1.10 and $78.10
    // at 1.11.
    examples: fields! {
        year: Text("2026-27"),
        lines: Json(r#"[{"date": "2026-09-15", "product": "beer", "volume_litres": "90", "strength_percent": "4.8", "container_litres": "0.375"}, {"date": "2026-09-15", "product": "beer", "volume_litres": "50", "strength_percent": "4.8", "container_litres": "50"}]"#),
    },
};
pub(crate) static ASIC_FEES: Worksheet = Worksheet {
    kind: "asic_fees",
    // The page holds ASIC's amounts indexed from 1 July 2026 only.
    periods: Fixed(&["2026-27"]),
    review: (
        "2026-11-24",
        "ASIC's fee data (fees-data-current.json, YEARFEE 2026), INFO 30 'Fees for commonly lodged documents', 'Fee indexation' and 'Late fees'; Corporations (Fees) Regulations 2001 (Compilation No. 41) Schedule 2 items 1, 8 and 14 and reg 3; Corporations (Review Fees) Regulations 2003 (Compilation No. 11) Schedule 1 Parts 1 and 3 and reg 4; Business Names Registration (Fees) Regulations 2022 s 6; ABS CPI March quarters 2018 to 2026; Acts Interpretation Act 1901 (28 March 2026) ss 2G and 36; Corporations Act 2001 (Compilation 149) s 105",
    ),
    evidence: NO_EVIDENCE,
    required: &[fields! {
        fee: "company_share_capital (I02), company_no_share_capital (I01), name_reservation (R01), review_public (A51), review_proprietary (A52), review_special_public (A53), review_special_proprietary (A58), business_name_1 (BZA or BZC), business_name_3 (BZB or BZD), late_review_payment or late_lodgement (LPF1_ETM or LPF2_ETM)",
    }],
    optional: &[fields! {
        due_date: "YYYY-MM-DD, with late_review_payment or late_lodgement only, and then required: the day the review fee became due and payable or the document's prescribed time ended, from 2026-07-01 to 2027-06-30; ignored with any other fee",
        received_date: "YYYY-MM-DD, with late_review_payment or late_lodgement only, and then required: the day ASIC received the payment or document, from 2026-07-01 to 2027-06-30; ignored with any other fee",
    }],
    // An annual review fee due 15 September 2026 paid on 15 October:
    // the last day of the first month, so $102.
    examples: fields! {
        year: Text("2026-27"),
        fee: Text("late_review_payment"),
        due_date: Text("2026-09-15"),
        received_date: Text("2026-10-15"),
    },
};
pub(crate) static FUEL_TAX_CREDITS: Worksheet = Worksheet {
    kind: "fuel_tax_credits",
    // The income years holding the ATO rate periods bundled in
    // data/fuel-tax-credit-rates.json, 1 July 2022 to 31 January 2027.
    periods: Fixed(YEARS_2022_TO_2027),
    review: (
        "2026-11-19",
        "Fuel Tax Act 2006 ss 41-5, 41-20, 43-5, 43-10, 47-5 and 47-10 at the ATO's legal database; the ATO's 'Rates - business' (QC44494, last updated 29 July 2026) and its pages for 2022-23 to 2026-27 (QC69964 and QC72768, last updated 27 June 2024; QC102637, 29 January 2025; QC105117, 28 April 2026; QC107638, 29 July 2026), their 192 rates equal to data.gov.au's 'Historical FTC rates' (August 2026); 'Working out your fuel tax credits' (QC44511, last updated 6 July 2021, step 3); 'Simplified fuel tax credits' (QC48520, 6 July 2021); 'Basic method for heavy vehicles' (QC64655, 2 June 2021: Table 1 and Jim's example); PCG 2016/2 paras 4 and 9 to 13; PCG 2021/2 paras 4 to 12 and its We Deliver example (paras 19 to 24)",
    ),
    evidence: evidence(
        "tax-examples-gst-and-other-indirect-taxes",
        "12-300",
        "2026-06-30",
        "2026-11-19",
    ),
    required: &[fields! {
        lines: "list of 1 to 1,000 objects, each acquired (YYYY-MM-DD, the day the fuel was acquired, inside the income year and from 1 July 2022 to 31 January 2027) and either a line by use, with fuel (diesel, petrol, b5, b20, e10, e85, lpg, lng_cng or b100), quantity (decimal string at most 4 decimal places: litres, or kilograms for lng_cng) and use (heavy_vehicle_public_road: a vehicle above 4.5 tonnes GVM travelling on a public road, including fuel to power a bus's or coach's passenger air-conditioning, QC107638 note 1; other_business: every other business use, including other auxiliary equipment, off public roads and public road travel incidental to the vehicle's main use; light_vehicle_public_road: 4.5 tonnes GVM or less on a public road, which gets nil), or a line by the basic method for heavy vehicles (PCG 2021/2), with method basic_heavy_vehicle, fuel diesel, litres (the vehicle's eligible diesel), exactly one of public_road_km (actual) and total_km (98.4% taken as on public roads), and exactly one of rigid_truck_gross_weight_tonnes (above 4.5, at most 3 decimal places) and litres_per_km (the engine diagnostic report's driving fuel economy, above 0, at most 6 decimal places), or a line by use whose litres PCG 2016/2 Method 1 works out, with method litres_from_cost, fuel (a liquid fuel: diesel, petrol, b5, b20, e10, e85 or b100), use, cost (AUD, the GST inclusive spend on the fuel) and average_price_cents_per_litre (above 0, at most 4 decimal places: the average GST inclusive retail price of that fuel in the area of operation over the tax period, read from the Australian Institute of Petroleum's weekly pump prices, https://aip.com.au/pricing/pump-prices-retail/, as PCG 2016/2 para 9 says; this command holds no prices)",
    }],
    optional: &[fields! {
        small_claimant: "boolean, required with a basic_heavy_vehicle or litres_from_cost line or rate_at_period_end and refused otherwise: true states that the fuel tax credit entitlement for the previous 12 months was $10,000 or less (for the basic method alone, PCG 2021/2 footnote 3 also accepts no claim in those 12 months) and is reasonably expected to be $10,000 or less for the current 12 months (PCG 2016/2 para 4; PCG 2021/2 para 6); false is refused",
        rate_at_period_end: "object with start and end (YYYY-MM-DD), a tax period inside the income year that holds every line's acquisition: PCG 2016/2 Method 2 takes every line at the rate in force on end if indexation changes an applicable rate (para 11). If the applicable rates stay flat, the worksheet uses actual acquisition dates. Refused across a rate change other than indexation alone, when end is after the last day a rate is held for, and for lpg or lng_cng lines",
        return_date: "YYYY-MM-DD, the day the return taking these credits into account is given, not before any line's acquisition: lines acquired more than 4 years before it are listed in time_limit_lines, with the s 47-5(2) warning",
    }],
    // 10,000 litres of diesel in a heavy vehicle on public roads and
    // 2,000 litres off road, acquired from 3 August 2026: $2,130 + $1,074.
    examples: fields! {
        year: Text("2026-27"),
        lines: Json(r#"[{"fuel": "diesel", "use": "heavy_vehicle_public_road", "acquired": "2026-09-15", "quantity": "10000"}, {"fuel": "diesel", "use": "other_business", "acquired": "2026-09-15", "quantity": "2000"}]"#),
    },
};
pub(crate) static WINE_EQUALISATION_TAX: Worksheet = Worksheet {
    kind: "wine_equalisation_tax",
    // Dealings from 1 July 2023, after the transitional rebate rules for
    // 2017 and earlier vintages ended (WETR 2009/2; the ATO's QC22756
    // and QC22757); the rate and cap are set by the Act, not indexed.
    periods: Fixed(&["2023-24", "2024-25", "2025-26", "2026-27", "2027-28"]),
    review: (
        "2026-11-19",
        "A New Tax System (Wine Equalisation Tax) Act 1999 ss 5-5, 5-50, 7-10, 9-5, 9-25, 9-30, 9-35, 9-40, 9-45, 13-5, 19-5, 19-15, 19-20, 19-25, 31-1 and 33-1 at the ATO's legal database, and compilation 32 (1 April 2026) at the Federal Register of Legislation for ss 19-15 and 19-25; Treasury Laws Amendment (Supporting Choice in Superannuation and Other Measures) Act 2026 (No. 12, 2026) Schedule 6 (the $400,000 cap for assessable dealings from 1 July 2026); WETR 2009/1 paras 143 to 153 and 159; WETR 2009/2 para 67 and note 37; the ATO's 'Wholesale sales' (QC22750) and 'Retail sales and own use' (QC22751), last updated 19 March 2025; 'Producer rebate' (QC22756, 30 June 2026); 'Calculate and claim your rebate' (QC22758, 2 July 2026); 'Reporting and paying WET' (QC22762, 19 March 2025); 'Wine equalisation tax (WET)' (QC33703, 1 May 2025); 'Instructions for completing your BAS' (QC17458, 14 September 2026)",
    ),
    evidence: evidence(
        "gst-wine-equalisation-tax",
        "22-280, 22-290",
        "2024-12-31",
        "2026-11-19",
    ),
    required: &[fields! {
        dealings: "list of 1 to 1,000 objects, the tax period's dealings in wine, each with kind and its inputs: wholesale_sale (a sale to an entity that buys to resell: AD1a, AD1b or AD11b) with price_excluding_wet_and_gst (AUD, net of trade discounts, volume rebates and settlement discounts); retail_sale (a retail sale taxed at the notional wholesale selling price, such as a manufacturer's cellar door or mail order sale) with retail_price_including_wet_and_gst (AUD) and, to choose the average wholesale price method for grape wine, average_wholesale; own_use (an application to own use connected with retail sales: consuming or giving the wine away in connection with retail sales, such as tastings) with either retail_price_including_wet_and_gst (the price for which it would normally be sold by retail) or average_wholesale; quoted_sale (a sale for which the purchaser quoted its ABN, not taxable: s 7-10) with price_excluding_wet_and_gst and purchaser_intention (taxable_dealing where the quote states none of the intentions in s 5-50(1)(b), or manufacture, gst_free_supply or sale_under_quote); or own_use_purchased_under_quote (an application to own use of wine purchased under quote: AD3c(a) or AD13c(a)) with purchase_price_excluding_gst. average_wholesale is an object with grape_wine (true: grape wine, s 31-2), wholesale_share_at_least_10_percent (true: at least 10% by value of the tax period's sales of grape wine of that vintage and grape varieties are wholesale sales, s 9-25(3)), quantity (this dealing's quantity, a decimal string above 0 with at most 4 decimal places, in the wholesale sales' unit) and wholesale_sales (1 to 1,000 objects, the tax period's wholesale sales of that vintage and those grape varieties, exports included, each with quantity and price_excluding_wet_and_gst). Any kind but own_use_purchased_under_quote may add rebate_conditions, an object of the booleans producer (s 19-5(1)(a)), source_product_owned_85_percent (s 19-5(1)(d)) and container_and_trade_mark (s 19-5(1)(e) and (7)), to claim the producer rebate on that dealing",
    }],
    optional: &[fields! {
        rebate_claimed_earlier_in_year: "AUD, required with a dealing's rebate_conditions and refused otherwise: the producer rebates already claimed for earlier tax periods of the financial year, the group's when associated_producer is true; the cap left for this period is the year's cap less it (WET Act s 19-15(2) and (3); WETR 2009/2 para 67)",
        associated_producer: "boolean, required with a dealing's rebate_conditions and refused otherwise: true states that the producer is an associated producer of one or more other producers at any time in the financial year (WET Act s 19-20), so the cap is the group's",
    }],
    // A dozen bottles sold by wholesale for $120 and a dozen at the
    // cellar door for $140: $34.80 + $20.30 of wine tax.
    examples: fields! {
        year: Text("2026-27"),
        dealings: Json(r#"[{"kind": "wholesale_sale", "price_excluding_wet_and_gst": "120.00"}, {"kind": "retail_sale", "retail_price_including_wet_and_gst": "140.00"}]"#),
    },
};
pub(crate) static LUXURY_CAR_TAX: Worksheet = Worksheet {
    kind: "luxury_car_tax",
    // Tax periods from 1 July 2019, when the $10,000 refunds began
    // (Act No. 94 of 2019 Sch 2), to the last year whose thresholds the
    // ATO publishes (QC38161, 1 June 2026).
    periods: Fixed(&[
        "2019-20", "2020-21", "2021-22", "2022-23", "2023-24", "2024-25", "2025-26", "2026-27",
    ]),
    review: (
        "2026-11-19",
        "A New Tax System (Luxury Car Tax) Act 1999 ss 5-15, 5-20, 7-15, 9-5, 9-15, 15-20, 15-25, 15-30, 18-5, 18-10, 25-1 and 27-1 at the ATO's legal database, with their history notes (ss 18-5(3) and 18-10(3) substituted by Act No. 94 of 2019 for cars supplied or imported from 1 July 2019), and compilation 27 (1 April 2025) at the Federal Register of Legislation; Treasury Laws Amendment (Tax Incentives and Integrity) Act 2025 (No. 29, 2025) Schedule 1 (the 3.5 litre fuel-efficient rating from 1 July 2025 and item 4's continued 7 litre rating); Luxury Car Tax Imposition (General) Act 1999 and (Customs) Act 1999 s 4 (33%); the ATO's 'Luxury car tax rate and thresholds' (QC38161, 1 June 2026), 'Working out the LCT on a sale' (QC22107, 1 June 2026), 'Working out the LCT on an import' (QC22108, 1 June 2026), 'Luxury car tax credits and refunds' (QC39467, 16 July 2025) and the BAS page 'Luxury car tax (LCT)' (QC33694, 1 May 2025); 'Instructions for completing your BAS' (QC17458, 14 September 2026)",
    ),
    evidence: evidence(
        "tax-examples-gst-and-other-indirect-taxes",
        "12-340",
        "2026-06-30",
        "2026-11-19",
    ),
    required: &[fields! {
        lines: "list of 1 to 1,000 objects, the tax period's luxury car tax lines, each with kind and its inputs: sale (a taxable supply of a luxury car, s 5-10) or importation (a taxable importation, s 7-5) with luxury_car_tax_value (AUD, the value including GST and customs duty but not luxury car tax: s 5-20 for a sale, s 7-15(2) for an importation), fuel_consumption_litres_per_100km (the combined rating under the national road vehicle standards, a decimal string from 0 to 100 with at most 2 decimal places, or null for none), used_before_1_july_2025 (boolean, required only for a car rated above 3.5 and at most 7 litres supplied or imported from 1 July 2025: true where, before that day, an entity supplied or imported the car and it was used in Australia other than for a quotable purpose) and, for a sale, lct_previously_payable (AUD, optional: luxury car tax payable on an earlier supply or importation of the car, s 5-15(2)); price_adjustment (an adjustment event on an earlier sale, ss 15-20 and 15-25) with supplied_in (the financial year of the sale, 2012-13 to the tax period's), corrected_luxury_car_tax_value, the car's rating facts, lct_previously_payable (optional) and previously_attributed_lct (AUD, the luxury car tax previously attributed to the supply); change_of_use_increasing (a car supplied under quote, or one on whose supply a s 15-30(1) decreasing adjustment arose, then used other than for a quotable purpose, s 15-30(3) and (4)) with supplied_in, luxury_car_tax_value, the rating facts and lct_previously_payable (optional); change_of_use_decreasing (s 15-30(1)) with lct_payable_on_supply (AUD); and refund (s 18-5 or 18-10) with claimant (primary_producer or tourism_operator), refund_eligible_car (boolean), lct_borne (AUD) and supplied_in (the financial year the car was supplied or imported, 2019-20 to the tax period's)",
    }],
    optional: &[],
    // The ATO's QC22107: a car sold for $88,000 including GST in 2026-27
    // bears $2,157.30 of luxury car tax.
    examples: fields! {
        year: Text("2026-27"),
        lines: Json(r#"[{"kind": "sale", "luxury_car_tax_value": "88000.00", "fuel_consumption_litres_per_100km": "8.5"}]"#),
    },
};
pub(crate) static TRADE_IN: Worksheet = Worksheet {
    kind: "trade_in",
    // The years whose car limit was read on 18 November 2026; 2027-28 is
    // refused as for balancing_adjustment, and its car limit is not yet
    // published.
    periods: Fixed(YEARS_2025_TO_2027),
    review: (
        "2026-11-18",
        "As for balancing_adjustment, with ITAA 1997 ss 27-80, 27-95, 40-180, 40-185, 40-225, 40-230 and 40-365, compilation 268 (1 October 2026); GST Act ss 9-5, 9-70, 9-75, 11-5, 11-25, 11-30, 69-10 and 132-5, compilation 96 (1 January 2026); the ATO's 'Purchasing a motor vehicle' (last updated 3 June 2026: the 2026-27 car limit and Darren's example), 'Disposing of a motor vehicle' (last updated 29 May 2024: trade-ins) and 'GST and the disposal of capital assets' (last updated 24 May 2017: Ian's decreasing adjustment)",
    ),
    evidence: evidence(
        "ATO GST pages: Purchasing a motor vehicle; GST and the disposal of capital assets",
        "Darren's example; Ian's example",
        "2026-06-03",
        "2026-11-18",
    ),
    required: &[fields! {
        cost: "AUD, the traded-in asset's cost, as for balancing_adjustment",
        asset: "the traded-in asset: car (ITAA 1997 s 995-1), motor_cycle_or_similar or other",
        years: "the traded-in asset's years held, as for balancing_adjustment",
        trade_in_allowance: "AUD, including any GST: the amount by which the replacement's price is reduced for the traded-in asset (ITAA 1997 s 40-305(1)(b) item 2)",
        trade_in_taxable: "boolean, true when trading in the asset is a taxable supply (GST Act s 9-5)",
        replacement_price: "AUD, the replacement's price before the trade-in, including GST and any luxury car tax",
        replacement_asset: "passenger_car (a car designed mainly for carrying passengers, to which ITAA 1997 s 40-230 and GST Act s 69-10 apply) or other",
        replacement_creditable_acquisition: "boolean, true when acquiring the replacement is a creditable acquisition (GST Act s 11-5)",
        arms_length: "boolean, true when the parties deal at arm's length; false is refused",
        involuntary_disposal: "boolean, true when the traded-in asset was lost, destroyed or compulsorily acquired (ITAA 1997 s 40-365(2)); true is refused",
    }],
    optional: &[fields! {
        car_limit: "the traded-in asset's, as for balancing_adjustment: for a car only, and then required",
        adjusted_input_tax_credit: "AUD, the traded-in asset's input tax credit as adjusted (GST Act s 132-5(2)); required when trade_in_taxable is true and refused otherwise",
        full_input_tax_credit: "AUD, the input tax credit for the traded-in asset had it been acquired solely for a creditable purpose (GST Act s 132-5(2)); required when trade_in_taxable is true and refused otherwise",
        replacement_luxury_car_tax: "AUD, the luxury car tax included in replacement_price, 0.00 for none; required for a passenger_car and refused otherwise",
        creditable_purpose: "decimal fraction above 0 and at most 1, the extent of creditable purpose of the replacement's acquisition (GST Act s 11-30); required when replacement_creditable_acquisition is true and refused otherwise",
    }],
    examples: fields! {
        year: Text("2026-27"),
        cost: Text("40800.00"),
        asset: Text("car"),
        car_limit: Json("null"),
        years: Json(r#"[{"income_year": "2025-26", "decline_in_value": "10200.00", "method": "log_book", "deduction": "8160.00", "days_held": 365}, {"income_year": "2026-27", "decline_in_value": "0.00", "method": "log_book", "deduction": "0.00", "days_held": 1}]"#),
        trade_in_allowance: Text("22000.00"),
        trade_in_taxable: Flag(true),
        adjusted_input_tax_credit: Text("3200.00"),
        full_input_tax_credit: Text("4000.00"),
        replacement_price: Text("91242.80"),
        replacement_asset: Text("passenger_car"),
        replacement_luxury_car_tax: Text("2407.80"),
        replacement_creditable_acquisition: Flag(true),
        creditable_purpose: Text("0.8"),
        arms_length: Flag(true),
        involuntary_disposal: Flag(false),
    },
};
