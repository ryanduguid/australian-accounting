//! The subset of Python's `decimal` module the gateway uses.
//!
//! Parsing follows CPython's `Decimal(str)` (the C `_decimal` module): exact,
//! with surrounding Python whitespace, underscores and any Unicode decimal
//! digit accepted. Arithmetic ports CPython's reference `_pydecimal`
//! algorithms (`__add__`, `__mul__`, `__truediv__`, `quantize`, `_fix`,
//! `_rescale`) for a context of 28 digits, Emax 999999, Emin -999999 and
//! clamp 0, which is `Context(prec=28, rounding=ROUND_HALF_EVEN)`.
//!
//! Finite coefficients of at most 38 digits live inline in a `u128` (`Repr::Small`),
//! avoiding heap allocations and `BigUint` round-trips for the common range.

use std::borrow::Cow;
use std::cmp::Ordering;

use num_bigint::BigUint;
use num_integer::Integer;
use num_traits::Zero;

use crate::pytext;

pub const PREC: i128 = 28;
const EMAX: i128 = 999_999;
const EMIN: i128 = -999_999;
const MAX_SMALL_DIGITS: usize = 38;
const BASE14: u128 = 100_000_000_000_000;

const POW10: [u128; 39] = {
    let mut table = [1u128; 39];
    let mut i = 1;
    while i < table.len() {
        table[i] = table[i - 1] * 10;
        i += 1;
    }
    table
};

const ETINY: i128 = EMIN - PREC + 1;
const ETOP: i128 = EMAX - PREC + 1;
// Exact conversion runs under libmpdec's maximum context on 64-bit builds.
const MAX_EMAX: i128 = 999_999_999_999_999_999;
const MAX_PREC: i128 = 999_999_999_999_999_999;
const MAX_ETINY: i128 = -MAX_EMAX - (MAX_PREC - 1);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rounding {
    HalfEven,
    HalfUp,
    Down,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Repr {
    /// Finite coefficient fitting in `u128`: `(value, digit_count)`. Zero is `(0, 1)`.
    Small(u128, u8),
    /// Finite coefficient with more than 38 digits: canonical ASCII without leading zeros.
    Big(String),
    Infinite,
    NaN(String),
}

/// A decimal value: `(-1)**negative * coefficient * 10**exp` for finite values.
#[derive(Clone, Debug)]
pub struct Decimal {
    negative: bool,
    exp: i128,
    repr: Repr,
}

/// A signal that CPython's default traps raise as an exception.
#[derive(Debug, PartialEq, Eq)]
pub enum Signal {
    InvalidOperation,
}

fn digit_len_u128(v: u128) -> u8 {
    v.checked_ilog10().map_or(1, |e| e as u8 + 1)
}

fn write_u128_digits(mut v: u128, buf: &mut [u8; 39]) -> &str {
    if v == 0 {
        buf[38] = b'0';
        return std::str::from_utf8(&buf[38..]).expect("ASCII digits");
    }
    let mut i = buf.len();
    while v != 0 {
        i -= 1;
        buf[i] = b'0' + (v % 10) as u8;
        v /= 10;
    }
    std::str::from_utf8(&buf[i..]).expect("ASCII digits")
}

fn big(digits: &str) -> BigUint {
    BigUint::parse_bytes(digits.as_bytes(), 10).expect("coefficient digits are ASCII")
}

fn ten_pow(n: usize) -> BigUint {
    num_traits::pow(BigUint::from(10u32), n)
}

fn finite_small(negative: bool, value: u128, exp: i128) -> Decimal {
    Decimal {
        negative,
        exp,
        repr: Repr::Small(value, digit_len_u128(value)),
    }
}

fn finite_big(negative: bool, digits: &str, exp: i128) -> Decimal {
    let trimmed = digits.trim_start_matches('0');
    if trimmed.is_empty() {
        return finite_small(negative, 0, exp);
    }
    if trimmed.len() <= MAX_SMALL_DIGITS {
        let value = trimmed
            .parse::<u128>()
            .expect("38 ASCII digits fit in u128");
        return Decimal {
            negative,
            exp,
            repr: Repr::Small(value, trimmed.len() as u8),
        };
    }
    Decimal {
        negative,
        exp,
        repr: Repr::Big(trimmed.to_string()),
    }
}

impl Decimal {
    fn coeff_len(&self) -> usize {
        match &self.repr {
            Repr::Small(_, len) => usize::from(*len),
            Repr::Big(s) => s.len(),
            Repr::Infinite | Repr::NaN(..) => 1,
        }
    }

    fn digits_cow(&self) -> Cow<'_, str> {
        match &self.repr {
            Repr::Small(v, _) => Cow::Owned(v.to_string()),
            Repr::Big(s) => Cow::Borrowed(s.as_str()),
            Repr::Infinite | Repr::NaN(..) => Cow::Borrowed("0"),
        }
    }

    /// `Decimal(text)` with CPython's exact string conversion.
    pub fn parse(text: &str) -> Result<Decimal, Signal> {
        let stripped = pytext::strip(text);
        if stripped.is_ascii() && !stripped.contains('_') {
            if stripped.as_bytes().contains(&0) {
                return Err(Signal::InvalidOperation);
            }
            return parse_ascii(stripped).ok_or(Signal::InvalidOperation);
        }
        let mut ascii = String::with_capacity(stripped.len());
        for ch in stripped.chars() {
            let cp = ch as u32;
            if ch == '_' {
                continue;
            }
            if cp > 0 && cp <= 127 {
                ascii.push(ch);
            } else if pytext::is_space(cp) {
                ascii.push(' ');
            } else if let Some(value) = pytext::decimal_value(cp) {
                ascii.push(char::from_digit(value, 10).expect("digit value below 10"));
            } else {
                return Err(Signal::InvalidOperation);
            }
        }
        parse_ascii(&ascii).ok_or(Signal::InvalidOperation)
    }

    pub fn is_finite(&self) -> bool {
        matches!(self.repr, Repr::Small(..) | Repr::Big(..))
    }

    /// Python's truth value is false only for a finite zero.
    pub fn is_zero(&self) -> bool {
        matches!(self.repr, Repr::Small(0, _))
    }

    pub fn exponent(&self) -> i128 {
        self.exp
    }

    pub fn adjusted(&self) -> i128 {
        self.exp + self.coeff_len() as i128 - 1
    }

    /// `abs(self)`: the magnitude, rounded to the context.
    fn negate(&self) -> Decimal {
        Decimal {
            negative: !self.negative,
            ..self.clone()
        }
    }

    /// `abs(self)` under the context, which also rounds.
    pub fn abs(&self) -> Decimal {
        fix(
            Decimal {
                negative: false,
                ..self.clone()
            },
            Rounding::HalfEven,
        )
    }

    pub fn add(&self, other: &Decimal) -> Decimal {
        add(self, other)
    }

    pub fn sub(&self, other: &Decimal) -> Decimal {
        add(self, &other.negate())
    }

    pub fn mul(&self, other: &Decimal) -> Decimal {
        mul(self, other)
    }

    /// `self / other`; the caller guarantees a non-zero divisor.
    pub fn div(&self, other: &Decimal) -> Decimal {
        assert!(
            !other.is_zero(),
            "division by zero is guarded by the caller"
        );
        div(self, other)
    }

    /// `self.quantize(Decimal(f"1E{exp}"), rounding=rounding)`.
    pub fn quantize(&self, exp: i128, rounding: Rounding) -> Result<Decimal, Signal> {
        if !(ETINY..=EMAX).contains(&exp) {
            return Err(Signal::InvalidOperation);
        }
        if self.is_zero() {
            return Ok(fix_small(self.negative, 0, exp, rounding));
        }
        if self.adjusted() > EMAX || self.adjusted() - exp + 1 > PREC {
            return Err(Signal::InvalidOperation);
        }
        let answer = rescale(self, exp, rounding);
        if answer.adjusted() > EMAX || answer.coeff_len() as i128 > PREC {
            return Err(Signal::InvalidOperation);
        }
        Ok(fix(answer, rounding))
    }

    /// `str(self)`, Python's to-sci-string with a capital `E`.
    pub fn to_sci_string(&self) -> String {
        let sign = if self.negative { "-" } else { "" };
        let mut buf = [0u8; 39];
        let digits = match &self.repr {
            Repr::Infinite => return format!("{sign}Infinity"),
            Repr::NaN(payload) => return format!("{sign}{payload}"),
            Repr::Small(v, _) => write_u128_digits(*v, &mut buf),
            Repr::Big(s) => s.as_str(),
        };
        let len = digits.len() as i128;
        let leftdigits = self.exp + len;
        let dotplace = if self.exp <= 0 && leftdigits > -6 {
            leftdigits
        } else {
            1
        };
        let (intpart, fracpart) = place_point(digits, dotplace, true);
        let exp = if leftdigits == dotplace {
            String::new()
        } else {
            format!("E{:+}", leftdigits - dotplace)
        };
        format!("{sign}{intpart}{fracpart}{exp}")
    }

    /// `format(self, "f")`: every digit, no exponent.
    /// `format(self, "f")`. Its only caller, `fixed`, first rescales to a few
    /// places, so the fixed-point form is no longer than the rescaled digits.
    fn to_fixed_string(&self) -> String {
        let sign = if self.negative { "-" } else { "" };
        let mut buf = [0u8; 39];
        let (digits, exp) = match &self.repr {
            Repr::Small(0, _) if self.exp > 0 => ("0", 0),
            Repr::Small(v, _) => (write_u128_digits(*v, &mut buf), self.exp),
            Repr::Big(s) => (s.as_str(), self.exp),
            Repr::Infinite | Repr::NaN(..) => return self.to_sci_string(),
        };
        let dotplace = exp + digits.len() as i128;
        let (intpart, fracpart) = place_point(digits, dotplace, false);
        format!("{sign}{intpart}{fracpart}")
    }

    /// `format(self, ",.{places}f")` (grouped) or `format(self, ".{places}f")`.
    /// Callers bound the exponent first, as the Python callers do.
    pub fn fixed(&self, places: u32, grouped: bool) -> String {
        let rounded = rescale(self, -(places as i128), Rounding::HalfEven);
        let raw = rounded.to_fixed_string();
        if !grouped {
            return raw;
        }
        let (sign, raw) = raw
            .strip_prefix('-')
            .map_or(("", raw.as_str()), |s| ("-", s));
        let (whole, frac) = raw.split_once('.').unwrap_or((raw, ""));
        let mut out = String::from(sign);
        for (i, ch) in whole.chars().enumerate() {
            if i > 0 && (whole.len() - i).is_multiple_of(3) {
                out.push(',');
            }
            out.push(ch);
        }
        if places > 0 {
            out.push('.');
            out.push_str(frac);
        }
        out
    }

    /// Ordering of two non-NaN values, infinities included.
    pub fn cmp_value(&self, other: &Decimal) -> Ordering {
        let (af, bf) = match (&self.repr, &other.repr) {
            (Repr::Small(av, al), Repr::Small(bv, bl)) => {
                (Finite::Small(*av, *al), Finite::Small(*bv, *bl))
            }
            (Repr::Small(av, al), Repr::Big(bs)) => (Finite::Small(*av, *al), Finite::Big(bs)),
            (Repr::Big(as_), Repr::Small(bv, bl)) => (Finite::Big(as_), Finite::Small(*bv, *bl)),
            (Repr::Big(as_), Repr::Big(bs)) => (Finite::Big(as_), Finite::Big(bs)),
            _ => {
                let rank = |d: &Decimal| match (&d.repr, d.negative) {
                    (Repr::Infinite, true) => -1,
                    (Repr::Infinite, false) => 1,
                    _ => 0,
                };
                return rank(self).cmp(&rank(other));
            }
        };
        let sign = |d: &Decimal| {
            if d.negative {
                Ordering::Less
            } else {
                Ordering::Greater
            }
        };
        match (self.is_zero(), other.is_zero()) {
            (true, true) => return Ordering::Equal,
            (true, false) => return sign(other).reverse(),
            (false, true) => return sign(self),
            _ => {}
        }
        if self.negative != other.negative {
            return if self.negative {
                Ordering::Less
            } else {
                Ordering::Greater
            };
        }
        let magnitude = match self.adjusted().cmp(&other.adjusted()) {
            Ordering::Equal => compare_equal_adjusted(af, bf),
            ordering => ordering,
        };
        if self.negative {
            magnitude.reverse()
        } else {
            magnitude
        }
    }
}

