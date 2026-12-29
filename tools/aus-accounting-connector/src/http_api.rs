// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Plain keyless HTTP endpoints (`/health`, `/openapi.json`, `/tools.json`,
//! `/openai/tools.json`, `/api/<tool>`) for the 14 allowlisted hosted tools.
//! No request logs, outbound fetch or TFN validation. Usage counts omit all arguments and results.

use crate::{BODY_LIMIT, COMMIT, Headers, ORIGINS, Reply, SERVE_UNTIL, expiry_message};
use aus_accounting_mcp_core::contracts;
use serde_json::{Map, Value, json};
use std::sync::OnceLock;

pub const HEALTH_PATH: &str = "/health";
pub const OPENAPI_PATH: &str = "/openapi.json";
pub const TOOLS_PATH: &str = "/tools.json";
pub const OPENAI_TOOLS_PATH: &str = "/openai/tools.json";
pub const API_PREFIX: &str = "/api/";
/// Only non-sensitive public metadata tools are reachable via HTTP GET.
const GET_SAFE_TOOLS: [&str; 1] = ["get_data_freshness"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HttpRoute {
    Health,
    OpenApi,
    Tools,
    OpenAiTools,
    ApiGet(&'static str),
    ApiPost(String),
}

pub fn is_http_path(path: &str) -> bool {
    matches!(
        path,
        HEALTH_PATH | OPENAPI_PATH | TOOLS_PATH | OPENAI_TOOLS_PATH
    ) || path.starts_with(API_PREFIX)
}

/// Checks route, method, Origin, Content-Length and Content-Type before body read.
pub fn admit_http(method: &str, path: &str, headers: &impl Headers) -> Result<HttpRoute, Reply> {
    let origin = headers.get("origin");
    let allowed = origin.as_deref().is_none_or(|o| ORIGINS.contains(&o));
    let (allowed_methods, route) = resolve_route(method, path)?;
    if method == "OPTIONS" {
        return Err(match origin {
            Some(_) if allowed => Reply::new(204, None)
                .header("access-control-allow-methods", allowed_methods)
                .header("access-control-allow-headers", "Content-Type, Accept"),
            _ => Reply::new(403, None),
        });
    }
    if !allowed {
        return Err(Reply::new(403, None));
    }
    if let HttpRoute::ApiPost(_) = &route {
        let length = headers.get("content-length");
        if length.is_some_and(|n| n.trim().parse::<u64>().is_ok_and(|n| n > BODY_LIMIT as u64)) {
            return Err(Reply::new(413, None));
        }
        let media = headers.get("content-type").unwrap_or_default();
        let media = media.split(';').next().unwrap_or_default().trim();
        if !media.eq_ignore_ascii_case("application/json") {
            return Err(Reply::new(415, None));
        }
    }
    Ok(route)
}

fn resolve_route(method: &str, path: &str) -> Result<(&'static str, HttpRoute), Reply> {
    if let Some(route) = match path {
        HEALTH_PATH => Some(HttpRoute::Health),
        OPENAPI_PATH => Some(HttpRoute::OpenApi),
        TOOLS_PATH => Some(HttpRoute::Tools),
        OPENAI_TOOLS_PATH => Some(HttpRoute::OpenAiTools),
        _ => None,
    } {
        return match method {
            "GET" | "OPTIONS" => Ok(("GET", route)),
            _ => Err(Reply::new(405, None).header("allow", "GET")),
        };
    }
    let Some(name) = path.strip_prefix(API_PREFIX) else {
        return Err(Reply::new(404, None));
    };
    if contracts::tool(name).is_none() {
        return Err(Reply::new(404, None));
    }
    let get_safe = GET_SAFE_TOOLS.iter().copied().find(|&tool| tool == name);
    let methods = if get_safe.is_some() {
        "GET, POST"
    } else {
        "POST"
    };
    match method {
        "OPTIONS" => Ok((methods, HttpRoute::ApiPost(name.to_owned()))),
        "POST" => Ok((methods, HttpRoute::ApiPost(name.to_owned()))),
        "GET" => match get_safe {
            Some(tool) => Ok((methods, HttpRoute::ApiGet(tool))),
            None => Err(Reply::new(405, None).header("allow", "POST")),
        },
        _ => Err(Reply::new(405, None).header("allow", methods)),
    }
}

// Only these four payloads are fixed for the life of a release. Apply the
// normal size check once and give each request its own headers and body.
fn static_reply(cache: &OnceLock<Reply>, build: fn() -> Value) -> Reply {
    let cached = cache.get_or_init(|| Reply::json(200, &build()));
    Reply::new(cached.status, cached.body.clone())
}

/// Builds the JSON reply for an admitted plain HTTP route.
pub fn respond_http(route: &HttpRoute, body: &[u8], today: &str) -> Reply {
    static HEALTH: OnceLock<Reply> = OnceLock::new();
    static OPENAPI: OnceLock<Reply> = OnceLock::new();
    static TOOLS: OnceLock<Reply> = OnceLock::new();
    static OPENAI_TOOLS: OnceLock<Reply> = OnceLock::new();

    match route {
        HttpRoute::Health => static_reply(&HEALTH, health_payload),
        HttpRoute::OpenApi => static_reply(&OPENAPI, openapi_spec),
        HttpRoute::Tools => static_reply(&TOOLS, tools_manifest),
        HttpRoute::OpenAiTools => static_reply(&OPENAI_TOOLS, openai_tools_manifest),
        HttpRoute::ApiGet(tool) => call_api(tool, &json!({}), today),
        HttpRoute::ApiPost(tool) => {
            let arguments = if body.iter().all(u8::is_ascii_whitespace) {
                json!({})
            } else {
                match serde_json::from_slice::<Value>(body) {
                    Ok(value) if value.is_object() => value,
                    _ => {
                        return Reply::json_for(
                            400,
                            &json!({"ok": false, "error": "Request body must be a JSON object"}),
                            Some(tool),
                        );
                    }
                }
            };
            call_api(tool, &arguments, today)
        }
    }
}

fn call_api(tool: &str, arguments: &Value, today: &str) -> Reply {
    if let Some(error) = expiry_message(tool, today) {
        return Reply::json_for(503, &json!({"ok": false, "error": error}), Some(tool));
    }
    let reply = crate::hosted::call(tool, arguments);
    if reply["isError"] == true {
        let message = reply["content"][0]["text"]
            .as_str()
            .unwrap_or("Tool call failed");
        Reply::json_for(400, &json!({"ok": false, "error": message}), Some(tool))
    } else {
        Reply::json_for(200, &reply["structuredContent"], Some(tool))
    }
}

pub fn health_payload() -> Value {
    let tool_count = contracts::CATALOGUE["tools"].as_array().map_or(0, Vec::len);
    json!({
        "status": "ok",
        "version": format!("{}+{COMMIT}", env!("CARGO_PKG_VERSION")),
        "serve_until": SERVE_UNTIL,
        "tool_count": tool_count,
    })
}

pub fn openapi_spec() -> Value {
    let mut paths = Map::new();
    paths.insert(
        HEALTH_PATH.to_owned(),
        json!({"get": {"operationId": "health", "summary": "Hosted connector health status",
            "responses": {"200": {"description": "Connector status, version, expiry date and hosted tool count"}}}}),
    );
    paths.insert(
        OPENAPI_PATH.to_owned(),
        json!({"get": {"operationId": "openapi", "summary": "OpenAPI 3.1 specification for hosted keyless endpoints",
            "responses": {"200": {"description": "OpenAPI 3.1 JSON document"}}}}),
    );
    paths.insert(
        TOOLS_PATH.to_owned(),
        json!({"get": {"operationId": "tools_manifest", "summary": "Canonical tool descriptor manifest generated from the registry",
            "responses": {"200": {"description": "Canonical JSON tool descriptor list"}}}}),
    );
    paths.insert(
        OPENAI_TOOLS_PATH.to_owned(),
        json!({"get": {"operationId": "openai_tools_manifest", "summary": "OpenAI function-calling tool manifest generated from the registry",
            "responses": {"200": {"description": "OpenAI function-calling tool definitions"}}}}),
    );
    for tool in crate::tools().as_array().into_iter().flatten() {
        let name = tool["name"].as_str().unwrap_or_default();
        paths.insert(format!("{API_PREFIX}{name}"), tool_path_item(name, tool));
    }
    json!({
        "openapi": "3.1.0",
        "info": {
            "title": "Aus Accounting Hosted Calculators API",
            "version": env!("CARGO_PKG_VERSION"),
            "description": "Keyless, stateless Australian tax and superannuation calculators. Calculation and review aid only, not tax or legal advice."
        },
        "servers": [{"url": "https://duguid.com.au"}],
        "paths": paths
    })
}

pub fn tools_manifest() -> Value {
    json!({
        "dialect": "canonical",
        "version": env!("CARGO_PKG_VERSION"),
        "tools": crate::tools(),
    })
}

pub fn openai_tools_manifest() -> Value {
    let tools: Vec<Value> = crate::tools()
        .as_array()
        .into_iter()
        .flatten()
        .map(|tool| {
            json!({
                "type": "function",
                "function": {
                    "name": tool["name"],
                    "description": tool["description"],
                    "parameters": tool["inputSchema"],
                }
            })
        })
        .collect();
    json!({
        "dialect": "openai",
        "version": env!("CARGO_PKG_VERSION"),
        "tools": tools,
    })
}

fn tool_path_item(name: &str, tool: &Value) -> Value {
    let summary = tool["title"].as_str().unwrap_or(name);
    let description = tool["description"].as_str().unwrap_or_default();
    let ok_response = json!({"description": "Structured tool result", "content": {"application/json": {"schema": tool["outputSchema"]}}});
    let mut item = Map::new();
    if GET_SAFE_TOOLS.contains(&name) {
        item.insert(
            "get".to_owned(),
            json!({"operationId": format!("{name}_get"), "summary": summary, "description": description, "responses": {"200": ok_response}}),
        );
    }
    item.insert(
        "post".to_owned(),
        json!({
            "operationId": name,
            "summary": summary,
            "description": description,
            "requestBody": {"required": true, "content": {"application/json": {"schema": tool["inputSchema"]}}},
            "responses": {"200": ok_response, "400": {"description": "Validation or tool error"}}
        }),
    );
    Value::Object(item)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{GIC_UNTIL, LOCAL};
    use std::collections::HashMap;

    #[test]
    fn cached_replies_match_the_release_and_keep_headers_local() {
        let cases = [
            (HttpRoute::Health, health_payload()),
            (HttpRoute::OpenApi, openapi_spec()),
            (HttpRoute::Tools, tools_manifest()),
            (HttpRoute::OpenAiTools, openai_tools_manifest()),
        ];
        for (route, payload) in cases {
            let expected = Reply::json(200, &payload);
            assert_eq!(expected.status, 200);
            for date in ["2026-12-29", "2027-01-01"] {
                let mut reply = respond_http(&route, b"", date);
                assert_eq!(reply.status, expected.status);
                assert_eq!(reply.body, expected.body);
                assert_eq!(reply.headers, expected.headers);
                assert_eq!(reply.usage, None);
                reply.headers.clear();
                reply.body.as_mut().unwrap().clear();
            }
        }
    }

    #[test]
    fn static_replies_cache_the_normal_size_refusal() {
        let cache = OnceLock::new();
        let first = static_reply(&cache, || Value::String("x".repeat(crate::REPLY_LIMIT)));
        assert_eq!(first.status, 422);
        let next = static_reply(&cache, || panic!("already built"));
        assert_eq!(next.status, first.status);
        assert_eq!(next.body, first.body);
    }

    struct TestHeaders(HashMap<&'static str, String>);
    impl Headers for TestHeaders {
        fn get(&self, name: &str) -> Option<String> {
            self.0.get(name).cloned()
        }
    }

    fn json_headers(extra: &[(&'static str, &str)]) -> TestHeaders {
        let mut map = HashMap::from([("content-type", "application/json".to_owned())]);
        for (k, v) in extra {
            map.insert(*k, (*v).to_owned());
        }
        TestHeaders(map)
    }

    #[test]
    fn health_and_openapi_return_clean_metadata_with_no_tfn_endpoints() {
        let empty = TestHeaders(HashMap::new());
        assert!(is_http_path(HEALTH_PATH));
        assert!(is_http_path(OPENAPI_PATH));
        assert!(is_http_path("/api/get_data_freshness"));
        assert!(!is_http_path("/mcp"));

        let route = admit_http("GET", HEALTH_PATH, &empty).unwrap();
        let reply = respond_http(&route, b"", "2026-12-07");
        assert_eq!(reply.status, 200);
        let body: Value = serde_json::from_str(&reply.body.unwrap()).unwrap();
        assert_eq!(body["status"], "ok");
        assert_eq!(body["tool_count"], 14);
        assert_eq!(body["serve_until"], SERVE_UNTIL);

        let route = admit_http("GET", OPENAPI_PATH, &empty).unwrap();
        let reply = respond_http(&route, b"", "2026-12-07");
        assert_eq!(reply.status, 200);
        let spec: Value = serde_json::from_str(&reply.body.unwrap()).unwrap();
        assert_eq!(spec["openapi"], "3.1.0");
        assert!(spec["paths"]["/api/get_data_freshness"]["get"].is_object());
        assert!(spec["paths"]["/api/review_div7a_loan"]["post"].is_object());
        assert!(spec["paths"]["/api/review_div7a_loan"].get("get").is_none());
        for name in [
            "get_lodgment_due_dates",
            "get_reviewed_rate",
            "validate_abn",
            "validate_acn",
            "list_ato_benchmark_industries",
            "get_ato_benchmarks",
        ] {
            let path = format!("/api/{name}");
            assert!(spec["paths"][&path]["post"].is_object());
            assert!(spec["paths"][&path].get("get").is_none());
            assert_eq!(admit_http("GET", &path, &empty).unwrap_err().status, 405);
        }
        assert!(!spec.to_string().to_lowercase().contains("validate_tfn"));
    }

    #[test]
    fn get_is_restricted_to_public_metadata_and_post_calls_allowlisted_tools() {
        let empty = TestHeaders(HashMap::new());
        let route = admit_http("GET", "/api/get_data_freshness", &empty).unwrap();
        let reply = respond_http(&route, b"", "2026-12-07");
        assert_eq!(reply.status, 200);
        let parsed: Value = serde_json::from_str(&reply.body.unwrap()).unwrap();
        assert_eq!(parsed["ok"], true);

        // Parameterised/sensitive tools reject GET with 405 Allow: POST.
        let err = admit_http("GET", "/api/review_div7a_loan", &empty).unwrap_err();
        assert_eq!(err.status, 405);
        assert!(
            err.headers
                .iter()
                .any(|(k, v)| *k == "allow" && v == "POST")
        );

        // Unknown / excluded tools (including any TFN endpoint) get 404.
        assert_eq!(
            admit_http("POST", "/api/validate_tfn", &json_headers(&[]))
                .unwrap_err()
                .status,
            404
        );
        assert_eq!(admit_http("GET", "/other", &empty).unwrap_err().status, 404);

        // POST /api/refuse_div7a works with empty body and JSON object body.
        let route = admit_http("POST", "/api/refuse_div7a", &json_headers(&[])).unwrap();
        let reply = respond_http(&route, b"  ", "2026-12-07");
        assert_eq!(reply.status, 200);
        let body: Value = serde_json::from_str(&reply.body.unwrap()).unwrap();
        assert_eq!(body["code"], "ERR_POLICY_DIV7A_SCOPE_REFUSED");

        // Invalid JSON body or non-object body gets 400.
        assert_eq!(respond_http(&route, b"[1]", "2026-12-07").status, 400);
        assert_eq!(respond_http(&route, b"{bad", "2026-12-07").status, 400);

        // Tool validation error returns 400 with ok: false.
        let bad_reply = respond_http(&route, b"{\"extra\": 1}", "2026-12-07");
        assert_eq!(bad_reply.status, 400);
        let bad_body: Value = serde_json::from_str(&bad_reply.body.unwrap()).unwrap();
        assert_eq!(bad_body["ok"], false);

        // Expiry at SERVE_UNTIL returns 503.
        assert_eq!(respond_http(&route, b"{}", SERVE_UNTIL).status, 503);
    }

    #[test]
    fn http_admission_enforces_methods_origins_body_limit_and_media_type() {
        let empty = TestHeaders(HashMap::new());
        for (method, path, hdrs, expected) in [
            ("POST", HEALTH_PATH, &empty, 405),
            ("POST", OPENAPI_PATH, &empty, 405),
            ("DELETE", "/api/get_data_freshness", &empty, 405),
            ("POST", "/api/refuse_div7a", &empty, 415),
        ] {
            assert_eq!(admit_http(method, path, hdrs).unwrap_err().status, expected);
        }
        let ok_origin = json_headers(&[("origin", "https://duguid.com.au")]);
        let bad_origin = json_headers(&[("origin", "https://evil.example")]);
        let oversized = json_headers(&[("content-length", "20000")]);
        assert_eq!(
            admit_http("OPTIONS", "/api/get_data_freshness", &ok_origin)
                .unwrap_err()
                .status,
            204
        );
        assert_eq!(
            admit_http("OPTIONS", "/api/refuse_div7a", &bad_origin)
                .unwrap_err()
                .status,
            403
        );
        assert_eq!(
            admit_http("GET", HEALTH_PATH, &bad_origin)
                .unwrap_err()
                .status,
            403
        );
        assert_eq!(
            admit_http("POST", "/api/refuse_div7a", &oversized)
                .unwrap_err()
                .status,
            413
        );
    }

    #[test]
    fn root_server_json_satisfies_mcp_registry_2025_12_11_constraints() {
        let doc: Value = serde_json::from_str(include_str!("../../../server.json")).unwrap();
        assert_eq!(
            doc["$schema"],
            "https://static.modelcontextprotocol.io/schemas/2025-12-11/server.schema.json"
        );
        let desc = doc["description"].as_str().unwrap();
        assert!(!desc.is_empty() && desc.chars().count() <= 100, "{desc}");
        assert!(doc["version"].as_str().unwrap().split('.').count() == 3);
        let remote = &doc["remotes"][0];
        assert_eq!(remote["type"], "streamable-http");
        assert_eq!(remote["url"], "https://duguid.com.au/mcp");
        let pkg = &doc["packages"][0];
        assert_eq!(pkg["registryType"], "mcpb");
        let version = doc["version"].as_str().unwrap();
        let bundle =
            format!("aus-accounting-mcp-bundle-v{version}/aus-accounting-mcp-{version}.mcpb");
        assert!(pkg["identifier"].as_str().unwrap().ends_with(&bundle));
        assert_eq!(pkg["transport"]["type"], "stdio");
    }

    #[test]
    fn tools_json_and_openai_tools_json_match_canonical_registry_with_no_internal_leaks() {
        let empty = TestHeaders(HashMap::new());
        let expected_names: Vec<&str> = contracts::CATALOGUE["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["name"].as_str().unwrap())
            .collect();
        assert!(expected_names.contains(&"upcoming_super_deadlines"));

        let route = admit_http("GET", TOOLS_PATH, &empty).unwrap();
        let reply = respond_http(&route, b"", "2026-12-07");
        assert_eq!(reply.status, 200);
        let raw_tools = reply.body.unwrap();
        assert!(!raw_tools.contains("oracle_base"));
        assert!(!raw_tools.to_lowercase().contains("validate_tfn"));
        let canonical: Value = serde_json::from_str(&raw_tools).unwrap();
        assert_eq!(canonical["dialect"], "canonical");
        let canonical_names: Vec<&str> = canonical["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["name"].as_str().unwrap())
            .collect();
        assert_eq!(canonical_names, expected_names);

        let route = admit_http("GET", OPENAI_TOOLS_PATH, &empty).unwrap();
        let reply = respond_http(&route, b"", "2026-12-07");
        assert_eq!(reply.status, 200);
        let raw_openai = reply.body.unwrap();
        assert!(!raw_openai.contains("oracle_base"));
        assert!(!raw_openai.contains("outputSchema"));
        assert!(!raw_openai.to_lowercase().contains("validate_tfn"));
        let openai: Value = serde_json::from_str(&raw_openai).unwrap();
        assert_eq!(openai["dialect"], "openai");
        let openai_names: Vec<&str> = openai["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| {
                assert_eq!(entry["type"], "function");
                let func = entry["function"].as_object().unwrap();
                assert_eq!(func.len(), 3);
                assert!(func["description"].is_string());
                assert!(func["parameters"].is_object());
                func["name"].as_str().unwrap()
            })
            .collect();
        assert_eq!(openai_names, expected_names);
    }

    #[test]
    fn manifest_endpoints_enforce_methods_origins_and_appear_in_openapi() {
        let empty = TestHeaders(HashMap::new());
        let ok_origin = json_headers(&[("origin", "https://duguid.com.au")]);
        let bad_origin = json_headers(&[("origin", "https://evil.example")]);
        assert!(is_http_path(TOOLS_PATH));
        assert!(is_http_path(OPENAI_TOOLS_PATH));

        for path in [TOOLS_PATH, OPENAI_TOOLS_PATH] {
            let err = admit_http("POST", path, &empty).unwrap_err();
            assert_eq!(err.status, 405, "{path}");
            assert!(err.headers.iter().any(|(k, v)| *k == "allow" && v == "GET"));
            assert_eq!(
                admit_http("OPTIONS", path, &ok_origin).unwrap_err().status,
                204
            );
            assert_eq!(
                admit_http("GET", path, &bad_origin).unwrap_err().status,
                403
            );
        }

        let spec = openapi_spec();
        assert!(spec["paths"][TOOLS_PATH]["get"].is_object());
        assert!(spec["paths"][OPENAI_TOOLS_PATH]["get"].is_object());
        assert!(spec["paths"]["/api/upcoming_super_deadlines"]["post"].is_object());
        assert!(
            spec["paths"]["/api/upcoming_super_deadlines"]
                .get("get")
                .is_none()
        );
    }

    #[test]
    fn upcoming_super_deadlines_http_endpoint_handles_valid_unresolved_and_invalid_requests() {
        let empty = TestHeaders(HashMap::new());
        let err = admit_http("GET", "/api/upcoming_super_deadlines", &empty).unwrap_err();
        assert_eq!(err.status, 405);
        assert!(
            err.headers
                .iter()
                .any(|(k, v)| *k == "allow" && v == "POST")
        );

        let route =
            admit_http("POST", "/api/upcoming_super_deadlines", &json_headers(&[])).unwrap();

        let ok = respond_http(
            &route,
            br#"{"as_of_date":"2026-07-01","frequency":"fortnightly","anchor_date":"2026-07-02","count":2}"#,
            "2026-12-07",
        );
        assert_eq!(ok.status, 200);
        let parsed: Value = serde_json::from_str(&ok.body.unwrap()).unwrap();
        assert_eq!(parsed["ok"], true);
        assert_eq!(parsed["deadlines"].as_array().unwrap().len(), 2);

        let unresolved = respond_http(
            &route,
            br#"{"as_of_date":"2026-12-10","pay_dates":["2026-12-16"]}"#,
            "2026-12-07",
        );
        assert_eq!(unresolved.status, 200);
        let parsed: Value = serde_json::from_str(&unresolved.body.unwrap()).unwrap();
        assert_eq!(parsed["deadlines"][0]["status"], "UNRESOLVED");
        assert!(parsed["deadlines"][0]["due_date"].is_null());

        let out_of_range = respond_http(
            &route,
            br#"{"as_of_date":"2028-01-01","pay_dates":["2028-01-15"]}"#,
            "2026-12-07",
        );
        assert_eq!(out_of_range.status, 400);
        let parsed: Value = serde_json::from_str(&out_of_range.body.unwrap()).unwrap();
        assert_eq!(parsed["ok"], false);
        assert!(
            parsed["error"]
                .as_str()
                .unwrap()
                .contains("OUT_OF_COVERAGE")
        );
    }

    fn parse_503_error(reply: Reply) -> String {
        assert_eq!(reply.status, 503);
        let body: Value =
            serde_json::from_str(reply.body.as_deref().expect("503 reply must carry a body"))
                .expect("503 reply body must be JSON");
        assert_eq!(body["ok"], false);
        body["error"]
            .as_str()
            .expect("503 JSON must include error text")
            .to_owned()
    }

    #[test]
    fn gic_until_refuses_only_payday_deadline_with_503() {
        let payday = admit_http(
            "POST",
            "/api/calc_payday_super_deadline",
            &json_headers(&[]),
        )
        .expect("payday POST route must be admitted");
        let empty = TestHeaders(HashMap::new());
        let freshness = admit_http("GET", "/api/get_data_freshness", &empty)
            .expect("freshness GET route must be admitted");
        if GIC_UNTIL >= SERVE_UNTIL {
            let error = parse_503_error(respond_http(&payday, br#"{}"#, SERVE_UNTIL));
            assert!(error.contains(&format!("stopped answering tool calls on {SERVE_UNTIL}")));
            assert_eq!(respond_http(&freshness, b"", SERVE_UNTIL).status, 503);
            return;
        }
        let before = jiff::civil::Date::strptime("%Y-%m-%d", GIC_UNTIL)
            .expect("GIC_UNTIL must be YYYY-MM-DD")
            .yesterday()
            .expect("GIC_UNTIL must have a previous day")
            .to_string();
        assert_eq!(respond_http(&payday, br#"{}"#, &before).status, 400);
        let error = parse_503_error(respond_http(&payday, br#"{}"#, GIC_UNTIL));
        assert!(
            error.contains(&format!(
                "stopped answering calc_payday_super_deadline on {GIC_UNTIL}"
            )),
            "{error}"
        );
        assert!(error.contains(LOCAL) && error.contains("GIC rate table"));
        assert_eq!(respond_http(&freshness, b"", GIC_UNTIL).status, 200);
        let div7a = admit_http("POST", "/api/get_div7a_benchmark_rate", &json_headers(&[]))
            .expect("div7a POST route must be admitted");
        assert_eq!(respond_http(&div7a, b"{}", GIC_UNTIL).status, 400);
        let upcoming = admit_http("POST", "/api/upcoming_super_deadlines", &json_headers(&[]))
            .expect("upcoming POST route must be admitted");
        let ok = respond_http(
            &upcoming,
            br#"{"as_of_date":"2026-07-01","frequency":"fortnightly","anchor_date":"2026-07-02","count":2}"#,
            GIC_UNTIL,
        );
        assert_eq!(ok.status, 200);
    }
}
