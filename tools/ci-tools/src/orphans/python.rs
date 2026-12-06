// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Python's string and path helpers, as the script used them.

use super::*;

/// Python's str.split() with no arguments.
pub(super) fn py_split(text: &str) -> Vec<&str> {
    text.split(is_space)
        .filter(|word| !word.is_empty())
        .collect()
}

/// Python's str.casefold(), as far as Rust's lowercase mapping goes.
pub(super) fn casefold(text: &str) -> String {
    text.to_lowercase()
}

/// Python's repr() of a string.
pub fn repr(text: &str) -> String {
    let quote = if text.contains('\'') && !text.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut found = String::from(quote);
    for c in text.chars() {
        match c {
            '\\' => found.push_str("\\\\"),
            '\t' => found.push_str("\\t"),
            '\n' => found.push_str("\\n"),
            '\r' => found.push_str("\\r"),
            c if c == quote => {
                found.push('\\');
                found.push(c);
            }
            c if !printable(c) => {
                let code = u32::from(c);
                found.push_str(&match code {
                    0..0x100 => format!("\\x{code:02x}"),
                    0x100..0x10000 => format!("\\u{code:04x}"),
                    _ => format!("\\U{code:08x}"),
                });
            }
            c => found.push(c),
        }
    }
    found.push(quote);
    found
}

/// Python's str.isprintable() for one character: not a control, separator
/// (other than space), format or private-use character.
pub(super) fn printable(c: char) -> bool {
    const HIDDEN: [(u32, u32); 24] = [
        (0xad, 0xad),
        (0x600, 0x605),
        (0x61c, 0x61c),
        (0x6dd, 0x6dd),
        (0x70f, 0x70f),
        (0x890, 0x891),
        (0x8e2, 0x8e2),
        (0x180e, 0x180e),
        (0x200b, 0x200f),
        (0x202a, 0x202e),
        (0x2060, 0x2064),
        (0x2066, 0x206f),
        (0xe000, 0xf8ff),
        (0xfeff, 0xfeff),
        (0xfff9, 0xfffb),
        (0x110bd, 0x110bd),
        (0x110cd, 0x110cd),
        (0x13430, 0x1343f),
        (0x1bca0, 0x1bca3),
        (0x1d173, 0x1d17a),
        (0xe0001, 0xe0001),
        (0xe0020, 0xe007f),
        (0xf0000, 0xffffd),
        (0x100000, 0x10fffd),
    ];
    let code = u32::from(c);
    !(c.is_control()
        || (c.is_whitespace() && c != ' ')
        || HIDDEN
            .iter()
            .any(|(low, high)| (*low..=*high).contains(&code)))
}

/// posixpath.normpath.
pub(super) fn normpath(path: &str) -> String {
    if path.is_empty() {
        return ".".into();
    }
    let slashes = if path.starts_with("//") && !path.starts_with("///") {
        2
    } else {
        usize::from(path.starts_with('/'))
    };
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        if part.is_empty() || part == "." {
            continue;
        }
        if part != ".." || (slashes == 0 && parts.is_empty()) || parts.last() == Some(&"..") {
            parts.push(part);
        } else {
            parts.pop();
        }
    }
    let joined = format!("{}{}", "/".repeat(slashes), parts.join("/"));
    if joined.is_empty() {
        ".".into()
    } else {
        joined
    }
}

/// posixpath.normpath(posixpath.join(base, path)).
pub(super) fn join(base: &str, path: &str) -> String {
    if path.starts_with('/') || base.is_empty() {
        return normpath(path);
    }
    let separator = if base.ends_with('/') { "" } else { "/" };
    normpath(&format!("{base}{separator}{path}"))
}

/// posixpath.dirname.
pub(super) fn dirname(path: &str) -> String {
    let head = &path[..path.rfind('/').map_or(0, |index| index + 1)];
    if !head.is_empty() && head.chars().any(|c| c != '/') {
        head.trim_end_matches('/').to_owned()
    } else {
        head.to_owned()
    }
}

/// posixpath.basename.
pub(super) fn basename(path: &str) -> &str {
    &path[path.rfind('/').map_or(0, |index| index + 1)..]
}