impl PartialEq for Decimal {
    fn eq(&self, other: &Decimal) -> bool {
        self.cmp_value(other) == Ordering::Equal
    }
}

impl PartialOrd for Decimal {
    fn partial_cmp(&self, other: &Decimal) -> Option<Ordering> {
        Some(self.cmp_value(other))
    }
}

#[derive(Clone, Copy)]
enum Finite<'a> {
    Small(u128, u8),
    Big(&'a str),
}

enum FiniteCoeff {
    Small(u128, u8),
    Big(String),
}

impl FiniteCoeff {
    fn from_digits(digits: &str) -> FiniteCoeff {
        let trimmed = digits.trim_start_matches('0');
        if trimmed.is_empty() {
            return FiniteCoeff::Small(0, 1);
        }
        if trimmed.len() <= MAX_SMALL_DIGITS {
            let value = trimmed
                .parse::<u128>()
                .expect("38 ASCII digits fit in u128");
            return FiniteCoeff::Small(value, trimmed.len() as u8);
        }
        FiniteCoeff::Big(trimmed.to_string())
    }

    fn into_repr(self) -> Repr {
        match self {
            FiniteCoeff::Small(v, len) => Repr::Small(v, len),
            FiniteCoeff::Big(s) => Repr::Big(s),
        }
    }
}

