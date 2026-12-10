// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Stdio JSON-RPC 2.0 MCP server for `payg-withholding`.

use australian_tax_calculators::api;
use serde_json::{Map, Value, json};

const TOOL_NAME: &str = "payg_withholding";
const SUPPORTED_PROTOCOL_VERSIONS: [&str; 4] =
    ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
const SERVER_INSTRUCTIONS: &str = "Bounded ATO Schedule 1 PAYG withholding calculator \
(payg_withholding) for regular weekly, fortnightly, monthly or quarterly payments of salary or \
wages in 2024-25, 2025-26 or 2026-27. Supply decimal money amounts as strings and set \
scope_confirmed to true after establishing the operator scope conditions.";

/// Handle one newline-delimited JSON-RPC 2.0 message, returning an empty string
/// for notifications that require no reply.
pub(crate) fn handle(line: &str) -> String {
    if line.len() > 8 << 20 {
        return rpc_error(Value::Null, -32600, "JSON-RPC message exceeds 8 MiB");
    }
    let Ok(msg) = serde_json::from_str::<Value>(line) else {
        return rpc_error(Value::Null, -32700, "Parse error");
    };
    if let Some(key) = api::repeated_key(line.as_bytes()) {
        return rpc_error(
            Value::Null,
            -32700,
            &format!("invalid JSON: duplicate key {key:?}"),
        );
    }
    let Some(req) = msg.as_object() else {
        return rpc_error(Value::Null, -32600, "Invalid Request");
    };
    let id = match req.get("id") {
        None => None,
        Some(v @ (Value::String(_) | Value::Number(_) | Value::Null)) => Some(v.clone()),
        Some(_) => return rpc_error(Value::Null, -32600, "Invalid Request"),
    };
    let is_v2 = req.get("jsonrpc").and_then(Value::as_str) == Some("2.0");
    let Some(method) = req.get("method").and_then(Value::as_str).filter(|_| is_v2) else {
        return rpc_error(id.unwrap_or(Value::Null), -32600, "Invalid Request");
    };
    let Some(id) = id else {
        return String::new();
    };
    let params = req.get("params");
    match dispatch(method, params) {
        Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }).to_string(),
        Err((code, message)) => rpc_error(id, code, &message),
    }
}

fn dispatch(method: &str, params: Option<&Value>) -> Result<Value, (i64, String)> {
    match method {
        "initialize" => Ok(initialize_result(optional_object_params(params)?)),
        "ping" => {
            optional_object_params(params)?;
            Ok(json!({}))
        }
        "tools/list" => {
            optional_object_params(params)?;
            Ok(tools_list_result())
        }
        "tools/call" => call_tool(params),
        _ => Err((-32601, format!("method not found: {method}"))),
    }
}

fn optional_object_params(
    params: Option<&Value>,
) -> Result<Option<&Map<String, Value>>, (i64, String)> {
    match params {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Object(obj)) => Ok(Some(obj)),
        Some(_) => Err((-32602, "params must be an object".into())),
    }
}

fn initialize_result(params: Option<&Map<String, Value>>) -> Value {
    let requested = params
        .and_then(|p| p.get("protocolVersion"))
        .and_then(Value::as_str);
    let version = requested
        .filter(|v| SUPPORTED_PROTOCOL_VERSIONS.contains(v))
        .unwrap_or(SUPPORTED_PROTOCOL_VERSIONS[0]);
    json!({
        "protocolVersion": version,
        "capabilities": { "tools": { "listChanged": false } },
        "serverInfo": {
            "name": "payg-withholding",
            "title": "Australian PAYG Withholding (Schedule 1)",
            "version": env!("CARGO_PKG_VERSION"),
        },
        "instructions": SERVER_INSTRUCTIONS,
    })
}

