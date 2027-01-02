// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use super::super::Example::{Flag, Json, Text};
use super::Periods::Fixed;
use super::{Worksheet, evidence};

pub(crate) static FOREIGN_PURCHASER_SURCHARGE: Worksheet = Worksheet {
    kind: "foreign_purchaser_surcharge",
    // s 5 sets fixed rates; the temporary budget repair levy of s 6 ended
    // with 2016-17. The years are the other superannuation worksheets'.
    // Duty surcharges on transactions in 2026-27 and land tax surcharges
    // for the 2026 and 2027 (nsw, vic) or 2026-27 land tax year, read on
    // 24 November and 23 December 2026.
    periods: Fixed(&["2026-27"]),
    review: (
        "2026-11-24",
        "Duties Act 1997 (NSW) s 104U (AustLII, as at 29 June 2026); Duties Act 2000 (Vic) s 28A (authorised version 141); Duties Act 2001 (Qld) s 244 (current as at 22 October 2026); Duties Act 2008 (WA) s 205O (AustLII); Stamp Duties Act 1923 (SA) s 72 (version 15.9.2026); Duties Act 2001 (Tas) ss 30C and 30E; DI2026-155 (ACT); Land Tax Act 2005 (Vic) Sch 1 Tables 1.6 and 4.5 (version 086); Land Tax Act 2010 (Qld) Schs 2 and 3; Land Tax Rating Act 2000 (Tas) ss 6A and 7; Land Tax Act 2004 (ACT) s 17E with DI2026-152; and each revenue office's surcharge pages, with Revenue NSW's surcharge land tax page for the 5% rate (the Land Tax Act 1956 (NSW) could not be read); for the 2027 land tax year, that page and SRO Victoria's land tax current rates, read on 23 December 2026",
    ),
    evidence: evidence(
        "Revenue office foreign purchaser pages: Revenue NSW 'What is surcharge purchaser duty' and 'What is surcharge land tax'; SRO Victoria 'Calculating foreign purchaser additional duty' and its absentee owner surcharge pages; the DTF foreign transfer duty fact sheet; RevenueSA's foreign ownership surcharge page; the ACT Revenue Office's foreign ownership surcharge page",
        "SRO Victoria's Emily ($16,000) and absentee corporation ($40,000); the DTF's Simon ($14,000); RevenueSA's $7,000 on a $100,000 interest; the ACT's 0.75% of the AUV",
        "2026-10-22",
        "2026-11-24",
    ),
    required: &[fields! {
        jurisdiction: "nsw, vic, qld, wa, sa, tas, act or nt",
        property_use: "residential (residential property as the jurisdiction's surcharge defines it), primary_production (Tasmania's primary production property) or other",
        dutiable_value: "AUD, whole dollars, more than nil: the dutiable value of the foreign buyer's share or interest in the property",
        foreign_purchaser: "boolean: the buyer is a foreign person, foreign corporation or foreign trust under the jurisdiction's duty surcharge test, as established, not merely a non-resident or non-citizen",
        land_value: "AUD, whole dollars, nil or more: in nsw the foreign owner's share of the residential land's taxable value; in vic and qld the owner's total taxable value; in tas the foreign-owned residential land's assessed value; in act the parcel's AUV",
        foreign_owner: "boolean: the owner is a foreign person (nsw, tas, act) or an absentee or foreign company or trust (vic, qld) under the land tax surcharge test, as established; in tas, also that the land is subject to the surcharge (acquired by a foreign person, or held by a company or trust that became foreign, on or after 1 July 2022)",
        owner: "individual, company or trust (the trustee of any trust); a trust that is a foreign owner in vic is refused",
    }],
    optional: &[],
    // Revenue NSW's example: 9% of $1,000,000 and 5% of $1,200,000.
    examples: fields! {
        year: Text("2026-27"),
        jurisdiction: Text("nsw"),
        property_use: Text("residential"),
        dutiable_value: Text("1000000"),
        foreign_purchaser: Flag(true),
        land_value: Text("1200000"),
        foreign_owner: Flag(true),
        owner: Text("individual"),
    },
};
pub(crate) static LAND_TAX: Worksheet = Worksheet {
    kind: "land_tax",
    // Each jurisdiction's land tax year current on 23 November 2026: the
    // 2026 calendar year in nsw and vic, 2026-27 elsewhere; and 2027 in
    // nsw and vic, read on 23 December 2026.
    periods: Fixed(&["2026", "2027", "2026-27"]),
    review: (
        "2026-11-23",
        "Land Tax Act 2005 (Vic) Sch 1 Tables 1.6, 3.6, 4.5 and 5.5 (authorised version 086, 1 May 2026); Land Tax Act 2010 (Qld) s 32 and Schs 1 to 3 (current reprint); Land Tax Act 2002 (WA) s 5 Table 11 (02-d0-04) and Metropolitan Region Improvement Tax Act 1959 (WA) s 3 Table 3 (04-a0-08); Land Tax Act 1936 (SA) ss 6 and 8A and Sch 1 (version 4.12.2025); Land Tax Rating Act 2000 (Tas) ss 6, 6A and 7 and Sch 1; Land Tax Act 2004 (ACT) ss 9 and 17E (republication 34) with DI2026-152 ss 6 and 7; Revenue NSW's thresholds and rates, trusts and surcharge land tax pages (the NSW Acts were not readable; read again, with 'Preparing for land tax in 2027' and SRO Victoria's current rates, for the 2027 land tax year on 23 December 2026); and each revenue office's rates page",
    ),
    evidence: evidence(
        "Revenue office land tax pages: Revenue NSW thresholds and rates, trusts and surcharge land tax; SRO Victoria current rates; QRO rates for individuals, companies and trusts, absentees and foreign companies; RevenueSA rates and thresholds; SRO Tasmania foreign investor land tax surcharge guideline",
        "Revenue NSW's 3-year average, special trust and surcharge examples 1 to 3; SRO Victoria's $5,550 and $44,650; QRO's 6 examples; RevenueSA's $2,670 and $3,550; SRO Tasmania FILTS example 1",
        "2026-09-29",
        "2026-11-23",
    ),
    required: &[fields! {
        jurisdiction: "nsw, vic, qld, wa, sa, tas or act",
        taxable_value: "AUD, whole dollars: the total taxable value of the owner's land in the jurisdiction after exemptions (nsw the 3-year average land value, vic and sa the site value, act one parcel's average unimproved value, elsewhere the land value)",
        trust_rates: "boolean: true for nsw special trust rates, vic trust surcharge rates, qld company and trustee rates (not for the trustees s 33 taxes at Sch 1) or sa trust rates (s 8A(1a), after the exceptions in s 8A(1b) and (1c)); true is refused in wa, tas and act, whose trustees pay the general rates",
        foreign_owner: "boolean: true when the owner pays the jurisdiction's foreign or absentee owner surcharge on all of the land (in qld an absentee individual, or with trust_rates a foreign company or trustee; in act a parcel wholly foreign-owned); true is refused in wa and sa, which have none, and for a vic trust (s 46IA)",
    }],
    optional: &[fields! {
        surcharge_value: "AUD, whole dollars, for a foreign owner in nsw or tas only and then required: in nsw the land value of the residential land the foreign person owns, their share only (surcharge land tax, 5%); in tas the assessed land value of the foreign-owned part of one folio of residential general land that foreign investor land tax applies to (Land Tax Rating Act 2000 (Tas) s 6A, Land Tax Act 2000 (Tas) Pt 3 Div 1A: land a foreign person acquires on or after 1 July 2022, including through a company or trust that becomes foreign; 2%), no more than taxable_value",
        metropolitan_region: "all, none or part, in wa only and then required: whether the land is in the Perth metropolitan region, for the metropolitan region improvement tax; part is refused",
    }],
    examples: fields! {
        year: Text("2026-27"),
        jurisdiction: Text("qld"),
        taxable_value: Text("680000"),
        trust_rates: Flag(false),
        foreign_owner: Flag(false),
    },
};
pub(crate) static MOTOR_VEHICLE_DUTY: Worksheet = Worksheet {
    kind: "motor_vehicle_duty",
    // The 2026-27 rates and thresholds each revenue office published, read
    // on 19 November 2026.
    // Duty dates in 2026-27, under the scales in force or made on 24
    // November 2026 (the ACT's changing on 1 February 2027).
    periods: Fixed(&["2026-27"]),
    review: (
        "2026-11-24",
        "Duties Act 2000 (Vic) ss 3(1), 218 and 219 (authorised version 141, 24 June 2026); Duties Act 2001 (Qld) ss 377 to 383 and Sch 4C (current as at 22 October 2026); Duties Act 2008 (WA) ss 228 to 236 (03-z0-00); Stamp Duties Act 1923 (SA) ss 42A and 42B and Sch 2 cl 2(1) (version 15.9.2026); Duties Act 2001 (Tas) s 197 (in force 24 November 2026); Duties Act 1999 (ACT) ss 203 to 208 (republication 79) with DI2025-152 and DI2026-154; Stamp Duty Act 1978 (NT) ss 57, 59 and 92A and Sch 1 (as in force at 1 July 2025); Revenue NSW's and Service NSW's motor vehicle duty pages (the NSW Act was not readable); and each revenue office's rates page",
    ),
    evidence: evidence(
        "Revenue office motor vehicle duty pages: Revenue NSW and Service NSW; SRO Victoria current rates and drive-away deals 2026-27; TMR vehicle registration duty rates and help; RevenueWA vehicle licence duty; RevenueSA stamp duty on vehicles; SRO Tasmania rates of duty; ACT Revenue Office motor vehicle duty and circular DAA005.9; TRO stamp duty",
        "TMR's 8 light vehicle examples ($35,600 and $135,600 for each engine row)",
        "2026-11-13",
        "2026-11-24",
    ),
    required: &[fields! {
        jurisdiction: "nsw, vic, qld, wa, sa, tas, act or nt",
        vehicle_class: "passenger: the jurisdiction's passenger vehicle (in sa one that is not a commercial motor vehicle or trailer; in qld and wa one of 4.5t GVM or less); any other class is refused",
        dutiable_value: "AUD, whole dollars: the dutiable value the jurisdiction's Act sets, as established (generally the greater of the price and the market value, including GST and any luxury car tax)",
        duty_date: "YYYY-MM-DD in the year: the date the duty arises, the application to register or transfer or, in the ACT, the registration",
    }],
    optional: &[fields! {
        engine: "in qld only and then required: hybrid_or_electric, up_to_4_cylinders (also 2 rotors or steam), 5_or_6_cylinders (also 3 rotors) or 7_or_more_cylinders (Duties Act 2001 (Qld) Sch 4C)",
        green_car: "boolean, in vic only and then required: true for a green car, a passenger car of a model with combined tailpipe CO2 emissions of 120 g/km or less (Duties Act 2000 (Vic) s 3(1))",
        primary_producer: "boolean, in vic only and then required: true for a primary producer passenger car, registered in a primary producer's name and used primarily in that business (s 3(1))",
        emissions_category: "in act only and then required: aaa (zero combined CO2 emissions, a battery electric or hydrogen fuel cell vehicle), aa (1 to 65 g/km), a (66 to 130), b (131 to 175), c (176 to 220), d (221 or more) or non_rated (no combined CO2 emissions under the determination's s 4)",
        new_vehicle: "boolean, in act only and then required: true for a new motor vehicle as the determination defines it (not registered before, or a demonstrator within a year of its first ACT registration); a used vehicle other than Category AAA pays the non-rated rates (to 31 January 2027 DI2025-152 classes used eligible hybrids and plug-in hybrids separately, at the same rates)",
        fleet_discount: "boolean, in tas only and then required: true for a new motor vehicle bought with a manufacturer's fleet discount (Duties Act 2001 (Tas) s 197(3A) and (6)); a vehicle of $600 or less pays s 197(3)'s $20 either way",
        electric: "boolean, in nt only and then required: true for an electric motor vehicle under Stamp Duty Act 1978 (NT) s 92A(5) (an electric motor, charged from an external source, no hydrogen fuel cell; plug-in hybrids included)",
    }],
    examples: fields! {
        year: Text("2026-27"),
        jurisdiction: Text("nsw"),
        vehicle_class: Text("passenger"),
        dutiable_value: Text("52000"),
        duty_date: Text("2026-09-15"),
    },
};
pub(crate) static INSURANCE_DUTY: Worksheet = Worksheet {
    kind: "insurance_duty",
    // Contracts effected or renewed in 2026-27, at the rates in force on
    // 24 November 2026.
    periods: Fixed(&["2026-27"]),
    review: (
        "2026-11-24",
        "Duties Act 2000 (Vic) ss 3(1) and 179 (authorised version 141); Duties Act 2001 (Qld) s 362 (current as at 22 October 2026); Duties Act 2008 (WA) s 215 (03-z0-00); Stamp Duties Act 1923 (SA) s 34 (version 15.9.2026); Duties Act 2001 (Tas) s 166 (in force 24 November 2026); Duties Act 1999 (ACT) republication 79 endnotes (ch 8 omitted by A2017-11 from 1 July 2017); Stamp Duty Act 1978 (NT) Sch 1 cl 6(3) (as in force at 1 July 2025); Revenue NSW's 'Types of insurance' (the NSW Act was not readable); and each revenue office's insurance duty page",
    ),
    evidence: evidence(
        "Revenue office insurance duty pages: Revenue NSW types of insurance; SRO Victoria insurance policies current rates; QRO insurance duty rates; RevenueWA self-assess and pay insurance duty; RevenueSA stamp duty on insurance; SRO Tasmania rates of duty; TRO stamp duty",
        "No revenue office publishes a worked general insurance example with figures; each rate is applied to hand-worked premiums",
        "2026-11-24",
        "2026-11-24",
    ),
    required: &[fields! {
        jurisdiction: "nsw, vic, qld, wa, sa, tas, act or nt",
        class: "nsw type_a, type_b or type_c; vic general or business (s 3(1) 'business insurance'); qld class_1, class_2 (including a life insurance rider) or ctp; general elsewhere (in sa any insurance other than life insurance, personal accident included; in the act, nil since chapter 8's repeal on 1 July 2017)",
        premium: "AUD, cents allowed: the premium the jurisdiction's Act charges, already apportioned to the jurisdiction and the class (generally including GST and any fire or emergency services levy, excluding the duty)",
        effected_date: "YYYY-MM-DD in the year: the day the contract of insurance was effected or renewed",
    }],
    optional: &[fields! {
        term_over_one_year: "boolean, in nt only and then required: true for a policy issued or renewed for more than one year, which is refused (Stamp Duty Act 1978 (NT) Sch 1 cl 6(3)(b)(ii))",
        policy_taken_out: "YYYY-MM-DD, for nsw type_c only and then required: the day the policy was taken out, as Revenue NSW uses the term (2.5% on or before 31 December 2017, exempt from 1 January 2018); whether a renewal took out a new policy is for the operator to establish",
    }],
    examples: fields! {
        year: Text("2026-27"),
        jurisdiction: Text("vic"),
        class: Text("business"),
        premium: Text("1234.56"),
        effected_date: Text("2026-09-15"),
    },
};
pub(crate) static TRANSFER_DUTY: Worksheet = Worksheet {
    kind: "transfer_duty",
    // Each Act, determination and revenue office's rates for transactions
    // in 2026-27, read on 24 November 2026.
    periods: Fixed(&["2026-27"]),
    review: (
        "2026-11-24",
        "Duties Act 1997 (NSW) ss 32, 32A, 33AC to 33AF, 74, 78A and 273 (AustLII, as at 29 June 2026; legislation.nsw.gov.au served a challenge) with Revenue NSW's 2026-27 rates and First Home Buyers Assistance Scheme pages; Duties Act 2000 (Vic) ss 28 and 57JA (authorised version 141, 24 June 2026); Duties Act 2001 (Qld) ss 24, 91, 92 and 92A and Schs 3 and 4A (current as at 22 October 2026); Duties Act 2008 (WA) s 143 and Sch 2 (AustLII, with No. 18 of 2026); Stamp Duties Act 1923 (SA) s 71DD and Sch 2 (version 15.9.2026); Duties Act 2001 (Tas) ss 29, 57C and 57G; DI2026-155 and DI2026-157 (ACT, from 1 July 2026); Stamp Duty Act 1978 (NT) s 88A and Sch 1 cl 1(2) (reprint REPS013, as in force at 1 July 2025); and each revenue office's rates and first home pages",
    ),
    evidence: evidence(
        "Revenue office transfer duty pages: Revenue NSW 'How to calculate transfer duty' and the NSW Government's First Home Buyers Assistance Scheme table; SRO Victoria non-principal place of residence rates; QRO transfer duty and home concession rates; RevenueSA rate of stamp duty",
        "Revenue NSW's $55,537, $203,237 and $14,437 and the 4 reduced rates from $9,796.75; SRO Victoria's $28,070 and $19,070; QRO's $31,275, $6,555 and $24,100; RevenueSA's $26,830 and $11,330",
        "2026-10-06",
        "2026-11-24",
    ),
    required: &[fields! {
        jurisdiction: "nsw, vic, qld, wa, sa, tas, act or nt",
        dutiable_value: "AUD, whole dollars, more than nil: the dutiable value as the revenue office decides it (generally the greater of the consideration and the property's unencumbered or market value)",
        buyer: "general (the general rate), first_home_established or first_home_new: an eligible first home buyer of a home, established or new, bought as their principal place of residence, the dutiable property being that home and its land",
        residential: "boolean: true when the dutiable property is wholly residential land (in nsw one parcel of residential land under s 32A(3), no more than 2 hectares and not partly used for other purposes); false is refused for a first home buyer, in sa and act, and in nsw above $3,870,000 (ss 32B and 32C)",
    }],
    optional: &[],
    // The NSW Government's first home buyer figure: $19,593.50 on $900,000.
    examples: fields! {
        year: Text("2026-27"),
        jurisdiction: Text("nsw"),
        dutiable_value: Text("900000"),
        buyer: Text("first_home_established"),
        residential: Flag(true),
    },
};
pub(crate) static VIC_PROPERTY_TAXES: Worksheet = Worksheet {
    kind: "vic_property_taxes",
    // The 2025 to 2027 tax years, those under the 1%, 2% and 3% vacant
    // residential land tax rates; windfall gains tax on a rezoning in
    // any of them.
    periods: Fixed(&["2025", "2026", "2027"]),
    review: (
        "2026-11-24",
        "Land Tax Act 2005 (Vic) ss 19(1A), 34A to 34C, 35(3), 37A, 88EA and 88EB (authorised version 086, 1 May 2026), with s 35(3) as substituted for 2025 by the State Taxation Acts and Other Acts Amendment Act 2023 (Vic) s 27A and that Act's commencement (s 2(3) and (4)); Commercial and Industrial Property Tax Reform Act 2024 (Vic) ss 2, 3, 7, 17, 19 and 22 (authorised version 004), with Interpretation of Legislation Act 1984 (Vic) s 44(1) and (6)(a) (authorised version 134); Windfall Gains Tax Act 2021 (Vic) ss 2, 3, 6 to 19 and 36 to 41 (authorised version 010), with no regulations prescribing deductions in force; SRO Victoria's pages on vacant residential land tax (current rates, 13 November 2026), the commercial and industrial property tax (29 September 2026) and windfall gains tax; for the 2027 tax year, its current rates and 'Understanding vacant residential land tax' pages and 'Understanding windfall gains tax', read on 23 December 2026",
    ),
    evidence: evidence(
        "SRO Victoria pages: vacant residential land tax current rates, understanding VRLT and its assessment; understanding the commercial and industrial property tax; understanding windfall gains tax",
        "SRO Victoria's windfall gains tax examples ($187,500 on a $400,000 uplift; $300,000 on $600,000) and its CIPT start years (2035 for a 1 July 2024 entry; 2045 for 1 August 2034), which the earliest possible tax year matches",
        "2026-11-24",
        "2026-11-24",
    ),
    required: &[fields! {
        tax: "vacant_residential_land (vacant residential land tax), commercial_industrial (the commercial and industrial property tax) or windfall_gains (windfall gains tax)",
    }],
    optional: &[fields! {
        capital_improved_value: "AUD, whole dollars, for vacant_residential_land only and then required: the land's capital improved value at the relevant date (Land Tax Act 2005 (Vic) s 19(1A))",
        residential_land: "vacant_home, construction, uninhabitable or undeveloped, for vacant_residential_land only and then required: the kind of residential land (s 34B(1), (2), (2A) or (2B)) that was vacant under s 34C; undeveloped is refused for 2025",
        new_residential_concession: "boolean, for vacant_residential_land other than undeveloped land and then required: true when the land is eligible for the s 88EB concessional rate (it became s 34B(1) residential land in a preceding tax year, was exempt under s 88EA in a later preceding tax year, and has not since been used, occupied or sold); true is refused for 2025, as s 88EA commenced on 1 January 2025",
        liable_previous_tax_year: "boolean, required for vacant_residential_land other than undeveloped land without the s 88EB concession: whether the land was liable for vacant residential land tax in the preceding tax year",
        liable_tax_year_before: "boolean, required with liable_previous_tax_year: whether the land was liable for vacant residential land tax in the tax year before the preceding one",
        entry_date: "YYYY-MM-DD, for commercial_industrial only and then required: the date the land entered the tax reform scheme (Commercial and Industrial Property Tax Reform Act 2024 (Vic) s 7(2)), from 1 July 2024; a later date is a hypothetical, and 31 December is refused as its period would end at the midnight that fixes liability",
        parcels: "list of 1 to 100 objects, for windfall_gains only and then required: each title the one WGT event rezoned that the assessment unit owned, valued as a whole title (not by separate occupancy, s 14, or by area, s 15), with civ_before and civ_after (AUD, whole dollars, as strings: the capital improved value before and after the rezoning, Windfall Gains Tax Act 2021 (Vic) ss 11 to 13)",
    }],
    examples: fields! {
        year: Text("2026"),
        tax: Text("windfall_gains"),
        parcels: Json(r#"[{"civ_before": "900000", "civ_after": "1300000"}]"#),
    },
};
