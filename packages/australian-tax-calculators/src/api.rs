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

mod values;
pub use values::arg;
#[cfg(feature = "full")]
mod derived;
#[cfg(feature = "full")]
pub(crate) mod sheets;
#[cfg(feature = "full")]
use derived::DERIVED;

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

/// The parameters of the worksheets that take one pay's earnings on a scale.
const PAY_ARGS: &[(&str, Kind); 5] = &[
    ("earnings", Dec),
    ("pay_period", Raw),
    ("scale", Raw),
    ("year", Raw),
    ("scope_confirmed", Raw),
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
    let mut out: Vec<&'static str> = sheets::ALL.iter().map(|entry| entry.command.name).collect();
    out.push("worksheet-catalogue");
    out.push("periods");
    out.push("derive");
    out.push("personal-tax-estimate");
    out.push("dgr-check");
    out.push("charity-check");
    out.push("fbt-return");
    out
}

fn only(command: &str, v: &Value, known: impl Fn(&str) -> bool) -> Result<()> {
    let mut keys = v.as_object().into_iter().flat_map(|o| o.keys());
    match keys.find(|k| !known(k)) {
        Some(key) => refusal(
            "input.field_unknown",
            format!("{key} is not an input of {command}"),
        ),
        None => Ok(()),
    }
}

/// `derive`: `{"command", "input"}` gives the command's result with the step
/// behind each amount. A refused input gives the command's own refusal.
#[cfg(feature = "full")]
fn derive(v: &Value) -> Result<Value> {
    only("derive", v, |key| matches!(key, "command" | "input"))?;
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

/// `payg-withholding`'s optional inputs, which `upward-variation-withholding`
/// takes too: each is absent unless the payee's declarations call for it.
const PAY_OPTIONAL: [(&str, Kind); 4] = [
    ("foreign_resident", Raw),
    ("tax_offsets", Dec),
    ("medicare_adjustment_children", Raw),
    ("extra_pay_withholding", Raw),
];

fn payg_option_args(v: &Value) -> Result<[Option<Arg>; 4]> {
    optional_array(PAY_OPTIONAL, |(key, kind)| optional(v, key, kind))
}

fn payg_options([foreign, offsets, children, extra]: &[Option<Arg>; 4]) -> engine::PaygOptions<'_> {
    engine::PaygOptions {
        foreign_resident: foreign.as_ref(),
        tax_offsets: offsets.as_ref(),
        medicare_adjustment_children: children.as_ref(),
        extra_pay_withholding: extra.as_ref(),
    }
}

/// All N fields must parse before the array can leave this function.
fn required<const N: usize>(v: &Value, fields: &[(&str, Kind); N]) -> Result<[Arg; N]> {
    let mut values = [const { Arg::Json(Value::Null) }; N];
    for (slot, &(key, kind)) in values.iter_mut().zip(fields) {
        *slot = argument(v, key, kind)?;
    }
    Ok(values)
}

fn optional_array<K, const N: usize>(
    keys: [K; N],
    read: impl Fn(K) -> Result<Option<Arg>>,
) -> Result<[Option<Arg>; N]> {
    let mut values = [const { None }; N];
    for (slot, key) in values.iter_mut().zip(keys) {
        *slot = read(key)?;
    }
    Ok(values)
}

fn engine_error(e: engine::Error) -> Refusal {
    Refusal::new(e.code(), e.to_string())
}

fn argument(v: &Value, key: &str, kind: Kind) -> Result<Arg> {
    let Some(value) = v.get(key) else {
        return refusal("input.missing_field", format!("{key} is required"));
    };
    read_value(value, key, kind)
}

fn read_value(value: &Value, key: &str, kind: Kind) -> Result<Arg> {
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
fn optional(v: &Value, key: &str, kind: Kind) -> Result<Option<Arg>> {
    v.get(key)
        .map(|value| read_value(value, key, kind))
        .transpose()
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

#[cfg(feature = "full")]
pub(crate) fn takes(command: &str, key: &str) -> bool {
    sheets::find(command).is_some_and(|entry| entry.accepts(key))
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
    let fields = engine::DOWNSIZER_INPUTS.map(|key| (key, kind(key)));
    required(v, &fields).map(Some)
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
fn contribution_caps_by_year(v: &Value, entry: &sheets::Entry) -> Result<Value> {
    let command = entry.command.name;
    let params = entry.command.params;
    let mut keys = v.as_object().into_iter().flat_map(|o| o.keys());
    if let Some(key) = keys.find(|k| *k == "unused_concessional_cap" || !entry.accepts(k)) {
        return refusal(
            "input.field_unknown",
            format!("{key} is not an input of {command} when it works out the unused cap by year"),
        );
    }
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
        .map_err(engine_error)
}

/// Validate a JSON object for `payg-withholding` and run the worksheet
/// without linking the rest of the CLI's command dispatch.
pub fn evaluate_payg_withholding(v: &Value) -> Result<Value> {
    validate(v)?;
    only("payg-withholding", v, |key| {
        PAY_ARGS
            .iter()
            .chain(&PAY_OPTIONAL)
            .any(|(name, _)| *name == key)
    })?;
    payg(v)
}

fn validate(v: &Value) -> Result<()> {
    if !v.is_object() {
        return refusal("input.not_object", "input must be a JSON object");
    }
    int_limit(v)
}

fn payg(v: &Value) -> Result<Value> {
    let [earnings, period, scale, year, confirmed] = &required(v, PAY_ARGS)?;
    let options = payg_option_args(v)?;
    engine::payg_withholding(
        earnings,
        period,
        scale,
        year,
        confirmed,
        &payg_options(&options),
    )
    .map_err(engine_error)
}

/// Run one JSON stdin command: the result value, or the refusal message.
#[cfg(feature = "full")]
pub fn evaluate(command: &str, v: &Value) -> std::result::Result<Value, String> {
    evaluate_coded(command, v).map_err(|refusal| refusal.message)
}

/// [`evaluate`], keeping each refusal's stable code beside its message.
#[cfg(feature = "full")]
pub fn evaluate_coded(command: &str, v: &Value) -> Result<Value> {
    validate(v)?;
    match command {
        "worksheet-catalogue" => {
            only(command, v, |_| false)?;
            Ok(engine::worksheet_catalogue())
        }
        "derive" => derive(v),
        "personal-tax-estimate" => crate::estimate::compose(v),
        "dgr-check" => crate::dgr::check(v),
        "charity-check" => crate::charity::check(v),
        "fbt-return" => crate::fbt_return::compose(v),
        "periods" => periods(v),
        _ => evaluate_worksheet(command, v),
    }
}

#[cfg(feature = "full")]
fn periods(v: &Value) -> Result<Value> {
    only("periods", v, |key| key == "kind")?;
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
    Ok(engine::periods(kind))
}

#[cfg(feature = "full")]
fn evaluate_worksheet(command: &str, v: &Value) -> Result<Value> {
    let Some(entry) = sheets::find(command) else {
        return refusal("command.unknown", format!("unknown command {command}"));
    };
    if command == "contribution-caps" && CARRY_FORWARD_INPUTS.iter().any(|k| v.get(k).is_some()) {
        return contribution_caps_by_year(v, entry);
    }
    only(command, v, |key| entry.accepts(key))?;
    let sheet = entry.command;
    let mut result = (sheet.run)(sheet, v)?;
    engine::attach_source_quotes(command, v, &mut result);
    Ok(result)
}

#[cfg(test)]
mod tests;
