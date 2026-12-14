//! Expected values are CPython 3.15's for the same JSON decoded by
//! `json.loads`: `sorted(...)`, `sorted(set(...))`, the comparison
//! operators, `value["k"]`, `value.get("k")`, `{value: 1}`, `issubclass`
//! and the `decimal` signals' `str()`.
use super::*;
use crate::pyjson::{DecodeError, recursion_message};
use crate::pyvalue::repr;

fn json(text: &str) -> Json {
    crate::pyjson::loads(text).expect("a test value")
}

fn items(text: &str) -> Vec<Json> {
    iterate(&json(text)).expect("a test list")
}

fn text(points: &[u32]) -> String {
    points.iter().filter_map(|&cp| char::from_u32(cp)).collect()
}

fn shown(result: R<Vec<Json>>) -> String {
    match result {
        Ok(values) => {
            let parts: Vec<String> = values.iter().map(repr).collect();
            format!("[{}]", parts.join(", "))
        }
        Err(e) => format!("{}: {}", e.class, text(&e.text)),
    }
}

fn error<T: std::fmt::Debug>(result: R<T>) -> String {
    let e = result.unwrap_err();
    format!("{}: {}", e.class, text(&e.text))
}

#[test]
fn sorted_follows_cpythons_runs_and_insertions() {
    let cases = [
        ("[]", "[]"),
        ("[1]", "[1]"),
        ("[1, 2, 3]", "[1, 2, 3]"),
        ("[3, 2, 1]", "[1, 2, 3]"),
        ("[3, 2, 2.0, 1]", "[1, 2, 2.0, 3]"),
        ("[3, 2, 1, 4, 5]", "[1, 2, 3, 4, 5]"),
        ("[3, 1, 1.0, 2]", "[1, 1.0, 2, 3]"),
        ("[2, 1, 1.0, 0, 5, 4]", "[0, 1, 1.0, 2, 4, 5]"),
        ("[[1, 2], [1], [0, 5]]", "[[0, 5], [1], [1, 2]]"),
        ("[1.5, 1, 2, true]", "[1, True, 1.5, 2]"),
        ("[1, NaN, 0]", "[1, nan, 0]"),
        ("[1, 1.0, 0]", "[0, 1, 1.0]"),
    ];
    for (given, expected) in cases {
        assert_eq!(shown(py_sorted(items(given))), expected, "sorted({given})");
    }
}

#[test]
fn sorted_raises_the_first_comparison_it_cannot_make() {
    let cases = [
        ("[3, \"a\"]", "'str' and 'int'"),
        ("[1, \"a\"]", "'str' and 'int'"),
        ("[\"b\", \"a\", 1]", "'int' and 'str'"),
    ];
    for (given, pair) in cases {
        assert_eq!(
            shown(py_sorted(items(given))),
            format!("TypeError: '<' not supported between instances of {pair}"),
            "sorted({given})"
        );
    }
}

#[test]
fn sorted_set_drops_equal_values_and_refuses_what_a_set_cannot_hold() {
    assert_eq!(shown(sorted_set(items("[2, 1, 2, 1.0]"))), "[1, 2]");
    assert_eq!(shown(sorted_set(items("[3]"))), "[3]");
    assert_eq!(
        shown(sorted_set(items("[1, \"a\"]"))),
        "TypeError: '<' not supported between instances of 'str' and 'int'"
    );
    assert_eq!(
        shown(sorted_set(items("[[1]]"))),
        "TypeError: cannot use 'list' as a set element (unhashable type: 'list')"
    );
    // A NaN orders against nothing; Python's set order then decides, and
    // the port keeps the order the values came in.
    assert_eq!(shown(sorted_set(items("[NaN, 1]"))), "[nan, 1]");
    assert_eq!(shown(sorted_set(items("[1, NaN]"))), "[1, nan]");
}

#[test]
fn comparisons_are_pythons_across_ints_floats_strs_and_lists() {
    let cases = [
        ("1", "1.5", "<", true),
        ("2", "1.5", "<", false),
        ("1", "Infinity", "<", true),
        ("1", "-Infinity", "<", false),
        ("1", "NaN", "<=", false),
        ("1.5", "1", "<", false),
        ("1.5", "2.5", "<", true),
        ("1", "1.0", "<=", true),
        ("1", "1.0", "<", false),
        ("[1, 2]", "[1, 3]", "<", true),
        ("[1]", "[1, 2]", "<=", true),
        ("[2]", "[1, 2]", "<", false),
        ("\"a\"", "\"b\"", "<", true),
    ];
    for (a, b, op, expected) in cases {
        assert_eq!(
            py_compare(&json(a), &json(b), op).unwrap(),
            expected,
            "{a} {op} {b}"
        );
    }
}

