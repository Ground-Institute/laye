//! 「[Opus 5.6] An origin this laye asks over the internet, one connection an ask.」

use std::sync::Arc;

use bytes::Bytes;
use http_body_util::Full;
use hyper::body::Incoming;
use hyper::{Request, Response};
use hyper_util::rt::TokioIo;
use tokio::io::{AsyncRead, AsyncWrite};

pub(crate) struct Origin {
    origin: String,
    host: String,
    port: u16,
    /// 「[Opus 5.6] None is an origin named with http, asked without TLS.」
    tls: Option<tokio_rustls::TlsConnector>,
}

impl Origin {
    pub(crate) fn new(origin: &str) -> Result<Self, String> {
        let origin = origin.trim_end_matches('/');
        let (secure, at) = match origin.split_once("://") {
            Some(("https", at)) => (true, at),
            Some(("http", at)) => (false, at),
            _ => return Err(format!("{origin} is no origin of http or https")),
        };
        let (host, port) = match at.rsplit_once(':') {
            Some((host, port)) => (
                host,
                port.parse()
                    .map_err(|e| format!("{origin} names no port: {e}"))?,
            ),
            None => (at, if secure { 443 } else { 80 }),
        };
        Ok(Self {
            origin: origin.to_string(),
            host: host.to_string(),
            port,
            tls: secure.then(tls).transpose()?,
        })
    }

    pub(crate) fn origin(&self) -> &str {
        &self.origin
    }

    /// 「[Opus 5.6] The host and port as a request's Host header names them.」
    pub(crate) fn host(&self) -> &str {
        self.origin
            .split_once("://")
            .map_or(self.host.as_str(), |(_, at)| at)
    }

    pub(crate) async fn ask(&self, req: Request<Full<Bytes>>) -> Result<Response<Incoming>, String> {
        let host = self.host.as_str();
        let tcp = tokio::net::TcpStream::connect((host, self.port))
            .await
            .map_err(|e| format!("{host} was not reached: {e}"))?;
        let Some(tls) = &self.tls else {
            return over(host, tcp, req).await;
        };
        let name = rustls::pki_types::ServerName::try_from(host.to_string())
            .map_err(|e| format!("{host} is no name: {e}"))?;
        let tls = tls
            .connect(name, tcp)
            .await
            .map_err(|e| format!("TLS with {host} did not begin: {e}"))?;
        over(host, tls, req).await
    }
}

fn tls() -> Result<tokio_rustls::TlsConnector, String> {
    let mut roots = rustls::RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    let mut config = rustls::ClientConfig::builder_with_provider(Arc::new(
        rustls::crypto::ring::default_provider(),
    ))
    .with_safe_default_protocol_versions()
    .map_err(|e| format!("TLS was not set up: {e}"))?
    .with_root_certificates(roots)
    .with_no_client_auth();
    config.alpn_protocols = vec![b"http/1.1".to_vec()];
    Ok(tokio_rustls::TlsConnector::from(Arc::new(config)))
}

async fn over<S>(
    host: &str,
    stream: S,
    req: Request<Full<Bytes>>,
) -> Result<Response<Incoming>, String>
where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let (mut sender, conn) = hyper::client::conn::http1::handshake(TokioIo::new(stream))
        .await
        .map_err(|e| format!("HTTP with {host} did not begin: {e}"))?;
    let named = host.to_string();
    tokio::spawn(async move {
        if let Err(e) = conn.await {
            eprintln!("laye-front: the connection to {named} ended: {e}");
        }
    });
    sender
        .send_request(req)
        .await
        .map_err(|e| format!("{host} did not answer: {e}"))
}
