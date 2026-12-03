//! JSON read and written as CPython 3.15's `json` module does.
//!
//! Documents are read with the C scanner's grammar (NaN and infinities,
//! arbitrary-size integers, the digit limit on `int`), and a repeated member
//! is refused when its object closes, as the radar's `object_pairs_hook`
//! refused it. A `\uXXXX` escape may leave a lone surrogate in a string, as
//! Python's `str` allows; such a string is kept as code points. Output
//! matches `json.dumps` with the radar's options.
use std::fmt::Write as _;

use num_bigint::BigInt;

use crate::py;

/// A JSON string: text, or code points that include a lone surrogate.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum PyStr {
    Text(String),
    Lone(Vec<u32>),
}

impl PyStr {
    pub fn from_code_points(points: Vec<u32>) -> PyStr {
        if points.iter().all(|&cp| char::from_u32(cp).is_some()) {
            PyStr::Text(points.into_iter().filter_map(char::from_u32).collect())
        } else {
            PyStr::Lone(points)
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            PyStr::Text(s) => Some(s),
            PyStr::Lone(_) => None,
        }
    }

    /// The string's code points, surrogates included, without collecting them.
    pub fn points(&self) -> impl Iterator<Item = u32> + '_ {
        let (text, lone) = match self {
            PyStr::Text(s) => (Some(s.chars().map(u32::from)), None),
            PyStr::Lone(points) => (None, Some(points.iter().copied())),
        };
        text.into_iter().flatten().chain(lone.into_iter().flatten())
    }

    /// The string's code points, surrogates included.
    pub fn code_points(&self) -> Vec<u32> {
        match self {
            PyStr::Text(s) => s.chars().map(u32::from).collect(),
            PyStr::Lone(points) => points.clone(),
        }
    }
}

/// A decoded JSON value, keeping object member order.
#[derive(Clone, Debug, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Int(BigInt),
    Float(f64),
    /// A `decimal.Decimal`: from `parse_float=Decimal`, or built by a caller.
    Dec(crate::decimal::Decimal),
    Str(PyStr),
    Array(Vec<Json>),
    Object(Vec<(PyStr, Json)>),
}

/// What the scanner makes of a number or a NaN/Infinity constant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Numbers {
    /// `int` and `float`, the defaults.
    Native,
    /// `parse_float=Decimal`: a float literal becomes `Decimal(literal)`.
    DecimalFloats,
    /// Exact numeric values, with invalid constants and duplicate members refused.
    Exact,
    /// `parse_float=str, parse_int=str`, with a `parse_constant` that raises
    /// `ValueError(f"response contains the JSON-invalid constant {name}")`.
    Text,
}

impl Json {
    pub fn str(text: &str) -> Json {
        Json::Str(PyStr::Text(text.to_string()))
    }

    pub fn obj<const N: usize>(pairs: [(&str, Json); N]) -> Json {
        Json::Object(
            pairs
                .into_iter()
                .map(|(k, v)| (PyStr::Text(k.to_string()), v))
                .collect(),
        )
    }

    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Object(pairs) => pairs
                .iter()
                .find(|(k, _)| k.as_str() == Some(key))
                .map(|(_, v)| v),
            _ => None,
        }
    }

    /// `value[key]` for a member the caller has already shown to exist.
    pub fn at(&self, key: &str) -> &Json {
        self.get(key).unwrap_or(&Json::Null)
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Json::Str(s) => s.as_str(),
            _ => None,
        }
    }

    /// `set(value) == keys` for a dict; false for anything else.
    pub fn has_exactly(&self, keys: &[&str]) -> bool {
        let Json::Object(pairs) = self else {
            return false;
        };
        pairs.len() == keys.len()
            && pairs
                .iter()
                .all(|(k, _)| k.as_str().is_some_and(|k| keys.contains(&k)))
    }

    /// Python truthiness.
    pub fn truthy(&self) -> bool {
        match self {
            Json::Null => false,
            Json::Bool(b) => *b,
            Json::Int(i) => i != &BigInt::from(0),
            Json::Float(f) => *f != 0.0,
            Json::Dec(d) => !d.is_zero(),
            Json::Str(PyStr::Text(s)) => !s.is_empty(),
            Json::Str(PyStr::Lone(_)) => true,
            Json::Array(items) => !items.is_empty(),
            Json::Object(pairs) => !pairs.is_empty(),
        }
    }
}

