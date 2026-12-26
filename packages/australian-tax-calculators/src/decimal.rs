//! The subset of Python's `decimal` module the engine uses.
//!
//! Parsing follows CPython's `Decimal(str)` (the C `_decimal` module): exact,
//! with surrounding Python whitespace, underscores and any Unicode decimal
//! digit accepted. Arithmetic ports CPython's reference `_pydecimal`
//! algorithms (`__add__`, `__mul__`, `__truediv__`, `__neg__`, `quantize`,
//! `_fix`, `_rescale`, `_check_nans`) for the default context: 28 digits,
//! ROUND_HALF_EVEN, Emax 999999, Emin -999999, clamp 0 (precision settable per
//! thread, as `localcontext` sets it), and traps on
//! InvalidOperation, DivisionByZero and Overflow.
//!
//! Finite coefficients of at most 38 digits live inline in a `u128` (`Repr::Small`).
//! Beyond Python's module, an inexact result (or one built from one) records its
//! working at 120 digits lazily beside it, which only `cents`, `half_up` and
//! `working_text` resolve.

use std::borrow::Cow;
use std::cmp::Ordering;
use std::sync::{Arc, OnceLock};

use num_bigint::BigUint;
use num_integer::Integer;
use num_traits::Zero;

use crate::pytext;

const EMAX: i128 = 999_999;
const EMIN: i128 = -999_999;
/// The digits kept beside a result that the context's precision cut.
const WHOLE: i128 = 120;
/// The most digits a working prints of a number settled from its 120.
const PRINTED: usize = 40;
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

thread_local! {
    /// The context precision: 28 by default, as `decimal.getcontext().prec`.
    static PRECISION: std::cell::Cell<i128> = const { std::cell::Cell::new(28) };
}

/// The current context precision.
pub fn prec() -> i128 {
    PRECISION.with(std::cell::Cell::get)
}

fn etiny() -> i128 {
    EMIN - prec() + 1
}

fn etop() -> i128 {
    EMAX - prec() + 1
}

fn fast_prec() -> Option<i128> {
    let p = prec();
    (1..=28).contains(&p).then_some(p)
}

/// `with localcontext() as c: c.prec = digits; ...`: run `f` at `digits`.
pub fn with_precision<T>(digits: i128, f: impl FnOnce() -> T) -> T {
    let previous = PRECISION.with(|p| p.replace(digits));
    let result = f();
    PRECISION.with(|p| p.set(previous));
    result
}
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
    /// Payload digits without leading zeros ("" for none) and whether signalling.
    NaN(String, bool),
}

#[derive(Clone, Copy, Debug)]
enum BinOp {
    Add,
    Mul,
    Div,
}

impl BinOp {
    fn apply(self, a: &Decimal, b: &Decimal) -> Calc<Decimal> {
        let out = match self {
            BinOp::Add => add_inner(a, b)?,
            BinOp::Mul => mul_inner(a, b)?,
            BinOp::Div => div_inner(a, b)?,
        };
        Ok(out.0)
    }
}

#[derive(Debug)]
enum ShadowOp {
    Neg(Decimal),
    Bin(BinOp, Decimal, Decimal),
}

#[derive(Debug)]
struct ShadowNode {
    /// The cut result at the operation's precision, always with `whole: None`.
    cut: Decimal,
    op: Option<ShadowOp>,
    resolved: OnceLock<Option<Decimal>>,
}

#[derive(Clone, Debug)]
struct Whole {
    flipped: bool,
    node: Arc<ShadowNode>,
}

impl Drop for ShadowNode {
    fn drop(&mut self) {
        let mut stack = Vec::new();
        self.take_children(&mut stack);
        while let Some(arc) = stack.pop() {
            if let Ok(mut node) = Arc::try_unwrap(arc) {
                node.take_children(&mut stack);
            }
        }
    }
}

impl ShadowNode {
    fn take_children(&mut self, stack: &mut Vec<Arc<ShadowNode>>) {
        let Some(op) = self.op.take() else {
            return;
        };
        let mut push = |mut d: Decimal| {
            if let Some(w) = d.whole.take() {
                stack.push(w.node);
            }
        };
        match op {
            ShadowOp::Neg(a) => push(a),
            ShadowOp::Bin(_, a, b) => {
                push(a);
                push(b);
            }
        }
    }

    fn compute(&self) -> Option<Decimal> {
        let value = match self.op.as_ref()? {
            ShadowOp::Neg(a) => a.whole_resolved().into_owned(),
            ShadowOp::Bin(op, a, b) => {
                let a = a.whole_resolved();
                let b = b.whole_resolved();
                with_precision(WHOLE, || op.apply(&a, &b)).ok()?
            }
        };
        (value.order(&self.cut) != Ordering::Equal).then_some(value)
    }

    /// Resolve this node and any unresolved ancestors iteratively, avoiding
    /// stack overflow on long arithmetic chains and memoizing shared DAG nodes.
    fn resolve(&self) -> Option<&Decimal> {
        if let Some(cached) = self.resolved.get() {
            return cached.as_ref();
        }
        let mut stack = vec![(self, false)];
        while let Some((node, children_done)) = stack.pop() {
            if node.resolved.get().is_some() {
                continue;
            }
            if !children_done {
                stack.push((node, true));
                if let Some(op) = &node.op {
                    match op {
                        ShadowOp::Neg(a) => {
                            if let Some(w) = &a.whole
                                && w.node.resolved.get().is_none()
                            {
                                stack.push((w.node.as_ref(), false));
                            }
                        }
                        ShadowOp::Bin(_, a, b) => {
                            for d in [a, b] {
                                if let Some(w) = &d.whole
                                    && w.node.resolved.get().is_none()
                                {
                                    stack.push((w.node.as_ref(), false));
                                }
                            }
                        }
                    }
                }
                continue;
            }
            let _ = node.resolved.set(node.compute());
        }
        self.resolved.get().and_then(Option::as_ref)
    }
}

/// A decimal value: `(-1)**negative * coefficient * 10**exp` for finite values.
#[derive(Clone, Debug)]
pub struct Decimal {
    negative: bool,
    exp: i128,
    repr: Repr,
    /// The deferred working at `WHOLE` digits, where the precision may have cut this value.
    whole: Option<Whole>,
}

/// A signal that the default context traps and Python raises as an exception.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signal {
    InvalidOperation,
    DivisionByZero,
    Overflow,
}

impl Signal {
    /// The exception class name CPython raises for the signal.
    pub fn name(self) -> &'static str {
        match self {
            Signal::InvalidOperation => "InvalidOperation",
            Signal::DivisionByZero => "DivisionByZero",
            Signal::Overflow => "Overflow",
        }
    }

    /// The stable refusal code for the signal.
    pub fn code(self) -> &'static str {
        match self {
            Signal::InvalidOperation => "decimal.invalid_operation",
            Signal::DivisionByZero => "decimal.division_by_zero",
            Signal::Overflow => "decimal.overflow",
        }
    }
}

pub type Calc<T> = Result<T, Signal>;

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
        whole: None,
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
            whole: None,
        };
    }
    Decimal {
        negative,
        exp,
        repr: Repr::Big(trimmed.to_string()),
        whole: None,
    }
}

