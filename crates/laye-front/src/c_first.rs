// "ok, but i wanted laye to own A2A, in a proper way."
// "so comms stay online, even when working on a QNTX heavily"
// "ok, i agree with the plan"

//! 「[Opus 5.5] C keeps who is admitted, the names sessions hold, and what is said to a」
//! 「[Opus 5.5] name (cflaye/src/said.rs). What a key」
//! 「[Opus 5.5] says of those at this laye is asked of C first, at C's own name, where C」
//! 「[Opus 5.5] hands nothing on: what C does not hold it answers with HANDS_ON, and this」
//! 「[Opus 5.5] laye answers it as it did before.」

use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use http_body_util::{BodyExt, Full};
use hyper::{HeaderMap, Method, Request, StatusCode};

/// 「[Opus 5.5] What C answers with when it holds nothing of what was asked (cflaye/src/lib.rs).」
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
        if *method == Method::POST {
            return match tail.as_slice() {
                ["message:send"] => true,
                ["tasks", taken] => laye_said::at_c::taken_back(taken).is_some(),
                _ => false,
            };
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

// "a bad sender should not be able to echaust the free tier,"
// "C being up matters"
// "like, duh, those will occur, many many many times over, and C should not care about bad senders, "
// "period."
// "nto the clients responsibility to play nice"
/// 「[Opus 5.5] Whether C asked itself this already and handed it on: C marks what it hands」
/// 「[Opus 5.5] on with HANDS_ON, and C is asked each thing once.」
pub fn handed_on_by_c(headers: &HeaderMap) -> bool {
    headers.contains_key(HANDS_ON)
}

// "you would think C being down, should bring the entire A2A down, how do you plan on making us more resilient still?"
/// 「[Opus 5.5] Whether what C answered is the answer. C's own failure, from 500, is not: this laye」
/// 「[Opus 5.5] answers itself, as when C is not reached. Under 500 it is how C was asked.」
fn answered_by_c(status: StatusCode) -> bool {
    !status.is_server_error()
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
        if !answered_by_c(status) {
            return Err(format!(
                "{host} failed at it, {status}: {}",
                String::from_utf8_lossy(&body)
            ));
        }
        Ok(Some(Answered {
            status,
            content_type,
            body,
        }))
    }

    /// 「[Opus 5.5] C's origin, as this laye reaches it.」
    pub fn origin(&self) -> String {
        format!("https://{}", self.host)
    }

    // "laye decides who a person is, by one id"
    /// 「[Opus 5.6] Brings C what is kept here, each by its key, signed by this laye's key. C keeps」
    /// 「[Opus 5.5] each where it holds none yet (cflaye/src/said.rs, Import).」
    pub async fn bring(
        &self,
        key: &laye_me::Keypair,
        did: &str,
        these: &std::collections::BTreeMap<String, String>,
        now: u64,
    ) -> Result<String, String> {
        let signed = signed_for(key, did, &self.origin(), now)?;
        let mut headers = HeaderMap::new();
        headers.insert(
            hyper::header::AUTHORIZATION,
            format!("Signed {signed}")
                .parse()
                .map_err(|e| format!("the signature is no header: {e}"))?,
        );
        headers.insert(
            hyper::header::CONTENT_TYPE,
            hyper::header::HeaderValue::from_static("application/json"),
        );
        let body = serde_json::to_vec(these).map_err(|e| e.to_string())?;
        match self
            .ask(&Method::POST, "/laye/kept/import", &headers, body.into())
            .await?
        {
            Some(answered) if answered.status == StatusCode::OK => {
                Ok(String::from_utf8_lossy(&answered.body).into_owned())
            }
            Some(answered) => Err(format!(
                "C answered {}: {}",
                answered.status,
                String::from_utf8_lossy(&answered.body)
            )),
            None => Err("C took none of it: it handed them on".into()),
        }
    }

    // "the problem is simple comprehension, i dont have it the way its given to me"
    /// 「[Opus 5.5] Who C admitted and the names it holds, asked by this laye's key, which C」
    /// 「[Opus 5.5] takes to admit (cflaye/src/said.rs, Export).」
    pub async fn admitted(
        &self,
        key: &laye_me::Keypair,
        did: &str,
        now: u64,
    ) -> Result<std::collections::BTreeMap<String, String>, String> {
        let signed = signed_for(key, did, &self.origin(), now)?;
        let mut headers = HeaderMap::new();
        headers.insert(
            hyper::header::AUTHORIZATION,
            format!("Signed {signed}")
                .parse()
                .map_err(|e| format!("the signature is no header: {e}"))?,
        );
        match self
            .ask(&Method::POST, "/laye/kept/export", &headers, Bytes::new())
            .await?
        {
            Some(answered) if answered.status == StatusCode::OK => {
                serde_json::from_slice(&answered.body)
                    .map_err(|e| format!("what C handed is not what it admitted: {e}"))
            }
            Some(answered) => Err(format!(
                "C answered {}: {}",
                answered.status,
                String::from_utf8_lossy(&answered.body)
            )),
            None => Err("C handed nothing of what it admitted: it handed the ask on".into()),
        }
    }
}

