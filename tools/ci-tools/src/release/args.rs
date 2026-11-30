// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! The command line, read as Python's argparse read it.

pub(super) const USAGE: &str =
    "usage: ci-tools release [-h] [--dry-run] components [components ...]";
pub(super) const HELP: &str = "\
usage: ci-tools release [-h] [--dry-run] components [components ...]

Release components one at a time from the current `main` commit.

positional arguments:
  components

options:
  -h, --help  show this help message and exit
  --dry-run
";

pub(super) enum Parsed {
    Help,
    Release(Vec<String>, bool),
}

enum Token {
    Operand,
    /// The first `--`: what follows is positional.
    Dashes,
    DryRun {
        explicit: bool,
    },
    /// `-h`, `--help` or an abbreviation; argparse refused some forms with more after them.
    Help {
        valid: bool,
    },
    /// `--=…`, which could be either long option.
    Ambiguous,
    Unknown,
}

/// argparse's reading of `components` (one or more) and `--dry-run`, with its
/// abbreviations, `--`, `=` forms and the order in which it reported errors.
pub(super) fn parse(args: &[String]) -> Result<Parsed, String> {
    let tokens = classify(args);
    let (mut components, mut extras, mut dry_run) = (None, Vec::new(), false);
    let mut index = 0;
    while index < args.len() {
        match tokens[index] {
            Token::Help { valid: true } => return Ok(Parsed::Help),
            Token::Help { valid: false } | Token::DryRun { explicit: true } => {
                return Err(format!("{}: ignored explicit argument", args[index]));
            }
            Token::Ambiguous => {
                return Err(format!(
                    "ambiguous option: {} could match --help, --dry-run",
                    args[index]
                ));
            }
            Token::DryRun { explicit: false } => dry_run = true,
            Token::Unknown => extras.push(args[index].as_str()),
            Token::Operand | Token::Dashes => {
                index = operands(args, &tokens, index, &mut components, &mut extras);
                continue;
            }
        }
        index += 1;
    }
    let components = components.ok_or("the following arguments are required: components")?;
    if !extras.is_empty() {
        return Err(format!("unrecognized arguments: {}", extras.join(" ")));
    }
    Ok(Parsed::Release(components, dry_run))
}

fn classify(args: &[String]) -> Vec<Token> {
    let mut dashes = false;
    args.iter()
        .map(|arg| {
            if dashes {
                Token::Operand
            } else if arg == "--" {
                dashes = true;
                Token::Dashes
            } else {
                token(arg)
            }
        })
        .collect()
}

/// Takes the run of operands from `index`: the first run holding one is the
/// components, a later run is extra. Returns where the run ends.
fn operands<'a>(
    args: &'a [String],
    tokens: &[Token],
    index: usize,
    components: &mut Option<Vec<String>>,
    extras: &mut Vec<&'a str>,
) -> usize {
    let end = (index..args.len())
        .find(|&at| !matches!(tokens[at], Token::Operand | Token::Dashes))
        .unwrap_or(args.len());
    let run = index..end;
    if components.is_none() && run.clone().any(|at| matches!(tokens[at], Token::Operand)) {
        *components = Some(
            run.filter(|&at| !matches!(tokens[at], Token::Dashes))
                .map(|at| args[at].clone())
                .collect(),
        );
    } else {
        extras.extend(args[run].iter().map(String::as_str));
    }
    end
}

fn token(arg: &str) -> Token {
    if !arg.starts_with('-') || arg == "-" {
        return Token::Operand;
    }
    if !arg.starts_with("--") {
        // argparse read `-hh`, `-hx` and `-h x` as help (the rest as more short
        // options, ignored once help runs) and refused `-h=x` and `-h-x`.
        return match arg.strip_prefix("-h") {
            Some(rest) => Token::Help {
                valid: !rest.trim_start_matches('h').starts_with(['=', '-']),
            },
            None if looks_negative(arg) || arg.contains(' ') => Token::Operand,
            None => Token::Unknown,
        };
    }
    let (name, explicit) = match arg.split_once('=') {
        Some((name, _)) => (name, true),
        None => (arg, false),
    };
    let matches: Vec<&str> = ["--dry-run", "--help"]
        .into_iter()
        .filter(|option| option.starts_with(name))
        .collect();
    match matches[..] {
        [_, _] => Token::Ambiguous,
        ["--dry-run"] => Token::DryRun { explicit },
        [_] => Token::Help { valid: !explicit },
        _ if arg.contains(' ') => Token::Operand,
        _ => Token::Unknown,
    }
}

/// argparse's `-\.?\d` at the start: a negative number is a positional
/// argument. `\d` is a Unicode decimal digit there; here any numeric character.
fn looks_negative(arg: &str) -> bool {
    let number = &arg[1..];
    let number = number.strip_prefix('.').unwrap_or(number);
    number.chars().next().is_some_and(char::is_numeric)
}
