// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Frozen discovery is metadata, never a replacement calculation or dataset.
pub use crate::schema::validate_schema;
use serde_json::{Value, json};
use std::sync::LazyLock;

const WORKSHEET_COUNT_PLACEHOLDER: &str = "{worksheet_count}";
pub const BAS_GUIDANCE: &str = "\n- get_bas_preparation_checklist prepares a monthly or quarterly 2026-27 BAS checklist. Each result includes the source dates for its checks and due dates.\n";
pub const BUSINESS_DAYS_GUIDANCE: &str = "- calculate_business_days adds or counts Australian business days or lists confirmed, provisional and unresolved public holidays over (start_date, end_date] using payday-super-checker's verified holiday table in all_australia_payday_super or single_jurisdiction mode (use calc_payday_super_deadline or review_payday_super_contributions for statutory Payday Super deadlines).\n";
pub const PART_IVC_GUIDANCE: &str = "- calculate_part_ivc_objection_deadline calculates Part IVC objection deadlines for original and amended income tax assessments under TAA 1953 s 14ZW(1)(aa), (1B) and (1BA), refusing other decision types and distinguishing s 14ZW(2) extension-of-time requests.\n";
pub const PCG_2021_4_GUIDANCE: &str = "- score_pcg_2021_4_risk scores an individual professional practitioner's profit allocation risk zone under PCG 2021/4 using explicit Gateways 1 and 2 and the 2-factor or 3-factor scale (never scoring omitted Factor 3 as 0; Green zone is not a safe harbour).\n";

pub static CATALOGUE: LazyLock<Value> = LazyLock::new(|| {
    let mut catalogue: Value = serde_json::from_str(include_str!("../data/catalogue.v1.json"))
        .expect("reviewed embedded catalogue must be JSON");
    let engine = australian_tax_calculators::api::evaluate("worksheet-catalogue", &json!({}))
        .expect("embedded worksheet catalogue");
    derive_worksheet_counts(&mut catalogue, engine.as_object().expect("catalogue map"));
    let tools = catalogue["tools"].as_array_mut().expect("tools");
    let dates = tools
        .iter()
        .find(|t| t["name"] == "get_lodgment_due_dates")
        .expect("lodgment dates tool")
        .clone();
    tools.push(bas_checklist_tool(&dates));
    tools.push(business_days_tool(&dates));
    tools.push(part_ivc_tool(&dates));
    tools.push(pcg_2021_4_tool(&dates));
    let instructions = &mut catalogue["initialize"]["instructions"];
    *instructions = json!(format!(
        "{}{BAS_GUIDANCE}{BUSINESS_DAYS_GUIDANCE}{PART_IVC_GUIDANCE}{PCG_2021_4_GUIDANCE}",
        instructions.as_str().unwrap()
    ));
    catalogue
});

/// The native checklist and calendar share their entity, channel and fact vocabulary.
fn bas_checklist_input(input: &Value) -> Value {
    let props = &input["properties"];
    let mut facts = input["$defs"]["LodgmentFactsInput"].clone();
    // The native calendar also recognises this FBT fact. Only BAS facts affect BAS dates.
    facts["properties"]["on_fbt_client_list_by_21_may"] = json!({
        "type":["boolean","null"],"description":"FBT return fact. It has no effect on a BAS date."
    });
    json!({
        "type":"object", "additionalProperties":false,
        "$defs":{"LodgmentFactsInput":facts},
        "properties":{
            "period_end":{"type":"string","format":"date","description":"Last day of the reporting month or quarter in 2026-27.",
                "enum":["2026-07-31","2026-08-31","2026-09-30","2026-10-31","2026-11-30","2026-12-31",
                        "2027-01-31","2027-02-28","2027-03-31","2027-04-30","2027-05-31","2027-06-30"]},
            "reporting_cycle":{"type":"string","enum":["monthly","quarterly"]},
            "accounting_basis":{"type":"string","enum":["cash","accruals"]},
            "gst_reporting_method":{"type":"string","enum":["simpler_bas","full"]},
            "obligations":{"type":"array","uniqueItems":true,"items":{"enum":lodgment_calendar::api::OBLIGATIONS},"description":"Additional obligations supplied by the operator. Use an empty list for GST only."},
            "payg_instalment_method":{"enum":["amount","rate",null],"description":"Required when payg_instalments is selected. Otherwise omit or pass null."},
            "entity_type":props["entity_type"], "channel":props["channel"],
            "facts":{"anyOf":[{"$ref":"#/$defs/LodgmentFactsInput"},{"type":"null"}],
                "description":"Shared calendar facts. Omit unknown facts. Only facts relevant to this BAS can affect its dates."}
        },
        "required":["period_end","reporting_cycle","accounting_basis","gst_reporting_method","obligations","entity_type","channel"],
        "allOf":[
            {
                "if":{"properties":{"obligations":{"contains":{"const":"payg_instalments"}}}},
                "then":{"required":["payg_instalment_method"],"properties":{"payg_instalment_method":{"enum":["amount","rate"]}}},
                "else":{"properties":{"payg_instalment_method":{"type":"null"}}}
            },
            {
                "if":{"properties":{"reporting_cycle":{"const":"quarterly"}}},
                "then":{"properties":{"period_end":{"enum":["2026-09-30","2026-12-31","2027-03-31","2027-06-30"]}}},
                "else":{"properties":{"obligations":{"items":{"not":{"enum":["payg_instalments","fbt_instalments"]}}}}}
            }
        ]

    })
}

