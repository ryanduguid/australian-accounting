//! JSON read as Python's `json` module reads it (adapted from llm-tax-guardrails).
//!
//! Text is read with Python's C scanner semantics, so a refusal names the same
//! position, and objects behave as a plain `dict`: a repeated key keeps its
//! first position and takes the last value.

use std::collections::HashMap;

use num_bigint::BigInt;

use crate::py;

/// A decoded JSON value, keeping object key order.
#[derive(Clone, Debug, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Int(BigInt),
    Float(f64),
    Str(String),
    Array(Vec<Json>),
    Object(Vec<(String, Json)>),
}

/// Why a JSON text could not be read, rendered as Python's exception.
#[derive(Debug, Clone, PartialEq)]
pub struct DecodeError(pub String);

impl std::fmt::Display for DecodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

fn decode_error(msg: &str, doc: &[char], pos: usize) -> DecodeError {
    let lineno = doc[..pos].iter().filter(|c| **c == '\n').count() + 1;
    let colno = match doc[..pos].iter().rposition(|c| *c == '\n') {
        Some(i) => pos - i,
        None => pos + 1,
    };
    DecodeError(format!("{msg}: line {lineno} column {colno} (char {pos})"))
}

fn is_ws(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r')
}

/// The deepest nesting read, a limit of this reader and not Python's: callers walk
/// and drop the value recursively.
const MAX_DEPTH: usize = 490;

enum Frame {
    Array(Vec<Json>),
    Object(Vec<(String, Json)>, String),
}