fn compare_equal_adjusted(a: Finite<'_>, b: Finite<'_>) -> Ordering {
    if let (Finite::Small(av, al), Finite::Small(bv, bl)) = (a, b) {
        return match al.cmp(&bl) {
            Ordering::Equal => av.cmp(&bv),
            Ordering::Less => (av * POW10[usize::from(bl - al)]).cmp(&bv),
            Ordering::Greater => av.cmp(&(bv * POW10[usize::from(al - bl)])),
        };
    }
    let (mut abuf, mut bbuf) = ([0u8; 39], [0u8; 39]);
    let abytes = match a {
        Finite::Small(v, _) => write_u128_digits(v, &mut abuf).as_bytes(),
        Finite::Big(s) => s.as_bytes(),
    };
    let bbytes = match b {
        Finite::Small(v, _) => write_u128_digits(v, &mut bbuf).as_bytes(),
        Finite::Big(s) => s.as_bytes(),
    };
    for i in 0..abytes.len().max(bbytes.len()) {
        let ac = abytes.get(i).copied().unwrap_or(b'0');
        let bc = bbytes.get(i).copied().unwrap_or(b'0');
        match ac.cmp(&bc) {
            Ordering::Equal => {}
            ordering => return ordering,
        }
    }
    Ordering::Equal
}

fn place_point(digits: &str, dotplace: i128, sci: bool) -> (String, String) {
    let len = digits.len() as i128;
    if dotplace <= 0 && (sci || dotplace < 0) {
        (
            "0".into(),
            format!(".{}{digits}", "0".repeat((-dotplace) as usize)),
        )
    } else if dotplace >= len {
        (
            format!("{digits}{}", "0".repeat((dotplace - len) as usize)),
            String::new(),
        )
    } else {
        let (int, frac) = digits.split_at(dotplace as usize);
        let int = if int.is_empty() { "0" } else { int };
        (int.to_string(), format!(".{frac}"))
    }
}

/// libmpdec's string grammar after CPython has stripped and converted the text.
fn parse_ascii(text: &str) -> Option<Decimal> {
    let (negative, body) = match text.as_bytes().first()? {
        b'-' => (true, &text[1..]),
        b'+' => (false, &text[1..]),
        _ => (false, text),
    };
    if let Some(special) = special_value(negative, &body.to_ascii_lowercase()) {
        return special;
    }
    let (mantissa, exponent) = match body.find(['e', 'E']) {
        Some(at) => (&body[..at], Some(&body[at + 1..])),
        None => (body, None),
    };
    let (int, frac) = match mantissa.find('.') {
        Some(at) => (&mantissa[..at], &mantissa[at + 1..]),
        None => (mantissa, ""),
    };
    let all_digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    if int.len() + frac.len() == 0 || !all_digits(int) || !all_digits(frac) {
        return None;
    }
    let exp = match exponent {
        Some(exponent) => exponent_value(exponent)?,
        None => 0,
    } - frac.len() as i128;
    let value = parse_coeff(negative, int, frac, exp);
    // Exact conversion: any rounding or clamping under the maximum context is InvalidOperation.
    if value.is_zero() {
        if !(MAX_ETINY..=MAX_EMAX).contains(&value.exp) {
            return None;
        }
    } else if value.adjusted() > MAX_EMAX || value.exp < MAX_ETINY {
        return None;
    }
    Some(value)
}

fn parse_coeff(negative: bool, int: &str, frac: &str, exp: i128) -> Decimal {
    let int = int.trim_start_matches('0');
    let frac = if int.is_empty() {
        frac.trim_start_matches('0')
    } else {
        frac
    };
    let sig_len = int.len() + frac.len();
    if sig_len == 0 {
        return finite_small(negative, 0, exp);
    }
    if sig_len <= MAX_SMALL_DIGITS {
        let mut value = 0u128;
        for &b in int.as_bytes().iter().chain(frac.as_bytes()) {
            value = value * 10 + u128::from(b - b'0');
        }
        return Decimal {
            negative,
            exp,
            repr: Repr::Small(value, sig_len as u8),
        };
    }
    let mut digits = String::with_capacity(sig_len);
    digits.push_str(int);
    digits.push_str(frac);
    Decimal {
        negative,
        exp,
        repr: Repr::Big(digits),
    }
}

/// Infinity and the NaNs: `Some(None)` for a NaN with a malformed payload,
/// `None` when the text is not a special value at all.
fn special_value(negative: bool, lower: &str) -> Option<Option<Decimal>> {
    let special = |repr| Decimal {
        negative,
        exp: 0,
        repr,
    };
    if lower == "inf" || lower == "infinity" {
        return Some(Some(special(Repr::Infinite)));
    }
    ["snan", "nan"].iter().find_map(|prefix| {
        let payload = lower.strip_prefix(prefix)?;
        Some(payload.bytes().all(|b| b.is_ascii_digit()).then(|| {
            special(Repr::NaN(format!(
                "{}{}",
                if *prefix == "snan" { "sNaN" } else { "NaN" },
                payload.trim_start_matches('0')
            )))
        }))
    })
}

/// The exponent after `e`, saturated like libmpdec's strtoexp; anything this
/// large fails the bounds check that follows.
fn exponent_value(exponent: &str) -> Option<i128> {
    let (negative, digits) = match exponent.as_bytes().first()? {
        b'-' => (true, &exponent[1..]),
        b'+' => (false, &exponent[1..]),
        _ => (false, exponent),
    };
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let significant = digits.trim_start_matches('0');
    let value = if significant.len() > 25 {
        i128::MAX / 4
    } else {
        significant.parse::<i128>().unwrap_or(0)
    };
    Some(if negative { -value } else { value })
}

fn all_zeros(digits: &str, from: usize) -> bool {
    digits
        .as_bytes()
        .get(from..)
        .is_none_or(|rest| rest.iter().all(|&b| b == b'0'))
}

fn exact_half(digits: &str, at: usize) -> bool {
    digits.as_bytes().get(at) == Some(&b'5') && all_zeros(digits, at + 1)
}

/// `_pydecimal`'s rounding functions: 1 increments, -1 truncates inexactly, 0 is exact.
fn round_change(digits: &str, keep: usize, rounding: Rounding) -> i8 {
    let half_up = || {
        if matches!(digits.as_bytes().get(keep), Some(b'5'..=b'9')) {
            1
        } else if all_zeros(digits, keep) {
            0
        } else {
            -1
        }
    };
    match rounding {
        Rounding::HalfUp => half_up(),
        Rounding::Down => {
            if all_zeros(digits, keep) {
                0
            } else {
                -1
            }
        }
        Rounding::HalfEven => {
            let even = keep == 0
                || matches!(
                    digits.as_bytes()[keep - 1],
                    b'0' | b'2' | b'4' | b'6' | b'8'
                );
            if exact_half(digits, keep) && even {
                -1
            } else {
                half_up()
            }
        }
    }
}

fn round_change_rem(q: u128, rem: u128, pow: u128, rounding: Rounding) -> i8 {
    if rem == 0 {
        return 0;
    }
    let half = pow / 2;
    let half_up = || if rem >= half { 1 } else { -1 };
    match rounding {
        Rounding::HalfUp => half_up(),
        Rounding::Down => -1,
        Rounding::HalfEven => {
            if rem == half && q.is_multiple_of(2) {
                -1
            } else {
                half_up()
            }
        }
    }
}