fn bas_checklist_tool(dates: &Value) -> Value {
    json!({
        "name": "get_bas_preparation_checklist",
        "title": "Get BAS preparation checklist",
        "description": "Prepare a checklist for one monthly or quarterly 2026-27 BAS for a GST-registered business. Supply the established obligations and reporting choices. Returns checks, records, labels, cited sources and due dates, including UNKNOWN where facts are missing. It does not calculate amounts, choose a method, lodge or pay.",
        "annotations": dates["annotations"],
        "inputSchema": bas_checklist_input(&dates["inputSchema"]),
        "outputSchema": {
            "type":"object",
            "$defs":{
                "LodgmentObligation":dates["outputSchema"]["$defs"]["LodgmentObligation"],
                "Source":{"type":"object","required":["url","section","page_updated","read"],"properties":{
                    "url":{"type":"string"},"section":{"type":"string"},"page_updated":{"type":"string"},"read":{"type":"string","format":"date"}
                }}
            },
            "properties":{
                "ok":{"const":true},"engine":{"const":"lodgment-calendar"},"engine_version":{"type":"string"},
                "calendar":{"const":"bas_preparation_checklist"},"schema":{"const":lodgment_calendar::api::SCHEMA},
                "request":{"type":"object"},"period":{"type":"string"},"facts_used":{"type":"object"},
                "due_dates":{"type":"array","items":{"$ref":"#/$defs/LodgmentObligation"}},
                "weekend_and_holiday_rule":{"type":"object","required":["text","sources"],"properties":{
                    "text":{"type":"string"},"sources":{"type":"array","items":{"$ref":"#/$defs/Source"}}
                }},
                "items":{"type":"array","items":{"type":"object","required":["id","obligation","step","labels","text","source"],"properties":{
                    "id":{"type":"string"},"obligation":{"type":"string"},"step":{"type":"string"},
                    "labels":{"type":"array","items":{"type":"string"}},"text":{"type":"string"},"source":{"$ref":"#/$defs/Source"}
                }}},
                "not_covered":{"type":"array","items":{"type":"string"}},"privacy":{"type":"string"},"warnings":{"type":"array","items":{"type":"string"}},
                "sources_read":{"type":"string","format":"date"}
            },
            "required":["ok","engine","engine_version","calendar","schema","request","period","facts_used","due_dates","weekend_and_holiday_rule","items","not_covered","privacy","warnings","sources_read"]
        }
    })
}

fn business_days_coverage_schema() -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["verified_from", "verified_until", "coverage_until"],
        "properties": {
            "verified_from": {"type": "string", "format": "date"},
            "verified_until": {"type": "string", "format": "date"},
            "coverage_until": {"type": "string", "format": "date"}
        }
    })
}

