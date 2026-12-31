// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! The Worker stores no request logs and makes no outbound requests.

use crate::{
    BODY_LIMIT, Reply, admit, allow_origin,
    http_api::{HttpRoute, admit_http, is_http_path, respond_http},
    respond, served_path, today,
};
use futures_util::StreamExt;
use worker::{
    AnalyticsEngineDataPointBuilder, Context, Date, Env, Request, Response, Result, event,
};

struct Incoming<'a>(&'a worker::Headers);

impl crate::Headers for Incoming<'_> {
    fn get(&self, name: &str) -> Option<String> {
        self.0.get(name).ok().flatten()
    }
}

fn send(reply: Reply) -> Result<Response> {
    let response = match reply.body {
        Some(body) => Response::from_bytes(body.into_bytes())?,
        None => Response::empty()?,
    };
    let mut response = response.with_status(reply.status);
    let headers = response.headers_mut();
    for (name, value) in reply.headers {
        headers.set(name, &value)?;
    }
    Ok(response)
}

/// The body, or `None` once it passes `BODY_LIMIT` bytes.
async fn bounded(request: &mut Request) -> Result<Option<Vec<u8>>> {
    let mut bytes = Vec::new();
    let mut stream = request.stream()?;
    while let Some(chunk) = stream.next().await {
        let chunk = chunk?;
        if chunk.len() > BODY_LIMIT - bytes.len() {
            return Ok(None);
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(Some(bytes))
}

#[event(fetch)]
async fn fetch(mut request: Request, env: Env, _context: Context) -> Result<Response> {
    let reply = handle(&mut request, &env).await?;
    let limited = reply.status == 429;
    let usage = reply.usage;
    let bytes = reply.body.as_ref().map_or(0, String::len);
    let response = send(allow_origin(reply, &Incoming(request.headers())))?;
    if (limited || usage.is_some())
        && let Ok(counter) = env.analytics_engine("COUNTER")
    {
        let point = AnalyticsEngineDataPointBuilder::new();
        if limited {
            let address = request.headers().get("cf-connecting-ip").ok().flatten();
            let _ = point
                .indexes(["rate_limited"])
                .blobs([crate::usage::range(address.as_deref())])
                .write_to(&counter);
        } else if let Some((tool, ok)) = usage {
            let _ = point
                .indexes([tool])
                .blobs([if ok { "success" } else { "failure" }])
                .doubles([bytes as f64])
                .write_to(&counter);
        }
    }
    Ok(response)
}

async fn check_rate_limit(request: &Request, env: &Env) -> Result<Option<Reply>> {
    // Fails closed: a missing or failing limiter refuses the request.
    let address = request
        .headers()
        .get("cf-connecting-ip")?
        .unwrap_or_default();
    let admitted = match env.rate_limiter("LIMITER") {
        Ok(limiter) => limiter.limit(address).await.map(|outcome| outcome.success),
        Err(error) => Err(error),
    };
    match admitted {
        Ok(true) => Ok(None),
        Ok(false) => Ok(Some(Reply::new(429, None).header("retry-after", "60"))),
        Err(_) => Ok(Some(Reply::new(503, None))),
    }
}

async fn handle(request: &mut Request, env: &Env) -> Result<Reply> {
    let url = request.url()?;
    let path = url.path();
    if is_http_path(path) {
        let route = match admit_http(
            request.method().as_ref(),
            path,
            &Incoming(request.headers()),
        ) {
            Ok(route) => route,
            Err(reply) => return Ok(reply),
        };
        if let Some(reply) = check_rate_limit(request, env).await? {
            return Ok(reply);
        }
        let body = if matches!(route, HttpRoute::ApiPost(_)) {
            let Some(bytes) = bounded(request).await? else {
                return Ok(Reply::new(413, None));
            };
            bytes
        } else {
            Vec::new()
        };
        let today = today(Date::now().as_millis());
        return Ok(respond_http(&route, &body, &today));
    }
    let var = env.var("MCP_PATH").ok().map(|var| var.to_string());
    if let Err(reply) = admit(
        request.method().as_ref(),
        path,
        served_path(var.as_deref()),
        &Incoming(request.headers()),
    ) {
        return Ok(reply);
    }
    if let Some(reply) = check_rate_limit(request, env).await? {
        return Ok(reply);
    }
    let Some(body) = bounded(request).await? else {
        return Ok(Reply::new(413, None));
    };
    let today = today(Date::now().as_millis());
    let reply = respond(&body, &Incoming(request.headers()), &today);
    Ok(with_test_version(reply, path, env))
}

fn with_test_version(mut reply: Reply, path: &str, env: &Env) -> Reply {
    if path == crate::TEST_PATH
        && let Ok(metadata) = env.object_var::<serde_json::Value>("CF_VERSION_METADATA")
        && let Some(id) = metadata["id"].as_str()
    {
        reply = reply.header("x-connector-test-version", id);
    }
    reply
}
