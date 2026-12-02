// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! The `payg-withholding` worksheet for Node.js, through wasm-bindgen. Every
//! export gives what `australian-tax-calculators payg-withholding` gives for the
//! same input, so the npm package's JavaScript holds no calculation or rule.

use australian_tax_calculators::api::{self, Refusal};
use serde_json::{Map, Value, json};
use wasm_bindgen::prelude::wasm_bindgen;

mod mcp;

const USAGE: &str = "usage: payg-withholding [--refusal-json] < input.json
       payg-withholding --earnings AMOUNT --pay-period PERIOD --scale N --year YYYY-YY --scope-confirmed [--refusal-json]
       payg-withholding mcp
";

/// The result for the JSON `input`, or `{"ok": false, "code": "<code>", "message": "<message>"}` for a
/// refusal: the command line's stdout under `--refusal-json`, without its newline.
#[wasm_bindgen(js_name = paygWithholding)]
pub fn payg_withholding(input: &str) -> String {
    match evaluate(input.as_bytes()) {
        Ok(result) => result.to_string(),
        Err(refusal) => refusal_json(&refusal).to_string(),
    }
}

/// Handle one newline-delimited JSON-RPC 2.0 request for `payg-withholding mcp`,
/// returning an empty string for notifications that require no reply.
#[wasm_bindgen(js_name = mcpHandle)]
pub fn mcp_handle(line: &str) -> String {
    mcp::handle(line)
}

/// Whether `cli` reads standard input for `args`: when they give no input flag.
#[wasm_bindgen(js_name = readsStdin)]
pub fn reads_stdin(args: Vec<String>) -> bool {
    matches!(parse(&args), Ok((None, _)))
}

/// `{"code", "stdout", "stderr"}` for the command line run on `args`, with
/// `stdin` read only when `readsStdin(args)` is true, and `newline` line endings
/// (the host's, as the command line writes them).
#[wasm_bindgen]
pub fn cli(args: Vec<String>, stdin: &[u8], newline: &str) -> String {
    let (code, stdout, stderr) = run(&args, stdin);
    let [stdout, stderr] = [stdout, stderr].map(|text| text.replace('\n', newline));
    json!({"code": code, "stdout": stdout, "stderr": stderr}).to_string()
}

fn run(args: &[String], stdin: &[u8]) -> (i32, String, String) {
    let Ok((flags, refusal_as_json)) = parse(args) else {
        return (2, String::new(), USAGE.to_string());
    };
    let result = match flags {
        Some(input) => api::evaluate_payg_withholding(&input),
        None => evaluate(stdin),
    };
    match result {
        Ok(result) => (0, format!("{result}\n"), String::new()),
        Err(refusal) => {
            let out = if refusal_as_json {
                format!("{}\n", refusal_json(&refusal))
            } else {
                String::new()
            };
            (2, out, format!("error: {}\n", refusal.message))
        }
    }
}

/// The input object `args` give (`None` when they give no input flag) and
/// whether a refusal is printed as JSON; `Err` for a flag repeated, unknown or
/// missing its value. Each flag sets the JSON field of its name; `--scale` is a
/// JSON number when it reads as one, as the command line's input has it.
fn parse(args: &[String]) -> Result<(Option<Value>, bool), ()> {
    let mut input = Map::new();
    let mut refusal_as_json = false;
    let mut args = args.iter();
    while let Some(flag) = args.next() {
        let (key, value) = match flag.as_str() {
            "--refusal-json" if !refusal_as_json => {
                refusal_as_json = true;
                continue;
            }
            "--scope-confirmed" => ("scope_confirmed", Value::Bool(true)),
            "--earnings" | "--pay-period" | "--year" | "--scale" => {
                let text = args.next().ok_or(())?;
                let value = match serde_json::from_str::<Value>(text) {
                    Ok(number @ Value::Number(_)) if flag == "--scale" => number,
                    _ => Value::String(text.clone()),
                };
                (&flag[2..], value)
            }
            _ => return Err(()),
        };
        if input.insert(key.replace('-', "_"), value).is_some() {
            return Err(());
        }
    }
    Ok((
        (!input.is_empty()).then_some(Value::Object(input)),
        refusal_as_json,
    ))
}

/// The command line's reading of a JSON input: its size bound, then the JSON,
/// then a repeated key, then the worksheet.
fn evaluate(input: &[u8]) -> Result<Value, Refusal> {
    if input.len() > 8 << 20 {
        return Err(Refusal::new("input.too_large", "JSON input exceeds 8 MiB"));
    }
    let value: Value = serde_json::from_slice(input)
        .map_err(|e| Refusal::new("input.invalid_json", format!("invalid JSON: {e}")))?;
    if let Some(key) = api::repeated_key(input) {
        return Err(Refusal::new(
            "input.invalid_json",
            format!("invalid JSON: duplicate key {key:?}"),
        ));
    }
    api::evaluate_payg_withholding(&value)
}

