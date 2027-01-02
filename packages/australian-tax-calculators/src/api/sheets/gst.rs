// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use super::*;

pub(super) const GST: Worksheet = worksheet! {
    "gst" => gst(
        amount: Dec, gst_inclusive, scope_confirmed, year,
    )
};

pub(super) const FUEL_TAX_CREDITS: Worksheet = worksheet! {
    annual "fuel-tax-credits" => fuel_tax_credits(FuelArgs) {
        lines: Json,
    }
    // Optional: the simplified methods' small claimant statement and
    // tax period, and the return's day for the s 47-5(2) check.
    optional {
        small_claimant, rate_at_period_end: Json, return_date,
    }
};

pub(super) const ALCOHOL_EXCISE: Worksheet = worksheet! {
    annual "alcohol-excise" => alcohol_excise(AlcoholExciseArgs) {
        lines: Json,
    }
    // Optional: the remission facts, required or taken only with a
    // line marked remission.
    optional {
        remission_used_this_year: Dec, manufacturer_from, duty_paid,
    }
};

pub(super) const GST_FOOD_RETAILER_SAM: Worksheet = Worksheet {
    name: "gst-food-retailer-sam",
    params: args![
        method, tax_period_start, tax_period_end, trading_stock_purchases: Dec,
        eligibility: Json, year, scope_confirmed,
    ],
    run: |sheet, v| {
        let a = sheet.arguments(v)?;
        // Optional: each method's own inputs, which the method reads or
        // refuses.
        let given = engine::GST_FOOD_RETAILER_SAM_OPTIONAL
            .iter()
            .filter_map(|key| {
                let kind = match *key {
                    "retailer_type" | "stock_role" | "trading_started" | "method_started" => Raw,
                    k if k.ends_with("sample") || k == "product_lines" => Json,
                    _ => Dec,
                };
                optional(v, key, kind)
                    .map(|found| found.map(|arg| (*key, arg)))
                    .transpose()
            })
            .collect::<Result<Vec<_>>>()?;
        engine::gst_food_retailer_sam(&engine::GstFoodRetailerSamArgs {
            method: &a[0],
            tax_period_start: &a[1],
            tax_period_end: &a[2],
            trading_stock_purchases: &a[3],
            eligibility: &a[4],
            given: &given,
            year: &a[5],
            scope_confirmed: &a[6],
        })
        .map_err(engine_error)
    },
};

pub(super) const GST_MARGIN_SCHEME: Worksheet = worksheet! {
    annual "gst-margin-scheme" => gst_margin_scheme(MarginSchemeArgs) {
        interest, agreement, acquisition, consideration: Dec, method, recipient_associate,
    }
    // Optional: each method's base, its valuation facts and a
    // subdivided lot's share.
    optional {
        acquisition_consideration: Dec, unpaid_acquisition_consideration: Dec,
        approved_valuation: Dec, subdivision_share: Dec, subdivision_whole: Dec,
        valuation_day, registered_on_1_july_2000, government_unimproved_on_1_july_2000,
        improved_on_1_july_2000, registration_effective_day, applied_for_registration,
        registration_application_day, supply_day,
    }
};

pub(super) const WINE_EQUALISATION_TAX: Worksheet = worksheet! {
    annual "wine-equalisation-tax" => wine_equalisation_tax(WetArgs) {
        dealings: Json,
    }
    // Optional: the rebate facts, required with a dealing's
    // rebate_conditions.
    optional {
        rebate_claimed_earlier_in_year: Dec, associated_producer,
    }
};

pub(super) const GST_ERROR_CORRECTION: Worksheet = Worksheet {
    name: "gst-error-correction",
    params: args![
        error_kind, earlier_period_start, earlier_return_due, lodged,
        current_gst_turnover: Dec, net_debit_errors: Dec, within_period_of_review,
        compliance_activity, commissioner_permits, already_corrected, reckless_or_intentional,
        credit_ceased_under_division_93, unrefundable_under_section_105_65, year,
        scope_confirmed,
    ],
    run: |sheet, v| {
        let a = sheet.arguments(v)?;
        let holidays = optional(v, "holidays", Json)?;
        engine::gst_error_correction(&engine::ErrorCorrectionArgs {
            error_kind: &a[0],
            earlier_period_start: &a[1],
            earlier_return_due: &a[2],
            lodged: &a[3],
            current_gst_turnover: &a[4],
            net_debit_errors: &a[5],
            within_period_of_review: &a[6],
            compliance_activity: &a[7],
            commissioner_permits: &a[8],
            already_corrected: &a[9],
            reckless_or_intentional: &a[10],
            credit_ceased_under_division_93: &a[11],
            unrefundable_under_section_105_65: &a[12],
            holidays: holidays.as_ref(),
            year: &a[13],
            scope_confirmed: &a[14],
        })
        .map_err(engine_error)
    },
};

