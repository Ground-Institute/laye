// "ok, but i wanted laye to own A2A, in a proper way."
// "so comms stay online, even when working on a QNTX heavily"
// "ok, i agree with the plan"

//! 「[Opus 5.5] C keeps who is admitted, the names sessions hold, and what is said to a」
//! 「[Opus 5.5] name (Ground-Institute/laye.ground.institute, c/src/said.rs). What a key」
//! 「[Opus 5.5] says of those at this laye is asked of C first, at C's own name, where C」
//! 「[Opus 5.5] hands nothing on: what C does not hold it answers with HANDS_ON, and this」
//! 「[Opus 5.5] laye answers it as it did before.」

use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use http_body_util::{BodyExt, Full};
use hyper::{HeaderMap, Method, Request, StatusCode};

/// 「[Opus 5.5] What C answers with when it holds nothing of what was asked (c/src/lib.rs).」
pub const HANDS_ON: &str = "x-c-hands-on";

/// 「[Opus 5.5] How long C is waited for, each way, before this laye answers itself.」
const WAIT: Duration = Duration::from_secs(5);

/// 「[Opus 5.5] What C answered: its status, content type and body.」
pub struct Answered {
    pub status: StatusCode,
    pub content_type: Option<String>,
    pub body: Bytes,
}

/// 「[Opus 5.5] C, at its own name.」
pub struct C {
    host: String,
    tls: tokio_rustls::TlsConnector,
}

/// 「[Opus 5.5] Whether a request is C's to answer first: an admission, a name, what is」
/// 「[Opus 5.5] said to a name and its Task, and an item of the row by its id.」
pub fn asked_of_c(method: &Method, path: &str) -> bool {
    if *method == Method::POST && (path == "/auth/admit" || path == "/i/name") {
        return true;
    }
    if let Some(rest) = path.strip_prefix("/a2a/") {
        let mut parts = rest.split('/');
        let name = parts.next().unwrap_or_default();
        if name.is_empty() || name.contains('.') {
            return false;
        }
        let tail: Vec<&str> = parts.collect();
        if *method == Method::POST && tail == ["message:send"] {
            return true;
        }
        return *method == Method::GET
            && matches!(tail.as_slice(), ["tasks", id] if !id.is_empty());
    }
    if *method == Method::GET
        && let Some(id) = path.strip_prefix("/am/statusline/")
    {
        return !id.is_empty() && !id.contains('/');
    }
    false
}

impl C {
    /// 「[Opus 5.5] C at origin, https://c.sbvh.nl.」
    pub fn new(origin: &str) -> Result<Self, String> {
        let host = origin
            .strip_prefix("https://")
            .ok_or_else(|| format!("C is asked over https, and {origin} is not"))?
            .trim_end_matches('/')
            .to_string();
        let mut roots = rustls::RootCertStore::empty();
        roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
        let mut config = rustls::ClientConfig::builder_with_provider(Arc::new(
            rustls::crypto::ring::default_provider(),
        ))
        .with_safe_default_protocol_versions()
        .map_err(|e| format!("TLS for C was not set up: {e}"))?
        .with_root_certificates(roots)
        .with_no_client_auth();
        config.alpn_protocols = vec![b"http/1.1".to_vec()];
        Ok(Self {
            host,
            tls: tokio_rustls::TlsConnector::from(Arc::new(config)),
        })
    }

    /// 「[Opus 5.5] The request asked of C, signed as it came. None is C holding nothing of」
    /// 「[Opus 5.5] it; Err is C not reached, and this laye answers itself either way.」
    pub async fn ask(
        &self,
        method: &Method,
        path_and_query: &str,
        headers: &HeaderMap,
        body: Bytes,
    ) -> Result<Option<Answered>, String> {
        tokio::time::timeout(WAIT, self.asked(method, path_and_query, headers, body))
            .await
            .map_err(|elapsed| format!("{} did not answer: {elapsed}", self.host))?
    }

    async fn asked(
        &self,
        method: &Method,
        path_and_query: &str,
        headers: &HeaderMap,
        body: Bytes,
    ) -> Result<Option<Answered>, String> {
        let host = self.host.as_str();
        let tcp = tokio::net::TcpStream::connect((host, 443))
            .await
            .map_err(|e| format!("{host} was not reached: {e}"))?;
        let name = rustls::pki_types::ServerName::try_from(host.to_string())
            .map_err(|e| format!("{host} is no name: {e}"))?;
        let tls = self
            .tls
            .connect(name, tcp)
            .await
            .map_err(|e| format!("TLS with {host} did not begin: {e}"))?;
        let (mut sender, conn) =
            hyper::client::conn::http1::handshake(hyper_util::rt::TokioIo::new(tls))
                .await
                .map_err(|e| format!("HTTP with {host} did not begin: {e}"))?;
        tokio::spawn(async move {
            if let Err(e) = conn.await {
                eprintln!("laye-front: the connection to C ended: {e}");
            }
        });
        let mut req = Request::builder()
            .method(method.clone())
            .uri(path_and_query)
            .header(hyper::header::HOST, host);
        for name in [hyper::header::AUTHORIZATION, hyper::header::CONTENT_TYPE] {
            if let Some(v) = headers.get(&name) {
                req = req.header(name, v);
            }
        }
        let req = req
            .body(Full::new(body))
            .map_err(|e| format!("the request to {host} was not made: {e}"))?;
        let resp = sender
            .send_request(req)
            .await
            .map_err(|e| format!("{host} did not answer: {e}"))?;
        if resp.headers().contains_key(HANDS_ON) {
            return Ok(None);
        }
        let status = resp.status();
        let content_type = resp
            .headers()
            .get(hyper::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .map(str::to_string);
        let body = resp
            .into_body()
            .collect()
            .await
            .map_err(|e| format!("{host}'s answer did not arrive: {e}"))?
            .to_bytes();
        Ok(Some(Answered {
            status,
            content_type,
            body,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_said_to_a_name_is_asked_of_c_and_nothing_else_is() {
        let post = Method::POST;
        let get = Method::GET;
        assert!(asked_of_c(&post, "/auth/admit"));
        assert!(asked_of_c(&post, "/i/name"));
        assert!(asked_of_c(&post, "/a2a/Slate/message:send"));
        assert!(asked_of_c(&get, "/a2a/Ada%20Lovelace/tasks/01a1"));
        assert!(asked_of_c(&get, "/am/statusline/n-1"));
        assert!(!asked_of_c(&get, "/i/name"));
        assert!(!asked_of_c(&get, "/a2a/Slate/message:send"));
        assert!(!asked_of_c(&post, "/a2a/message:send"));
        assert!(!asked_of_c(&get, "/a2a/.well-known/agent-card.json"));
        assert!(!asked_of_c(&get, "/a2a/Slate/tasks/"));
        assert!(!asked_of_c(&get, "/am/statusline"));
        assert!(!asked_of_c(&get, "/laye/me"));
    }

    #[test]
    fn c_is_asked_over_https_alone() {
        assert!(C::new("http://c.sbvh.nl").is_err());
        assert_eq!(C::new("https://c.sbvh.nl/").map(|c| c.host).ok().as_deref(), Some("c.sbvh.nl"));
    }
}
