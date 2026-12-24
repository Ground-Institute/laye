use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use qntx_grpc::plugin::proto::domain_plugin_service_server::DomainPluginService;
use qntx_grpc::plugin::proto::{
    ConfigSchemaResponse, ElementDefResponse, Empty, Endpoint, ExecuteJobRequest,
    ExecuteJobResponse, Field, HealthResponse, HttpHeader, HttpRequest, HttpResponse,
    InitializeRequest, InitializeResponse, MetadataResponse, ShutdownResponse, Sigil, SigilsFrom,
    Signum, WebSocketMessage,
};
use tokio_stream::wrappers::ReceiverStream;
use tonic::{Request, Response, Status};
use tracing::{error, info};

/// 「[Fable 5.2] The plugin's name is the last segment of its repository URL, and its Signum's name.」
pub(crate) const PLUGIN: &str = "laye";

/// "Laye is your ambassador who manages everything Ground Institute related to you."
const IS: &str = "Laye is your ambassador who manages everything Ground Institute related to you.";

/// 「[Fable 5.2] What a node says of who asks, on every request it hands a plugin.」
const PERSON: &str = "X-Qntx-Asker";
const LEVEL: &str = "X-Qntx-Asker-Level";
const CONNECTOR: &str = "X-Qntx-Asker-Label";
const CLIENT: &str = "X-Qntx-Asker-Client";
const TOKEN: &str = "X-Qntx-Asker-Did";

#[derive(Clone, Default)]
pub struct Laye {
    initialized: Arc<AtomicBool>,
}

/// "you would expect it's signum to be the only real authority on what goes in there."
///
/// "i though we are going to start with almost nothing except for like"
/// "an identity sigil"
pub(crate) fn signum() -> Signum {
    let gives = |name: &str, says: &str| Field {
        name: name.to_string(),
        says: says.to_string(),
        ..Default::default()
    };
    Signum {
        name: PLUGIN.to_string(),
        description: IS.to_string(),
        sigils: vec![Sigil {
            name: "am".to_string(),
            does: "Who is asking, as the node laye stands in front of admitted them.".to_string(),
            gives: vec![
                gives(
                    "person",
                    "The account that signed in at laye and said yes to what asks.",
                ),
                gives("level", "What the node admitted what asks as."),
                gives(
                    "connector",
                    "The name of the connector that asks, when one does.",
                ),
                gives("client", "That connector's client, by its DID."),
                gives("token", "The token asked with, by its DID."),
            ],
            http: Some(Endpoint {
                method: "GET".to_string(),
                path: format!("/api/{PLUGIN}/am"),
            }),
            ..Default::default()
        }],
        ..Default::default()
    }
}

/// 「[Fable 5.2] What the node said under one header, or nothing.」
fn said<'a>(headers: &'a [HttpHeader], name: &str) -> &'a str {
    headers
        .iter()
        .find(|h| h.name.eq_ignore_ascii_case(name))
        .and_then(|h| h.values.first())
        .map(String::as_str)
        .unwrap_or_default()
}

/// 「[Fable 5.2] Who asks, as the node said it and nothing added.」
pub(crate) fn am(headers: &[HttpHeader]) -> serde_json::Value {
    serde_json::json!({
        "person": said(headers, PERSON),
        "level": said(headers, LEVEL),
        "connector": said(headers, CONNECTOR),
        "client": said(headers, CLIENT),
        "token": said(headers, TOKEN),
    })
}

