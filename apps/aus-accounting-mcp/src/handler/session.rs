// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use std::{
    borrow::Cow,
    pin::Pin,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
};

use rmcp::{ErrorData, RoleServer, ServerHandler, model::*, service::RequestContext};
use serde_json::{Value, json};

use super::SessionServer;

/// The SDK validates inline versions before dispatch. Python's modern lifecycle
/// advertises only its modern revision; its legacy handshake supports four more.
/// Keep the SDK's dispatch and checks, adapting only that error's advertised list.
pub struct AccountingService {
    server: SessionServer,
    bootstrap: Arc<AtomicBool>,
    subscriptions: AtomicUsize,
}

impl AccountingService {
    pub fn new() -> Self {
        Self {
            server: SessionServer::new(),
            bootstrap: Arc::new(AtomicBool::new(true)),
            subscriptions: AtomicUsize::new(0),
        }
    }

    pub fn session_hash(&self) -> &str {
        self.server.session_hash()
    }

    pub fn call(&self, name: &str, arguments: &Value) -> Value {
        self.server.call(name, arguments)
    }
}

impl Default for AccountingService {
    fn default() -> Self {
        Self::new()
    }
}
pub fn stdio() -> (
    AccountingService,
    impl rmcp::transport::Transport<RoleServer, Error = std::io::Error>,
) {
    let service = AccountingService::new();
    let bootstrap = service.bootstrap.clone();
    let (read, write) = rmcp::transport::stdio();
    let transport = BootstrapTransport {
        inner: rmcp::transport::async_rw::AsyncRwTransport::new(read, write),
        bootstrap,
        pending: None,
        era: None,
        rejection: None,
    };
    (service, transport)
}

fn metadata_message(meta: &RequestMetaObject, present: bool) -> Option<String> {
    if !present {
        return Some("params._meta must be an object carrying the required 'io.modelcontextprotocol/protocolVersion' and 'io.modelcontextprotocol/clientCapabilities' envelope keys".into());
    }
    let missing = [
        "io.modelcontextprotocol/protocolVersion",
        "io.modelcontextprotocol/clientCapabilities",
    ]
    .into_iter()
    .filter(|key| !meta.contains_key(*key))
    .collect::<Vec<_>>();
    if !missing.is_empty() {
        return Some(format!(
            "params._meta is missing the required envelope key(s): {}",
            missing.join(", ")
        ));
    }
    if !meta["io.modelcontextprotocol/protocolVersion"].is_string() {
        return Some("the protocol-version envelope value must be a string".into());
    }
    None
}
fn method_not_found(method: &str) -> ErrorData {
    ErrorData::new(
        ErrorCode::METHOD_NOT_FOUND,
        "Method not found",
        Some(json!(method)),
    )
}
/// pydantic's refusal of a request body, as the Python server sends it.
fn invalid_request_parameters() -> ErrorData {
    ErrorData::invalid_params("Invalid request parameters", Some(json!("")))
}
/// The methods Python's 2026-07-28 surface defines; it refuses any other method
/// before it validates the body.
fn modern_method(request: &ClientRequest) -> bool {
    matches!(
        request,
        ClientRequest::CompleteRequest(_)
            | ClientRequest::GetPromptRequest(_)
            | ClientRequest::ListPromptsRequest(_)
            | ClientRequest::ListResourcesRequest(_)
            | ClientRequest::ReadResourceRequest(_)
            | ClientRequest::ListResourceTemplatesRequest(_)
            | ClientRequest::DiscoverRequest(_)
            | ClientRequest::SubscriptionsListenRequest(_)
            | ClientRequest::CallToolRequest(_)
            | ClientRequest::ListToolsRequest(_)
    )
}
/// Preserve one original bootstrap error that rmcp emits before service dispatch.
/// Only a legacy-era request reaches rmcp with incomplete 2026-07-28 metadata:
/// `Era::rejection` refuses every modern one first.
pub(super) struct BootstrapError {
    id: RequestId,
    custom: Option<String>,
}
pub(super) type PendingSend<E> = Pin<Box<dyn Future<Output = Result<(), E>> + Send>>;
pub(super) struct BootstrapTransport<T: rmcp::transport::Transport<RoleServer>> {
    pub(super) inner: T,
    pub(super) bootstrap: Arc<AtomicBool>,
    pub(super) pending: Option<BootstrapError>,
    pub(super) era: Option<Era>,
    // receive() is selected alongside other SDK events. Keep a consumed
    // request's response future here so cancellation cannot discard it.
    pub(super) rejection: Option<PendingSend<T::Error>>,
}
#[derive(Clone, Copy)]
pub(super) enum Era {
    Legacy,
    Modern,
}
const VERSION_META: &str = "io.modelcontextprotocol/protocolVersion";
impl Era {
    fn opened_by(request: &ClientRequest) -> Self {
        if !matches!(request, ClientRequest::InitializeRequest(_))
            && request.get_meta().contains_key(VERSION_META)
        {
            Self::Modern
        } else {
            Self::Legacy
        }
    }
    fn rejection(self, request: &ClientRequest, present: bool) -> Option<ErrorData> {
        match (self, request) {
            (Self::Modern, ClientRequest::InitializeRequest(request)) => Some(ErrorData::new(
                ErrorCode(-32022),
                "connection is serving the 2026-07-28 protocol; the initialize handshake is not accepted",
                Some(
                    json!({"supported":["2026-07-28"],"requested":request.params.protocol_version}),
                ),
            )),
            (Self::Legacy, request)
                if !matches!(request, ClientRequest::InitializeRequest(_))
                    && request.get_meta().contains_key(VERSION_META) =>
            {
                Some(ErrorData::new(
                    ErrorCode::INVALID_REQUEST,
                    "this connection serves the handshake protocol era; requests carrying the 2026-07-28 envelope are not accepted on it",
                    None,
                ))
            }
            (Self::Modern, request) => {
                let meta = request.get_meta();
                if let Some(message) = metadata_message(meta, present) {
                    return Some(ErrorData::invalid_params(message, None));
                }
                if meta[VERSION_META] != "2026-07-28" {
                    return Some(ErrorData::new(
                        ErrorCode(-32022),
                        "Unsupported protocol version",
                        Some(json!({"supported":["2026-07-28"],"requested":meta[VERSION_META]})),
                    ));
                }
                // rmcp permits ping during bootstrap; Python's modern era has
                // already removed that method, including before discovery.
                if matches!(request, ClientRequest::PingRequest(_)) {
                    return Some(method_not_found("ping"));
                }
                // Capabilities that are present but not an object fail pydantic's
                // body validation, which runs only for a method the surface defines.
                if meta.client_capabilities().is_none() {
                    return Some(if modern_method(request) {
                        invalid_request_parameters()
                    } else {
                        method_not_found(request.method())
                    });
                }
                None
            }
            // Python's legacy surfaces define no server/discover, whatever its _meta holds.
            (Self::Legacy, ClientRequest::DiscoverRequest(_)) => {
                Some(method_not_found("server/discover"))
            }
            _ => None,
        }
    }
}
fn record_bootstrap<T: rmcp::transport::Transport<RoleServer>>(
    transport: &mut BootstrapTransport<T>,
    request: &JsonRpcRequest<ClientRequest>,
) {
    if transport.bootstrap.load(Ordering::Relaxed)
        && !request
            .request
            .get_meta()
            .missing_required_keys(&ProtocolVersion::V_2026_07_28)
            .is_empty()
        && !matches!(
            request.request,
            ClientRequest::InitializeRequest(_) | ClientRequest::PingRequest(_)
        )
    {
        transport.pending = Some(BootstrapError {
            id: request.id.clone(),
            custom: legacy_method(&request.request),
        });
    }
}