fn business_days_arithmetic_output_schema() -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "properties": {
            "ok": {"const": true},
            "engine": {"const": "payday-super-checker"},
            "engine_version": {"type": "string"},
            "law_content_date": {"type": "string", "format": "date"},
            "operation": {"type": "string", "enum": ["add", "count"]},
            "mode": {"type": "string", "enum": ["all_australia_payday_super", "single_jurisdiction"]},
            "jurisdiction": {"type": ["string", "null"]},
            "start_date": {"type": "string", "format": "date"},
            "end_date": {"type": "string", "format": "date"},
            "business_days": {"type": "integer", "minimum": 0},
            "interval_semantics": {"const": "start_date_excluded_end_date_included"},
            "regional_holiday_policy": {"const": "statewide_and_territory_wide_only_regional_excluded"},
            "holidays_skipped": {
                "type": "array",
                "items": {
                    "type": "object",
                    "additionalProperties": false,
                    "required": ["date", "name", "jurisdictions"],
                    "properties": {
                        "date": {"type": "string", "format": "date"},
                        "name": {"type": "string"},
                        "jurisdictions": {"type": "array", "items": {"type": "string"}}
                    }
                }
            },
            "calendar_coverage": business_days_coverage_schema(),
            "not_covered": {"type": "array", "items": {"type": "string"}},
            "caveats": {"type": "array", "items": {"type": "string"}}
        },
        "required": ["ok", "engine", "engine_version", "law_content_date", "operation", "mode", "jurisdiction", "start_date", "end_date", "business_days", "interval_semantics", "regional_holiday_policy", "holidays_skipped", "calendar_coverage", "not_covered", "caveats"]
    })
}

fn business_days_list_output_schema() -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "properties": {
            "ok": {"const": true},
            "engine": {"const": "payday-super-checker"},
            "engine_version": {"type": "string"},
            "law_content_date": {"type": "string", "format": "date"},
            "operation": {"const": "list_holidays"},
            "mode": {"type": "string", "enum": ["all_australia_payday_super", "single_jurisdiction"]},
            "jurisdiction": {"type": ["string", "null"]},
            "start_date": {"type": "string", "format": "date"},
            "end_date": {"type": "string", "format": "date"},
            "interval_semantics": {"const": "start_date_excluded_end_date_included"},
            "regional_holiday_policy": {"const": "statewide_and_territory_wide_only_regional_excluded"},
            "holidays": {
                "type": "array",
                "items": {
                    "type": "object",
                    "additionalProperties": false,
                    "required": ["date", "name", "jurisdictions", "status", "affects_business_days"],
                    "properties": {
                        "date": {"type": "string", "format": "date"},
                        "name": {"type": "string"},
                        "jurisdictions": {"type": "array", "items": {"type": "string"}},
                        "status": {"type": "string", "enum": ["confirmed", "provisional"]},
                        "affects_business_days": {"type": "boolean"}
                    }
                }
            },
            "unresolved_days": {
                "type": "array",
                "items": {
                    "type": "object",
                    "additionalProperties": false,
                    "required": ["date", "name", "jurisdictions", "reason", "affects_business_days"],
                    "properties": {
                        "date": {"type": "string", "format": "date"},
                        "name": {"type": "string"},
                        "jurisdictions": {"type": "array", "items": {"type": "string"}},
                        "reason": {"type": "string"},
                        "affects_business_days": {"type": "boolean"}
                    }
                }
            },
            "calendar_coverage": business_days_coverage_schema(),
            "not_covered": {"type": "array", "items": {"type": "string"}},
            "caveats": {"type": "array", "items": {"type": "string"}}
        },
        "required": ["ok", "engine", "engine_version", "law_content_date", "operation", "mode", "jurisdiction", "start_date", "end_date", "interval_semantics", "regional_holiday_policy", "holidays", "unresolved_days", "calendar_coverage", "not_covered", "caveats"]
    })
}

fn business_days_output_schema() -> Value {
    json!({
        "type": "object",
        "oneOf": [
            business_days_arithmetic_output_schema(),
            business_days_list_output_schema()
        ]
    })
}