fn rescale_finite(
    negative: bool,
    v: u128,
    len: u8,
    from_exp: i128,
    exp: i128,
    rounding: Rounding,
) -> (bool, FiniteCoeff, i128) {
    if v == 0 {
        return (negative, FiniteCoeff::Small(0, 1), exp);
    }
    if from_exp >= exp {
        let pad = from_exp - exp;
        if i128::from(len) + pad <= MAX_SMALL_DIGITS as i128 {
            let p = pad as usize;
            (
                negative,
                FiniteCoeff::Small(v * POW10[p], len + p as u8),
                exp,
            )
        } else {
            rescale_big_digits(negative, Cow::Owned(v.to_string()), from_exp, exp, rounding)
        }
    } else {
        let drop = exp - from_exp;
        let coeff = if drop > i128::from(len) {
            0
        } else {
            let pow = POW10[drop as usize];
            let q = v / pow;
            let rem = v % pow;
            let changed = round_change_rem(q, rem, pow, rounding);
            if changed == 1 { q + 1 } else { q }
        };
        (
            negative,
            FiniteCoeff::Small(coeff, digit_len_u128(coeff)),
            exp,
        )
    }
}

fn rescale(value: &Decimal, exp: i128, rounding: Rounding) -> Decimal {
    let (negative, coeff, exp) = match &value.repr {
        Repr::Small(v, len) => rescale_finite(value.negative, *v, *len, value.exp, exp, rounding),
        Repr::Big(s) => {
            rescale_big_digits(value.negative, Cow::Borrowed(s), value.exp, exp, rounding)
        }
        Repr::Infinite | Repr::NaN(..) => return value.clone(),
    };
    Decimal {
        negative,
        exp,
        repr: coeff.into_repr(),
    }
}

#[cfg(test)]
fn rescale_big(value: &Decimal, exp: i128, rounding: Rounding) -> Decimal {
    let (negative, coeff, exp) =
        rescale_big_digits(value.negative, value.digits_cow(), value.exp, exp, rounding);
    Decimal {
        negative,
        exp,
        repr: coeff.into_repr(),
    }
}

fn rescale_big_digits(
    negative: bool,
    digits: Cow<'_, str>,
    from_exp: i128,
    exp: i128,
    rounding: Rounding,
) -> (bool, FiniteCoeff, i128) {
    if from_exp >= exp {
        let padded = format!("{digits}{}", "0".repeat((from_exp - exp) as usize));
        return (negative, FiniteCoeff::from_digits(&padded), exp);
    }
    let mut source = digits;
    let mut keep = source.len() as i128 + from_exp - exp;
    if keep < 0 {
        source = Cow::Borrowed("1");
        keep = 0;
    }
    let keep = keep as usize;
    let changed = round_change(&source, keep, rounding);
    let mut coeff = if keep == 0 {
        "0".to_string()
    } else {
        source[..keep].to_string()
    };
    if changed == 1 {
        coeff = (big(&coeff) + 1u32).to_string();
    }
    (negative, FiniteCoeff::from_digits(&coeff), exp)
}

fn fix_small(negative: bool, value: u128, exp: i128, rounding: Rounding) -> Decimal {
    if value == 0 {
        let new_exp = exp.clamp(ETINY, EMAX);
        return finite_small(negative, 0, new_exp);
    }
    let len = digit_len_u128(value);
    let mut exp_min = i128::from(len) + exp - PREC;
    assert!(
        exp_min <= ETOP,
        "overflow is unreachable for the bounded amounts the gateway accepts"
    );
    exp_min = exp_min.max(ETINY);
    if exp >= exp_min {
        return Decimal {
            negative,
            exp,
            repr: Repr::Small(value, len),
        };
    }
    let drop = exp_min - exp;
    let (mut coeff, changed) = if drop > i128::from(len) {
        (0u128, -1)
    } else {
        let pow = POW10[drop as usize];
        let q = value / pow;
        let rem = value % pow;
        (q, round_change_rem(q, rem, pow, rounding))
    };
    if changed > 0 {
        coeff += 1;
        if i128::from(digit_len_u128(coeff)) > PREC {
            coeff /= 10;
            exp_min += 1;
        }
    }
    assert!(
        exp_min <= ETOP,
        "overflow is unreachable for the bounded amounts the gateway accepts"
    );
    finite_small(negative, coeff, exp_min)
}

/// `_pydecimal.Decimal._fix`: round to the context and clamp zero exponents.
fn fix(value: Decimal, rounding: Rounding) -> Decimal {
    if let Repr::Small(v, _) = value.repr {
        return fix_small(value.negative, v, value.exp, rounding);
    }
    fix_big(value, rounding)
}

fn fix_big(value: Decimal, rounding: Rounding) -> Decimal {
    let digits = value.digits_cow();
    let mut exp_min = digits.len() as i128 + value.exp - PREC;
    assert!(
        exp_min <= ETOP,
        "overflow is unreachable for the bounded amounts the gateway accepts"
    );
    exp_min = exp_min.max(ETINY);
    if value.exp >= exp_min {
        return value;
    }
    let mut source = digits;
    let mut keep = source.len() as i128 + value.exp - exp_min;
    if keep < 0 {
        source = Cow::Borrowed("1");
        keep = 0;
    }
    let keep = keep as usize;
    let changed = round_change(&source, keep, rounding);
    let mut coeff = if keep == 0 {
        "0".to_string()
    } else {
        source[..keep].to_string()
    };
    if changed > 0 {
        coeff = (big(&coeff) + 1u32).to_string();
        if coeff.len() as i128 > PREC {
            coeff.pop();
            exp_min += 1;
        }
    }
    assert!(
        exp_min <= ETOP,
        "overflow is unreachable for the bounded amounts the gateway accepts"
    );
    finite_big(value.negative, &coeff, exp_min)
}

fn add(a: &Decimal, b: &Decimal) -> Decimal {
    let exp = a.exp.min(b.exp);
    if a.is_zero() && b.is_zero() {
        return fix_small(a.negative && b.negative, 0, exp, Rounding::HalfEven);
    }
    if a.is_zero() {
        let exp = exp.max(b.exp - PREC - 1);
        return fix(rescale(b, exp, Rounding::HalfEven), Rounding::HalfEven);
    }
    if b.is_zero() {
        let exp = exp.max(a.exp - PREC - 1);
        return fix(rescale(a, exp, Rounding::HalfEven), Rounding::HalfEven);
    }
    if let (Repr::Small(av, al), Repr::Small(bv, bl)) = (&a.repr, &b.repr) {
        let p = PREC;
        let (tneg, mut tv, tl, texp, oneg, mut ov, mut ol, mut oexp) = if a.exp < b.exp {
            (b.negative, *bv, *bl, b.exp, a.negative, *av, *al, a.exp)
        } else {
            (a.negative, *av, *al, a.exp, b.negative, *bv, *bl, b.exp)
        };
        let floor = texp + (-1i128).min(i128::from(tl) - p - 2);
        if i128::from(ol) + oexp - 1 < floor {
            ov = 1;
            ol = 1;
            oexp = floor;
        }
        let max_exp = (texp + i128::from(tl)).max(oexp + i128::from(ol));
        if max_exp - oexp <= (MAX_SMALL_DIGITS - 1) as i128 {
            tv *= POW10[(texp - oexp) as usize];
            let (neg, result) = if tneg != oneg {
                match tv.cmp(&ov) {
                    Ordering::Equal => return fix_small(false, 0, exp, Rounding::HalfEven),
                    Ordering::Less => (oneg, ov - tv),
                    Ordering::Greater => (tneg, tv - ov),
                }
            } else {
                (tneg, tv + ov)
            };
            return fix_small(neg, result, oexp, Rounding::HalfEven);
        }
    }
    add_big(a, b, exp)
}