/// posixpath.relpath between 2 relative paths, which share the working directory.
pub(super) fn relpath(path: &str, start: &str) -> String {
    let absolute = |path: &str| -> Vec<String> {
        join("/cwd", path)
            .split('/')
            .filter(|part| !part.is_empty())
            .map(String::from)
            .collect()
    };
    let (start, path) = (absolute(start), absolute(path));
    let common = start.iter().zip(&path).take_while(|(a, b)| a == b).count();
    let mut parts = vec!["..".to_owned(); start.len() - common];
    parts.extend_from_slice(&path[common..]);
    if parts.is_empty() {
        ".".into()
    } else {
        parts.join("/")
    }
}

/// fnmatch.fnmatchcase: `*`, `?` and `[...]` classes as Python translates them.
pub(super) fn fnmatch(name: &str, pattern: &str) -> bool {
    let name: Vec<char> = name.chars().collect();
    matches(&name, &compile(pattern))
}

pub(super) enum Token {
    Star,
    Any,
    Char(char),
    Class {
        negate: bool,
        ranges: Vec<(char, char)>,
    },
}

pub(super) fn compile(pattern: &str) -> Vec<Token> {
    let pat: Vec<char> = pattern.chars().collect();
    let (n, mut i, mut tokens) = (pat.len(), 0, Vec::new());
    while i < n {
        let c = pat[i];
        i += 1;
        match c {
            '*' => {
                if !matches!(tokens.last(), Some(Token::Star)) {
                    tokens.push(Token::Star);
                }
            }
            '?' => tokens.push(Token::Any),
            '[' => {
                let mut j = i;
                if j < n && pat[j] == '!' {
                    j += 1;
                }
                if j < n && pat[j] == ']' {
                    j += 1;
                }
                while j < n && pat[j] != ']' {
                    j += 1;
                }
                if j >= n {
                    tokens.push(Token::Char('['));
                    continue;
                }
                tokens.push(class(&pat[i..j]));
                i = j + 1;
            }
            c => tokens.push(Token::Char(c)),
        }
    }
    tokens
}

/// A bracket expression's contents as fnmatch.translate turns them into a
/// regular expression class, read back into ranges.
pub(super) fn class(inner: &[char]) -> Token {
    let mut chunks: Vec<Vec<char>> = Vec::new();
    if inner.contains(&'-') {
        let (mut start, mut k) = (0, if inner[0] == '!' { 2 } else { 1 });
        while let Some(dash) = inner
            .get(k..)
            .and_then(|rest| rest.iter().position(|c| *c == '-'))
        {
            chunks.push(inner[start..k + dash].to_vec());
            start = k + dash + 1;
            k = start + 2;
        }
        let chunk = &inner[start..];
        if chunk.is_empty() {
            chunks.last_mut().expect("a dash ended a chunk").push('-');
        } else {
            chunks.push(chunk.to_vec());
        }
        // Remove empty ranges, as Python does.
        for k in (1..chunks.len()).rev() {
            if let (Some(last), Some(first)) = (chunks[k - 1].last(), chunks[k].first())
                && last > first
            {
                let tail = chunks.remove(k);
                chunks[k - 1].pop();
                chunks[k - 1].extend_from_slice(&tail[1..]);
            }
        }
    } else {
        chunks.push(inner.to_vec());
    }
    // Each chunk's own characters are literal; a range joins one chunk's last
    // character to the next one's first.
    let negate = chunks[0].first() == Some(&'!');
    if negate {
        chunks[0].remove(0);
    }
    let mut ranges = Vec::new();
    for (index, chunk) in chunks.iter().enumerate() {
        ranges.extend(chunk.iter().map(|c| (*c, *c)));
        let before = index
            .checked_sub(1)
            .and_then(|before| chunks[before].last());
        if let (Some(low), Some(high)) = (before, chunk.first()) {
            ranges.push((*low, *high));
        }
    }
    Token::Class { negate, ranges }
}

pub(super) fn matches(name: &[char], tokens: &[Token]) -> bool {
    match tokens.split_first() {
        None => name.is_empty(),
        Some((Token::Star, rest)) => (0..=name.len()).any(|skip| matches(&name[skip..], rest)),
        Some((token, rest)) => name
            .split_first()
            .is_some_and(|(c, tail)| accepts(token, *c) && matches(tail, rest)),
    }
}