/// Why a JSON text could not be read.
#[derive(Debug, Clone, PartialEq)]
pub enum DecodeError {
    /// `JSONDecodeError` or the `ValueError` of the `int` digit limit.
    Invalid(String),
    /// The `object_pairs_hook` found a repeated member.
    Duplicate,
    /// `RecursionError`: the C stack ran low while decoding a JSON "array"
    /// or "object", or in the "call" or Python "hook" reading a constant; [`recursion_message`]
    /// gives its text.
    Recursion(&'static str),
    /// A `ValueError` raised by a parse hook, with its message.
    Hook(String),
}

// CPython 3.15's scanner stops where its C stack runs low. Measured with the
// reference build (`artifacts/.../tools/measure_decode.py`, `fit_decode.py`),
// each array level costs 144 bytes and each object level 128 on Windows
// (python.exe reserves a 2,000,000-byte stack); both cost 128 on Linux with
// the default 8 MiB `ulimit -s`. A container is refused once the levels open
// around it, its own not included, pass the limit, as MSVC reads the stack
// pointer at the enclosing call; the message reports the stack in use then,
// which the Windows measurements found constant. On Linux where the stack
// starts moves Python's limit by about 8 KB per process; its figure is the
// encoder budget plus its offset (see `pyencode`).
#[cfg(windows)]
const STACK: (usize, usize, usize, u32) = (144, 128, 1_996_016, 1952);
#[cfg(not(windows))]
const STACK: (usize, usize, usize, u32) = (128, 128, 8_345_296, 8156);

/// The default `parse_constant` is a C function whose call checks the stack
/// this much deeper than the levels open around the constant. On Linux the
/// check never fails before the next level's would.
#[cfg(windows)]
const CALL_DEPTH: usize = 544;

#[cfg(windows)]
fn plain_constant(value: f64, used: usize) -> Result<Json, DecodeError> {
    if used + CALL_DEPTH > shifted(STACK.2) {
        Err(DecodeError::Recursion("call"))
    } else {
        Ok(Json::Float(value))
    }
}

#[cfg(not(windows))]
fn plain_constant(value: f64, _used: usize) -> Result<Json, DecodeError> {
    Ok(Json::Float(value))
}

/// `Text`'s `parse_constant`, the client's Python function, checks the stack
/// this much deeper on entry: measured with `parse_float` and `parse_int` as
/// `str`, which add nothing, it fails 5 levels early on Windows, as the
/// default does, and 2 on Linux whatever the stack's start.
#[cfg(windows)]
const HOOK_DEPTH: usize = 544;
#[cfg(not(windows))]
const HOOK_DEPTH: usize = 128;

/// An absolute stack limit, moved by `LODGEIT_ADAPTER_STACK_SHIFT` bytes in
/// the differential build: the harness's stand-in for where Linux's stack
/// starts, which moves every absolute limit together.
pub(crate) fn shifted(limit: usize) -> usize {
    #[cfg(feature = "differential")]
    {
        static SHIFT: std::sync::OnceLock<isize> = std::sync::OnceLock::new();
        let shift = SHIFT.get_or_init(|| {
            std::env::var("LODGEIT_ADAPTER_STACK_SHIFT")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(0)
        });
        limit.saturating_add_signed(*shift)
    }
    #[cfg(not(feature = "differential"))]
    limit
}

fn level_cost(array: bool) -> usize {
    if array { STACK.0 } else { STACK.1 }
}

/// `str()` of the `RecursionError` for a JSON "array" or "object", or the
/// "call" of `parse_constant`, or the entry to `Text`'s Python "hook".
pub fn recursion_message(kind: &str) -> String {
    if kind == "hook" {
        return format!("Stack overflow (used {} kB)", STACK.3);
    }
    if kind == "call" {
        return format!(
            "Stack overflow (used {} kB) while calling a Python object",
            STACK.3
        );
    }
    format!(
        "Stack overflow (used {} kB) while decoding a JSON {kind} from a unicode string",
        STACK.3
    )
}

/// The scanner's error at byte offset `at`, positioned in characters as
/// Python counts them. Every offset the scanner reports is a character
/// boundary: it moves over ASCII syntax and whole runs of string content.
fn decode_error(msg: &str, doc: &str, at: usize) -> DecodeError {
    let before = &doc[..at];
    let pos = before.chars().count();
    let lineno = before.bytes().filter(|&b| b == b'\n').count() + 1;
    let colno = match before.rfind('\n') {
        Some(i) => pos - before[..i].chars().count(),
        None => pos + 1,
    };
    DecodeError::Invalid(format!("{msg}: line {lineno} column {colno} (char {pos})"))
}

fn is_ws(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\n' | b'\r')
}

enum Frame {
    Array(Vec<Json>),
    Object(Vec<(PyStr, Json)>, PyStr),
}

/// What an object does with a repeated member.
#[derive(Clone, Copy, PartialEq)]
enum Members {
    /// The `object_pairs_hook` refuses it.
    Reject,
    /// A `dict`: the first position and the last value.
    Merge,
    /// Every pair as written, for `restore` to merge once surrogates are back.
    Keep,
}

/// `json.loads(text, object_pairs_hook=_reject_duplicate_json_members)`.
pub fn loads(text: &str) -> Result<Json, DecodeError> {
    decode(text, Members::Reject, Numbers::Native)
}

/// `json.loads(text)`: a repeated member keeps its first position and takes
/// the last value, as a `dict` built from the pairs does.
pub fn loads_standard(text: &str) -> Result<Json, DecodeError> {
    decode(text, Members::Merge, Numbers::Native)
}

/// `json.loads(text, ...)` with the number hooks `numbers` names.
pub fn loads_numbers(text: &str, numbers: Numbers) -> Result<Json, DecodeError> {
    let members = if numbers == Numbers::Exact {
        Members::Reject
    } else {
        Members::Merge
    };
    decode(text, members, numbers)
}

/// The C scanner over the text's UTF-8 bytes: its syntax is ASCII, and string
/// content is copied a run at a time.
fn decode(text: &str, members: Members, numbers: Numbers) -> Result<Json, DecodeError> {
    let constant = |name: &str, value: f64, used: usize| {
        if matches!(numbers, Numbers::Text | Numbers::Exact) {
            if used + HOOK_DEPTH > shifted(STACK.2) {
                return Err(DecodeError::Recursion("hook"));
            }
            Err(DecodeError::Hook(format!(
                "response contains the JSON-invalid constant {name}"
            )))
        } else {
            plain_constant(value, used)
        }
    };
    if text.starts_with('\u{feff}') {
        return Err(decode_error(
            "Unexpected UTF-8 BOM (decode using utf-8-sig)",
            text,
            0,
        ));
    }
    let s = text.as_bytes();
    let len = s.len();
    let skip = |mut i: usize| {
        while i < len && is_ws(s[i]) {
            i += 1;
        }
        i
    };
    let mut idx = skip(0);
    let mut stack: Vec<Frame> = Vec::new();
    let mut used = 0;
    let expecting_value = |pos: usize| decode_error("Expecting value", text, pos);

    // Reads a key and its delimiter, leaving idx at the value.
    let read_key = |idx: &mut usize| -> Result<PyStr, DecodeError> {
        if *idx >= len || s[*idx] != b'"' {
            return Err(decode_error(
                "Expecting property name enclosed in double quotes",
                text,
                *idx,
            ));
        }
        let (key, next) = scanstring(text, *idx + 1)?;
        *idx = skip(next);
        if *idx >= len || s[*idx] != b':' {
            return Err(decode_error("Expecting ':' delimiter", text, *idx));
        }
        *idx = skip(*idx + 1);
        Ok(key)
    };

    'value: loop {
        if idx >= len {
            return Err(expecting_value(idx));
        }
        let mut value = match s[idx] {
            b'"' => {
                let (string, next) = scanstring(text, idx + 1)?;
                idx = next;
                Json::Str(string)
            }
            b'{' => {
                if used > shifted(STACK.2) {
                    return Err(DecodeError::Recursion("object"));
                }
                idx = skip(idx + 1);
                if idx < len && s[idx] == b'}' {
                    idx += 1;
                    Json::Object(Vec::new())
                } else {
                    let key = read_key(&mut idx)?;
                    stack.push(Frame::Object(Vec::new(), key));
                    used += level_cost(false);
                    continue 'value;
                }
            }
            b'[' => {
                if used > shifted(STACK.2) {
                    return Err(DecodeError::Recursion("array"));
                }
                idx = skip(idx + 1);
                if idx < len && s[idx] == b']' {
                    idx += 1;
                    Json::Array(Vec::new())
                } else {
                    stack.push(Frame::Array(Vec::new()));
                    used += level_cost(true);
                    continue 'value;
                }
            }
            _ => {
                let literal = |word: &[u8]| s[idx..].starts_with(word);
                if literal(b"null") {
                    idx += 4;
                    Json::Null
                } else if literal(b"true") {
                    idx += 4;
                    Json::Bool(true)
                } else if literal(b"false") {
                    idx += 5;
                    Json::Bool(false)
                } else if literal(b"NaN") {
                    idx += 3;
                    constant("NaN", f64::NAN, used)?
                } else if literal(b"Infinity") {
                    idx += 8;
                    constant("Infinity", f64::INFINITY, used)?
                } else if literal(b"-Infinity") {
                    idx += 9;
                    constant("-Infinity", f64::NEG_INFINITY, used)?
                } else {
                    let (number, next) =
                        match_number(text, idx, numbers).ok_or_else(|| expecting_value(idx))??;
                    idx = next;
                    number
                }
            }
        };
        // Attach the finished value to its container, closing any that end here.
        loop {
            let Some(frame) = stack.last_mut() else {
                let end = skip(idx);
                if end != len {
                    return Err(decode_error("Extra data", text, end));
                }
                return Ok(value);
            };
            match frame {
                Frame::Array(items) => {
                    items.push(value);
                    idx = skip(idx);
                    if idx < len && s[idx] == b']' {
                        idx += 1;
                        value = Json::Array(std::mem::take(items));
                        stack.pop();
                        used -= level_cost(true);
                        continue;
                    }
                    if idx >= len || s[idx] != b',' {
                        return Err(decode_error("Expecting ',' delimiter", text, idx));
                    }
                    let comma = idx;
                    idx = skip(idx + 1);
                    if idx < len && s[idx] == b']' {
                        return Err(decode_error(
                            "Illegal trailing comma before end of array",
                            text,
                            comma,
                        ));
                    }
                    continue 'value;
                }
                Frame::Object(pairs, key) => {
                    pairs.push((std::mem::replace(key, PyStr::Text(String::new())), value));
                    idx = skip(idx);
                    if idx < len && s[idx] == b'}' {
                        idx += 1;
                        let pairs = std::mem::take(pairs);
                        stack.pop();
                        used -= level_cost(false);
                        if members == Members::Keep {
                            value = Json::Object(pairs);
                            continue;
                        }
                        let mut keys = std::collections::HashMap::with_capacity(pairs.len());
                        let mut unique: Vec<(PyStr, Json)> = Vec::with_capacity(pairs.len());
                        for (k, v) in pairs {
                            if let Some(&at) = keys.get(&k) {
                                if members == Members::Reject {
                                    return Err(DecodeError::Duplicate);
                                }
                                unique[at] = (k, v);
                            } else {
                                keys.insert(k.clone(), unique.len());
                                unique.push((k, v));
                            }
                        }
                        value = Json::Object(unique);
                        continue;
                    }
                    if idx >= len || s[idx] != b',' {
                        return Err(decode_error("Expecting ',' delimiter", text, idx));
                    }
                    let comma = idx;
                    idx = skip(idx + 1);
                    if idx < len && s[idx] == b'}' {
                        return Err(decode_error(
                            "Illegal trailing comma before end of object",
                            text,
                            comma,
                        ));
                    }
                    *key = read_key(&mut idx)?;
                    continue 'value;
                }
            }
        }
    }
}