fn add_big(a: &Decimal, b: &Decimal, exp: i128) -> Decimal {
    // _normalize: a tiny operand is replaced by 10**exp, which rounds identically.
    let (mut tmp, mut other) = if a.exp < b.exp {
        (b.clone(), a.clone())
    } else {
        (a.clone(), b.clone())
    };
    let floor = tmp.exp + (-1i128).min(tmp.coeff_len() as i128 - PREC - 2);
    if other.coeff_len() as i128 + other.exp - 1 < floor {
        other = finite_small(other.negative, 1, floor);
    }
    let tmp_int = big(&tmp.digits_cow()) * ten_pow((tmp.exp - other.exp) as usize);
    tmp.exp = other.exp;
    let other_int = big(&other.digits_cow());
    let (big_int, small_int, big_negative) = if tmp.negative != other.negative {
        match tmp_int.cmp(&other_int) {
            Ordering::Equal => return fix_small(false, 0, exp, Rounding::HalfEven),
            Ordering::Less => (other_int, tmp_int, other.negative),
            Ordering::Greater => (tmp_int, other_int, tmp.negative),
        }
    } else {
        (tmp_int, other_int, tmp.negative)
    };
    let result = if tmp.negative != other.negative {
        big_int - small_int
    } else {
        big_int + small_int
    };
    fix_big(
        finite_big(big_negative, &result.to_string(), tmp.exp),
        Rounding::HalfEven,
    )
}

/// Exact product of two `u128` values in base `10^14`, valid for operands `< 10^28`.
fn mul_base14(a: u128, b: u128) -> ([u128; 4], usize) {
    let (a_hi, a_lo) = (a / BASE14, a % BASE14);
    let (b_hi, b_lo) = (b / BASE14, b % BASE14);
    let p0 = a_lo * b_lo;
    let c0 = p0 % BASE14;
    let p1 = a_hi * b_lo + a_lo * b_hi + p0 / BASE14;
    let c1 = p1 % BASE14;
    let p2 = a_hi * b_hi + p1 / BASE14;
    let c2 = p2 % BASE14;
    let c3 = p2 / BASE14;
    let limbs = [c0, c1, c2, c3];
    let total_len = if c3 != 0 {
        42 + usize::from(digit_len_u128(c3))
    } else {
        28 + usize::from(digit_len_u128(c2))
    };
    (limbs, total_len)
}

/// Drop `drop` (`1..=total_len`) decimal digits from base-`10^14` `limbs`, returning
/// `(quotient, cmp_half)` against exact half.
fn split_limbs4(limbs: [u128; 4], drop: usize) -> (u128, Ordering) {
    let limb_idx = drop / 14;
    let rem_digits = drop % 14;
    if limb_idx == 4 {
        let sticky = (limbs[0] | limbs[1] | limbs[2]) != 0;
        let cmp_half = limbs[3].cmp(&(5 * POW10[13])).then(if sticky {
            Ordering::Greater
        } else {
            Ordering::Equal
        });
        return (0, cmp_half);
    }
    let pow = POW10[rem_digits];
    let cmp_half = if rem_digits == 0 {
        let sticky = limbs[..limb_idx - 1].iter().any(|&x| x != 0);
        limbs[limb_idx - 1].cmp(&(5 * POW10[13])).then(if sticky {
            Ordering::Greater
        } else {
            Ordering::Equal
        })
    } else {
        let sticky = limbs[..limb_idx].iter().any(|&x| x != 0);
        (limbs[limb_idx] % pow)
            .cmp(&(5 * POW10[rem_digits - 1]))
            .then(if sticky {
                Ordering::Greater
            } else {
                Ordering::Equal
            })
    };
    let mut q = 0u128;
    for i in (limb_idx..4).rev() {
        if i == limb_idx {
            q = q * (BASE14 / pow) + limbs[i] / pow;
        } else {
            q = q * BASE14 + limbs[i];
        }
    }
    (q, cmp_half)
}

fn round_limbs4_half_even(
    negative: bool,
    limbs: [u128; 4],
    total_len: usize,
    exp: i128,
    p: i128,
) -> Decimal {
    let mut exp_min = total_len as i128 + exp - p;
    assert!(
        exp_min <= ETOP,
        "overflow is unreachable for the bounded amounts the gateway accepts"
    );
    exp_min = exp_min.max(ETINY);
    let drop = exp_min - exp;
    if drop > total_len as i128 {
        return finite_small(negative, 0, exp_min);
    }
    let (mut q, cmp_half) = split_limbs4(limbs, drop as usize);
    if cmp_half == Ordering::Greater || (cmp_half == Ordering::Equal && !q.is_multiple_of(2)) {
        q += 1;
        if i128::from(digit_len_u128(q)) > p {
            q /= 10;
            exp_min += 1;
        }
    }
    assert!(
        exp_min <= ETOP,
        "overflow is unreachable for the bounded amounts the gateway accepts"
    );
    finite_small(negative, q, exp_min)
}

fn mul(a: &Decimal, b: &Decimal) -> Decimal {
    let (negative, exp) = (a.negative ^ b.negative, a.exp + b.exp);
    if a.is_zero() || b.is_zero() {
        return fix_small(negative, 0, exp, Rounding::HalfEven);
    }
    match (&a.repr, &b.repr) {
        (Repr::Small(av, al), Repr::Small(bv, bl))
            if usize::from(*al) + usize::from(*bl) <= MAX_SMALL_DIGITS =>
        {
            fix_small(negative, av * bv, exp, Rounding::HalfEven)
        }
        (Repr::Small(av, al), Repr::Small(bv, bl)) if *al <= 28 && *bl <= 28 => {
            let (limbs, total_len) = mul_base14(*av, *bv);
            round_limbs4_half_even(negative, limbs, total_len, exp, PREC)
        }
        _ => mul_big(a, b, negative, exp),
    }
}

fn mul_big(a: &Decimal, b: &Decimal, negative: bool, exp: i128) -> Decimal {
    let product = big(&a.digits_cow()) * big(&b.digits_cow());
    fix_big(
        finite_big(negative, &product.to_string(), exp),
        Rounding::HalfEven,
    )
}