impl<T: rmcp::transport::Transport<RoleServer>> rmcp::transport::Transport<RoleServer>
    for BootstrapTransport<T>
{
    type Error = T::Error;
    fn send(
        &mut self,
        mut message: ServerJsonRpcMessage,
    ) -> impl Future<Output = Result<(), Self::Error>> + Send + 'static {
        if let ServerJsonRpcMessage::Error(error) = &mut message
            && self
                .pending
                .as_ref()
                .is_some_and(|p| Some(&p.id) == error.id.as_ref())
        {
            // rmcp answers a pending request in its bootstrap loop, before any
            // dispatch, always with its -32602 missing-metadata error.
            error.error = match self.pending.take().unwrap().custom {
                Some(method) => method_not_found(&method),
                None => invalid_request_parameters(),
            };
        }
        self.inner.send(message)
    }
    async fn receive(&mut self) -> Option<ClientJsonRpcMessage> {
        loop {
            if let Some(sending) = self.rejection.as_mut() {
                let sent = sending.await.is_ok();
                self.rejection = None;
                if !sent {
                    return None;
                }
            }
            let mut message = self.inner.receive().await?;
            if let ClientJsonRpcMessage::Request(request) = &mut message {
                let present = request
                    .request
                    .extensions()
                    .get::<RequestMetaObject>()
                    .is_some();
                let era = *self
                    .era
                    .get_or_insert_with(|| Era::opened_by(&request.request));
                if let Some(error) = era.rejection(&request.request, present) {
                    self.rejection = Some(Box::pin(
                        self.inner
                            .send(ServerJsonRpcMessage::error(error, Some(request.id.clone()))),
                    ));
                    continue;
                }
                record_bootstrap(self, request);
            }
            return Some(message);
        }
    }
    fn close(&mut self) -> impl Future<Output = Result<(), Self::Error>> + Send {
        // A parked send may own the writer mutex while flushing. Release it
        // before close tries to acquire that same mutex during SDK shutdown.
        self.rejection.take();
        self.inner.close()
    }
}
/// A slot belongs to the request future, so aborting or dropping that future
/// releases it even when cancellation bypasses the handler's normal return.
struct SubscriptionSlot<'a>(&'a AtomicUsize);
impl SubscriptionSlot<'_> {
    fn reserve(count: &AtomicUsize) -> Result<SubscriptionSlot<'_>, ErrorData> {
        count
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |n| {
                (n < 1024).then_some(n + 1)
            })
            .map(|_| SubscriptionSlot(count))
            .map_err(|_| {
                ErrorData::new(
                    ErrorCode::INTERNAL_ERROR,
                    "Subscription limit reached",
                    None,
                )
            })
    }
}
impl Drop for SubscriptionSlot<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}
fn legacy_method(request: &ClientRequest) -> Option<String> {
    match request {
        ClientRequest::ListToolsRequest(_)
        | ClientRequest::CallToolRequest(_)
        | ClientRequest::ListResourcesRequest(_)
        | ClientRequest::ListResourceTemplatesRequest(_)
        | ClientRequest::ReadResourceRequest(_)
        | ClientRequest::ListPromptsRequest(_)
        | ClientRequest::GetPromptRequest(_) => None,
        _ => Some(request.method().to_owned()),
    }
}