/// The C scanner's number match; None where it raises StopIteration.
fn match_number(
    doc: &str,
    start: usize,
    numbers: Numbers,
) -> Option<Result<(Json, usize), DecodeError>> {
    let s = doc.as_bytes();
    let len = s.len();
    let digit = |i: usize| i < len && s[i].is_ascii_digit();
    let mut idx = start;
    if s[idx] == b'-' {
        idx += 1;
        if idx >= len {
            return None;
        }
    }
    if (b'1'..=b'9').contains(&s[idx]) {
        idx += 1;
        while digit(idx) {
            idx += 1;
        }
    } else if s[idx] == b'0' {
        idx += 1;
    } else {
        return None;
    }
    let mut is_float = false;
    if idx + 1 < len && s[idx] == b'.' && s[idx + 1].is_ascii_digit() {
        is_float = true;
        idx += 2;
        while digit(idx) {
            idx += 1;
        }
    }
    if idx + 1 < len && (s[idx] == b'e' || s[idx] == b'E') {
        let e_start = idx;
        idx += 1;
        if idx + 1 < len && (s[idx] == b'-' || s[idx] == b'+') {
            idx += 1;
        }
        while digit(idx) {
            idx += 1;
        }
        if s[idx - 1].is_ascii_digit() {
            is_float = true;
        } else {
            idx = e_start;
        }
    }
    let text = &doc[start..idx];
    if numbers == Numbers::Text {
        return Some(Ok((Json::str(text), idx)));
    }
    if is_float && matches!(numbers, Numbers::DecimalFloats | Numbers::Exact) {
        return Some(
            crate::decimal::Decimal::parse_exact(text)
                .map(|value| (Json::Dec(value), idx))
                .map_err(|_| DecodeError::Hook("JSON number exceeds decimal limits".into())),
        );
    }
    if is_float {
        let value: f64 = text.parse().expect("a JSON float literal");
        Some(Ok((Json::Float(value), idx)))
    } else {
        Some(
            py::parse_int(text, 10)
                .map(|i| (Json::Int(i), idx))
                .map_err(DecodeError::Invalid),
        )
    }
}

