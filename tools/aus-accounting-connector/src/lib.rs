// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Stateless Streamable HTTP for the native server's 14 hosted tools. Everything
//! but the Workers glue in `worker.rs` is plain Rust, tested natively.

mod hosted;
pub mod http_api;

use aus_accounting_mcp_core::contracts;
use base64::Engine;
use serde_json::{Value, json};

pub const PATH: &str = "/mcp";
/// Served instead of `PATH` only when the test Worker's `MCP_PATH` var names it.
pub const TEST_PATH: &str = "/mcp-test";
pub const BODY_LIMIT: usize = 16 * 1024;
/// UTF-8 bytes including the JSON-RPC envelope, text and structured results.
/// Keep even an all-ASCII reply below 150,000 characters.
pub const REPLY_LIMIT: usize = 144 * 1024;
pub const RELEASE: &str = concat!("aus-accounting-connector/v", env!("CARGO_PKG_VERSION"));
pub const COMMIT: &str = env!("CONNECTOR_COMMIT");
/// The first day every tool call is refused (build.rs).
pub const SERVE_UNTIL: &str = env!("CONNECTOR_SERVE_UNTIL");
/// The first day `calc_payday_super_deadline` is refused (build.rs).
pub const GIC_UNTIL: &str = env!("CONNECTOR_GIC_UNTIL");
pub const MODERN: &str = "2026-07-28";
const LEGACY: [&str; 2] = ["2025-11-25", "2025-06-18"];
const VERSION_KEY: &str = "io.modelcontextprotocol/protocolVersion";
const CAPABILITIES_KEY: &str = "io.modelcontextprotocol/clientCapabilities";
pub(crate) const ORIGINS: [&str; 4] = [
    "https://claude.ai",
    "https://claude.com",
    "https://chatgpt.com",
    "https://duguid.com.au",
];
pub(crate) const LOCAL: &str =
    "https://github.com/ryanduguid/australian-accounting/tree/main/apps/aus-accounting-mcp";
const TTL_MS: u64 = 3_600_000;

