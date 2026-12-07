// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Plain keyless HTTP endpoints (`/health`, `/openapi.json`, `/api/<tool>`) for
//! the 7 allowlisted hosted tools. Zero storage, zero logging, zero outbound
//! fetch, and TFN validation is never exposed.

use crate::{BODY_LIMIT, COMMIT, Headers, LOCAL, ORIGINS, Reply, SERVE_UNTIL};
use aus_accounting_mcp_core::contracts;
use serde_json::{Map, Value, json};

pub const HEALTH_PATH: &str = "/health";
pub const OPENAPI_PATH: &str = "/openapi.json";
pub const API_PREFIX: &str = "/api/";
/// Only non-sensitive public metadata tools are reachable via HTTP GET.
const GET_SAFE_TOOLS: [&str; 1] = ["get_data_freshness"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HttpRoute {
    Health,
    OpenApi,
    ApiGet(&'static str),
    ApiPost(String),
}

pub fn is_http_path(path: &str) -> bool {
    path == HEALTH_PATH || path == OPENAPI_PATH || path.starts_with(API_PREFIX)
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
    if path == HEALTH_PATH {
        return match method {
            "GET" | "OPTIONS" => Ok(("GET", HttpRoute::Health)),
            _ => Err(Reply::new(405, None).header("allow", "GET")),
        };
    }
    if path == OPENAPI_PATH {
        return match method {
            "GET" | "OPTIONS" => Ok(("GET", HttpRoute::OpenApi)),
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

/// Builds the JSON reply for an admitted plain HTTP route.
pub fn respond_http(route: &HttpRoute, body: &[u8], today: &str) -> Reply {
    match route {
        HttpRoute::Health => Reply::json(200, &health_payload()),
        HttpRoute::OpenApi => Reply::json(200, &openapi_spec()),
        HttpRoute::ApiGet(tool) => call_api(tool, &json!({}), today),
        HttpRoute::ApiPost(tool) => {
            let arguments = if body.iter().all(u8::is_ascii_whitespace) {
                json!({})
            } else {
                match serde_json::from_slice::<Value>(body) {
                    Ok(value) if value.is_object() => value,
                    _ => {
                        return Reply::json(
                            400,
                            &json!({"ok": false, "error": "Request body must be a JSON object"}),
                        );
                    }
                }
            };
            call_api(tool, &arguments, today)
        }
    }
}

fn call_api(tool: &str, arguments: &Value, today: &str) -> Reply {
    if today >= SERVE_UNTIL {
        return Reply::json(
            503,
            &json!({
                "ok": false,
                "error": format!(
                    "This hosted connector release stopped answering tool calls on {SERVE_UNTIL}, when the tables it was built with could be out of date. Run the local Aus Accounting MCP server instead: {LOCAL}"
                )
            }),
        );
    }
    let reply = aus_accounting_mcp_core::call(tool, arguments);
    if reply["isError"] == true {
        let message = reply["content"][0]["text"]
            .as_str()
            .unwrap_or("Tool call failed");
        Reply::json(400, &json!({"ok": false, "error": message}))
    } else {
        Reply::json(200, &reply["structuredContent"])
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
    for tool in contracts::CATALOGUE["tools"]
        .as_array()
        .into_iter()
        .flatten()
    {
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
    use std::collections::HashMap;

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
        assert_eq!(body["tool_count"], 7);
        assert_eq!(body["serve_until"], SERVE_UNTIL);

        let route = admit_http("GET", OPENAPI_PATH, &empty).unwrap();
        let reply = respond_http(&route, b"", "2026-12-07");
        assert_eq!(reply.status, 200);
        let spec: Value = serde_json::from_str(&reply.body.unwrap()).unwrap();
        assert_eq!(spec["openapi"], "3.1.0");
        assert!(spec["paths"]["/api/get_data_freshness"]["get"].is_object());
        assert!(spec["paths"]["/api/review_div7a_loan"]["post"].is_object());
        assert!(spec["paths"]["/api/review_div7a_loan"].get("get").is_none());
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
        assert_eq!(pkg["registryType"], "pypi");
        assert_eq!(pkg["identifier"], "aus-accounting-mcp");
        assert_eq!(pkg["transport"]["type"], "stdio");
    }
}