/// Exact 128 x 128 -> 256-bit product `(hi, lo)`.
fn mul_wide(a: u128, b: u128) -> (u128, u128) {
    const MASK: u128 = u64::MAX as u128;
    let (ah, al) = (a >> 64, a & MASK);
    let (bh, bl) = (b >> 64, b & MASK);
    let ll = al * bl;
    let lh = al * bh;
    let hl = ah * bl;
    let hh = ah * bh;
    let mid = (ll >> 64) + (lh & MASK) + (hl & MASK);
    let lo = (ll & MASK) | (mid << 64);
    let hi = hh + (lh >> 64) + (hl >> 64) + (mid >> 64);
    (hi, lo)
}

/// Exact `(q, r)` for `(hi * 2^128 + lo) / d`, requiring `hi < d`.
fn div_rem_u256_u128(mut hi: u128, mut lo: u128, d: u128) -> (u128, u128) {
    debug_assert!(hi < d);
    let mut q = 0u128;
    for _ in 0..128 {
        let carry = hi >> 127;
        hi = (hi << 1) | (lo >> 127);
        lo <<= 1;
        q <<= 1;
        if carry != 0 || hi >= d {
            hi = hi.wrapping_sub(d);
            q |= 1;
        }
    }
    (q, hi)
}

fn div(a: &Decimal, b: &Decimal) -> Decimal {
    let (negative, ideal) = (a.negative ^ b.negative, a.exp - b.exp);
    if a.is_zero() {
        return fix_small(negative, 0, ideal, Rounding::HalfEven);
    }
    if let (Repr::Small(av, al), Repr::Small(bv, bl)) = (&a.repr, &b.repr) {
        let p = PREC;
        let shift = i128::from(*bl) - i128::from(*al) + p + 1;
        let mut exp = ideal - shift;
        let qr = if shift >= 0 && usize::from(*al) + shift as usize <= MAX_SMALL_DIGITS {
            let num = av * POW10[shift as usize];
            Some((num / bv, num % bv))
        } else if shift < 0 && usize::from(*bl) + (-shift) as usize <= MAX_SMALL_DIGITS {
            let den = bv * POW10[(-shift) as usize];
            Some((av / den, av % den))
        } else if shift >= 0 && *al <= 28 && *bl <= 28 {
            let s = shift as usize;
            let (hi, lo) = if s <= MAX_SMALL_DIGITS {
                mul_wide(*av, POW10[s])
            } else {
                mul_wide(av * POW10[s - MAX_SMALL_DIGITS], POW10[MAX_SMALL_DIGITS])
            };
            Some(div_rem_u256_u128(hi, lo, *bv))
        } else {
            None
        };
        if let Some((mut coeff, remainder)) = qr {
            if remainder != 0 {
                if coeff.is_multiple_of(5) {
                    coeff += 1;
                }
            } else {
                while exp < ideal && coeff.is_multiple_of(10) {
                    coeff /= 10;
                    exp += 1;
                }
            }
            fix_small(negative, coeff, exp, Rounding::HalfEven)
        } else {
            div_big(a, b, negative, ideal)
        }
    } else {
        div_big(a, b, negative, ideal)
    }
}

fn div_big(a: &Decimal, b: &Decimal, negative: bool, ideal: i128) -> Decimal {
    let shift = b.coeff_len() as i128 - a.coeff_len() as i128 + PREC + 1;
    let mut exp = ideal - shift;
    let (mut coeff, remainder) = if shift >= 0 {
        (big(&a.digits_cow()) * ten_pow(shift as usize)).div_rem(&big(&b.digits_cow()))
    } else {
        big(&a.digits_cow()).div_rem(&(big(&b.digits_cow()) * ten_pow((-shift) as usize)))
    };
    if !remainder.is_zero() {
        if (&coeff % 5u32).is_zero() {
            coeff += 1u32;
        }
    } else {
        let ten = BigUint::from(10u32);
        while exp < ideal && (&coeff % &ten).is_zero() {
            coeff /= &ten;
            exp += 1;
        }
    }
    fix_big(
        finite_big(negative, &coeff.to_string(), exp),
        Rounding::HalfEven,
    )
}