fn rewrite(result: &mut Result<ServerResult, ErrorData>, method: &str) {
    if let Err(error) = &mut *result
        && error.code == ErrorCode::METHOD_NOT_FOUND
    {
        *error = method_not_found(method);
    }
}

impl rmcp::service::Service<RoleServer> for AccountingService {
    async fn handle_request(
        &self,
        request: ClientRequest,
        context: RequestContext<RoleServer>,
    ) -> Result<ServerResult, ErrorData> {
        if !matches!(request, ClientRequest::DiscoverRequest(_)) {
            self.bootstrap.store(false, Ordering::Relaxed);
        }
        let method = request.method().to_owned();
        let _slot = if matches!(request, ClientRequest::SubscriptionsListenRequest(_))
            && context.meta.protocol_version().as_ref() == Some(&ProtocolVersion::V_2026_07_28)
        {
            Some(SubscriptionSlot::reserve(&self.subscriptions)?)
        } else {
            None
        };
        let mut result =
            rmcp::service::Service::handle_request(&self.server, request, context).await;
        rewrite(&mut result, &method);
        result
    }
    async fn handle_notification(
        &self,
        notification: ClientNotification,
        context: rmcp::service::NotificationContext<RoleServer>,
    ) -> Result<(), ErrorData> {
        rmcp::service::Service::handle_notification(&self.server, notification, context).await
    }
    fn get_info(&self) -> ServerConfig {
        ServerHandler::get_info(&self.server)
    }
    fn supported_protocol_versions(&self) -> Cow<'static, [ProtocolVersion]> {
        ServerHandler::supported_protocol_versions(&self.server)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_session_wrapper_advertises_the_server_identity() {
        let service = AccountingService::default();
        let info = serde_json::to_value(rmcp::service::Service::get_info(&service)).unwrap();
        assert_eq!(info["serverInfo"]["name"], "aus-accounting-mcp");
        assert_eq!(info["serverInfo"]["version"], crate::VERSION);
        assert_eq!(info["capabilities"]["resources"]["subscribe"], true);
    }

    #[test]
    fn concurrent_sessions_preserve_isolated_audit_session_hashes() {
        let dir = std::env::temp_dir().join(format!("aus-mcp-concurrent-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("audit.jsonl");
        let _ = std::fs::remove_file(&path);

        crate::audit_log::configure(path.clone()).unwrap();
        let session_a = AccountingService::new();
        let session_b = AccountingService::new();
        assert_ne!(session_a.session_hash(), session_b.session_hash());

        let r1 = session_a.call("refuse_div7a", &json!({}));
        let r2 = session_b.call("refuse_div7a", &json!({"unexpected": 1}));
        let r3 = session_a.call("refuse_div7a", &json!({}));
        crate::audit_log::clear();

        assert_eq!(r1["isError"], false);
        assert_eq!(r2["isError"], true);
        assert_eq!(r3["isError"], false);

        let lines: Vec<Value> = std::fs::read_to_string(&path)
            .unwrap()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0]["session_hash"], session_a.session_hash());
        assert_eq!(lines[0]["outcome"], "ok");
        assert_eq!(lines[1]["session_hash"], session_b.session_hash());
        assert_eq!(lines[1]["outcome"], "error");
        assert_eq!(lines[2]["session_hash"], session_a.session_hash());
        assert_eq!(lines[2]["outcome"], "ok");
        assert_ne!(
            lines[0]["session_hash"],
            crate::audit_log::opaque_hash("stdio")
        );

        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_dir(&dir);
    }
}