#[test]
fn comparisons_python_cannot_make_raise_its_type_error() {
    let refused = [
        (
            "1",
            "\"a\"",
            "<=",
            "'<=' not supported between instances of 'int' and 'str'",
        ),
        (
            "null",
            "1",
            "<",
            "'<' not supported between instances of 'NoneType' and 'int'",
        ),
        (
            "{}",
            "{}",
            "<",
            "'<' not supported between instances of 'dict' and 'dict'",
        ),
    ];
    for (a, b, op, expected) in refused {
        assert_eq!(
            error(py_compare(&json(a), &json(b), op)),
            format!("TypeError: {expected}"),
            "{a} {op} {b}"
        );
    }
}

#[test]
fn indexing_and_get_refuse_what_python_refuses() {
    for (value, name) in [
        ("1", "int"),
        ("null", "NoneType"),
        ("1.5", "float"),
        ("true", "bool"),
    ] {
        assert_eq!(
            error(getitem(&json(value), "k")),
            format!("TypeError: '{name}' object is not subscriptable")
        );
    }
    assert_eq!(error(getitem(&json("{}"), "k")), "KeyError: 'k'");
    for (value, name) in [
        ("[]", "list"),
        ("1", "int"),
        ("\"s\"", "str"),
        ("null", "NoneType"),
    ] {
        assert_eq!(
            error(get_attr(&json(value), "k")),
            format!("AttributeError: '{name}' object has no attribute 'get'")
        );
    }
}

#[test]
fn an_unhashable_key_names_its_container() {
    for (value, name) in [("{}", "dict"), ("[1]", "list")] {
        assert_eq!(
            error(hash_key(&json(value), "dict key")),
            format!("TypeError: cannot use '{name}' as a dict key (unhashable type: '{name}')")
        );
    }
}

#[test]
fn os_errors_and_their_subclasses_are_oserrors() {
    for class in [
        "FileNotFoundError",
        "PermissionError",
        "IsADirectoryError",
        "NotADirectoryError",
        "FileExistsError",
        "BrokenPipeError",
        "TimeoutError",
    ] {
        assert!(Exc::msg(class, "").is("OSError"), "{class}");
    }
    assert!(!Exc::msg("ValueError", "").is("OSError"));
    let os = OsError {
        kind: std::io::ErrorKind::NotFound,
        text: "[Errno 2] No such file or directory: 'x'".into(),
    };
    assert_eq!(
        error::<()>(Err(os_exc(&os))),
        "FileNotFoundError: [Errno 2] No such file or directory: 'x'"
    );
}

#[test]
fn decimal_signals_read_as_the_c_decimal_module_words_them() {
    let cases = [
        (
            Signal::InvalidOperation,
            "decimal.InvalidOperation: [<class 'decimal.InvalidOperation'>]",
        ),
        (
            Signal::DivisionByZero,
            "decimal.DivisionByZero: [<class 'decimal.DivisionByZero'>]",
        ),
        (
            Signal::Overflow,
            "decimal.Overflow: [<class 'decimal.Overflow'>]",
        ),
    ];
    for (signal, expected) in cases {
        assert_eq!(error::<()>(Err(decimal_signal(signal))), expected);
    }
    assert_eq!(
        error::<()>(Err(conversion(Conversion::Syntax))),
        "decimal.InvalidOperation: [<class 'decimal.ConversionSyntax'>]"
    );
}

#[test]
fn a_traceback_prints_each_note_on_its_own_line() {
    let e = Exc::msg("ValueError", "x")
        .note(pts("first"))
        .note(pts("second"));
    assert_eq!(
        e.traceback(),
        "Traceback (most recent call last):\nValueError: x\nfirst\nsecond\n"
    );
}

#[test]
fn a_recursion_error_is_a_runtime_error_and_a_timeout_a_subprocess_error() {
    let is = |class: &'static str, base: &str| Exc::msg(class, "x").is(base);
    assert!(is("RecursionError", "RuntimeError"));
    assert!(!is("ValueError", "RuntimeError"));
    assert!(is(
        "subprocess.TimeoutExpired",
        "subprocess.SubprocessError"
    ));
    assert!(!is("OSError", "subprocess.SubprocessError"));
}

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