fn business_days_input_schema() -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "properties": {
            "operation": {"type": "string", "enum": ["add", "count", "list_holidays"], "description": "Operation to run: 'add' adds business_days after start_date; 'count' counts business days in (start_date, end_date]; 'list_holidays' lists confirmed, provisional and unresolved public holidays in (start_date, end_date]."},
            "mode": {"type": "string", "enum": ["all_australia_payday_super", "single_jurisdiction"], "description": "Calendar mode: 'all_australia_payday_super' applies any state-wide or territory-wide public holiday; 'single_jurisdiction' applies only state/territory-wide holidays for the named jurisdiction."},
            "start_date": {"type": "string", "format": "date", "maxLength": 10, "description": "Start date in strict ISO YYYY-MM-DD format (excluded from the half-open interval)."},
            "business_days": {"type": ["integer", "null"], "minimum": 0, "maximum": 1000, "description": "Required non-negative integer when operation is 'add'; omit or pass null when operation is 'count' or 'list_holidays'."},
            "end_date": {"type": ["string", "null"], "format": "date", "maxLength": 10, "description": "Required strict ISO YYYY-MM-DD end date (included in the half-open interval) when operation is 'count' or 'list_holidays'; omit or pass null when operation is 'add'."},
            "jurisdiction": {"enum": ["ACT", "NSW", "NT", "QLD", "SA", "TAS", "VIC", "WA", null], "description": "Required Australian state or territory code when mode is 'single_jurisdiction'; omit or pass null when mode is 'all_australia_payday_super'."}
        },
        "required": ["operation", "mode", "start_date"],
        "allOf": [
            {
                "if": {"properties": {"operation": {"const": "add"}}},
                "then": {
                    "required": ["business_days"],
                    "properties": {
                        "business_days": {"type": "integer", "minimum": 0, "maximum": 1000},
                        "end_date": {"type": "null"}
                    }
                },
                "else": {
                    "required": ["end_date"],
                    "properties": {
                        "end_date": {"type": "string", "format": "date", "maxLength": 10},
                        "business_days": {"type": "null"}
                    }
                }
            },
            {
                "if": {"properties": {"mode": {"const": "single_jurisdiction"}}},
                "then": {
                    "required": ["jurisdiction"],
                    "properties": {
                        "jurisdiction": {"enum": ["ACT", "NSW", "NT", "QLD", "SA", "TAS", "VIC", "WA"]}
                    }
                },
                "else": {
                    "properties": {
                        "jurisdiction": {"type": "null"}
                    }
                }
            }
        ]
    })
}

fn business_days_tool(dates: &Value) -> Value {
    json!({
        "name": "calculate_business_days",
        "title": "Calculate Australian business days",
        "description": "General Australian business-day arithmetic and holiday listing over (start_date, end_date] (start_date excluded, end_date included) using payday-super-checker's verified public-holiday calendar. Supports 'add', 'count' and 'list_holidays' (returning confirmed, provisional and unresolved calendar entries) in all_australia_payday_super (SGAA 1992 s 6(1) national business days; excludes weekends and any state-wide or territory-wide holiday) or single_jurisdiction (one state or territory; regional show days excluded) mode. Refuses dates outside the verified holiday coverage window, and 'add'/'count' refuse unresolved holidays. It does not determine Payday Super contribution deadlines; use calc_payday_super_deadline for one contribution or review_payday_super_contributions for multiple related contributions.",
        "annotations": dates["annotations"],
        "inputSchema": business_days_input_schema(),
        "outputSchema": business_days_output_schema()
    })
}

