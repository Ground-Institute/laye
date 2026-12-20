// "check the proto that's being created for rns"
// "utlimately it needs to be remote notification service"
// "i am saying it sthe agent name"

//! 「[Opus 5.5] remote-notification-service, as laye calls it, by its contract (proto/rns/v1/rns.proto, as」
//! 「[Opus 5.5] teranos/ios-common has it): what a session asks its person starts an activity named for its」
//! 「[Opus 5.5] agent, and what became of it ends that start. laye says both as the activity CLI says them」
//! 「[Opus 5.5] (teranos/ios-common, activity/source/activity.d), so the island draws laye's as it draws the CLI's.」

use std::sync::Arc;
use std::time::Duration;

use base64::Engine;
use bytes::Bytes;
use http_body_util::{BodyExt, Full};
use hyper::{Request, StatusCode};
use prost::Message;
use sacred_error::Error;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[allow(clippy::all, clippy::pedantic)]
pub mod v1 {
    include!(concat!(env!("OUT_DIR"), "/rns.v1.rs"));
}

/// 「[Opus 5.5] Where the contract's calls are: Connect names each by its service and its method.」
const ACTIVITY_SERVICE: &str = "/rns.v1.ActivityService/";

// "for the activity cli specifically the default is 25 minutes."
// "if it expires, its gone, and you would need to do activity start again"
/// 「[Opus 5.5] How long a start lasts, as the CLI's: the service ends it then, answered or not.」
pub const LASTS: u64 = 25 * 60;

/// 「[Opus 5.5] The phone the CLI starts on when none is named (activity.d, phoneDefault).」
const PHONE: &str = "operator";

/// 「[Opus 5.5] The catalog the island's surface is of, as the CLI names it (activity.d, catalog).」
const CATALOG: &str = "https://github.com/teranos/elements/blob/main/catalog/v1/catalog.json";

/// 「[Opus 5.5] How long the service is waited for, each call.」
const WAIT: Duration = Duration::from_secs(15);

/// 「[Opus 5.5] Where each start laye made is kept, by the id of the question it was made for, until it is」
/// 「[Opus 5.5] ended or past its time.」
pub const STARTED: &str = "/island/rns/";

/// 「[Opus 5.5] The service, as laye.toml names it: [rns] origin, and the phone it starts on.」
#[derive(Clone, Debug, Deserialize)]
pub struct RnsAt {
    /// 「[Opus 5.5] The service's origin, which laye's signature is for:」
    /// 「[Opus 5.5] https://gslfpfzwf4dls5ske3sdxu5i4m0wpmnf.lambda-url.eu-central-1.on.aws.」
    pub origin: String,
    #[serde(default = "phone")]
    pub phone: String,
}

fn phone() -> String {
    PHONE.to_string()
}

/// 「[Opus 5.5] A start laye made, as it is kept: the activity, the service's name of the start, and when the」
/// 「[Opus 5.5] service ends it, in unix seconds.」
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Started {
    pub activity: String,
    pub start: String,
    pub ends: u64,
}

/// 「[Opus 5.5] The service, reached over https, or over plain http where its origin says so.」
pub struct Rns {
    origin: String,
    host: String,
    port: u16,
    tls: Option<tokio_rustls::TlsConnector>,
    phone: String,
}

