// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use super::super::Example::{Flag, Json, Text, Whole};
use super::Periods::Fixed;
use super::{NO_EVIDENCE, Worksheet, YEARS_2020_TO_2027, YEARS_2024_TO_2027, YEARS_2025_TO_2027};

pub(crate) static CAPITAL_GAINS: Worksheet = Worksheet {
    kind: "capital_gains",
    periods: Fixed(YEARS_2025_TO_2027),
    review: (
        "2026-09-10",
        "Capital gains tax guide 2014, step 6: Applying current year capital losses",
    ),
    evidence: [
        "tax-examples-capital-gains-tax-cgt",
        "2-040, 2-240",
        "2026-06-30",
        "2026-09-15",
    ],
    required: &[fields! {
        other_gains: "AUD",
        discount_gains: "AUD",
        current_losses: "AUD",
        prior_losses: "AUD",
    }],
    optional: &[],
    examples: fields! {
        other_gains: Text("100.00"),
        discount_gains: Text("1000.00"),
        current_losses: Text("200.00"),
        prior_losses: Text("300.00"),
    },
};
pub(crate) static MAIN_RESIDENCE: Worksheet = Worksheet {
    kind: "main_residence",
    periods: Fixed(YEARS_2024_TO_2027),
    review: (
        "2026-11-01",
        "Treating former home as main residence: the 6-year rule, Roya and Helen examples; Using your home for rental or business: working out the capital gain, the home first used to produce income rule and its examples",
    ),
    evidence: [
        "tax-examples-capital-gains-tax-cgt",
        "2-060, 2-075",
        "2026-06-30",
        "2026-11-01",
    ],
    required: &[fields! {
        capital_gain: "AUD, the gain on the caller's whole ownership interest before any exemption or discount; 0.00 when there is a loss",
        capital_loss: "AUD, from the reduced cost base; 0.00 when there is a gain",
        market_value_basis: "boolean, true when the gain or loss was worked out from market value when income use first began (s 118-192)",
        ownership_start: "YYYY-MM-DD, first day of the ownership period",
        ownership_end: "YYYY-MM-DD, last day of the ownership period",
        lived_periods: "list of {start, end} YYYY-MM-DD, days the dwelling was the main residence, both ends included",
        income_use_periods: "list of {start, end, floor_area}, days the dwelling or part of it produced assessable income with interest deductible; floor_area a decimal string above 0 and at most 1",
        absence_choice_periods: "list of {start, end}, days covered by the s 118-145 choice, each starting the day after a lived period",
        new_home_acquired: "YYYY-MM-DD or null, when a new home that became the main residence was acquired (s 118-140)",
    }],
    optional: &[],
    examples: fields! {
        capital_gain: Text("230000.00"),
        capital_loss: Text("0.00"),
        market_value_basis: Flag(false),
        ownership_start: Text("2013-10-01"),
        ownership_end: Text("2026-03-30"),
        lived_periods: Json(r#"[{"start": "2016-07-01", "end": "2026-03-30"}]"#),
        income_use_periods: Json(r#"[{"start": "2013-10-01", "end": "2016-06-30", "floor_area": "1"}]"#),
        absence_choice_periods: Json("[]"),
        new_home_acquired: Json("null"),
    },
};
pub(crate) static CGT_CRYPTO: Worksheet = Worksheet {
    kind: "cgt_crypto",
    periods: Fixed(YEARS_2025_TO_2027),
    review: (
        "2026-11-29",
        "ITAA 1997 ss 104-10, 104-20, 104-25, 108-20, 110-25, 115-25, 116-20 and 118-10 at the ATO's legal database, read on 29 November 2026, with the provisions cgt_parcels applies (compilation 264, 21 May 2026, the text for 2025-26 and 2026-27 under Act No. 49 of 2026 Schedule 1 items 82 to 84); the ATO's 'How to work out and report CGT on crypto', 'Crypto asset as a personal use asset', 'Crypto chain splits', 'Keeping crypto records', 'Crypto to crypto exchange or swap' and 'Loss or theft of crypto assets' (each last updated 22 June 2026: Katrina's, Alex's and Michael's examples) and 'Staking rewards and airdrops' (last updated 19 August 2026: Bobbi's and Eloise's examples)",
    ),
    evidence: NO_EVIDENCE,
    required: &[fields! {
        entity: "individual, trust, complying_superannuation_entity or company (not a life insurance company): the entity that made the gains (ITAA 1997 ss 115-10 and 115-100)",
        identification: "first_in_first_out (the earliest acquired parcel of the security first) or selected (each disposal lists its parcels, as TD 33 para 4 accepts)",
        parcels: "list of 1 to 1,000 objects, each with parcel (a unique name), asset (the same text for the same crypto asset), acquired (YYYY-MM-DD; not after the year), units (a decimal string above 0, at most 6dp), how and personal_use (optional JSON boolean, default false: the operator establishes that the parcel was kept or used mainly for personal use or enjoyment when disposed of, ITAA 1997 s 108-20(2)); how is purchase with acquisition_cost (AUD, the money paid or the market value of other property given, s 110-25(2)) and incidental_costs (AUD, such as exchange fees, s 110-35), income (a staking reward or an airdrop for goods or services) or airdrop (an airdrop that is not income), each with market_value (AUD, when received) and optionally incidental_costs, or chain_split (a new asset from a chain split, with a nil cost base and no cost facts)",
        disposals: "list of 1 to 1,000 objects, each with event (sale, swap, lost_or_stolen or chain_split_ended), asset, date (YYYY-MM-DD: a sale's or swap's contract date, s 104-10(3); for lost_or_stolen the first compensation or, with none, when the loss was discovered, s 104-20(2); for chain_split_ended the split; not after the year), units, capital_proceeds (AUD: the money and market value received, s 116-20(1); for a swap the market value of the crypto asset received, or of the one given where that cannot be valued; for lost_or_stolen the compensation; 0.00 for none) and incidental_costs (AUD); for selected identification also parcels, a list of objects each with parcel and units, adding up to the disposal's units; for a swap also received, an object with parcel, asset, units, acquisition_cost (AUD, the market value of the crypto asset given, s 110-25(2)(b)), incidental_costs and optionally personal_use, acquired on the swap's day",
        other_discount_capital_gains: "AUD, the year's other discount capital gains, before losses and the discount; 0.00 for a company",
        other_capital_gains: "AUD, the year's other capital gains that are not discount capital gains",
        other_capital_losses: "AUD, the year's other capital losses, none from collectables or personal use assets",
        prior_net_capital_losses: "AUD, net capital losses of earlier years not yet applied, none from collectables",
    }],
    optional: &[],
    // The ATO's Katrina ('Crypto to crypto exchange or swap', 22 June
    // 2026): 20 of her 100 Coin A, bought for $15,000, swapped for 100
    // Coin B worth $6,000.
    examples: fields! {
        year: Text("2025-26"),
        entity: Text("individual"),
        identification: Text("first_in_first_out"),
        parcels: Json(r#"[{"parcel": "A1", "asset": "Coin A", "acquired": "2025-07-05", "units": "100", "how": "purchase", "acquisition_cost": "15000.00", "incidental_costs": "0.00"}]"#),
        disposals: Json(r#"[{"event": "swap", "asset": "Coin A", "date": "2025-11-15", "units": "20", "capital_proceeds": "6000.00", "incidental_costs": "0.00", "received": {"parcel": "B1", "asset": "Coin B", "units": "100", "acquisition_cost": "6000.00", "incidental_costs": "0.00"}}]"#),
        other_discount_capital_gains: Text("0.00"),
        other_capital_gains: Text("0.00"),
        other_capital_losses: Text("0.00"),
        prior_net_capital_losses: Text("0.00"),
    },
};
pub(crate) static CGT_PARCELS: Worksheet = Worksheet {
    kind: "cgt_parcels",
    periods: Fixed(YEARS_2025_TO_2027),
    review: (
        "2026-11-19",
        "ITAA 1997 ss 102-5, 102-10, 102-15, 104-10, 109-5, 110-25, 110-35, 110-55, 112-30, 114-1, 114-10, 115-5 to 115-25, 115-100 and 116-40, compilation 264 (21 May 2026), the text for 2025-26 and 2026-27 under Act No. 49 of 2026 Schedule 1 items 82 to 84; TD 33 (identical shares); the ATO's 'Keeping records of shares and units' (last updated 22 June 2026: Boris's example), 'CGT discount' (last updated 29 June 2026: the 12 months exclude the days of acquisition and the event) and the individual tax return instructions supplement 2026, question 18 (last updated 30 May 2026: Kathleen's examples 1 to 4)",
    ),
    evidence: [
        "tax-examples-capital-gains-tax-cgt",
        "2-240",
        "2026-06-30",
        "2026-11-19",
    ],
    required: &[fields! {
        entity: "individual, trust, complying_superannuation_entity or company (not a life insurance company): the entity that made the gains (ITAA 1997 ss 115-10 and 115-100)",
        identification: "first_in_first_out (the earliest acquired parcel of the security first) or selected (each disposal lists its parcels, as TD 33 para 4 accepts)",
        parcels: "list of 1 to 1,000 objects, each with parcel (a unique name), security (the same text for identical shares or units), acquired (YYYY-MM-DD, the contract date, s 109-5; not after the year), units (a decimal string above 0, at most 6dp), acquisition_cost (AUD, the first element, s 110-25(2)) and incidental_costs (AUD, the second element on acquiring, such as brokerage and stamp duty, ss 110-25(3) and 110-35), and optionally ownership_costs (AUD, the third element, s 110-25(4)), capital_expenditure (AUD, the fourth, s 110-25(5)) and title_costs (AUD, the fifth, s 110-25(6))",
        disposals: "list of 1 to 1,000 objects, each with security, date (YYYY-MM-DD, the contract date, s 104-10(3); not after the year, and one before it uses up units without being counted), units, capital_proceeds (AUD, before selling costs) and incidental_costs (AUD, the second element on disposing, such as brokerage); for selected identification also parcels, a list of objects each with parcel and units, adding up to the disposal's units",
        other_discount_capital_gains: "AUD, the year's other discount capital gains, before losses and the discount; 0.00 for a company",
        other_capital_gains: "AUD, the year's other capital gains that are not discount capital gains",
        other_capital_losses: "AUD, the year's other capital losses, none from collectables or personal use assets",
        prior_net_capital_losses: "AUD, net capital losses of earlier years not yet applied, none from collectables",
    }],
    optional: &[],
    // The ATO's Kathleen (question 18 of the 2026 supplement, examples 1
    // to 4), her collectables left out.
    examples: fields! {
        year: Text("2025-26"),
        entity: Text("individual"),
        identification: Text("first_in_first_out"),
        parcels: Json(r#"[{"parcel": "K1", "security": "Company A", "acquired": "2000-11-17", "units": "1000", "acquisition_cost": "3000.00", "incidental_costs": "0.00"}, {"parcel": "K2", "security": "Company B", "acquired": "2025-10-10", "units": "130", "acquisition_cost": "520.00", "incidental_costs": "0.00"}, {"parcel": "K3", "security": "Company C", "acquired": "2025-10-10", "units": "600", "acquisition_cost": "2400.00", "incidental_costs": "0.00"}]"#),
        disposals: Json(r#"[{"security": "Company A", "date": "2025-12-17", "units": "1000", "capital_proceeds": "6000.00", "incidental_costs": "0.00"}, {"security": "Company B", "date": "2026-02-27", "units": "130", "capital_proceeds": "1040.00", "incidental_costs": "0.00"}, {"security": "Company C", "date": "2026-06-25", "units": "600", "capital_proceeds": "1800.00", "incidental_costs": "0.00"}]"#),
        other_discount_capital_gains: Text("0.00"),
        other_capital_gains: Text("0.00"),
        other_capital_losses: Text("0.00"),
        prior_net_capital_losses: Text("400.00"),
    },
};
pub(crate) static CGT_COST_BASE_ADJUSTMENTS: Worksheet = Worksheet {
    kind: "cgt_cost_base_adjustments",
    // ITAA 1997 s 104-107A took its present form for 2018-19 (Act No. 15
    // of 2019, Sch 1 items 3 to 5); the other provisions applied are older.
    // 2027-28 is refused as for cgt_parcels.
    periods: Fixed(&[
        "2018-19", "2019-20", "2020-21", "2021-22", "2022-23", "2023-24", "2024-25", "2025-26",
        "2026-27",
    ]),
    review: (
        "2026-11-26",
        "ITAA 1997 ss 104-70, 104-71, 104-107A to 104-107E, 104-135, 109-5, 110-25, 110-55, 114-1, 115-25, 115-30 and 125-55 to 125-85 (read on 22 November 2026) and ss 124-780 to 124-795 (read on 26 November 2026), with their history notes, on the ATO's legal database; CR 2018/59 and CR 2021/50; the ATO's 'Wesfarmers Limited – demerger of Coles Group Limited (2018)' (last updated 28 June 2019: examples 1 to 4); the Guide to capital gains tax 2025 (examples 20, 30 and 45); the Personal investors guide to capital gains tax 2025, Part C (examples 26 to 28)",
    ),
    evidence: [
        "ATO 'Wesfarmers Limited – demerger of Coles Group Limited (2018)' and Personal investors guide to capital gains tax 2025",
        "Tom's $23,000 split $16,350.70 and $6,649.30 with a $3,360 G1 gain; Bob's $105, Ilena's $30 and $35 and Miriam's $10 a unit",
        "2019-06-28",
        "2026-11-22",
    ],
    required: &[fields! {
        entity: "individual, trust, complying_superannuation_entity or company (not a life insurance company): the entity that owns the parcels; a company makes no discount capital gain (ITAA 1997 s 115-10)",
        parcels: "list of 1 to 1,000 parcel objects as cgt-parcels takes them (parcel, security, acquired, units, acquisition_cost, incidental_costs and optionally ownership_costs, capital_expenditure and title_costs), each with its cost base just before the first event",
        events: "list of 1 to 1,000 objects, each with event and security: return_of_capital with date (the payment, s 104-135(2)) and per_unit (AUD a share, at most 6dp); tax_deferred with income_year and amount (the year's non-assessable part after s 104-71, a non-AMIT trust) and optionally tax_free (AUD, the s 104-71(3) amounts); amit_excess or amit_shortfall with income_year and amount (the AMMA statement's AMIT cost base net amount); the first 3 optionally with parcels (the parcel names the amount is for, required for a year's amount when a parcel of the security was acquired in that year); tax_deferred, amit_excess and amit_shortfall optionally with before_cgt_event (YYYY-MM-DD in income_year: another CGT event to the units after the payment, just before which the amount happens, ss 104-70(3)(b) and 104-107B(4)(b)); demerger with demerger (wesfarmers_coles_2018 or woolworths_endeavour_2021), new_security and rollover (boolean: roll-over chosen); scrip_for_scrip with date (the exchange), new_security, new_units_per_unit and market_value_per_new_unit (decimal strings above 0, at most 6dp), rollover (true: the roll-over chosen and its conditions met, ss 124-780 and 124-781; false is refused) and optionally cash_per_unit (ineligible proceeds per original share or unit, s 124-790) and parcels",
    }],
    optional: &[],
    // The ATO's Tom (Wesfarmers demerger of Coles, examples 1 and 2), his
    // pre-CGT parcel left out; the acquisition dates are fabricated.
    examples: fields! {
        year: Text("2018-19"),
        entity: Text("individual"),
        parcels: Json(r#"[{"parcel": "T2", "security": "Wesfarmers", "acquired": "2005-03-01", "units": "2000", "acquisition_cost": "8000.00", "incidental_costs": "0.00"}, {"parcel": "T3", "security": "Wesfarmers", "acquired": "2012-06-01", "units": "1000", "acquisition_cost": "15000.00", "incidental_costs": "0.00"}]"#),
        events: Json(r#"[{"event": "demerger", "security": "Wesfarmers", "demerger": "wesfarmers_coles_2018", "new_security": "Coles", "rollover": false}]"#),
    },
};
pub(crate) static SB_CGT_CONCESSIONS: Worksheet = Worksheet {
    kind: "sb_cgt_concessions",
    periods: Fixed(YEARS_2025_TO_2027),
    review: (
        "2026-11-19",
        "ITAA 1997 Division 152 (ss 152-5 to 152-35, 152-50, 152-55, 152-105, 152-110, 152-205 to 152-220, 152-305, 152-320, 152-325, 152-330, 152-410 and 152-430), s 104-190(1A) and s 328-110, compilation 264 (21 May 2026), the text for 2025-26 and 2026-27 under Act No. 49 of 2026 Schedule 1 item 82",
    ),
    evidence: [
        "tax-examples-capital-gains-tax-cgt",
        "2-280",
        "2026-06-30",
        "2026-11-19",
    ],
    required: &[fields! {
        entity: "individual, company or trust: the entity that made the capital gain",
        share_or_trust_interest: "boolean: the asset is a share in a company or an interest in a trust; true is refused (ITAA 1997 s 152-10(2))",
        acquired: "YYYY-MM-DD: when the asset was acquired, the contract date (s 109-5), from 20 September 1985",
        event_date: "YYYY-MM-DD: the CGT event, the sale contract date (s 104-10(3)), in the year",
        partnership_asset: "boolean: the asset is your interest in an asset of a partnership you are a partner in (s 152-10(1)(c)(iii))",
        passively_held: "no, affiliate_or_connected_entity or partnership: the asset is used in the business of your affiliate or an entity connected with you (s 152-10(1A)), or of a partnership you are a partner in (s 152-10(1B)), not in your own",
        business: "carried_on, winding_up or not_carried_on: the business entity's business in the year (you, the partnership, or the entity using a passively held asset; s 328-110(1)(a) and (5))",
        previous_year_turnover: "AUD, or null for no business carried on: the business entity's aggregated turnover for the previous year (s 328-110(1)(b)(i))",
        year_before_turnover: "AUD, or null for no business carried on: its aggregated turnover for the year before the previous year (s 328-110(3))",
        likely_turnover: "AUD: its likely aggregated turnover for the year, worked out as at its first day, or as at the day it started the business if that was during the year (s 328-110(1)(b)(ii) and (2))",
        year_turnover: "AUD: its aggregated turnover for the year, as at the end of the year (s 328-110(4))",
        net_asset_value: "AUD, may be negative: the sum s 152-15 counts just before the CGT event, the net value of the CGT assets (s 152-20) of yours, your connected entities, your affiliates and entities connected with them",
        active_days: "integer: the total days in the test period on which the asset was an active asset (s 152-40)",
        business_ceased: "YYYY-MM-DD, or null: when the relevant business ceased to be carried on, if it did before the CGT event (s 152-35(2)(b)(ii))",
        date_of_birth: "YYYY-MM-DD: the individual's, or for a company or trust that of the significant individual relied on (ss 152-105(d) and 152-110(1)(d))",
        retirement: "boolean: the CGT event happens in connection with that individual's retirement",
        permanently_incapacitated: "boolean: that individual is permanently incapacitated at the time of the CGT event",
        last_rollover_event: "YYYY-MM-DD, or null for this one: the last CGT event in the year for which you obtain the small business roll-over, from event_date to the end of the year; the replacement asset period runs from it (s 104-190(1A))",
        earnout_latest_due: "YYYY-MM-DD, or null for no look-through earnout right: the latest time a possible financial benefit becomes or could become due under a look-through earnout right relating to the asset and this disposal, on or after event_date; the replacement asset period ends no earlier than 6 months after it (s 104-190(1A)(b)(ii))",
    }],
    optional: &[fields! {
        small_business_when_stopped: "boolean, for business winding_up only, and then required: the business entity was a small business entity for the income year in which it stopped carrying on the business, with $2 million in place of each $10 million in s 328-110 (ITAA 1997 ss 152-10(1AA)(b) and 328-110(5)(b))",
        longer_period_allowed: "boolean, with a business_ceased date only, and then required: the Commissioner allows longer than 12 months after the cessation (s 152-35(2)(b)(ii))",
        carries_on_own_business: "boolean, for a passively held asset only, and then required: you carry on a business in the year other than in partnership (s 152-10(1A)(b) and (1B)(c))",
        significant_individual_before_event: "boolean, for a company or trust only, and then required: it had a significant individual just before the CGT event (ss 152-50 and 152-55)",
        significant_individual_15_years: "boolean, for a company or trust only, and then required: it had a significant individual for a total of at least 15 years during which it owned the asset (s 152-110(1)(c))",
        retirement_exemption_used: "AUD, for an individual only, and then required: the CGT exempt amounts of the individual's earlier choices of the retirement exemption (s 152-320(1))",
        choice_date: "YYYY-MM-DD, for an individual only, and then required: when the individual chooses the retirement exemption, on or after the CGT event (s 152-305(1)(b))",
    }],
    // The Library's Neil Swan (Tax Examples ¶2-280): the days, his
    // birthday, the turnover 2 years back and the net value are fabricated.
    examples: fields! {
        year: Text("2025-26"),
        entity: Text("individual"),
        share_or_trust_interest: Flag(false),
        acquired: Text("2007-07-02"),
        event_date: Text("2026-05-15"),
        partnership_asset: Flag(false),
        passively_held: Text("no"),
        business: Text("carried_on"),
        previous_year_turnover: Text("1100000.00"),
        year_before_turnover: Text("1000000.00"),
        likely_turnover: Text("1200000.00"),
        year_turnover: Text("1200000.00"),
        net_asset_value: Text("3800000.00"),
        active_days: Whole(6893),
        business_ceased: Json("null"),
        date_of_birth: Text("1972-04-10"),
        retirement: Flag(false),
        permanently_incapacitated: Flag(false),
        last_rollover_event: Json("null"),
        earnout_latest_due: Json("null"),
        retirement_exemption_used: Text("0.00"),
        choice_date: Text("2026-06-30"),
    },
};
pub(crate) static CGT_ROLLOVER: Worksheet = Worksheet {
    kind: "cgt_rollover",
    // Subdivisions 122-A, 126-A and 152-E and ss 104-190 to 104-198,
    // 115-25, 115-30 and 115-34 show no change since 1 July 2020 in their
    // history notes, read on 26 November 2026, other than the wording of
    // an example to s 126-15 (Act No. 13 of 2021).
    periods: Fixed(YEARS_2020_TO_2027),
    review: (
        "2026-11-26",
        "ITAA 1997 ss 104-185, 104-190, 104-197, 104-198, 109-55, 115-25, 115-30, 115-34, 122-15 to 122-70, 126-5, 126-15, 126-25, 152-10, 152-305, 152-410 and 152-415 with their history notes on the ATO's legal database",
    ),
    evidence: NO_EVIDENCE,
    required: &[fields! {
        rollover: "marriage_breakdown (ITAA 1997 Subdivision 126-A), small_business (Subdivision 152-E) or wholly_owned_company (Subdivision 122-A); a scrip for scrip roll-over is a scrip_for_scrip event of cgt-cost-base-adjustments",
        facts: "object; marriage_breakdown: transferor (individual, company or trustee), basis (court_order, maintenance_agreement, arbitral_award, financial_agreement, part_viiiab_financial_agreement or state_law_agreement, s 126-5(1)), with the last 3 separated_and_breakdown_connected (boolean, s 126-25), event (A1, B1, D1, D2, D3 or F1), event_date (in the year); for A1 and B1 trading_stock (boolean, true is no roll-over), for B1 title_passes (boolean), transferor_acquired, cost_base and reduced_cost_base (the transferor's when the transferee acquired the asset, AUD), asset_class (ordinary, collectable or personal_use) and optionally capital_proceeds (AUD); for D1 to F1 expenditure (AUD, s 126-5(8)). small_business: basic_conditions_met (boolean, Subdivision 152-A), capital_gain (AUD, after the discount and the other concessions), disregarded (AUD above 0, at most capital_gain), last_cgt_event (the last CGT event in the year for which the roll-over is obtained), optionally earnout_latest_due and replacement_assets (1 to 1,000 objects {label, date, first_element_cost_base, qualifies} and optionally incidental_costs and fourth_element_expenditure; qualifies: an active asset at the end of the period and, for a share or trust interest, the stakeholder test of s 104-197(2)(b)). wholly_owned_company: transferor (individual or trustee), case (asset or business), conditions_met (boolean, ss 122-20 and 122-25), event_date, shares (JSON integer from 1), assets (1 object for asset, 1 to 1,000 for business, each {label, acquired, asset_class, cost_base, reduced_cost_base, market_value, precluded} and optionally capital_proceeds) and optionally liabilities (AUD the company undertakes to discharge, s 122-37)",
    }],
    optional: &[],
    // ITAA 1997 s 126-5(5) example: land with a $10,000 cost base
    // transferred under a court order.
    examples: fields! {
        year: Text("2025-26"),
        rollover: Text("marriage_breakdown"),
        facts: Json(r#"{"transferor": "individual", "basis": "court_order", "event": "A1", "event_date": "2025-11-03", "trading_stock": false, "transferor_acquired": "2012-05-14", "cost_base": "10000.00", "reduced_cost_base": "10000.00", "asset_class": "ordinary"}"#),
    },
};
