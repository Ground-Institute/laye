#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

// "laye says the same of itself, and which node it stands in front of"
// "Asked at `https://l.sbvh.nl`, the answer says laye, and names l behind it."

use std::convert::Infallible;
use std::net::SocketAddr;
use std::path::PathBuf;

use bytes::Bytes;
use http_body_util::{BodyExt, Full};
use hyper::{Request, Response};
use hyper_util::rt::TokioIo;
use laye_front::Config;
use serde_json::{Value, json};
use tokio::net::TcpListener;

const PUBLIC: &str = "https://l.example";
const QNTX_DID: &str = "did:key:z6MkqntxNodeStandsHere";

/// A QNTX that says of itself what `says` is, at its did.json.
async fn qntx_saying(says: Value) -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let says = Bytes::from(says.to_string());
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            let says = says.clone();
            tokio::spawn(async move {
                let service = hyper::service::service_fn(move |req: Request<_>| {
                    let says = says.clone();
                    async move {
                        assert_eq!(req.uri().path(), "/.well-known/did.json");
                        Ok::<_, Infallible>(Response::new(Full::new(says)))
                    }
                });
                if let Err(e) = hyper::server::conn::http1::Builder::new()
                    .serve_connection(TokioIo::new(stream), service)
                    .await
                {
                    eprintln!("the QNTX in this test ended a connection: {e}");
                }
            });
        }
    });
    addr
}

/// Where QNTX would be, and never is.
async fn nowhere() -> SocketAddr {
    let held = TcpListener::bind("127.0.0.1:0").await.unwrap();
    held.local_addr().unwrap()
}

fn dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("laye-itself-{name}-{}", std::process::id()));
    if let Err(e) = std::fs::remove_dir_all(&dir) {
        assert_eq!(e.kind(), std::io::ErrorKind::NotFound, "{e}");
    }
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn config(qntx: SocketAddr, dir: &std::path::Path) -> Config {
    Config {
        listen: "127.0.0.1:0".parse().unwrap(),
        qntx: format!("http://{qntx}"),
        qntx_did: QNTX_DID.into(),
        public_origins: vec!["https://laye.example".into(), PUBLIC.into()],
        held_at: dir.join("held.jsonl"),
        root_identities: Vec::new(),
        binding_signers: Vec::new(),
        issuer: "https://laye.example".into(),
        nodes: Vec::new(),
        invitations_at: dir.join("invitations.jsonl"),
        ceremony_at: "https://node.example".into(),
        names: None,
        passkeys: None,
        web: None,
        apns: None,
        pack_nodes: Vec::new(),
        governed: None,
        provenance: None,
        c: None,
    }
}

/// laye's did.json, asked at `l.example`.
async fn asked(front: SocketAddr) -> Value {
    let stream = tokio::net::TcpStream::connect(front).await.unwrap();
    let (mut sender, conn) = hyper::client::conn::http1::handshake(TokioIo::new(stream))
        .await
        .unwrap();
    tokio::spawn(conn);
    let req = Request::get("/.well-known/did.json")
        .header("host", "l.example")
        .body(Full::new(Bytes::new()))
        .unwrap();
    let resp = sender.send_request(req).await.unwrap();
    assert_eq!(resp.status(), 200);
    let body = resp.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&body).unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn asked_at_its_address_laye_says_laye_and_names_l_behind_it() {
    let l = json!({"id": QNTX_DID, "name": "l", "origin": "http://l.localhost:8780"});
    let key = laye_me::fresh();
    let did = laye_peer::did_of(&key).unwrap();
    let (front, _run) = laye_front::start(config(qntx_saying(l).await, &dir("up")), key)
        .await
        .unwrap();

    let doc = asked(front.addr).await;
    assert_eq!(doc["id"], did.as_str(), "laye's own key, not the node's");
    assert_eq!(doc["name"], "laye");
    assert_eq!(doc["origin"], PUBLIC, "the origin laye was reached at");
    assert_eq!(
        doc["in_front_of"],
        json!({"id": QNTX_DID, "name": "l", "origin": "http://l.localhost:8780"})
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn with_the_node_down_laye_still_says_itself_and_why_the_node_is_unnamed() {
    let (front, _run) = laye_front::start(config(nowhere().await, &dir("down")), laye_me::fresh())
        .await
        .unwrap();

    let doc = asked(front.addr).await;
    assert_eq!(doc["name"], "laye");
    assert_eq!(doc["in_front_of"]["id"], QNTX_DID);
    assert!(doc["in_front_of"].get("name").is_none());
    assert!(
        doc["in_front_of"]["unanswered"]
            .as_str()
            .unwrap()
            .contains("did not answer"),
        "{doc}"
    );
}