pub(crate) fn refusal_json(refusal: &Refusal) -> Value {
    json!({"ok": false, "code": refusal.code, "message": refusal.message})
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(text: &str) -> Vec<String> {
        text.split_whitespace().map(String::from).collect()
    }

    const WEEKLY: &str = r#"{"earnings":"1500","pay_period":"weekly","scale":2,"year":"2026-27","scope_confirmed":true}"#;

    #[test]
    fn the_library_call_gives_the_result_or_the_refusal_as_json() {
        let result: Value = serde_json::from_str(&payg_withholding(WEEKLY)).unwrap();
        assert_eq!(
            result,
            api::evaluate_payg_withholding(&serde_json::from_str(WEEKLY).unwrap()).unwrap()
        );
        assert_eq!(
            payg_withholding("[1]"),
            r#"{"ok":false,"code":"input.not_object","message":"input must be a JSON object"}"#
        );
        let init: Value = serde_json::from_str(&mcp_handle(
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize"}"#,
        ))
        .unwrap();
        assert_eq!(init["result"]["serverInfo"]["name"], "payg-withholding");
    }

    #[test]
    fn flags_are_the_input_fields_and_standard_input_is_read_without_them() {
        let flags =
            args("--earnings 1500 --pay-period weekly --scale 2 --year 2026-27 --scope-confirmed");
        assert_eq!(
            parse(&flags),
            Ok((Some(serde_json::from_str(WEEKLY).unwrap()), false))
        );
        assert!(!reads_stdin(flags.clone()));
        assert_eq!(run(&flags, b"ignored"), run(&[], WEEKLY.as_bytes()));
        // A scale that is not a JSON number stays text, for the worksheet to refuse.
        assert_eq!(
            parse(&args("--scale two")),
            Ok((Some(json!({"scale": "two"})), false))
        );
        for given in ["", "--refusal-json"] {
            assert!(reads_stdin(args(given)));
        }
    }

    #[test]
    fn a_repeated_unknown_or_unfinished_flag_prints_the_usage() {
        for given in [
            "--refusal-json --refusal-json",
            "--year 2026-27 --year 2025-26",
            "--gross 1500",
            "--earnings",
        ] {
            assert!(!reads_stdin(args(given)), "{given}");
            assert_eq!(
                run(&args(given), b""),
                (2, String::new(), USAGE.to_string()),
                "{given}"
            );
        }
    }

    #[test]
    fn a_refusal_goes_to_stderr_and_with_refusal_json_also_to_stdout() {
        let unconfirmed = r#"{"earnings":"1500","pay_period":"weekly","scale":2,"year":"2026-27","scope_confirmed":false}"#;
        let message = "error: Establish all stated scope conditions before calculating.\n";
        assert_eq!(
            run(&[], unconfirmed.as_bytes()),
            (2, String::new(), message.to_string())
        );
        let (code, out, err) = run(&args("--refusal-json"), unconfirmed.as_bytes());
        assert_eq!((code, err.as_str()), (2, message));
        assert_eq!(out, format!("{}\n", payg_withholding(unconfirmed)));
        let reply: Value = serde_json::from_str(&cli(vec![], WEEKLY.as_bytes(), "\n")).unwrap();
        assert_eq!(
            reply,
            json!({"code": 0, "stdout": format!("{}\n", payg_withholding(WEEKLY)), "stderr": ""})
        );
    }

    #[test]
    fn the_command_lines_output_takes_the_hosts_line_endings() {
        let reply: Value =
            serde_json::from_str(&cli(args("--refusal-json"), b"[1]", "\r\n")).unwrap();
        assert_eq!(
            reply,
            json!({
                "code": 2,
                "stdout": format!("{}\r\n", payg_withholding("[1]")),
                "stderr": "error: input must be a JSON object\r\n",
            })
        );
    }

    #[test]
    fn input_is_read_as_the_command_line_reads_it() {
        let refused = |input: &[u8]| evaluate(input).unwrap_err();
        assert_eq!(refused(b"{").code, "input.invalid_json");
        let repeated = refused(br#"{"year":"2026-27","year":"2025-26"}"#);
        assert_eq!(repeated.message, r#"invalid JSON: duplicate key "year""#);
        let mut big = vec![b' '; (8 << 20) + 1];
        big[0] = b'0';
        assert_eq!(
            refused(&big),
            Refusal::new("input.too_large", "JSON input exceeds 8 MiB")
        );
        big.pop();
        assert_eq!(refused(&big).code, "input.not_object");
    }
}
