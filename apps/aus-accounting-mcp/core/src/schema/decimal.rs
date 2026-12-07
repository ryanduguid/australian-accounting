// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Exact arbitrary-precision JSON decimal comparison and mathematical equality.
use serde_json::Value;
use std::cmp::Ordering;

pub(super) fn json_equal(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Null, Value::Null) => true,
        (Value::Bool(x), Value::Bool(y)) => x == y,
        (Value::String(x), Value::String(y)) => x == y,
        (Value::Number(x), Value::Number(y)) => {
            JsonDecimal::parse(&x.to_string()).ok() == JsonDecimal::parse(&y.to_string()).ok()
        }
        (Value::Array(x), Value::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(l, r)| json_equal(l, r))
        }
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len()
                && x.iter()
                    .all(|(k, v)| y.get(k).is_some_and(|w| json_equal(v, w)))
        }
        _ => false,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct JsonDecimal {
    negative: bool,
    digits: String,
    exp: i128,
}

impl JsonDecimal {
    pub(super) fn parse(raw: &str) -> Result<Self, String> {
        let (negative, rest) = match raw.strip_prefix('-') {
            Some(r) => (true, r),
            None => (false, raw),
        };
        let (mantissa, exp_part) = match rest.find(['e', 'E']) {
            Some(idx) => (&rest[..idx], Some(&rest[idx + 1..])),
            None => (rest, None),
        };
        let exp: i128 = match exp_part {
            Some(e) => e
                .parse()
                .map_err(|_| format!("invalid exponent in {raw}"))?,
            None => 0,
        };
        let (int_part, frac_part) = match mantissa.split_once('.') {
            Some((i, f)) => (i, f),
            None => (mantissa, ""),
        };
        let mut digits = String::with_capacity(int_part.len() + frac_part.len());
        digits.push_str(int_part);
        digits.push_str(frac_part);
        let mut scale = exp - i128::try_from(frac_part.len()).unwrap_or(0);
        let trimmed = digits.trim_start_matches('0');
        if trimmed.is_empty() {
            return Ok(Self {
                negative: false,
                digits: String::new(),
                exp: 0,
            });
        }
        let clean = trimmed.trim_end_matches('0');
        scale += i128::try_from(trimmed.len() - clean.len()).unwrap_or(0);
        Ok(Self {
            negative,
            digits: clean.to_owned(),
            exp: scale,
        })
    }

    pub(super) fn is_integer(&self) -> bool {
        self.digits.is_empty() || self.exp >= 0
    }

    fn cmp_magnitude(&self, other: &Self) -> Ordering {
        let mag_a = i128::try_from(self.digits.len()).unwrap_or(0) + self.exp;
        let mag_b = i128::try_from(other.digits.len()).unwrap_or(0) + other.exp;
        mag_a
            .cmp(&mag_b)
            .then_with(|| self.digits.cmp(&other.digits))
    }
}

impl PartialOrd for JsonDecimal {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for JsonDecimal {
    fn cmp(&self, other: &Self) -> Ordering {
        match (self.digits.is_empty(), other.digits.is_empty()) {
            (true, true) => Ordering::Equal,
            (true, false) => {
                if other.negative {
                    Ordering::Greater
                } else {
                    Ordering::Less
                }
            }
            (false, true) => {
                if self.negative {
                    Ordering::Less
                } else {
                    Ordering::Greater
                }
            }
            (false, false) => match (self.negative, other.negative) {
                (true, false) => Ordering::Less,
                (false, true) => Ordering::Greater,
                (false, false) => self.cmp_magnitude(other),
                (true, true) => other.cmp_magnitude(self),
            },
        }
    }
}