fn part_ivc_output_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "ok": {"const": true},
            "engine": {"const": "australian-tax-calculators"},
            "engine_version": {"type": "string"},
            "assessment_type": {"type": "string", "enum": ["original_income_tax", "amended_income_tax"]},
            "income_year": {"type": "string"},
            "notice_given_date": {"type": "string", "format": "date"},
            "original_notice_given_date": {"type": ["string", "null"], "format": "date"},
            "review_period_years": {"type": "integer", "enum": [2, 4]},
            "review_period_basis": {"const": "caller_supplied_review_period"},
            "jurisdiction": {"type": ["string", "null"]},
            "provision": {"type": "string"},
            "ordinary_period_ends": {"type": "string", "format": "date"},
            "last_day_to_lodge": {"type": "string", "format": "date"},
            "weekend_extended": {"type": "boolean"},
            "public_holidays_checked": {"type": "boolean"},
            "public_holiday_extended": {"type": "boolean"},
            "public_holidays_applied": {"type": "array", "items": {"type": "object", "required": ["date", "name", "jurisdictions"], "properties": {"date": {"type": "string", "format": "date"}, "name": {"type": "string"}, "jurisdictions": {"type": "array", "items": {"type": "string"}}}}},
            "local_holidays_and_office_closures_confirmed": {"type": "boolean"},
            "amended_60_day_ends": {"type": ["string", "null"], "format": "date"},
            "original_period_ends": {"type": ["string", "null"], "format": "date"},
            "timeliness": {"anyOf": [{"type": "null"}, {"type": "object", "required": ["as_at_date", "status"], "properties": {"as_at_date": {"type": "string", "format": "date"}, "status": {"type": "string", "enum": ["WITHIN_TIME", "OUT_OF_TIME", "CONDITIONAL_PUBLIC_HOLIDAY_CHECK_REQUIRED"]}}}]},
            "extension_of_time_note": {"type": "string"},
            "caveats": {"type": "array", "items": {"type": "string"}}
        },
        "required": ["ok", "engine", "engine_version", "assessment_type", "income_year", "notice_given_date", "original_notice_given_date", "review_period_years", "review_period_basis", "jurisdiction", "provision", "ordinary_period_ends", "last_day_to_lodge", "weekend_extended", "public_holidays_checked", "public_holiday_extended", "public_holidays_applied", "local_holidays_and_office_closures_confirmed", "amended_60_day_ends", "original_period_ends", "timeliness", "extension_of_time_note", "caveats"]
    })
}

fn part_ivc_tool(dates: &Value) -> Value {
    json!({
        "name": "calculate_part_ivc_objection_deadline",
        "title": "Calculate Part IVC income tax objection deadline",
        "description": "Calculate the ordinary statutory Part IVC objection deadline for an original or amended income tax assessment under TAA 1953 s 14ZW(1)(aa), (1B) and (1BA) with TAA 1953 Schedule 1 s 388-52 (ITAA 1997 s 995-1) and Acts Interpretation Act 1901 ss 2G and 36(2) nationwide weekend and state/territory public-holiday rollover. Requires explicit caller-confirmed review_period_years (and explicit amended_before for amended assessments), refuses unsupported decision types (GST, FBT, private rulings, other decisions), requires explicit confirmation of no local holiday or office closure (AIA 1901 s 36(3)) for definitive OUT_OF_TIME, and distinguishes TAA 1953 s 14ZW(2) extension-of-time requests.",
        "annotations": dates["annotations"],
        "inputSchema": {
            "type": "object",
            "additionalProperties": false,
            "properties": {
                "assessment_type": {"type": "string", "enum": ["original_income_tax", "amended_income_tax"], "description": "Supported income tax assessment type: 'original_income_tax' or 'amended_income_tax' (other Part IVC decisions are refused)."},
                "income_year": {"type": "string", "maxLength": 7, "description": "Income year of the assessment as consecutive calendar years, e.g. '2025-26'."},
                "notice_given_date": {"type": "string", "format": "date", "maxLength": 10, "description": "Date the notice of assessment (or amended assessment) was given/served in strict ISO YYYY-MM-DD format; never derived from an issue date."},
                "review_period_years": {"type": "integer", "enum": [2, 4], "description": "Required caller-confirmed applicable objection review period (2 or 4 years under TAA 1953 s 14ZW(1)(aa) and ITAA 1936 s 170(1)); never inferred from taxpayer_classification."},
                "taxpayer_classification": {"enum": ["individual", "small_business_entity", "medium_business_entity", "other", null], "description": "Optional non-binding taxpayer context; never substitutes for or overrides review_period_years."},
                "jurisdiction": {"enum": ["ACT", "NSW", "NT", "QLD", "SA", "TAS", "VIC", "WA", null], "description": "Optional Australian state or territory context; nationwide state/territory public-holiday rollover under TAA 1953 Schedule 1 s 388-52 always applies regardless of jurisdiction."},
                "confirm_no_local_holiday_or_office_closure": {"type": ["boolean", "null"], "description": "Optional boolean (defaults to false) confirming no regional/local public holiday or qualifying office closure under AIA 1901 s 36(3) affects the deadline; must be true (with settled nationwide coverage) for definitive OUT_OF_TIME."},
                "original_notice_given_date": {"type": ["string", "null"], "format": "date", "maxLength": 10, "description": "Required strict ISO YYYY-MM-DD date notice of the assessment being amended was given when assessment_type is 'amended_income_tax'; omit or pass null otherwise."},
                "amended_before": {"type": ["boolean", "null"], "description": "Required explicit boolean for 'amended_income_tax' under TAA 1953 s 14ZW(1C) indicating whether the assessment being amended had itself been amended before; omit or pass null for 'original_income_tax'."},
                "first_notice_given_date": {"type": ["string", "null"], "format": "date", "maxLength": 10, "description": "Strict ISO YYYY-MM-DD date of the first assessment's notice, required under s 14ZW(1C) only when amended_before is true and review_period_years is 4."},
                "as_at_date": {"type": ["string", "null"], "format": "date", "maxLength": 10, "description": "Optional strict ISO YYYY-MM-DD evaluation date to classify timeliness as WITHIN_TIME, OUT_OF_TIME (when nationwide holidays are settled and confirm_no_local_holiday_or_office_closure is true) or CONDITIONAL_PUBLIC_HOLIDAY_CHECK_REQUIRED."}
            },
            "required": ["assessment_type", "income_year", "notice_given_date", "review_period_years"]
        },
        "outputSchema": part_ivc_output_schema()
    })
}

