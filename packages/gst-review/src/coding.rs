// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use crate::decimal::Decimal;
use crate::{
    Result, VERSION, array, categories, codes, constants, date, field, line_id, money,
    optional_date, pytext, repr, truth,
};
use jiff::civil::Date;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap};

#[derive(Clone)]
pub struct Registration {
    pub registered_from: Option<Date>,
    pub registered_to: Option<Date>,
}
impl Registration {
    pub fn covers(&self, day: Date) -> bool {
        self.registered_from.is_some_and(|start| day >= start)
            && self.registered_to.is_none_or(|end| day <= end)
    }
}
struct BankLine<'a> {
    raw: &'a Value,
    id: &'a str,
    entity: &'a str,
    date: Date,
    amount: Decimal,
}

pub fn review(input: &Value) -> Result<Value> {
    crate::decimal::with_precision(40, || review_inner(input))
}
#[expect(
    clippy::too_many_lines,
    reason = "cohesive GST coding review orchestrator"
)]
fn review_inner(input: &Value) -> Result<Value> {
    let window_value = input.get("match_window_days").cloned().unwrap_or(json!(3));
    let window = window_value
        .as_i64()
        .filter(|n| (0..=31).contains(n))
        .ok_or("match_window_days must be an integer from 0 to 31.")?;
    let codes = codes(input, "gst_codes", "coding", "DEFAULT_GST_CODES")?;
    categories(
        codes,
        &["taxable", "gst_free", "input_taxed", "outside_gst"],
        "GST treatments",
    )?;
    let registrations = input
        .get("registrations")
        .and_then(Value::as_object)
        .ok_or("registrations must be an object")?;
    let mut registered = BTreeMap::new();
    for (entity, r) in registrations {
        if !r.is_object() || r.get("registered_from").is_none() {
            return Err(format!(
                "Registration {} must be an object with registered_from.",
                pytext::repr(entity)
            ));
        }
        let start = field(r, "registered_from");
        let end = field(r, "registered_to");
        if !optional_date(start) || !optional_date(end) {
            return Err(format!(
                "Registration dates for {} must be dates or None.",
                pytext::repr(entity)
            ));
        }
        let start = date(start);
        let end = date(end);
        if end.is_some_and(|end| start.is_none_or(|start| end < start)) {
            return Err(format!(
                "Registration for {} ends before it starts.",
                pytext::repr(entity)
            ));
        }
        registered.insert(
            entity.as_str(),
            Registration {
                registered_from: start,
                registered_to: end,
            },
        );
    }
    let mut lines = Vec::new();
    let mut seen = BTreeSet::new();
    for raw in array(input, "lines")? {
        let id = field(raw, "id");
        let id_text = line_id(id, &mut seen)?;
        let entity = field(raw, "entity");
        let entity_text = entity
            .as_str()
            .filter(|s| registered.contains_key(s))
            .ok_or_else(|| format!("No registration facts for entity {}.", repr(entity)))?;
        let day =
            date(field(raw, "date")).ok_or_else(|| format!("Line {} needs a date.", repr(id)))?;
        let amount = money(field(raw, "amount")).ok_or_else(|| {
            format!(
                "Line {} amount must be a finite Decimal, at most 2 decimal places and 1e12.",
                repr(id)
            )
        })?;
        let confirmed = raw.get("confirmed").unwrap_or(&Value::Bool(false));
        let supplier = field(raw, "supplier_registered");
        if !confirmed.is_boolean() || !(supplier.is_boolean() || supplier.is_null()) {
            return Err(format!("Line {} flags must be booleans.", repr(id)));
        }
        let abn = field(raw, "supplier_abn");
        if !(abn.is_string() || abn.is_null()) {
            return Err(format!(
                "Line {} supplier_abn must be a string or None.",
                repr(id)
            ));
        }
        if confirmed == &Value::Bool(true)
            && !(truth(field(raw, "account")) && truth(field(raw, "gst_code")))
        {
            return Err(format!(
                "Line {} is confirmed without an account and GST code.",
                repr(id)
            ));
        }
        lines.push(BankLine {
            raw,
            id: id_text,
            entity: entity_text,
            date: day,
            amount,
        });
    }
    let counterparts = matching(&lines, window)?;
    let states = constants()["coding"]["STATES"].as_array().unwrap();
    let mut counts: Map<String, Value> = states
        .iter()
        .map(|s| (s.as_str().unwrap().into(), json!(0)))
        .collect();
    let mut reviewed = Vec::new();
    for line in &lines {
        let counterpart = counterparts.get(line.id);
        let (state, reason, sections) = state(line, &registered[line.entity], codes, counterpart)?;
        let count = counts[state].as_u64().unwrap();
        counts.insert(state.into(), json!(count + 1));
        reviewed.push(json!({"id":line.id,"entity":line.entity,"date":line.date.to_string(),"amount":line.amount.to_sci_string(),"state":state,"reason":reason,"counterpart":counterpart,"sections":sections}));
    }
    let entities: BTreeSet<_> = lines.iter().map(|l| l.entity).collect();
    let registrations:Map<String,Value>=entities.into_iter().map(|entity|{
        let r=&registered[entity];
        (entity.into(),json!({"registered_from":r.registered_from.map(|d|d.to_string()),"registered_to":r.registered_to.map(|d|d.to_string())}))
    }).collect();
    let mut warnings = vec![
        "Registration dates, coding and supplier status are the caller's facts and are not independently verified.",
        "Review aid only, not advice, an assessment or a lodgment. Obtain human review.",
    ];
    if lines
        .iter()
        .any(|l| l.raw.get("supplier_abn").is_some_and(Value::is_string))
    {
        warnings.push(ABN_NOT_ESTABLISHED);
    }
    Ok(
        json!({"ok":true,"engine":"gst-review","engine_version":VERSION,"review":"gst_coding","lines":reviewed,"counts":counts,
        "facts_used":{"registrations":registrations,"match_window_days":window,"gst_codes":codes},
        "not_decided":constants()["coding"]["NOT_DECIDED"],"sources":[constants()["coding"]["GST_ACT"]],"source_checked":constants()["coding"]["SOURCE_CHECKED"],
        "warnings":warnings}),
    )
}
/// The wording of Aus Accounting MCP's `validate_abn` (`identifiers.py`).
const ABN_NOT_ESTABLISHED: &str = "A valid check digit shows only that the digits pass the arithmetic ABN Lookup publishes. It proves neither that the number was issued to anyone or is active, nor that an entity is registered in the Australian Business Register or registered for GST. ABN Lookup (https://abr.business.gov.au) shows an ABN's status and if and when an entity is registered for GST.";
/// ABN Lookup's 'Format of the ABN' test (https://abr.business.gov.au/Help/AbnFormat):
/// subtract 1 from the first digit, weight the 11 digits, and the sum must divide by 89.
/// As in `identifiers.py`, only ASCII digits and spaces are accepted, because stripping
/// anything else could turn a malformed ABN into a different, valid one, and a leading
/// zero fails because 1 cannot be subtracted from it.
fn abn_check_digit_valid(text: &str) -> bool {
    const WEIGHTS: [u32; 11] = [10, 1, 3, 5, 7, 9, 11, 13, 15, 17, 19];
    if !text.bytes().all(|b| b.is_ascii_digit() || b == b' ') {
        return false;
    }
    let digits: Vec<u32> = text
        .bytes()
        .filter(u8::is_ascii_digit)
        .map(|b| u32::from(b - b'0'))
        .collect();
    if digits.len() != 11 || digits[0] == 0 {
        return false;
    }
    let total: u32 = digits.iter().zip(WEIGHTS).map(|(d, w)| d * w).sum();
    // Subtracting 1 from the first digit takes its weight off the sum once.
    (total - WEIGHTS[0]).is_multiple_of(89)
}
fn nearest_counterpart(
    line: &BankLine<'_>,
    bucket: &[usize],
    lines: &[BankLine<'_>],
    is_matched: &[bool],
    window: i64,
) -> Option<usize> {
    let day_offset = |i: usize| i64::from((lines[i].date - line.date).get_days());
    let lo = bucket.partition_point(|&i| day_offset(i) < -window);
    let hi = lo + bucket[lo..].partition_point(|&i| day_offset(i) <= window);
    let mut nearest: Option<(usize, i64)> = None;
    for &i in &bucket[lo..hi] {
        let other = &lines[i];
        let gap = day_offset(i).abs();
        if !is_matched[i]
            && other.entity != line.entity
            && gap <= window
            && nearest.is_none_or(|(best_i, best_gap)| (gap, i) < (best_gap, best_i))
        {
            nearest = Some((i, gap));
        }
    }
    nearest.map(|(i, _)| i)
}

/// Exact integer cents for a finite value with exponent >= -2 fitting in `i128`.
fn exact_cents(amount: &Decimal) -> Option<i128> {
    if !amount.is_finite() || amount.exponent() < -2 {
        return None;
    }
    if amount.is_zero() {
        return Some(0);
    }
    if amount.adjusted() > 36 {
        return None;
    }
    let digits: String = amount
        .fixed(2, false)
        .bytes()
        .filter(|&b| b != b'.')
        .map(char::from)
        .collect();
    digits.parse::<i128>().ok().filter(|&c| c != i128::MIN)
}

fn matching(lines: &[BankLine<'_>], window: i64) -> Result<BTreeMap<String, String>> {
    let mut by_amount: HashMap<i128, Vec<usize>> = HashMap::new();
    let mut amounts: Vec<i128> = Vec::with_capacity(lines.len());
    for (i, line) in lines.iter().enumerate() {
        let cents = exact_cents(&line.amount)
            .ok_or_else(|| "amount exceeds exact cents range".to_string())?;
        amounts.push(cents);
        if cents != 0 {
            by_amount.entry(cents).or_default().push(i);
        }
    }
    for bucket in by_amount.values_mut() {
        bucket.sort_by_key(|&i| (lines[i].date, i));
    }
    let mut matched = BTreeMap::new();
    let mut is_matched = vec![false; lines.len()];
    for (idx, line) in lines.iter().enumerate() {
        let target = -amounts[idx];
        if is_matched[idx] || target == 0 {
            continue;
        }
        let Some(bucket) = by_amount.get(&target) else {
            continue;
        };
        if let Some(i) = nearest_counterpart(line, bucket, lines, &is_matched, window) {
            is_matched[idx] = true;
            is_matched[i] = true;
            matched.insert(line.id.into(), lines[i].id.into());
            matched.insert(lines[i].id.into(), line.id.into());
        }
    }
    Ok(matched)
}
#[expect(
    clippy::too_many_lines,
    reason = "cohesive GST coding state transition handler"
)]
fn state(
    line: &BankLine<'_>,
    registration: &Registration,
    codes: &Map<String, Value>,
    counterpart: Option<&String>,
) -> Result<(&'static str, String, Vec<&'static str>)> {
    let stored = field(line.raw, "gst_code");
    let code = if stored.is_null() {
        field(line.raw, "suggested_gst_code")
    } else {
        stored
    };
    if !code.is_null() && !code.as_str().is_some_and(|s| codes.contains_key(s)) {
        return Ok((
            "unknown_gst_code",
            format!(
                "GST code {} is not in the code table, so its treatment is unknown.",
                repr(code)
            ),
            vec![],
        ));
    }
    if code.as_str().is_some_and(|s| codes[s] == "taxable") {
        if !registration.covers(line.date) {
            return Ok((
                "gst_differs_from_registration",
                format!(
                    "Coded {}, which charges or claims GST, but {} is not registered for GST on {}. A taxable supply and a creditable acquisition each need the entity registered or required to be registered.",
                    repr(code),
                    line.entity,
                    line.date
                ),
                vec!["GST Act s 9-5(d)", "GST Act s 11-5(d)"],
            ));
        }
        if crate::arithmetic(line.amount.lt(&Decimal::from_int(0)))?
            && field(line.raw, "supplier_registered") == &Value::Bool(false)
        {
            return Ok((
                "gst_differs_from_registration",
                format!(
                    "Coded {}, which claims GST, but the supplier is recorded as not registered. A supply by an entity that is neither registered nor required to be registered is not a taxable supply, so no input tax credit arises.",
                    repr(code)
                ),
                vec!["GST Act s 9-5(d)", "GST Act s 11-5(b)"],
            ));
        }
    }
    if let Some(abn) = field(line.raw, "supplier_abn").as_str()
        && !abn_check_digit_valid(abn)
    {
        return Ok((
            "supplier_abn_invalid",
            format!(
                "Supplier ABN {} fails the ABN format and check digit test ABN Lookup publishes, so it is not a valid ABN as written. Check it against its source.",
                pytext::repr(abn)
            ),
            vec![],
        ));
    }
    if let Some(counterpart) = counterpart {
        return Ok((
            "between_entities",
            format!(
                "Opposite amount on line {} of another entity within the match window: likely a transfer between entities, not income or expense.",
                pytext::repr(counterpart)
            ),
            vec![],
        ));
    }
    if field(line.raw, "confirmed") == &Value::Bool(true) {
        return Ok(("coded", "Coding confirmed.".into(), vec![]));
    }
    if [
        "account",
        "gst_code",
        "suggested_account",
        "suggested_gst_code",
    ]
    .iter()
    .any(|key| truth(field(line.raw, key)))
    {
        return Ok((
            "suggested",
            "Coding proposed but not confirmed.".into(),
            vec![],
        ));
    }
    Ok((
        "nothing_suggested",
        "No account or GST code proposed.".into(),
        vec![],
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line<'a>(
        raw: &'a Value,
        id: &'a str,
        entity: &'a str,
        day: &str,
        amt: &str,
    ) -> BankLine<'a> {
        BankLine {
            raw,
            id,
            entity,
            date: Date::strptime("%Y-%m-%d", day).unwrap(),
            amount: Decimal::parse(amt).unwrap(),
        }
    }

    #[test]
    fn matching_preserves_earliest_index_tie_break_and_mixed_scales() {
        let empty = json!({});
        let lines = vec![
            line(&empty, "a", "E1", "2026-07-10", "100"),
            line(&empty, "b", "E2", "2026-07-12", "-100.00"),
            line(&empty, "c", "E2", "2026-07-08", "-1E+2"),
            line(&empty, "d", "E1", "2026-07-10", "0"),
            line(&empty, "e", "E2", "2026-07-10", "-0.00"),
            line(&empty, "f", "E1", "2026-07-10", "50.00"),
            line(&empty, "g", "E1", "2026-07-10", "-50.00"),
            line(&empty, "h", "E2", "2026-07-14", "-50.00"),
            line(&empty, "i", "E2", "2026-07-13", "-50.00"),
            line(&empty, "solo", "E1", "2026-07-10", "77.77"),
        ];
        let matched = matching(&lines, 3).unwrap();
        assert_eq!(matched.get("a").map(String::as_str), Some("b"));
        assert_eq!(matched.get("b").map(String::as_str), Some("a"));
        assert!(!matched.contains_key("c"));
        assert!(!matched.contains_key("d"));
        assert!(!matched.contains_key("e"));
        assert_eq!(matched.get("f").map(String::as_str), Some("i"));
        assert!(!matched.contains_key("g"));
        assert!(!matched.contains_key("h"));
        assert!(!matched.contains_key("solo"));
    }

    #[test]
    fn matching_handles_date_extremes_and_rejects_sub_cent_amounts() {
        let empty = json!({});
        let extremes = vec![
            line(&empty, "early", "E1", "0001-01-01", "10.00"),
            line(&empty, "early_hit", "E2", "0001-01-02", "-10.00"),
            line(&empty, "late", "E1", "9999-12-31", "20.00"),
            line(&empty, "late_hit", "E2", "9999-12-30", "-20.00"),
        ];
        let matched = matching(&extremes, 3).unwrap();
        assert_eq!(matched.get("early").map(String::as_str), Some("early_hit"));
        assert_eq!(matched.get("late").map(String::as_str), Some("late_hit"));

        let sub_cent = vec![line(&empty, "x", "E1", "2026-07-10", "1.234")];
        assert!(matching(&sub_cent, 3).is_err());
    }

    #[test]
    fn exact_cents_handles_money_bounds_and_rejections() {
        let d = |s: &str| Decimal::parse(s).unwrap();
        assert_eq!(exact_cents(&d("0")), Some(0));
        assert_eq!(exact_cents(&d("-0.00")), Some(0));
        assert_eq!(exact_cents(&d("0E+999999")), Some(0));
        assert_eq!(exact_cents(&d("123.45")), Some(12345));
        assert_eq!(exact_cents(&d("-123.4")), Some(-12340));
        assert_eq!(exact_cents(&d("0.05")), Some(5));
        assert_eq!(exact_cents(&d("-0.05")), Some(-5));
        assert_eq!(exact_cents(&d("1000000000000")), Some(100_000_000_000_000));
        assert_eq!(exact_cents(&d("1E+12")), Some(100_000_000_000_000));
        assert_eq!(exact_cents(&d("1.234")), None);
        assert_eq!(exact_cents(&d("1E+40")), None);
        assert_eq!(exact_cents(&d("1E+4294967296")), None);
        assert_eq!(
            exact_cents(&d("1701411834604692317316873037158841057.28")),
            None
        );
        assert_eq!(
            exact_cents(&d("-1701411834604692317316873037158841057.28")),
            None
        );
        assert_eq!(
            exact_cents(&d("-1701411834604692317316873037158841057.27")),
            Some(i128::MIN + 1)
        );
        assert_eq!(exact_cents(&d("NaN")), None);
    }
}