/// A string being decoded: text until a lone surrogate turns up, then code
/// points from there on.
struct StringBuf {
    text: String,
    lone: Option<Vec<u32>>,
}

impl StringBuf {
    fn push_str(&mut self, piece: &str) {
        match &mut self.lone {
            Some(points) => points.extend(piece.chars().map(u32::from)),
            None => self.text.push_str(piece),
        }
    }

    fn push(&mut self, code: u32) {
        match (char::from_u32(code), &mut self.lone) {
            (Some(c), None) => self.text.push(c),
            (_, Some(points)) => points.push(code),
            (None, None) => {
                let mut points: Vec<u32> = self.text.chars().map(u32::from).collect();
                points.push(code);
                self.lone = Some(points);
            }
        }
    }

    fn finish(self) -> PyStr {
        match self.lone {
            Some(points) => PyStr::Lone(points),
            None => PyStr::Text(self.text),
        }
    }
}

/// The C `scanstring`: `end` is the byte after the opening quote.
fn scanstring(doc: &str, end: usize) -> Result<(PyStr, usize), DecodeError> {
    let s = doc.as_bytes();
    let len = s.len();
    let begin = end - 1;
    let mut out = StringBuf {
        text: String::new(),
        lone: None,
    };
    let mut end = end;
    loop {
        let mut next = end;
        let mut c = 0u8;
        while next < len {
            c = s[next];
            if c == b'"' || c == b'\\' {
                break;
            }
            if c <= 0x1f {
                return Err(decode_error("Invalid control character at", doc, next));
            }
            next += 1;
        }
        if next >= len || c != b'"' && c != b'\\' {
            return Err(decode_error("Unterminated string starting at", doc, begin));
        }
        out.push_str(&doc[end..next]);
        next += 1;
        if c == b'"' {
            return Ok((out.finish(), next));
        }
        if next == len {
            return Err(decode_error("Unterminated string starting at", doc, begin));
        }
        let c = s[next];
        if c != b'u' {
            end = next + 1;
            let replacement = match c {
                b'"' => '"',
                b'\\' => '\\',
                b'/' => '/',
                b'b' => '\x08',
                b'f' => '\x0c',
                b'n' => '\n',
                b'r' => '\r',
                b't' => '\t',
                _ => return Err(decode_error("Invalid \\escape", doc, end - 2)),
            };
            out.push(u32::from(replacement));
            continue;
        }
        next += 1;
        end = next + 4;
        if end > len {
            return Err(decode_error("Invalid \\uXXXX escape", doc, next - 1));
        }
        let hex = |from: usize, end: usize| -> Result<u32, DecodeError> {
            let mut value = 0;
            for &digit in &s[from..from + 4] {
                value = value << 4
                    | char::from(digit)
                        .to_digit(16)
                        .ok_or_else(|| decode_error("Invalid \\uXXXX escape", doc, end - 5))?;
            }
            Ok(value)
        };
        let mut code = hex(next, end)?;
        // CPython 3.15 reads a following `\u` as the low half, and refuses it
        // there when fewer than 4 hex digits follow.
        if (0xd800..=0xdbff).contains(&code)
            && end + 1 < len
            && s[end] == b'\\'
            && s[end + 1] == b'u'
        {
            if end + 6 > len {
                return Err(decode_error("Invalid \\uXXXX escape", doc, end + 1));
            }
            let low = hex(end + 2, end + 6)?;
            if (0xdc00..=0xdfff).contains(&low) {
                code = 0x10000 + (((code - 0xd800) << 10) | (low - 0xdc00));
                end += 6;
            }
        }
        out.push(code);
    }
}

/// The `json_decode` fuzz target's invariants for one input: no input panics
/// the decoder, and a decoded value written as `json.dumps` writes it decodes
/// back to the same JSON. The unit tests replay seeds through this.
#[doc(hidden)]
pub fn check_round_trip(data: &[u8]) -> Result<(), String> {
    let _ = loads_bytes(data);
    let Ok(text) = std::str::from_utf8(data) else {
        return Ok(());
    };
    for decoded in [loads_standard(text), loads(text)] {
        let Ok(value) = decoded else {
            continue;
        };
        let once: String = crate::pyvalue::dumps_with(&value, None, true, false)
            .into_iter()
            .map(|cp| char::from_u32(cp).ok_or("json.dumps wrote a lone surrogate"))
            .collect::<Result<_, _>>()?;
        let again =
            loads_standard(&once).map_err(|e| format!("{once:?} does not decode: {e:?}"))?;
        let twice: String = crate::pyvalue::dumps_with(&again, None, true, false)
            .into_iter()
            .filter_map(char::from_u32)
            .collect();
        // The invariant under test: no input is known to break it.
        unchanged(&once, &twice)?;
    }
    Ok(())
}

/// Err when a second `json.dumps` differs from the first.
fn unchanged(once: &str, twice: &str) -> Result<(), String> {
    if twice == once {
        Ok(())
    } else {
        Err(format!("{once:?} changed in a round trip"))
    }
}

