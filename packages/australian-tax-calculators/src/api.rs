// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! JSON boundary for the removed Python import API. Each command takes the
//! original function's keyword arguments as one JSON object: amounts and
//! ratios as decimal strings, the rest as JSON booleans, integers or strings.
//! Values of another type reach the engine, which refuses them as the
//! original's own type checks did.
use crate::decimal::Decimal;
use crate::engine::{self, Arg};
use serde_json::Value;
use std::collections::HashSet;

/// `contract-register`, a command over a contracts CSV rather than one JSON
/// object; see [`crate::contract_register`].
#[cfg(feature = "full")]
pub use crate::contract_register::command as contract_register;

/// A refusal at the JSON boundary: its stable code and the message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    pub code: &'static str,
    pub message: String,
}

impl Refusal {
    pub fn new(code: &'static str, message: impl Into<String>) -> Refusal {
        Refusal {
            code,
            message: message.into(),
        }
    }
}

/// The first key an object in `bytes` repeats, which decoding into `Value`
/// resolves silently by keeping the last value. `bytes` must already have
/// decoded as JSON; each key is compared decoded, so escapes cannot hide a repeat.
/// This command and `au-accounting tax` both refuse on it, before the worksheet
/// sees either value, so a repeat is refused whatever the values are.
pub fn repeated_key(bytes: &[u8]) -> Option<String> {
    // One entry per open container: an object's keys so far, or None for an array.
    let mut open: Vec<Option<HashSet<String>>> = Vec::new();
    let mut key_next = false;
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'"' => {
                let start = i;
                i += 1;
                while i < bytes.len() && bytes[i] != b'"' {
                    i += if bytes[i] == b'\\' { 2 } else { 1 };
                }
                if key_next && let Some(Some(keys)) = open.last_mut() {
                    let literal = bytes.get(start..=i).unwrap_or_default();
                    if let Ok(key) = serde_json::from_slice::<String>(literal)
                        && !keys.insert(key.clone())
                    {
                        return Some(key);
                    }
                }
                key_next = false;
            }
            b'{' => {
                open.push(Some(HashSet::new()));
                key_next = true;
            }
            b'[' => {
                open.push(None);
                key_next = false;
            }
            b'}' | b']' => {
                open.pop();
                key_next = false;
            }
            b',' => key_next = matches!(open.last(), Some(Some(_))),
            _ => {}
        }
        i += 1;
    }
    None
}

/// Every refusal code and the failure it names.
#[cfg(feature = "full")]
pub fn refusal_codes() -> &'static [(&'static str, &'static str)] {
    crate::texts::REFUSAL_CODES
}

/// The refusal for a decimal signal.
#[cfg(feature = "full")]
pub(crate) fn signal(signal: crate::decimal::Signal) -> Refusal {
    Refusal::new(signal.code(), format!("decimal.{}", signal.name()))
}

pub(crate) fn refusal<T>(code: &'static str, message: impl Into<String>) -> Result<T> {
    Err(Refusal::new(code, message))
}

type Result<T> = std::result::Result<T, Refusal>;

/// Argument kinds: a decimal string, a JSON value the engine reads as JSON
/// (lists of periods), or any other JSON value.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Dec,
    Json,
    Raw,
}
use Kind::{Dec, Json, Raw};

/// The FBT benefit worksheets' positional parameters. Their other inputs depend
/// on the method, so [`benefit_inputs`] passes them by name.
#[cfg(feature = "full")]
const FBT_YEAR_ARGS: &[(&str, Kind)] = &[("year_ended", Raw), ("scope_confirmed", Raw)];
#[cfg(feature = "full")]
const FBT_METHOD_ARGS: &[(&str, Kind)] = &[
    ("method", Raw),
    ("year_ended", Raw),
    ("scope_confirmed", Raw),
];

/// The parameters of the worksheets that take one pay's earnings on a scale.
const PAY_ARGS: &[(&str, Kind)] = &[
    ("earnings", Dec),
    ("pay_period", Raw),
    ("scale", Raw),
    ("year", Raw),
    ("scope_confirmed", Raw),
];

/// Schedule 3's parameters and Schedule 2's after the first 2. The daily and
/// casual table takes those the 2 schedules share.
#[cfg(feature = "full")]
const PAYEE_ARGS: &[(&str, Kind)] = &[
    ("performances_per_week", Raw),
    ("performances_per_day", Raw),
    ("earnings", Dec),
    ("tfn_quoted", Raw),
    ("foreign_resident", Raw),
    ("tax_free_threshold_claimed", Raw),
    ("working_holiday_maker", Raw),
    ("year", Raw),
    ("scope_confirmed", Raw),
    ("labour_mobility_scheme", Raw),
];

/// The parameters of the worksheets that take taxable income alone.
#[cfg(feature = "full")]
const TAXABLE_INCOME_ARGS: &[(&str, Kind)] = &[
    ("taxable_income", Dec),
    ("year", Raw),
    ("scope_confirmed", Raw),
];

/// Builds a static slice of `(name, Kind)` pairs, defaulting `Kind` to [`Raw`].
#[cfg(feature = "full")]
macro_rules! cmd_args {
    (@arg ($field:ident : $kind:ident)) => {
        (stringify!($field), $kind)
    };
    (@arg $field:ident) => {
        (stringify!($field), Raw)
    };
    ($($item:tt)+) => {
        &[$(cmd_args!(@arg $item)),*]
    };
}

/// Command, the worksheet's parameters in the original order.
/// The inputs of the 3 commands Pension Rate Calculator A works out.
#[cfg(feature = "full")]
const PENSION_ARGS: &[(&str, Kind)] = &[
    ("date", Raw),
    ("relationship", Raw),
    ("homeowner", Raw),
    ("ordinary_income", Dec),
    ("financial_assets", Dec),
    ("assets", Dec),
    ("facts", Json),
    ("year", Raw),
    ("scope_confirmed", Raw),
];