fn pcg_2021_4_output_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "ok": {"const": true},
            "engine": {"const": "australian-tax-calculators"},
            "engine_version": {"type": "string"},
            "income_year": {"type": ["string", "null"]},
            "status": {"type": "string", "enum": ["SCORED", "OUTSIDE_FRAMEWORK"]},
            "scope_confirmed": {"type": "boolean"},
            "gateway_outcome": {"type": "string", "enum": ["PASSED", "GATEWAY_FAILED", "SCOPE_NOT_CONFIRMED"]},
            "gateway_1_passed": {"type": "boolean"},
            "gateway_2_passed": {"type": "boolean"},
            "failed_gateways": {"type": "array", "items": {"type": "string", "enum": ["gateway_1", "gateway_2"]}},
            "scoring_scale": {"enum": ["2_factor", "3_factor", "paragraph_81_full_return", null]},
            "risk_zone": {"enum": ["green", "amber", "red", null]},
            "risk_level": {"enum": ["low", "moderate", "high", null]},
            "percentages": {"anyOf": [{"type": "null"}, {"type": "object", "required": ["returned", "effective_tax_rate", "benchmark_share"], "properties": {"returned": {"type": "string"}, "effective_tax_rate": {"type": ["string", "null"]}, "benchmark_share": {"type": ["string", "null"]}}}]},
            "scores": {"anyOf": [{"type": "null"}, {"type": "object", "required": ["factor_1", "factor_2", "factor_3", "aggregate"], "properties": {"factor_1": {"type": "integer"}, "factor_2": {"type": ["integer", "null"]}, "factor_3": {"type": ["integer", "null"]}, "aggregate": {"type": ["integer", "null"]}}}]},
            "steps": {"type": "array", "items": {"type": "object", "required": ["id", "authority", "working"], "properties": {"id": {"type": "string"}, "authority": {"type": "string"}, "working": {"type": "string"}}}},
            "summary": {"type": "string"},
            "caveats": {"type": "array", "items": {"type": "string"}}
        },
        "required": ["ok", "engine", "engine_version", "income_year", "status", "scope_confirmed", "gateway_outcome", "gateway_1_passed", "gateway_2_passed", "failed_gateways", "scoring_scale", "risk_zone", "risk_level", "percentages", "scores", "steps", "summary", "caveats"]
    })
}

