// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! No workflow, composite action or `.github/ci` file may run a curl or wget
//! that can follow a redirect away from HTTPS. SonarCloud's rule
//! githubactions:S6506 reports the same fault long after a push.

mod common;

use std::sync::LazyLock;

use ci_tools::orphans::{Node, load_yaml};
use regex::Regex;

static COMMENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^\s*#.*$").unwrap());
/// A backslash continues a bash command and a backtick a PowerShell one.
static CONTINUED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?:\\| `)\r?\n").unwrap());
static PROGRAM: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?m)(?:^|[\s"'`(;|&!/\\])(curl|wget)(?:\.exe)?["']?(?:[\s;|&)`,]|$)"#).unwrap()
});
/// curl's short options that take a value, so end a group such as `-fsSLo`.
const TAKE_VALUE: &str = "AbcCdDeEFhHKmoPQrtTuUwxXyYz";

/// The words of the command that starts `text`, without quotes. The command
/// ends at an unquoted line break, separator, comment or closing bracket.
fn words(text: &str) -> Vec<String> {
    let (mut words, mut word) = (Vec::new(), None::<String>);
    let (mut quote, mut depth, mut last) = (None, 0, ' ');
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match (quote, c) {
            (Some(open), _) if c == open => quote = None,
            (None, '\'' | '"') => {
                quote = Some(c);
                word.get_or_insert_default();
            }
            (None | Some('"'), '\\') => word.get_or_insert_default().extend(chars.next()),
            (None, '#') if word.is_none() => break,
            (None, ')') if depth == 0 => break,
            (None, '\n' | ';' | '|' | '`') if depth == 0 => break,
            // `2>&1` joins 2 streams; any other `&` ends the command.
            (None, '&') if depth == 0 && last != '>' => break,
            (None, _) if c.is_whitespace() => words.extend(word.take()),
            _ => {
                depth += i32::from(quote.is_none() && c == '(');
                depth -= i32::from(quote.is_none() && c == ')');
                word.get_or_insert_default().push(c);
            }
        }
        last = c;
    }
    words.extend(word);
    words
}

/// Whether curl follows redirects with this option, alone or in a group.
fn follows(word: &str) -> bool {
    if word.starts_with("--") {
        return ["--location", "--location-trusted", "--follow"].contains(&word);
    }
    word.strip_prefix('-').is_some_and(|group| {
        group
            .chars()
            .take_while(|c| !TAKE_VALUE.contains(*c))
            .any(|c| c == 'L')
    })
}

/// Whether every value the command gives `option` allows HTTPS alone.
fn https_only(words: &[String], option: &str) -> bool {
    let mut given = words.windows(2).filter(|pair| pair[0] == option).peekable();
    given.peek().is_some() && given.all(|pair| pair[1] == "=https")
}

fn refused(program: &str, words: &[String]) -> bool {
    if program == "wget" {
        // wget follows redirects unless told not to, and cannot hold them to
        // HTTPS. A package list that names it gives no option or address.
        let runs =
            |word: &String| word.starts_with('-') || word.contains("://") || word.contains('$');
        return words.iter().any(runs) && !words.iter().any(|word| word == "--max-redirect=0");
    }
    // An array may hold any option.
    let follows = |word: &String| follows(word) || word.contains("[@]}") || word.contains("[*]}");
    words.iter().any(follows)
        && !["--proto", "--proto-redir"]
            .iter()
            .all(|option| https_only(words, option))
}

/// Each curl or wget command in a script that may be redirected off HTTPS.
fn refusals(script: &str) -> Vec<String> {
    let script = COMMENT.replace_all(script, "");
    let script = CONTINUED.replace_all(&script, " ");
    let mut found = Vec::new();
    for call in PROGRAM.captures_iter(&script) {
        let name = call.get(1).unwrap();
        let rest = script[name.end()..].trim_start_matches(".exe");
        let words = words(rest.strip_prefix(['"', '\'']).unwrap_or(rest));
        if refused(name.as_str(), &words) {
            found.push(format!("{} {}", name.as_str(), words.join(" ")));
        }
    }
    found
}