impl Rns {
    /// 「[Opus 5.5] The service at at.origin.」
    ///
    /// 「[Opus 5.5] # Errors」
    ///
    /// 「[Opus 5.5] Where the origin is not one, or TLS is not set up.」
    pub fn new(at: &RnsAt) -> Result<Self, String> {
        let origin = at.origin.trim_end_matches('/').to_string();
        let (secure, rest) = if let Some(rest) = origin.strip_prefix("https://") {
            (true, rest)
        } else if let Some(rest) = origin.strip_prefix("http://") {
            (false, rest)
        } else {
            return Err(format!(
                "remote-notification-service is asked at an http or https origin, and {origin} is neither"
            ));
        };
        let (host, port) = match rest.rsplit_once(':') {
            Some((host, port)) => (
                host.to_string(),
                port.parse()
                    .map_err(|e| format!("{origin} names no port: {e}"))?,
            ),
            None => (rest.to_string(), if secure { 443 } else { 80 }),
        };
        let tls = if secure {
            let mut roots = rustls::RootCertStore::empty();
            roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
            let mut config = rustls::ClientConfig::builder_with_provider(Arc::new(
                rustls::crypto::ring::default_provider(),
            ))
            .with_safe_default_protocol_versions()
            .map_err(|e| format!("TLS for {origin} was not set up: {e}"))?
            .with_root_certificates(roots)
            .with_no_client_auth();
            config.alpn_protocols = vec![b"http/1.1".to_vec()];
            Some(tokio_rustls::TlsConnector::from(Arc::new(config)))
        } else {
            None
        };
        Ok(Self {
            origin,
            host,
            port,
            tls,
            phone: at.phone.clone(),
        })
    }

    /// 「[Opus 5.5] The service's origin: what laye's signature is for.」
    pub fn origin(&self) -> &str {
        &self.origin
    }

    // "the activity will be derived from the Agent name"
    // "word: T-REX"
    // "i want it to be possible to for an agent to just type activity start, no input required, and for text to always go in via feed"
    /// 「[Opus 5.5] Starts the activity of name, the agent's, on laye's phone at now: its name is its activity,」
    /// 「[Opus 5.5] word and title, and it ends LASTS after. Whether name is a word the island takes is the」
    /// 「[Opus 5.5] service's to say. What was kept of it, or the Error the service or the way to it answered.」
    ///
    /// 「[Opus 5.5] # Errors」
    ///
    /// 「[Opus 5.5] The service's refusal as it made it, or laye's where the service was not reached.」
    pub async fn start(&self, signed: String, name: &str, now: u64) -> Result<Started, Error> {
        let ends = now + LASTS;
        let asked = starting(name, &self.phone, now);
        let said: v1::StartResponse = self
            .call(
                "Start",
                signed,
                &asked,
                &format!("{name}'s activity was not started"),
            )
            .await?;
        Ok(Started {
            activity: name.to_string(),
            start: said.start,
            ends,
        })
    }

    /// 「[Opus 5.5] Ends the start kept, at now: what it displays last is the agent's name, with no time left.」
    ///
    /// 「[Opus 5.5] # Errors」
    ///
    /// 「[Opus 5.5] The service's refusal as it made it, or laye's where the service was not reached.」
    pub async fn end(&self, signed: String, kept: &Started, now: u64) -> Result<(), Error> {
        let asked = ending(&kept.activity, &kept.start, now);
        let _: v1::EndResponse = self
            .call(
                "End",
                signed,
                &asked,
                &format!("{}'s activity was not ended", kept.activity),
            )
            .await?;
        Ok(())
    }

    /// 「[Opus 5.5] One call of the contract, said in protobuf as Connect says it. A refusal is the Error the」
    /// 「[Opus 5.5] service carried in it, received as it was made; any other answer is kept whole in laye's own.」
    async fn call<A: Message + Default>(
        &self,
        method: &str,
        signed: String,
        asked: &impl Message,
        title: &str,
    ) -> Result<A, Error> {
        let surface = format!("{}{ACTIVITY_SERVICE}{method}", self.origin);
        let (status, body) = tokio::time::timeout(
            WAIT,
            self.sent(
                &format!("{ACTIVITY_SERVICE}{method}"),
                signed,
                asked.encode_to_vec(),
            ),
        )
        .await
        .map_err(|elapsed| format!("{} did not answer: {elapsed}", self.origin))
        .and_then(|sent| sent)
        .map_err(|why| crate::made(502, title.to_string(), format!("{surface}: {why}")))?;
        if status == StatusCode::OK {
            return A::decode(body.as_ref()).map_err(|e| {
                crate::made(
                    502,
                    title.to_string(),
                    format!("{surface} answered 200 with no {method}Response: {e}"),
                )
            });
        }
        Err(refused(&surface, &body).pass(format!("{title}: {surface} answered {status}")))
    }

