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
/// `$(command -v curl)`, unless assigned, runs the program it finds.
static LOOKUP: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?m)(^|[\s;|&(])"?(?:\$\(|`)(?:which|command -v|type -P) (curl|wget)(?:\)|`)"?"#)
        .unwrap()
});
/// The start of a command that installs or finds the program, not runs it.
static PACKAGES: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\b(?:install|add|which|command -v)[\s\x22']").unwrap());
/// curl's short options that take a value, so end a group such as `-fsSLo`.
const TAKE_VALUE: &str = "AbcCdDeEFhHKmoPQrtTuUwxXyYz";

/// The words of a command, without quotes, and whether an unquoted variable,
/// substitution or PowerShell splat, or an array, may add any option to them.
struct Command {
    words: Vec<String>,
    open: bool,
}

/// The command that starts `text`. It ends at an unquoted line break,
/// separator, comment or closing bracket.
fn command(text: &str) -> Command {
    let (mut words, mut word, mut open) = (Vec::new(), None::<String>, false);
    let (mut quote, mut depth, mut last) = (None, 0, '\0');
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        open |= quote.is_none()
            && word.is_none()
            && (matches!(c, '$' | '@') || (c == '`' && last.is_whitespace()));
        match (quote, c) {
            (Some(end), _) if c == end => quote = None,
            (None, '\'' | '"') => {
                quote = Some(c);
                word.get_or_insert_default();
            }
            (None | Some('"'), '\\') => word.get_or_insert_default().extend(chars.next()),
            (None, '#') if word.is_none() => break,
            (None, ')') if depth == 0 => break,
            (None, '|') if depth == 0 && last != '>' => break,
            (None, '\n' | ';' | '`') if depth == 0 => break,
            // `2>&1` and `&>` redirect output; any other `&` ends the command.
            (None, '&')
                if depth == 0 && !matches!(last, '<' | '>') && chars.peek() != Some(&'>') =>
            {
                break;
            }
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
    // Quoting keeps a variable to 1 word but not an array.
    let array = |word: &String| {
        ["$@", "${@", "[@]", "[*]"]
            .iter()
            .any(|form| word.contains(form))
    };
    open |= words.iter().any(array);
    Command { words, open }
}

/// Whether curl follows redirects with this option, alone or in a group, or
/// may because a file or a variable holds more options. curl 8.5.0 accepts a
/// unique start of a long option.
fn follows(word: &str) -> bool {
    if word.starts_with("--") {
        return word == "--location"
            || ["--location-t", "--fol", "--conf", "--$"]
                .iter()
                .any(|start| word.starts_with(start));
    }
    word.strip_prefix('-').is_some_and(|group| {
        group
            .chars()
            .find(|c| "LK$".contains(*c) || TAKE_VALUE.contains(*c))
            .is_some_and(|c| "LK$".contains(c))
    })
}

/// Whether the command gives the option that `given` accepts, and only as HTTPS.
fn https_only(words: &[String], given: impl Fn(&str) -> bool) -> bool {
    let mut values = words.windows(2).filter(|pair| given(&pair[0])).peekable();
    values.peek().is_some() && values.all(|pair| pair[1] == "=https")
}

/// Whether wget may follow a redirect: it does unless told not to, cannot hold
/// one to HTTPS and obeys the last limit it reads, in any of these forms.
fn wget_refused(before: &str, Command { words, open }: &Command) -> bool {
    if PACKAGES.is_match(before) || (words.is_empty() && !before.contains("xargs")) {
        return false;
    }
    let limits = |word: &&String| {
        word.starts_with("--ma")
            || word
                .to_lowercase()
                .replace(['-', '_'], "")
                .contains("maxredirect")
    };
    let mut limits = words.iter().filter(limits).peekable();
    *open || limits.peek().is_none() || limits.any(|word| word != "--max-redirect=0")
}

fn curl_refused(Command { words, open }: &Command) -> bool {
    // `--next` drops the options before it.
    words
        .split(|word| word == "--next" || word == "-:")
        .any(|words| {
            (*open || words.iter().any(|word| follows(word)))
                && !(https_only(words, |word| word == "--proto")
                    && https_only(words, |word| word.starts_with("--proto-r")))
        })
}

/// Each curl or wget command in a script that may be redirected off HTTPS.
fn refusals(script: &str) -> Vec<String> {
    let script = COMMENT.replace_all(script, "");
    let script = CONTINUED.replace_all(&script, " ");
    let script = LOOKUP.replace_all(&script, "$1$2");
    let (mut found, mut at) = (Vec::new(), 0);
    while let Some(call) = PROGRAM.captures_at(&script, at) {
        let name = call.get(1).unwrap();
        at = name.end();
        let rest = script[at..].trim_start_matches(".exe");
        let command = command(rest.strip_prefix(['"', '\'']).unwrap_or(rest));
        let before = &script[..name.start()];
        let before = before.rsplit(['\n', ';', '|', '&', '(', '`']).next();
        let refused = match name.as_str() {
            "wget" => wget_refused(before.unwrap_or_default(), &command),
            _ => curl_refused(&command),
        };
        if refused {
            found.push(format!("{} {}", name.as_str(), command.words.join(" ")));
        }
    }
    found
}

/// Every string in a workflow but its names and descriptions, which run
/// nothing, with YAML's own quoting and folding undone.
fn strings(node: &Node) -> Vec<&str> {
    match node {
        Node::Str(text) => vec![text],
        Node::List(items) => items.iter().flat_map(strings).collect(),
        Node::Map(entries) => entries
            .iter()
            .filter(|(key, _)| key != "name" && key != "description")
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

const REFUSED: &[&str] = &[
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
    "curl $opts https://a.example",
    "curl ${CURL_OPTS} https://a.example",
    "curl -fsS$more https://a.example",
    "curl $(cat opts) https://a.example",
    "curl `cat opts` https://a.example",
    "curl.exe @opts https://a.example",
    "curl \"$@\" https://a.example",
    "curl \"${@:2}\" https://a.example",
    "curl -K cfg https://a.example",
    "curl -sK cfg https://a.example",
    "curl --config cfg https://a.example",
    "curl --location-t https://a.example",
    "curl https://a.example &> out -L",
    "curl https://a.example &>> out -L",
    "curl https://a.example >| out -L",
    "$(which curl) -L https://a.example",
    "\"$(command -v curl)\" -L https://a.example",
    "`which curl` -L https://a.example",
    "curl --proto '=https' --proto-redir '=https' --proto-red all -L https://a.example",
    "curl --proto '=https' --proto-redir '=https' https://a.example --next -L https://b.example",
    "wget https://a.example",
    "wget a.example/file",
    "which curl;wget a.example",
    "sudo apt-get install -y wget && wget a.example",
    "sed 's/^/https:/' list | xargs wget",
    "wget --max-redirect=0 --max-redirect=5 https://a.example",
    "wget --max-redirect=0 --max-r 5 https://a.example",
    "wget --max-redirect=0 -e max_redirect=5 https://a.example",
    "wget --max-redirect=0 $opts https://a.example",
    "wget -qO- \"$url\"",
];

#[test]
fn redirects_are_refused_without_both_options() {
    for script in REFUSED {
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
        "curl \"$url\" -o \"$out\"",
        "curl https://a.example &> out; ls -L",
        "curl https://a.example & ls -L",
        "curl --proto '=https' --proto-redir '=https' \"$@\"",
        "wget --max-redirect=0 https://a.example",
        "wget --max-redirect=0 \"$url\"",
        "sudo apt-get install wget ca-certificates",
        "if ! command -v wget > /dev/null; then exit 1; fi",
    ] {
        assert_eq!(refusals(script), Vec::<String>::new(), "{script}");
    }
    let named = load_yaml("name: Fetch it with wget first\nrun: ls\n").unwrap();
    assert_eq!(strings(&named).into_iter().flat_map(refusals).count(), 0);
}