/// 「[Opus 5.5] A signature by `key`, as itself, for `origin`, for one request.」
fn signed_for(key: &laye_me::Keypair, did: &str, origin: &str, now: u64) -> Result<String, String> {
    let claims = laye_said::jwt::Claims {
        iss: did.to_string(),
        sub: did.to_string(),
        aud: vec![origin.to_string()],
        exp: now + 60,
        iat: now,
        jti: laye_said::jwt::fresh_jti(),
        ..Default::default()
    };
    laye_said::jwt::sign(key, &claims).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    // "laye decides who a person is, by one id"
    #[test]
    fn what_laye_brings_c_is_signed_as_c_reads_a_signature() -> Result<(), String> {
        let key = laye_me::fresh();
        let did = laye_peer::did_of(&key).ok_or("the key has no did")?;
        let now = 1_795_000_000;
        let signed = signed_for(&key, &did, "https://c.sbvh.nl", now)?;
        let claims = laye_said::jwt::signer(&signed, &["https://c.sbvh.nl".to_string()], now)?;
        assert_eq!(claims.iss, did, "C takes the signer as laye's own key");
        let elsewhere = ["https://laye.ground.institute".to_string()];
        assert!(
            laye_said::jwt::signer(&signed, &elsewhere, now).is_err(),
            "a signature for one origin is taken at another"
        );
        Ok(())
    }

    #[test]
    fn what_is_said_to_a_name_is_asked_of_c_and_nothing_else_is() {
        let post = Method::POST;
        let get = Method::GET;
        assert!(asked_of_c(&post, "/auth/admit"));
        assert!(asked_of_c(&post, "/i/name"));
        assert!(asked_of_c(&post, "/a2a/Slate/message:send"));
        assert!(asked_of_c(&get, "/a2a/Ada%20Lovelace/tasks/01a1"));
        assert!(asked_of_c(&post, "/a2a/Slate/tasks/01a1:cancel"));
        assert!(!asked_of_c(&post, "/a2a/Slate/tasks/01a1"));
        assert!(asked_of_c(&get, "/am/statusline/n-1"));
        assert!(!asked_of_c(&get, "/i/name"));
        assert!(!asked_of_c(&get, "/a2a/Slate/message:send"));
        assert!(!asked_of_c(&post, "/a2a/message:send"));
        assert!(!asked_of_c(&get, "/a2a/.well-known/agent-card.json"));
        assert!(!asked_of_c(&get, "/a2a/Slate/tasks/"));
        assert!(!asked_of_c(&get, "/am/statusline"));
        assert!(!asked_of_c(&get, "/laye/me"));
    }

    // "you would think C being down, should bring the entire A2A down, how do you plan on making us more resilient still?"
    #[test]
    fn what_c_fails_at_this_laye_answers() {
        assert!(answered_by_c(StatusCode::OK));
        assert!(answered_by_c(StatusCode::UNAUTHORIZED), "how C was asked is C's to answer");
        assert!(!answered_by_c(StatusCode::SERVICE_UNAVAILABLE));
        assert!(!answered_by_c(StatusCode::INTERNAL_SERVER_ERROR));
    }

    // "a bad sender should not be able to echaust the free tier,"
    // "C being up matters"
    // "like, duh, those will occur, many many many times over, and C should not care about bad senders, "
    // "period."
    // "nto the clients responsibility to play nice"
    #[test]
    fn what_c_handed_on_is_not_asked_of_c_again() {
        let mut headers = HeaderMap::new();
        assert!(!handed_on_by_c(&headers));
        headers.insert(HANDS_ON, hyper::header::HeaderValue::from_static("1"));
        assert!(handed_on_by_c(&headers));
    }

    #[test]
    fn c_is_asked_over_https_alone() {
        assert!(C::new("http://c.sbvh.nl").is_err());
        assert_eq!(C::new("https://c.sbvh.nl/").map(|c| c.host).ok().as_deref(), Some("c.sbvh.nl"));
    }
}