fn pcg_2021_4_tool(dates: &Value) -> Value {
    json!({
        "name": "score_pcg_2021_4_risk",
        "title": "Score PCG 2021/4 professional firm profit allocation risk",
        "description": "Score an individual professional practitioner's (IPP's) profit allocation risk zone under ATO PCG 2021/4 (Table 1 and Table 2, 2022-23 to 2026-27). Requires explicit boolean scope_confirmed confirming all 4 non-gateway PCG 2021/4 para 28 conditions (which with Gateways 1 and 2 form the 6 para 28 criteria): (1) the IPP provides professional services to clients of the firm or is actively involved in managing the firm, (2) the IPP is an equity holder in the firm (directly or through an associated entity) with a legal or beneficial interest and entitlement to share in firm profits, (3) the firm's structure is legally effective, and (4) the income is not subject to PSI rules under ITAA 1997 Part 2-42 (Divisions 85-86); plus Gateways 1 (paras 39-46) and 2 (paras 47-59). Failing any returns OUTSIDE_FRAMEWORK with no risk zone. Evaluates 2-factor vs 3-factor thresholds without ever scoring an omitted Factor 3 as 0, applies paragraph 81 for 100% IPP return without requiring Factor 2, and states that Green zone is not a safe harbour.",
        "annotations": dates["annotations"],
        "inputSchema": {
            "type": "object",
            "additionalProperties": false,
            "properties": {
                "scope_confirmed": {"type": "boolean", "description": "Required explicit boolean confirming all 4 non-gateway PCG 2021/4 paragraph 28 eligibility conditions (which with Gateways 1 and 2 form the 6 paragraph 28 criteria): (1) the IPP provides professional services to clients of the firm or is actively involved in managing the firm; (2) the IPP is an equity holder in the firm (directly or through an associated entity) with a legal or beneficial interest and entitlement to share in firm profits; (3) the firm's structure is legally effective; and (4) the income is not subject to the personal services income (PSI) rules under ITAA 1997 Part 2-42 (Divisions 85-86). Passing false returns OUTSIDE_FRAMEWORK."},
                "gateway_1_passed": {"type": "boolean", "description": "Required explicit boolean: true if the arrangement satisfies PCG 2021/4 Gateway 1 (commercial rationale, paras 39-46); false places it outside the framework."},
                "gateway_2_passed": {"type": "boolean", "description": "Required explicit boolean: true if the arrangement satisfies PCG 2021/4 Gateway 2 (no high-risk features, paras 47-59); false places it outside the framework."},
                "ipp_profit_share_pct": {"type": ["number", "null"], "minimum": 0, "maximum": 100, "description": "Factor 1 percentage (0 to 100, up to 2 decimal places): proportion of profit entitlement from the whole of firm group returned in the hands of the IPP. Required when scope and both gateways pass."},
                "effective_tax_rate_pct": {"type": ["number", "null"], "minimum": 0, "maximum": 100, "description": "Factor 2 percentage (0 to 100, up to 2 decimal places): total effective tax rate on firm income for the IPP and associated entities. Required when scope and gateways pass and ipp_profit_share_pct < 100; optional under paragraph 81 when ipp_profit_share_pct == 100."},
                "benchmark_remuneration_pct": {"type": ["number", "null"], "minimum": 0, "maximum": 10000, "description": "Optional Factor 3 percentage (0 to 10000, up to 2 decimal places): IPP remuneration as a percentage of the commercial benchmark. Omit or pass null to evaluate on the 2-factor scale (never scored as 0)."},
                "income_year": {"enum": ["2022-23", "2023-24", "2024-25", "2025-26", "2026-27", null], "description": "Optional income year in 2022-23 to 2026-27 (PCG 2021/4 applies from 1 July 2022); passed directly to the engine."}
            },
            "required": ["scope_confirmed", "gateway_1_passed", "gateway_2_passed"]
        },
        "outputSchema": pcg_2021_4_output_schema()
    })
}

fn derive_worksheet_counts(catalogue: &mut Value, engine_kinds: &serde_json::Map<String, Value>) {
    let tool = catalogue["tools"]
        .as_array_mut()
        .and_then(|tools| {
            tools
                .iter_mut()
                .find(|t| t["name"] == "calculate_tax_worksheet")
        })
        .expect("calculate_tax_worksheet tool");
    let count = tool["inputSchema"]["properties"]["facts"]["discriminator"]["mapping"]
        .as_object()
        .expect("calculate_tax_worksheet discriminator mapping")
        .keys()
        .filter(|kind| engine_kinds.contains_key(*kind))
        .count()
        .to_string();
    substitute_count(&mut tool["description"], &count);
    substitute_count(&mut catalogue["initialize"]["instructions"], &count);
}