#[derive(Debug)]
pub struct Reply {
    pub status: u16,
    pub headers: Vec<(&'static str, String)>,
    pub body: Option<String>,
    usage: Option<(&'static str, bool)>,
}

impl Reply {
    pub(crate) fn new(status: u16, body: Option<String>) -> Self {
        let mut headers = vec![
            ("cache-control", "no-store".to_owned()),
            ("x-content-type-options", "nosniff".to_owned()),
            ("vary", "Origin".to_owned()),
            ("x-connector-release", release()),
        ];
        if body.is_some() {
            headers.push(("content-type", "application/json".to_owned()));
        }
        Self {
            status,
            headers,
            body,
            usage: None,
        }
    }
    pub(crate) fn json(status: u16, value: &Value) -> Self {
        Self::json_for(status, value, None)
    }

    fn json_for(status: u16, value: &Value, tool: Option<&str>) -> Self {
        let body = value.to_string();
        let fits = body.len() <= REPLY_LIMIT;
        let mut reply = if fits {
            Self::new(status, Some(body))
        } else {
            Self::oversized(value)
        };
        // Only use the catalogue's static label. No request or result crosses into analytics.
        if let Some(name) = tool
            .and_then(contracts::tool)
            .and_then(|t| t["name"].as_str())
        {
            let success = fits
                && status == 200
                && if value["jsonrpc"] == "2.0" {
                    value["result"]["isError"] == false
                        && value["result"]["structuredContent"]["ok"] != false
                } else {
                    value["ok"] != false
                };
            reply.usage = Some((name, success));
        }
        reply
    }

    fn oversized(value: &Value) -> Self {
        // Never cut a calculation, caveat or source in half. Echo the request ID
        // only if it fits the same bound imposed on incoming requests.
        let message = "Result exceeds 144 KiB. Request a smaller result.";
        if value["jsonrpc"] == "2.0" {
            let id = value
                .get("id")
                .filter(|id| id.to_string().len() <= BODY_LIMIT);
            let error = json!({"jsonrpc":"2.0","id":id,"error":{"code":-32000,"message":message}});
            Self::new(200, Some(error.to_string()))
        } else {
            Self::new(422, Some(json!({"ok":false,"error":message}).to_string()))
        }
    }
    fn error(status: u16, id: &Value, code: i64, message: &str, data: Option<Value>) -> Self {
        let mut error = json!({"code":code,"message":message});
        if let Some(data) = data {
            error["data"] = data;
        }
        Self::json(status, &json!({"jsonrpc":"2.0","id":id,"error":error}))
    }
    pub(crate) fn header(mut self, name: &'static str, value: &str) -> Self {
        self.headers.push((name, value.to_owned()));
        self
    }
}

/// The UTC date of a Unix time in milliseconds, as YYYY-MM-DD.
pub fn today(millis: u64) -> String {
    let instant = jiff::Timestamp::from_millisecond(millis as i64)
        .expect("the platform clock is a valid time");
    jiff::tz::TimeZone::UTC
        .to_datetime(instant)
        .strftime("%Y-%m-%d")
        .to_string()
}

pub fn release() -> String {
    format!("{RELEASE}; commit={COMMIT}; serve-until={SERVE_UNTIL}")
}

fn server_info() -> Value {
    json!({"name":"aus-accounting-connector","title":"Aus Accounting MCP hosted calculators",
        "version":format!("{}+{COMMIT}", env!("CARGO_PKG_VERSION"))})
}

/// The `_meta` of every 2026-07-28 result, which names the server producing it.
fn meta() -> Value {
    json!({"io.modelcontextprotocol/serverInfo":server_info()})
}

/// The `fields` of `value` that it has, in that order.
fn ordered(value: &Value, fields: &[&str]) -> Value {
    let present = fields
        .iter()
        .filter_map(|field| Some(((*field).to_owned(), value.get(*field)?.clone())));
    Value::Object(present.collect())
}

/// The catalogue's tools, each with its fields in the order the native server
/// serialises them.
pub(crate) fn tools() -> Value {
    const TOOL: [&str; 6] = [
        "name",
        "title",
        "description",
        "inputSchema",
        "outputSchema",
        "annotations",
    ];
    const ANNOTATIONS: [&str; 5] = [
        "title",
        "readOnlyHint",
        "destructiveHint",
        "idempotentHint",
        "openWorldHint",
    ];
    let catalogue = contracts::CATALOGUE["tools"]
        .as_array()
        .into_iter()
        .flatten();
    catalogue
        .map(|tool| {
            let mut entry = ordered(tool, &TOOL);
            hosted::describe(&mut entry);
            if let Some(annotations) = tool.get("annotations") {
                entry["annotations"] = ordered(annotations, &ANNOTATIONS);
            }
            entry
        })
        .collect()
}

// Titles generated from argument and definition names add no validation rules.
// Only visit schema nodes. A property called "title" is still a valid input.
fn omit_input_labels(schema: &mut Value) {
    let Some(node) = schema.as_object_mut() else {
        return;
    };
    node.shift_remove("title");
    for key in ["properties", "$defs"] {
        if let Some(fields) = node.get_mut(key).and_then(Value::as_object_mut) {
            for field in fields.values_mut() {
                omit_input_labels(field);
            }
        }
    }
}

/// Keep the full contracts for HTTP manifests and OpenAPI. MCP clients need
/// the limits on interpreting a result even without its optional output schema.
fn listed_tools() -> Value {
    const REVIEW: &str = "ok: true means only that the review ran. It establishes neither \
                          compliance nor a known verdict.";
    let mut list = tools();
    for tool in list.as_array_mut().into_iter().flatten() {
        if let Some(fields) = tool.as_object_mut() {
            fields.shift_remove("outputSchema");
        }
        omit_input_labels(&mut tool["inputSchema"]);
        let (status, note) = match tool["name"].as_str() {
            Some("calc_payday_super_deadline") => (
                REVIEW,
                "Read the verdict with its pathway and caveats. Retain decimal precision. \
                 Null calculated shortfalls, notional earnings and charge estimates are \
                 unavailable, never zero. With remitted supplied, a null remitted_amount keeps \
                 the full-remittance convention. Experimental SG charge estimates exclude choice \
                 loading, the maximum contributions base and post-assessment penalties.",
            ),
            Some("get_div7a_benchmark_rate") => (
                REVIEW,
                "Experimental. Human review is required. The rate is a decimal fraction \
                 (0.08 means 8%). UNKNOWN has a null rate. Retain decimal precision, \
                 the source and the reason for any missing rate.",
            ),
            Some("review_div7a_loan") => (
                REVIEW,
                "Human review is required. Retain the limitations, sources and reasons. \
                 UNKNOWN establishes neither compliance nor failure. Keep the s 109N finding \
                 separate from the s 109E outcome (MYR_MET, MYR_SHORT, UNKNOWN or REFUSED). \
                 Retain decimal precision. Null amounts are unknown. Exposure is an estimate, \
                 never an assessed dividend.",
            ),
            Some("calculate_tax_worksheet") => (
                REVIEW,
                "Keep the precision of decimal strings, including exponents. A file note adds \
                 no new figures. Retain its caveats.",
            ),
            Some("get_data_freshness") => (
                "ok: true means only that the report ran.",
                "INSIDE_RECORDED_PERIOD describes coverage only. UNKNOWN means the engine \
                 has no record. Summaries omit the full dataset records.",
            ),
            _ => continue,
        };
        let description = tool["description"].as_str().unwrap_or_default();
        tool["description"] = json!(format!("{} {status} {note}", description.trim_end()));
    }
    list
}

/// Header lookup by case-insensitive name, as the platform's `Headers` gives it.
pub trait Headers {
    fn get(&self, name: &str) -> Option<String>;
}

/// The one path served: `TEST_PATH` when `var` is exactly it, else `PATH`.
pub fn served_path(var: Option<&str>) -> &'static str {
    if var == Some(TEST_PATH) {
        TEST_PATH
    } else {
        PATH
    }
}

/// The checks made before the body is read. `Err` is the whole reply.
pub fn admit(method: &str, path: &str, served: &str, headers: &impl Headers) -> Result<(), Reply> {
    if path != served {
        return Err(Reply::new(404, None));
    }
    let origin = headers.get("origin");
    let allowed = origin.as_deref().is_none_or(|o| ORIGINS.contains(&o));
    if method == "OPTIONS" {
        return Err(match origin {
            Some(_) if allowed => Reply::new(204, None)
                .header("access-control-allow-methods", "POST")
                .header(
                    "access-control-allow-headers",
                    "Content-Type, Accept, MCP-Protocol-Version, Mcp-Method, Mcp-Name",
                ),
            _ => Reply::new(403, None),
        });
    }
    if method != "POST" {
        return Err(Reply::new(405, None).header("allow", "POST"));
    }
    if !allowed {
        return Err(Reply::new(403, None));
    }
    let length = headers.get("content-length");
    if length.is_some_and(|n| n.trim().parse::<u64>().is_ok_and(|n| n > BODY_LIMIT as u64)) {
        return Err(Reply::new(413, None));
    }
    let media = headers.get("content-type").unwrap_or_default();
    let media = media.split(';').next().unwrap_or_default().trim();
    if !media.eq_ignore_ascii_case("application/json") {
        return Err(Reply::new(415, None));
    }
    Ok(())
}

/// Every reply but a 403, which refuses the origin, readable by an allowed browser origin.
pub fn allow_origin(reply: Reply, headers: &impl Headers) -> Reply {
    match headers.get("origin") {
        Some(origin) if reply.status != 403 && ORIGINS.contains(&origin.as_str()) => {
            reply.header("access-control-allow-origin", &origin)
        }
        _ => reply,
    }
}

/// The reply to an admitted body of at most `BODY_LIMIT` bytes, on `today`
/// (UTC, YYYY-MM-DD).
pub fn respond(body: &[u8], headers: &impl Headers, today: &str) -> Reply {
    let null = Value::Null;
    let Ok(message) = serde_json::from_slice::<Value>(body) else {
        return Reply::error(400, &null, -32700, "Parse error", None);
    };
    let Some(object) = message.as_object() else {
        let text = if message.is_array() {
            "Batch requests are not supported"
        } else {
            "Invalid Request"
        };
        return Reply::error(400, &null, -32600, text, None);
    };
    let id = object.get("id");
    let (Some("2.0"), Some(method)) = (
        object.get("jsonrpc").and_then(Value::as_str),
        object.get("method").and_then(Value::as_str),
    ) else {
        return Reply::error(400, id.unwrap_or(&null), -32600, "Invalid Request", None);
    };
    let Some(id) = id else {
        // A notification, which this stateless server accepts and ignores.
        return Reply::new(202, None);
    };
    if !(id.is_string() || id.is_number()) {
        return Reply::error(400, &null, -32600, "Invalid Request", None);
    }
    let params = object.get("params").unwrap_or(&null);
    if !(params.is_object() || params.is_null()) {
        return Reply::error(400, id, -32600, "Invalid Request", None);
    }
    let header = headers.get("mcp-protocol-version");
    match params["_meta"][VERSION_KEY].as_str() {
        Some(version) => modern(id, method, params, version, header, headers, today),
        None => legacy(id, method, params, header.as_deref(), today),
    }
}

fn mismatch(id: &Value, name: &str, header: Option<&str>, body: &str) -> Reply {
    let message = match header {
        Some(value) => {
            format!(
                "Header mismatch: {name} header value '{value}' does not match body value '{body}'"
            )
        }
        None => format!("Header mismatch: the {name} header is missing"),
    };
    Reply::error(400, id, -32020, &message, None)
}

fn unsupported(id: &Value, requested: &str) -> Reply {
    let mut supported = vec![MODERN];
    supported.extend(LEGACY);
    Reply::error(
        400,
        id,
        -32022,
        "Unsupported protocol version",
        Some(json!({"supported":supported,"requested":requested})),
    )
}

/// An `Mcp-Name` value, decoded from the `=?base64?...?=` sentinel form.
fn decoded(value: &str) -> Option<String> {
    match value
        .strip_prefix("=?base64?")
        .and_then(|rest| rest.strip_suffix("?="))
    {
        Some(encoded) => base64::engine::general_purpose::STANDARD
            .decode(encoded)
            .ok()
            .and_then(|bytes| String::from_utf8(bytes).ok()),
        None => Some(value.to_owned()),
    }
}

fn modern(
    id: &Value,
    method: &str,
    params: &Value,
    version: &str,
    header: Option<String>,
    headers: &impl Headers,
    today: &str,
) -> Reply {
    if header.as_deref() != Some(version) {
        return mismatch(id, "MCP-Protocol-Version", header.as_deref(), version);
    }
    if version != MODERN {
        return unsupported(id, version);
    }
    if params["_meta"].get(CAPABILITIES_KEY).is_none() {
        return Reply::error(
            400,
            id,
            -32602,
            &format!("params._meta is missing the required envelope key(s): {CAPABILITIES_KEY}"),
            None,
        );
    }
    let sent = headers.get("mcp-method");
    if sent.as_deref() != Some(method) {
        return mismatch(id, "Mcp-Method", sent.as_deref(), method);
    }
    let result = match method {
        "server/discover" => json!({"resultType":"complete","supportedVersions":[MODERN],
            "capabilities":{"tools":{}},"_meta":meta(),"ttlMs":TTL_MS,"cacheScope":"public"}),
        "tools/list" => json!({"resultType":"complete","_meta":meta(),"ttlMs":TTL_MS,
            "cacheScope":"public","tools":listed_tools()}),
        "tools/call" => {
            let name = params["name"].as_str().unwrap_or_default();
            let sent = headers.get("mcp-name");
            if sent.as_deref().and_then(decoded).as_deref() != Some(name) {
                return mismatch(id, "Mcp-Name", sent.as_deref(), name);
            }
            return call(id, params, today, true);
        }
        _ => {
            return Reply::error(404, id, -32601, "Method not found", Some(json!(method)));
        }
    };
    Reply::json(200, &json!({"jsonrpc":"2.0","id":id,"result":result}))
}

/// The `initialize` era (2025-06-18 and 2025-11-25), without sessions.
fn legacy(id: &Value, method: &str, params: &Value, header: Option<&str>, today: &str) -> Reply {
    if method == "initialize" {
        let requested = params["protocolVersion"].as_str().unwrap_or_default();
        let version = LEGACY
            .iter()
            .find(|v| **v == requested)
            .unwrap_or(&LEGACY[0]);
        let result = json!({"protocolVersion":version,"capabilities":{"tools":{"listChanged":false}},
            "serverInfo":server_info()});
        return Reply::json(200, &json!({"jsonrpc":"2.0","id":id,"result":result}));
    }
    match header {
        Some(version) if LEGACY.contains(&version) => {}
        Some(MODERN) => return mismatch(id, "MCP-Protocol-Version", Some(MODERN), "absent"),
        // A request without the header is 2025-03-26, which is not served.
        other => return unsupported(id, other.unwrap_or("2025-03-26")),
    }
    let result = match method {
        "ping" => json!({}),
        "tools/list" => json!({"tools":listed_tools()}),
        "tools/call" => return call(id, params, today, false),
        // Before 2026-07-28 a 404 tells the client its session has ended.
        _ => return Reply::error(200, id, -32601, "Method not found", Some(json!(method))),
    };
    Reply::json(200, &json!({"jsonrpc":"2.0","id":id,"result":result}))
}

/// Refusal message when `today` (UTC, YYYY-MM-DD) has reached `serve_until`
/// (all tools) or `gic_until` (`calc_payday_super_deadline` only).
pub(crate) fn expiry_message_at(
    tool: &str,
    today: &str,
    serve_until: &str,
    gic_until: &str,
) -> Option<String> {
    if today >= serve_until {
        Some(format!(
            "This hosted connector release stopped answering tool calls on {serve_until}, when the tables it was built with could be out of date. Run the local Aus Accounting MCP server instead: {LOCAL}"
        ))
    } else if tool == "calc_payday_super_deadline" && today >= gic_until {
        Some(format!(
            "This hosted connector release stopped answering calc_payday_super_deadline on {gic_until}, when the GIC rate table it was built with could be out of date. Run the local Aus Accounting MCP server instead: {LOCAL}"
        ))
    } else {
        None
    }
}

/// Refusal message when `today` (UTC, YYYY-MM-DD) has reached this release's
/// expiry date for `tool`.
pub(crate) fn expiry_message(tool: &str, today: &str) -> Option<String> {
    expiry_message_at(tool, today, SERVE_UNTIL, GIC_UNTIL)
}

/// A `tools/call` result: the core's, inside `resultType` and `_meta` when `modern`.
fn call(id: &Value, params: &Value, today: &str, modern: bool) -> Reply {
    let name = params["name"].as_str().unwrap_or_default();
    if contracts::tool(name).is_none() {
        let message = format!(
            "{name:?} is not one of the hosted connector's tools. Run the local Aus Accounting MCP server for it: {LOCAL}"
        );
        return Reply::error(200, id, -32602, &message, None);
    }
    let result = if let Some(message) = expiry_message(name, today) {
        contracts::error(message)
    } else {
        let arguments = params.get("arguments").cloned().unwrap_or(json!({}));
        hosted::call(name, &arguments)
    };
    // The core's result ends with `resultType`, which the native server sends
    // first in 2026-07-28 and not at all before it.
    let Value::Object(mut fields) = result else {
        unreachable!("the core's results are objects")
    };
    fields.shift_remove("resultType");
    let result = if modern {
        let mut wrapped =
            serde_json::Map::from_iter([("resultType".to_owned(), json!("complete"))]);
        wrapped.extend(fields);
        wrapped.insert("_meta".to_owned(), meta());
        wrapped
    } else {
        fields
    };
    Reply::json_for(
        200,
        &json!({"jsonrpc":"2.0","id":id,"result":result}),
        Some(name),
    )
}

#[cfg(any(target_arch = "wasm32", test))]
mod usage;
#[cfg(target_arch = "wasm32")]
mod worker;

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    struct Map(HashMap<&'static str, String>);
    impl Headers for Map {
        fn get(&self, name: &str) -> Option<String> {
            self.0.get(name).cloned()
        }
    }

    fn call_on(today: &str, name: &str, mcp_name: &str) -> Value {
        let body = json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":name,
            "arguments":{},"_meta":{VERSION_KEY:MODERN,CAPABILITIES_KEY:{}}}});
        let headers = Map(HashMap::from([
            ("mcp-protocol-version", MODERN.to_owned()),
            ("mcp-method", "tools/call".to_owned()),
            ("mcp-name", mcp_name.to_owned()),
        ]));
        let reply = respond(body.to_string().as_bytes(), &headers, today);
        serde_json::from_str(&reply.body.unwrap()).unwrap()
    }

    #[test]
    fn oversized_replies_return_a_complete_error_instead_of_partial_figures() {
        let text = "£".repeat(REPLY_LIMIT / 2 - 1);
        let exact = Reply::json(200, &json!(text));
        assert_eq!(exact.body.unwrap().len(), REPLY_LIMIT);
        let too_long = json!({"jsonrpc":"2.0", "id":"test", "result":text});
        let wire = Reply::json(200, &too_long).body.unwrap();
        let error: Value = serde_json::from_str(&wire).unwrap();
        assert_eq!(error["id"], "test");
        assert_eq!(error["error"]["code"], -32000);
        assert!(error.get("result").is_none());
        let http = Reply::json(200, &json!({"figures":text}));
        assert_eq!(http.status, 422);
        assert!(http.body.unwrap().len() < REPLY_LIMIT);
    }

    #[test]
    fn only_the_served_path_is_admitted_and_only_the_test_var_moves_it() {
        assert_eq!(served_path(None), PATH);
        assert_eq!(served_path(Some(TEST_PATH)), TEST_PATH);
        for other in ["", "/", "/mcp", "/mcp-test/", "/mcp-other", "/MCP-TEST"] {
            assert_eq!(served_path(Some(other)), PATH, "{other}");
        }
        let json = Map(HashMap::from([(
            "content-type",
            "application/json".to_owned(),
        )]));
        let status = |path, served| admit("POST", path, served, &json).err().map(|r| r.status);
        assert_eq!(status(PATH, PATH), None);
        assert_eq!(status(TEST_PATH, TEST_PATH), None);
        for path in ["/mcp-test", "/mcp-test/", "/mcp-testx", "/mcp/"] {
            assert_eq!(status(path, PATH), Some(404), "{path}");
        }
        for path in ["/mcp", "/mcp-test/", "/mcp-testx", "/MCP-TEST"] {
            assert_eq!(status(path, TEST_PATH), Some(404), "{path}");
        }
    }

    #[test]
    fn the_request_date_is_the_utc_calendar_day() {
        assert_eq!(today(0), "1970-01-01");
        // 2027-06-29T23:59:59.999Z, then the next millisecond.
        assert_eq!(today(1_814_313_599_999), "2027-06-29");
        assert_eq!(today(1_814_313_600_000), "2027-06-30");
    }

    #[test]
    fn the_request_date_turns_over_at_utc_midnight_at_month_and_year_ends() {
        for (millis, day) in [
            (1_814_399_999_999, "2027-06-30"),
            (1_814_400_000_000, "2027-07-01"),
            (1_830_297_599_999, "2027-12-31"),
            (1_830_297_600_000, "2028-01-01"),
            (1_835_395_199_999, "2028-02-28"),
            (1_835_395_200_000, "2028-02-29"),
            (1_835_481_599_999, "2028-02-29"),
            (1_835_481_600_000, "2028-03-01"),
        ] {
            assert_eq!(today(millis), day, "{millis}");
        }
    }

    #[test]
    fn every_tool_call_is_refused_from_serve_until() {
        let day = jiff::civil::Date::strptime("%Y-%m-%d", SERVE_UNTIL.min(GIC_UNTIL)).unwrap();
        let before = day.yesterday().unwrap().to_string();
        for tool in contracts::CATALOGUE["tools"].as_array().unwrap() {
            let name = tool["name"].as_str().unwrap();
            let served = call_on(&before, name, name);
            assert!(
                !served["result"]["content"][0]["text"]
                    .as_str()
                    .unwrap()
                    .contains("stopped answering"),
                "{name}"
            );
            for today in [SERVE_UNTIL.to_owned(), "2999-01-01".to_owned()] {
                let refused = call_on(&today, name, name);
                assert_eq!(refused["result"]["isError"], true, "{name}");
                assert!(
                    refused["result"]["content"][0]["text"]
                        .as_str()
                        .unwrap()
                        .contains(&format!("stopped answering tool calls on {SERVE_UNTIL}")),
                    "{name}"
                );
            }
        }
    }

    fn assert_expiry_text(text: &str, date: &str, gic: bool) {
        let needle = if gic {
            format!("stopped answering calc_payday_super_deadline on {date}")
        } else {
            format!("stopped answering tool calls on {date}")
        };
        assert!(text.contains(&needle), "{text}");
        assert!(text.contains(LOCAL), "{text}");
        if gic {
            assert!(text.contains("GIC rate table"), "{text}");
        }
    }

    #[test]
    fn expiry_message_at_handles_both_date_orderings() {
        let (serve, gic) = ("2027-06-30", "2027-03-31");
        assert_eq!(
            expiry_message_at("calc_payday_super_deadline", "2027-03-30", serve, gic),
            None
        );
        let refused = expiry_message_at("calc_payday_super_deadline", gic, serve, gic)
            .expect("payday deadline must be refused on gic_until");
        assert_expiry_text(&refused, gic, true);
        for name in [
            "get_div7a_benchmark_rate",
            "get_data_freshness",
            "upcoming_super_deadlines",
        ] {
            assert_eq!(expiry_message_at(name, gic, serve, gic), None, "{name}");
        }
        let all = expiry_message_at("calc_payday_super_deadline", serve, serve, gic)
            .expect("payday deadline must use serve_until message on serve_until");
        assert_expiry_text(&all, serve, false);
        for (s, g, before) in [
            ("2027-06-30", "2027-06-30", "2027-06-29"),
            ("2000-01-01", "2027-03-31", "1999-12-31"),
        ] {
            assert_eq!(
                expiry_message_at("calc_payday_super_deadline", before, s, g),
                None
            );
            let msg = expiry_message_at("calc_payday_super_deadline", s, s, g)
                .expect("payday deadline must be refused on serve_until");
            assert_expiry_text(&msg, s, false);
        }
    }

    #[test]
    fn only_payday_deadline_is_refused_from_gic_until() {
        let payday = "calc_payday_super_deadline";
        if GIC_UNTIL >= SERVE_UNTIL {
            let refused = call_on(SERVE_UNTIL, payday, payday);
            assert_eq!(refused["result"]["isError"], true);
            let text = refused["result"]["content"][0]["text"]
                .as_str()
                .expect("refusal reply must carry content text");
            assert_expiry_text(text, SERVE_UNTIL, false);
            return;
        }
        let before = jiff::civil::Date::strptime("%Y-%m-%d", GIC_UNTIL)
            .expect("GIC_UNTIL must be YYYY-MM-DD")
            .yesterday()
            .expect("GIC_UNTIL must have a previous day")
            .to_string();
        let served = call_on(&before, payday, payday);
        let served_text = served["result"]["content"][0]["text"]
            .as_str()
            .expect("served reply must carry content text");
        assert!(!served_text.contains("stopped answering"), "{served_text}");
        let refused = call_on(GIC_UNTIL, payday, payday);
        assert_eq!(refused["result"]["isError"], true);
        let refused_text = refused["result"]["content"][0]["text"]
            .as_str()
            .expect("refusal reply must carry content text");
        assert_expiry_text(refused_text, GIC_UNTIL, true);
        for name in [
            "get_div7a_benchmark_rate",
            "get_data_freshness",
            "upcoming_super_deadlines",
        ] {
            let other = call_on(GIC_UNTIL, name, name);
            let text = other["result"]["content"][0]["text"]
                .as_str()
                .expect("other tool reply must carry content text");
            assert!(!text.contains("stopped answering"), "{name}: {text}");
        }
    }

    #[test]
    fn an_encoded_mcp_name_is_decoded_before_it_is_compared() {
        // base64 of "refuse_div7a".
        let reply = call_on("2000-01-01", "refuse_div7a", "=?base64?cmVmdXNlX2Rpdjdh?=");
        assert_eq!(
            reply["result"]["structuredContent"]["code"],
            "ERR_POLICY_DIV7A_SCOPE_REFUSED"
        );
        for wrong in ["=?base64?cmVmdXNl?=", "=?base64?!!?=", "refuse_div7"] {
            assert_eq!(
                call_on("2000-01-01", "refuse_div7a", wrong)["error"]["code"],
                -32020,
                "{wrong}"
            );
        }
    }

    #[test]
    fn removing_schema_labels_keeps_an_argument_named_title_and_boolean_schemas() {
        let mut schema = json!({
            "title": "Inputs",
            "properties": {"title": {"title": "Heading", "type": "string"}, "extra": false},
            "$defs": {"title": true},
            "required": ["title"]
        });
        omit_input_labels(&mut schema);
        assert_eq!(
            schema,
            json!({
                "properties": {"title": {"type": "string"}, "extra": false},
                "$defs": {"title": true},
                "required": ["title"]
            })
        );
    }

    #[test]
    fn listed_tools_carry_the_metadata_the_connector_directory_checks() {
        for tool in listed_tools().as_array().unwrap() {
            let name = &tool["name"];
            assert!(tool["title"].is_string(), "{name}");
            assert_eq!(tool["annotations"]["title"], tool["title"], "{name}");
            for (field, schema) in tool["inputSchema"]["properties"].as_object().unwrap() {
                assert!(
                    ["type", "anyOf", "oneOf"]
                        .iter()
                        .any(|key| schema.get(key).is_some()),
                    "{name}.{field} declares no type"
                );
            }
        }
    }

    #[test]
    fn mcp_lists_and_calls_upcoming_super_deadlines() {
        let list_body = json!({"jsonrpc":"2.0","id":1,"method":"tools/list",
            "params":{"_meta":{VERSION_KEY:MODERN,CAPABILITIES_KEY:{}}}});
        let list_headers = Map(HashMap::from([
            ("mcp-protocol-version", MODERN.to_owned()),
            ("mcp-method", "tools/list".to_owned()),
        ]));
        let list_reply = respond(
            list_body.to_string().as_bytes(),
            &list_headers,
            "2026-12-07",
        );
        let list_json: Value = serde_json::from_str(&list_reply.body.unwrap()).unwrap();
        assert!(
            list_json["result"]["tools"]
                .as_array()
                .unwrap()
                .iter()
                .any(|t| t["name"] == "upcoming_super_deadlines")
        );

        let call_body = json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{
            "name":"upcoming_super_deadlines",
            "arguments":{"as_of_date":"2026-07-30","pay_dates":["2026-07-30"]},
            "_meta":{VERSION_KEY:MODERN,CAPABILITIES_KEY:{}}}});
        let call_headers = Map(HashMap::from([
            ("mcp-protocol-version", MODERN.to_owned()),
            ("mcp-method", "tools/call".to_owned()),
            ("mcp-name", "upcoming_super_deadlines".to_owned()),
        ]));
        let call_reply = respond(
            call_body.to_string().as_bytes(),
            &call_headers,
            "2026-12-07",
        );
        let call_json: Value = serde_json::from_str(&call_reply.body.unwrap()).unwrap();
        assert_eq!(call_json["result"]["isError"], false);
        assert_eq!(
            call_json["result"]["structuredContent"]["deadlines"][0]["due_date"],
            "2026-08-11"
        );
    }
}