fn answered(status: i32, says: serde_json::Value) -> Result<Response<HttpResponse>, Status> {
    let (status_code, body) = match serde_json::to_vec(&says) {
        Ok(body) => (status, body),
        Err(e) => {
            error!(error = %e, "an answer did not write as JSON");
            (
                500,
                format!(r#"{{"error":"an answer did not write as JSON: {e}"}}"#).into_bytes(),
            )
        }
    };
    Ok(Response::new(HttpResponse {
        status_code,
        headers: vec![HttpHeader {
            name: "Content-Type".to_string(),
            values: vec!["application/json".to_string()],
        }],
        body,
    }))
}

#[tonic::async_trait]
impl DomainPluginService for Laye {
    async fn metadata(&self, _r: Request<Empty>) -> Result<Response<MetadataResponse>, Status> {
        Ok(Response::new(MetadataResponse {
            name: PLUGIN.to_string(),
            version: env!("CARGO_PKG_VERSION").to_string(),
            qntx_version: ">=0.1.0".to_string(),
            description: IS.to_string(),
            author: "Ground Institute".to_string(),
            license: "AGPL-3.0-or-later".to_string(),
        }))
    }

    async fn initialize(
        &self,
        request: Request<InitializeRequest>,
    ) -> Result<Response<InitializeResponse>, Status> {
        let req = request.into_inner();
        info!(namespace = ?req.config.get("namespace"), "the node initialized laye's Signum");
        self.initialized.store(true, Ordering::SeqCst);
        Ok(Response::new(InitializeResponse {
            signa: vec![signum()],
            sigils_from: SigilsFrom::Signa as i32,
            ..Default::default()
        }))
    }

    async fn health(&self, _r: Request<Empty>) -> Result<Response<HealthResponse>, Status> {
        let initialized = self.initialized.load(Ordering::SeqCst);
        Ok(Response::new(HealthResponse {
            healthy: initialized,
            message: if initialized {
                "laye's Signum is served"
            } else {
                "not initialized"
            }
            .to_string(),
            details: HashMap::from([(
                "version".to_string(),
                env!("CARGO_PKG_VERSION").to_string(),
            )]),
        }))
    }

    async fn handle_http(
        &self,
        request: Request<HttpRequest>,
    ) -> Result<Response<HttpResponse>, Status> {
        let req = request.into_inner();
        info!(method = %req.method, path = %req.path, "asked");

        // 「[Fable 5.2] A path arrives with the node's prefix and without it.」
        let path = req
            .path
            .split('?')
            .next()
            .unwrap_or_default()
            .trim_end_matches('/');
        let prefix = format!("/api/{PLUGIN}");
        let sigil = path.strip_prefix(prefix.as_str()).unwrap_or(path);

        match (req.method.as_str(), sigil) {
            ("GET", "/am") => answered(200, am(&req.headers)),
            (method, _) => answered(
                404,
                serde_json::json!({ "error": format!("laye's Signum holds no sigil at {method} {}", req.path) }),
            ),
        }
    }

    async fn execute_job(
        &self,
        request: Request<ExecuteJobRequest>,
    ) -> Result<Response<ExecuteJobResponse>, Status> {
        let req = request.into_inner();
        error!(job = %req.job_id, handler = %req.handler_name, "a job for a handler laye's Signum does not declare");
        Ok(Response::new(ExecuteJobResponse {
            success: false,
            error: format!("{PLUGIN} declares no handler '{}'", req.handler_name),
            plugin_version: env!("CARGO_PKG_VERSION").to_string(),
            ..Default::default()
        }))
    }

    type HandleWebSocketStream = ReceiverStream<Result<WebSocketMessage, Status>>;

    async fn handle_web_socket(
        &self,
        _r: Request<tonic::Streaming<WebSocketMessage>>,
    ) -> Result<Response<Self::HandleWebSocketStream>, Status> {
        Err(Status::unimplemented("laye's Signum serves no websocket"))
    }

    async fn shutdown(&self, _r: Request<Empty>) -> Result<Response<ShutdownResponse>, Status> {
        info!("laye's Signum shuts down");
        Ok(Response::new(ShutdownResponse { stopped: true }))
    }

    async fn config_schema(
        &self,
        _r: Request<Empty>,
    ) -> Result<Response<ConfigSchemaResponse>, Status> {
        Ok(Response::new(ConfigSchemaResponse {
            fields: HashMap::new(),
        }))
    }

    async fn register_elements(
        &self,
        _r: Request<Empty>,
    ) -> Result<Response<ElementDefResponse>, Status> {
        Ok(Response::new(ElementDefResponse { elements: vec![] }))
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing)]
    use super::*;

    fn told(name: &str, value: &str) -> HttpHeader {
        HttpHeader {
            name: name.to_string(),
            values: vec![value.to_string()],
        }
    }

    async fn asked(method: &str, path: &str, headers: Vec<HttpHeader>) -> (i32, serde_json::Value) {
        let answer = Laye::default()
            .handle_http(Request::new(HttpRequest {
                method: method.to_string(),
                path: path.to_string(),
                headers,
                body: vec![],
            }))
            .await
            .unwrap()
            .into_inner();
        (
            answer.status_code,
            serde_json::from_slice(&answer.body).unwrap(),
        )
    }

    // "you would expect it's signum to be the only real authority on what goes in there."
    #[tokio::test]
    async fn the_node_is_handed_one_signum_named_laye_holding_am_alone() {
        let handed = Laye::default()
            .initialize(Request::new(InitializeRequest::default()))
            .await
            .unwrap()
            .into_inner();
        assert_eq!(handed.sigils_from, SigilsFrom::Signa as i32);
        assert!(handed.http_routes.is_empty());
        assert_eq!(handed.signa.len(), 1);
        assert_eq!(handed.signa[0].name, "laye");
        let sigils: Vec<&str> = handed.signa[0]
            .sigils
            .iter()
            .map(|s| s.name.as_str())
            .collect();
        assert_eq!(sigils, ["am"]);
        let am = &handed.signa[0].sigils[0];
        assert_eq!(am.http.as_ref().unwrap().path, "/api/laye/am");
        assert!(!am.does.is_empty());
        assert!(am.gives.iter().all(|g| !g.says.is_empty()));
    }

    #[tokio::test]
    async fn am_says_who_asks_as_the_node_said_it() {
        let through_a_connector = vec![
            told("X-Qntx-Asker", "an account"),
            told("X-Qntx-Asker-Level", "CONNECTOR"),
            told("X-Qntx-Asker-Label", "laye"),
            told("X-Qntx-Asker-Client", "did:key:zclient"),
            told("X-Qntx-Asker-Did", "did:key:ztoken"),
        ];
        for path in ["/am", "/api/laye/am", "/api/laye/am/"] {
            let (status, says) = asked("GET", path, through_a_connector.clone()).await;
            assert_eq!(status, 200, "{path}");
            assert_eq!(
                says,
                serde_json::json!({
                    "person": "an account",
                    "level": "CONNECTOR",
                    "connector": "laye",
                    "client": "did:key:zclient",
                    "token": "did:key:ztoken",
                }),
                "{path}"
            );
        }
    }

    #[tokio::test]
    async fn every_field_am_gives_is_in_its_answer() {
        let (_, says) = asked("GET", "/am", vec![]).await;
        for given in &signum().sigils[0].gives {
            assert!(
                says.get(&given.name).is_some(),
                "am gives {} and did not answer it",
                given.name
            );
        }
    }

    #[tokio::test]
    async fn a_path_no_sigil_is_at_is_refused_in_words() {
        let (status, says) = asked("POST", "/api/laye/send", vec![]).await;
        assert_eq!(status, 404);
        assert_eq!(
            says["error"],
            "laye's Signum holds no sigil at POST /api/laye/send"
        );
    }
}