fn tools_list_result() -> Value {
    json!({
        "tools": [{
            "name": TOOL_NAME,
            "title": "Calculate Australian PAYG withholding (Schedule 1)",
            "description": "Compute Australian PAYG withholding under ATO Schedule 1 (NAT 1004) for regular weekly, fortnightly, monthly or quarterly payments of salary or wages (2024-25, 2025-26 or 2026-27). Provide decimal money amounts as strings and set scope_confirmed to true after establishing the operator scope conditions.",
            "annotations": {
                "readOnlyHint": true,
                "destructiveHint": false,
                "idempotentHint": true,
                "openWorldHint": false,
            },
            "inputSchema": tool_input_schema(),
            "outputSchema": tool_output_schema(),
        }]
    })
}

fn tool_input_schema() -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["earnings", "pay_period", "scale", "year", "scope_confirmed"],
        "properties": tool_properties(),
    })
}

fn tool_properties() -> Value {
    json!({
        "earnings": {
            "type": "string",
            "description": "Gross earnings and allowances subject to withholding for the pay period, as an AUD decimal string (at most 2 decimal places)."
        },
        "pay_period": {
            "type": "string",
            "enum": ["weekly", "fortnightly", "monthly", "quarterly"],
            "description": "Regular payment frequency."
        },
        "scale": {
            "type": "integer",
            "enum": [1, 2, 3, 4, 5, 6],
            "description": "ATO Schedule 1 withholding scale from the payee's declarations (1, 2, 3, 5 or 6 with TFN; 4 with no TFN quoted, which also requires foreign_resident)."
        },
        "year": {
            "type": "string",
            "enum": ["2024-25", "2025-26", "2026-27"],
            "description": "Australian income year in which the payment is made."
        },
        "scope_confirmed": {
            "type": "boolean",
            "description": "True after the operator has established all stated Schedule 1 scope conditions."
        },
        "foreign_resident": {
            "type": "boolean",
            "description": "Scale 4 only (required when scale is 4): true for a foreign resident payee, false for an Australian resident."
        },
        "tax_offsets": {
            "type": "string",
            "description": "Scales 2, 5 and 6 only: yearly total tax offsets claimed on a Withholding declaration, as an AUD decimal string."
        },
        "medicare_adjustment_children": {
            "type": "integer",
            "minimum": 0,
            "description": "Scales 2 and 6 only: dependent children claimed on a Medicare levy variation declaration, or 0 for a spouse and no children."
        },
        "extra_pay_withholding": {
            "type": "boolean",
            "description": "Weekly and fortnightly pays only: true when the year has 53 weekly or 27 fortnightly pays and the payee asked for the additional amount."
        }
    })
}

fn tool_output_schema() -> Value {
    json!({
        "type": "object",
        "oneOf": [
            {
                "type": "object",
                "additionalProperties": false,
                "required": [
                    "ok",
                    "engine",
                    "engine_version",
                    "calculation",
                    "period",
                    "amounts",
                    "rates",
                    "scope",
                    "sources",
                    "source_checked",
                    "warnings",
                ],
                "properties": {
                    "ok": { "const": true },
                    "engine": { "const": "australian-tax-calculators" },
                    "engine_version": { "type": "string" },
                    "calculation": { "const": "payg_withholding" },
                    "period": { "type": "string" },
                    "amounts": {
                        "type": "object",
                        "additionalProperties": { "type": "string" },
                        "description": "Computed AUD decimal string amounts (rounded to 2 decimal places)."
                    },
                    "rates": {
                        "type": "object",
                        "additionalProperties": { "type": "string" },
                        "description": "Schedule 1 coefficients and scale parameters applied."
                    },
                    "scope": { "type": "string" },
                    "sources": {
                        "type": "array",
                        "items": { "type": "string" }
                    },
                    "source_checked": { "type": "string", "format": "date" },
                    "warnings": {
                        "type": "array",
                        "items": { "type": "string" }
                    }
                }
            },
            {
                "type": "object",
                "additionalProperties": false,
                "required": ["ok", "code", "message"],
                "properties": {
                    "ok": { "const": false },
                    "code": { "type": "string" },
                    "message": { "type": "string" }
                }
            }
        ]
    })
}