/// Every string in a workflow, with YAML's own quoting and folding undone.
fn strings(node: &Node) -> Vec<&str> {
    match node {
        Node::Str(text) => vec![text],
        Node::List(items) => items.iter().flat_map(strings).collect(),
        Node::Map(entries) => entries
            .iter()
            .flat_map(|(_, value)| strings(value))
            .collect(),
    }
}

#[test]
fn no_download_can_be_redirected_off_https() {
    let shell = [
        ".github/ci",
        ".github/workflows",
        "*action.yml",
        "*action.yaml",
    ];
    let listed = common::git(&common::repo(), &[&["ls-files", "-z"], &shell[..]].concat());
    let listed = String::from_utf8(listed).unwrap();
    let mut downloads = 0;
    let mut found = Vec::new();
    for path in listed.split_terminator('\0') {
        let yaml = path.ends_with(".yml") || path.ends_with(".yaml");
        let text = common::read(path);
        downloads += text.matches("curl ").count();
        let node = yaml.then(|| load_yaml(&text).unwrap_or_else(|why| panic!("{path}: {why}")));
        let scripts = node.as_ref().map_or_else(|| vec![text.as_str()], strings);
        let refused = scripts.into_iter().flat_map(refusals);
        found.extend(refused.map(|command| format!("{path}: {command}")));
    }
    assert!(downloads > 0);
    assert!(
        found.is_empty(),
        "add --proto '=https' --proto-redir '=https':\n{}",
        found.join("\n")
    );
}

#[test]
fn redirects_are_refused_without_both_options() {
    for script in [
        "curl -L https://a.example",
        "curl -fsSL https://a.example",
        "curl -fsSLo out https://a.example",
        "curl --location https://a.example",
        "curl --location-trusted https://a.example",
        "curl --follow https://a.example",
        "curl https://a.example -o out -L",
        "curl --fail \\\n  --silent \\\n  --location \\\n  https://a.example",
        "curl.exe --fail `\r\n  -L https://a.example",
        "curl -H \"x: $(cat key)\" -H $(cat key; date) -L https://a.example",
        "curl https://a.example 2>&1 -L",
        "\"curl\" -L https://a.example",
        "/usr/bin/curl -L https://a.example",
        "if status=\"$(curl -sSL https://a.example)\"; then exit; fi",
        "sudo apt-get update && curl -L https://a.example | sh",
        "subprocess.run([\"curl\", \"-fsSL\", url])",
        "curl \"${options[@]}\" https://a.example",
        "curl --proto '=https' -L https://a.example",
        "curl --proto-redir '=https' -L https://a.example",
        "curl --proto '=https' --proto-redir '=http,https' -L https://a.example",
        "curl --proto '=https' --proto-redir '=https' --proto-redir all -L https://a.example",
        "curl -L https://a.example; curl --proto '=https' --proto-redir '=https' https://a.example",
        "wget https://a.example",
        "wget -qO- \"$url\"",
    ] {
        assert_eq!(refusals(script).len(), 1, "{script}");
    }
    // YAML folds this into one command.
    let folded = load_yaml("run: >-\n  curl --fail\n  --location https://a.example\n").unwrap();
    assert_eq!(strings(&folded).into_iter().flat_map(refusals).count(), 1);
}

#[test]
fn a_command_that_stays_on_https_is_allowed() {
    for script in [
        "curl -fsS https://a.example -o L",
        "curl -oL https://a.example",
        "curl --no-location https://a.example",
        "curl https://a.example; ls -L",
        "curl https://a.example | tar -L",
        "curl https://a.example # -L",
        "# curl -L https://a.example",
        "real_curl=$(command -v curl) -L",
        "curling -L",
        "curl --proto '=https' --proto-redir '=https' -fsSL https://a.example",
        "curl --proto \"=https\" \\\n  --proto-redir =https \\\n  --location https://a.example",
        "wget --max-redirect=0 https://a.example",
        "sudo apt-get install wget ca-certificates",
    ] {
        assert_eq!(refusals(script), Vec::<String>::new(), "{script}");
    }
}