    async fn sent(
        &self,
        path: &str,
        signed: String,
        body: Vec<u8>,
    ) -> Result<(StatusCode, Bytes), String> {
        let at = (self.host.as_str(), self.port);
        let tcp = tokio::net::TcpStream::connect(at)
            .await
            .map_err(|e| format!("{} was not reached: {e}", self.origin))?;
        let host =
            if self.tls.is_some() && self.port == 443 || self.tls.is_none() && self.port == 80 {
                self.host.clone()
            } else {
                format!("{}:{}", self.host, self.port)
            };
        let req = Request::post(path)
            .header(hyper::header::HOST, host)
            .header(hyper::header::CONTENT_TYPE, "application/proto")
            .header("connect-protocol-version", "1")
            .header(hyper::header::AUTHORIZATION, signed)
            .body(Full::new(Bytes::from(body)))
            .map_err(|e| format!("the request to {} was not made: {e}", self.origin))?;
        match &self.tls {
            Some(tls) => {
                let name = rustls::pki_types::ServerName::try_from(self.host.clone())
                    .map_err(|e| format!("{} is no name: {e}", self.host))?;
                let tls = tls
                    .connect(name, tcp)
                    .await
                    .map_err(|e| format!("TLS with {} did not begin: {e}", self.host))?;
                exchanged(hyper_util::rt::TokioIo::new(tls), req, &self.origin).await
            }
            None => exchanged(hyper_util::rt::TokioIo::new(tcp), req, &self.origin).await,
        }
    }
}

async fn exchanged<T>(
    io: T,
    req: Request<Full<Bytes>>,
    origin: &str,
) -> Result<(StatusCode, Bytes), String>
where
    T: hyper::rt::Read + hyper::rt::Write + Unpin + Send + 'static,
{
    let (mut sender, conn) = hyper::client::conn::http1::handshake(io)
        .await
        .map_err(|e| format!("HTTP with {origin} did not begin: {e}"))?;
    let origin_ended = origin.to_string();
    tokio::spawn(async move {
        if let Err(e) = conn.await {
            eprintln!("laye-front: the connection to {origin_ended} ended: {e}");
        }
    });
    let resp = sender
        .send_request(req)
        .await
        .map_err(|e| format!("{origin} did not answer: {e}"))?;
    let status = resp.status();
    let body = resp
        .into_body()
        .collect()
        .await
        .map_err(|e| format!("{origin}'s answer did not arrive: {e}"))?
        .to_bytes();
    Ok((status, body))
}

/// 「[Opus 5.5] What a start asks of the service, at now in unix seconds, as the CLI's starting.」
pub fn starting(name: &str, phone: &str, now: u64) -> v1::StartRequest {
    let due = now + LASTS;
    v1::StartRequest {
        activity: name.to_string(),
        phone: phone.to_string(),
        word: name.to_string(),
        title: name.to_string(),
        body: format!("{name} started"),
        a2ui: vec![structed(&surface(name, due))],
        // "When the time expires, it's gone"
        ends: Some(prost_types::Timestamp {
            seconds: i64::try_from(due).unwrap_or(i64::MAX),
            nanos: 0,
        }),
    }
}

/// 「[Opus 5.5] What an end asks of the service, at now in unix seconds, as the CLI's ending: what it」
/// 「[Opus 5.5] displays last is the agent's name, with no time left.」
pub fn ending(name: &str, start: &str, now: u64) -> v1::EndRequest {
    v1::EndRequest {
        activity: name.to_string(),
        a2ui: vec![structed(&surface(name, now))],
        unanswered: String::new(),
        start: start.to_string(),
    }
}