/// `json.loads(text)`.
pub fn loads(text: &str) -> Result<Json, DecodeError> {
    let s: Vec<char> = text.chars().collect();
    if s.first() == Some(&'\u{feff}') {
        return Err(decode_error(
            "Unexpected UTF-8 BOM (decode using utf-8-sig)",
            &s,
            0,
        ));
    }
    let len = s.len();
    let skip = |mut i: usize| {
        while i < len && is_ws(s[i]) {
            i += 1;
        }
        i
    };
    let mut idx = skip(0);
    let mut stack: Vec<Frame> = Vec::new();
    let expecting_value = |pos: usize| decode_error("Expecting value", &s, pos);

    // Reads a key and its delimiter, leaving idx at the value.
    let read_key = |idx: &mut usize| -> Result<String, DecodeError> {
        if *idx >= len || s[*idx] != '"' {
            return Err(decode_error(
                "Expecting property name enclosed in double quotes",
                &s,
                *idx,
            ));
        }
        let (key, next) = scanstring(&s, *idx + 1)?;
        *idx = skip(next);
        if *idx >= len || s[*idx] != ':' {
            return Err(decode_error("Expecting ':' delimiter", &s, *idx));
        }
        *idx = skip(*idx + 1);
        Ok(key)
    };

    'value: loop {
        // Scan one value starting at idx, or open a container.
        if idx >= len {
            return Err(expecting_value(idx));
        }
        let mut value = match s[idx] {
            '{' | '[' if stack.len() >= MAX_DEPTH => {
                return Err(decode_error("Maximum nesting depth exceeded", &s, idx));
            }
            '"' => {
                let (string, next) = scanstring(&s, idx + 1)?;
                idx = next;
                Json::Str(string)
            }
            '{' => {
                idx = skip(idx + 1);
                if idx < len && s[idx] == '}' {
                    idx += 1;
                    Json::Object(Vec::new())
                } else {
                    let key = read_key(&mut idx)?;
                    stack.push(Frame::Object(Vec::new(), key));
                    continue 'value;
                }
            }
            '[' => {
                idx = skip(idx + 1);
                if idx < len && s[idx] == ']' {
                    idx += 1;
                    Json::Array(Vec::new())
                } else {
                    stack.push(Frame::Array(Vec::new()));
                    continue 'value;
                }
            }
            _ => {
                let literal = |word: &str| {
                    s[idx..]
                        .iter()
                        .take(word.chars().count())
                        .copied()
                        .eq(word.chars())
                };
                if literal("null") {
                    idx += 4;
                    Json::Null
                } else if literal("true") {
                    idx += 4;
                    Json::Bool(true)
                } else if literal("false") {
                    idx += 5;
                    Json::Bool(false)
                } else if literal("NaN") {
                    idx += 3;
                    Json::Float(f64::NAN)
                } else if literal("Infinity") {
                    idx += 8;
                    Json::Float(f64::INFINITY)
                } else if literal("-Infinity") {
                    idx += 9;
                    Json::Float(f64::NEG_INFINITY)
                } else {
                    let (number, next) =
                        match_number(&s, idx).ok_or_else(|| expecting_value(idx))??;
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
                    return Err(decode_error("Extra data", &s, end));
                }
                return Ok(value);
            };
            match frame {
                Frame::Array(items) => {
                    items.push(value);
                    idx = skip(idx);
                    if idx < len && s[idx] == ']' {
                        idx += 1;
                        value = Json::Array(std::mem::take(items));
                        stack.pop();
                        continue;
                    }
                    if idx >= len || s[idx] != ',' {
                        return Err(decode_error("Expecting ',' delimiter", &s, idx));
                    }
                    let comma = idx;
                    idx = skip(idx + 1);
                    if idx < len && s[idx] == ']' {
                        return Err(decode_error(
                            "Illegal trailing comma before end of array",
                            &s,
                            comma,
                        ));
                    }
                    continue 'value;
                }
                Frame::Object(pairs, key) => {
                    pairs.push((std::mem::take(key), value));
                    idx = skip(idx);
                    if idx < len && s[idx] == '}' {
                        idx += 1;
                        let pairs = std::mem::take(pairs);
                        stack.pop();
                        value = Json::Object(dict(pairs));
                        continue;
                    }
                    if idx >= len || s[idx] != ',' {
                        return Err(decode_error("Expecting ',' delimiter", &s, idx));
                    }
                    let comma = idx;
                    idx = skip(idx + 1);
                    if idx < len && s[idx] == '}' {
                        return Err(decode_error(
                            "Illegal trailing comma before end of object",
                            &s,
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
fn match_number(s: &[char], start: usize) -> Option<Result<(Json, usize), DecodeError>> {
    let len = s.len();
    let digit = |i: usize| i < len && s[i].is_ascii_digit();
    let mut idx = start;
    if s[idx] == '-' {
        idx += 1;
        if idx >= len {
            return None;
        }
    }
    if ('1'..='9').contains(&s[idx]) {
        idx += 1;
        while digit(idx) {
            idx += 1;
        }
    } else if s[idx] == '0' {
        idx += 1;
    } else {
        return None;
    }
    let mut is_float = false;
    if idx + 1 < len && s[idx] == '.' && s[idx + 1].is_ascii_digit() {
        is_float = true;
        idx += 2;
        while digit(idx) {
            idx += 1;
        }
    }
    if idx + 1 < len && (s[idx] == 'e' || s[idx] == 'E') {
        let e_start = idx;
        idx += 1;
        if idx + 1 < len && (s[idx] == '-' || s[idx] == '+') {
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
    let text: String = s[start..idx].iter().collect();
    if is_float {
        let value: f64 = text.parse().expect("a JSON float literal");
        Some(Ok((Json::Float(value), idx)))
    } else {
        Some(
            py::parse_int(&text, 10)
                .map(|i| (Json::Int(i), idx))
                .map_err(DecodeError),
        )
    }
}

/// The C `scanstring`: `end` is the index after the opening quote.
fn scanstring(s: &[char], end: usize) -> Result<(String, usize), DecodeError> {
    let len = s.len();
    let begin = end - 1;
    let mut out = String::new();
    let mut end = end;
    loop {
        let mut next = end;
        let mut c = '\0';
        while next < len {
            c = s[next];
            if c == '"' || c == '\\' {
                break;
            }
            if (c as u32) <= 0x1f {
                return Err(decode_error("Invalid control character at", s, next));
            }
            next += 1;
        }
        if next >= len || c != '"' && c != '\\' {
            return Err(decode_error("Unterminated string starting at", s, begin));
        }
        out.extend(&s[end..next]);
        next += 1;
        if c == '"' {
            return Ok((out, next));
        }
        if next == len {
            return Err(decode_error("Unterminated string starting at", s, begin));
        }
        let c = s[next];
        if c != 'u' {
            end = next + 1;
            let replacement = match c {
                '"' => '"',
                '\\' => '\\',
                '/' => '/',
                'b' => '\x08',
                'f' => '\x0c',
                'n' => '\n',
                'r' => '\r',
                't' => '\t',
                _ => return Err(decode_error("Invalid \\escape", s, end - 2)),
            };
            out.push(replacement);
            continue;
        }
        next += 1;
        end = next + 4;
        let hex = |from: usize| -> Result<u32, DecodeError> {
            let invalid = || decode_error("Invalid \\uXXXX escape", s, from - 1);
            let mut value = 0;
            for digit in s.get(from..from + 4).ok_or_else(invalid)? {
                value = value << 4 | digit.to_digit(16).ok_or_else(invalid)?;
            }
            Ok(value)
        };
        let mut code = hex(next)?;
        if (0xd800..=0xdbff).contains(&code) && s[end..].starts_with(&['\\', 'u']) {
            let low = hex(end + 2)?;
            if (0xdc00..=0xdfff).contains(&low) {
                code = 0x10000 + (((code - 0xd800) << 10) | (low - 0xdc00));
                end += 6;
            }
        }
        match char::from_u32(code) {
            Some(ch) => out.push(ch),
            // shortcut: Python keeps a lone surrogate in the string, and the
            // builder could never write it out; it is refused at the escape.
            // Use a surrogate-preserving string type if a real input carries one.
            None => {
                return Err(decode_error(
                    "Unpaired surrogate in \\uXXXX escape",
                    s,
                    next - 2,
                ));
            }
        }
    }
}

// Small objects need no extra allocation. For wider objects, borrow names from
// the finished vector and assign each a dense slot in first-seen order.
fn dict(mut pairs: Vec<(String, Json)>) -> Vec<(String, Json)> {
    if pairs.len() < 2 {
        return pairs;
    }
    if pairs.len() <= 16 {
        let mut used = 0;
        for i in 0..pairs.len() {
            let slot = pairs[..used]
                .iter()
                .position(|(key, _)| key == &pairs[i].0)
                .unwrap_or(used);
            pairs.swap(i, slot);
            if slot == used {
                used += 1;
            }
        }
        pairs.truncate(used);
        return pairs;
    }

    let mut positions = HashMap::with_capacity(pairs.len());
    let mut slots = Vec::with_capacity(pairs.len());
    for (key, _) in &pairs {
        let next = positions.len();
        slots.push(*positions.entry(key.as_str()).or_insert(next));
    }
    let distinct = positions.len();
    if distinct != pairs.len() {
        // Each slot is at or before the current entry, so the last value wins
        // without disturbing any unread entry.
        for (i, slot) in slots.into_iter().enumerate() {
            pairs.swap(i, slot);
        }
        pairs.truncate(distinct);
    }
    pairs
}

#[cfg(test)]
mod tests {
    use super::*;

    fn err(text: &str) -> String {
        loads(text).unwrap_err().0
    }

    #[test]
    fn errors_match_the_c_scanner() {
        assert_eq!(
            err("{\"a\":1,}"),
            "Illegal trailing comma before end of object: line 1 column 7 (char 6)"
        );
        assert_eq!(
            err("[1,]"),
            "Illegal trailing comma before end of array: line 1 column 3 (char 2)"
        );
        assert_eq!(
            err("\"\u{1}\""),
            "Invalid control character at: line 1 column 2 (char 1)"
        );
        assert_eq!(err("\"\\q\""), "Invalid \\escape: line 1 column 2 (char 1)");
        assert_eq!(
            err("\"\\u12\""),
            "Invalid \\uXXXX escape: line 1 column 3 (char 2)"
        );
        assert_eq!(
            err("\"abc"),
            "Unterminated string starting at: line 1 column 1 (char 0)"
        );
        assert_eq!(
            err("{\"a\" 1}"),
            "Expecting ':' delimiter: line 1 column 6 (char 5)"
        );
        assert_eq!(err("1 2"), "Extra data: line 1 column 3 (char 2)");
        assert_eq!(err(""), "Expecting value: line 1 column 1 (char 0)");
        assert_eq!(
            err("\u{feff}{}"),
            "Unexpected UTF-8 BOM (decode using utf-8-sig): line 1 column 1 (char 0)"
        );
        assert_eq!(
            err("[1 2]"),
            "Expecting ',' delimiter: line 1 column 4 (char 3)"
        );
        assert_eq!(
            err("{1:2}"),
            "Expecting property name enclosed in double quotes: line 1 column 2 (char 1)"
        );
        assert_eq!(err("-"), "Expecting value: line 1 column 1 (char 0)");
        assert_eq!(err("01"), "Extra data: line 1 column 2 (char 1)");
        assert_eq!(
            err("\"\\"),
            "Unterminated string starting at: line 1 column 1 (char 0)"
        );
        assert_eq!(err("{\"a\":"), "Expecting value: line 1 column 6 (char 5)");
        assert_eq!(
            err("{\"a\":1"),
            "Expecting ',' delimiter: line 1 column 7 (char 6)"
        );
        assert_eq!(err("["), "Expecting value: line 1 column 2 (char 1)");
        assert_eq!(
            loads("{\"a\":1,\"b\":2,\"a\":3}").unwrap(),
            Json::Object(vec![
                ("a".into(), Json::Int(3.into())),
                ("b".into(), Json::Int(2.into()))
            ])
        );
    }

    #[test]
    fn nesting_is_read_to_the_limit_and_refused_past_it() {
        for (open, inner, close) in [("[", "[]", "]"), ("{\"a\":", "{}", "}")] {
            let nested = |levels: usize| {
                let outer = levels - 1;
                format!("{}{inner}{}", open.repeat(outer), close.repeat(outer))
            };
            assert!(loads(&nested(490)).is_ok());
            let at = 490 * open.len();
            assert_eq!(
                err(&nested(491)),
                format!(
                    "Maximum nesting depth exceeded: line 1 column {} (char {at})",
                    at + 1
                )
            );
        }
    }

    // Each expected value and message below is what CPython's json.loads gives.
    #[test]
    fn literals_numbers_and_containers_read_as_python_does() {
        assert_eq!(
            loads("{\"a\": {}, \"b\": [true, false, null]}").unwrap(),
            Json::Object(vec![
                ("a".into(), Json::Object(vec![])),
                (
                    "b".into(),
                    Json::Array(vec![Json::Bool(true), Json::Bool(false), Json::Null])
                ),
            ])
        );
        assert_eq!(
            loads("[-12, -0, 1.5e3, 2E-2, 7e+1]").unwrap(),
            Json::Array(vec![
                Json::Int((-12).into()),
                Json::Int(0.into()),
                Json::Float(1500.0),
                Json::Float(0.02),
                Json::Float(70.0),
            ])
        );
        assert_eq!(
            loads("[Infinity, -Infinity]").unwrap(),
            Json::Array(vec![
                Json::Float(f64::INFINITY),
                Json::Float(f64::NEG_INFINITY)
            ])
        );
        // json.loads('NaN') is a float NaN; '3.25' keeps both fraction digits.
        assert!(matches!(loads("NaN").unwrap(), Json::Float(f) if f.is_nan()));
        assert_eq!(loads("3.25").unwrap(), Json::Float(3.25));
        assert_eq!(loads(" [ ] ").unwrap(), Json::Array(Vec::new()));
        assert_eq!(loads("{ }").unwrap(), Json::Object(Vec::new()));
    }

    #[test]
    fn number_and_position_errors_match_the_c_scanner() {
        assert_eq!(
            err("[\n1 2]"),
            "Expecting ',' delimiter: line 2 column 3 (char 4)"
        );
        // An exponent marker with no digits is not part of the number.
        assert_eq!(
            err("[1e]"),
            "Expecting ',' delimiter: line 1 column 3 (char 2)"
        );
        assert_eq!(err("[x]"), "Expecting value: line 1 column 2 (char 1)");
        assert_eq!(err("[-x]"), "Expecting value: line 1 column 2 (char 1)");
    }

    #[test]
    fn string_escapes_decode_as_python_does() {
        let text = |json: &str| loads(json).unwrap();
        let s = |text: &str| Json::Str(text.into());
        assert_eq!(text(r#""\"\\\/\b\f\n\r\t""#), s("\"\\/\u{8}\u{c}\n\r\t"));
        // `~` stands for the backslash of a JSON \u escape.
        let escaped = |json: &str| json.replace('~', "\\");
        assert_eq!(text(&escaped(r#""~u00e9~u20AC""#)), s("\u{e9}\u{20ac}"));
        // A surrogate pair joins into one code point.
        assert_eq!(text(&escaped(r#""~ud83d~ude00""#)), s("\u{1f600}"));
        // A high surrogate before a non-low escape stays unpaired.
        assert_eq!(
            err(&escaped(r#""~ud800~u0041""#)),
            "Unpaired surrogate in \\uXXXX escape: line 1 column 2 (char 1)"
        );
        assert_eq!(
            err(r#""\u12g4""#),
            "Invalid \\uXXXX escape: line 1 column 3 (char 2)"
        );
        assert_eq!(
            err(r#""\ud800\u12g4""#),
            "Invalid \\uXXXX escape: line 1 column 9 (char 8)"
        );
    }

    #[test]
    fn a_lone_surrogate_is_refused_at_its_escape() {
        // Python keeps a lone surrogate; a Rust string cannot hold one.
        for json in [r#""\ud800""#, r#""\udc00""#] {
            assert_eq!(
                err(json),
                "Unpaired surrogate in \\uXXXX escape: line 1 column 2 (char 1)",
                "{json}"
            );
        }
    }

    #[test]
    fn keys_keep_the_first_position_and_last_value() {
        let read = |fields: &[String]| loads(&format!("{{{}}}", fields.join(","))).unwrap();
        for count in [1, 5, 14, 15, 16, 17, 128] {
            let mut fields = Vec::new();
            let mut expected = Vec::new();
            for i in 0..count {
                fields.push(format!(r#""k{i}":null"#));
                expected.push((format!("k{i}"), Json::Null));
            }
            assert_eq!(read(&fields), Json::Object(expected.clone()));
            for i in (0..count).rev() {
                fields.push(format!(r#""\u006b{i}":true"#));
                expected[i].1 = Json::Bool(true);
            }
            assert_eq!(read(&fields), Json::Object(expected));
        }
    }

    #[test]
    fn positions_count_characters_including_non_ascii_text() {
        assert_eq!(
            err("[\"🚀é\", \n \"水\" 2]"),
            "Expecting ',' delimiter: line 2 column 6 (char 13)"
        );
        assert_eq!(
            err(r#""\u+fff""#),
            "Invalid \\uXXXX escape: line 1 column 3 (char 2)"
        );
        assert_eq!(
            err(r#""\ud800\u水水""#),
            "Invalid \\uXXXX escape: line 1 column 9 (char 8)"
        );
        for text in [r#""\uABCD"#, r#""\ud83d\ude80"#] {
            assert_eq!(
                err(text),
                "Unterminated string starting at: line 1 column 1 (char 0)"
            );
        }
    }
}