/// `json.loads(bytes)`: the encoding `json.detect_encoding` picks, decoded with
/// `surrogatepass`. The error is None for a `UnicodeDecodeError`, else what
/// the scanner refused.
pub fn loads_bytes(data: &[u8]) -> Result<Json, Option<DecodeError>> {
    let points: Vec<u32> = (|| {
        Some(
            if data.starts_with(&[0, 0, 0xfe, 0xff]) || data.starts_with(&[0xff, 0xfe, 0, 0]) {
                utf32(data, None)?
            } else if data.starts_with(&[0xfe, 0xff]) || data.starts_with(&[0xff, 0xfe]) {
                utf16(data, None)?
            } else if let Some(rest) = data.strip_prefix(b"\xef\xbb\xbf") {
                utf8_surrogatepass(rest)?
            } else if data.len() >= 4 && data[0] == 0 {
                if data[1] != 0 {
                    utf16(data, Some(true))?
                } else {
                    utf32(data, Some(true))?
                }
            } else if data.len() >= 4 && data[1] == 0 {
                if data[2] != 0 || data[3] != 0 {
                    utf16(data, Some(false))?
                } else {
                    utf32(data, Some(false))?
                }
            } else if data.len() == 2 && data[0] == 0 {
                utf16(data, Some(true))?
            } else if data.len() == 2 && data[1] == 0 {
                utf16(data, Some(false))?
            } else {
                utf8_surrogatepass(data)?
            },
        )
    })()
    .ok_or(None)?;
    // A raw lone surrogate is scanned as an unused code point standing in for
    // it, one character as it is, so it neither pairs with an escape beside
    // it nor moves an error's position, and is given back in every string.
    // An escaped pair decodes to a supplementary character the input need
    // not hold literally, so the stand-ins avoid those characters too.
    let mut seen = points.clone();
    seen.extend(escaped_pairs(&points));
    let pairs = crate::py::surrogate_stand_ins(&seen).ok_or(None)?;
    let hide: std::collections::HashMap<u32, u32> = pairs.iter().copied().collect();
    let text: String = points
        .iter()
        .filter_map(|cp| char::from_u32(*hide.get(cp).unwrap_or(cp)))
        .collect();
    if pairs.is_empty() {
        return loads_standard(&text).map_err(Some);
    }
    // Stand-ins for one surrogate can be spelt apart from its escape, so
    // the members are merged only once every surrogate is back, in the order
    // written: CPython's dict keeps the last value.
    let value = decode(&text, Members::Keep, Numbers::Native).map_err(Some)?;
    let show: std::collections::HashMap<u32, u32> = pairs.iter().map(|&(s, f)| (f, s)).collect();
    Ok(restore(value, &show))
}

/// The value with each stand-in in its strings put back as its surrogate.
fn restore(value: Json, show: &std::collections::HashMap<u32, u32>) -> Json {
    let text = |s: PyStr| {
        PyStr::from_code_points(s.points().map(|cp| *show.get(&cp).unwrap_or(&cp)).collect())
    };
    match value {
        Json::Str(s) => Json::Str(text(s)),
        Json::Array(items) => Json::Array(items.into_iter().map(|v| restore(v, show)).collect()),
        Json::Object(pairs) => {
            // Keys that meet once restored are one dict key: the first
            // position and the last value.
            let mut merged: Vec<(PyStr, Json)> = Vec::with_capacity(pairs.len());
            let mut at: std::collections::HashMap<Vec<u32>, usize> =
                std::collections::HashMap::new();
            for (k, v) in pairs {
                let (k, v) = (text(k), restore(v, show));
                match at.entry(k.points().collect::<Vec<u32>>()) {
                    std::collections::hash_map::Entry::Occupied(seen) => merged[*seen.get()].1 = v,
                    std::collections::hash_map::Entry::Vacant(slot) => {
                        slot.insert(merged.len());
                        merged.push((k, v));
                    }
                }
            }
            Json::Object(merged)
        }
        other => other,
    }
}

/// The character each `\uD8xx\uDCxx` escape pair in `points` decodes to,
/// whatever backslashes precede it: a superset of the pairs the scanner reads.
fn escaped_pairs(points: &[u32]) -> Vec<u32> {
    let unit = |w: &[u32]| -> Option<u32> {
        if w[..2] != [u32::from('\\'), u32::from('u')] {
            return None;
        }
        w[2..6]
            .iter()
            .try_fold(0, |n, &d| Some(n * 16 + char::from_u32(d)?.to_digit(16)?))
    };
    points
        .windows(12)
        .filter_map(|w| {
            let (high, low) = (unit(&w[..6])?, unit(&w[6..])?);
            ((0xD800..0xDC00).contains(&high) && (0xDC00..0xE000).contains(&low))
                .then(|| 0x1_0000 + ((high - 0xD800) << 10) + (low - 0xDC00))
        })
        .collect()
}

fn utf8_surrogatepass(data: &[u8]) -> Option<Vec<u32>> {
    let mut out = Vec::with_capacity(data.len());
    let mut i = 0;
    while i < data.len() {
        // An encoded surrogate (ED A0..BF xx) is accepted as a lone code point.
        if data[i] == 0xed
            && i + 2 < data.len()
            && (0xa0..=0xbf).contains(&data[i + 1])
            && (0x80..=0xbf).contains(&data[i + 2])
        {
            out.push(0xd000 | (u32::from(data[i + 1] & 0x3f) << 6) | u32::from(data[i + 2] & 0x3f));
            i += 3;
            continue;
        }
        let end = (i + 4).min(data.len());
        let chunk = match std::str::from_utf8(&data[i..end]) {
            Ok(s) => s,
            Err(e) if e.valid_up_to() > 0 => {
                std::str::from_utf8(&data[i..i + e.valid_up_to()]).ok()?
            }
            Err(_) => return None,
        };
        let c = chunk.chars().next()?;
        out.push(u32::from(c));
        i += c.len_utf8();
    }
    Some(out)
}