fn substitute_count(slot: &mut Value, count: &str) {
    let text = slot.as_str().expect("worksheet count text");
    debug_assert!(text.contains(WORKSHEET_COUNT_PLACEHOLDER));
    *slot = Value::String(text.replace(WORKSHEET_COUNT_PLACEHOLDER, count));
}

pub fn tool(name: &str) -> Option<&'static Value> {
    CATALOGUE["tools"]
        .as_array()?
        .iter()
        .find(|t| t["name"] == name)
}

pub fn check_arguments(name: &str, args: &Value) -> Result<(), String> {
    let spec = tool(name).ok_or_else(|| format!("Unknown tool: {name}"))?;
    let properties = spec["inputSchema"]["properties"].as_object().unwrap();
    let args = args.as_object().ok_or("arguments must be an object")?;
    let mut unknown: Vec<_> = args
        .keys()
        .filter(|k| !properties.contains_key(*k))
        .cloned()
        .collect();
    unknown.sort();
    if !unknown.is_empty() {
        return Err(format!(
            "{name}: unsupported arguments: {}",
            unknown.join(", ")
        ));
    }
    Ok(())
}

/// Output models permit additional engine fields but validate declared values.
pub fn validate_output(name: &str, result: &Value) -> Result<(), String> {
    let spec = tool(name).ok_or("Unknown tool")?;
    validate_schema(&spec["outputSchema"], result)
        .map_err(|e| format!("Invalid output for {name}: {e}"))
}

pub fn success(result: Value) -> Value {
    json!({"content":[{"type":"text","text":serde_json::to_string_pretty(&result).unwrap()}],
           "structuredContent":result,"isError":false,"resultType":"complete"})
}

pub fn error(message: String) -> Value {
    json!({"content":[{"type":"text","text":message}],"isError":true,"resultType":"complete"})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worksheet_count_is_derived_from_advertised_catalogue() {
        let served = crate::adapters::tax::advertised_worksheets()
            .unwrap()
            .as_object()
            .unwrap()
            .len();
        let instructions = CATALOGUE["initialize"]["instructions"].as_str().unwrap();
        let description = tool("calculate_tax_worksheet").unwrap()["description"]
            .as_str()
            .unwrap();
        assert!(instructions.contains(&format!("covers {served} bounded worksheets")));
        assert!(description.contains(&format!(
            "Calculate one of {served} bounded tax and super worksheets"
        )));
        assert!(!instructions.contains("fourteen"));
        assert!(!description.contains("fourteen"));
        assert!(!instructions.contains(WORKSHEET_COUNT_PLACEHOLDER));
        assert!(!description.contains(WORKSHEET_COUNT_PLACEHOLDER));
    }

    #[test]
    fn derive_worksheet_counts_tracks_catalogue_changes() {
        let mut mapping = serde_json::Map::new();
        let mut engine_kinds = serde_json::Map::new();
        for i in 0..70 {
            let kind = format!("kind_{i}");
            mapping.insert(kind.clone(), json!(format!("#/$defs/Kind{i}")));
            engine_kinds.insert(kind, json!({}));
        }
        engine_kinds.insert("unadvertised_kind".into(), json!({}));
        let mut catalogue = json!({
            "initialize": {
                "instructions": "covers {worksheet_count} bounded worksheets"
            },
            "tools": [{
                "name": "calculate_tax_worksheet",
                "description": "Calculate one of {worksheet_count} bounded tax and super worksheets.",
                "inputSchema": {
                    "properties": {
                        "facts": {
                            "discriminator": {
                                "mapping": mapping
                            }
                        }
                    }
                }
            }]
        });
        derive_worksheet_counts(&mut catalogue, &engine_kinds);
        assert_eq!(
            catalogue["initialize"]["instructions"],
            "covers 70 bounded worksheets"
        );
        assert_eq!(
            catalogue["tools"][0]["description"],
            "Calculate one of 70 bounded tax and super worksheets."
        );
    }

    #[test]
    fn validate_output_rejects_unknown_tool_and_invalid_payload() {
        assert_eq!(
            validate_output("unknown_tool", &json!({})),
            Err("Unknown tool".into())
        );
        assert!(
            validate_output("refuse_div7a", &json!({"ok": "bad"}))
                .unwrap_err()
                .starts_with("Invalid output for refuse_div7a:")
        );
    }
}
