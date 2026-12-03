//! The Python behaviours the original builder's output depended on.
//!
//! The builder was a Python program, and its findings quote Python's own

use super::*;

#[test]
fn repr_matches_python() {
    assert_eq!(repr_str("a'b"), "\"a'b\"");
    assert_eq!(repr_str("a'\"b"), "'a\\'\"b'");
    assert_eq!(
        repr_str("\t\u{0}\u{7f}é\u{a0}\u{2028}\u{1F600}"),
        "'\\t\\x00\\x7fé\\xa0\\u2028\u{1F600}'"
    );
}

#[test]
fn decode_errors_match_python() {
    let e = decode_utf8(b"ab\xff").unwrap_err();
    assert_eq!(
        e.to_string(),
        "'utf-8' codec can't decode byte 0xff in position 2: invalid start byte"
    );
    let e = decode_utf8(b"\xe2\x82(").unwrap_err();
    assert_eq!(
        e.to_string(),
        "'utf-8' codec can't decode bytes in position 0-1: invalid continuation byte"
    );
    let e = decode_utf8(b"a\xe2\x82").unwrap_err();
    assert_eq!(
        e.to_string(),
        "'utf-8' codec can't decode bytes in position 1-2: unexpected end of data"
    );
}

#[test]
fn string_predicates_match_python() {
    assert_eq!(split_whitespace("\x1c x \u{3000}y "), vec!["x", "y"]);
    assert_eq!(casefold("Straße ΣΑΣ"), "strasse σασ");
    assert_eq!(decimal_value('\u{0663}'), Some(3));
    assert_eq!(parse_int(" 1\u{0661}", 10).unwrap(), BigInt::from(11));
    assert_eq!(parse_int("0b101", 2).unwrap(), BigInt::from(5));
    assert!(parse_int("1__0", 10).is_err());
}

#[test]
fn pyath_prints_like_pathlib() {
    assert_eq!(
        PyPath::new(".").join("src/data").display(),
        format!("src{SEP}data")
    );
    assert_eq!(PyPath::new("./a//b/.").display(), format!("a{SEP}b"));
    assert_eq!(PyPath::new("").display(), ".");
    // Joining an anchored path replaces the base, as `PurePath / "/x"` does.
    assert_eq!(
        PyPath::new("a").join("/etc/x").to_string(),
        format!("{SEP}etc{SEP}x")
    );
}

#[cfg(unix)]
#[test]
fn two_leading_slashes_stay_an_anchor_on_posix() {
    assert_eq!(PyPath::new("//srv/x").display(), "//srv/x");
    assert_eq!(PyPath::new("///srv/x").display(), "/srv/x");
}

// Each value and message below is what CPython's repr() and int() give.
#[test]
fn repr_escapes_newlines_and_unprintable_astral_characters() {
    assert_eq!(repr_str("a\nb\rc"), "'a\\nb\\rc'");
    assert_eq!(repr_str("\u{e0001}"), "'\\U000e0001'");
}

#[test]
fn int_reads_signs_prefixes_and_unicode_digits() {
    for (text, base, want) in [
        ("-12", 10, -12),
        ("+7", 10, 7),
        ("0xff", 16, 255),
        ("0o17", 8, 15),
        ("0X_1f", 16, 31),
        ("ff", 16, 255),
        ("1_000", 10, 1000),
        ("\u{661}\u{662}", 10, 12),
    ] {
        assert_eq!(parse_int(text, base), Ok(BigInt::from(want)), "{text}");
    }
}

#[test]
fn int_refusals_read_as_python_words_them() {
    for (text, shown) in [
        ("1__0", "'1__0'"),
        ("1_", "'1_'"),
        ("_1", "'_1'"),
        ("12a", "'12a'"),
        ("", "''"),
        ("1\u{20ac}", "'1\u{20ac}'"),
    ] {
        assert_eq!(
            parse_int(text, 10).unwrap_err(),
            format!("invalid literal for int() with base 10: {shown}"),
            "{text}"
        );
    }
    // `%.200R` cuts the representation, so the closing quote goes.
    assert_eq!(
        parse_int(&"x".repeat(250), 10).unwrap_err(),
        format!(
            "invalid literal for int() with base 10: '{}",
            "x".repeat(199)
        )
    );
    // An apostrophe past the 200th character still picks the double quote.
    assert_eq!(
        parse_int(&format!("{}'", "x".repeat(200)), 10).unwrap_err(),
        format!(
            "invalid literal for int() with base 10: \"{}",
            "x".repeat(199)
        )
    );
    // int() strips \v but not \x1c, which str.isspace accepts.
    assert_eq!(parse_int("\x0b1", 10).unwrap(), BigInt::from(1));
    // Non-ASCII spaces read as spaces: int("\u30001\x85") is 1.
    assert_eq!(parse_int("\u{3000}1\u{85}", 10).unwrap(), BigInt::from(1));
    assert_eq!(
        parse_int("1\x1c", 10).unwrap_err(),
        "invalid literal for int() with base 10: '1\\x1c'"
    );
    let quoted = format!("{}'", "\u{e9}".repeat(150));
    assert_eq!(
        parse_int(&quoted, 10).unwrap_err(),
        format!("invalid literal for int() with base 10: \"{quoted}\"")
    );
    assert_eq!(
        parse_int(&"1".repeat(4301), 10).unwrap_err(),
        "Exceeds the limit (4300 digits) for integer string conversion: value has 4301 \
             digits; use sys.set_int_max_str_digits() to increase the limit"
    );
}

#[test]
fn an_error_without_an_os_code_prints_its_own_message() {
    let error = io::Error::other("no code here");
    assert_eq!(oserror_str(&error, "f.csv", OsStyle::Errno), "no code here");
    assert_eq!(strip_os_suffix("plain message"), "plain message");
}