pub(super) fn accepts(token: &Token, c: char) -> bool {
    match token {
        Token::Char(want) => c == *want,
        Token::Class { negate, ranges } => {
            ranges.iter().any(|(low, high)| (*low..=*high).contains(&c)) != *negate
        }
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `~` stands for a backslash, so the expected escapes read as Python prints them.
    fn esc(text: &str) -> String {
        text.replace('~', "\\")
    }

    #[test]
    fn repr_escapes_as_python_does() {
        for (text, wanted) in [
            ("\t\r'", "\"~t~r'\""),
            ("'\"", "'~'\"'"),
            ("\u{e0001}", "'~U000e0001'"),
            ("\u{2028}\u{a0}\u{85}", "'~u2028~xa0~x85'"),
            ("\u{1f600}", "'\u{1f600}'"),
            ("\u{600}\u{e000}", "'~u0600~ue000'"),
            ("\\\n", "'~~~n'"),
        ] {
            assert_eq!(repr(text), esc(wanted), "{text:?}");
        }
    }

    #[test]
    fn paths_follow_posixpath() {
        for (path, wanted) in [
            ("", "."),
            ("//a/b", "//a/b"),
            ("///a", "/a"),
            ("a/../..", ".."),
            ("/..", "/"),
            ("a/b/../c", "a/c"),
            ("./x/", "x"),
            ("../a", "../a"),
            ("a/..", "."),
        ] {
            assert_eq!(normpath(path), wanted, "{path}");
        }
        for (base, path, wanted) in [
            ("a", "/b", "/b"),
            ("", "b", "b"),
            ("a/", "b", "a/b"),
            (".", "x", "x"),
        ] {
            assert_eq!(join(base, path), wanted);
        }
        for (path, wanted) in [
            ("/x", "/"),
            ("a/b", "a"),
            ("b", ""),
            ("a//b", "a"),
            ("//", "//"),
            ("/", "/"),
        ] {
            assert_eq!(dirname(path), wanted, "{path}");
        }
        assert_eq!(relpath("a/b/c.py", "a"), "b/c.py");
        assert_eq!(relpath("a", "a"), ".");
    }

    #[test]
    fn fnmatch_follows_python() {
        let names = [
            "a", "b", "d", "-", "]", "^", "[", "~", "ax", "bx", "abc", "aXc", "x.py", "aXbYc", "/",
            ".", "e", "!",
        ];
        let cases: [(&str, &[&str]); 22] = [
            ("[abc]x", &["ax", "bx"]),
            ("[!a]x", &["bx"]),
            ("[a-c]", &["a", "b"]),
            (
                "[!a-c]",
                &["d", "-", "]", "^", "[", "~", "/", ".", "e", "!"],
            ),
            ("[]]", &["]"]),
            (
                "[!]]",
                &["a", "b", "d", "-", "^", "[", "~", "/", ".", "e", "!"],
            ),
            ("[-a]", &["a", "-"]),
            ("[a-]", &["a", "-"]),
            ("[b-a]", &[]),
            (
                "[!b-a]",
                &["a", "b", "d", "-", "]", "^", "[", "~", "/", ".", "e", "!"],
            ),
            ("[a-c-e]", &["a", "b", "-", "e"]),
            ("[", &["["]),
            ("[!", &[]),
            ("a?c", &["abc", "aXc"]),
            ("*.py", &["x.py"]),
            ("[~]", &["~"]),
            ("[^a]", &["a", "^"]),
            ("[[]", &["["]),
            ("a*b*c", &["abc", "aXbYc"]),
            ("a**c", &["abc", "aXc", "aXbYc"]),
            ("[a-c-a]", &["a", "b", "-"]),
            ("[--/]", &["-", "/", "."]),
        ];
        for (pattern, wanted) in cases {
            let found: Vec<String> = names
                .iter()
                .map(|name| esc(name))
                .filter(|name| fnmatch(name, &esc(pattern)))
                .collect();
            let wanted: Vec<String> = wanted.iter().map(|name| esc(name)).collect();
            assert_eq!(found, wanted, "{pattern}");
        }
    }
}