fn utf16(data: &[u8], big: Option<bool>) -> Option<Vec<u32>> {
    let (big, body) = match big {
        Some(b) => (b, data),
        None => (data[0] == 0xfe, &data[2..]),
    };
    if body.len() % 2 != 0 {
        return None;
    }
    let units: Vec<u16> = body
        .chunks(2)
        .map(|c| {
            if big {
                u16::from_be_bytes([c[0], c[1]])
            } else {
                u16::from_le_bytes([c[0], c[1]])
            }
        })
        .collect();
    let mut out = Vec::with_capacity(units.len());
    let mut i = 0;
    while i < units.len() {
        let u = u32::from(units[i]);
        if (0xd800..0xdc00).contains(&u)
            && i + 1 < units.len()
            && (0xdc00..0xe000).contains(&u32::from(units[i + 1]))
        {
            out.push(0x10000 + ((u - 0xd800) << 10) + (u32::from(units[i + 1]) - 0xdc00));
            i += 2;
        } else {
            out.push(u);
            i += 1;
        }
    }
    Some(out)
}

fn utf32(data: &[u8], big: Option<bool>) -> Option<Vec<u32>> {
    let (big, body) = match big {
        Some(b) => (b, data),
        None => (data[0] == 0, &data[4..]),
    };
    if body.len() % 4 != 0 {
        return None;
    }
    body.chunks(4)
        .map(|c| {
            let v = if big {
                u32::from_be_bytes([c[0], c[1], c[2], c[3]])
            } else {
                u32::from_le_bytes([c[0], c[1], c[2], c[3]])
            };
            (v <= 0x10ffff).then_some(v)
        })
        .collect()
}

/// `json.dumps` options the radar uses; `ensure_ascii` is always on.
#[derive(Clone, Copy)]
pub enum Layout {
    /// `indent=2, sort_keys=True`.
    Indented,
    /// `sort_keys=True, separators=(",", ":")`.
    Canonical,
}

pub(crate) fn dump_str(points: &[u32], out: &mut String) {
    out.push('"');
    for &cp in points {
        match cp {
            0x22 => out.push_str("\\\""),
            0x5c => out.push_str("\\\\"),
            0x0a => out.push_str("\\n"),
            0x0d => out.push_str("\\r"),
            0x09 => out.push_str("\\t"),
            0x08 => out.push_str("\\b"),
            0x0c => out.push_str("\\f"),
            0x20..=0x7e => out.push(char::from_u32(cp).unwrap_or('?')),
            0x10000.. => {
                let v = cp - 0x10000;
                let _ = write!(
                    out,
                    "\\u{:04x}\\u{:04x}",
                    0xd800 + (v >> 10),
                    0xdc00 + (v & 0x3ff)
                );
            }
            _ => {
                let _ = write!(out, "\\u{cp:04x}");
            }
        }
    }
    out.push('"');
}

fn dump_into(value: &Json, level: usize, layout: Layout, out: &mut String) {
    let newline = |out: &mut String, level: usize| {
        if let Layout::Indented = layout {
            out.push('\n');
            out.push_str(&"  ".repeat(level));
        }
    };
    let (comma, colon) = match layout {
        Layout::Indented => (",", ": "),
        Layout::Canonical => (",", ":"),
    };
    match value {
        Json::Null => out.push_str("null"),
        Json::Bool(true) => out.push_str("true"),
        Json::Bool(false) => out.push_str("false"),
        Json::Int(i) => out.push_str(&i.to_string()),
        Json::Float(f) if f.is_nan() => out.push_str("NaN"),
        Json::Float(f) if f.is_infinite() => {
            out.push_str(if *f > 0.0 { "Infinity" } else { "-Infinity" })
        }
        Json::Float(f) => out.push_str(&py::float_repr(*f)),
        // `default=str`.
        Json::Dec(d) => dump_str(
            &d.to_sci_string().chars().map(u32::from).collect::<Vec<_>>(),
            out,
        ),
        Json::Str(s) => dump_str(&s.code_points(), out),
        Json::Array(items) if items.is_empty() => out.push_str("[]"),
        Json::Array(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push_str(comma);
                }
                newline(out, level + 1);
                dump_into(item, level + 1, layout, out);
            }
            newline(out, level);
            out.push(']');
        }
        Json::Object(pairs) if pairs.is_empty() => out.push_str("{}"),
        Json::Object(pairs) => {
            let mut order: Vec<(Vec<u32>, &Json)> =
                pairs.iter().map(|(k, v)| (k.code_points(), v)).collect();
            order.sort_by(|a, b| a.0.cmp(&b.0));
            out.push('{');
            for (i, (k, v)) in order.into_iter().enumerate() {
                if i > 0 {
                    out.push_str(comma);
                }
                newline(out, level + 1);
                dump_str(&k, out);
                out.push_str(colon);
                dump_into(v, level + 1, layout, out);
            }
            newline(out, level);
            out.push('}');
        }
    }
}