/// 「[Opus 5.5] The island's A2UI surface, as the CLI's surface with nothing fed: the Pill's title is the」
/// 「[Opus 5.5] agent's name, and it is due at due.」
pub fn surface(name: &str, due: u64) -> Value {
    let waits = format!("activity/{name}");
    json!({
        "version": "1.0",
        "createSurface": {
            "surfaceId": waits,
            "catalogId": CATALOG,
            "components": [
                { "id": "root", "component": "Pill", "child": "waits", "title": { "@path": "/title" } },
                {
                    "id": "waits",
                    "component": "Approval",
                    "checks": [],
                    "value": { "@path": "/stands" },
                    "says": "",
                    "options": [],
                    "title": name,
                    "action": {
                        "event": {
                            "name": "decided",
                            "context": { "stands": { "@path": "/stands" }, "waits": waits },
                        },
                    },
                },
            ],
            "dataModel": { "title": name },
            "metadata": { "due": due },
        },
    })
}

/// 「[Opus 5.5] A JSON object as google.protobuf.Struct; anything else is an empty one.」
fn structed(v: &Value) -> prost_types::Struct {
    prost_types::Struct {
        fields: v
            .as_object()
            .map(|o| o.iter().map(|(k, v)| (k.clone(), valued(v))).collect())
            .unwrap_or_default(),
    }
}

fn valued(v: &Value) -> prost_types::Value {
    use prost_types::value::Kind;
    prost_types::Value {
        kind: Some(match v {
            Value::Null => Kind::NullValue(0),
            Value::Bool(b) => Kind::BoolValue(*b),
            Value::Number(n) => Kind::NumberValue(n.as_f64().unwrap_or_default()),
            Value::String(s) => Kind::StringValue(s.clone()),
            Value::Array(a) => Kind::ListValue(prost_types::ListValue {
                values: a.iter().map(valued).collect(),
            }),
            Value::Object(_) => Kind::StructValue(structed(v)),
        }),
    }
}

fn json_of(v: &prost_types::Value) -> Value {
    use prost_types::value::Kind;
    match &v.kind {
        None | Some(Kind::NullValue(_)) => Value::Null,
        Some(Kind::BoolValue(b)) => Value::Bool(*b),
        Some(Kind::NumberValue(n)) => {
            serde_json::Number::from_f64(*n).map_or(Value::Null, Value::Number)
        }
        Some(Kind::StringValue(s)) => Value::String(s.clone()),
        Some(Kind::ListValue(l)) => Value::Array(l.values.iter().map(json_of).collect()),
        Some(Kind::StructValue(s)) => Value::Object(
            s.fields
                .iter()
                .map(|(k, v)| (k.clone(), json_of(v)))
                .collect(),
        ),
    }
}

/// 「[Opus 5.5] google.rpc.ErrorInfo, which the contract's refusals carry beside the Error (rns.proto): only」
/// 「[Opus 5.5] its reason and domain are read.」
#[derive(Clone, PartialEq, Message)]
struct ErrorInfo {
    #[prost(string, tag = "1")]
    reason: String,
    #[prost(string, tag = "2")]
    domain: String,
}

/// 「[Opus 5.5] Connect's error, as it comes over HTTP: its details each a message in base64.」
#[derive(Deserialize)]
struct ConnectError {
    #[serde(default)]
    message: String,
    #[serde(default)]
    details: Vec<ConnectDetail>,
}

#[derive(Deserialize)]
struct ConnectDetail {
    #[serde(rename = "type", default)]
    kind: String,
    #[serde(default)]
    value: String,
}