impl std::fmt::Display for Decimal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.to_sci_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(text: &str) -> Decimal {
        Decimal::parse(text).unwrap()
    }

    #[test]
    fn parses_like_cpython() {
        assert_eq!(d("1_000").to_sci_string(), "1000");
        assert_eq!(d("\u{1c}1.5\u{1f}").to_sci_string(), "1.5");
        assert_eq!(d("\u{663}\u{664}").to_sci_string(), "34");
        assert_eq!(d("1E+2").to_sci_string(), "1E+2");
        assert_eq!(d("-0.00").to_sci_string(), "-0.00");
        assert_eq!(d("+.5").to_sci_string(), "0.5");
        assert_eq!(d("1.").to_sci_string(), "1");
        assert!(!d("nan123").is_finite());
        assert!(!d("-Infinity").is_finite());
        for bad in [
            "1 0",
            ".",
            "-",
            "1e",
            "infinit",
            "1,5",
            "1\u{0}",
            "1e9223372036854775807",
            "0e99999999999999999999",
        ] {
            assert!(Decimal::parse(bad).is_err(), "{bad:?}");
        }
        assert_eq!(
            d("1e999999999999999999").adjusted(),
            999_999_999_999_999_999
        );
    }

    #[test]
    fn arithmetic_matches_cpython_probes() {
        let z = d("0E+999999999999999999");
        assert_eq!(z.add(&z).to_sci_string(), "0E+999999");
        assert_eq!(z.add(&d("1.00")).to_sci_string(), "1.00");
        let tiny = d("0E-999999999999999999");
        assert_eq!(tiny.add(&tiny).to_sci_string(), "0E-1000026");
        assert_eq!(
            d("0E-999999999").div(&d("100")).to_sci_string(),
            "0E-1000026"
        );
        assert_eq!(d("-0.00").sub(&d("0.00")).to_sci_string(), "-0.00");
        assert_eq!(d("-0").add(&d("-0")).to_sci_string(), "-0");
        assert_eq!(d("1.00").sub(&d("1.00")).to_sci_string(), "0.00");
        assert_eq!(d("10").div(&d("4")).to_sci_string(), "2.5");
        assert_eq!(
            d("1").div(&d("3")).to_sci_string(),
            "0.3333333333333333333333333333"
        );
        assert_eq!(d("100.00").div(&d("4")).to_sci_string(), "25.00");
        assert_eq!(d("1.00").div(&d("8")).to_sci_string(), "0.125");
        assert_eq!(d("12E+3").div(&d("4E-2")).to_sci_string(), "3E+5");
        let rounded = d("1E+18").sub(&d("1E-18"));
        assert_eq!(rounded.to_sci_string(), "1000000000000000000.000000000");
        let carried = d("9999999999999999999999999999.5").add(&d("0"));
        assert_eq!(carried.to_sci_string(), "1.000000000000000000000000000E+28");
        let percent = d("2").div(&d("3")).mul(&d("100"));
        assert_eq!(
            percent
                .quantize(-4, Rounding::HalfUp)
                .unwrap()
                .to_sci_string(),
            "66.6667"
        );
        assert_eq!(
            d("1E+25").quantize(-4, Rounding::HalfUp),
            Err(Signal::InvalidOperation)
        );
    }

    #[test]
    fn fixed_format_matches_cpython() {
        let fixed = |text: &str| d(text).to_fixed_string();
        assert_eq!(fixed("1E+3"), "1000");
        assert_eq!(fixed("-0.00"), "-0.00");
        assert_eq!(fixed("1.20E-5"), "0.0000120");
        assert_eq!(fixed("0E-3"), "0.000");
        assert_eq!(fixed("0E+3"), "0");
        assert_eq!(d("-1234567.89").fixed(2, true), "-1,234,567.89");
        assert_eq!(d("1234.6").fixed(0, true), "1,235");
        assert_eq!(d("-1234.4").fixed(0, true), "-1,234");
    }

    #[test]
    fn division_and_quantize_edge_cases() {
        let large = d(&format!("1{}", "0".repeat(35)));
        assert_eq!(
            large.div(&d("2")).to_sci_string(),
            "5.000000000000000000000000000E+34"
        );
        assert_eq!(
            d("5").div(&d("9")).to_sci_string(),
            "0.5555555555555555555555555556"
        );
        assert_eq!(
            d("1").quantize(1_000_000, Rounding::HalfEven),
            Err(Signal::InvalidOperation)
        );
        let z = d("0").quantize(-2, Rounding::HalfEven).unwrap();
        assert_eq!(z.to_sci_string(), "0.00");
        assert_eq!(
            d("9.9999999999999999999999999999").quantize(-27, Rounding::HalfUp),
            Err(Signal::InvalidOperation)
        );
    }

    #[test]
    fn rounding_modes_down_half_even_and_tiny_rescale() {
        let q = |s: &str, r: Rounding| d(s).quantize(0, r).unwrap().to_sci_string();
        assert_eq!(q("1.50", Rounding::Down), "1");
        assert_eq!(q("1.00", Rounding::Down), "1");
        assert_eq!(q("2.5", Rounding::HalfEven), "2");
        assert_eq!(q("3.5", Rounding::HalfEven), "4");
        assert_eq!(q("0.5", Rounding::HalfEven), "0");
        assert_eq!(q("0.001", Rounding::HalfUp), "0");
    }

    #[test]
    fn special_values_tiny_operands_and_ordering() {
        assert_eq!(d("Infinity").to_sci_string(), "Infinity");
        assert_eq!(d("-snan42").to_sci_string(), "-sNaN42");
        assert_eq!(d("0.0000001").to_sci_string(), "1E-7");
        assert_eq!(format!("{}", d("1.25")), "1.25");
        assert!(Decimal::parse("snanabc").is_err());
        assert!(Decimal::parse("1\u{a0}0").is_err());
        assert!(Decimal::parse("1e+").is_err());
        assert!(Decimal::parse("1e100000000000000000000000000").is_err());
        assert!(Decimal::parse("0e-99999999999999999999").is_err());
        assert!(Decimal::parse("1e-9999999999999999999").is_err());
        assert_eq!(d("0").add(&d("1.25")).to_sci_string(), "1.25");
        assert_eq!(d("1.25").add(&d("0")).to_sci_string(), "1.25");
        assert_eq!(
            d("1").add(&d("1e-40")).to_sci_string(),
            "1.000000000000000000000000000"
        );
        assert_eq!(d("1").add(&d("-2")).to_sci_string(), "-1");
        assert_eq!(
            d("1e-30").mul(&d("1e-999999")).to_sci_string(),
            "0E-1000026"
        );
        assert_eq!(
            d("1e-30").mul(&d("1e-999997")).to_sci_string(),
            "0E-1000026"
        );
        assert!(d("0") < d("1"));
        assert!(d("0") > d("-1"));
        assert!(d("-1") < d("1"));
        assert!(d("1") > d("-1"));
        assert!(d("-2") < d("-1"));
        assert!(d("-1") > d("-2"));
        assert_eq!(d("-5").abs().to_sci_string(), "5");
    }

    fn assert_same(a: &Decimal, b: &Decimal, label: &str) {
        assert_eq!(a.to_sci_string(), b.to_sci_string(), "{label}");
    }

    #[test]
    fn small_and_big_paths_match_reference() {
        assert_eq!(d(&"0".repeat(45)).to_sci_string(), "0");
        assert_eq!(d(&"9".repeat(40)).to_sci_string(), "9".repeat(40));
        assert!(Decimal::parse("1\u{0}").is_err());
        assert!(Decimal::parse("1_2\u{0}").is_err());
        assert_eq!(
            d("1").div(&d(&"9".repeat(28))).to_sci_string(),
            "1.000000000000000000000000000E-28"
        );
        assert_eq!(
            d("10000")
                .div(&d("1234567890123456789012345678"))
                .to_sci_string(),
            "8.100000072900000663390006043E-24"
        );
        assert_eq!(
            d("1234567890123456789012345678901")
                .div(&d("1"))
                .to_sci_string(),
            "1.234567890123456789012345679E+30"
        );
        assert_eq!(d("0").div(&d("5")).to_sci_string(), "0");
        assert_eq!(
            d(&format!("1{}", "2".repeat(40))).fixed(2, false),
            format!("1{}.00", "2".repeat(40))
        );
        let big_a = d(&format!("1.{}2", "0".repeat(40)));
        let big_b = d(&format!("1.{}200", "0".repeat(40)));
        assert_eq!(big_a, big_b);
        assert!(big_a < d(&format!("1.{}3", "0".repeat(40))));
        assert!(d("1.2") < d(&format!("1.2{}1", "0".repeat(40))));
        assert!(d(&format!("1.2{}1", "0".repeat(40))) > d("1.2"));
        assert_eq!(
            d(&"9".repeat(40)).add(&d(&"9".repeat(40))).to_sci_string(),
            "2.000000000000000000000000000E+40"
        );
        assert_eq!(
            d(&"1".repeat(30)).mul(&d(&"1".repeat(10))).to_sci_string(),
            "1.234567901111111111111111111E+38"
        );
        assert_eq!(
            d(&"1".repeat(29)).div(&d(&"1".repeat(29))).to_sci_string(),
            "1"
        );
        assert_eq!(
            d(&format!("4{}", "0".repeat(39)))
                .div(&d("2"))
                .to_sci_string(),
            "2.000000000000000000000000000E+39"
        );
    }

    #[test]
    fn limbs4_and_big_edge_cases() {
        let a28 = d(&"9".repeat(28));
        let b28 = d(&"9".repeat(28));
        assert_same(&mul(&a28, &b28), &mul_big(&a28, &b28, false, 0), "28x28");
        for exp in [
            -1_000_082i128,
            -1_000_081,
            -1_000_080,
            -1_000_068,
            -1_000_054,
            -1_000_040,
        ] {
            let x = finite_small(false, 5_000_000_000_000_000_000_000_000_000, exp);
            let y = finite_small(false, 1_000_000_000_000_000_000_000_000_000, 0);
            assert_same(&mul(&x, &y), &mul_big(&x, &y, false, exp), "drop boundary");
        }
        for (limbs, drop) in [
            ([1u128, 5 * POW10[13], 0, 0], 1usize),
            ([1, 5 * POW10[13], 0, 0], 14),
            ([1, 5 * POW10[13], 0, 0], 15),
            ([1, 5 * POW10[13], 0, 5 * POW10[13]], 28),
            ([1, 5 * POW10[13], 0, 5 * POW10[13]], 29),
            ([1, 5 * POW10[13], 0, 5 * POW10[13]], 42),
            ([1, 5 * POW10[13], 0, 5 * POW10[13]], 56),
            ([0, 0, 0, 5 * POW10[13]], 56),
        ] {
            let (q, cmp) = split_limbs4(limbs, drop);
            let full = big(&format!(
                "{:014}{:014}{:014}{:014}",
                limbs[3], limbs[2], limbs[1], limbs[0]
            ));
            let pow = ten_pow(drop);
            let (eq, er) = full.div_rem(&pow);
            assert_eq!(q.to_string(), eq.to_string(), "q drop={drop}");
            assert_eq!(cmp, er.cmp(&(&pow / 2u32)), "cmp drop={drop}");
        }
    }

    #[test]
    fn big_rescale_and_add_edge_cases() {
        let big40 = d(&format!("1{}", "2".repeat(39)));
        assert_eq!(
            fix_big(big40.clone(), Rounding::HalfEven).to_sci_string(),
            format!("1.{}E+39", "2".repeat(27))
        );
        assert_eq!(
            rescale(&big40, -2, Rounding::HalfEven).to_sci_string(),
            format!("1{}.00", "2".repeat(39))
        );
        assert_eq!(
            rescale(&big40, 2, Rounding::HalfEven).to_sci_string(),
            format!("1.{}E+39", "2".repeat(37))
        );
        assert_eq!(
            rescale(&big40, 50, Rounding::HalfEven).to_sci_string(),
            "0E+50"
        );
        assert_eq!(
            fix_big(
                finite_big(false, &"1".repeat(40), -1_000_080),
                Rounding::HalfEven
            )
            .to_sci_string(),
            "0E-1000026"
        );
        let b1 = d(&format!("1{}", "0".repeat(39)));
        let b2 = d(&format!("-1{}", "0".repeat(39)));
        assert_eq!(add_big(&b1, &b2, 0).to_sci_string(), "0");
        assert_eq!(
            add_big(&d(&format!("2{}", "0".repeat(39))), &b2, 0).to_sci_string(),
            "1.000000000000000000000000000E+39"
        );
        assert_eq!(
            add_big(&b1, &d(&format!("-2{}", "0".repeat(39))), 0).to_sci_string(),
            "-1.000000000000000000000000000E+39"
        );
        assert_eq!(
            add_big(&b1, &d("1E-50"), -50).to_sci_string(),
            "1.000000000000000000000000000E+39"
        );
    }

    #[test]
    fn big_div_and_round_change_helpers() {
        assert_eq!(
            div_big(&d(&format!("4{}", "0".repeat(39))), &d("2"), false, 0).to_sci_string(),
            "2.000000000000000000000000000E+39"
        );
        assert_eq!(
            div_big(&d(&format!("1{}", "0".repeat(39))), &d("3"), false, 0).to_sci_string(),
            "3.333333333333333333333333333E+38"
        );
        assert_eq!(
            div_big(&d("1"), &d(&format!("3{}", "0".repeat(39))), false, 0).to_sci_string(),
            "3.333333333333333333333333333E-40"
        );
        assert_eq!(d("1").digits_cow().as_ref(), "1");
        assert_eq!(d("Infinity").digits_cow().as_ref(), "0");
        assert_eq!(d("Infinity").coeff_len(), 1);
        assert_eq!(
            rescale(&d("Infinity"), 0, Rounding::HalfEven).to_sci_string(),
            "Infinity"
        );
        assert_eq!(round_change("200", 1, Rounding::Down), 0);
        assert_eq!(round_change("210", 1, Rounding::Down), -1);
        assert_eq!(round_change("240", 1, Rounding::HalfUp), -1);
        assert_eq!(round_change("250", 1, Rounding::HalfUp), 1);
        assert_eq!(round_change("500", 0, Rounding::HalfEven), -1);
        assert_eq!(round_change("501", 0, Rounding::HalfEven), 1);
    }

    fn gen_dec(next: &mut impl FnMut() -> u64) -> Decimal {
        let len = 1 + (next() % 28) as usize;
        let mut text = String::with_capacity(len + 1);
        if next().is_multiple_of(2) {
            text.push('-');
        }
        text.push((b'1' + (next() % 9) as u8) as char);
        for _ in 1..len {
            text.push((b'0' + (next() % 10) as u8) as char);
        }
        let exp = (next() % 60) as i128 - 30;
        d(&format!("{text}E{exp}"))
    }

    #[test]
    fn randomised_fast_paths_match_reference() {
        let mut seed = 0x9e37_79b9_7f4a_7c15u64;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        for case in 0..200 {
            let (a, b) = (gen_dec(&mut next), gen_dec(&mut next));
            let em = a.exp.min(b.exp);
            assert_same(&add(&a, &b), &add_big(&a, &b, em), &format!("add #{case}"));
            let (neg, pe) = (a.negative ^ b.negative, a.exp + b.exp);
            assert_same(
                &mul(&a, &b),
                &mul_big(&a, &b, neg, pe),
                &format!("m #{case}"),
            );
            assert_same(
                &div(&a, &b),
                &div_big(&a, &b, neg, a.exp - b.exp),
                &format!("d #{case}"),
            );
            for r in [Rounding::HalfEven, Rounding::HalfUp, Rounding::Down] {
                let qexp = a.exp + (next() % 30) as i128 - 10;
                assert_eq!(
                    rescale(&a, qexp, r).to_sci_string(),
                    rescale_big(&a, qexp, r).to_sci_string()
                );
            }
        }
        assert_eq!(d("1.23").cmp_value(&d("1.23")), Ordering::Equal);
    }

    #[test]
    fn carry_and_rescale_edge_cases() {
        assert_eq!(d("Infinity").to_fixed_string(), "Infinity");
        assert_eq!(d("-Infinity").cmp_value(&d("1")), Ordering::Less);
        assert_eq!(d("Infinity").cmp_value(&d("1")), Ordering::Greater);
        assert_eq!(d("1").cmp_value(&d("Infinity")), Ordering::Less);
        assert_eq!(d("Infinity").cmp_value(&d("Infinity")), Ordering::Equal);
        assert_eq!(
            rescale(&d("1"), -40, Rounding::HalfEven).to_sci_string(),
            format!("1.{}", "0".repeat(40))
        );
        assert_eq!(
            fix(finite_big(false, &"9".repeat(40), 0), Rounding::HalfEven).to_sci_string(),
            format!("1.{}E+40", "0".repeat(27))
        );
        assert_eq!(
            round_limbs4_half_even(
                false,
                [0, 9 * POW10[13] + 5 * POW10[12], BASE14 - 1, POW10[13] - 1],
                55,
                0,
                28,
            )
            .to_sci_string(),
            format!("1.{}E+55", "0".repeat(27))
        );
    }
}