fn call_tool(params: Option<&Value>) -> Result<Value, (i64, String)> {
    let Some(params) = params.and_then(Value::as_object) else {
        return Err((-32602, "params must be an object".into()));
    };
    let Some(name) = params.get("name").and_then(Value::as_str) else {
        return Err((-32602, "params.name must be a string".into()));
    };
    if name != TOOL_NAME {
        return Err((-32602, format!("unknown tool: {name}")));
    }
    let empty = Value::Object(Map::new());
    let arguments = params.get("arguments").unwrap_or(&empty);
    let (body, is_error) = match api::evaluate_payg_withholding(arguments) {
        Ok(result) => (result, false),
        Err(refusal) => (crate::refusal_json(&refusal), true),
    };
    Ok(json!({
        "content": [{ "type": "text", "text": body.to_string() }],
        "structuredContent": body,
        "isError": is_error,
    }))
}

fn rpc_error(id: Value, code: i64, message: &str) -> String {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": { "code": code, "message": message },
    })
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::handle;
    use serde_json::{Value, json};

    fn parse(raw: &str) -> Value {
        serde_json::from_str(raw).expect("valid JSON-RPC reply")
    }

    #[test]
    fn parses_valid_initialize_ping_and_notification() {
        let init = parse(&handle(
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05"}}"#,
        ));
        assert_eq!(init["result"]["protocolVersion"], "2024-11-05");
        assert_eq!(init["result"]["serverInfo"]["name"], "payg-withholding");

        let fallback = parse(&handle(
            r#"{"jsonrpc":"2.0","id":"a","method":"initialize","params":{"protocolVersion":"1999-01-01"}}"#,
        ));
        assert_eq!(fallback["result"]["protocolVersion"], "2025-11-25");

        assert_eq!(
            handle(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#),
            ""
        );
        let null_params_init = parse(&handle(
            r#"{"jsonrpc":"2.0","id":null,"method":"initialize","params":null}"#,
        ));
        assert_eq!(null_params_init["id"], Value::Null);
        assert_eq!(null_params_init["result"]["protocolVersion"], "2025-11-25");
        assert_eq!(
            parse(&handle(
                r#"{"jsonrpc":"2.0","id":2,"method":"ping","params":null}"#
            ))["result"],
            json!({})
        );
        assert_eq!(
            parse(&handle(
                r#"{"jsonrpc":"2.0","id":3,"method":"tools/list","params":{}}"#
            ))["result"]["tools"][0]["name"],
            "payg_withholding"
        );
    }

    #[test]
    fn lists_and_calls_payg_withholding_and_reports_refusals() {
        let list = parse(&handle(r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#));
        assert_eq!(list["result"]["tools"][0]["name"], "payg_withholding");

        let ok = parse(&handle(
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"payg_withholding","arguments":{"earnings":"1500.00","pay_period":"weekly","scale":2,"year":"2026-27","scope_confirmed":true}}}"#,
        ));
        assert_eq!(ok["result"]["isError"], false);
        assert_eq!(ok["result"]["structuredContent"]["ok"], true);
        let text_json: Value =
            serde_json::from_str(ok["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
        assert_eq!(text_json, ok["result"]["structuredContent"]);

        let refused = parse(&handle(
            r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"payg_withholding"}}"#,
        ));
        assert_eq!(refused["result"]["isError"], true);
        assert_eq!(refused["result"]["structuredContent"]["ok"], false);
        assert_eq!(
            refused["result"]["structuredContent"]["code"],
            "input.missing_field"
        );
    }

    fn matches_variant(schema: &Value, payload: &Value) -> bool {
        let obj = payload.as_object().unwrap();
        let props = schema["properties"].as_object().unwrap();
        let required = schema["required"].as_array().unwrap();
        required
            .iter()
            .all(|k| obj.contains_key(k.as_str().unwrap()))
            && obj.keys().all(|k| props.contains_key(k))
            && obj.iter().all(|(key, value)| {
                let prop = &props[key];
                if let Some(expected) = prop.get("const") {
                    value == expected
                } else {
                    match prop["type"].as_str().unwrap() {
                        "string" => value.is_string(),
                        "array" => value
                            .as_array()
                            .is_some_and(|items| items.iter().all(Value::is_string)),
                        _ => value
                            .as_object()
                            .is_some_and(|map| map.values().all(Value::is_string)),
                    }
                }
            })
    }

    #[test]
    fn output_schema_covers_success_and_refusal_results() {
        let list = parse(&handle(r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#));
        let tool = &list["result"]["tools"][0];
        let variants = tool["outputSchema"]["oneOf"].as_array().unwrap();
        assert_eq!(variants.len(), 2);
        let (success_schema, refusal_schema) = (&variants[0], &variants[1]);

        for args in [
            json!({"earnings":"1500.00","pay_period":"weekly","scale":2,"year":"2026-27","scope_confirmed":true}),
            json!({"earnings":"1500.00","pay_period":"weekly","scale":2,"year":"2026-27","scope_confirmed":true,"tax_offsets":"500.00","medicare_adjustment_children":1,"extra_pay_withholding":true}),
            json!({"earnings":"1500.00","pay_period":"weekly","scale":4,"year":"2026-27","scope_confirmed":true,"foreign_resident":false}),
        ] {
            let direct = australian_tax_calculators::api::evaluate_payg_withholding(&args).unwrap();
            let req = json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"payg_withholding","arguments":args}});
            let reply = parse(&handle(&req.to_string()));
            assert_eq!(reply["result"]["isError"], false);
            let sc = &reply["result"]["structuredContent"];
            assert_eq!(sc, &direct);
            assert!(matches_variant(success_schema, sc), "success failed: {sc}");
            assert!(!matches_variant(refusal_schema, sc));
        }

        let refused = parse(&handle(
            r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"payg_withholding","arguments":{"earnings":"1500.00","pay_period":"daily","scale":2,"year":"2026-27","scope_confirmed":true}}}"#,
        ));
        assert_eq!(refused["result"]["isError"], true);
        let sc = &refused["result"]["structuredContent"];
        assert!(matches_variant(refusal_schema, sc), "refusal failed: {sc}");
        assert!(!matches_variant(success_schema, sc));
    }

    #[test]
    fn rejects_invalid_jsonrpc_messages_and_tool_params() {
        assert_eq!(parse(&handle("{"))["error"]["code"], -32700);
        let big = " ".repeat((8 << 20) + 1);
        assert_eq!(parse(&handle(&big))["error"]["code"], -32600);
        assert_eq!(
            parse(&handle(
                r#"{"jsonrpc":"2.0","id":1,"method":"ping","method":"tools/list"}"#
            ))["error"]["code"],
            -32700
        );
        assert_eq!(parse(&handle("[]"))["error"]["code"], -32600);
        assert_eq!(
            parse(&handle(r#"{"jsonrpc":"2.0","id":[],"method":"ping"}"#))["error"]["code"],
            -32600
        );
        assert_eq!(
            parse(&handle(r#"{"jsonrpc":"1.0","id":1,"method":"ping"}"#))["error"]["code"],
            -32600
        );
        assert_eq!(
            parse(&handle(r#"{"jsonrpc":"2.0","id":1,"method":"nope"}"#))["error"]["code"],
            -32601
        );
        for method in ["initialize", "ping", "tools/list"] {
            for bad in ["[]", "123", r#""text""#, "true"] {
                let req =
                    format!(r#"{{"jsonrpc":"2.0","id":1,"method":"{method}","params":{bad}}}"#);
                assert_eq!(parse(&handle(&req))["error"]["code"], -32602, "{req}");
            }
        }
        assert_eq!(
            parse(&handle(r#"{"jsonrpc":"2.0","id":1,"method":"tools/call"}"#))["error"]["code"],
            -32602
        );
        assert_eq!(
            parse(&handle(
                r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{}}"#
            ))["error"]["code"],
            -32602
        );
        assert_eq!(
            parse(&handle(
                r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"other"}}"#
            ))["error"]["code"],
            -32602
        );
    }
}
