//! Python operations on decoded JSON values, and Python exceptions as values,
//! shared with the rates port: indexing, iteration, hashing, ordering and
//! `Decimal()` of a JSON value.

use super::{LoadsError, loads_error, pts};
use crate::pyjson::{DecodeError, recursion_message};

/// `Ok(message)` when the clause catches the error, else the class and
/// message that escape.
fn caught(error: DecodeError) -> Result<String, (&'static str, Vec<u32>)> {
    match loads_error(error) {
        LoadsError::Decode(m) => Ok(m),
        LoadsError::Other(exc) => Err((exc.class, exc.text)),
    }
}

#[test]
fn only_a_decode_error_is_caught() {
    assert_eq!(
        caught(DecodeError::Invalid("Expecting value".into())),
        Ok("Expecting value".to_owned())
    );
    let limit = "Exceeds the limit (4300 digits) for integer string conversion";
    assert_eq!(
        caught(DecodeError::Invalid(limit.into())),
        Err(("ValueError", pts(limit)))
    );
    assert_eq!(
        caught(DecodeError::Recursion("array")),
        Err(("RecursionError", pts(&recursion_message("array"))))
    );
}

#[test]
fn a_hook_error_escapes_as_a_value_error() {
    assert_eq!(
        caught(DecodeError::Hook("bad float".into())),
        Err(("ValueError", pts("bad float")))
    );
    assert_eq!(
        caught(DecodeError::Duplicate),
        Err(("ValueError", pts("duplicate JSON object member")))
    );
}