#[cfg(feature = "full")]
const COMMAND_ARGS: &[(&str, &[(&str, Kind)])] = &[
    (
        "gst",
        &[
            ("amount", Dec),
            ("gst_inclusive", Raw),
            ("scope_confirmed", Raw),
            ("year", Raw),
        ],
    ),
    (
        "fuel-tax-credits",
        &[("lines", Json), ("year", Raw), ("scope_confirmed", Raw)],
    ),
    (
        "alcohol-excise",
        &[("lines", Json), ("year", Raw), ("scope_confirmed", Raw)],
    ),
    (
        "asic-fees",
        &[("fee", Raw), ("year", Raw), ("scope_confirmed", Raw)],
    ),
    (
        "gst-food-retailer-sam",
        &[
            ("method", Raw),
            ("tax_period_start", Raw),
            ("tax_period_end", Raw),
            ("trading_stock_purchases", Dec),
            ("eligibility", Json),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "gst-margin-scheme",
        &[
            ("interest", Raw),
            ("agreement", Raw),
            ("acquisition", Raw),
            ("consideration", Dec),
            ("method", Raw),
            ("recipient_associate", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    ("resident-tax", TAXABLE_INCOME_ARGS),
    ("foreign-resident-tax", TAXABLE_INCOME_ARGS),
    (
        "capital-gains",
        &[
            ("other_gains", Dec),
            ("discount_gains", Dec),
            ("current_losses", Dec),
            ("prior_losses", Dec),
            ("scope_confirmed", Raw),
            ("year", Raw),
        ],
    ),
    (
        "main-residence",
        &[
            ("capital_gain", Dec),
            ("capital_loss", Dec),
            ("market_value_basis", Raw),
            ("ownership_start", Raw),
            ("ownership_end", Raw),
            ("lived_periods", Json),
            ("income_use_periods", Json),
            ("absence_choice_periods", Json),
            ("new_home_acquired", Json),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "borrowing-expenses",
        &[
            ("borrowing_expenses", Dec),
            ("other_borrowing_expenses_in_year", Dec),
            ("income_use", Dec),
            ("loan_start", Raw),
            ("loan_term_end", Json),
            ("repaid_on", Json),
            ("section_26_50_applies", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "borrowing-expenses-schedule",
        &[("loans", Json), ("year", Raw), ("scope_confirmed", Raw)],
    ),
    (
        "hire-purchase-schedule",
        &[
            ("amount_financed", Dec),
            ("balloon", Dec),
            ("timing", Raw),
            ("start_date", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "chattel-mortgage-schedule",
        &[
            ("amount_financed", Dec),
            ("instalments", Raw),
            ("balloon", Dec),
            ("timing", Raw),
            ("start_date", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "loan-transactions",
        &[
            ("opening_balance", Dec),
            ("annual_rate", Dec),
            ("start_date", Raw),
            ("end_date", Raw),
            ("transactions", Json),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "business-capital-expenditure",
        &[("items", Json), ("year", Raw), ("scope_confirmed", Raw)],
    ),
    (
        "cgt-parcels",
        &[
            ("entity", Raw),
            ("identification", Raw),
            ("parcels", Json),
            ("disposals", Json),
            ("other_discount_capital_gains", Dec),
            ("other_capital_gains", Dec),
            ("other_capital_losses", Dec),
            ("prior_net_capital_losses", Dec),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "cgt-crypto",
        &[
            ("entity", Raw),
            ("identification", Raw),
            ("parcels", Json),
            ("disposals", Json),
            ("other_discount_capital_gains", Dec),
            ("other_capital_gains", Dec),
            ("other_capital_losses", Dec),
            ("prior_net_capital_losses", Dec),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "cgt-rollover",
        &[
            ("rollover", Raw),
            ("facts", Json),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "cgt-cost-base-adjustments",
        &[
            ("entity", Raw),
            ("parcels", Json),
            ("events", Json),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "help-indexation",
        &[
            ("location_preferred", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "defined-benefit-income-cap",
        &[
            ("tax_free_and_taxed", Dec),
            ("untaxed", Dec),
            ("other_defined_benefit_income", Dec),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "foreign-pension-upp",
        &[
            ("method", Raw),
            ("annuity_derived", Dec),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "scholarship-exemption",
        &[
            ("payment_type", Raw),
            ("full_time_student", Raw),
            ("employment_condition", Raw),
            ("labour_contract_condition", Raw),
            ("principally_educational", Raw),
            ("commonwealth_payment", Raw),
            ("friendly_society_plan", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "super-crystallisation",
        &[
            ("eligible_service_start", Raw),
            ("interest_value", Dec),
            ("concessional_component", Dec),
            ("post_june_1994_invalidity_component", Dec),
            ("cgt_exempt_component", Dec),
            ("undeducted_contributions", Dec),
            ("untaxed_source", Raw),
            ("income_stream_before_july_2007", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "endorsement-review",
        &[
            ("worksheet", Raw),
            ("answers", Json),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "balancing-adjustment",
        &[
            ("cost", Dec),
            ("termination_value", Dec),
            ("asset", Raw),
            ("years", Json),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "franking-account",
        &[
            ("private_company", Raw),
            ("benchmark_rule_exempt", Raw),
            ("corporate_tax_rate", Dec),
            ("opening_balance", Dec),
            ("rd_deferred_debit_brought_forward", Dec),
            ("last_benchmark", Json),
            ("events", Json),
            ("distributions", Json),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "foreign-purchaser-surcharge",
        &[
            ("jurisdiction", Raw),
            ("property_use", Raw),
            ("dutiable_value", Dec),
            ("foreign_purchaser", Raw),
            ("land_value", Dec),
            ("foreign_owner", Raw),
            ("owner", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "dasp-tax",
        &[
            ("tax_free_component", Dec),
            ("taxed_element", Dec),
            ("untaxed_element", Dec),
            ("working_holiday_maker_contributions", Raw),
            ("unclaimed_money_rollover", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "super-withholding",
        &[
            ("benefit", Dec),
            ("interest_value", Dec),
            ("interest_tax_free_component", Dec),
            ("untaxed_element", Dec),
            ("recipient", Raw),
            ("payment_date", Raw),
            ("tfn_provided", Raw),
            ("foreign_resident", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "super-benefit-tax",
        &[
            ("benefit", Dec),
            ("interest_value", Dec),
            ("interest_tax_free_component", Dec),
            ("untaxed_element", Dec),
            ("recipient", Raw),
            ("payment_date", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "trade-in",
        &[
            ("cost", Dec),
            ("asset", Raw),
            ("years", Json),
            ("trade_in_allowance", Dec),
            ("trade_in_taxable", Raw),
            ("replacement_price", Dec),
            ("replacement_asset", Raw),
            ("replacement_creditable_acquisition", Raw),
            ("arms_length", Raw),
            ("involuntary_disposal", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "transfer-duty",
        &[
            ("jurisdiction", Raw),
            ("dutiable_value", Dec),
            ("buyer", Raw),
            ("residential", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "payroll-tax",
        &[
            ("jurisdiction", Raw),
            ("taxable_wages", Dec),
            ("australian_wages", Dec),
            ("group_member", Raw),
            ("employed_all_year", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "payroll-tax-group",
        &[
            ("jurisdiction", Raw),
            ("employer", Raw),
            ("persons", Json),
            ("employed_all_year", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "payroll-tax-monthly",
        &[
            ("jurisdiction", Raw),
            ("month", Raw),
            ("taxable_wages", Dec),
            ("interstate_wages", Dec),
            ("estimated_taxable_wages", Dec),
            ("estimated_interstate_wages", Dec),
            ("group_member", Raw),
            ("employed_all_year", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "land-tax",
        &[
            ("jurisdiction", Raw),
            ("taxable_value", Dec),
            ("trust_rates", Raw),
            ("foreign_owner", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "workers-compensation-premium",
        &[
            ("jurisdiction", Raw),
            ("wages", Dec),
            ("rate", Dec),
            ("group_member", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "motor-vehicle-duty",
        &[
            ("jurisdiction", Raw),
            ("vehicle_class", Raw),
            ("dutiable_value", Dec),
            ("duty_date", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "insurance-duty",
        &[
            ("jurisdiction", Raw),
            ("class", Raw),
            ("premium", Dec),
            ("effected_date", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "portable-lsl-levy",
        &[
            ("jurisdiction", Raw),
            ("scheme", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "wine-equalisation-tax",
        &[("dealings", Json), ("year", Raw), ("scope_confirmed", Raw)],
    ),
    (
        "gst-error-correction",
        cmd_args! {
            error_kind earlier_period_start earlier_return_due lodged
            (current_gst_turnover: Dec) (net_debit_errors: Dec) within_period_of_review
            compliance_activity commissioner_permits already_corrected
            reckless_or_intentional credit_ceased_under_division_93
            unrefundable_under_section_105_65 year scope_confirmed
        },
    ),
    (
        "gst-credit-time-limit",
        cmd_args! {
            (supply_value: Dec) return_due tax_invoice_held_from return_given
            assessment_date earlier_attributable_return_given section_29_10_5_election
            supplier_review_ended_without_invoice supplier_gst_accounted_for
            special_attribution section_93_10_exception year scope_confirmed
        },
    ),
    (
        "tourist-refund",
        &[
            ("departure_date", Raw),
            ("departing_by", Raw),
            ("crew_or_in_charge_in_employment", Raw),
            ("trs_port", Raw),
            ("accompanied_baggage", Raw),
            ("minutes_before_departure", Raw),
            ("verification_complied", Raw),
            ("acquired_by_traveller", Raw),
            ("supplier_registered", Raw),
            ("items", Json),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "vic-property-taxes",
        &[("tax", Raw), ("year", Raw), ("scope_confirmed", Raw)],
    ),
    (
        "fbt",
        &[
            ("type_one_value", Dec),
            ("type_two_value", Dec),
            ("year_ended", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "fbt-car-statutory",
        &[
            ("cost_price", Dec),
            ("later_accessories", Dec),
            ("one_third_reduction", Raw),
            ("days_available", Raw),
            ("employee_contribution", Dec),
            ("electric_car_exempt", Raw),
            ("year_ended", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "fbt-car-operating-cost",
        &[
            ("running_costs", Dec),
            ("lease_charges", Dec),
            ("depreciated_value", Dec),
            ("effective_life_years", Dec),
            ("days_held", Raw),
            ("business_use", Dec),
            ("employee_contribution", Dec),
            ("statutory_formula_taxable_value", Dec),
            ("electric_car_exempt", Raw),
            ("year_ended", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "fbt-instalment",
        &[
            ("quarter", Raw),
            ("year_ended", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "fbt-ev-exemption-check",
        &[
            ("vehicle", Raw),
            ("car", Raw),
            ("current_employee", Raw),
            ("first_held_and_used", Raw),
            ("first_retail_sale", Raw),
            ("luxury_car_tax_value", Dec),
            ("luxury_car_tax_on_other_supply", Raw),
            ("year_ended", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    ("fbt-loan", FBT_YEAR_ARGS),
    ("fbt-meal-entertainment", FBT_METHOD_ARGS),
    ("fbt-car-parking", FBT_METHOD_ARGS),
    ("fbt-debt-waiver", FBT_YEAR_ARGS),
    ("fbt-expense-payment", FBT_METHOD_ARGS),
    ("fbt-property", FBT_METHOD_ARGS),
    (
        "depreciation",
        &[
            ("cost", Dec),
            ("effective_life", Dec),
            ("days", Raw),
            ("taxable_use", Dec),
            ("method", Raw),
            ("scope_confirmed", Raw),
            ("year", Raw),
        ],
    ),
    (
        "depreciation-low-value-pool",
        &[
            ("previous_closing_pool_balance", Dec),
            ("low_cost_assets", Dec),
            ("low_value_assets", Dec),
            ("second_element_costs", Dec),
            ("termination_values", Dec),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "depreciation-small-business-pool",
        &[
            ("opening_pool_balance", Dec),
            ("additions", Dec),
            ("cost_additions", Dec),
            ("termination_values", Dec),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "capital-works",
        &[
            ("construction_expenditure", Dec),
            ("construction_start", Raw),
            ("four_percent_manner", Raw),
            ("days_used", Raw),
            ("taxable_use", Dec),
            ("undeducted_construction_expenditure", Dec),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "instant-asset-write-off",
        &[
            ("entity", Raw),
            ("acquired", Raw),
            ("first_used", Raw),
            ("cost", Dec),
            ("taxable_use", Dec),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "horticulture-shearing-withholding",
        PAYEE_ARGS.split_at(2).1,
    ),
    (
        "upward-variation-withholding",
        &[
            ("earnings", Dec),
            ("pay_period", Raw),
            ("scale", Raw),
            ("additional_amount", Dec),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "daily-casual-withholding",
        PAYEE_ARGS.split_at(9).0.split_at(2).1,
    ),
    (
        "no-abn-withholding",
        &[
            ("payment", Dec),
            ("gst_included", Dec),
            ("supply_total_excluding_gst", Dec),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    ("entertainer-withholding", PAYEE_ARGS.split_at(9).0),
    (
        "return-to-work-withholding",
        &[
            ("payment", Dec),
            ("tfn_quoted", Raw),
            ("foreign_resident", Raw),
            ("working_holiday_maker", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "annuity-withholding",
        &[
            ("payment", Dec),
            ("deductible_amount", Dec),
            ("instalments", Raw),
            ("pay_period", Raw),
            ("scale", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "voluntary-agreement-withholding",
        &[
            ("payment", Dec),
            ("gst_included", Dec),
            ("agreement_in_force", Raw),
            ("abn_quoted", Raw),
            ("agreement_applies_instalment_rate", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "rd-tax-offset",
        &[
            ("notional_deductions", Dec),
            ("rsp_crc_expenditure", Dec),
            ("aggregated_turnover", Dec),
            ("exempt_entity_controlled", Raw),
            ("base_rate_entity", Raw),
            ("total_expenses", Dec),
            ("recoupment_clawback", Dec),
            ("feedstock_revenue", Dec),
            ("feedstock_expenditure", Dec),
            ("present_year_base_rate_entity", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "esic",
        &[
            ("investor", Raw),
            ("affiliate_of_company", Raw),
            ("ess_interests", Raw),
            ("more_than_30_percent", Raw),
            ("amount_paid", Dec),
            ("non_cash_benefit", Dec),
            ("disclosure_exemption", Raw),
            ("incorporated_year", Raw),
            ("abr_registered_year", Raw),
            ("expenses_three_prior_years", Dec),
            ("total_expenses_previous_year", Dec),
            ("assessable_income_previous_year", Dec),
            ("accelerating_commercialisation_grant", Dec),
            ("rd_clawback_income", Dec),
            ("listed", Raw),
            ("foreign_company", Raw),
            ("innovation_items", Json),
            ("principles_test", Raw),
            ("other_offsets", Dec),
            ("carried_forward_offsets", Dec),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "quarterly-sg",
        &[
            ("ordinary_time_earnings", Dec),
            ("qualifying_contributions", Dec),
            ("year", Raw),
            ("quarter", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    ("payg-withholding", PAY_ARGS),
    (
        "payg-gross-up",
        &[
            ("net_pay", Dec),
            ("pay_period", Raw),
            ("scale", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    ("study-loan-withholding", PAY_ARGS),
    (
        "medicare-levy",
        &[
            ("taxable_income", Dec),
            ("section_9a_adjustment_applies", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "medicare-levy-surcharge",
        &[
            ("taxable_income", Dec),
            ("reportable_fringe_benefits", Dec),
            ("income_for_surcharge_purposes", Dec),
            ("days_without_cover", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    ("low-income-tax-offset", TAXABLE_INCOME_ARGS),
    (
        "seniors-pensioners-tax-offset",
        &[
            ("rebate_income", Dec),
            ("status", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "beneficiary-tax-offset",
        &[
            ("rebatable_benefit", Dec),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "invalid-carer-tax-offset",
        &[
            ("dependant", Raw),
            ("adjusted_taxable_income", Dec),
            ("dependant_adjusted_taxable_income", Dec),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "zone-tax-offset",
        &[
            ("area", Raw),
            ("days", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "net-medical-expenses-tax-offset",
        &[
            ("net_medical_expenses", Dec),
            ("adjusted_taxable_income", Dec),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "lump-sum-arrears-tax-offset",
        &[
            ("taxable_income", Dec),
            ("net_capital_gain", Dec),
            ("accrual_years", Json),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "division-293",
        &[
            ("division_293_income", Dec),
            ("low_tax_contributions", Dec),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "division-296",
        &[
            ("total_super_balance_end_of_year", Dec),
            ("total_super_earnings", Dec),
            ("child_recipient", Raw),
            ("structured_settlement_contribution", Raw),
            ("died_in_year", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "termination-payment",
        &[
            ("redundancy_payment", Dec),
            ("completed_years_of_service", Raw),
            ("excluded_payment", Dec),
            ("non_excluded_payment", Dec),
            ("other_taxable_payments", Dec),
            ("date_of_birth", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "etp-tax-free-component",
        &[
            ("payment", Dec),
            ("employment_start", Raw),
            ("termination_date", Raw),
            ("last_retirement_day", Raw),
            ("ill_health", Raw),
            ("medical_certification", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "unused-leave-payment",
        &[
            ("annual_leave", Dec),
            ("leave_loading", Dec),
            ("long_service_leave", Dec),
            ("leave_accrual_start", Raw),
            ("termination_reason", Raw),
            ("working_holiday_maker", Raw),
            ("earnings", Dec),
            ("pay_period", Raw),
            ("scale", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "schedule-5-method-a",
        &[
            ("earnings", Dec),
            ("additional_payment", Dec),
            ("pay_periods", Raw),
            ("pay_period", Raw),
            ("study_loan", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "schedule-5-method-b-i",
        &[
            ("earnings", Dec),
            ("back_payment_periods", Json),
            ("pay_period", Raw),
            ("scale", Raw),
            ("study_loan", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "schedule-5-method-b-ii",
        &[
            ("earnings", Dec),
            ("additional_payment", Dec),
            ("year_to_date_earnings", Dec),
            ("pay_periods_to_date", Raw),
            ("earlier_additional_payments", Dec),
            ("earlier_additional_withholding", Dec),
            ("pay_period", Raw),
            ("scale", Raw),
            ("study_loan", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "working-holiday-maker-withholding",
        &[
            ("payment", Dec),
            ("payments_before", Dec),
            ("employer_registered", Raw),
            ("tfn_quoted", Raw),
            ("pay_period", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "seniors-pensioners-withholding",
        &[
            ("earnings", Dec),
            ("pay_period", Raw),
            ("status", Raw),
            ("medicare_levy_exemption", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "study-loan-repayment",
        &[
            ("repayment_income", Dec),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "contribution-caps",
        &[
            ("total_super_balance", Dec),
            ("concessional_contributions", Dec),
            ("unused_concessional_cap", Dec),
            ("non_concessional_contributions", Dec),
            ("under_75_in_year", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "pension-minimum",
        &[
            ("account_balance", Dec),
            ("age", Raw),
            ("days", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    ("fbt-residual", FBT_METHOD_ARGS),
    ("fbt-housing", FBT_METHOD_ARGS),
    ("fbt-lafha", FBT_METHOD_ARGS),
    ("fbt-board", FBT_YEAR_ARGS),
    ("fbt-tax-exempt-body-entertainment", FBT_METHOD_ARGS),
    (
        "fbt-meal-entertainment-register",
        &[
            ("register_start", Raw),
            ("register_end", Raw),
            ("entries", Json),
            ("year_ended", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "aml-cdd-review",
        &[("question", Raw), ("year", Raw), ("scope_confirmed", Raw)],
    ),
    (
        "ppsr-timing",
        &[("question", Raw), ("year", Raw), ("scope_confirmed", Raw)],
    ),
    (
        "fbt-minor-benefit-check",
        &[
            ("category", Raw),
            ("notional_taxable_value", Dec),
            ("salary_sacrifice", Raw),
            ("frequency", Raw),
            ("similar_benefits_substantial", Raw),
            ("other_associated_benefits_substantial", Raw),
            ("valuation_difficult", Raw),
            ("unexpected_event", Raw),
            ("reward_for_services", Raw),
            ("year_ended", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "fhss",
        &[
            ("determination_date", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "fbt-entertainment-classifier",
        &[
            ("lines", Json),
            ("income_tax_exempt", Raw),
            ("year_ended", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "luxury-car-tax",
        &[("lines", Json), ("year", Raw), ("scope_confirmed", Raw)],
    ),
    (
        "ato-interest-penalties",
        &[("question", Raw), ("year", Raw), ("scope_confirmed", Raw)],
    ),
    (
        "transfer-balance",
        &[
            ("events", Json),
            ("to", Raw),
            ("previously_liable", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "excess-contributions",
        &[("question", Raw), ("year", Raw), ("scope_confirmed", Raw)],
    ),
    (
        "rental-property",
        &[
            ("ownership_share", Dec),
            ("acquired", Raw),
            ("disposed", Json),
            ("days_available", Raw),
            ("section_26_50_applies", Raw),
            ("income", Json),
            ("expenses", Json),
            ("rental_only_expenses", Json),
            ("loans", Json),
            ("borrowing_loans", Json),
            ("capital_works", Json),
            ("depreciating_assets", Json),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "residential-vacancy-fee",
        &[
            ("vacancy_year_start", Raw),
            ("held_full_vacancy_year", Raw),
            ("residentially_occupied_days", Raw),
            ("return_lodged_on_time", Raw),
            ("exemption", Raw),
            ("acquisition_basis", Raw),
            ("ownership", Raw),
            ("application_fee_waiver", Raw),
            ("vacancy_fee_waiver_or_remission", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "foreign-resident-withholding",
        &[
            ("payment", Raw),
            ("acquisition_date", Raw),
            ("asset", Raw),
            ("market_value", Dec),
            ("cost_base_first_element", Dec),
            ("option_payments", Dec),
            ("sale_price", Dec),
            ("vendors", Json),
            ("exclusion", Raw),
            ("class_variation_to_nil", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "non-resident-withholding",
        &[
            ("payment_type", Raw),
            ("payment", Dec),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "sb-cgt-concessions",
        &[
            ("entity", Raw),
            ("share_or_trust_interest", Raw),
            ("acquired", Raw),
            ("event_date", Raw),
            ("partnership_asset", Raw),
            ("passively_held", Raw),
            ("business", Raw),
            ("previous_year_turnover", Dec),
            ("year_before_turnover", Dec),
            ("likely_turnover", Dec),
            ("year_turnover", Dec),
            ("net_asset_value", Dec),
            ("active_days", Raw),
            ("business_ceased", Raw),
            ("date_of_birth", Raw),
            ("retirement", Raw),
            ("permanently_incapacitated", Raw),
            ("last_rollover_event", Raw),
            ("earnout_latest_due", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "small-business-income-offset",
        &[
            ("taxable_income", Dec),
            ("basic_income_tax_liability", Dec),
            ("offsets_applied_first", Dec),
            ("net_small_business_income", Dec),
            ("shares", Json),
            ("prescribed_person", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "trading-stock",
        &[
            ("entity", Raw),
            ("opening_value", Dec),
            ("items", Json),
            ("estimated_closing_value", Dec),
            ("simplified_choice", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "prepayments",
        &[
            ("taxpayer", Raw),
            ("individual", Raw),
            ("business_expenditure", Raw),
            ("chose_82kzmd", Raw),
            ("expenditure", Dec),
            ("incurred", Raw),
            ("service_start", Raw),
            ("service_end", Raw),
            ("agreement_date", Raw),
            ("exclusion", Raw),
            ("tax_shelter", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "non-commercial-losses",
        &[
            ("activity", Raw),
            ("assessable_income", Dec),
            ("deductions", Dec),
            ("brought_forward", Dec),
            ("part_year", Raw),
            ("earlier_years", Json),
            ("real_property_value", Dec),
            ("other_assets_value", Dec),
            ("taxable_income", Dec),
            ("business_losses", Dec),
            ("assessable_fhss_released_amount", Dec),
            ("reportable_fringe_benefits", Dec),
            ("reportable_super_contributions", Dec),
            ("total_net_investment_loss", Dec),
            ("net_exempt_income", Dec),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "first-home-owner-grant",
        &[
            ("jurisdiction", Raw),
            ("contract_date", Raw),
            ("home", Raw),
            ("total_value", Dec),
            ("facts", Json),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "help-to-buy",
        &[
            ("area", Raw),
            ("property", Raw),
            ("purchase_price", Dec),
            ("agreed_percentage", Dec),
            ("deposit", Dec),
            ("lender_valuation", Dec),
            ("applicants", Raw),
            ("taxable_income", Dec),
            ("application_date", Raw),
            ("facts", Json),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "help-to-buy-review",
        &[
            ("applicants", Raw),
            ("taxable_income", Dec),
            ("previous_taxable_income", Dec),
            ("share_percentage", Dec),
            ("property_value", Dec),
            ("capacity_to_repay", Raw),
            ("repayment_triggers_lmi", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "home-guarantee",
        &[
            ("stream", Raw),
            ("area", Raw),
            ("issue_date", Raw),
            ("property_value", Dec),
            ("loan_amount", Dec),
            ("borrowers", Raw),
            ("facts", Json),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    ("age-pension", PENSION_ARGS),
    (
        "ftb-part-a",
        &[
            ("children_under_13", Raw),
            ("children_13_plus", Raw),
            ("adjusted_taxable_income", Dec),
            ("income_support", Raw),
            ("energy_supplement", Raw),
            ("facts", Json),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "ftb-part-b",
        &[
            ("relationship", Raw),
            ("youngest_child_age", Raw),
            ("adjusted_taxable_income", Dec),
            ("partner_adjusted_taxable_income", Dec),
            ("income_support", Raw),
            ("grandparent", Raw),
            ("energy_supplement", Raw),
            ("facts", Json),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "rent-assistance",
        &[
            ("date", Raw),
            ("situation", Raw),
            ("fortnightly_rent", Dec),
            ("facts", Json),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "jobseeker-payment",
        &[
            ("date", Raw),
            ("situation", Raw),
            ("pharmaceutical_allowance", Raw),
            ("ordinary_income", Dec),
            ("partner", Raw),
            ("partner_income", Dec),
            ("facts", Json),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    ("disability-support-pension", PENSION_ARGS),
    ("carer-payment", PENSION_ARGS),
    (
        "salary-dividend",
        &[
            ("profit", Dec),
            ("base_rate_entity", Raw),
            ("salary", Dec),
            ("other_taxable_income", Dec),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "sole-trader-set-aside",
        &[
            ("business_income", Dec),
            ("business_expenses", Dec),
            ("wages", Dec),
            ("other_deductions", Dec),
            ("personal_super_deducted", Dec),
            ("small_business_offset", Raw),
            ("study_loan", Raw),
            ("hospital_cover", Raw),
            ("gst_registered", Raw),
            ("gst_credits", Dec),
            ("invoice", Dec),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "salary-packaging",
        &[
            ("residency", Raw),
            ("employer", Raw),
            ("salary", Dec),
            ("type_two_benefits", Dec),
            ("type_one_benefits", Dec),
            ("meal_entertainment", Dec),
            ("meal_entertainment_type_one", Raw),
            ("study_loan", Raw),
            ("hospital_cover", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "novated-lease",
        &[
            ("residency", Raw),
            ("salary", Dec),
            ("study_loan", Raw),
            ("hospital_cover", Raw),
            ("car", Raw),
            ("first_used", Raw),
            ("commitment", Raw),
            ("first_sale_year", Raw),
            ("cost_price", Dec),
            ("other_lct_supply", Raw),
            ("lct_timing", Raw),
            ("one_third_reduction", Raw),
            ("days_available", Raw),
            ("costs_with_gst", Dec),
            ("costs_without_gst", Dec),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "psi-test",
        &[
            ("earner", Raw),
            ("mainly_personal_efforts", Raw),
            ("determination_in_force", Raw),
            ("payers", Json),
            ("agent", Raw),
            ("principal_work_by_others", Dec),
            ("apprentice", Raw),
            ("premises", Json),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "payg-instalment",
        &[("method", Raw), ("year", Raw), ("scope_confirmed", Raw)],
    ),
    (
        "pcg-2021-4",
        &[
            ("gateway_1", Raw),
            ("gateway_2", Raw),
            ("factor_3", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "smsf-member-allocation",
        &[
            ("accounts", Json),
            ("net_earnings", Dec),
            ("income_tax", Dec),
            ("allocation_method", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "smsf-tax",
        &[
            ("complying_fund", Raw),
            ("australian_superannuation_fund", Raw),
            ("assessable_contributions", Dec),
            ("no_tfn_contributions", Dec),
            ("net_non_arms_length_income", Dec),
            ("general_expense_non_arms_length_income", Dec),
            ("segregated_pension_income", Dec),
            ("unsegregated_income", Dec),
            ("segregated_non_current_income", Dec),
            ("exempt_proportion", Dec),
            ("disregarded_small_fund_assets", Raw),
            ("deductions", Dec),
            ("contribution_deductions", Dec),
            ("non_refundable_offsets", Dec),
            ("carry_forward_offsets", Dec),
            ("refundable_offsets", Dec),
            ("eligible_credits", Dec),
            ("payg_instalments", Dec),
            ("interest_charge", Dec),
            ("newly_registered", Raw),
            ("wound_up", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "notice-period",
        &[
            ("notice_date", Raw),
            ("service_start", Raw),
            ("excluded_days", Raw),
            ("date_of_birth", Raw),
            ("exclusion", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "work-expenses",
        &[
            ("method", Raw),
            ("reimbursed", Raw),
            ("allowance_received", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "private-health-insurance-rebate",
        &[
            ("income_for_surcharge_purposes", Dec),
            ("lines", Json),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "residency-tests",
        &[
            ("resides", Raw),
            ("domicile_in_australia", Raw),
            ("permanent_place_of_abode_outside", Raw),
            ("presence", Json),
            ("usual_place_of_abode_outside", Raw),
            ("intends_to_take_up_residence", Raw),
            ("commonwealth_super", Raw),
            ("resident_elsewhere", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "lodgment-required",
        &[
            ("residency", Json),
            ("taxable_income", Dec),
            ("dividends_and_franking_credits", Dec),
            ("under_18", Json),
            ("triggers", Json),
            ("study_loan", Json),
            ("working_holiday_maker", Json),
            ("listed_payment", Json),
            ("sapto", Json),
            ("child_support_parent", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "gst-creditable-purpose-change",
        &[
            ("gst_exclusive_value", Dec),
            ("relates_to_business_finance", Raw),
            ("full_input_tax_credit", Dec),
            ("intended_or_former_application", Dec),
            ("actual_application", Dec),
            ("application_basis", Raw),
            ("attributed_period_end", Raw),
            ("tax_period_months", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "gst-annual-apportionment",
        &[
            ("small_business_entity", Raw),
            ("carries_on_business", Raw),
            ("instalment_election", Raw),
            ("annual_tax_period_election", Raw),
            ("election_made", Raw),
            ("gst_on_acquisition", Dec),
            ("creditable_purpose", Dec),
            ("car", Raw),
            ("reduced_credit_acquisition", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "gst-financial-acquisitions-threshold",
        &[
            ("current_financial_credits", Dec),
            ("current_total_credits", Dec),
            ("future_financial_credits", Dec),
            ("future_total_credits", Dec),
            ("gst_group", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "gst-going-concern",
        &[
            ("for_consideration", Raw),
            ("recipient_registration", Raw),
            ("written_agreement", Raw),
            ("all_things_necessary", Raw),
            ("carried_on_until_supply", Raw),
            ("farm_land", Raw),
            ("part_outside_arrangement", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "gst-second-hand-goods",
        &[
            ("consideration", Dec),
            ("acquired_for_sale_or_exchange", Raw),
            ("animals_or_plants", Raw),
            ("supply_to_you", Raw),
            ("imported", Raw),
            ("by_way_of_hire", Raw),
            ("resupply_taxable", Raw),
            ("divided_for_resupply", Raw),
            ("valuable_metal", Raw),
            ("leased_before_sale", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "gst-bad-debt",
        &[
            ("party", Raw),
            ("event", Raw),
            ("amount", Dec),
            ("taxable_or_creditable", Raw),
            ("cash_basis", Raw),
            ("special_rule", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "deferred-revenue",
        &[
            ("contract_amount", Dec),
            ("start", Raw),
            ("end", Raw),
            ("pattern", Raw),
            ("period_ends", Json),
            ("billed", Json),
            ("received", Json),
            ("variable_consideration", Raw),
            ("significant_financing_component", Raw),
            ("estimate_changed", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "wip-lockup",
        &[
            ("entries", Json),
            ("as_at", Raw),
            ("fee_revenue", Dec),
            ("receivables", Dec),
            ("billings", Dec),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "break-even",
        cmd_args! { (fixed_costs: Dec) (price: Dec) (variable_cost: Dec) year scope_confirmed },
    ),
    (
        "cash-forecast",
        cmd_args! { (opening: Dec) (buffer: Dec) (weeks: Json) year scope_confirmed },
    ),
    (
        "hourly-rate",
        cmd_args! {
            (annual_costs: Dec) (target_profit: Dec) (billable_hours: Dec) year scope_confirmed
        },
    ),
    (
        "fixed-fee",
        cmd_args! {
            (hours: Dec) (rate: Dec) (margin_percent: Dec) round_to add_gst instalments
            year scope_confirmed
        },
    ),
    (
        "staff-cost",
        cmd_args! { (wages: Dec) (other_costs: Dec) year scope_confirmed },
    ),
    (
        "super-projection",
        &[
            ("age", Raw),
            ("balance", Dec),
            ("salary", Dec),
            ("employer_rate", Dec),
            ("salary_sacrifice", Dec),
            ("after_tax_contributions", Dec),
            ("return_rate", Dec),
            ("percent_fee", Dec),
            ("admin_fee", Dec),
            ("insurance", Dec),
            ("wage_growth", Dec),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "objection-deadline",
        &[
            ("decision", Raw),
            ("notice_date", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "lessee-lease",
        &[
            ("payment", Dec),
            ("payments", Raw),
            ("frequency", Raw),
            ("timing", Raw),
            ("discount_rate", Dec),
            ("commencement", Raw),
            ("ownership_transfers", Raw),
            ("remeasurement", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "lease-remeasurement",
        &[
            ("payment", Dec),
            ("payments", Raw),
            ("frequency", Raw),
            ("timing", Raw),
            ("discount_rate", Dec),
            ("commencement", Raw),
            ("ownership_transfers", Raw),
            ("review_period", Raw),
            ("basis", Raw),
            ("floating_rate_or_modification", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "cpi-indexation",
        &[("mode", Raw), ("year", Raw), ("scope_confirmed", Raw)],
    ),
    (
        "impairment-test",
        &[
            ("cash_flows", Json),
            ("discount_rate", Dec),
            ("assets", Json),
            ("revalued", Raw),
            ("non_controlling_interest", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "consolidation-eliminations",
        &[
            ("parent", Json),
            ("subsidiaries", Json),
            ("intra_group_balances", Json),
            ("intra_group_transactions", Json),
            ("unrealised_profits", Json),
            ("tax_rate", Dec),
            ("acquired_in_period", Raw),
            ("fair_value_adjustments", Raw),
            ("previously_held_interest", Raw),
            ("ownership_changed", Raw),
            ("intra_group_dividends", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "tofa-accruals",
        &[
            ("start", Raw),
            ("end", Raw),
            ("interval_months", Raw),
            ("financial_benefits", Json),
            ("method", Raw),
            ("approximation_confirmed", Raw),
            ("accruals_chosen", Raw),
            ("entity_type", Raw),
            ("qualifying_security", Raw),
            ("threshold_failed_earlier", Raw),
            ("division_230_election", Raw),
            ("elections", Json),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "thin-capitalisation",
        &[
            ("test", Raw),
            ("entity_class", Raw),
            ("plantation_forestry_entity", Raw),
            ("special_purpose_entity", Raw),
            ("outward_investor_only", Raw),
            ("associate_inclusive_debt_deductions", Dec),
            ("debt_deductions", Json),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "debt-forgiveness",
        &[
            ("debts", Json),
            ("tax_losses", Json),
            ("net_capital_losses", Json),
            ("expenditures", Json),
            ("cost_bases", Json),
            ("partnership", Raw),
            ("attributable_income", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "leave-provisions",
        &[
            ("lines", Json),
            ("defined_benefit_plan", Raw),
            ("plan_assets", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "long-service-leave",
        &[
            ("jurisdiction", Raw),
            ("start", Raw),
            ("end", Raw),
            ("excluded_days", Raw),
            ("leave_taken", Dec),
            ("status", Raw),
            ("weekly_pay", Dec),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "deferred-tax",
        &[
            ("items", Json),
            ("unused_tax_losses", Dec),
            ("opening_unused_tax_losses", Dec),
            ("unrecognised_deductible", Dec),
            ("opening_unrecognised_deductible", Dec),
            ("unrecognised_used", Dec),
            ("accounting_profit", Dec),
            ("non_deductible_expenses", Dec),
            ("non_assessable_income", Dec),
            ("taxable_income", Dec),
            ("tax_offsets", Dec),
            ("base_rate_entity", Raw),
            ("expected_rate", Raw),
            ("opening_expected_rate", Raw),
            ("business_combination", Raw),
            ("uncertain_tax_treatment", Raw),
            ("tax_consolidated_group", Raw),
            ("outside_profit_or_loss", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "book-to-tax",
        &[
            ("accounting_profit", Dec),
            ("adjustments", Json),
            ("net_exempt_income", Dec),
            ("opening_tax_losses", Dec),
            ("tax_losses_deducted", Dec),
            ("loss_carry_back", Raw),
            ("excess_franking_offsets", Raw),
            ("subdivision_165_b", Raw),
            ("tax_consolidated_group", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "foreign-income-conversion",
        &[("items", Json), ("year", Raw), ("scope_confirmed", Raw)],
    ),
    (
        "foreign-income-tax-offset",
        &[
            ("foreign_tax_paid", Dec),
            ("nane_foreign_tax", Dec),
            ("limit_method", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "income-tests",
        &[
            ("taxable_income", Dec),
            ("assessable_fhss_released_amount", Dec),
            ("family_trust_distribution_amounts", Dec),
            ("reportable_fringe_benefits_section_57a", Dec),
            ("reportable_fringe_benefits_other", Dec),
            ("reportable_employer_super_contributions", Dec),
            ("deductible_personal_super_contributions", Dec),
            ("excess_concessional_contributions", Dec),
            ("net_financial_investment_loss", Dec),
            ("net_rental_property_loss", Dec),
            ("tax_free_government_pensions", Dec),
            ("target_foreign_income", Dec),
            ("exempt_foreign_employment_income", Dec),
            ("child_support_paid", Dec),
            ("assessable_income", Dec),
            ("business_deductions", Dec),
            ("residency", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "ess-discount",
        &[
            ("interests", Json),
            ("income_test", Json),
            ("foreign_employment", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "government-super-amounts",
        &[
            ("taxable_income", Dec),
            ("assessable_fhss_released_amount", Dec),
            ("family_trust_distribution_amounts", Dec),
            ("reportable_fringe_benefits_section_57a", Dec),
            ("reportable_fringe_benefits_other", Dec),
            ("reportable_employer_super_contributions", Dec),
            ("deductible_personal_super_contributions", Dec),
            ("excess_concessional_contributions", Dec),
            ("net_financial_investment_loss", Dec),
            ("net_rental_property_loss", Dec),
            ("tax_free_government_pensions", Dec),
            ("target_foreign_income", Dec),
            ("exempt_foreign_employment_income", Dec),
            ("child_support_paid", Dec),
            ("assessable_income", Dec),
            ("business_deductions", Dec),
            ("residency", Raw),
            ("eligible_income", Dec),
            ("personal_contributions", Dec),
            ("concessional_contributions", Dec),
            ("return_lodged", Raw),
            ("under_71", Raw),
            ("temporary_visa_held", Raw),
            ("non_concessional_within_cap", Raw),
            ("total_super_balance_below_cap", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
    (
        "minors-income",
        &[
            ("taxable_income", Dec),
            ("residency", Raw),
            ("under_18_on_30_june", Raw),
            ("excepted_person", Raw),
            ("excepted_income", Json),
            ("trust_shares", Json),
            ("other_assessable_income", Dec),
            ("deductions_exclusive", Dec),
            ("deductions_related", Dec),
            ("apportionable_deductions", Dec),
            ("special_income_component", Raw),
            ("year", Raw),
            ("scope_confirmed", Raw),
        ],
    ),
];

#[cfg(feature = "full")]
const LICENCE_NOTICE: &str = "\n\
    Copyright 2026 Ryan Duguid. No warranty.\n\
    AGPL-3.0-or-later with additional terms (see NOTICE).\n\
    Licence: https://github.com/ryanduguid/australian-accounting/blob/main/packages/australian-tax-calculators/LICENSE\n";

/// Describe the JSON commands and the licence for this executable.
#[must_use]
#[cfg(feature = "full")]
pub fn cli_help() -> String {
    format!(
        "JSON stdin commands: {}\nAmounts are decimal strings. See README.md for schemas.\n{LICENCE_NOTICE}",
        commands().join(", ")
    )
}

#[cfg(feature = "full")]
pub fn commands() -> Vec<&'static str> {
    let mut out: Vec<&'static str> = COMMAND_ARGS.iter().map(|(c, _)| *c).collect();
    out.push("worksheet-catalogue");
    out.push("periods");
    out.push("derive");
    out.push("personal-tax-estimate");
    out.push("dgr-check");
    out.push("charity-check");
    out.push("fbt-return");
    out
}

/// The commands `derive` explains: each of their amounts is worked out in a step.
/// Every worksheet command is here except `payg-gross-up` and
/// `fbt-entertainment-classifier`. The gross pay of `payg-gross-up` is the
/// one whose own withholding leaves the net, found by searching
/// `payg-withholding`'s results, or `study-loan-withholding`'s for a payee with
/// a study loan: the withholding is worked on the gross, so no step can work
/// the gross out from the inputs and earlier steps alone. `derive` of that
/// command on its `gross_pay` shows that withholding. The classifier's amounts
/// are totals over lines whose shares a decision table sets, not a formula;
/// each line and class carries the authority for its row instead.
/// `thin-capitalisation`'s optional inputs: those of tax EBITDA, the group
/// ratio test, the assets threshold and the carry-forward.
#[cfg(feature = "full")]
const THIN_CAPITALISATION_OPTIONAL: [(&str, Kind); 50] = [
    ("interest_and_equivalent_income", Dec),
    ("taxable_income", Dec),
    ("franking_credits", Dec),
    ("associate_dividends", Dec),
    ("rd_notional_deductions", Dec),
    ("division_40_43_deductions", Dec),
    ("forestry_deductions", Dec),
    ("section_70_120_deductions", Dec),
    ("excess_tax_ebitda_amount", Dec),
    ("frt_disallowed_amounts", Json),
    ("gr_group_net_third_party_interest_expense", Dec),
    ("gr_group_net_profit", Dec),
    ("gr_group_adjusted_net_third_party_interest_expense", Dec),
    ("gr_group_depreciation_and_amortisation", Dec),
    ("gr_group_negative_member_ebitda", Json),
    ("average_australian_assets", Dec),
    ("average_total_assets", Dec),
    ("whole_year", Raw),
    ("inward_investment_vehicle", Raw),
    ("foreign_controlled_australian_entity", Raw),
    ("average_debt_capital", Dec),
    ("average_associate_entity_debt", Dec),
    ("average_pe_associate_entity_debt", Dec),
    ("average_controlled_foreign_entity_debt", Dec),
    ("average_borrowed_securities_amount", Dec),
    ("average_cost_free_debt_capital", Dec),
    ("average_assets", Dec),
    ("average_excluded_equity_interests", Dec),
    ("average_associate_entity_equity", Dec),
    ("average_controlled_foreign_entity_equity", Dec),
    ("average_non_debt_liabilities", Dec),
    ("average_zero_capital_amount", Dec),
    ("average_associate_entity_excess_amount", Dec),
    ("average_on_lent_amount", Dec),
    ("average_worldwide_debt", Dec),
    ("average_worldwide_equity", Dec),
    ("statement_worldwide_debt", Dec),
    ("statement_worldwide_equity", Dec),
    ("statement_worldwide_assets", Dec),
    ("statement_average_australian_assets", Dec),
    ("audited_consolidated_statements", Raw),
    ("average_adi_equity_capital", Dec),
    ("average_interest_free_pe_loans", Dec),
    ("average_risk_weighted_assets", Dec),
    ("average_tier_1_prudential_capital_deductions", Dec),
    ("worldwide_capital_risk_weighted_assets", Dec),
    (
        "worldwide_capital_tier_1_prudential_capital_deductions",
        Dec,
    ),
    ("group_average_tier_1_capital", Dec),
    ("group_average_risk_weighted_assets", Dec),
    ("arm_length_capital_amount", Dec),
];

#[cfg(feature = "full")]
const DERIVED: [&str; 114] = [
    "fbt",
    "fbt-car-statutory",
    "fbt-car-operating-cost",
    "fbt-loan",
    "fbt-meal-entertainment",
    "fbt-car-parking",
    "fbt-debt-waiver",
    "fbt-expense-payment",
    "fbt-property",
    "division-293",
    "pension-minimum",
    "payg-withholding",
    "schedule-5-method-a",
    "schedule-5-method-b-i",
    "schedule-5-method-b-ii",
    "termination-payment",
    "unused-leave-payment",
    "working-holiday-maker-withholding",
    "study-loan-withholding",
    "seniors-pensioners-withholding",
    "quarterly-sg",
    "borrowing-expenses",
    "borrowing-expenses-schedule",
    "resident-tax",
    "foreign-resident-tax",
    "low-income-tax-offset",
    "seniors-pensioners-tax-offset",
    "medicare-levy",
    "medicare-levy-surcharge",
    "division-296",
    "contribution-caps",
    "study-loan-repayment",
    "capital-gains",
    "main-residence",
    "fbt-residual",
    "fbt-housing",
    "fbt-lafha",
    "fbt-board",
    "fbt-tax-exempt-body-entertainment",
    "gst",
    "depreciation",
    "depreciation-low-value-pool",
    "depreciation-small-business-pool",
    "capital-works",
    "instant-asset-write-off",
    "deferred-tax",
    "leave-provisions",
    "thin-capitalisation",
    "debt-forgiveness",
    "horticulture-shearing-withholding",
    "upward-variation-withholding",
    "daily-casual-withholding",
    "no-abn-withholding",
    "entertainer-withholding",
    "return-to-work-withholding",
    "annuity-withholding",
    "voluntary-agreement-withholding",
    "rd-tax-offset",
    "esic",
    "hire-purchase-schedule",
    "chattel-mortgage-schedule",
    "loan-transactions",
    "lump-sum-arrears-tax-offset",
    "income-tests",
    "government-super-amounts",
    "smsf-tax",
    "business-capital-expenditure",
    "balancing-adjustment",
    "trade-in",
    "foreign-purchaser-surcharge",
    "dasp-tax",
    "super-benefit-tax",
    "super-withholding",
    "gst-margin-scheme",
    "transfer-duty",
    "etp-tax-free-component",
    "payroll-tax",
    "payroll-tax-group",
    "payroll-tax-monthly",
    "land-tax",
    "motor-vehicle-duty",
    "insurance-duty",
    "gst-food-retailer-sam",
    "portable-lsl-levy",
    "cgt-parcels",
    "work-expenses",
    "rental-property",
    "gst-creditable-purpose-change",
    "gst-annual-apportionment",
    "gst-financial-acquisitions-threshold",
    "gst-second-hand-goods",
    "gst-bad-debt",
    "tourist-refund",
    "cgt-cost-base-adjustments",
    "cgt-crypto",
    "foreign-income-tax-offset",
    "fbt-instalment",
    "vic-property-taxes",
    "defined-benefit-income-cap",
    "foreign-pension-upp",
    "super-crystallisation",
    "residential-vacancy-fee",
    "break-even",
    "hourly-rate",
    "fixed-fee",
    "staff-cost",
    "age-pension",
    "ftb-part-a",
    "book-to-tax",
    "ftb-part-b",
    "rent-assistance",
    "jobseeker-payment",
    "disability-support-pension",
    "carer-payment",
];

/// `derive`: `{"command", "input"}` gives the command's result with the step
/// behind each amount. A refused input gives the command's own refusal.
#[cfg(feature = "full")]
fn derive(v: &Value) -> Result<Value> {
    let mut keys = v.as_object().into_iter().flat_map(|o| o.keys());
    if let Some(key) = keys.find(|k| !matches!(k.as_str(), "command" | "input")) {
        return refusal(
            "input.field_unknown",
            format!("{key} is not an input of derive"),
        );
    }
    let Some(command) = v.get("command") else {
        return refusal("input.missing_field", "command is required");
    };
    let Some(command) = command.as_str().filter(|c| DERIVED.contains(c)) else {
        return refusal(
            "derivation.unsupported",
            format!("derive explains {}, not {command}", DERIVED.join(", ")),
        );
    };
    let Some(input) = v.get("input") else {
        return refusal("input.missing_field", "input is required");
    };
    let (result, steps) = engine::with_steps(|| evaluate_coded(command, input));
    let result = result?;
    Ok(serde_json::json!({
        "format": "australian-tax-calculators/derivation/1",
        "engine": result["engine"],
        "engine_version": result["engine_version"],
        "calculation": result["calculation"],
        "input": input,
        "steps": steps,
        "result": result,
    }))
}

/// A JSON value as the Python object the original received.
pub fn arg(value: &Value) -> Arg {
    match value {
        Value::Bool(b) => Arg::Bool(*b),
        Value::Number(n) => match n.as_i64() {
            Some(i) => Arg::Int(i),
            None if is_integer(&n.to_string()) => Arg::BigInt(n.to_string()),
            None => Arg::Other(py_repr(value)),
        },
        Value::String(s) => Arg::Text(s.clone()),
        other => Arg::Other(py_repr(other)),
    }
}

/// An integer token of any size, which `json.loads` makes an `int`.
fn is_integer(text: &str) -> bool {
    let digits = text.strip_prefix('-').unwrap_or(text);
    !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())
}

/// `repr()` of the Python object `json.loads` makes from `value`.
fn py_repr(value: &Value) -> String {
    match value {
        Value::Null => "None".into(),
        Value::Bool(true) => "True".into(),
        Value::Bool(false) => "False".into(),
        Value::Number(n) if is_integer(&n.to_string()) => {
            let text = n.to_string();
            // `int("-0")` is 0.
            if text.trim_start_matches('-').bytes().all(|b| b == b'0') {
                "0".into()
            } else {
                text
            }
        }
        // float(text): an overflowing literal such as 1e400 is infinity.
        Value::Number(n) => float_repr(n.to_string().parse().unwrap_or(f64::NAN)),
        Value::String(s) => crate::pytext::repr(s),
        Value::Array(items) => format!(
            "[{}]",
            items.iter().map(py_repr).collect::<Vec<_>>().join(", ")
        ),
        Value::Object(items) => format!(
            "{{{}}}",
            items
                .iter()
                .map(|(k, v)| format!("{}: {}", crate::pytext::repr(k), py_repr(v)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

/// `format!("{value:e}")`, but where two spellings are equally short, the one
/// CPython's `repr` prints: the nearer to `value`, an exact tie going to the even
/// digit. Rust's shortest formatting can break that tie upwards: `1 + 2**-17` is
/// `1.0000076293945312` in Python, not `…313`. `{:.Ne}` rounds exactly with ties
/// to even, so its spelling is used whenever it still reads back as `value`.
fn shortest_exp(value: f64) -> String {
    let shortest = format!("{value:e}");
    let (mantissa, _) = shortest.split_once('e').expect("exponent form");
    let precision = mantissa.bytes().filter(u8::is_ascii_digit).count() - 1;
    let nearest = format!("{value:.precision$e}");
    if nearest.parse::<f64>() == Ok(value) {
        nearest
    } else {
        shortest
    }
}

/// `repr(float)`: the shortest text that reads back as the same double.
fn float_repr(value: f64) -> String {
    if value.is_nan() {
        return "nan".into();
    }
    if value.is_infinite() {
        return if value > 0.0 { "inf" } else { "-inf" }.into();
    }
    let sci = shortest_exp(value);
    let (mantissa, exponent) = sci.split_once('e').expect("exponent form");
    let exponent: i32 = exponent.parse().expect("exponent digits");
    let (sign, mantissa) = match mantissa.strip_prefix('-') {
        Some(rest) => ("-", rest),
        None => ("", mantissa),
    };
    let digits: String = mantissa.chars().filter(|c| *c != '.').collect();
    let decpt = exponent + 1;
    if !(-4 < decpt && decpt <= 16) {
        let rest = &digits[1..];
        let dot = if rest.is_empty() {
            String::new()
        } else {
            format!(".{rest}")
        };
        let esign = if exponent < 0 { '-' } else { '+' };
        return format!(
            "{sign}{}{dot}e{esign}{:02}",
            &digits[..1],
            exponent.unsigned_abs()
        );
    }
    let body = if decpt <= 0 {
        format!("0.{}{digits}", "0".repeat((-decpt) as usize))
    } else if decpt as usize >= digits.len() {
        format!("{digits}{}.0", "0".repeat(decpt as usize - digits.len()))
    } else {
        format!(
            "{}.{}",
            &digits[..decpt as usize],
            &digits[decpt as usize..]
        )
    };
    format!("{sign}{body}")
}

/// `payg-withholding`'s optional inputs, which `upward-variation-withholding`
/// takes too: each is absent unless the payee's declarations call for it.
fn payg_option_args(v: &Value) -> Result<[Option<Arg>; 4]> {
    let offsets = match v.get("tax_offsets") {
        None => None,
        Some(_) => Some(argument(v, "tax_offsets", Dec)?),
    };
    let [foreign, children, extra] = [
        "foreign_resident",
        "medicare_adjustment_children",
        "extra_pay_withholding",
    ]
    .map(|key| v.get(key).map(arg));
    Ok([foreign, offsets, children, extra])
}

fn payg_options(o: &[Option<Arg>; 4]) -> engine::PaygOptions<'_> {
    engine::PaygOptions {
        foreign_resident: o[0].as_ref(),
        tax_offsets: o[1].as_ref(),
        medicare_adjustment_children: o[2].as_ref(),
        extra_pay_withholding: o[3].as_ref(),
    }
}

fn argument(v: &Value, key: &str, kind: Kind) -> Result<Arg> {
    let Some(value) = v.get(key) else {
        return refusal("input.missing_field", format!("{key} is required"));
    };
    match (kind, value) {
        (Dec, Value::String(text)) => {
            if text.len() > 8192 {
                return refusal(
                    "input.decimal_too_long",
                    format!("{key}: decimal input exceeds 8192 bytes"),
                );
            }
            Decimal::parse_input(text)
                .map(Arg::Decimal)
                .or_else(|s| refusal("input.decimal_unreadable", format!("decimal.{}", s.name())))
        }
        (Json, _) => Ok(Arg::Json(value.clone())),
        _ => Ok(arg(value)),
    }
}

/// The inputs `v` gives besides `params`, by name: a string as a decimal,
/// except `fbt-housing`'s `state`, and lists and a parking contribution
/// object as JSON for the worksheet to read.
#[cfg(feature = "full")]
fn benefit_inputs(v: &Value, params: &[(&str, Kind)]) -> Result<Vec<(String, Arg)>> {
    let named = v.as_object().into_iter().flatten();
    named
        .filter(|(key, _)| !params.iter().any(|(p, _)| p == key))
        .map(|(key, value)| {
            let given = match value {
                Value::String(_) if key != "state" => argument(v, key, Dec)?,
                Value::Object(_) if key == "employee_contribution" => Arg::Json(value.clone()),
                Value::Array(_) => Arg::Json(value.clone()),
                other => arg(other),
            };
            Ok((key.clone(), given))
        })
        .collect()
}

/// `resident-tax`'s optional inputs for a part-year resident.
#[cfg(feature = "full")]
const RESIDENT_PART_YEAR: [&str; 2] = ["part_year_residency_months", "eligible_pensioner"];

/// An optional argument: `None` when `key` is absent.
#[cfg(feature = "full")]
fn optional(v: &Value, key: &str, kind: Kind) -> Result<Option<Arg>> {
    v.get(key).map(|_| argument(v, key, kind)).transpose()
}

/// An optional decimal input, read as every command reads one.
#[cfg(feature = "full")]
pub(crate) fn optional_decimal(v: &Value, key: &str) -> Result<Option<Arg>> {
    optional(v, key, Dec)
}

/// `json.loads` refuses an integer token of more than 4,300 digits, as
/// `int(text)` does under Python's default limit.
fn int_limit(value: &Value) -> Result<()> {
    match value {
        Value::Number(n) => {
            let text = n.to_string();
            let digits = text.strip_prefix('-').unwrap_or(&text);
            if digits.len() > 4300 && digits.bytes().all(|b| b.is_ascii_digit()) {
                return refusal(
                    "input.integer_too_long",
                    format!(
                        "ValueError: Exceeds the limit (4300 digits) for integer string conversion: \
                         value has {} digits; use sys.set_int_max_str_digits() to increase the limit",
                        digits.len()
                    ),
                );
            }
            Ok(())
        }
        Value::Array(items) => items.iter().try_for_each(int_limit),
        Value::Object(items) => items.values().try_for_each(int_limit),
        _ => Ok(()),
    }
}

/// Whether `command` takes the input `key`, required or optional.
#[cfg(feature = "full")]
pub(crate) fn takes(command: &str, key: &str) -> bool {
    let kind = command.replace('-', "_");
    // The catalogue's required and optional inputs, which for the FBT benefit
    // worksheets are more than their positional parameters.
    let named = [
        crate::metadata::input_units(&kind),
        crate::metadata::optional_inputs(&kind),
    ];
    COMMAND_ARGS
        .iter()
        .any(|(c, params)| *c == command && params.iter().any(|(p, _)| *p == key))
        || named.iter().flatten().any(|(n, _)| *n == key)
}

/// The downsizer inputs of `contribution-caps`: all or none.
#[cfg(feature = "full")]
fn downsizer_inputs(v: &Value) -> Result<Option<[Arg; 10]>> {
    if !engine::DOWNSIZER_INPUTS.iter().any(|k| v.get(k).is_some()) {
        return Ok(None);
    }
    let kind = |key: &str| match key {
        "downsizer_contribution"
        | "downsizer_capital_proceeds"
        | "downsizer_earlier_own"
        | "downsizer_earlier_from_proceeds" => Dec,
        _ => Raw,
    };
    let given: Vec<Arg> = engine::DOWNSIZER_INPUTS
        .iter()
        .map(|key| argument(v, key, kind(key)))
        .collect::<Result<_>>()?;
    Ok(Some(given.try_into().expect("10 inputs")))
}

/// The `contribution-caps` inputs that work out the unused concessional cap
/// from each earlier year's contributions instead of taking it as a total.
#[cfg(feature = "full")]
const CARRY_FORWARD_INPUTS: [&str; 3] = [
    "earlier_concessional_contributions",
    "proposed_concessional_contribution",
    "defined_benefit_interest",
];

/// `contribution-caps` given a carry-forward input. It has no Python original
/// and a misspelt proposed contribution would be silently left out, so a
/// field it does not take is refused, as is the unused total beside the years.
#[cfg(feature = "full")]
fn contribution_caps_by_year(v: &Value) -> Result<Value> {
    let command = "contribution-caps";
    let mut keys = v.as_object().into_iter().flat_map(|o| o.keys());
    if let Some(key) = keys.find(|k| *k == "unused_concessional_cap" || !takes(command, k)) {
        return refusal(
            "input.field_unknown",
            format!("{key} is not an input of {command} when it works out the unused cap by year"),
        );
    }
    let (_, params) = COMMAND_ARGS
        .iter()
        .find(|(c, _)| *c == command)
        .expect("listed command");
    let a: Vec<Arg> = params
        .iter()
        .filter(|(key, _)| *key != "unused_concessional_cap")
        .map(|(key, kind)| argument(v, key, *kind))
        .collect::<Result<_>>()?;
    let earlier = argument(v, "earlier_concessional_contributions", Json)?;
    let flag = argument(v, "defined_benefit_interest", Raw)?;
    let proposed = optional(v, "proposed_concessional_contribution", Dec)?;
    let date = optional(v, "determination_date", Raw)?;
    let transitional = optional(v, "july_2026_transitional_contributions", Dec)?;
    let given = downsizer_inputs(v)?;
    let downsizer = given.as_ref().map(|a| engine::DownsizerArgs {
        given: a.each_ref(),
    });
    let carry = engine::CarryForward {
        earlier_contributions: &earlier,
        proposed_contribution: proposed.as_ref(),
        defined_benefit_interest: &flag,
        determination_date: date.as_ref(),
        downsizer: downsizer.as_ref(),
        transitional_contributions: transitional.as_ref(),
    };
    engine::contribution_caps_by_year(&a[0], &a[1], &a[2], &a[3], carry, &a[4], &a[5])
        .or_else(|e| refusal(e.code(), e.to_string()))
}

/// Validate a JSON object for `payg-withholding` and run the worksheet
/// without linking the rest of the CLI's command dispatch.
pub fn evaluate_payg_withholding(v: &Value) -> Result<Value> {
    let Some(object) = v.as_object() else {
        return refusal("input.not_object", "input must be a JSON object");
    };
    int_limit(v)?;
    if let Some(key) = object.keys().find(|k| !takes_payg_withholding(k)) {
        return refusal(
            "input.field_unknown",
            format!("{key} is not an input of payg-withholding"),
        );
    }
    let a: Vec<Arg> = PAY_ARGS
        .iter()
        .map(|(key, kind)| argument(v, key, *kind))
        .collect::<Result<_>>()?;
    let o = payg_option_args(v)?;
    engine::payg_withholding(&a[0], &a[1], &a[2], &a[3], &a[4], &payg_options(&o))
        .or_else(|e| refusal(e.code(), e.to_string()))
}

fn takes_payg_withholding(key: &str) -> bool {
    PAY_ARGS.iter().any(|(p, _)| *p == key)
        || matches!(
            key,
            "foreign_resident"
                | "tax_offsets"
                | "medicare_adjustment_children"
                | "extra_pay_withholding"
        )
}

/// Run one JSON stdin command: the result value, or the refusal message.
#[cfg(feature = "full")]
pub fn evaluate(command: &str, v: &Value) -> std::result::Result<Value, String> {
    evaluate_coded(command, v).map_err(|refusal| refusal.message)
}

/// [`evaluate`], keeping each refusal's stable code beside its message.
#[cfg(feature = "full")]
#[expect(
    clippy::too_many_lines,
    reason = "cohesive public API dispatcher mapping inputs to calculation routines"
)]
pub fn evaluate_coded(command: &str, v: &Value) -> Result<Value> {
    if command == "payg-withholding" {
        return evaluate_payg_withholding(v);
    }
    if !v.is_object() {
        return refusal("input.not_object", "input must be a JSON object");
    }
    int_limit(v)?;
    match command {
        "worksheet-catalogue" => return Ok(engine::worksheet_catalogue()),
        "derive" => return derive(v),
        "personal-tax-estimate" => return crate::estimate::compose(v),
        "contribution-caps" if CARRY_FORWARD_INPUTS.iter().any(|k| v.get(k).is_some()) => {
            return contribution_caps_by_year(v);
        }
        "dgr-check" => return crate::dgr::check(v),
        "charity-check" => return crate::charity::check(v),
        "fbt-return" => return crate::fbt_return::compose(v),
        "periods" => {
            let kind = match v.get("kind") {
                None => return refusal("input.missing_field", "kind is required"),
                Some(Value::String(kind)) => kind.as_str(),
                Some(_) => return refusal("input.kind_invalid", "kind must be a string"),
            };
            // Python raised KeyError for a worksheet it does not have.
            if crate::metadata::supported_periods(kind).is_empty() {
                return refusal(
                    "worksheet.unknown",
                    format!("unknown worksheet {}", crate::pytext::repr(kind)),
                );
            }
            return Ok(engine::periods(kind));
        }
        _ => {}
    }
    // resident-tax keeps Python's lenience to unknown fields, but a near miss
    // of its part-year inputs would silently give the full-year threshold.
    if command == "resident-tax"
        && let Some(key) = v.as_object().into_iter().flat_map(|o| o.keys()).find(|k| {
            (k.contains("part_year") || k.contains("pensioner"))
                && !RESIDENT_PART_YEAR.contains(&k.as_str())
        })
    {
        return refusal(
            "input.field_unknown",
            format!("{key} is not an input of resident-tax"),
        );
    }
    let Some((_, params)) = COMMAND_ARGS.iter().find(|(c, _)| *c == command) else {
        return refusal("command.unknown", format!("unknown command {command}"));
    };
    // Division 296, the termination payment, unused leave, Medicare levy surcharge,
    // Schedule 5, 9 and 15, the seniors and pensioners and lump sum in arrears
    // tax offset worksheets have no
    // Python original whose lenience to keep, and a misspelt optional
    // depreciation, Medicare levy or PAYG withholding input would silently give
    // the start year's, a single person's or the result without it, so a field
    // one does not take, such as an opening balance, another method's input or
    // a TFN exemption, is refused rather than ignored.
    // The FBT benefit worksheets have no Python original either.
    if matches!(
        command,
        "division-296"
            | "depreciation"
            | "fuel-tax-credits"
            | "alcohol-excise"
            | "asic-fees"
            | "medicare-levy"
            | "medicare-levy-surcharge"
            | "payg-gross-up"
            | "termination-payment"
            | "etp-tax-free-component"
            | "unused-leave-payment"
            | "schedule-5-method-a"
            | "schedule-5-method-b-i"
            | "schedule-5-method-b-ii"
            | "working-holiday-maker-withholding"
            | "study-loan-withholding"
            | "foreign-resident-tax"
            | "seniors-pensioners-withholding"
            | "seniors-pensioners-tax-offset"
            | "lump-sum-arrears-tax-offset"
            | "beneficiary-tax-offset"
            | "invalid-carer-tax-offset"
            | "zone-tax-offset"
            | "net-medical-expenses-tax-offset"
            | "fbt-loan"
            | "fbt-meal-entertainment"
            | "fbt-car-parking"
            | "wine-equalisation-tax"
            | "gst-error-correction"
            | "gst-credit-time-limit"
            | "tourist-refund"
            | "vic-property-taxes"
            | "fbt-debt-waiver"
            | "fbt-expense-payment"
            | "fbt-property"
            | "fbt-residual"
            | "fbt-housing"
            | "fbt-lafha"
            | "fbt-board"
            | "fbt-tax-exempt-body-entertainment"
            | "fbt-entertainment-classifier"
            | "fbt-meal-entertainment-register"
            | "fbt-minor-benefit-check"
            | "fhss"
            | "aml-cdd-review"
            | "ppsr-timing"
            | "hire-purchase-schedule"
            | "chattel-mortgage-schedule"
            | "loan-transactions"
            | "borrowing-expenses-schedule"
            | "income-tests"
            | "luxury-car-tax"
            | "sb-cgt-concessions"
            | "work-expenses"
            | "notice-period"
            | "ato-interest-penalties"
            | "transfer-balance"
            | "excess-contributions"
            | "private-health-insurance-rebate"
            | "depreciation-low-value-pool"
            | "depreciation-small-business-pool"
            | "capital-works"
            | "instant-asset-write-off"
            | "small-business-income-offset"
            | "trading-stock"
            | "prepayments"
            | "non-commercial-losses"
            | "first-home-owner-grant"
            | "help-to-buy"
            | "help-to-buy-review"
            | "home-guarantee"
            | "age-pension"
            | "ftb-part-a"
            | "ftb-part-b"
            | "rent-assistance"
            | "jobseeker-payment"
            | "disability-support-pension"
            | "carer-payment"
            | "psi-test"
            | "payg-instalment"
            | "pcg-2021-4"
            | "smsf-tax"
            | "smsf-member-allocation"
            | "ess-discount"
            | "government-super-amounts"
            | "rental-property"
            | "foreign-resident-withholding"
            | "non-resident-withholding"
            | "residential-vacancy-fee"
            | "horticulture-shearing-withholding"
            | "upward-variation-withholding"
            | "daily-casual-withholding"
            | "no-abn-withholding"
            | "entertainer-withholding"
            | "return-to-work-withholding"
            | "annuity-withholding"
            | "voluntary-agreement-withholding"
            | "residency-tests"
            | "lodgment-required"
            | "rd-tax-offset"
            | "esic"
            | "gst-creditable-purpose-change"
            | "gst-annual-apportionment"
            | "gst-financial-acquisitions-threshold"
            | "gst-going-concern"
            | "gst-second-hand-goods"
            | "gst-bad-debt"
            | "deferred-tax"
            | "book-to-tax"
            | "leave-provisions"
            | "deferred-revenue"
            | "wip-lockup"
            | "break-even"
            | "cash-forecast"
            | "hourly-rate"
            | "fixed-fee"
            | "staff-cost"
            | "super-projection"
            | "objection-deadline"
            | "lessee-lease"
            | "lease-remeasurement"
            | "cpi-indexation"
            | "impairment-test"
            | "consolidation-eliminations"
            | "tofa-accruals"
            | "thin-capitalisation"
            | "debt-forgiveness"
            | "long-service-leave"
            | "foreign-income-conversion"
            | "foreign-income-tax-offset"
            | "minors-income"
            | "business-capital-expenditure"
            | "balancing-adjustment"
            | "trade-in"
            | "fbt-ev-exemption-check"
            | "fbt-instalment"
            | "foreign-purchaser-surcharge"
            | "dasp-tax"
            | "super-benefit-tax"
            | "transfer-duty"
            | "super-withholding"
            | "payroll-tax"
            | "payroll-tax-group"
            | "payroll-tax-monthly"
            | "land-tax"
            | "workers-compensation-premium"
            | "motor-vehicle-duty"
            | "insurance-duty"
            | "gst-food-retailer-sam"
            | "portable-lsl-levy"
            | "gst-margin-scheme"
            | "franking-account"
            | "cgt-parcels"
            | "cgt-cost-base-adjustments"
            | "cgt-crypto"
            | "cgt-rollover"
            | "help-indexation"
            | "defined-benefit-income-cap"
            | "foreign-pension-upp"
            | "scholarship-exemption"
            | "super-crystallisation"
            | "endorsement-review"
            | "salary-dividend"
            | "sole-trader-set-aside"
            | "salary-packaging"
            | "novated-lease"
    ) && let Some(key) = v
        .as_object()
        .into_iter()
        .flat_map(|o| o.keys())
        .find(|k| !takes(command, k))
    {
        return refusal(
            "input.field_unknown",
            format!("{key} is not an input of {command}"),
        );
    }
    let skip_debit_dec = command == "gst-error-correction"
        && v.get("error_kind").and_then(Value::as_str) == Some("credit");
    let a: Vec<Arg> = params
        .iter()
        .map(|(key, kind)| {
            let kind =
                if skip_debit_dec && matches!(*key, "current_gst_turnover" | "net_debit_errors") {
                    Raw
                } else {
                    *kind
                };
            argument(v, key, kind)
        })
        .collect::<Result<_>>()?;
    // Optional: the study loan component's pay date, which selects the Schedule 8 coefficients.
    let pay_date = v.get("pay_date").map(arg);
    let result = match command {
        "gst" => engine::gst(&a[0], &a[1], &a[2], &a[3]),
        "fuel-tax-credits" => {
            // Optional: the simplified methods' small claimant statement and
            // tax period, and the return's day for the s 47-5(2) check.
            let small = optional(v, "small_claimant", Raw)?;
            let period = optional(v, "rate_at_period_end", Json)?;
            let returned = optional(v, "return_date", Raw)?;
            engine::fuel_tax_credits(&engine::FuelArgs {
                lines: &a[0],
                small_claimant: small.as_ref(),
                rate_at_period_end: period.as_ref(),
                return_date: returned.as_ref(),
                year: &a[1],
                scope_confirmed: &a[2],
            })
        }
        "alcohol-excise" => {
            // Optional: the remission facts, required or taken only with a
            // line marked remission.
            let used = optional(v, "remission_used_this_year", Dec)?;
            let from = optional(v, "manufacturer_from", Raw)?;
            let paid = optional(v, "duty_paid", Raw)?;
            engine::alcohol_excise(&engine::AlcoholExciseArgs {
                lines: &a[0],
                remission_used_this_year: used.as_ref(),
                manufacturer_from: from.as_ref(),
                duty_paid: paid.as_ref(),
                year: &a[1],
                scope_confirmed: &a[2],
            })
        }
        "asic-fees" => {
            // Optional: the dates, taken with a late fee only.
            let due = optional(v, "due_date", Raw)?;
            let received = optional(v, "received_date", Raw)?;
            engine::asic_fees(&engine::AsicFeesArgs {
                fee: &a[0],
                year: &a[1],
                scope_confirmed: &a[2],
                due_date: due.as_ref(),
                received_date: received.as_ref(),
            })
        }
        "resident-tax" => {
            // Optional: a part-year resident's months, with the eligible
            // pensioner test that can undo them.
            let [months, pensioner] = RESIDENT_PART_YEAR.map(|key| optional(v, key, Raw));
            let (months, pensioner) = (months?, pensioner?);
            engine::resident_tax_part_year(&a[0], &a[1], &a[2], months.as_ref(), pensioner.as_ref())
        }
        "foreign-resident-tax" => engine::foreign_resident_tax(&a[0], &a[1], &a[2]),
        "capital-gains" => engine::capital_gains(&a[0], &a[1], &a[2], &a[3], &a[4], &a[5]),
        "main-residence" => engine::main_residence(
            &a[0], &a[1], &a[2], &a[3], &a[4], &a[5], &a[6], &a[7], &a[8], &a[9], &a[10],
        ),
        "borrowing-expenses" => {
            let loan = engine::LoanDates {
                start: &a[3],
                term_end: &a[4],
                repaid_on: &a[5],
            };
            engine::borrowing_expenses(&a[0], &a[1], &a[2], loan, &a[6], &a[7], &a[8])
        }
        "borrowing-expenses-schedule" => {
            // Optional: the income-producing share of borrowing expenses on
            // loans not listed, by income year.
            let other = optional(v, "other_borrowing_expenses", Json)?;
            engine::borrowing_expenses_schedule(&a[0], other.as_ref(), &a[1], &a[2])
        }
        "hire-purchase-schedule" => {
            // Optional: the level regime's instalment, their number and
            // frequency, or segments in their place; a deposit, trade-in,
            // the days they were paid or credited, payout and GST facts.
            let [instalment, deposit, trade_in] =
                ["instalment", "deposit", "trade_in"].map(|key| optional(v, key, Dec));
            let [instalments, frequency, deposit_date, trade_in_date] =
                ["instalments", "frequency", "deposit_date", "trade_in_date"]
                    .map(|key| optional(v, key, Raw));
            let [segments, payout, gst] =
                ["segments", "payout", "gst"].map(|key| optional(v, key, Json));
            let (instalment, deposit, trade_in) = (instalment?, deposit?, trade_in?);
            let (instalments, frequency) = (instalments?, frequency?);
            let (deposit_date, trade_in_date) = (deposit_date?, trade_in_date?);
            let (segments, payout, gst) = (segments?, payout?, gst?);
            engine::hire_purchase_schedule(&engine::HirePurchaseArgs {
                amount_financed: &a[0],
                instalment: instalment.as_ref(),
                instalments: instalments.as_ref(),
                frequency: frequency.as_ref(),
                segments: segments.as_ref(),
                balloon: &a[1],
                timing: &a[2],
                start_date: &a[3],
                deposit: deposit.as_ref(),
                deposit_date: deposit_date.as_ref(),
                trade_in: trade_in.as_ref(),
                trade_in_date: trade_in_date.as_ref(),
                payout: payout.as_ref(),
                gst: gst.as_ref(),
                year: &a[4],
                scope_confirmed: &a[5],
            })
        }
        "chattel-mortgage-schedule" => {
            // Optional: the instalment or the annual rate (one of them), the
            // frequency, a deposit, trade-in, the days they were paid or
            // credited, GST facts, a substituted accounting period, fees,
            // stamp duty and the Division 40 cost.
            let [instalment, annual_rate, deposit, trade_in] =
                ["instalment", "annual_rate", "deposit", "trade_in"]
                    .map(|key| optional(v, key, Dec));
            let [frequency, deposit_date, trade_in_date] =
                ["frequency", "deposit_date", "trade_in_date"].map(|key| optional(v, key, Raw));
            let (frequency, deposit_date, trade_in_date) =
                (frequency?, deposit_date?, trade_in_date?);
            let gst = optional(v, "gst", Json)?;
            let period = optional(v, "substituted_accounting_period", Json)?;
            let [fees, stamp_duty, cost] =
                ["fees", "stamp_duty", "division_40_cost"].map(|key| optional(v, key, Json));
            let (instalment, annual_rate) = (instalment?, annual_rate?);
            let (deposit, trade_in) = (deposit?, trade_in?);
            let (fees, stamp_duty, cost) = (fees?, stamp_duty?, cost?);
            engine::chattel_mortgage_schedule(&engine::ChattelMortgageArgs {
                amount_financed: &a[0],
                instalment: instalment.as_ref(),
                annual_rate: annual_rate.as_ref(),
                instalments: &a[1],
                frequency: frequency.as_ref(),
                balloon: &a[2],
                timing: &a[3],
                start_date: &a[4],
                deposit: deposit.as_ref(),
                deposit_date: deposit_date.as_ref(),
                trade_in: trade_in.as_ref(),
                trade_in_date: trade_in_date.as_ref(),
                gst: gst.as_ref(),
                substituted_accounting_period: period.as_ref(),
                fees: fees.as_ref(),
                stamp_duty: stamp_duty.as_ref(),
                division_40_cost: cost.as_ref(),
                year: &a[5],
                scope_confirmed: &a[6],
            })
        }
        "loan-transactions" => {
            // Optional: the dated rate changes.
            let rate_changes = optional(v, "rate_changes", Json)?;
            engine::loan_transactions(&engine::LoanTransactionsArgs {
                opening_balance: &a[0],
                annual_rate: &a[1],
                start_date: &a[2],
                end_date: &a[3],
                transactions: &a[4],
                rate_changes: rate_changes.as_ref(),
                year: &a[5],
                scope_confirmed: &a[6],
            })
        }
        "business-capital-expenditure" => engine::business_capital_expenditure(&a[0], &a[1], &a[2]),
        "cgt-parcels" => engine::cgt_parcels(&engine::CgtParcelsArgs {
            entity: &a[0],
            identification: &a[1],
            parcels: &a[2],
            disposals: &a[3],
            other_discount_capital_gains: &a[4],
            other_capital_gains: &a[5],
            other_capital_losses: &a[6],
            prior_net_capital_losses: &a[7],
            year: &a[8],
            scope_confirmed: &a[9],
        }),
        "cgt-cost-base-adjustments" => {
            engine::cgt_cost_base_adjustments(&engine::CgtCostBaseArgs {
                entity: &a[0],
                parcels: &a[1],
                events: &a[2],
                year: &a[3],
                scope_confirmed: &a[4],
            })
        }
        "cgt-crypto" => engine::cgt_crypto(&engine::CgtParcelsArgs {
            entity: &a[0],
            identification: &a[1],
            parcels: &a[2],
            disposals: &a[3],
            other_discount_capital_gains: &a[4],
            other_capital_gains: &a[5],
            other_capital_losses: &a[6],
            prior_net_capital_losses: &a[7],
            year: &a[8],
            scope_confirmed: &a[9],
        }),
        "cgt-rollover" => engine::cgt_rollover(&engine::CgtRolloverArgs {
            rollover: &a[0],
            facts: &a[1],
            year: &a[2],
            scope_confirmed: &a[3],
        }),
        "help-indexation" => {
            // Optional: the balance (refused with its own code when absent),
            // the dated debts and repayments, and the other step amounts.
            let given = engine::HELP_INDEXATION_OPTIONAL
                .iter()
                .map(|key| {
                    let kind = match *key {
                        "earlier_debts" | "current_debts" | "voluntary_repayments" => Json,
                        "debts_already_reduced" => Raw,
                        _ => Dec,
                    };
                    optional(v, key, kind)
                })
                .collect::<Result<Vec<_>>>()?;
            engine::help_indexation(&engine::HelpIndexationArgs {
                location_preferred: &a[0],
                year: &a[1],
                scope_confirmed: &a[2],
                optional: std::array::from_fn(|i| given[i].as_ref()),
            })
        }
        "defined-benefit-income-cap" => {
            // Optional: the first day in the year the concessional treatment applied.
            let first_day = optional(v, "first_day", Raw)?;
            engine::defined_benefit_income_cap(&engine::DefinedBenefitIncomeCapArgs {
                tax_free_and_taxed: &a[0],
                untaxed: &a[1],
                other_defined_benefit_income: &a[2],
                first_day: first_day.as_ref(),
                year: &a[3],
                scope_confirmed: &a[4],
            })
        }
        "foreign-pension-upp" => {
            // Optional: the inputs of the formula method and the UK category.
            let given = engine::FOREIGN_PENSION_UPP_OPTIONAL
                .iter()
                .map(|key| {
                    let kind = match *key {
                        "undeducted_purchase_price"
                        | "residual_capital_value"
                        | "total_annuity_derived" => Dec,
                        "relevant_number" => Json,
                        _ => Raw,
                    };
                    optional(v, key, kind)
                })
                .collect::<Result<Vec<_>>>()?;
            engine::foreign_pension_upp(&engine::ForeignPensionUppArgs {
                method: &a[0],
                annuity_derived: &a[1],
                year: &a[2],
                scope_confirmed: &a[3],
                optional: std::array::from_fn(|i| given[i].as_ref()),
            })
        }
        "scholarship-exemption" => {
            engine::scholarship_exemption(&engine::ScholarshipExemptionArgs {
                payment_type: &a[0],
                full_time_student: &a[1],
                employment_condition: &a[2],
                labour_contract_condition: &a[3],
                principally_educational: &a[4],
                commonwealth_payment: &a[5],
                friendly_society_plan: &a[6],
                year: &a[7],
                scope_confirmed: &a[8],
            })
        }
        "super-crystallisation" => {
            engine::super_crystallisation(&engine::SuperCrystallisationArgs {
                eligible_service_start: &a[0],
                interest_value: &a[1],
                concessional_component: &a[2],
                post_june_1994_invalidity_component: &a[3],
                cgt_exempt_component: &a[4],
                undeducted_contributions: &a[5],
                untaxed_source: &a[6],
                income_stream_before_july_2007: &a[7],
                year: &a[8],
                scope_confirmed: &a[9],
            })
        }
        "endorsement-review" => engine::endorsement_review(&a[0], &a[1], &a[2], &a[3]),
        "balancing-adjustment" => {
            // Optional: a car's s 40-325 facts, or null; refused for any other asset.
            let car_limit = optional(v, "car_limit", Json)?;
            engine::balancing_adjustment(
                &a[0],
                &a[1],
                &a[2],
                &a[3],
                car_limit.as_ref(),
                &a[4],
                &a[5],
            )
        }
        "franking-account" => {
            // Optional: the income tax facts s 205-70 applies the offset to,
            // and a Commissioner's determination under s 205-70(6).
            let income_tax = optional(v, "income_tax", Json)?;
            let determination = optional(v, "commissioner_determination", Raw)?;
            engine::franking_year(&engine::FrankingArgs {
                private_company: &a[0],
                benchmark_rule_exempt: &a[1],
                corporate_tax_rate: &a[2],
                opening_balance: &a[3],
                rd_deferred_debit_brought_forward: &a[4],
                last_benchmark: &a[5],
                events: &a[6],
                distributions: &a[7],
                year: &a[8],
                scope_confirmed: &a[9],
                income_tax: income_tax.as_ref(),
                commissioner_determination: determination.as_ref(),
            })
        }
        "super-benefit-tax" | "super-withholding" => {
            // Optional: the facts only a member benefit, or only some, call
            // for; super-withholding takes the same.
            let given = engine::SUPER_BENEFIT_OPTIONAL.map(|key| {
                let kind = if key.ends_with("_used") { Dec } else { Raw };
                optional(v, key, kind)
            });
            let [a0, a1, a2, a3, a4, a5, a6] = given;
            let given = [a0?, a1?, a2?, a3?, a4?, a5?, a6?];
            let withholding = command == "super-withholding";
            let (year, scope) = if withholding { (8, 9) } else { (6, 7) };
            let base = engine::SuperBenefitTaxArgs {
                benefit: &a[0],
                interest_value: &a[1],
                interest_tax_free_component: &a[2],
                untaxed_element: &a[3],
                recipient: &a[4],
                payment_date: &a[5],
                year: &a[year],
                scope_confirmed: &a[scope],
                optional: given.each_ref().map(Option::as_ref),
            };
            if withholding {
                // Optional: the facts only an income stream payment takes.
                let [s0, s1, s2, s3] = engine::STREAM_OPTIONAL.map(|key| optional(v, key, Raw));
                let stream = [s0?, s1?, s2?, s3?];
                engine::super_withholding(&engine::SuperWithholdingArgs {
                    base,
                    tfn_provided: &a[6],
                    foreign_resident: &a[7],
                    stream: stream.each_ref().map(Option::as_ref),
                })
            } else {
                engine::super_benefit_tax(&base)
            }
        }
        "foreign-purchaser-surcharge" => {
            engine::foreign_purchaser_surcharge(&engine::ForeignPurchaserSurchargeArgs {
                jurisdiction: &a[0],
                property_use: &a[1],
                dutiable_value: &a[2],
                foreign_purchaser: &a[3],
                land_value: &a[4],
                foreign_owner: &a[5],
                owner: &a[6],
                year: &a[7],
                scope_confirmed: &a[8],
            })
        }
        "dasp-tax" => engine::dasp_tax(&engine::DaspTaxArgs {
            tax_free_component: &a[0],
            taxed_element: &a[1],
            untaxed_element: &a[2],
            working_holiday_maker_contributions: &a[3],
            unclaimed_money_rollover: &a[4],
            year: &a[5],
            scope_confirmed: &a[6],
        }),
        "wine-equalisation-tax" => {
            // Optional: the rebate facts, required with a dealing's
            // rebate_conditions.
            let earlier = optional(v, "rebate_claimed_earlier_in_year", Dec)?;
            let group = optional(v, "associated_producer", Raw)?;
            engine::wine_equalisation_tax(&engine::WetArgs {
                dealings: &a[0],
                rebate_claimed_earlier_in_year: earlier.as_ref(),
                associated_producer: group.as_ref(),
                year: &a[1],
                scope_confirmed: &a[2],
            })
        }
        "vic-property-taxes" => {
            // Optional: each tax's own facts, required for that tax only.
            let civ = optional(v, "capital_improved_value", Dec)?;
            let land = optional(v, "residential_land", Raw)?;
            let concession = optional(v, "new_residential_concession", Raw)?;
            let previous = optional(v, "liable_previous_tax_year", Raw)?;
            let before = optional(v, "liable_tax_year_before", Raw)?;
            let entry = optional(v, "entry_date", Raw)?;
            let parcels = optional(v, "parcels", Json)?;
            engine::vic_property_taxes(&engine::VicPropertyTaxesArgs {
                tax: &a[0],
                capital_improved_value: civ.as_ref(),
                residential_land: land.as_ref(),
                new_residential_concession: concession.as_ref(),
                liable_previous_tax_year: previous.as_ref(),
                liable_tax_year_before: before.as_ref(),
                entry_date: entry.as_ref(),
                parcels: parcels.as_ref(),
                year: &a[1],
                scope_confirmed: &a[2],
            })
        }
        "trade-in" => {
            // Optional: a car's s 40-325 facts, the traded-in asset's input
            // tax credits for a taxable trade-in, a passenger car's luxury car
            // tax and a creditable acquisition's creditable purpose.
            let given = |key| optional(v, key, if key == "car_limit" { Json } else { Dec });
            let [car_limit, adjusted, full, luxury, purpose] = [
                "car_limit",
                "adjusted_input_tax_credit",
                "full_input_tax_credit",
                "replacement_luxury_car_tax",
                "creditable_purpose",
            ]
            .map(given);
            let (car_limit, adjusted, full) = (car_limit?, adjusted?, full?);
            let (luxury, purpose) = (luxury?, purpose?);
            engine::trade_in(&engine::TradeInArgs {
                cost: &a[0],
                asset: &a[1],
                years: &a[2],
                car_limit: car_limit.as_ref(),
                trade_in_allowance: &a[3],
                trade_in_taxable: &a[4],
                adjusted_input_tax_credit: adjusted.as_ref(),
                full_input_tax_credit: full.as_ref(),
                replacement_price: &a[5],
                replacement_asset: &a[6],
                replacement_luxury_car_tax: luxury.as_ref(),
                replacement_creditable_acquisition: &a[7],
                creditable_purpose: purpose.as_ref(),
                arms_length: &a[8],
                involuntary_disposal: &a[9],
                year: &a[10],
                scope_confirmed: &a[11],
            })
        }
        "land-tax" => {
            // Optional: the separate surcharge value (nsw and tas) and
            // whether the land is in the Perth metropolitan region (wa).
            let separate = optional(v, "surcharge_value", Dec)?;
            let region = optional(v, "metropolitan_region", Raw)?;
            engine::land_tax(&engine::LandTaxArgs {
                jurisdiction: &a[0],
                taxable_value: &a[1],
                trust_rates: &a[2],
                foreign_owner: &a[3],
                surcharge_value: separate.as_ref(),
                metropolitan_region: region.as_ref(),
                year: &a[4],
                scope_confirmed: &a[5],
            })
        }
        "motor-vehicle-duty" => {
            // Optional: each jurisdiction's own facts, required there only.
            let engine_row = optional(v, "engine", Raw)?;
            let green = optional(v, "green_car", Raw)?;
            let primary = optional(v, "primary_producer", Raw)?;
            let category = optional(v, "emissions_category", Raw)?;
            let new = optional(v, "new_vehicle", Raw)?;
            let fleet = optional(v, "fleet_discount", Raw)?;
            let electric = optional(v, "electric", Raw)?;
            engine::motor_vehicle_duty(&engine::MotorVehicleDutyArgs {
                jurisdiction: &a[0],
                vehicle_class: &a[1],
                dutiable_value: &a[2],
                duty_date: &a[3],
                engine: engine_row.as_ref(),
                green_car: green.as_ref(),
                primary_producer: primary.as_ref(),
                emissions_category: category.as_ref(),
                new_vehicle: new.as_ref(),
                fleet_discount: fleet.as_ref(),
                electric: electric.as_ref(),
                year: &a[4],
                scope_confirmed: &a[5],
            })
        }
        "insurance-duty" => {
            // Optional: the Northern Territory's policy term and New South
            // Wales Type C's taken-out date, each required there only.
            let term = optional(v, "term_over_one_year", Raw)?;
            let taken_out = optional(v, "policy_taken_out", Raw)?;
            engine::insurance_duty(&engine::InsuranceDutyArgs {
                jurisdiction: &a[0],
                class: &a[1],
                premium: &a[2],
                effected_date: &a[3],
                term_over_one_year: term.as_ref(),
                policy_taken_out: taken_out.as_ref(),
                year: &a[4],
                scope_confirmed: &a[5],
            })
        }
        "payroll-tax" => {
            // Optional: whether a Victorian employer is a regional employer,
            // and the year's periodic returns for the annual reconciliation.
            let regional = optional(v, "regional_employer", Raw)?;
            let periodic_tax = optional(v, "periodic_tax", Dec)?;
            let periodic_levy = optional(v, "periodic_levy", Dec)?;
            let other_refunds = optional(v, "other_refunds", Dec)?;
            engine::payroll_tax(&engine::PayrollTaxArgs {
                jurisdiction: &a[0],
                taxable_wages: &a[1],
                australian_wages: &a[2],
                regional_employer: regional.as_ref(),
                group_member: &a[3],
                employed_all_year: &a[4],
                periodic_tax: periodic_tax.as_ref(),
                periodic_levy: periodic_levy.as_ref(),
                other_refunds: other_refunds.as_ref(),
                year: &a[5],
                scope_confirmed: &a[6],
            })
        }
        "payroll-tax-group" => {
            // Optional: each list of stated facts.
            let o = |key| optional(v, key, Json);
            let [related, employees, control, voting, exclusions, dges, order] = [
                "related_bodies_corporate",
                "common_employees",
                "controlling_interests",
                "voting_interests",
                "exclusions",
                "designated_group_employers",
                "excess_deduction_order",
            ]
            .map(o);
            engine::payroll_tax_group(&engine::PayrollTaxGroupArgs {
                jurisdiction: &a[0],
                employer: &a[1],
                persons: &a[2],
                related_bodies_corporate: related?.as_ref(),
                common_employees: employees?.as_ref(),
                controlling_interests: control?.as_ref(),
                voting_interests: voting?.as_ref(),
                exclusions: exclusions?.as_ref(),
                designated_group_employers: dges?.as_ref(),
                excess_deduction_order: order?.as_ref(),
                annual_calculation_allowed: optional(v, "annual_calculation_allowed", Raw)?
                    .as_ref(),
                employed_all_year: &a[3],
                year: &a[4],
                scope_confirmed: &a[5],
            })
        }
        "payroll-tax-monthly" => {
            // Optional: each jurisdiction's own facts.
            let o = |key, kind| optional(v, key, kind);
            engine::payroll_tax_monthly(&engine::PayrollTaxMonthlyArgs {
                jurisdiction: &a[0],
                month: &a[1],
                taxable_wages: &a[2],
                interstate_wages: &a[3],
                estimated_taxable_wages: &a[4],
                estimated_interstate_wages: &a[5],
                regional_employer: o("regional_employer", Raw)?.as_ref(),
                previous_interstate_wage_payer: o("previous_interstate_wage_payer", Raw)?.as_ref(),
                stated_deduction: o("stated_deduction", Dec)?.as_ref(),
                stated_primary_threshold: o("stated_primary_threshold", Dec)?.as_ref(),
                stated_additional_threshold: o("stated_additional_threshold", Dec)?.as_ref(),
                group_member: &a[6],
                employed_all_year: &a[7],
                year: &a[8],
                scope_confirmed: &a[9],
            })
        }
        "workers-compensation-premium" => {
            // Optional: apprentice and actual wages, and each scheme's own facts.
            let o = |key, kind| optional(v, key, kind);
            let [apprentice, actual, actual_apprentice, dust, reward, claims] = [
                "apprentice_wages",
                "actual_wages",
                "actual_apprentice_wages",
                "dust_diseases_rate",
                "safe_employer_reward",
                "claims_costs",
            ]
            .map(|key| o(key, Dec));
            let [employer, days, buy_out, start, first] = [
                "employer",
                "days_registered",
                "excess_buy_out",
                "policy_start",
                "new_employer",
            ]
            .map(|key| o(key, Raw));
            let [apprentice, actual, actual_apprentice, dust, reward, claims] = [
                apprentice?,
                actual?,
                actual_apprentice?,
                dust?,
                reward?,
                claims?,
            ];
            let [employer, days, buy_out, start, first] =
                [employer?, days?, buy_out?, start?, first?];
            engine::workers_compensation_premium(&engine::WorkersCompensationArgs {
                jurisdiction: &a[0],
                wages: &a[1],
                rate: &a[2],
                group_member: &a[3],
                apprentice_wages: apprentice.as_ref(),
                actual_wages: actual.as_ref(),
                actual_apprentice_wages: actual_apprentice.as_ref(),
                dust_diseases_rate: dust.as_ref(),
                safe_employer_reward: reward.as_ref(),
                employer: employer.as_ref(),
                days_registered: days.as_ref(),
                excess_buy_out: buy_out.as_ref(),
                policy_start: start.as_ref(),
                new_employer: first.as_ref(),
                claims_costs: claims.as_ref(),
                year: &a[4],
                scope_confirmed: &a[5],
            })
        }
        "gst-food-retailer-sam" => {
            // Optional: each method's own inputs, which the method reads or
            // refuses.
            let given = engine::GST_FOOD_RETAILER_SAM_OPTIONAL
                .iter()
                .filter_map(|key| {
                    let kind = match *key {
                        "retailer_type" | "stock_role" | "trading_started" | "method_started" => {
                            Raw
                        }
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
        }
        "transfer-duty" => engine::transfer_duty(&engine::TransferDutyArgs {
            jurisdiction: &a[0],
            dutiable_value: &a[1],
            buyer: &a[2],
            residential: &a[3],
            year: &a[4],
            scope_confirmed: &a[5],
        }),
        "portable-lsl-levy" => {
            let ordinary_wages = optional(v, "ordinary_wages", Dec)?;
            let paid_on_time = optional(v, "paid_on_time", Raw)?;
            let project_cost = optional(v, "project_cost", Dec)?;
            let partial_exemption = optional(v, "partial_exemption", Raw)?;
            let reporting_month = optional(v, "reporting_month", Raw)?;
            let branch = optional(v, "branch", Raw)?;
            let eligible_employee = optional(v, "eligible_employee", Raw)?;
            let base_rate_of_pay = optional(v, "base_rate_of_pay", Dec)?;
            let annual_salary_paid = optional(v, "annual_salary_paid", Dec)?;
            let casual_loading = optional(v, "casual_loading", Dec)?;
            let ordinary_rate_of_pay = optional(v, "ordinary_rate_of_pay", Dec)?;
            let salary_sacrificed = optional(v, "salary_sacrificed", Dec)?;
            let overtime_and_penalty_rates = optional(v, "overtime_and_penalty_rates", Dec)?;
            let allowances = optional(v, "allowances", Dec)?;
            let allowances_exclude_expense_reimbursements =
                optional(v, "allowances_exclude_expense_reimbursements", Raw)?;
            let bonuses = optional(v, "bonuses", Json)?;
            let instrument_specifies_loading = optional(v, "instrument_specifies_loading", Raw)?;
            let loading_quantifiable = optional(v, "loading_quantifiable", Raw)?;
            engine::portable_lsl_levy(&engine::PortableLslLevyArgs {
                jurisdiction: &a[0],
                scheme: &a[1],
                year: &a[2],
                scope_confirmed: &a[3],
                ordinary_wages: ordinary_wages.as_ref(),
                paid_on_time: paid_on_time.as_ref(),
                project_cost: project_cost.as_ref(),
                partial_exemption: partial_exemption.as_ref(),
                reporting_month: reporting_month.as_ref(),
                branch: branch.as_ref(),
                eligible_employee: eligible_employee.as_ref(),
                base_rate_of_pay: base_rate_of_pay.as_ref(),
                annual_salary_paid: annual_salary_paid.as_ref(),
                casual_loading: casual_loading.as_ref(),
                ordinary_rate_of_pay: ordinary_rate_of_pay.as_ref(),
                salary_sacrificed: salary_sacrificed.as_ref(),
                overtime_and_penalty_rates: overtime_and_penalty_rates.as_ref(),
                allowances: allowances.as_ref(),
                allowances_exclude_expense_reimbursements:
                    allowances_exclude_expense_reimbursements.as_ref(),
                bonuses: bonuses.as_ref(),
                instrument_specifies_loading: instrument_specifies_loading.as_ref(),
                loading_quantifiable: loading_quantifiable.as_ref(),
            })
        }
        "gst-margin-scheme" => {
            // Optional: each method's base, its valuation facts and a
            // subdivided lot's share.
            let [paid, unpaid, valuation, share, whole] = [
                "acquisition_consideration",
                "unpaid_acquisition_consideration",
                "approved_valuation",
                "subdivision_share",
                "subdivision_whole",
            ]
            .map(|key| optional(v, key, Dec));
            let [day, registered, government] = [
                "valuation_day",
                "registered_on_1_july_2000",
                "government_unimproved_on_1_july_2000",
            ]
            .map(|key| optional(v, key, Raw));
            let [improved, effective, applied, application, supply] = [
                "improved_on_1_july_2000",
                "registration_effective_day",
                "applied_for_registration",
                "registration_application_day",
                "supply_day",
            ]
            .map(|key| optional(v, key, Raw));
            let [paid, unpaid, valuation, share, whole] =
                [paid?, unpaid?, valuation?, share?, whole?];
            let [day, registered, government] = [day?, registered?, government?];
            engine::gst_margin_scheme(&engine::MarginSchemeArgs {
                interest: &a[0],
                agreement: &a[1],
                acquisition: &a[2],
                consideration: &a[3],
                method: &a[4],
                recipient_associate: &a[5],
                acquisition_consideration: paid.as_ref(),
                unpaid_acquisition_consideration: unpaid.as_ref(),
                approved_valuation: valuation.as_ref(),
                valuation_day: day.as_ref(),
                registered_on_1_july_2000: registered.as_ref(),
                government_unimproved_on_1_july_2000: government.as_ref(),
                improved_on_1_july_2000: improved?.as_ref(),
                registration_effective_day: effective?.as_ref(),
                applied_for_registration: applied?.as_ref(),
                registration_application_day: application?.as_ref(),
                supply_day: supply?.as_ref(),
                subdivision_share: share.as_ref(),
                subdivision_whole: whole.as_ref(),
                year: &a[6],
                scope_confirmed: &a[7],
            })
        }
        "fbt" => engine::fbt(&a[0], &a[1], &a[2], &a[3]),
        "fbt-car-statutory" => {
            engine::fbt_car_statutory(&a[0], &a[1], &a[2], &a[3], &a[4], &a[5], &a[6], &a[7])
        }
        "fbt-car-operating-cost" => engine::fbt_car_operating_cost(
            &a[0], &a[1], &a[2], &a[3], &a[4], &a[5], &a[6], &a[7], &a[8], &a[9], &a[10],
        ),
        "fbt-ev-exemption-check" => {
            // Optional: a plug-in hybrid's transitional facts.
            let [before, new, exempt] = [
                "commitment_before_1_april_2025",
                "new_commitment_from_1_april_2025",
                "exempt_benefit_before_1_april_2025",
            ]
            .map(|key| optional(v, key, Raw));
            let hybrid = [before?, new?, exempt?];
            engine::fbt_ev_exemption_check(&engine::EvExemptionArgs {
                vehicle: &a[0],
                car: &a[1],
                current_employee: &a[2],
                first_held_and_used: &a[3],
                first_retail_sale: &a[4],
                luxury_car_tax_value: &a[5],
                luxury_car_tax_on_other_supply: &a[6],
                hybrid: hybrid.each_ref().map(Option::as_ref),
                year_ended: &a[7],
                scope_confirmed: &a[8],
            })
        }
        "fbt-instalment" => {
            // Optional: F1, or the variation's facts.
            let given = engine::FBT_INSTALMENT_OPTIONAL.map(|key| {
                let kind = if key == "reason_code" { Raw } else { Dec };
                optional(v, key, kind)
            });
            let [a0, a1, a2, a3, a4] = given;
            let given = [a0?, a1?, a2?, a3?, a4?];
            engine::fbt_instalment(&engine::FbtInstalmentArgs {
                quarter: &a[0],
                year_ended: &a[1],
                scope_confirmed: &a[2],
                optional: given.each_ref().map(Option::as_ref),
            })
        }
        "fbt-loan" => engine::fbt_loan(&benefit_inputs(v, params)?, &a[0], &a[1]),
        "fbt-meal-entertainment" => {
            engine::fbt_meal_entertainment(&a[0], &benefit_inputs(v, params)?, &a[1], &a[2])
        }
        "fbt-meal-entertainment-register" => {
            // Optional: each earlier year's expenses, for the 20% rule in a
            // later year of the register's validity.
            let earlier = optional(v, "register_years_expenditure", Json)?;
            engine::fbt_meal_entertainment_register(
                &a[0],
                &a[1],
                &a[2],
                &a[3],
                &a[4],
                earlier.as_ref(),
            )
        }
        "fbt-car-parking" => {
            engine::fbt_car_parking(&a[0], &benefit_inputs(v, params)?, &a[1], &a[2])
        }
        "fbt-debt-waiver" => engine::fbt_debt_waiver(&benefit_inputs(v, params)?, &a[0], &a[1]),
        "fbt-expense-payment" => {
            engine::fbt_expense_payment(&a[0], &benefit_inputs(v, params)?, &a[1], &a[2])
        }
        "fbt-property" => engine::fbt_property(&a[0], &benefit_inputs(v, params)?, &a[1], &a[2]),
        "fbt-residual" => engine::fbt_residual(&a[0], &benefit_inputs(v, params)?, &a[1], &a[2]),
        "fbt-housing" => engine::fbt_housing(&a[0], &benefit_inputs(v, params)?, &a[1], &a[2]),
        "fbt-lafha" => engine::fbt_lafha(&a[0], &benefit_inputs(v, params)?, &a[1], &a[2]),
        "fbt-board" => engine::fbt_board(&benefit_inputs(v, params)?, &a[0], &a[1]),
        "fbt-tax-exempt-body-entertainment" => {
            let given = benefit_inputs(v, params)?;
            engine::fbt_tax_exempt_body_entertainment(&a[0], &given, &a[1], &a[2])
        }
        "aml-cdd-review" => {
            // The question's own inputs, by name: strings, booleans, integers and chain arrays.
            let named: Vec<(String, Arg)> = v
                .as_object()
                .into_iter()
                .flatten()
                .filter(|(key, _)| !params.iter().any(|(p, _)| p == key))
                .map(|(key, value)| {
                    let given = match value {
                        Value::Array(_) => Arg::Json(value.clone()),
                        other => arg(other),
                    };
                    (key.clone(), given)
                })
                .collect();
            engine::aml_cdd_review(&a[0], &a[1], &a[2], &named)
        }
        "ppsr-timing" => {
            // The question's own inputs, by name: times stay text, day lists JSON.
            let named: Vec<(String, Arg)> = v
                .as_object()
                .into_iter()
                .flatten()
                .filter(|(key, _)| !params.iter().any(|(p, _)| p == key))
                .map(|(key, value)| {
                    let given = match value {
                        Value::Array(_) => Arg::Json(value.clone()),
                        other => arg(other),
                    };
                    (key.clone(), given)
                })
                .collect();
            engine::ppsr_timing(&a[0], &a[1], &a[2], &named)
        }
        "fbt-minor-benefit-check" => {
            // Optional: the facts each category's exclusion needs.
            let [in_house, exception, fifty] =
                ["in_house", "tax_exempt_body_exception", "fifty_fifty_split"]
                    .map(|key| optional(v, key, Raw));
            let [in_house, exception, fifty] = [in_house?, exception?, fifty?];
            engine::fbt_minor_benefit_check(&engine::MinorBenefitArgs {
                category: &a[0],
                notional_taxable_value: &a[1],
                salary_sacrifice: &a[2],
                frequency: &a[3],
                similar_benefits_substantial: &a[4],
                other_associated_benefits_substantial: &a[5],
                valuation_difficult: &a[6],
                unexpected_event: &a[7],
                reward_for_services: &a[8],
                in_house: in_house.as_ref(),
                tax_exempt_body_exception: exception.as_ref(),
                fifty_fifty_split: fifty.as_ref(),
                year_ended: &a[9],
                scope_confirmed: &a[10],
            })
        }
        "fhss" => {
            let [contributions, requested, deductions, determination] = [
                "contributions",
                "determination_requested",
                "personal_deductions",
                "determination",
            ]
            .map(|key| {
                let kind = if key == "determination_requested" {
                    Raw
                } else {
                    Json
                };
                optional(v, key, kind)
            });
            let [contributions, requested, deductions, determination] =
                [contributions?, requested?, deductions?, determination?];
            let amount = optional(v, "amount_requested", Dec)?;
            let marginal = optional(v, "estimated_marginal_rate", Dec)?;
            let cannot = optional(v, "commissioner_cannot_estimate", Raw)?;
            engine::fhss(&engine::FhssArgs {
                determination_date: &a[0],
                year: &a[1],
                scope_confirmed: &a[2],
                contributions: contributions.as_ref(),
                determination_requested: requested.as_ref(),
                personal_deductions: deductions.as_ref(),
                determination: determination.as_ref(),
                amount_requested: amount.as_ref(),
                estimated_marginal_rate: marginal.as_ref(),
                commissioner_cannot_estimate: cannot.as_ref(),
            })
        }
        "fbt-entertainment-classifier" => {
            // Optional: the meal entertainment method, required only when a
            // line is meal entertainment, and the 12 week register's income
            // tax register percentage.
            let method = optional(v, "method", Raw)?;
            let register = optional(v, "income_tax_register_percentage", Dec)?;
            engine::fbt_entertainment_classifier(
                &a[0],
                &a[1],
                &a[2],
                &a[3],
                method.as_ref(),
                register.as_ref(),
            )
        }
        "depreciation" => {
            // Optional: present only for an income year after the asset's start time.
            let key = "opening_adjustable_value";
            let opening = match v.get(key) {
                None => None,
                Some(_) => Some(argument(v, key, Dec)?),
            };
            engine::depreciation(
                &a[0],
                &a[1],
                &a[2],
                &a[3],
                &a[4],
                &a[5],
                &a[6],
                opening.as_ref(),
            )
        }
        "depreciation-low-value-pool" => {
            engine::depreciation_low_value_pool(&a[0], &a[1], &a[2], &a[3], &a[4], &a[5], &a[6])
        }
        "depreciation-small-business-pool" => {
            engine::depreciation_small_business_pool(&a[0], &a[1], &a[2], &a[3], &a[4], &a[5])
        }
        "capital-works" => {
            engine::capital_works(&a[0], &a[1], &a[2], &a[3], &a[4], &a[5], &a[6], &a[7])
        }
        "instant-asset-write-off" => {
            engine::instant_asset_write_off(&a[0], &a[1], &a[2], &a[3], &a[4], &a[5], &a[6])
        }
        "horticulture-shearing-withholding" => engine::horticulture_shearing_withholding(
            &a[0], &a[1], &a[2], &a[3], &a[4], &a[5], &a[6], &a[7],
        ),
        "upward-variation-withholding" => {
            let o = payg_option_args(v)?;
            engine::upward_variation_withholding(
                &a[0],
                &a[1],
                &a[2],
                &a[3],
                &a[4],
                &a[5],
                &payg_options(&o),
            )
        }
        "daily-casual-withholding" => {
            // Optional: absent unless the payee claimed tax offsets.
            let offsets = optional(v, "tax_offsets", Dec)?;
            engine::daily_casual_withholding(
                &a[0],
                &a[1],
                &a[2],
                &a[3],
                &a[4],
                &a[5],
                &a[6],
                offsets.as_ref(),
            )
        }
        "no-abn-withholding" => engine::no_abn_withholding(&a[0], &a[1], &a[2], &a[3], &a[4]),
        "entertainer-withholding" => {
            // Optional: absent unless the performer claimed tax offsets.
            let offsets = optional(v, "tax_offsets", Dec)?;
            engine::entertainer_withholding(
                [&a[0], &a[1], &a[2]],
                &a[3],
                &a[4],
                &a[5],
                &a[6],
                &a[7],
                &a[8],
                offsets.as_ref(),
            )
        }
        "return-to-work-withholding" => {
            engine::return_to_work_withholding(&a[0], &a[1], &a[2], &a[3], &a[4], &a[5])
        }
        "annuity-withholding" => {
            let o = payg_option_args(v)?;
            engine::annuity_withholding(
                &a[0],
                &a[1],
                &a[2],
                &a[3],
                &a[4],
                &a[5],
                &a[6],
                &payg_options(&o),
            )
        }
        "voluntary-agreement-withholding" => {
            // Optional: absent when the payee has no Commissioner's instalment rate.
            let cir = optional(v, "instalment_rate", Dec)?;
            engine::voluntary_agreement_withholding(
                &a[0],
                &a[1],
                &a[2],
                &a[3],
                &a[4],
                &a[5],
                &a[6],
                cir.as_ref(),
            )
        }
        "rd-tax-offset" => engine::rd_tax_offset(&engine::RdTaxOffsetArgs {
            notional_deductions: &a[0],
            rsp_crc_expenditure: &a[1],
            aggregated_turnover: &a[2],
            exempt_entity_controlled: &a[3],
            base_rate_entity: &a[4],
            total_expenses: &a[5],
            recoupment_clawback: &a[6],
            feedstock_revenue: &a[7],
            feedstock_expenditure: &a[8],
            present_year_base_rate_entity: &a[9],
            year: &a[10],
            scope_confirmed: &a[11],
        }),
        "esic" => {
            // Optional: money receivable, and what other companies were paid
            // and whether an offer of theirs was exempt, for the $50,000 limit.
            let elsewhere = optional(v, "other_companies_paid", Dec)?;
            let receivable = optional(v, "amount_receivable", Dec)?;
            let other_exempt = optional(v, "other_companies_exempt", Raw)?;
            engine::esic(&engine::EsicArgs {
                investor: &a[0],
                affiliate_of_company: &a[1],
                ess_interests: &a[2],
                more_than_30_percent: &a[3],
                amount_paid: &a[4],
                non_cash_benefit: &a[5],
                disclosure_exemption: &a[6],
                incorporated_year: &a[7],
                abr_registered_year: &a[8],
                expenses_three_prior_years: &a[9],
                total_expenses_previous_year: &a[10],
                assessable_income_previous_year: &a[11],
                accelerating_commercialisation_grant: &a[12],
                rd_clawback_income: &a[13],
                listed: &a[14],
                foreign_company: &a[15],
                innovation_items: &a[16],
                principles_test: &a[17],
                other_offsets: &a[18],
                carried_forward_offsets: &a[19],
                year: &a[20],
                scope_confirmed: &a[21],
                other_companies_paid: elsewhere.as_ref(),
                amount_receivable: receivable.as_ref(),
                other_companies_exempt: other_exempt.as_ref(),
            })
        }
        "quarterly-sg" => engine::quarterly_sg(&a[0], &a[1], &a[2], &a[3], &a[4]),
        "payg-gross-up" => {
            // Optional: scale 4's residency, as payg-withholding takes it, and
            // a study loan with its pay date, as study-loan-withholding takes it.
            let foreign = v.get("foreign_resident").map(arg);
            let study_loan = v.get("study_loan").map_or(Arg::Bool(false), arg);
            engine::payg_gross_up(
                &a[0],
                &a[1],
                &a[2],
                &a[3],
                &a[4],
                foreign.as_ref(),
                (&study_loan, pay_date.as_ref()),
            )
        }
        "study-loan-withholding" => {
            engine::study_loan_withholding(&a[0], &a[1], &a[2], &a[3], &a[4], pay_date.as_ref())
        }
        "medicare-levy" => {
            // Optional: each absent for a person without SAPTO, spouse,
            // dependants or exemption.
            let o = [
                optional(v, "sapto_entitled", Raw)?,
                optional(v, "spouse_taxable_income", Dec)?,
                optional(v, "spouse_sapto_entitled", Raw)?,
                optional(v, "dependant_offset_entitled", Raw)?,
                optional(v, "dependent_children", Raw)?,
                optional(v, "medicare_levy_exemption_full_days", Raw)?,
                optional(v, "medicare_levy_exemption_half_days", Raw)?,
                optional(v, "non_resident_days", Raw)?,
            ];
            let family = engine::MedicareFamily {
                sapto_entitled: o[0].as_ref(),
                spouse_taxable_income: o[1].as_ref(),
                spouse_sapto_entitled: o[2].as_ref(),
                dependant_offset_entitled: o[3].as_ref(),
                dependent_children: o[4].as_ref(),
            };
            let exemption = engine::MedicareExemption {
                full_days: o[5].as_ref(),
                half_days: o[6].as_ref(),
                non_resident_days: o[7].as_ref(),
            };
            engine::medicare_levy(&a[0], &a[1], &a[2], &a[3], family, exemption)
        }
        "medicare-levy-surcharge" => {
            // Optional: absent for a person without a spouse or dependants all year.
            let o = [
                optional(v, "spouse_income_for_surcharge_purposes", Dec)?,
                optional(v, "dependent_children", Raw)?,
            ];
            let family = engine::SurchargeFamily {
                spouse_income: o[0].as_ref(),
                dependent_children: o[1].as_ref(),
            };
            engine::medicare_levy_surcharge(&a[0], &a[1], &a[2], &a[3], &a[4], &a[5], family)
        }
        "low-income-tax-offset" => engine::low_income_tax_offset(&a[0], &a[1], &a[2]),
        "seniors-pensioners-tax-offset" => {
            // Optional: absent for a single person, and the transfer without a spouse's.
            let o = [
                optional(v, "spouse_rebate_income", Dec)?,
                optional(v, "spouse_taxable_income", Dec)?,
                optional(v, "spouse_exempt_pension_income", Dec)?,
                optional(v, "spouse_sapto_eligible", Raw)?,
            ];
            let spouse = engine::SaptoSpouse {
                rebate_income: o[0].as_ref(),
                taxable_income: o[1].as_ref(),
                exempt_pension_income: o[2].as_ref(),
                sapto_eligible: o[3].as_ref(),
            };
            engine::seniors_pensioners_tax_offset(&a[0], &a[1], &a[2], &a[3], spouse)
        }
        "beneficiary-tax-offset" => engine::rebatable_benefit_offset(&a[0], &a[1], &a[2]),
        "invalid-carer-tax-offset" => {
            // Optional: the part-year days, a spouse who is not the dependant
            // and the refused shared cases.
            let o = [
                optional(v, "days", Raw)?,
                optional(v, "spouse_adjusted_taxable_income", Dec)?,
                optional(v, "spouse_days", Raw)?,
                optional(v, "maintained_by_others", Raw)?,
                optional(v, "ftb_b_shared_care", Raw)?,
                optional(v, "different_spouses", Raw)?,
            ];
            engine::invalid_carer_tax_offset(&engine::InvalidCarerArgs {
                dependant: &a[0],
                adjusted_taxable_income: &a[1],
                dependant_adjusted_taxable_income: &a[2],
                year: &a[3],
                scope_confirmed: &a[4],
                days: o[0].as_ref(),
                spouse_adjusted_taxable_income: o[1].as_ref(),
                spouse_days: o[2].as_ref(),
                maintained_by_others: o[3].as_ref(),
                ftb_b_shared_care: o[4].as_ref(),
                different_spouses: o[5].as_ref(),
            })
        }
        "zone-tax-offset" => {
            // Optional: the days carried from an earlier year, the base
            // amount's parts and the remote area allowance.
            let o = [
                optional(v, "prior_year", Raw)?,
                optional(v, "prior_days", Raw)?,
                optional(v, "continuous_residence", Raw)?,
                optional(v, "includes_first_day", Raw)?,
                optional(v, "dependants", Json)?,
                optional(v, "sole_parent_days", Raw)?,
                optional(v, "invalid_carer_tax_offset", Dec)?,
                optional(v, "remote_area_allowance", Dec)?,
            ];
            engine::zone_tax_offset(&engine::ZoneArgs {
                area: &a[0],
                days: &a[1],
                year: &a[2],
                scope_confirmed: &a[3],
                prior_year: o[0].as_ref(),
                prior_days: o[1].as_ref(),
                continuous_residence: o[2].as_ref(),
                includes_first_day: o[3].as_ref(),
                dependants: o[4].as_ref(),
                sole_parent_days: o[5].as_ref(),
                invalid_carer_tax_offset: o[6].as_ref(),
                remote_area_allowance: o[7].as_ref(),
            })
        }
        "net-medical-expenses-tax-offset" => {
            // Optional: a spouse on 30 June and dependent children.
            let o = [
                optional(v, "spouse_adjusted_taxable_income", Dec)?,
                optional(v, "dependent_children", Raw)?,
            ];
            engine::disability_expenses_offset(&engine::MedicalArgs {
                net_medical_expenses: &a[0],
                adjusted_taxable_income: &a[1],
                year: &a[2],
                scope_confirmed: &a[3],
                spouse_adjusted_taxable_income: o[0].as_ref(),
                dependent_children: o[1].as_ref(),
            })
        }
        "lump-sum-arrears-tax-offset" => {
            engine::lump_sum_arrears_tax_offset(&a[0], &a[1], &a[2], &a[3], &a[4])
        }
        "division-293" => engine::division_293(&a[0], &a[1], &a[2], &a[3]),
        "division-296" => engine::division_296(&a[0], &a[1], [&a[2], &a[3], &a[4]], &a[5], &a[6]),
        "termination-payment" => {
            engine::termination_payment(&a[0], &a[1], &a[2], &a[3], &a[4], &a[5], &a[6], &a[7])
        }
        "etp-tax-free-component" => {
            engine::etp_tax_free_component(&a[0], &a[1], &a[2], &a[3], &a[4], &a[5], &a[6], &a[7])
        }
        "unused-leave-payment" => {
            // Optional: the parts accrued before the dates the Act splits leave
            // at, required where leave_accrual_start and the reason make them matter.
            let o = [
                optional(v, "annual_leave_before_18_august_1993", Dec)?,
                optional(v, "leave_loading_before_18_august_1993", Dec)?,
                optional(v, "long_service_leave_before_16_august_1978", Dec)?,
                optional(
                    v,
                    "long_service_leave_16_august_1978_to_17_august_1993",
                    Dec,
                )?,
            ];
            let splits = engine::LeaveSplits {
                annual_leave_before_18_august_1993: o[0].as_ref(),
                leave_loading_before_18_august_1993: o[1].as_ref(),
                long_service_leave_before_16_august_1978: o[2].as_ref(),
                long_service_leave_16_august_1978_to_17_august_1993: o[3].as_ref(),
            };
            // Optional: scale 4's residency, as payg-withholding takes it.
            let foreign = v.get("foreign_resident").map(arg);
            let employee = engine::LeavePayee {
                foreign_resident: foreign.as_ref(),
                working_holiday_maker: &a[5],
                earnings: &a[6],
                pay_period: &a[7],
                scale: &a[8],
            };
            engine::unused_leave_payment(
                [&a[0], &a[1], &a[2]],
                &splits,
                (&a[3], &a[4]),
                &employee,
                &a[9],
                &a[10],
            )
        }
        "schedule-5-method-a" => {
            let o = [
                optional(v, "scale", Raw)?,
                optional(v, "status", Raw)?,
                optional(v, "medicare_levy_exemption", Raw)?,
                optional(v, "schedule_9_declaration_confirmed", Raw)?,
            ];
            let table = engine::Schedule5TableArgs {
                scale: o[0].as_ref(),
                status: o[1].as_ref(),
                medicare_levy_exemption: o[2].as_ref(),
                schedule_9_declaration_confirmed: o[3].as_ref(),
            };
            engine::schedule_5_method_a(
                &a[0],
                &a[1],
                &a[2],
                &a[3],
                &table,
                (&a[4], pay_date.as_ref()),
                &a[5],
                &a[6],
            )
        }
        "schedule-5-method-b-i" => engine::schedule_5_method_b_i(
            &a[0],
            &a[1],
            &a[2],
            &a[3],
            (&a[4], pay_date.as_ref()),
            &a[5],
            &a[6],
        ),
        "schedule-5-method-b-ii" => engine::schedule_5_method_b_ii(
            &a[0],
            &a[1],
            [&a[2], &a[3], &a[4], &a[5]],
            &a[6],
            &a[7],
            (&a[8], pay_date.as_ref()),
            &a[9],
            &a[10],
        ),
        "working-holiday-maker-withholding" => engine::working_holiday_maker_withholding(
            &a[0], &a[1], &a[2], &a[3], &a[4], &a[5], &a[6],
        ),
        "seniors-pensioners-withholding" => {
            // Optional: absent for a payee who declared no study loan.
            let study_loan = v.get("study_loan").map_or(Arg::Bool(false), arg);
            engine::seniors_pensioners_withholding(
                &a[0],
                &a[1],
                &a[2],
                &a[3],
                &a[4],
                &a[5],
                (&study_loan, pay_date.as_ref()),
            )
        }
        "study-loan-repayment" => engine::study_loan_repayment(&a[0], &a[1], &a[2]),
        "contribution-caps" => {
            // Optional: the determination date, downsizer inputs, and 2026-27 transitional relief.
            let date = optional(v, "determination_date", Raw)?;
            let transitional = optional(v, "july_2026_transitional_contributions", Dec)?;
            let given = downsizer_inputs(v)?;
            let downsizer = given.as_ref().map(|a| engine::DownsizerArgs {
                given: a.each_ref(),
            });
            engine::contribution_caps(
                &a[0],
                &a[1],
                &a[2],
                &a[3],
                &a[4],
                &a[5],
                &a[6],
                date.as_ref(),
                downsizer.as_ref(),
                transitional.as_ref(),
            )
        }
        "pension-minimum" => {
            // Optional: whether the pension is a transition to retirement income stream.
            let ttr = optional(v, "transition_to_retirement", Raw)?;
            engine::pension_minimum(&a[0], &a[1], &a[2], &a[3], &a[4], ttr.as_ref())
        }
        "ato-interest-penalties" => {
            // The question's own facts, by name, as JSON.
            let facts: serde_json::Map<String, Value> = v
                .as_object()
                .into_iter()
                .flatten()
                .filter(|(key, _)| !params.iter().any(|(p, _)| p == key))
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect();
            engine::ato_interest_penalties(&a[0], &a[1], &a[2], &facts)
        }
        "transfer-balance" => engine::transfer_balance(&a[0], &a[1], &a[2], &a[3], &a[4]),
        "excess-contributions" => {
            let facts: serde_json::Map<String, Value> = v
                .as_object()
                .into_iter()
                .flatten()
                .filter(|(key, _)| !params.iter().any(|(p, _)| p == key))
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect();
            engine::excess_contributions(&a[0], &a[1], &a[2], &facts)
        }
        "rental-property" => {
            // Optional: other taxable income, for the effect on tax.
            let other = optional(v, "other_taxable_income", Dec)?;
            engine::rental_property(&engine::RentalPropertyArgs {
                ownership_share: &a[0],
                acquired: &a[1],
                disposed: &a[2],
                days_available: &a[3],
                section_26_50_applies: &a[4],
                income: &a[5],
                expenses: &a[6],
                rental_only_expenses: &a[7],
                loans: &a[8],
                borrowing_loans: &a[9],
                capital_works: &a[10],
                depreciating_assets: &a[11],
                other_taxable_income: other.as_ref(),
                year: &a[12],
                scope_confirmed: &a[13],
            })
        }
        "residential-vacancy-fee" => {
            let given = engine::RESIDENTIAL_VACANCY_FEE_OPTIONAL.map(|key| {
                let kind = match key {
                    "application_fee_payable" | "consideration" => Dec,
                    _ => Raw,
                };
                optional(v, key, kind)
            });
            let [a0, a1, a2, a3, a4] = given;
            let given = [a0?, a1?, a2?, a3?, a4?];
            engine::residential_vacancy_fee(&engine::ResidentialVacancyFeeArgs {
                vacancy_year_start: &a[0],
                held_full_vacancy_year: &a[1],
                residentially_occupied_days: &a[2],
                return_lodged_on_time: &a[3],
                exemption: &a[4],
                acquisition_basis: &a[5],
                ownership: &a[6],
                application_fee_waiver: &a[7],
                vacancy_fee_waiver_or_remission: &a[8],
                year: &a[9],
                scope_confirmed: &a[10],
                optional: given.each_ref().map(Option::as_ref),
            })
        }
        "foreign-resident-withholding" => {
            engine::foreign_resident_withholding(&engine::ForeignResidentWithholdingArgs {
                payment: &a[0],
                acquisition_date: &a[1],
                asset: &a[2],
                market_value: &a[3],
                cost_base_first_element: &a[4],
                option_payments: &a[5],
                sale_price: &a[6],
                vendors: &a[7],
                exclusion: &a[8],
                class_variation_to_nil: &a[9],
                year: &a[10],
                scope_confirmed: &a[11],
            })
        }
        "non-resident-withholding" => {
            // Optional: the facts of the chosen payment_type, and only those.
            let given = engine::NON_RESIDENT_WITHHOLDING_OPTIONAL.map(|key| {
                let kind = match key {
                    "franked_amount"
                    | "conduit_foreign_income"
                    | "clean_building_mit_amount"
                    | "non_concessional_mit_income"
                    | "already_withheld" => Dec,
                    _ => Raw,
                };
                optional(v, key, kind)
            });
            let [a0, a1, a2, a3, a4, a5, a6, a7, a8, a9, a10, a11, a12] = given;
            let given = [
                a0?, a1?, a2?, a3?, a4?, a5?, a6?, a7?, a8?, a9?, a10?, a11?, a12?,
            ];
            engine::non_resident_withholding(&engine::NonResidentWithholdingArgs {
                payment_type: &a[0],
                payment: &a[1],
                year: &a[2],
                scope_confirmed: &a[3],
                optional: given.each_ref().map(Option::as_ref),
            })
        }
        "sb-cgt-concessions" => {
            // Optional: the facts only some answers call for.
            let given = engine::SB_CGT_OPTIONAL.map(|key| {
                let kind = if key == "retirement_exemption_used" {
                    Dec
                } else {
                    Raw
                };
                optional(v, key, kind)
            });
            let [a0, a1, a2, a3, a4, a5, a6] = given;
            let given = [a0?, a1?, a2?, a3?, a4?, a5?, a6?];
            engine::sb_cgt_concessions(&engine::SbCgtConcessionsArgs {
                entity: &a[0],
                share_or_trust_interest: &a[1],
                acquired: &a[2],
                event_date: &a[3],
                partnership_asset: &a[4],
                passively_held: &a[5],
                business: &a[6],
                previous_year_turnover: &a[7],
                year_before_turnover: &a[8],
                likely_turnover: &a[9],
                year_turnover: &a[10],
                net_asset_value: &a[11],
                active_days: &a[12],
                business_ceased: &a[13],
                date_of_birth: &a[14],
                retirement: &a[15],
                permanently_incapacitated: &a[16],
                last_rollover_event: &a[17],
                earnout_latest_due: &a[18],
                year: &a[19],
                scope_confirmed: &a[20],
                optional: given.each_ref().map(Option::as_ref),
            })
        }
        "notice-period" => {
            // Optional: the avoidance fact with specified_period, and the pay.
            let avoid = optional(v, "to_avoid_division", Raw)?;
            let rate_of_pay = optional(v, "full_rate_of_pay", Dec)?;
            let hours = optional(v, "weekly_hours", Dec)?;
            engine::notice_period(&engine::NoticePeriodArgs {
                notice_date: &a[0],
                service_start: &a[1],
                excluded_days: &a[2],
                date_of_birth: &a[3],
                exclusion: &a[4],
                to_avoid_division: avoid.as_ref(),
                full_rate_of_pay: rate_of_pay.as_ref(),
                weekly_hours: hours.as_ref(),
                year: &a[5],
                scope_confirmed: &a[6],
            })
        }
        "work-expenses" => {
            // The method's and the year's own inputs, by name.
            let mut given = Vec::new();
            for (key, decimal) in engine::WORK_EXPENSES_OPTIONAL {
                let kind = if decimal {
                    Dec
                } else if engine::WORK_EXPENSES_RECORDS.contains(&key) {
                    Json
                } else {
                    Raw
                };
                if let Some(arg) = optional(v, key, kind)? {
                    given.push((key.to_string(), arg));
                }
            }
            engine::work_expenses(&a[0], &a[1], &a[2], &given, &a[3], &a[4])
        }
        "private-health-insurance-rebate" => {
            // Optional: absent for a person without a spouse on 30 June or a
            // dependant.
            let o = [
                optional(v, "spouse_income_for_surcharge_purposes", Dec)?,
                optional(v, "dependent_children", Raw)?,
                optional(v, "maintained_dependent_person", Raw)?,
            ];
            engine::private_health_insurance_rebate(&engine::PhiRebateArgs {
                income_for_surcharge_purposes: &a[0],
                lines: &a[1],
                year: &a[2],
                scope_confirmed: &a[3],
                family: engine::SurchargeFamily {
                    spouse_income: o[0].as_ref(),
                    dependent_children: o[1].as_ref(),
                },
                maintained_dependent_person: o[2].as_ref(),
            })
        }
        "income-tests" => {
            let named: Vec<(&str, &Arg)> = params.iter().map(|(key, _)| *key).zip(&a).collect();
            engine::income_tests(&named)
        }
        "smsf-tax" => {
            let named: Vec<(&str, &Arg)> = params.iter().map(|(key, _)| *key).zip(&a).collect();
            engine::smsf_tax(&named)
        }
        "smsf-member-allocation" => {
            engine::smsf_member_allocation(&engine::SmsfMemberAllocationArgs {
                accounts: &a[0],
                net_earnings: &a[1],
                income_tax: &a[2],
                allocation_method: &a[3],
                year: &a[4],
                scope_confirmed: &a[5],
            })
        }
        "small-business-income-offset" => {
            // Optional: the facts only net small business income of your own calls for.
            let given = engine::SBITO_OPTIONAL.map(|key| {
                let kind = if key.ends_with("_turnover") { Dec } else { Raw };
                optional(v, key, kind)
            });
            let [a0, a1, a2, a3, a4, a5] = given;
            let given = [a0?, a1?, a2?, a3?, a4?, a5?];
            engine::small_business_income_offset(&engine::SmallBusinessIncomeOffsetArgs {
                taxable_income: &a[0],
                basic_income_tax_liability: &a[1],
                offsets_applied_first: &a[2],
                net_small_business_income: &a[3],
                shares: &a[4],
                prescribed_person: &a[5],
                year: &a[6],
                scope_confirmed: &a[7],
                optional: given.each_ref().map(Option::as_ref),
            })
        }
        "trading-stock" => engine::trading_stock(&engine::TradingStockArgs {
            entity: &a[0],
            opening_value: &a[1],
            items: &a[2],
            estimated_closing_value: &a[3],
            simplified_choice: &a[4],
            year: &a[5],
            scope_confirmed: &a[6],
        }),
        "prepayments" => engine::prepayments(&engine::PrepaymentsArgs {
            taxpayer: &a[0],
            individual: &a[1],
            business_expenditure: &a[2],
            chose_82kzmd: &a[3],
            expenditure: &a[4],
            incurred: &a[5],
            service_start: &a[6],
            service_end: &a[7],
            agreement_date: &a[8],
            exclusion: &a[9],
            tax_shelter: &a[10],
            year: &a[11],
            scope_confirmed: &a[12],
        }),
        "non-commercial-losses" => {
            // Optional: the estimate for a part year and the other income of
            // an excepted activity.
            let [estimate, other] = engine::NCL_OPTIONAL.map(|key| optional(v, key, Dec));
            let given = [estimate?, other?];
            engine::non_commercial_losses(&engine::NonCommercialLossesArgs {
                activity: &a[0],
                assessable_income: &a[1],
                deductions: &a[2],
                brought_forward: &a[3],
                part_year: &a[4],
                earlier_years: &a[5],
                real_property_value: &a[6],
                other_assets_value: &a[7],
                taxable_income: &a[8],
                business_losses: &a[9],
                assessable_fhss_released_amount: &a[10],
                reportable_fringe_benefits: &a[11],
                reportable_super_contributions: &a[12],
                total_net_investment_loss: &a[13],
                net_exempt_income: &a[14],
                year: &a[15],
                scope_confirmed: &a[16],
                optional: given.each_ref().map(Option::as_ref),
            })
        }
        "first-home-owner-grant" => {
            // Optional: the Western Australian home's location, the value
            // Queensland and Western Australia test against their caps, and a
            // home built's contract price.
            let [north, cap, price] = engine::FHOG_OPTIONAL;
            let given = [
                optional(v, north, Raw)?,
                optional(v, cap, Dec)?,
                optional(v, price, Dec)?,
            ];
            engine::first_home_owner_grant(&engine::FirstHomeOwnerGrantArgs {
                jurisdiction: &a[0],
                contract_date: &a[1],
                home: &a[2],
                total_value: &a[3],
                facts: &a[4],
                year: &a[5],
                scope_confirmed: &a[6],
                optional: given.each_ref().map(Option::as_ref),
            })
        }
        "help-to-buy" => engine::help_to_buy(&engine::HelpToBuyArgs {
            area: &a[0],
            property: &a[1],
            purchase_price: &a[2],
            agreed_percentage: &a[3],
            deposit: &a[4],
            lender_valuation: &a[5],
            applicants: &a[6],
            taxable_income: &a[7],
            application_date: &a[8],
            facts: &a[9],
            year: &a[10],
            scope_confirmed: &a[11],
        }),
        "help-to-buy-review" => engine::help_to_buy_review(&engine::HelpToBuyReviewArgs {
            applicants: &a[0],
            taxable_income: &a[1],
            previous_taxable_income: &a[2],
            share_percentage: &a[3],
            property_value: &a[4],
            capacity_to_repay: &a[5],
            repayment_triggers_lmi: &a[6],
            year: &a[7],
            scope_confirmed: &a[8],
        }),
        "home-guarantee" => engine::home_guarantee(&engine::HomeGuaranteeArgs {
            stream: &a[0],
            area: &a[1],
            issue_date: &a[2],
            property_value: &a[3],
            loan_amount: &a[4],
            borrowers: &a[5],
            facts: &a[6],
            year: &a[7],
            scope_confirmed: &a[8],
        }),
        "age-pension" | "disability-support-pension" | "carer-payment" => {
            let args = engine::AgePensionArgs {
                date: &a[0],
                relationship: &a[1],
                homeowner: &a[2],
                ordinary_income: &a[3],
                financial_assets: &a[4],
                assets: &a[5],
                facts: &a[6],
                year: &a[7],
                scope_confirmed: &a[8],
            };
            match command {
                "age-pension" => engine::age_pension(&args),
                "carer-payment" => engine::carer_payment(&args),
                _ => engine::disability_support_pension(&args),
            }
        }
        "ftb-part-a" => engine::ftb_part_a(&engine::FtbPartAArgs {
            children_under_13: &a[0],
            children_13_plus: &a[1],
            adjusted_taxable_income: &a[2],
            income_support: &a[3],
            energy_supplement: &a[4],
            facts: &a[5],
            year: &a[6],
            scope_confirmed: &a[7],
        }),
        "ftb-part-b" => engine::ftb_part_b(&engine::FtbPartBArgs {
            relationship: &a[0],
            youngest_child_age: &a[1],
            adjusted_taxable_income: &a[2],
            partner_adjusted_taxable_income: &a[3],
            income_support: &a[4],
            grandparent: &a[5],
            energy_supplement: &a[6],
            facts: &a[7],
            year: &a[8],
            scope_confirmed: &a[9],
        }),
        "rent-assistance" => engine::rent_assistance(&engine::RentAssistanceArgs {
            date: &a[0],
            situation: &a[1],
            fortnightly_rent: &a[2],
            facts: &a[3],
            year: &a[4],
            scope_confirmed: &a[5],
        }),
        "jobseeker-payment" => engine::jobseeker_payment(&engine::JobseekerPaymentArgs {
            date: &a[0],
            situation: &a[1],
            pharmaceutical_allowance: &a[2],
            ordinary_income: &a[3],
            partner: &a[4],
            partner_income: &a[5],
            facts: &a[6],
            year: &a[7],
            scope_confirmed: &a[8],
        }),
        "salary-dividend" => engine::owner_pay_split(&engine::SalaryDividendArgs {
            profit: &a[0],
            base_rate_entity: &a[1],
            salary: &a[2],
            other_taxable_income: &a[3],
            year: &a[4],
            scope_confirmed: &a[5],
        }),
        "sole-trader-set-aside" => engine::sole_trader_set_aside(&engine::SoleTraderSetAsideArgs {
            business_income: &a[0],
            business_expenses: &a[1],
            wages: &a[2],
            other_deductions: &a[3],
            personal_super_deducted: &a[4],
            small_business_offset: &a[5],
            study_loan: &a[6],
            hospital_cover: &a[7],
            gst_registered: &a[8],
            gst_credits: &a[9],
            invoice: &a[10],
            year: &a[11],
            scope_confirmed: &a[12],
        }),
        "salary-packaging" => engine::packaged_benefits(&engine::SalaryPackagingArgs {
            residency: &a[0],
            employer: &a[1],
            salary: &a[2],
            type_two_benefits: &a[3],
            type_one_benefits: &a[4],
            meal_entertainment: &a[5],
            meal_entertainment_type_one: &a[6],
            study_loan: &a[7],
            hospital_cover: &a[8],
            year: &a[9],
            scope_confirmed: &a[10],
        }),
        "novated-lease" => engine::novated_lease(&engine::NovatedLeaseArgs {
            residency: &a[0],
            salary: &a[1],
            study_loan: &a[2],
            hospital_cover: &a[3],
            car: &a[4],
            first_used: &a[5],
            commitment: &a[6],
            first_sale_year: &a[7],
            cost_price: &a[8],
            other_lct_supply: &a[9],
            lct_timing: &a[10],
            one_third_reduction: &a[11],
            days_available: &a[12],
            costs_with_gst: &a[13],
            costs_without_gst: &a[14],
            year: &a[15],
            scope_confirmed: &a[16],
        }),
        "psi-test" => {
            // Optional: an agent's commission and the principal's payments.
            let [commission, principal] = engine::PSI_OPTIONAL.map(|key| optional(v, key, Dec));
            let given = [commission?, principal?];
            engine::psi_test(&engine::PsiTestArgs {
                earner: &a[0],
                mainly_personal_efforts: &a[1],
                determination_in_force: &a[2],
                payers: &a[3],
                agent: &a[4],
                principal_work_by_others: &a[5],
                apprentice: &a[6],
                premises: &a[7],
                year: &a[8],
                scope_confirmed: &a[9],
                optional: given.each_ref().map(Option::as_ref),
            })
        }
        "payg-instalment" => {
            // Optional: the facts of the chosen method, and only those.
            let given = engine::PAYG_INSTALMENT_OPTIONAL.map(|key| {
                let kind = if key == "instalment_number" { Raw } else { Dec };
                optional(v, key, kind)
            });
            let [a0, a1, a2, a3, a4, a5, a6, a7, a8, a9, a10] = given;
            let given = [a0?, a1?, a2?, a3?, a4?, a5?, a6?, a7?, a8?, a9?, a10?];
            engine::payg_instalment(&engine::PaygInstalmentArgs {
                method: &a[0],
                year: &a[1],
                scope_confirmed: &a[2],
                optional: given.each_ref().map(Option::as_ref),
            })
        }
        "pcg-2021-4" => {
            // Optional: the scorer's totals or the allocation's recipients,
            // and factor 3's remuneration and benchmark.
            let read = |key: &str| optional(v, key, if key == "recipients" { Json } else { Dec });
            let given = engine::PCG_OPTIONAL.map(read);
            let [a0, a1, a2, a3, a4, a5] = given;
            let given = [a0?, a1?, a2?, a3?, a4?, a5?];
            engine::pcg_2021_4(&engine::PcgArgs {
                gateway_1: &a[0],
                gateway_2: &a[1],
                factor_3: &a[2],
                year: &a[3],
                scope_confirmed: &a[4],
                optional: given.each_ref().map(Option::as_ref),
            })
        }
        "minors-income" => {
            // Optional: the facts some excepted person grounds call for.
            let [full_time, dependent] = engine::MINORS_OPTIONAL.map(|key| {
                optional(
                    v,
                    key,
                    if key == "full_time_occupation" {
                        Json
                    } else {
                        Raw
                    },
                )
            });
            let given = [full_time?, dependent?];
            engine::minors_income(&engine::MinorsIncomeArgs {
                taxable_income: &a[0],
                residency: &a[1],
                under_18_on_30_june: &a[2],
                excepted_person: &a[3],
                excepted_income: &a[4],
                trust_shares: &a[5],
                other_assessable_income: &a[6],
                deductions_exclusive: &a[7],
                deductions_related: &a[8],
                apportionable_deductions: &a[9],
                special_income_component: &a[10],
                year: &a[11],
                scope_confirmed: &a[12],
                optional: given.each_ref().map(Option::as_ref),
            })
        }
        "ess-discount" => engine::ess_discount(&engine::EssDiscountArgs {
            interests: &a[0],
            income_test: &a[1],
            foreign_employment: &a[2],
            year: &a[3],
            scope_confirmed: &a[4],
        }),
        "government-super-amounts" => {
            // Optional: the spouse inputs, all or none.
            let spouse = engine::SPOUSE_INPUTS
                .iter()
                .map(|key| {
                    let kind = if key.ends_with("_cap") { Raw } else { Dec };
                    Ok(optional(v, key, kind)?.map(|arg| (*key, arg)))
                })
                .collect::<Result<Vec<_>>>()?;
            let mut named: Vec<(&str, &Arg)> = params.iter().map(|(key, _)| *key).zip(&a).collect();
            named.extend(spouse.iter().flatten().map(|(key, arg)| (*key, arg)));
            engine::government_super_amounts(&named)
        }
        "residency-tests" => engine::residency_tests(&engine::ResidencyTestsArgs {
            resides: &a[0],
            domicile_in_australia: &a[1],
            permanent_place_of_abode_outside: &a[2],
            presence: &a[3],
            usual_place_of_abode_outside: &a[4],
            intends_to_take_up_residence: &a[5],
            commonwealth_super: &a[6],
            resident_elsewhere: &a[7],
            year: &a[8],
            scope_confirmed: &a[9],
        }),
        "lodgment-required" => engine::lodgment_required(&engine::LodgmentRequiredArgs {
            residency: &a[0],
            taxable_income: &a[1],
            dividends_and_franking_credits: &a[2],
            under_18: &a[3],
            triggers: &a[4],
            study_loan: &a[5],
            working_holiday_maker: &a[6],
            listed_payment: &a[7],
            sapto: &a[8],
            child_support_parent: &a[9],
            year: &a[10],
            scope_confirmed: &a[11],
        }),
        "gst-creditable-purpose-change" => {
            // Optional: when the thing was disposed of or its period ended.
            let ended = optional(v, "ended_on", Raw)?;
            let by_132 = optional(v, "division_132_disposal", Raw)?;
            engine::gst_creditable_purpose_change(&engine::CreditablePurposeArgs {
                gst_exclusive_value: &a[0],
                relates_to_business_finance: &a[1],
                full_input_tax_credit: &a[2],
                intended_or_former_application: &a[3],
                actual_application: &a[4],
                application_basis: &a[5],
                attributed_period_end: &a[6],
                tax_period_months: &a[7],
                ended_on: ended.as_ref(),
                division_132_disposal: by_132.as_ref(),
                year: &a[8],
                scope_confirmed: &a[9],
            })
        }
        "gst-annual-apportionment" => {
            // Optional: a non-business entity's turnover and the extents
            // other than creditable purpose.
            let turnover = optional(v, "gst_turnover", Dec)?;
            let input_taxed = optional(v, "non_input_taxed_extent", Dec)?;
            let consideration = optional(v, "consideration_extent", Dec)?;
            engine::gst_annual_apportionment(&engine::AnnualApportionmentArgs {
                small_business_entity: &a[0],
                carries_on_business: &a[1],
                gst_turnover: turnover.as_ref(),
                instalment_election: &a[2],
                annual_tax_period_election: &a[3],
                election_made: &a[4],
                gst_on_acquisition: &a[5],
                creditable_purpose: &a[6],
                non_input_taxed_extent: input_taxed.as_ref(),
                consideration_extent: consideration.as_ref(),
                car: &a[7],
                reduced_credit_acquisition: &a[8],
                year: &a[9],
                scope_confirmed: &a[10],
            })
        }
        "gst-financial-acquisitions-threshold" => {
            engine::gst_financial_acquisitions_threshold(&engine::FinancialAcquisitionsArgs {
                current_financial_credits: &a[0],
                current_total_credits: &a[1],
                future_financial_credits: &a[2],
                future_total_credits: &a[3],
                gst_group: &a[4],
                year: &a[5],
                scope_confirmed: &a[6],
            })
        }
        "gst-going-concern" => engine::gst_going_concern(&engine::GoingConcernArgs {
            for_consideration: &a[0],
            recipient_registration: &a[1],
            written_agreement: &a[2],
            all_things_necessary: &a[3],
            carried_on_until_supply: &a[4],
            farm_land: &a[5],
            part_outside_arrangement: &a[6],
            year: &a[7],
            scope_confirmed: &a[8],
        }),
        "gst-second-hand-goods" => {
            // Optional: the GST on your taxable supply of the goods.
            let resupply = optional(v, "resupply_gst", Dec)?;
            engine::gst_second_hand_goods(&engine::SecondHandGoodsArgs {
                consideration: &a[0],
                acquired_for_sale_or_exchange: &a[1],
                animals_or_plants: &a[2],
                supply_to_you: &a[3],
                imported: &a[4],
                by_way_of_hire: &a[5],
                resupply_taxable: &a[6],
                resupply_gst: resupply.as_ref(),
                divided_for_resupply: &a[7],
                valuable_metal: &a[8],
                leased_before_sale: &a[9],
                year: &a[10],
                scope_confirmed: &a[11],
            })
        }
        "gst-error-correction" => {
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
        }
        "gst-credit-time-limit" => engine::gst_credit_time_limit(&engine::CreditTimeLimitArgs {
            supply_value: &a[0],
            return_due: &a[1],
            tax_invoice_held_from: &a[2],
            return_given: &a[3],
            assessment_date: &a[4],
            earlier_attributable_return_given: &a[5],
            section_29_10_5_election: &a[6],
            supplier_review_ended_without_invoice: &a[7],
            supplier_gst_accounted_for: &a[8],
            special_attribution: &a[9],
            section_93_10_exception: &a[10],
            year: &a[11],
            scope_confirmed: &a[12],
        }),
        "tourist-refund" => engine::tourist_refund(&engine::TouristRefundArgs {
            departure_date: &a[0],
            departing_by: &a[1],
            crew_or_in_charge_in_employment: &a[2],
            trs_port: &a[3],
            accompanied_baggage: &a[4],
            minutes_before_departure: &a[5],
            verification_complied: &a[6],
            acquired_by_traveller: &a[7],
            supplier_registered: &a[8],
            items: &a[9],
            year: &a[10],
            scope_confirmed: &a[11],
        }),
        "gst-bad-debt" => {
            // Optional: inputs used only for some parties and events.
            let raw = |key| optional(v, key, Raw);
            let dec = |key| optional(v, key, Dec);
            let attributed = raw("attributed")?;
            let (overdue_from, as_at, prior) = (
                raw("overdue_from")?,
                raw("as_at")?,
                raw("prior_adjustment")?,
            );
            let (proportion, purpose, extent) = (
                dec("taxable_proportion")?,
                dec("creditable_purpose")?,
                dec("consideration_extent")?,
            );
            let (reduced, annual) = (
                raw("reduced_credit_acquisition")?,
                raw("annual_apportionment")?,
            );
            engine::gst_bad_debt(&engine::BadDebtArgs {
                party: &a[0],
                event: &a[1],
                amount: &a[2],
                taxable_or_creditable: &a[3],
                cash_basis: &a[4],
                special_rule: &a[5],
                attributed: attributed.as_ref(),
                overdue_from: overdue_from.as_ref(),
                as_at: as_at.as_ref(),
                prior_adjustment: prior.as_ref(),
                taxable_proportion: proportion.as_ref(),
                creditable_purpose: purpose.as_ref(),
                consideration_extent: extent.as_ref(),
                reduced_credit_acquisition: reduced.as_ref(),
                annual_apportionment: annual.as_ref(),
                year: &a[6],
                scope_confirmed: &a[7],
            })
        }
        "book-to-tax" => engine::book_to_tax(&engine::BookToTaxArgs {
            accounting_profit: &a[0],
            adjustments: &a[1],
            net_exempt_income: &a[2],
            opening_tax_losses: &a[3],
            tax_losses_deducted: &a[4],
            loss_carry_back: &a[5],
            excess_franking_offsets: &a[6],
            subdivision_165_b: &a[7],
            tax_consolidated_group: &a[8],
            year: &a[9],
            scope_confirmed: &a[10],
        }),
        "deferred-tax" => engine::deferred_tax(&engine::DeferredTaxArgs {
            items: &a[0],
            unused_tax_losses: &a[1],
            opening_unused_tax_losses: &a[2],
            unrecognised_deductible: &a[3],
            opening_unrecognised_deductible: &a[4],
            unrecognised_used: &a[5],
            accounting_profit: &a[6],
            non_deductible_expenses: &a[7],
            non_assessable_income: &a[8],
            taxable_income: &a[9],
            tax_offsets: &a[10],
            base_rate_entity: &a[11],
            expected_rate: &a[12],
            opening_expected_rate: &a[13],
            business_combination: &a[14],
            uncertain_tax_treatment: &a[15],
            tax_consolidated_group: &a[16],
            outside_profit_or_loss: &a[17],
            year: &a[18],
            scope_confirmed: &a[19],
        }),
        "deferred-revenue" => {
            // Optional: the milestones, taken only with pattern milestones.
            let milestones = optional(v, "milestones", Json)?;
            engine::deferred_revenue(&engine::DeferredRevenueArgs {
                contract_amount: &a[0],
                start: &a[1],
                end: &a[2],
                pattern: &a[3],
                milestones: milestones.as_ref(),
                period_ends: &a[4],
                billed: &a[5],
                received: &a[6],
                variable_consideration: &a[7],
                significant_financing_component: &a[8],
                estimate_changed: &a[9],
                year: &a[10],
                scope_confirmed: &a[11],
            })
        }
        "wip-lockup" => {
            // Optional: the ageing buckets and the days the flows cover.
            let buckets = optional(v, "bucket_days", Json)?;
            let days = optional(v, "days", Raw)?;
            engine::wip_lockup(&engine::WipLockupArgs {
                entries: &a[0],
                as_at: &a[1],
                bucket_days: buckets.as_ref(),
                fee_revenue: &a[2],
                receivables: &a[3],
                billings: &a[4],
                days: days.as_ref(),
                year: &a[5],
                scope_confirmed: &a[6],
            })
        }
        "break-even" => engine::break_even(&engine::BreakEvenArgs {
            fixed_costs: &a[0],
            price: &a[1],
            variable_cost: &a[2],
            year: &a[3],
            scope_confirmed: &a[4],
        }),
        "cash-forecast" => {
            // Optional: one receipt moved later, and week 1's first day.
            let delayed = optional(v, "delayed_receipt", Json)?;
            let start = optional(v, "start_date", Raw)?;
            engine::cash_forecast(&engine::CashForecastArgs {
                opening: &a[0],
                buffer: &a[1],
                weeks: &a[2],
                delayed_receipt: delayed.as_ref(),
                start_date: start.as_ref(),
                year: &a[3],
                scope_confirmed: &a[4],
            })
        }
        "hourly-rate" => engine::hourly_rate(&engine::HourlyRateArgs {
            annual_costs: &a[0],
            target_profit: &a[1],
            billable_hours: &a[2],
            year: &a[3],
            scope_confirmed: &a[4],
        }),
        "fixed-fee" => engine::fixed_fee(&engine::FixedFeeArgs {
            hours: &a[0],
            rate: &a[1],
            margin_percent: &a[2],
            round_to: &a[3],
            add_gst: &a[4],
            instalments: &a[5],
            year: &a[6],
            scope_confirmed: &a[7],
        }),
        "staff-cost" => {
            // Optional: the super paid or its base, and the stated on-cost rates.
            let [paid, base, payroll, workers] = [
                "super_amount",
                "super_base",
                "payroll_tax_rate",
                "workers_compensation_rate",
            ]
            .map(|key| optional(v, key, Dec));
            let (paid, base, payroll, workers) = (paid?, base?, payroll?, workers?);
            engine::staff_cost(&engine::StaffCostArgs {
                wages: &a[0],
                other_costs: &a[1],
                super_amount: paid.as_ref(),
                super_base: base.as_ref(),
                payroll_tax_rate: payroll.as_ref(),
                workers_compensation_rate: workers.as_ref(),
                year: &a[2],
                scope_confirmed: &a[3],
            })
        }
        "super-projection" => {
            // Optional: the retirement age (the Instrument's 67 by default)
            // and the present value rate (its 3.7% by default).
            let retire = optional(v, "retirement_age", Raw)?;
            let rate = optional(v, "discount_rate", Dec)?;
            engine::super_projection(&engine::SuperProjectionArgs {
                age: &a[0],
                retirement_age: retire.as_ref(),
                balance: &a[1],
                salary: &a[2],
                employer_rate: &a[3],
                salary_sacrifice: &a[4],
                after_tax_contributions: &a[5],
                return_rate: &a[6],
                percent_fee: &a[7],
                admin_fee: &a[8],
                insurance: &a[9],
                wage_growth: &a[10],
                discount_rate: rate.as_ref(),
                year: &a[11],
                scope_confirmed: &a[12],
            })
        }
        "objection-deadline" => {
            // Optional: the s 170(1) item for an income tax assessment, the
            // earlier notices for an amended one, and stated holidays.
            let item = optional(v, "s170_item", Raw)?;
            let original = optional(v, "original_notice_date", Raw)?;
            let before = optional(v, "amended_before", Raw)?;
            let first = optional(v, "first_notice_date", Raw)?;
            let holidays = optional(v, "holidays", Json)?;
            engine::objection_deadline(&engine::ObjectionDeadlineArgs {
                decision: &a[0],
                notice_date: &a[1],
                s170_item: item.as_ref(),
                original_notice_date: original.as_ref(),
                amended_before: before.as_ref(),
                first_notice_date: first.as_ref(),
                holidays: holidays.as_ref(),
                year: &a[2],
                scope_confirmed: &a[3],
            })
        }
        "lessee-lease" => {
            // Optional: the residual, the amounts at commencement, the useful
            // life and a purchase option; each amount absent is nil.
            let residual = optional(v, "residual", Dec)?;
            let prepaid = optional(v, "prepaid", Dec)?;
            let incentives = optional(v, "incentives", Dec)?;
            let direct = optional(v, "initial_direct_costs", Dec)?;
            let restoration = optional(v, "restoration", Dec)?;
            let life = optional(v, "useful_life_months", Raw)?;
            let option = optional(v, "purchase_option", Raw)?;
            engine::lessee_lease(&engine::LesseeLeaseArgs {
                payment: &a[0],
                payments: &a[1],
                frequency: &a[2],
                timing: &a[3],
                discount_rate: &a[4],
                commencement: &a[5],
                residual: residual.as_ref(),
                prepaid: prepaid.as_ref(),
                incentives: incentives.as_ref(),
                initial_direct_costs: direct.as_ref(),
                restoration: restoration.as_ref(),
                ownership_transfers: &a[6],
                useful_life_months: life.as_ref(),
                purchase_option: option.as_ref(),
                remeasurement: &a[7],
                year: &a[8],
                scope_confirmed: &a[9],
            })
        }
        "lease-remeasurement" => {
            let base_index = optional(v, "base_index", Dec)?;
            let current_index = optional(v, "current_index", Dec)?;
            let change_rate = optional(v, "change_rate", Dec)?;
            let revised_payment = optional(v, "revised_payment", Dec)?;
            let residual = optional(v, "residual", Dec)?;
            let prepaid = optional(v, "prepaid", Dec)?;
            let incentives = optional(v, "incentives", Dec)?;
            let direct = optional(v, "initial_direct_costs", Dec)?;
            let restoration = optional(v, "restoration", Dec)?;
            let life = optional(v, "useful_life_months", Raw)?;
            let option = optional(v, "purchase_option", Raw)?;
            engine::lease_remeasurement(&engine::LeaseRemeasurementArgs {
                payment: &a[0],
                payments: &a[1],
                frequency: &a[2],
                timing: &a[3],
                discount_rate: &a[4],
                commencement: &a[5],
                ownership_transfers: &a[6],
                review_period: &a[7],
                basis: &a[8],
                floating_rate_or_modification: &a[9],
                base_index: base_index.as_ref(),
                current_index: current_index.as_ref(),
                change_rate: change_rate.as_ref(),
                revised_payment: revised_payment.as_ref(),
                residual: residual.as_ref(),
                prepaid: prepaid.as_ref(),
                incentives: incentives.as_ref(),
                initial_direct_costs: direct.as_ref(),
                restoration: restoration.as_ref(),
                useful_life_months: life.as_ref(),
                purchase_option: option.as_ref(),
                year: &a[10],
                scope_confirmed: &a[11],
            })
        }
        "cpi-indexation" => {
            let current_indices = optional(v, "current_indices", Json)?;
            let base_indices = optional(v, "base_indices", Json)?;
            let base_amount = optional(v, "base_amount", Dec)?;
            let floor_at_one = optional(v, "floor_at_one", Raw)?;
            let rounding_multiple = optional(v, "rounding_multiple", Dec)?;
            let rounding_mode = optional(v, "rounding_mode", Raw)?;
            let amount = optional(v, "amount", Dec)?;
            let base_index = optional(v, "base_index", Dec)?;
            let target_index = optional(v, "target_index", Dec)?;
            let series = optional(v, "series", Json)?;
            let base_position = optional(v, "base_position", Raw)?;
            let target_base = optional(v, "target_base", Dec)?;
            let nominal_rate = optional(v, "nominal_rate", Dec)?;
            let real_rate = optional(v, "real_rate", Dec)?;
            let inflation_rate = optional(v, "inflation_rate", Dec)?;
            engine::cpi_indexation(&engine::CpiIndexationArgs {
                mode: &a[0],
                year: &a[1],
                scope_confirmed: &a[2],
                current_indices: current_indices.as_ref(),
                base_indices: base_indices.as_ref(),
                base_amount: base_amount.as_ref(),
                floor_at_one: floor_at_one.as_ref(),
                rounding_multiple: rounding_multiple.as_ref(),
                rounding_mode: rounding_mode.as_ref(),
                amount: amount.as_ref(),
                base_index: base_index.as_ref(),
                target_index: target_index.as_ref(),
                series: series.as_ref(),
                base_position: base_position.as_ref(),
                target_base: target_base.as_ref(),
                nominal_rate: nominal_rate.as_ref(),
                real_rate: real_rate.as_ref(),
                inflation_rate: inflation_rate.as_ref(),
            })
        }
        "impairment-test" => {
            // Optional: the terminal value, and fair value less costs of
            // disposal where it can be measured.
            let terminal = optional(v, "terminal_value", Dec)?;
            let fair = optional(v, "fair_value_less_costs_of_disposal", Dec)?;
            engine::impairment_test(&engine::ImpairmentTestArgs {
                cash_flows: &a[0],
                terminal_value: terminal.as_ref(),
                discount_rate: &a[1],
                fair_value_less_costs_of_disposal: fair.as_ref(),
                assets: &a[2],
                revalued: &a[3],
                non_controlling_interest: &a[4],
                year: &a[5],
                scope_confirmed: &a[6],
            })
        }
        "consolidation-eliminations" => {
            engine::consolidation_eliminations(&engine::ConsolidationEliminationsArgs {
                parent: &a[0],
                subsidiaries: &a[1],
                intra_group_balances: &a[2],
                intra_group_transactions: &a[3],
                unrealised_profits: &a[4],
                tax_rate: &a[5],
                acquired_in_period: &a[6],
                fair_value_adjustments: &a[7],
                previously_held_interest: &a[8],
                ownership_changed: &a[9],
                intra_group_dividends: &a[10],
                year: &a[11],
                scope_confirmed: &a[12],
            })
        }
        "tofa-accruals" => {
            // Optional: the s 230-455 figures, which an individual omits.
            let turnover = optional(v, "aggregated_turnover", Dec)?;
            let assets = optional(v, "assets", Dec)?;
            let financial = optional(v, "financial_assets", Dec)?;
            engine::tofa_accruals(&engine::TofaAccrualsArgs {
                start: &a[0],
                end: &a[1],
                interval_months: &a[2],
                financial_benefits: &a[3],
                method: &a[4],
                approximation_confirmed: &a[5],
                accruals_chosen: &a[6],
                entity_type: &a[7],
                aggregated_turnover: turnover.as_ref(),
                assets: assets.as_ref(),
                financial_assets: financial.as_ref(),
                qualifying_security: &a[8],
                threshold_failed_earlier: &a[9],
                division_230_election: &a[10],
                elections: &a[11],
                year: &a[12],
                scope_confirmed: &a[13],
            })
        }
        "thin-capitalisation" => {
            // Optional: the inputs each test, exemption or carry-forward uses.
            let mut given = Vec::new();
            for (key, kind) in THIN_CAPITALISATION_OPTIONAL {
                if let Some(arg) = optional(v, key, kind)? {
                    given.push((key, arg));
                }
            }
            engine::thin_capitalisation(&engine::ThinCapitalisationArgs {
                test: &a[0],
                entity_class: &a[1],
                plantation_forestry_entity: &a[2],
                special_purpose_entity: &a[3],
                outward_investor_only: &a[4],
                associate_inclusive_debt_deductions: &a[5],
                debt_deductions: &a[6],
                year: &a[7],
                scope_confirmed: &a[8],
                given: &given,
            })
        }
        "debt-forgiveness" => engine::debt_forgiveness(&engine::DebtForgivenessArgs {
            debts: &a[0],
            tax_losses: &a[1],
            net_capital_losses: &a[2],
            expenditures: &a[3],
            cost_bases: &a[4],
            partnership: &a[5],
            attributable_income: &a[6],
            year: &a[7],
            scope_confirmed: &a[8],
        }),
        "leave-provisions" => engine::leave_provisions(&engine::LeaveProvisionsArgs {
            lines: &a[0],
            defined_benefit_plan: &a[1],
            plan_assets: &a[2],
            year: &a[3],
            scope_confirmed: &a[4],
        }),
        "long-service-leave" => {
            // Optional: why employment ends, and the hours a week for the hours.
            let reason = optional(v, "reason", Raw)?;
            let hours = optional(v, "hours_per_week", Dec)?;
            engine::long_service_leave(&engine::LongServiceLeaveArgs {
                jurisdiction: &a[0],
                start: &a[1],
                end: &a[2],
                excluded_days: &a[3],
                leave_taken: &a[4],
                status: &a[5],
                reason: reason.as_ref(),
                weekly_pay: &a[6],
                hours_per_week: hours.as_ref(),
                year: &a[7],
                scope_confirmed: &a[8],
            })
        }
        "foreign-income-conversion" => engine::foreign_income_conversion(&a[0], &a[1], &a[2]),
        "foreign-income-tax-offset" => {
            // Optional: the facts only the stated or worked limit takes.
            let given = engine::FITO_OPTIONAL.map(|key| {
                let kind = match key {
                    "residency_periods" => Json,
                    "eligible_pensioner" => Raw,
                    _ => Dec,
                };
                optional(v, key, kind)
            });
            let [a0, a1, a2, a3, a4, a5, a6, a7, a8] = given;
            let given = [a0?, a1?, a2?, a3?, a4?, a5?, a6?, a7?, a8?];
            engine::foreign_income_tax_offset(&engine::ForeignIncomeTaxOffsetArgs {
                foreign_tax_paid: &a[0],
                nane_foreign_tax: &a[1],
                limit_method: &a[2],
                year: &a[3],
                scope_confirmed: &a[4],
                optional: given.each_ref().map(Option::as_ref),
            })
        }
        // The COMMAND_ARGS lookup above refuses every unlisted command, so the
        // last listed one takes the catch-all arm.
        _ => {
            assert_eq!(command, "luxury-car-tax", "listed command");
            engine::luxury_car_tax(&engine::LctArgs {
                lines: &a[0],
                year: &a[1],
                scope_confirmed: &a[2],
            })
        }
    };
    let mut result = result.or_else(|e| refusal(e.code(), e.to_string()))?;
    engine::attach_source_quotes(command, v, &mut result);
    Ok(result)
}

#[cfg(all(test, feature = "full"))]
mod tests {
    use super::*;

    #[test]
    fn float_repr_matches_cpython_corpus() {
        // CPython 3.15's repr for doubles chosen to exercise ties between two
        // equally short spellings: bits in hex, then the repr.
        assert_eq!(float_repr(1.0 + 2f64.powi(-17)), "1.0000076293945312");
        let wrong: Vec<String> = include_str!("../tests/data/float_repr.txt")
            .lines()
            .filter_map(|line| {
                let (bits, expected) = line.split_once(' ').expect("bits and repr");
                let actual = float_repr(f64::from_bits(u64::from_str_radix(bits, 16).unwrap()));
                (actual != expected).then(|| format!("{bits}: python {expected}, rust {actual}"))
            })
            .collect();
        let shown = &wrong[..wrong.len().min(10)];
        assert!(wrong.is_empty(), "{} wrong: {shown:?}", wrong.len());
    }

    /// `takes` reads the catalogue's required inputs so that the FBT benefit
    /// worksheets' named inputs are taken; every other command's required
    /// inputs are its parameters, so no other command takes more than before.
    #[test]
    fn only_the_fbt_benefit_worksheets_take_inputs_beyond_their_parameters() {
        let named_only = [
            "fbt-loan",
            "fbt-meal-entertainment",
            "fbt-car-parking",
            "fbt-debt-waiver",
            "fbt-expense-payment",
            "fbt-property",
            "fbt-residual",
            "fbt-housing",
            "fbt-lafha",
            "fbt-board",
            "fbt-tax-exempt-body-entertainment",
        ];
        for (command, params) in COMMAND_ARGS {
            let extra: Vec<_> = crate::metadata::input_units(&command.replace('-', "_"))
                .into_iter()
                .filter(|(n, _)| !params.iter().any(|(p, _)| p == n))
                .collect();
            assert_eq!(
                extra.is_empty(),
                !named_only.contains(command),
                "{command} {extra:?}"
            );
        }
    }

    #[test]
    fn float_repr_keeps_the_shortest_spelling_when_the_nearest_does_not_read_back() {
        // 2**-1017: rounded to its shortest spelling's 16 digits, the exact value
        // reads ...044e-307, which is not the same double.
        let value = f64::from_bits(0x0060_0000_0000_0000);
        assert_ne!(format!("{value:.15e}").parse::<f64>(), Ok(value));
        assert_eq!(float_repr(value), "7.120236347223045e-307");
        assert_eq!(float_repr(f64::NAN), "nan");
    }
}

#[cfg(test)]
mod payg_withholding_tests {
    use super::*;

    #[test]
    fn evaluate_payg_withholding_validates_inputs_and_computes_schedule_1() {
        let valid = serde_json::json!({
            "earnings": "1500.00",
            "pay_period": "weekly",
            "scale": 2,
            "year": "2026-27",
            "scope_confirmed": true
        });
        let result = evaluate_payg_withholding(&valid).unwrap();
        assert_eq!(result["amounts"]["withholding"], "299.00");
        #[cfg(feature = "full")]
        assert_eq!(result, evaluate_coded("payg-withholding", &valid).unwrap());

        assert_eq!(
            evaluate_payg_withholding(&serde_json::json!([1]))
                .unwrap_err()
                .code,
            "input.not_object"
        );
        assert_eq!(
            evaluate_payg_withholding(&serde_json::json!({ "unknown": 1 }))
                .unwrap_err()
                .code,
            "input.field_unknown"
        );
        assert_eq!(
            evaluate_payg_withholding(&serde_json::json!({ "earnings": "1500" }))
                .unwrap_err()
                .code,
            "input.missing_field"
        );
        assert_eq!(
            evaluate_payg_withholding(&serde_json::json!({
                "earnings": "1500.00",
                "pay_period": "weekly",
                "scale": 2,
                "year": "2027-28",
                "scope_confirmed": true
            }))
            .unwrap_err()
            .code,
            "period.unsupported"
        );
        assert_eq!(crate::metadata::source_review("nope"), ("", ""));
        assert!(crate::metadata::supported_periods("nope").is_empty());
    }
}