// "The ERROR is never collapsed, dropped, swallowed, truncated or suppressed;"
/// 「[Opus 5.5] The Error the service refused with, as it made it: Connect's error said as A2A's, which is」
/// 「[Opus 5.5] how sacred-error writes an Error into a google.protobuf.Struct. An answer that is not」
/// 「[Opus 5.5] Connect's error is kept whole, in laye's Error of it.」
pub fn refused(surface: &str, body: &[u8]) -> Error {
    let Ok(said) = serde_json::from_slice::<ConnectError>(body) else {
        return crate::HERE.receive_bytes(surface, body);
    };
    let unpadded = base64::engine::GeneralPurpose::new(
        &base64::alphabet::STANDARD,
        base64::engine::GeneralPurposeConfig::new()
            .with_decode_padding_mode(base64::engine::DecodePaddingMode::Indifferent),
    );
    let details: Vec<Value> = said
        .details
        .iter()
        .map(|d| {
            let bytes = unpadded.decode(&d.value).unwrap_or_default();
            match d.kind.as_str() {
                "google.protobuf.Struct" => match prost_types::Struct::decode(bytes.as_slice()) {
                    Ok(whole) => {
                        let mut carried = serde_json::Map::new();
                        carried.insert("@type".into(), sacred_error::A2A_STRUCT.into());
                        for (k, v) in &whole.fields {
                            carried.insert(k.clone(), json_of(v));
                        }
                        Value::Object(carried)
                    }
                    Err(_) => json!({ "@type": sacred_error::A2A_STRUCT, "value": d.value }),
                },
                "google.rpc.ErrorInfo" => match ErrorInfo::decode(bytes.as_slice()) {
                    Ok(info) => json!({
                        "@type": sacred_error::A2A_ERROR_INFO,
                        "reason": info.reason,
                        "domain": info.domain,
                    }),
                    Err(_) => json!({ "@type": sacred_error::A2A_ERROR_INFO, "value": d.value }),
                },
                other => {
                    json!({ "@type": format!("type.googleapis.com/{other}"), "value": d.value })
                }
            }
        })
        .collect();
    let a2a = json!({ "message": said.message, "details": details });
    crate::HERE.receive_a2a(surface, &a2a.to_string())
}

/// 「[Opus 5.5] Whether a refusal leaves the start to be ended again later: the service said nothing was」
/// 「[Opus 5.5] done and the same call may be made again, or it was not reached. Any other refusal ends it」
/// 「[Opus 5.5] here; its Error says why.」
pub fn again(failure: &Error) -> bool {
    match failure.code() {
        Some(code) if code.domain == "remote-notification-service" => code.reason == "REASON_AGAIN",
        _ => true,
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::let_underscore_must_use
)]
mod tests {
    use super::*;
    use tokio::sync::mpsc;

    /// 「[Opus 5.5] What the service answered an unsigned Start with, 2026-12-20 22:03:33 UTC, as it came.」
    const REFUSED: &str = r#"{"code":"unauthenticated","message":"the call was not let in","details":[{"type":"google.rpc.ErrorInfo","value":"Cg5SRUFTT05fVU5LTk9XThIbcmVtb3RlLW5vdGlmaWNhdGlvbi1zZXJ2aWNl","debug":{"reason":"REASON_UNKNOWN","domain":"remote-notification-service"}},{"type":"google.protobuf.Struct","value":"CvgDCgtzYWNyZWRFcnJvchLoAyrlAwpPCgRjb2RlEkcqRQonCgZkb21haW4SHRobcmVtb3RlLW5vdGlmaWNhdGlvbi1zZXJ2aWNlChoKBnJlYXNvbhIQGg5SRUFTT05fVU5LTk9XTgozCgJpZBItGityZW1vdGUtbm90aWZpY2F0aW9uLXNlcnZpY2UtMTc5NzgwNDIxMzA1NC0yChwKCHNldmVyaXR5EhAaDlNFVkVSSVRZX0VSUk9SCioKB3N1cmZhY2USHxodL3Jucy52MS5BY3Rpdml0eVNlcnZpY2UvU3RhcnQKIgoFdGl0bGUSGRoXdGhlIGNhbGwgd2FzIG5vdCBsZXQgaW4KJgoCYXQSIBoeMjAyNi0xMi0yMFQyMjowMzozMy4wNTQxNjY5MjhaCsYBCgVjaGFpbhK8ATK5AQq2ASqzAQonCgZzb3VyY2USHRobcmVtb3RlLW5vdGlmaWNhdGlvbi1zZXJ2aWNlCi0KCGxvY2F0aW9uEiEaH21haW4uKCpzZXJ2aWNlKS5zaWduZWQuZnVuYzE6ODEKWQoHbWVzc2FnZRJOGkxhIGNhbGxlciBpcyBrbm93biBieSB0aGUgc2lnbmF0dXJlIGRxIHB1dHMgb24gaXRzIHJlcXVlc3QsIGFuZCB0aGlzIGhhcyBub25l","debug":{"sacredError":{"at":"2026-12-20T22:03:33.054166928Z","chain":[{"location":"main.(*service).signed.func1:81","message":"a caller is known by the signature dq puts on its request, and this has none","source":"remote-notification-service"}],"code":{"domain":"remote-notification-service","reason":"REASON_UNKNOWN"},"id":"remote-notification-service-1797804213054-2","severity":"SEVERITY_ERROR","surface":"/rns.v1.ActivityService/Start","title":"the call was not let in"}}}]}"#;