fn infinity(negative: bool) -> Decimal {
    Decimal {
        negative,
        exp: 0,
        repr: Repr::Infinite,
        whole: None,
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

    fn without_whole(&self) -> Decimal {
        Decimal {
            negative: self.negative,
            exp: self.exp,
            repr: self.repr.clone(),
            whole: None,
        }
    }

    /// The resolved 120-digit value (only when already resolved by post-order DFS),
    /// or `self` without its shadow.
    fn whole_resolved(&self) -> Cow<'_, Decimal> {
        if let Some(whole) = &self.whole
            && let Some(Some(value)) = whole.node.resolved.get()
        {
            if whole.flipped {
                let mut flipped = value.clone();
                flipped.negative = !flipped.negative;
                return Cow::Owned(flipped);
            }
            return Cow::Borrowed(value);
        }
        Cow::Owned(self.without_whole())
    }

    fn resolve_whole(&self) -> Option<Decimal> {
        let whole = self.whole.as_ref()?;
        let mut value = whole.node.resolve()?.clone();
        if whole.flipped {
            value.negative = !value.negative;
        }
        Some(value)
    }

    fn with_bin_shadow(mut self, inexact: bool, op: BinOp, a: &Decimal, b: &Decimal) -> Decimal {
        if prec() < WHOLE && (inexact || a.whole.is_some() || b.whole.is_some()) {
            let cut = self.without_whole();
            self.whole = Some(Whole {
                flipped: false,
                node: Arc::new(ShadowNode {
                    cut,
                    op: Some(ShadowOp::Bin(op, a.clone(), b.clone())),
                    resolved: OnceLock::new(),
                }),
            });
        }
        self
    }

    /// The value with its sign flipped, uncut.
    fn flipped(&self) -> Decimal {
        let mut out = self.clone();
        out.negative = !out.negative;
        if let Some(whole) = &mut out.whole {
            whole.flipped = !whole.flipped;
        }
        out
    }

    /// The 120 digits behind a value that the precision cut, settled at 60
    /// places: that puts an exact number back where the cut took it from.
    fn settled(&self) -> Option<Calc<Decimal>> {
        let whole = self.resolve_whole()?;
        Some(with_precision(WHOLE, || {
            whole.quantize(-60, Rounding::HalfEven)
        }))
    }

    /// The value to the cent, half up, as [`Decimal::half_up`] rounds.
    pub fn cents(&self) -> Calc<Decimal> {
        self.half_up(-2)
    }

    /// The value to the exponent `to`, half up. A value that the precision cut is
    /// settled first, which moves only a value within 5e-61 of a half.
    pub fn half_up(&self, to: i128) -> Calc<Decimal> {
        let shown = self.quantize(to, Rounding::HalfUp)?;
        let Some(settled) = self.settled() else {
            return Ok(shown);
        };
        let settled = with_precision(WHOLE, || settled?.quantize(to, Rounding::HalfUp))?;
        Ok(if settled.equals(&shown)? {
            shown
        } else {
            settled
        })
    }

    /// The value as a working prints it: a value that the precision cut is
    /// printed settled, as `cents` reads it, where that takes at most 40 digits.
    pub fn working_text(&self) -> String {
        match self.settled() {
            Some(Ok(settled)) if settled.digits_cow().trim_end_matches('0').len() <= PRINTED => {
                let text = settled.fixed_format();
                text.trim_end_matches('0').trim_end_matches('.').to_string()
            }
            _ => self.to_sci_string(),
        }
    }

    /// `Decimal(text)` with CPython's exact string conversion.
    pub fn parse(text: &str) -> Calc<Decimal> {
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

    /// A worksheet's typed decimal input. Non-finite values reach the worksheet's own refusal.
    pub(crate) fn parse_input(text: &str) -> Calc<Decimal> {
        let parsed = Self::parse(text)?;
        let stripped = pytext::strip(text);
        let unsigned = stripped.strip_prefix('-').unwrap_or(stripped);
        if !parsed.is_finite()
            || unsigned
                .splitn(2, '.')
                .all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()))
        {
            Ok(parsed)
        } else {
            Err(Signal::InvalidOperation)
        }
    }

    pub fn is_finite(&self) -> bool {
        matches!(self.repr, Repr::Small(..) | Repr::Big(..))
    }

    fn is_nan(&self) -> bool {
        matches!(self.repr, Repr::NaN(..))
    }

    fn is_snan(&self) -> bool {
        matches!(self.repr, Repr::NaN(_, true))
    }

    fn is_infinite(&self) -> bool {
        matches!(self.repr, Repr::Infinite)
    }

    /// Python's truth value is false only for a finite zero.
    pub fn is_zero(&self) -> bool {
        matches!(self.repr, Repr::Small(0, _))
    }

    pub fn exponent(&self) -> i128 {
        self.exp
    }

    pub fn adjusted(&self) -> i128 {
        if self.is_finite() {
            self.exp + self.coeff_len() as i128 - 1
        } else {
            0
        }
    }

    /// `_check_nans`: a signalling NaN raises, a quiet NaN propagates.
    fn check_nans(&self, other: Option<&Decimal>) -> Calc<Option<Decimal>> {
        if self.is_snan() || other.is_some_and(Decimal::is_snan) {
            return Err(Signal::InvalidOperation);
        }
        if self.is_nan() {
            return Ok(Some(self.fix_nan()));
        }
        Ok(other.filter(|o| o.is_nan()).map(Decimal::fix_nan))
    }

    /// `_fix_nan`: keep at most `prec` payload digits, dropping the leading ones.
    fn fix_nan(&self) -> Decimal {
        let Repr::NaN(payload, signalling) = &self.repr else {
            return self.clone();
        };
        let mut payload = payload.clone();
        if payload.len() as i128 > prec() {
            payload = payload[payload.len() - prec() as usize..]
                .trim_start_matches('0')
                .to_string();
        }
        Decimal {
            negative: self.negative,
            exp: self.exp,
            repr: Repr::NaN(payload, *signalling),
            whole: None,
        }
    }

    /// `-self`: a zero becomes positive under ROUND_HALF_EVEN.
    pub fn neg(&self) -> Calc<Decimal> {
        if !self.is_finite() {
            if let Some(nan) = self.check_nans(None)? {
                return Ok(nan);
            }
            return Ok(infinity(!self.negative));
        }
        let negative = !self.is_zero() && !self.negative;
        let flipped = self.flipped();
        let answer = Decimal {
            negative,
            exp: flipped.exp,
            repr: flipped.repr.clone(),
            whole: None,
        };
        let (mut out, inexact) = fix_inner(answer, Rounding::HalfEven)?;
        if prec() < WHOLE && (inexact || flipped.whole.is_some()) {
            let cut = out.without_whole();
            out.whole = Some(Whole {
                flipped: false,
                node: Arc::new(ShadowNode {
                    cut,
                    op: Some(ShadowOp::Neg(flipped)),
                    resolved: OnceLock::new(),
                }),
            });
        }
        Ok(out)
    }

    pub fn add(&self, other: &Decimal) -> Calc<Decimal> {
        if !self.is_finite() || !other.is_finite() {
            if let Some(nan) = self.check_nans(Some(other))? {
                return Ok(nan);
            }
            if self.is_infinite() {
                if self.negative != other.negative && other.is_infinite() {
                    return Err(Signal::InvalidOperation);
                }
                return Ok(self.clone());
            }
            return Ok(other.clone());
        }
        let (out, inexact) = add_inner(self, other)?;
        Ok(out.with_bin_shadow(inexact, BinOp::Add, self, other))
    }

    pub fn sub(&self, other: &Decimal) -> Calc<Decimal> {
        // NaNs are checked before the sign flip, as `__sub__` does.
        if (!self.is_finite() || !other.is_finite())
            && let Some(nan) = self.check_nans(Some(other))?
        {
            return Ok(nan);
        }
        // `__sub__` is `__add__(other.copy_negate())`.
        self.add(&other.flipped())
    }

    pub fn mul(&self, other: &Decimal) -> Calc<Decimal> {
        let negative = self.negative ^ other.negative;
        if !self.is_finite() || !other.is_finite() {
            if let Some(nan) = self.check_nans(Some(other))? {
                return Ok(nan);
            }
            if (self.is_infinite() && other.is_zero()) || (other.is_infinite() && self.is_zero()) {
                return Err(Signal::InvalidOperation);
            }
            return Ok(infinity(negative));
        }
        let (out, inexact) = mul_inner(self, other)?;
        Ok(out.with_bin_shadow(inexact, BinOp::Mul, self, other))
    }

    pub fn div(&self, other: &Decimal) -> Calc<Decimal> {
        let negative = self.negative ^ other.negative;
        if !self.is_finite() || !other.is_finite() {
            if let Some(nan) = self.check_nans(Some(other))? {
                return Ok(nan);
            }
            if self.is_infinite() && other.is_infinite() {
                return Err(Signal::InvalidOperation);
            }
            if self.is_infinite() {
                return Ok(infinity(negative));
            }
            return Ok(finite_small(negative, 0, etiny()));
        }
        let (out, inexact) = div_inner(self, other)?;
        Ok(out.with_bin_shadow(inexact, BinOp::Div, self, other))
    }

    /// `self.quantize(Decimal(f"1E{exp}"), rounding=rounding)`.
    pub fn quantize(&self, exp: i128, rounding: Rounding) -> Calc<Decimal> {
        if !self.is_finite() {
            if let Some(nan) = self.check_nans(None)? {
                return Ok(nan);
            }
            return Err(Signal::InvalidOperation);
        }
        if !(etiny()..=EMAX).contains(&exp) {
            return Err(Signal::InvalidOperation);
        }
        if self.is_zero() {
            return Ok(fix_small_inner(self.negative, 0, exp, rounding)?.0);
        }
        if self.adjusted() > EMAX || self.adjusted() - exp + 1 > prec() {
            return Err(Signal::InvalidOperation);
        }
        let answer = rescale(self, exp, rounding);
        if answer.adjusted() > EMAX || answer.coeff_len() as i128 > prec() {
            return Err(Signal::InvalidOperation);
        }
        Ok(fix_inner(answer, rounding)?.0)
    }

    /// `Decimal(n)` for an integer.
    pub fn from_int(n: i64) -> Decimal {
        finite_small(n < 0, u128::from(n.unsigned_abs()), 0)
    }

    /// `self % other` for finite operands: the remainder of the truncated
    /// quotient, with the dividend's sign, as `_pydecimal._divide` gives it.
    pub fn rem(&self, other: &Decimal) -> Calc<Decimal> {
        if !self.is_finite() || !other.is_finite() || other.is_zero() {
            if let Some(nan) = self.check_nans(Some(other))? {
                return Ok(nan);
            }
            if self.is_infinite() || other.is_zero() {
                return Err(Signal::InvalidOperation);
            }
            // A finite dividend over infinity is its own remainder (keeping its shadow if unrounded).
            let (mut out, inexact) = fix_inner(self.without_whole(), Rounding::HalfEven)?;
            if !inexact {
                out.whole.clone_from(&self.whole);
            }
            return Ok(out);
        }
        let ideal = self.exp.min(other.exp);
        let expdiff = self.adjusted() - other.adjusted();
        if self.is_zero() || expdiff <= -2 {
            return Ok(fix_inner(rescale(self, ideal, Rounding::HalfEven), Rounding::HalfEven)?.0);
        }
        if expdiff > prec() {
            return Err(Signal::InvalidOperation);
        }
        if let (Repr::Small(av, al), Repr::Small(bv, bl)) = (&self.repr, &other.repr) {
            let as_ = self.exp - ideal;
            let bs = other.exp - ideal;
            if usize::from(*al) as i128 + as_ <= MAX_SMALL_DIGITS as i128
                && usize::from(*bl) as i128 + bs <= MAX_SMALL_DIGITS as i128
            {
                let lhs = av * POW10[as_ as usize];
                let rhs = bv * POW10[bs as usize];
                let (quot, rem) = (lhs / rhs, lhs % rhs);
                if i128::from(digit_len_u128(quot)) > prec() {
                    return Err(Signal::InvalidOperation);
                }
                return Ok(fix_small_inner(self.negative, rem, ideal, Rounding::HalfEven)?.0);
            }
        }
        rem_big(self, other, ideal)
    }

    /// `to_integral_value()`: rounded half even to a whole number, unbounded by precision.
    pub fn to_integral_value(&self) -> Calc<Decimal> {
        if !self.is_finite() {
            if let Some(nan) = self.check_nans(None)? {
                return Ok(nan);
            }
            return Ok(self.clone());
        }
        if self.exp >= 0 {
            return Ok(self.clone());
        }
        Ok(rescale(self, 0, Rounding::HalfEven))
    }

    /// `str(self)`, Python's to-sci-string with a capital `E`.
    pub fn to_sci_string(&self) -> String {
        let sign = if self.negative { "-" } else { "" };
        let mut buf = [0u8; 39];
        let digits = match &self.repr {
            Repr::Infinite => return format!("{sign}Infinity"),
            Repr::NaN(payload, signalling) => {
                let name = if *signalling { "sNaN" } else { "NaN" };
                return format!("{sign}{name}{payload}");
            }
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
    pub fn fixed_format(&self) -> String {
        let sign = if self.negative { "-" } else { "" };
        let mut buf = [0u8; 39];
        let (digits, exp) = match &self.repr {
            Repr::Small(0, _) if self.exp > 0 => ("0", 0),
            Repr::Small(v, _) => (write_u128_digits(*v, &mut buf), self.exp),
            Repr::Big(s) => (s.as_str(), self.exp),
            Repr::Infinite | Repr::NaN(..) => return self.to_sci_string(),
        };
        let dotplace = exp + digits.len() as i128;
        let (whole, frac) = place_point(digits, dotplace, false);
        format!("{sign}{whole}{frac}")
    }

    /// `format(self, ",.{places}f")` (grouped) or `format(self, ".{places}f")`.
    /// Callers bound the exponent first, as the Python callers do.
    pub fn fixed(&self, places: u32, grouped: bool) -> String {
        let finite = match &self.repr {
            Repr::Small(v, len) => Finite::Small(*v, *len),
            Repr::Big(s) => Finite::Big(s.as_str()),
            Repr::Infinite | Repr::NaN(..) => return self.to_sci_string(),
        };
        let (neg, coeff, exp) = rescale_finite(
            self.negative,
            finite,
            self.exp,
            -(places as i128),
            Rounding::HalfEven,
        );
        let sign = if neg { "-" } else { "" };
        let mut buf = [0u8; 39];
        let digits = match &coeff {
            FiniteCoeff::Small(v, _) => write_u128_digits(*v, &mut buf),
            FiniteCoeff::Big(s) => s.as_str(),
        };
        let dotplace = exp + digits.len() as i128;
        let (whole, frac) = place_point(digits, dotplace, false);
        if !grouped {
            return format!("{sign}{whole}{frac}");
        }
        let mut out = String::from(sign);
        for (i, ch) in whole.chars().enumerate() {
            if i > 0 && (whole.len() - i).is_multiple_of(3) {
                out.push(',');
            }
            out.push(ch);
        }
        out.push_str(&frac);
        out
    }

    /// `<`, `<=`, `>`, `>=`: any NaN raises InvalidOperation.
    pub fn compare(&self, other: &Decimal) -> Calc<Ordering> {
        if self.is_nan() || other.is_nan() {
            return Err(Signal::InvalidOperation);
        }
        Ok(self.order(other))
    }

    /// `==`: a signalling NaN raises, a quiet NaN equals nothing.
    pub fn equals(&self, other: &Decimal) -> Calc<bool> {
        if self.is_snan() || other.is_snan() {
            return Err(Signal::InvalidOperation);
        }
        if self.is_nan() || other.is_nan() {
            return Ok(false);
        }
        Ok(self.order(other) == Ordering::Equal)
    }

    pub fn lt(&self, other: &Decimal) -> Calc<bool> {
        Ok(self.compare(other)? == Ordering::Less)
    }

    pub fn le(&self, other: &Decimal) -> Calc<bool> {
        Ok(self.compare(other)? != Ordering::Greater)
    }

    pub fn gt(&self, other: &Decimal) -> Calc<bool> {
        Ok(self.compare(other)? == Ordering::Greater)
    }

    /// Ordering of two non-NaN values, infinities included.
    fn order(&self, other: &Decimal) -> Ordering {
        let (af, bf) = match (&self.repr, &other.repr) {
            (Repr::Small(av, al), Repr::Small(bv, bl)) => {
                (Finite::Small(*av, *al), Finite::Small(*bv, *bl))
            }
            (Repr::Small(av, al), Repr::Big(bs)) => (Finite::Small(*av, *al), Finite::Big(bs)),
            (Repr::Big(as_), Repr::Small(bv, bl)) => (Finite::Big(as_), Finite::Small(*bv, *bl)),
            (Repr::Big(as_), Repr::Big(bs)) => (Finite::Big(as_), Finite::Big(bs)),
            _ => {
                let rank = |d: &Decimal| match (d.is_infinite(), d.negative) {
                    (true, true) => -1,
                    (true, false) => 1,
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
            whole: None,
        };
    }
    let mut digits = String::with_capacity(sig_len);
    digits.push_str(int);
    digits.push_str(frac);
    Decimal {
        negative,
        exp,
        repr: Repr::Big(digits),
        whole: None,
    }
}

/// Infinity and the NaNs: `Some(None)` for a NaN with a malformed payload,
/// `None` when the text is not a special value at all.
fn special_value(negative: bool, lower: &str) -> Option<Option<Decimal>> {
    let special = |repr| Decimal {
        negative,
        exp: 0,
        repr,
        whole: None,
    };
    if lower == "inf" || lower == "infinity" {
        return Some(Some(special(Repr::Infinite)));
    }
    ["snan", "nan"].iter().find_map(|prefix| {
        let payload = lower.strip_prefix(prefix)?;
        Some(payload.bytes().all(|b| b.is_ascii_digit()).then(|| {
            special(Repr::NaN(
                payload.trim_start_matches('0').to_string(),
                *prefix == "snan",
            ))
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
    finite: Finite<'_>,
    from_exp: i128,
    exp: i128,
    rounding: Rounding,
) -> (bool, FiniteCoeff, i128) {
    if matches!(finite, Finite::Small(0, _)) {
        return (negative, FiniteCoeff::Small(0, 1), exp);
    }
    if let Finite::Small(v, len) = finite {
        if from_exp >= exp {
            let pad = from_exp - exp;
            if i128::from(len) + pad <= MAX_SMALL_DIGITS as i128 {
                let p = pad as usize;
                return (
                    negative,
                    FiniteCoeff::Small(v * POW10[p], len + p as u8),
                    exp,
                );
            }
        } else {
            let drop = exp - from_exp;
            let coeff = if drop > i128::from(len) {
                0
            } else {
                let pow = POW10[drop as usize];
                let q = v / pow;
                let rem = v % pow;
                if round_change_rem(q, rem, pow, rounding) == 1 {
                    q + 1
                } else {
                    q
                }
            };
            return (
                negative,
                FiniteCoeff::Small(coeff, digit_len_u128(coeff)),
                exp,
            );
        }
    }
    let digits = match finite {
        Finite::Small(v, _) => Cow::Owned(v.to_string()),
        Finite::Big(s) => Cow::Borrowed(s),
    };
    rescale_big_digits(negative, digits, from_exp, exp, rounding)
}

fn rescale(value: &Decimal, exp: i128, rounding: Rounding) -> Decimal {
    let (negative, coeff, exp) = match &value.repr {
        Repr::Small(v, len) => rescale_finite(
            value.negative,
            Finite::Small(*v, *len),
            value.exp,
            exp,
            rounding,
        ),
        Repr::Big(s) => {
            rescale_big_digits(value.negative, Cow::Borrowed(s), value.exp, exp, rounding)
        }
        Repr::Infinite | Repr::NaN(..) => return value.clone(),
    };
    Decimal {
        negative,
        exp,
        repr: coeff.into_repr(),
        whole: None,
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
        whole: None,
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

fn fix_small_inner(
    negative: bool,
    value: u128,
    exp: i128,
    rounding: Rounding,
) -> Calc<(Decimal, bool)> {
    if value == 0 {
        let new_exp = exp.clamp(etiny(), EMAX);
        return Ok((finite_small(negative, 0, new_exp), false));
    }
    let len = digit_len_u128(value);
    let p = prec();
    let mut exp_min = i128::from(len) + exp - p;
    if exp_min > etop() {
        return Err(Signal::Overflow);
    }
    exp_min = exp_min.max(etiny());
    if exp >= exp_min {
        return Ok((
            Decimal {
                negative,
                exp,
                repr: Repr::Small(value, len),
                whole: None,
            },
            false,
        ));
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
        if i128::from(digit_len_u128(coeff)) > p {
            coeff /= 10;
            exp_min += 1;
        }
    }
    if exp_min > etop() {
        return Err(Signal::Overflow);
    }
    Ok((finite_small(negative, coeff, exp_min), changed != 0))
}

/// `_pydecimal.Decimal._fix`: round to the context, clamp zero exponents and
/// raise Overflow above Emax. Returns `(result, inexact)`.
fn fix_inner(value: Decimal, rounding: Rounding) -> Calc<(Decimal, bool)> {
    if let Repr::Small(v, _) = value.repr {
        return fix_small_inner(value.negative, v, value.exp, rounding);
    }
    fix_big_inner(value, rounding)
}

fn fix_big_inner(value: Decimal, rounding: Rounding) -> Calc<(Decimal, bool)> {
    let digits = value.digits_cow();
    let mut exp_min = digits.len() as i128 + value.exp - prec();
    if exp_min > etop() {
        return Err(Signal::Overflow);
    }
    exp_min = exp_min.max(etiny());
    if value.exp >= exp_min {
        return Ok((value.without_whole(), false));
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
        if coeff.len() as i128 > prec() {
            coeff.pop();
            exp_min += 1;
        }
    }
    if exp_min > etop() {
        return Err(Signal::Overflow);
    }
    Ok((finite_big(value.negative, &coeff, exp_min), changed != 0))
}

fn add_inner(a: &Decimal, b: &Decimal) -> Calc<(Decimal, bool)> {
    let exp = a.exp.min(b.exp);
    if a.is_zero() && b.is_zero() {
        return fix_small_inner(a.negative && b.negative, 0, exp, Rounding::HalfEven);
    }
    if a.is_zero() {
        let exp = exp.max(b.exp - prec() - 1);
        return fix_inner(rescale(b, exp, Rounding::HalfEven), Rounding::HalfEven);
    }
    if b.is_zero() {
        let exp = exp.max(a.exp - prec() - 1);
        return fix_inner(rescale(a, exp, Rounding::HalfEven), Rounding::HalfEven);
    }
    if let (Some(p), Repr::Small(av, al), Repr::Small(bv, bl)) = (fast_prec(), &a.repr, &b.repr) {
        let (tneg, mut tv, tl, texp, oneg, mut ov, mut ol, mut oexp) = if a.exp < b.exp {
            (b.negative, *bv, *bl, b.exp, a.negative, *av, *al, a.exp)
        } else {
            (a.negative, *av, *al, a.exp, b.negative, *bv, *bl, b.exp)
        };
        let floor = texp + (-1i128).min(i128::from(tl) - p - 2);
        let mut tiny_replaced = false;
        if i128::from(ol) + oexp - 1 < floor {
            ov = 1;
            ol = 1;
            oexp = floor;
            tiny_replaced = true;
        }
        let max_exp = (texp + i128::from(tl)).max(oexp + i128::from(ol));
        if max_exp - oexp <= (MAX_SMALL_DIGITS - 1) as i128 {
            tv *= POW10[(texp - oexp) as usize];
            let (neg, result) = if tneg != oneg {
                match tv.cmp(&ov) {
                    Ordering::Equal => return fix_small_inner(false, 0, exp, Rounding::HalfEven),
                    Ordering::Less => (oneg, ov - tv),
                    Ordering::Greater => (tneg, tv - ov),
                }
            } else {
                (tneg, tv + ov)
            };
            let (out, inexact) = fix_small_inner(neg, result, oexp, Rounding::HalfEven)?;
            return Ok((out, inexact || tiny_replaced));
        }
    }
    add_big_inner(a, b, exp)
}

fn add_big_inner(a: &Decimal, b: &Decimal, exp: i128) -> Calc<(Decimal, bool)> {
    // _normalize: a tiny operand is replaced by 10**exp, which rounds identically.
    let (mut tmp, mut other) = if a.exp < b.exp {
        (b.without_whole(), a.without_whole())
    } else {
        (a.without_whole(), b.without_whole())
    };
    let floor = tmp.exp + (-1i128).min(tmp.coeff_len() as i128 - prec() - 2);
    let mut tiny_replaced = false;
    if other.coeff_len() as i128 + other.exp - 1 < floor {
        other = finite_small(other.negative, 1, floor);
        tiny_replaced = true;
    }
    let tmp_int = big(&tmp.digits_cow()) * ten_pow((tmp.exp - other.exp) as usize);
    tmp.exp = other.exp;
    let other_int = big(&other.digits_cow());
    let (big_int, small_int, big_negative) = if tmp.negative != other.negative {
        match tmp_int.cmp(&other_int) {
            Ordering::Equal => return fix_small_inner(false, 0, exp, Rounding::HalfEven),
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
    let (out, inexact) = fix_big_inner(
        finite_big(big_negative, &result.to_string(), tmp.exp),
        Rounding::HalfEven,
    )?;
    Ok((out, inexact || tiny_replaced))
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
/// `(quotient, cmp_half, rem_zero)`.
fn split_limbs4(limbs: [u128; 4], drop: usize) -> (u128, Ordering, bool) {
    let limb_idx = drop / 14;
    let rem_digits = drop % 14;
    if limb_idx == 4 {
        let sticky = (limbs[0] | limbs[1] | limbs[2]) != 0;
        let rem_zero = limbs[3] == 0 && !sticky;
        let cmp_half = limbs[3].cmp(&(5 * POW10[13])).then(if sticky {
            Ordering::Greater
        } else {
            Ordering::Equal
        });
        return (0, cmp_half, rem_zero);
    }
    let pow = POW10[rem_digits];
    let (cmp_half, rem_zero) = if rem_digits == 0 {
        let sticky = limbs[..limb_idx - 1].iter().any(|&x| x != 0);
        let top = limbs[limb_idx - 1];
        (
            top.cmp(&(5 * POW10[13])).then(if sticky {
                Ordering::Greater
            } else {
                Ordering::Equal
            }),
            top == 0 && !sticky,
        )
    } else {
        let sticky = limbs[..limb_idx].iter().any(|&x| x != 0);
        let top = limbs[limb_idx] % pow;
        (
            top.cmp(&(5 * POW10[rem_digits - 1])).then(if sticky {
                Ordering::Greater
            } else {
                Ordering::Equal
            }),
            top == 0 && !sticky,
        )
    };
    let mut q = 0u128;
    for i in (limb_idx..4).rev() {
        if i == limb_idx {
            q = q * (BASE14 / pow) + limbs[i] / pow;
        } else {
            q = q * BASE14 + limbs[i];
        }
    }
    (q, cmp_half, rem_zero)
}

fn round_limbs4_half_even(
    negative: bool,
    limbs: [u128; 4],
    total_len: usize,
    exp: i128,
    p: i128,
) -> Calc<(Decimal, bool)> {
    let mut exp_min = total_len as i128 + exp - p;
    if exp_min > etop() {
        return Err(Signal::Overflow);
    }
    exp_min = exp_min.max(etiny());
    let drop = exp_min - exp;
    if drop > total_len as i128 {
        return Ok((finite_small(negative, 0, exp_min), true));
    }
    let (mut q, cmp_half, rem_zero) = split_limbs4(limbs, drop as usize);
    if cmp_half == Ordering::Greater || (cmp_half == Ordering::Equal && !q.is_multiple_of(2)) {
        q += 1;
        if i128::from(digit_len_u128(q)) > p {
            q /= 10;
            exp_min += 1;
        }
    }
    if exp_min > etop() {
        return Err(Signal::Overflow);
    }
    Ok((finite_small(negative, q, exp_min), !rem_zero))
}

fn mul_inner(a: &Decimal, b: &Decimal) -> Calc<(Decimal, bool)> {
    let (negative, exp) = (a.negative ^ b.negative, a.exp + b.exp);
    if a.is_zero() || b.is_zero() {
        return fix_small_inner(negative, 0, exp, Rounding::HalfEven);
    }
    if let (Repr::Small(av, al), Repr::Small(bv, bl)) = (&a.repr, &b.repr) {
        if usize::from(*al) + usize::from(*bl) <= MAX_SMALL_DIGITS {
            return fix_small_inner(negative, av * bv, exp, Rounding::HalfEven);
        }
        if let Some(p) = fast_prec()
            && *al <= 28
            && *bl <= 28
        {
            let (limbs, total_len) = mul_base14(*av, *bv);
            return round_limbs4_half_even(negative, limbs, total_len, exp, p);
        }
    }
    mul_big_inner(a, b, negative, exp)
}

fn mul_big_inner(a: &Decimal, b: &Decimal, negative: bool, exp: i128) -> Calc<(Decimal, bool)> {
    let product = big(&a.digits_cow()) * big(&b.digits_cow());
    fix_big_inner(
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

fn div_inner(a: &Decimal, b: &Decimal) -> Calc<(Decimal, bool)> {
    let (negative, ideal) = (a.negative ^ b.negative, a.exp - b.exp);
    if b.is_zero() {
        return Err(if a.is_zero() {
            Signal::InvalidOperation
        } else {
            Signal::DivisionByZero
        });
    }
    if a.is_zero() {
        return fix_small_inner(negative, 0, ideal, Rounding::HalfEven);
    }
    if let (Some(p), Repr::Small(av, al), Repr::Small(bv, bl)) = (fast_prec(), &a.repr, &b.repr) {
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
            let (out, inexact) = fix_small_inner(negative, coeff, exp, Rounding::HalfEven)?;
            return Ok((out, inexact || remainder != 0));
        }
    }
    div_big_inner(a, b, negative, ideal)
}

fn div_big_inner(a: &Decimal, b: &Decimal, negative: bool, ideal: i128) -> Calc<(Decimal, bool)> {
    let shift = b.coeff_len() as i128 - a.coeff_len() as i128 + prec() + 1;
    let mut exp = ideal - shift;
    let (mut coeff, remainder) = if shift >= 0 {
        (big(&a.digits_cow()) * ten_pow(shift as usize)).div_rem(&big(&b.digits_cow()))
    } else {
        big(&a.digits_cow()).div_rem(&(big(&b.digits_cow()) * ten_pow((-shift) as usize)))
    };
    let rem_nonzero = !remainder.is_zero();
    if rem_nonzero {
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
    let (out, inexact) = fix_big_inner(
        finite_big(negative, &coeff.to_string(), exp),
        Rounding::HalfEven,
    )?;
    Ok((out, inexact || rem_nonzero))
}

fn rem_big(a: &Decimal, b: &Decimal, ideal: i128) -> Calc<Decimal> {
    let scale = |d: &Decimal| big(&d.digits_cow()) * ten_pow((d.exp - ideal) as usize);
    let (quotient, remainder) = scale(a).div_rem(&scale(b));
    if quotient.to_string().len() as i128 > prec() {
        return Err(Signal::InvalidOperation);
    }
    Ok(fix_big_inner(
        finite_big(a.negative, &remainder.to_string(), ideal),
        Rounding::HalfEven,
    )?
    .0)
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

    fn s(r: Calc<Decimal>) -> Calc<String> {
        r.map(|v| v.to_sci_string())
    }

    fn ok(text: &str) -> Calc<String> {
        Ok(text.to_string())
    }

    fn assert_same(a: &Calc<(Decimal, bool)>, b: &Calc<(Decimal, bool)>, label: &str) {
        let sa = a.as_ref().map(|(v, _)| v.to_sci_string());
        let sb = b.as_ref().map(|(v, _)| v.to_sci_string());
        assert_eq!(sa, sb, "{label}");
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
        assert_eq!(d(&"0".repeat(45)).to_sci_string(), "0");
        assert_eq!(d(&"9".repeat(40)).to_sci_string(), "9".repeat(40));
        assert_eq!(d("-sNaN005").to_sci_string(), "-sNaN5");
        assert_eq!(d("nan0").to_sci_string(), "NaN");
        assert_eq!(d("-inf").to_sci_string(), "-Infinity");
        for bad in [
            "1 0",
            ".",
            "-",
            "1e",
            "infinit",
            "1,5",
            "1\u{0}",
            "1_2\u{0}",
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
        assert_eq!(s(z.add(&z)), ok("0E+999999"));
        assert_eq!(s(z.add(&d("1.00"))), ok("1.00"));
        assert_eq!(s(d("1.00").add(&z)), ok("1.00"));
        let tiny = d("0E-999999999999999999");
        assert_eq!(s(tiny.add(&tiny)), ok("0E-1000026"));
        assert_eq!(s(d("0E-999999999").div(&d("100"))), ok("0E-1000026"));
        assert_eq!(s(d("-0.00").sub(&d("0.00"))), ok("-0.00"));
        assert_eq!(s(d("-0").add(&d("-0"))), ok("-0"));
        assert_eq!(s(d("1.00").sub(&d("1.00"))), ok("0.00"));
        assert_eq!(s(d("1.20").add(&d("0.30"))), ok("1.50"));
        assert_eq!(s(d("10").div(&d("4"))), ok("2.5"));
        assert_eq!(s(d("1").div(&d("3"))), ok("0.3333333333333333333333333333"));
        assert_eq!(s(d("100.00").div(&d("4"))), ok("25.00"));
        assert_eq!(s(d("12E+3").div(&d("4E-2"))), ok("3E+5"));
        assert_eq!(
            s(d("1E+18").sub(&d("1E-18"))),
            ok("1000000000000000000.000000000")
        );
        assert_eq!(
            s(d("9999999999999999999999999999.5").add(&d("0"))),
            ok("1.000000000000000000000000000E+28")
        );
        let percent = d("2").div(&d("3")).unwrap().mul(&d("100")).unwrap();
        assert_eq!(s(percent.quantize(-4, Rounding::HalfUp)), ok("66.6667"));
        assert_eq!(
            d("1E+25").quantize(-4, Rounding::HalfUp).map(|_| ()),
            Err(Signal::InvalidOperation)
        );
        assert_eq!(
            s(d("1234567890123456789012345678901").div(&d("1"))),
            ok("1.234567890123456789012345679E+30")
        );
        assert_eq!(
            s(d("1").div(&d(&"9".repeat(28)))),
            ok("1.000000000000000000000000000E-28")
        );
        assert_eq!(
            s(d("10000").div(&d("1234567890123456789012345678"))),
            ok("8.100000072900000663390006043E-24")
        );
    }

    #[test]
    fn rem_and_to_integral_match_cpython() {
        assert_eq!(s(d("10.5").rem(&d("3"))), ok("1.5"));
        assert_eq!(s(d("0.01").rem(&d("10"))), ok("0.01"));
        assert_eq!(s(d("1E+30").rem(&d("1E+30"))), ok("0E+30"));
        assert_eq!(s(d("0").rem(&d("5"))), ok("0"));
        assert_eq!(s(d("0.5").to_integral_value()), ok("0"));
        assert_eq!(s(d("1.5").to_integral_value()), ok("2"));
        assert_eq!(s(d("5").to_integral_value()), ok("5"));
    }

    #[test]
    fn special_values_match_cpython_probes() {
        fn invalid<T>() -> Calc<T> {
            Err(Signal::InvalidOperation)
        }
        assert_eq!(s(d("0.00").neg()), ok("0.00"));
        assert_eq!(s(d("-0.00").neg()), ok("0.00"));
        assert_eq!(s(d("NaN5").neg()), ok("NaN5"));
        assert_eq!(s(d("sNaN").neg()), invalid());
        assert_eq!(s(d("Infinity").neg()), ok("-Infinity"));
        assert_eq!(s(d("1").div(&d("0"))), Err(Signal::DivisionByZero));
        assert_eq!(s(d("0").div(&d("0"))), invalid());
        assert_eq!(s(d("1").div(&d("Infinity"))), ok("0E-1000026"));
        assert_eq!(s(d("Infinity").mul(&d("0"))), invalid());
        assert_eq!(s(d("NaN").quantize(-2, Rounding::HalfUp)), ok("NaN"));
        assert_eq!(s(d("Infinity").quantize(-2, Rounding::HalfUp)), invalid());
        assert_eq!(
            s(d("9E+999999").add(&d("9E+999999"))),
            Err(Signal::Overflow)
        );
        assert_eq!(s(d("1E-999999999").add(&d("0"))), ok("0E-1000026"));
        let long_nan = d(&format!("NaN{}", "1".repeat(40)));
        assert_eq!(
            s(long_nan.add(&d("1"))),
            Ok(format!("NaN{}", "1".repeat(28)))
        );
        assert_eq!(d("sNaN").equals(&d("1")), invalid());
        assert_eq!(d("NaN").equals(&d("1")), Ok(false));
        assert_eq!(d("NaN").lt(&d("1")), invalid());
        assert_eq!(d("-Infinity").lt(&d("-1E+999999999")), Ok(true));
        assert_eq!(d("Infinity").fixed(2, true), "Infinity");
    }

    #[test]
    fn ordering_and_big_formatting_match_cpython() {
        assert_eq!(d("1234567.00").equals(&d("1234567")), Ok(true));
        assert_eq!(d("1234567").equals(&d("1234567.00")), Ok(true));
        assert_eq!(d("1234567.01").gt(&d("1234567")), Ok(true));
        let big_a = d(&format!("1.{}2", "0".repeat(40)));
        let big_b = d(&format!("1.{}200", "0".repeat(40)));
        assert_eq!(big_a.equals(&big_b), Ok(true));
        assert_eq!(big_a.lt(&d(&format!("1.{}3", "0".repeat(40)))), Ok(true));
        assert_eq!(
            d("1.2").equals(&d(&format!("1.2{}1", "0".repeat(40)))),
            Ok(false)
        );
        assert_eq!(
            d("1.2").lt(&d(&format!("1.2{}1", "0".repeat(40)))),
            Ok(true)
        );
        assert_eq!(
            d(&format!("1.2{}1", "0".repeat(40))).gt(&d("1.2")),
            Ok(true)
        );
        assert_eq!(
            d(&format!("1{}E-2", "2".repeat(40))).fixed_format(),
            format!("1{}.22", "2".repeat(38))
        );
        assert_eq!(
            d(&format!("1{}", "2".repeat(40))).fixed(2, false),
            format!("1{}.00", "2".repeat(40))
        );
    }

    #[test]
    fn fixed_format_matches_cpython() {
        assert_eq!(d("1E+3").fixed(0, false), "1000");
        assert_eq!(d("-0.00").fixed(2, true), "-0.00");
        assert_eq!(d("1234567.005").fixed(2, true), "1,234,567.00");
        assert_eq!(d("1234567.015").fixed(2, true), "1,234,567.02");
        assert_eq!(d("1E-999999999").fixed(2, true), "0.00");
        assert_eq!(d("0E+3").fixed(2, true), "0.00");
        assert_eq!(d("-0.001").fixed(2, true), "-0.00");
    }

    #[test]
    fn fix_nan_leaves_a_number_alone() {
        assert_eq!(d("-1.50").fix_nan().to_sci_string(), "-1.50");
    }

    #[test]
    fn lazy_shadow_handles_deep_chains_and_shared_dags() {
        // Exact results attach no shadow.
        assert!(d("10").div(&d("4")).unwrap().whole.is_none());
        assert!(d("1.20").add(&d("0.30")).unwrap().whole.is_none());
        assert!(d("1.50").neg().unwrap().whole.is_none());

        // Shared DAG: 2^25 additions via doubling must resolve linearly via OnceLock.
        let mut x = d("1").div(&d("3")).unwrap();
        for _ in 0..25 {
            x = x.add(&x).unwrap();
        }
        assert!(x.whole.is_some());
        assert_eq!(x.cents().unwrap().to_string(), "11184810.67");
        // Calling again hits the cached OnceLock result.
        assert_eq!(x.cents().unwrap().to_string(), "11184810.67");

        // Deep chain (no recursion / stack overflow) and flipped sign propagation.
        let third = d("1").div(&d("3")).unwrap();
        let mut acc = d("0");
        for _ in 0..300 {
            acc = acc.add(&third).unwrap();
        }
        assert_eq!(acc.working_text(), "100");
        assert_eq!(acc.neg().unwrap().working_text(), "-100");
        // Calling ShadowNode::resolve on an already-resolved node returns cached value.
        assert!(acc.resolve_whole().is_some());
        assert!(d("1").resolve_whole().is_none());
        // Flipping a cut value and negating it preserves settled sign.
        let cut = with_precision(40, || d("0.07").div(&d("3"))?.mul(&d("16.5"))).unwrap();
        assert_eq!(cut.flipped().cents().unwrap().to_string(), "-0.39");
        // Non-cut child inside a cut op resolves cleanly (0.1 + cut != 0.485 at 40 digits).
        let mixed = with_precision(40, || d("0.1").add(&cut)).unwrap();
        assert_eq!(mixed.working_text(), "0.485");
    }

    #[test]
    fn shadow_neg_and_edge_signals() {
        // Freshly negated cut value resolves its unresolved ShadowOp::Neg child.
        let fresh = with_precision(40, || d("0.07").div(&d("3"))?.mul(&d("16.5"))).unwrap();
        let neg_fresh = fresh.neg().unwrap();
        assert_eq!(neg_fresh.cents().unwrap().to_string(), "-0.39");
        // finite % Infinity preserves the 120-digit shadow when unrounded.
        let third_rem = fresh.rem(&d("Infinity")).unwrap();
        assert_eq!(third_rem.cents().unwrap().to_string(), "0.39");
        assert_eq!(
            rescale(&d("Infinity"), 0, Rounding::HalfEven).to_sci_string(),
            "Infinity"
        );
        // Direct lib coverage for rem/fix edge signals (also covered in tests/decimal.rs).
        assert_eq!(d("1").rem(&d("Infinity")).unwrap().to_sci_string(), "1");
        assert!(d("1E+30").rem(&d("1")).is_err());
        assert!(
            d(&format!("9.{}E+999999", "9".repeat(28)))
                .mul(&d("1"))
                .is_err()
        );
    }

    #[test]
    fn limbs4_and_big_paths_match_reference() {
        let a28 = d(&"9".repeat(28));
        let b28 = d(&"9".repeat(28));
        assert_same(
            &mul_inner(&a28, &b28),
            &mul_big_inner(&a28, &b28, false, 0),
            "28x28 nines",
        );
        assert!(
            round_limbs4_half_even(
                false,
                [0, 9 * POW10[13] + 5 * POW10[12], BASE14 - 1, POW10[13] - 1],
                55,
                999_945,
                28,
            )
            .is_err()
        );
        assert!(
            d(&format!("9.{}E+999999", "9".repeat(27)))
                .mul(&d(&format!("1.{}5", "0".repeat(26))))
                .is_err()
        );
        assert_eq!(
            d(&format!("1{}E-1000083", "0".repeat(27)))
                .mul(&d(&format!("1{}", "0".repeat(27))))
                .unwrap()
                .to_sci_string(),
            "0E-1000026"
        );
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
            let (q, cmp, rem_zero) = split_limbs4(limbs, drop);
            let full = big(&format!(
                "{:014}{:014}{:014}{:014}",
                limbs[3], limbs[2], limbs[1], limbs[0]
            ));
            let pow = ten_pow(drop);
            let (eq, er) = full.div_rem(&pow);
            assert_eq!(rem_zero, er.is_zero(), "rem_zero drop={drop}");
            assert_eq!(cmp, er.cmp(&(&pow / 2u32)), "cmp drop={drop}");
            assert_eq!(q.to_string(), eq.to_string(), "q drop={drop}");
        }
    }

    #[test]
    fn big_rescale_mul_div_match_reference() {
        let big40 = d(&format!("1{}", "2".repeat(39)));
        with_precision(40, || {
            assert_eq!(
                fix_big_inner(big40.clone(), Rounding::HalfEven)
                    .unwrap()
                    .0
                    .to_sci_string(),
                big40.to_sci_string()
            );
        });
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
            d(&format!("1{}5", "0".repeat(38)))
                .rem(&d(&format!("1{}", "0".repeat(12))))
                .unwrap()
                .to_sci_string(),
            "5"
        );
    }

    #[test]
    fn big_rem_wide_add_and_big_mul_div() {
        with_precision(2, || {
            let a = d(&format!("1{}", "0".repeat(40)));
            let b = d(&format!("1{}", "0".repeat(38)));
            assert!(a.rem(&b).is_err());
        });
        let small_wide_a = d("100000000000");
        let small_wide_b = d("0.1234567890123456789012345678");
        assert_same(
            &add_inner(&small_wide_a, &small_wide_b),
            &add_big_inner(&small_wide_a, &small_wide_b, small_wide_b.exp),
            "wide add",
        );
        assert_eq!(
            d(&"1".repeat(30))
                .mul(&d(&"1".repeat(10)))
                .unwrap()
                .to_sci_string(),
            "1.234567901111111111111111111E+38"
        );
        assert_eq!(
            d(&"1".repeat(29))
                .div(&d(&"1".repeat(29)))
                .unwrap()
                .to_sci_string(),
            "1"
        );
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
    fn helpers_and_randomised_fast_paths_match_reference() {
        let mut seed = 0x517c_c1b7_2722_0a95u64;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        for case in 0..160 {
            let p = 1 + (next() % 28) as i128;
            with_precision(p, || {
                let (a, b) = (gen_dec(&mut next), gen_dec(&mut next));
                let exp_min = a.exp.min(b.exp);
                assert_same(
                    &add_inner(&a, &b),
                    &add_big_inner(&a, &b, exp_min),
                    &format!("add #{case}"),
                );
                assert_same(
                    &mul_inner(&a, &b),
                    &mul_big_inner(&a, &b, a.negative ^ b.negative, a.exp + b.exp),
                    &format!("mul #{case}"),
                );
                assert_same(
                    &div_inner(&a, &b),
                    &div_big_inner(&a, &b, a.negative ^ b.negative, a.exp - b.exp),
                    &format!("div #{case}"),
                );
                for rounding in [Rounding::HalfEven, Rounding::HalfUp, Rounding::Down] {
                    let qexp = a.exp + (next() % 30) as i128 - 10;
                    assert_eq!(
                        rescale(&a, qexp, rounding).to_sci_string(),
                        rescale_big(&a, qexp, rounding).to_sci_string(),
                        "rescale #{case} {rounding:?}"
                    );
                }
            });
        }
        let b1 = d(&format!("1{}", "0".repeat(39)));
        let b2 = d(&format!("-1{}", "0".repeat(39)));
        assert_eq!(add_big_inner(&b1, &b2, 0).unwrap().0.to_sci_string(), "0");
    }

    #[test]
    fn big_helpers_and_rounding_branches_match_reference() {
        let b1 = d(&format!("1{}", "0".repeat(39)));
        let b2 = d(&format!("-1{}", "0".repeat(39)));
        assert_eq!(
            add_big_inner(&d(&format!("2{}", "0".repeat(39))), &b2, 0)
                .unwrap()
                .0
                .to_sci_string(),
            "1.000000000000000000000000000E+39"
        );
        assert_eq!(
            add_big_inner(&b1, &d(&format!("-2{}", "0".repeat(39))), 0)
                .unwrap()
                .0
                .to_sci_string(),
            "-1.000000000000000000000000000E+39"
        );
        assert_eq!(
            add_big_inner(&d("1E-50"), &b1, -50)
                .unwrap()
                .0
                .to_sci_string(),
            "1.000000000000000000000000000E+39"
        );
        assert_eq!(
            div_big_inner(&d(&format!("4{}", "0".repeat(39))), &d("2"), false, 0)
                .unwrap()
                .0
                .to_sci_string(),
            "2.000000000000000000000000000E+39"
        );
        assert_eq!(
            div_big_inner(&d("1"), &d(&format!("3{}", "0".repeat(39))), false, 0)
                .unwrap()
                .0
                .to_sci_string(),
            "3.333333333333333333333333333E-40"
        );
    }

    #[test]
    fn fix_big_and_round_change_helpers() {
        assert!(
            fix_big_inner(
                finite_big(false, &"9".repeat(40), 999_960),
                Rounding::HalfEven
            )
            .is_err()
        );
        assert!(
            fix_big_inner(
                finite_big(false, &"9".repeat(40), 999_961),
                Rounding::HalfEven
            )
            .is_err()
        );
        assert_eq!(
            fix_big_inner(
                finite_big(false, &"1".repeat(40), -1_000_080),
                Rounding::HalfEven
            )
            .unwrap()
            .0
            .to_sci_string(),
            "0E-1000026"
        );
        assert_eq!(round_change("500", 0, Rounding::HalfEven), -1);
        assert_eq!(round_change("501", 0, Rounding::HalfEven), 1);
        assert_eq!(round_change("150", 1, Rounding::HalfEven), 1);
        assert_eq!(round_change("200", 1, Rounding::HalfEven), 0);
        assert_eq!(round_change("240", 1, Rounding::HalfUp), -1);
        assert_eq!(round_change("250", 1, Rounding::HalfUp), 1);
        assert_eq!(round_change("200", 1, Rounding::Down), 0);
        assert_eq!(round_change("210", 1, Rounding::Down), -1);
        assert_eq!(finite_big(false, "0000", 0).to_sci_string(), "0");
        assert_eq!(finite_big(false, "00123", 0).to_sci_string(), "123");
        assert_eq!(d("1").digits_cow().as_ref(), "1");
        assert_eq!(d("Infinity").digits_cow().as_ref(), "0");
        assert_eq!(d("Infinity").coeff_len(), 1);
        assert_eq!(d("12").mul(&d("12")).unwrap().to_sci_string(), "144");
    }
}
