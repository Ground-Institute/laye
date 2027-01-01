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

/// A QNTX whose card is `says`.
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
                        assert_eq!(req.uri().path(), "/.well-known/agent-card.json");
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
    // 「[Opus 5.6] The port stays taken and nobody listens on it: given back, the next laye a test starts gets it,」
    // 「[Opus 5.6] and answers there as if it were QNTX.」
    let held = tokio::net::TcpSocket::new_v4().unwrap();
    held.bind("127.0.0.1:0".parse().unwrap()).unwrap();
    let at = held.local_addr().unwrap();
    std::mem::forget(held);
    at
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
        pack_nodes: Vec::new(),
        pack_at: std::collections::BTreeMap::new(),
        governed: None,
        c: None,
        nats: None,
        rns: None,
    }
}

/// What laye answers at `path`, asked at `l.example`.
async fn asked(front: SocketAddr, path: &str) -> Value {
    let stream = tokio::net::TcpStream::connect(front).await.unwrap();
    let (mut sender, conn) = hyper::client::conn::http1::handshake(TokioIo::new(stream))
        .await
        .unwrap();
    tokio::spawn(conn);
    let req = Request::get(path)
        .header("host", "l.example")
        .body(Full::new(Bytes::new()))
        .unwrap();
    let resp = sender.send_request(req).await.unwrap();
    assert_eq!(resp.status(), 200);
    let body = resp.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&body).unwrap()
}

const QNTX_NODE_URI: &str =
    "https://github.com/teranos/QNTX/blob/main/docs/adr/ADR-039-sigils.md#the-node-extension-v1";

/// What laye's card says of the node behind it.
fn named_on(card: &Value) -> Value {
    let extensions = card["capabilities"]["extensions"].as_array().unwrap();
    let ours = extensions
        .iter()
        .find(|e| e["uri"] == laye_front::itself::IN_FRONT_OF_URI)
        .expect("laye's card names no node behind it");
    ours["params"]["in_front_of"].clone()
}

#[tokio::test(flavor = "multi_thread")]
async fn asked_at_its_address_laye_s_card_says_laye_and_names_l_behind_it() {
    let l = json!({
        "name": "l",
        "capabilities": {"extensions": [{
            "uri": QNTX_NODE_URI,
            "params": {"did": QNTX_DID, "origin": "http://l.localhost:8780"},
        }]},
    });
    let key = laye_me::fresh();
    let did = laye_peer::did_of(&key).unwrap();
    let (front, _run) = laye_front::start(config(qntx_saying(l).await, &dir("up")), key)
        .await
        .unwrap();

    let card = asked(front.addr, "/.well-known/agent-card.json").await;
    assert_eq!(card["name"], "laye");
    assert_eq!(
        card["url"],
        format!("{PUBLIC}/a2a/0.3"),
        "where laye was reached"
    );
    assert_eq!(
        named_on(&card),
        json!({"id": QNTX_DID, "name": "l", "origin": "http://l.localhost:8780"})
    );

    let doc = asked(front.addr, "/.well-known/did.json").await;
    assert_eq!(doc["id"], did.as_str(), "laye's own key, not the node's");
    assert!(doc.get("name").is_none(), "did.json is the key alone");
}

#[tokio::test(flavor = "multi_thread")]
async fn with_the_node_down_laye_s_card_says_why_the_node_is_unnamed() {
    let (front, _run) = laye_front::start(config(nowhere().await, &dir("down")), laye_me::fresh())
        .await
        .unwrap();

    let card = asked(front.addr, "/.well-known/agent-card.json").await;
    assert_eq!(card["name"], "laye");
    let node = named_on(&card);
    assert_eq!(node["id"], QNTX_DID);
    assert!(node.get("name").is_none());
    assert!(
        node["unanswered"]
            .as_str()
            .unwrap()
            .contains("did not answer"),
        "{node}"
    );

    // "connectivity is state btw."
    let again = asked(front.addr, "/.well-known/agent-card.json").await;
    let reaches = again["capabilities"]["extensions"][0]["params"]["reaches"][0].clone();
    assert_eq!((&reaches["what"], &reaches["state"]), (&json!("QNTX"), &json!("down")), "{reaches}");
    assert_eq!(reaches["error_id"], node["error_id"], "what is down is one Error, by the id it was shown under");
}