    /// 「[Opus 5.5] What reached the stand-in: the path, the headers laye sent, and the body.」
    struct Heard {
        path: String,
        content_type: String,
        authorization: String,
        body: Bytes,
    }

    /// 「[Opus 5.5] A stand-in for the service on 127.0.0.1, answering each call with status and body.」
    async fn stand_in(status: u16, body: Vec<u8>) -> (String, mpsc::UnboundedReceiver<Heard>) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", listener.local_addr().unwrap());
        let (tx, rx) = mpsc::unbounded_channel();
        tokio::spawn(async move {
            loop {
                let (tcp, _) = listener.accept().await.unwrap();
                let (tx, body) = (tx.clone(), body.clone());
                tokio::spawn(async move {
                    let serve =
                        hyper::service::service_fn(move |req: Request<hyper::body::Incoming>| {
                            let (tx, body) = (tx.clone(), body.clone());
                            async move {
                                let header = |name| {
                                    req.headers()
                                        .get(name)
                                        .and_then(|v| v.to_str().ok())
                                        .unwrap_or_default()
                                        .to_string()
                                };
                                let (path, content_type, authorization) = (
                                    req.uri().path().to_string(),
                                    header(hyper::header::CONTENT_TYPE),
                                    header(hyper::header::AUTHORIZATION),
                                );
                                let heard = req.into_body().collect().await.unwrap().to_bytes();
                                tx.send(Heard {
                                    path,
                                    content_type,
                                    authorization,
                                    body: heard,
                                })
                                .unwrap();
                                Ok::<_, hyper::Error>(
                                    hyper::Response::builder()
                                        .status(status)
                                        .body(Full::new(Bytes::from(body)))
                                        .unwrap(),
                                )
                            }
                        });
                    let _ = hyper::server::conn::http1::Builder::new()
                        .serve_connection(hyper_util::rt::TokioIo::new(tcp), serve)
                        .await;
                });
            }
        });
        (origin, rx)
    }

    fn at(origin: &str) -> Rns {
        Rns::new(&RnsAt {
            origin: origin.into(),
            phone: phone(),
        })
        .unwrap()
    }

    // "i am saying it sthe agent name"
    #[tokio::test]
    async fn a_start_says_what_the_cli_says_for_the_agent() {
        let answered = v1::StartResponse {
            start: "did:key:z6Mk/Cumulus#0123456789abcdef".into(),
            at: None,
        };
        let (origin, mut heard) = stand_in(200, answered.encode_to_vec()).await;
        let kept = at(&origin)
            .start("Signed made.for.it".into(), "Cumulus", 1_797_804_000)
            .await
            .unwrap();
        assert_eq!(
            kept,
            Started {
                activity: "Cumulus".into(),
                start: "did:key:z6Mk/Cumulus#0123456789abcdef".into(),
                ends: 1_797_804_000 + 25 * 60,
            }
        );
        let said = heard.recv().await.unwrap();
        assert_eq!(said.path, "/rns.v1.ActivityService/Start");
        assert_eq!(said.content_type, "application/proto");
        assert_eq!(said.authorization, "Signed made.for.it");
        let asked = v1::StartRequest::decode(said.body.as_ref()).unwrap();
        assert_eq!(
            (
                asked.activity.as_str(),
                asked.word.as_str(),
                asked.title.as_str()
            ),
            ("Cumulus", "Cumulus", "Cumulus")
        );
        assert_eq!(asked.phone, "operator");
        assert_eq!(asked.body, "Cumulus started");
        assert_eq!(asked.ends.unwrap().seconds, 1_797_804_000 + 25 * 60);
        let surface = json_of(&prost_types::Value {
            kind: Some(prost_types::value::Kind::StructValue(asked.a2ui[0].clone())),
        });
        assert_eq!(surface["createSurface"]["surfaceId"], "activity/Cumulus");
        assert_eq!(surface["createSurface"]["dataModel"]["title"], "Cumulus");
        assert_eq!(
            surface["createSurface"]["metadata"]["due"],
            f64::from(1_797_804_000u32 + 25 * 60)
        );
    }

    #[tokio::test]
    async fn an_end_names_its_start_and_displays_the_name_with_no_time_left() {
        let (origin, mut heard) = stand_in(200, v1::EndResponse { at: None }.encode_to_vec()).await;
        let kept = Started {
            activity: "Cumulus".into(),
            start: "did:key:z6Mk/Cumulus#0123456789abcdef".into(),
            ends: 1_797_805_500,
        };
        at(&origin)
            .end("Signed made.for.it".into(), &kept, 1_797_804_600)
            .await
            .unwrap();
        let said = heard.recv().await.unwrap();
        assert_eq!(said.path, "/rns.v1.ActivityService/End");
        let asked = v1::EndRequest::decode(said.body.as_ref()).unwrap();
        assert_eq!(asked.activity, "Cumulus");
        assert_eq!(asked.start, "did:key:z6Mk/Cumulus#0123456789abcdef");
        assert_eq!(asked.unanswered, "");
        let surface = json_of(&prost_types::Value {
            kind: Some(prost_types::value::Kind::StructValue(asked.a2ui[0].clone())),
        });
        assert_eq!(
            surface["createSurface"]["metadata"]["due"],
            1_797_804_600f64
        );
    }

    // "The ERROR is never collapsed, dropped, swallowed, truncated or suppressed;"
    #[tokio::test]
    async fn the_service_s_refusal_arrives_as_it_made_it() {
        let (origin, _heard) = stand_in(401, REFUSED.as_bytes().to_vec()).await;
        let failure = at(&origin)
            .start("Signed made.for.it".into(), "Cumulus", 1_797_804_000)
            .await
            .unwrap_err();
        assert_eq!(failure.id(), "remote-notification-service-1797804213054-2");
        assert_eq!(failure.title(), "the call was not let in");
        assert_eq!(failure.context().surface, "/rns.v1.ActivityService/Start");
        let code = failure.code().unwrap();
        assert_eq!(
            (code.domain.as_str(), code.reason.as_str()),
            ("remote-notification-service", "REASON_UNKNOWN")
        );
        let whole = serde_json::to_value(&failure).unwrap().to_string();
        assert!(whole.contains(
            "a caller is known by the signature dq puts on its request, and this has none"
        ));
        assert!(whole.contains(&format!(
            "Cumulus's activity was not started: {origin}/rns.v1.ActivityService/Start answered 401 Unauthorized"
        )));
        assert!(!again(&failure));
    }

    #[tokio::test]
    async fn an_answer_that_is_no_connect_error_is_kept_whole() {
        let (origin, _heard) = stand_in(502, b"<html>Bad Gateway</html>".to_vec()).await;
        let failure = at(&origin)
            .start("Signed made.for.it".into(), "Cumulus", 1_797_804_000)
            .await
            .unwrap_err();
        assert_eq!(failure.raw(), Some("<html>Bad Gateway</html>"));
        assert!(again(&failure));
    }

    #[tokio::test]
    async fn a_service_not_reached_is_laye_s_own_error_and_asked_again() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", listener.local_addr().unwrap());
        drop(listener);
        let failure = at(&origin)
            .start("Signed made.for.it".into(), "Cumulus", 1_797_804_000)
            .await
            .unwrap_err();
        assert_eq!(failure.title(), "Cumulus's activity was not started");
        assert!(failure.why().contains("was not reached"));
        assert!(again(&failure));
    }
}