pub(super) const GST_CREDIT_TIME_LIMIT: Worksheet = worksheet! {
    annual "gst-credit-time-limit" => gst_credit_time_limit(CreditTimeLimitArgs) {
        supply_value: Dec, return_due, tax_invoice_held_from, return_given, assessment_date,
        earlier_attributable_return_given, section_29_10_5_election,
        supplier_review_ended_without_invoice, supplier_gst_accounted_for,
        special_attribution, section_93_10_exception,
    }
};

pub(super) const TOURIST_REFUND: Worksheet = worksheet! {
    annual "tourist-refund" => tourist_refund(TouristRefundArgs) {
        departure_date, departing_by, crew_or_in_charge_in_employment, trs_port,
        accompanied_baggage, minutes_before_departure, verification_complied,
        acquired_by_traveller, supplier_registered, items: Json,
    }
};

pub(super) const LUXURY_CAR_TAX: Worksheet = worksheet! {
    annual "luxury-car-tax" => luxury_car_tax(LctArgs) {
        lines: Json,
    }
};

pub(super) const GST_CREDITABLE_PURPOSE_CHANGE: Worksheet = worksheet! {
    annual "gst-creditable-purpose-change" => gst_creditable_purpose_change(CreditablePurposeArgs) {
        gst_exclusive_value: Dec, relates_to_business_finance, full_input_tax_credit: Dec,
        intended_or_former_application: Dec, actual_application: Dec, application_basis,
        attributed_period_end, tax_period_months,
    }
    // Optional: when the thing was disposed of or its period ended.
    optional {
        ended_on, division_132_disposal,
    }
};

pub(super) const GST_ANNUAL_APPORTIONMENT: Worksheet = worksheet! {
    annual "gst-annual-apportionment" => gst_annual_apportionment(AnnualApportionmentArgs) {
        small_business_entity, carries_on_business, instalment_election,
        annual_tax_period_election, election_made, gst_on_acquisition: Dec,
        creditable_purpose: Dec, car, reduced_credit_acquisition,
    }
    // Optional: a non-business entity's turnover and the extents
    // other than creditable purpose.
    optional {
        gst_turnover: Dec, non_input_taxed_extent: Dec, consideration_extent: Dec,
    }
};

pub(super) const GST_FINANCIAL_ACQUISITIONS_THRESHOLD: Worksheet = worksheet! {
    annual "gst-financial-acquisitions-threshold" => gst_financial_acquisitions_threshold(FinancialAcquisitionsArgs) {
        current_financial_credits: Dec, current_total_credits: Dec,
        future_financial_credits: Dec, future_total_credits: Dec, gst_group,
    }
};

pub(super) const GST_GOING_CONCERN: Worksheet = worksheet! {
    annual "gst-going-concern" => gst_going_concern(GoingConcernArgs) {
        for_consideration, recipient_registration, written_agreement, all_things_necessary,
        carried_on_until_supply, farm_land, part_outside_arrangement,
    }
};

pub(super) const GST_SECOND_HAND_GOODS: Worksheet = worksheet! {
    annual "gst-second-hand-goods" => gst_second_hand_goods(SecondHandGoodsArgs) {
        consideration: Dec, acquired_for_sale_or_exchange, animals_or_plants, supply_to_you,
        imported, by_way_of_hire, resupply_taxable, divided_for_resupply, valuable_metal,
        leased_before_sale,
    }
    // Optional: the GST on your taxable supply of the goods.
    optional {
        resupply_gst: Dec,
    }
};

pub(super) const GST_BAD_DEBT: Worksheet = worksheet! {
    annual "gst-bad-debt" => gst_bad_debt(BadDebtArgs) {
        party, event, amount: Dec, taxable_or_creditable, cash_basis, special_rule,
    }
    // Optional: inputs used only for some parties and events.
    optional {
        attributed, overdue_from, as_at, prior_adjustment, taxable_proportion: Dec,
        creditable_purpose: Dec, consideration_extent: Dec, reduced_credit_acquisition,
        annual_apportionment,
    }
};