/// `json.dumps(value, ...)` with the given layout.
pub fn dumps(value: &Json, layout: Layout) -> String {
    let mut out = String::new();
    dump_into(value, 0, layout, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn err(text: &str) -> DecodeError {
        loads(text).unwrap_err()
    }

    /// The scanner checks a container against the levels open around it, not
    /// its own: 8 objects and 13,855 arrays hold 1,996,144 bytes, so the
    /// object opened next is refused, where counting the last array's own
    /// cost would refuse that array. A constant's call checks 544 deeper.
    #[cfg(windows)]
    #[test]
    fn stack_checks_count_open_levels_only() {
        // Dropping a 13,857-deep value recurses past a test thread's stack.
        std::thread::Builder::new()
            .stack_size(512 << 20)
            .spawn(|| {
                let chain =
                    |opens: &str, inner: &str, closes: &str| opens.to_string() + inner + closes;
                let text = chain(
                    &("{\"k\":".repeat(8) + &"[".repeat(13_855)),
                    "{}",
                    &("]".repeat(13_855) + &"}".repeat(8)),
                );
                assert_eq!(err(&text), DecodeError::Recursion("object"));
                let constant = |n: usize| chain(&"[".repeat(n), "NaN", &"]".repeat(n));
                assert!(loads(&constant(13_857)).is_ok());
                assert_eq!(err(&constant(13_858)), DecodeError::Recursion("call"));
            })
            .expect("spawn")
            .join()
            .expect("no panic");
    }

    /// The client's hooks, measured with CPython 3.15: `str` for numbers adds
    /// nothing, and its Python `parse_constant` is refused 5 levels short of
    /// the arrays' limit on Windows (13,862) and 2 short on Linux, with the
    /// bare message.
    #[test]
    fn the_client_constant_hook_is_refused_short_of_the_limit() {
        #[cfg(windows)]
        let (arrays, short) = (13_862, 5);
        #[cfg(not(windows))]
        let (arrays, short) = (65_198, 2);
        std::thread::Builder::new()
            .stack_size(512 << 20)
            .spawn(move || {
                let chain = |n: usize, inner: &str| "[".repeat(n) + inner + &"]".repeat(n);
                let text = |text: String| loads_numbers(&text, Numbers::Text);
                assert!(text(chain(arrays, "")).is_ok());
                assert_eq!(
                    text(chain(arrays + 1, "")),
                    Err(DecodeError::Recursion("array"))
                );
                assert!(text(chain(arrays - 1, "1.5")).is_ok());
                let refused = Err(DecodeError::Hook(
                    "response contains the JSON-invalid constant NaN".into(),
                ));
                assert_eq!(text(chain(arrays - short, "NaN")), refused);
                assert_eq!(
                    text(chain(arrays - short + 1, "NaN")),
                    Err(DecodeError::Recursion("hook"))
                );
                let used = if cfg!(windows) { 1952 } else { 8156 };
                assert_eq!(
                    recursion_message("hook"),
                    format!("Stack overflow (used {used} kB)")
                );
            })
            .expect("spawn")
            .join()
            .expect("no panic");
    }

    /// CPython 3.15's `json.loads(bytes)` on raw (surrogatepass) and escaped
    /// surrogates: only 2 escapes pair.
    #[test]
    fn raw_surrogates_in_bytes_stay_apart_from_escapes() {
        let lone = |points: &[u32]| Json::Str(PyStr::Lone(points.to_vec()));
        let x = |value: Json| Ok(Json::Object(vec![(PyStr::Text("x".into()), value)]));
        assert_eq!(
            loads_bytes(b"{\"x\":\"\xed\xa0\x80\\udc00\"}"),
            x(lone(&[0xD800, 0xDC00]))
        );
        assert_eq!(
            loads_bytes(b"{\"x\":\"\\ud800\xed\xb0\x80\"}"),
            x(lone(&[0xD800, 0xDC00]))
        );
        assert_eq!(
            loads_bytes(b"{\"x\":\"\\ud800\\udc00\"}"),
            x(Json::str("\u{10000}"))
        );
        let invalid = |m: &str| Err(Some(DecodeError::Invalid(m.to_string())));
        assert_eq!(
            loads_bytes(b"{\"x\":\"\xed\xa0\x80\",}"),
            invalid("Illegal trailing comma before end of object: line 1 column 9 (char 8)")
        );
        assert_eq!(
            loads_bytes(b"[\"\xed\xa0\x80\", \xed\xa0\x80]"),
            invalid("Expecting value: line 1 column 7 (char 6)")
        );
        assert_eq!(
            loads_bytes(b"{\"\xed\xa0\x80\": 1, \"k\": \"\xed\xb0\x80\xed\xa0\x80\"}"),
            Ok(Json::Object(vec![
                (PyStr::Lone(vec![0xD800]), Json::Int(1.into())),
                (PyStr::Text("k".into()), lone(&[0xDC00, 0xD800])),
            ]))
        );
    }

    /// CPython 3.15: an escaped pair is never taken for a raw surrogate's
    /// stand-in, and raw and escaped spellings of a key are one key.
    #[test]
    fn stand_ins_avoid_escaped_pairs_and_restored_keys_merge() {
        let lone = |cp: u32| PyStr::Lone(vec![cp]);
        let key = |k: &str| PyStr::Text(k.into());
        assert_eq!(
            loads_bytes(b"{\"raw\":\"\xed\xa0\x80\",\"escaped\":\"\\ud8c0\\udc00\"}"),
            Ok(Json::Object(vec![
                (key("raw"), Json::Str(lone(0xD800))),
                (key("escaped"), Json::str("\u{40000}")),
            ]))
        );
        let one = Ok(Json::Object(vec![(lone(0xD800), Json::Int(2.into()))]));
        assert_eq!(loads_bytes(b"{\"\xed\xa0\x80\":1,\"\\ud800\":2}"), one);
        assert_eq!(loads_bytes(b"{\"\\ud800\":1,\"\xed\xa0\x80\":2}"), one);
        assert_eq!(
            loads_bytes(b"{\"a\":{\"\xed\xa0\x80\":1,\"b\":0,\"\\ud800\":2},\"\\ud800\":[3]}"),
            Ok(Json::Object(vec![
                (
                    key("a"),
                    Json::Object(vec![
                        (lone(0xD800), Json::Int(2.into())),
                        (key("b"), Json::Int(0.into())),
                    ])
                ),
                (lone(0xD800), Json::Array(vec![Json::Int(3.into())])),
            ]))
        );
        // 3 spellings of one key: the first position and the last value.
        let three = Ok(Json::Object(vec![(lone(0xD800), Json::Int(3.into()))]));
        assert_eq!(
            loads_bytes(b"{\"\xed\xa0\x80\":1,\"\\ud800\":2,\"\xed\xa0\x80\":3}"),
            three
        );
        assert_eq!(
            loads_bytes(b"{\"\\ud800\":1,\"\xed\xa0\x80\":2,\"\\ud800\":3}"),
            three
        );
        assert_eq!(
            loads_bytes(
                b"{\"a\":{\"\xed\xa0\x80\":1,\"b\":0,\"\\ud800\":2,\"c\":[],\"\xed\xa0\x80\":3},\
                  \"\\ud800\":[4],\"\xed\xa0\x80\":5}"
            ),
            Ok(Json::Object(vec![
                (
                    key("a"),
                    Json::Object(vec![
                        (lone(0xD800), Json::Int(3.into())),
                        (key("b"), Json::Int(0.into())),
                        (key("c"), Json::Array(Vec::new())),
                    ])
                ),
                (lone(0xD800), Json::Int(5.into())),
            ]))
        );
        assert_eq!(
            loads_bytes(b"[\"\\\\ud8c0\\udc00\", \"\xed\xa0\x80\"]"),
            Ok(Json::Array(vec![
                Json::Str(PyStr::Lone(
                    "\\ud8c0".chars().map(u32::from).chain([0xDC00]).collect()
                )),
                Json::Str(lone(0xD800)),
            ]))
        );
    }

    #[test]
    fn errors_match_the_c_scanner() {
        let invalid = |m: &str| DecodeError::Invalid(m.to_string());
        assert_eq!(
            err("{\"a\":1,}"),
            invalid("Illegal trailing comma before end of object: line 1 column 7 (char 6)")
        );
        assert_eq!(
            err("\"\\q\""),
            invalid("Invalid \\escape: line 1 column 2 (char 1)")
        );
        assert_eq!(err("1 2"), invalid("Extra data: line 1 column 3 (char 2)"));
        assert_eq!(err("{\"a\":1,\"a\":2}"), DecodeError::Duplicate);
        // Names compare decoded, at every level: Core's page refuses these.
        assert_eq!(
            err("{\"items\":[{\"id\":1,\"\\u0069d\":2}]}"),
            DecodeError::Duplicate
        );
        assert_eq!(
            err("{\"items\":[],\"nextPageToken\":null,\"\\u0069tems\":[]}"),
            DecodeError::Duplicate
        );
        // A repeated member is found when its object closes, before a later syntax error.
        assert_eq!(err("[{\"a\":1,\"a\":2}, }"), DecodeError::Duplicate);
        assert!(matches!(
            err("[{\"a\":1, }, {\"a\":1,\"a\":2}]"),
            DecodeError::Invalid(_)
        ));
    }

    #[test]
    fn lone_surrogates_survive_as_python_keeps_them() {
        let value = loads("[\"\\ud800\", \"\\ud83d\\ude00\", \"\\udc00\\ud800x\"]").unwrap();
        let Json::Array(items) = &value else { panic!() };
        assert_eq!(items[0], Json::Str(PyStr::Lone(vec![0xd800])));
        assert_eq!(items[1], Json::str("\u{1f600}"));
        assert_eq!(items[2], Json::Str(PyStr::Lone(vec![0xdc00, 0xd800, 0x78])));
        assert_eq!(
            loads("{\"\\ud800\":1,\"\\ud800\":2}").unwrap_err(),
            DecodeError::Duplicate
        );
    }

    #[test]
    fn dumps_matches_python() {
        let value = loads("{\"b\": [1, 2.5, \"\u{e9}\\n\\u0001\u{1f600}\"], \"a\": {}, \"c\": []}")
            .unwrap();
        assert_eq!(
            dumps(&value, Layout::Indented),
            "{\n  \"a\": {},\n  \"b\": [\n    1,\n    2.5,\n    \"\\u00e9\\n\\u0001\\ud83d\\ude00\"\n  ],\n  \"c\": []\n}"
        );
        assert_eq!(
            dumps(&value, Layout::Canonical),
            "{\"a\":{},\"b\":[1,2.5,\"\\u00e9\\n\\u0001\\ud83d\\ude00\"],\"c\":[]}"
        );
    }

    /// Probed against CPython 3.15's scanner (tools/json_escape_probe.py in the
    /// port's evidence).
    #[test]
    fn truncated_escapes_fail_where_cpython_315_fails() {
        let unterminated = "Unterminated string starting at: line 1 column 1 (char 0)";
        let invalid = |at: usize| {
            format!(
                "Invalid \\uXXXX escape: line 1 column {} (char {at})",
                at + 1
            )
        };
        let cases: [(&str, String); 11] = [
            (r#""\ud83d"#, unterminated.into()),
            (r#""é"#, unterminated.into()),
            (r#""\u00e"#, invalid(2)),
            (r#""\ud83d\"#, unterminated.into()),
            (r#""\ud83d\u"#, invalid(8)),
            (r#""\ud83d\ude0"#, invalid(8)),
            (r#""😀"#, unterminated.into()),
            (r#""\ud83d\u12""#, invalid(8)),
            (r#""\ud83d\uzzzz""#, invalid(8)),
            (r#""\ud83dx"#, unterminated.into()),
            (r#""😀x"#, unterminated.into()),
        ];
        for (text, message) in cases {
            assert_eq!(err(text), DecodeError::Invalid(message), "{text}");
        }
        assert_eq!(
            loads(r#""\ud83d\ud83d""#).unwrap(),
            Json::Str(PyStr::Lone(vec![0xd83d, 0xd83d]))
        );
    }

    #[test]
    fn a_round_trip_that_changes_the_text_is_reported() {
        assert_eq!(unchanged("[1]", "[1]"), Ok(()));
        assert_eq!(
            unchanged("[1]", "[2]"),
            Err("\"[1]\" changed in a round trip".to_string())
        );
    }
}
