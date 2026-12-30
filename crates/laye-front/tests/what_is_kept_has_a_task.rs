#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

//! What laye keeps while QNTX does not answer has a Task that whoever said it can ask after, and that
//! says what became of it, QNTX up or not.

use std::convert::Infallible;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use bytes::Bytes;
use http_body_util::{BodyExt, Full};
use hyper::{Request, Response};
use hyper_util::rt::TokioIo;
use laye_front::{Config, jwt};
use serde_json::{Value, json};
use tokio::net::TcpListener;

const PUBLIC: &str = "https://api.q.example";
const QNTX_DID: &str = "did:key:z6MkqntxNodeStandsHere";

async fn free_addr() -> SocketAddr {
    let held = TcpListener::bind("127.0.0.1:0").await.unwrap();
    held.local_addr().unwrap()
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

fn held_at(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("laye-front-{name}-{}", std::process::id()));
    if let Err(e) = std::fs::remove_dir_all(&dir) {
        assert_eq!(e.kind(), std::io::ErrorKind::NotFound, "{e}");
    }
    std::fs::create_dir_all(&dir).unwrap();
    dir.join("held.jsonl")
}

fn config(qntx: SocketAddr, held_at: PathBuf) -> Config {
    Config {
        listen: "127.0.0.1:0".parse().unwrap(),
        qntx: format!("http://{qntx}"),
        qntx_did: QNTX_DID.into(),
        public_origins: vec!["https://laye.example".into(), PUBLIC.into()],
        root_identities: Vec::new(),
        binding_signers: Vec::new(),
        issuer: "https://laye.example".into(),
        nodes: Vec::new(),
        invitations_at: held_at.with_file_name("invitations.jsonl"),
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
        held_at,
    }
}

/// What a session sends: signed by its own key, for the public origin.
fn session_signs(session: &laye_me::Keypair) -> String {
    let did = laye_peer::did_of(session).unwrap();
    jwt::sign(
        session,
        &jwt::Claims {
            iss: did.clone(),
            sub: did,
            aud: vec![PUBLIC.into()],
            exp: now() + 60,
            jti: jwt::fresh_jti(),
            ..Default::default()
        },
    )
    .unwrap()
}


/// A QNTX that serves Slate and nobody else, and holds the Task q-1.
fn qntx_at(addr: SocketAddr) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let listener = TcpListener::bind(addr).await.unwrap();
        let mut open = tokio::task::JoinSet::new();
        loop {
            let (stream, _) = listener.accept().await.unwrap();
            open.spawn(async move {
                let service = hyper::service::service_fn(|req: Request<hyper::body::Incoming>| async move {
                    let path = req.uri().path().to_string();
                    let body = req.into_body().collect().await.unwrap().to_bytes();
                    let rpc: Value = serde_json::from_slice(&body).unwrap_or_default();
                    let task = json!({
                        "id": "q-1", "contextId": "c-1",
                        "status": { "state": "TASK_STATE_WORKING", "message": { "messageId": "m", "taskId": "q-1", "parts": [{ "text": "q-1 is on it" }] } },
                    });
                    let nobody = json!({ "code": 404, "message": "no agent is served at tenant Nobody. Near it: Nobby" });
                    let (status, answer) = match (path.as_str(), rpc["method"].as_str()) {
                        ("/a2a/Slate/message:send", _) => (200, json!({ "task": task })),
                        ("/a2a/Slate/tasks/q-1", _) => (200, task),
                        ("/a2a", Some("GetTask")) if rpc["params"]["id"] == "q-1" => {
                            (200, json!({ "jsonrpc": "2.0", "id": rpc["id"], "result": task }))
                        }
                        ("/a2a", Some("SendMessage")) if rpc["params"]["tenant"] == "Slate" => {
                            (200, json!({ "jsonrpc": "2.0", "id": rpc["id"], "result": { "task": task } }))
                        }
                        ("/a2a", Some(_)) => (200, json!({ "jsonrpc": "2.0", "id": rpc["id"], "error": nobody })),
                        _ => (404, json!({ "error": nobody })),
                    };
                    Ok::<_, Infallible>(
                        Response::builder()
                            .status(status)
                            .body(Full::new(Bytes::from(answer.to_string())))
                            .unwrap(),
                    )
                });
                // Ends when the test ends QNTX.
                let _ended = hyper::server::conn::http1::Builder::new()
                    .serve_connection(TokioIo::new(stream), service)
                    .await;
            });
        }
    })
}

async fn ask(front: SocketAddr, by: &laye_me::Keypair, method: &str, path: &str, body: &Value) -> (u16, Value) {
    let stream = tokio::net::TcpStream::connect(front).await.unwrap();
    let (mut sender, conn) = hyper::client::conn::http1::handshake(TokioIo::new(stream))
        .await
        .unwrap();
    tokio::spawn(conn);
    let body = if method == "GET" { String::new() } else { body.to_string() };
    let req = Request::builder()
        .method(method)
        .uri(path)
        .header("host", "api.q.example")
        .header("authorization", format!("Signed {}", session_signs(by)))
        .header("content-type", "application/json")
        .body(Full::new(Bytes::from(body)))
        .unwrap();
    let resp = sender.send_request(req).await.unwrap();
    let status = resp.status().as_u16();
    let body = resp.into_body().collect().await.unwrap().to_bytes();
    let read = serde_json::from_slice(&body)
        .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&body).into_owned()));
    (status, read)
}

fn hello() -> Value {
    json!({ "message": { "messageId": "m-1", "role": "ROLE_USER", "parts": [{ "text": "hello" }], "contextId": "c-1" } })
}

/// Said to `name` over HTTP+JSON; the id laye answered with.
async fn say_to(front: SocketAddr, by: &laye_me::Keypair, name: &str) -> String {
    let (status, told) = ask(front, by, "POST", &format!("/a2a/{name}/message:send"), &hello()).await;
    assert_eq!(status, 200, "{told}");
    assert_eq!(told["task"]["status"]["state"], "TASK_STATE_SUBMITTED");
    told["task"]["id"].as_str().unwrap().to_string()
}

async fn until_state(front: SocketAddr, by: &laye_me::Keypair, path: &str, state: &str) -> Value {
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        let (status, task) = ask(front, by, "GET", path, &Value::Null).await;
        if status == 200 && task["status"]["state"] == state {
            return task;
        }
        assert!(Instant::now() < deadline, "never {state}: {status} {task}");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

fn kept(held: &Path) -> usize {
    std::fs::read_to_string(held).unwrap_or_default().lines().count()
}

/// Every Task kept beside `held`, as if it was said two hours before.
fn said_two_hours_ago(held: &Path) {
    let at = held.with_extension("tasks.jsonl");
    let older: String = std::fs::read_to_string(&at)
        .unwrap()
        .lines()
        .map(|line| {
            let mut task: Value = serde_json::from_str(line).unwrap();
            task["said"] = json!(now() - 7200);
            format!("{task}\n")
        })
        .collect();
    std::fs::write(&at, older).unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_name_qntx_refuses_is_told_to_whoever_said_it() {
    let (qntx, held) = (free_addr().await, held_at("refused"));
    let (front, run) = laye_front::start(config(qntx, held.clone()), laye_me::fresh()).await.unwrap();
    let (session, other) = (laye_me::fresh(), laye_me::fresh());

    let id = say_to(front.addr, &session, "Nobody").await;
    let path = format!("/a2a/Nobody/tasks/{id}");
    let (status, task) = ask(front.addr, &session, "GET", &path, &Value::Null).await;
    assert_eq!((status, &task["id"]), (200, &json!(id)), "asked after with QNTX down");
    assert_eq!(task["status"]["state"], "TASK_STATE_SUBMITTED");
    assert_eq!(task["contextId"], "c-1");
    let (status, _) = ask(front.addr, &other, "GET", &path, &Value::Null).await;
    assert_eq!(status, 503, "only whoever said it is told");

    let up = qntx_at(qntx);
    let task = until_state(front.addr, &session, &path, "TASK_STATE_FAILED").await;
    let why = task["status"]["message"]["parts"][0]["text"].as_str().unwrap();
    assert!(why.contains("Near it: Nobby"), "QNTX's own words: {why}");
    up.abort();

    // Still so after laye itself restarted, and with QNTX gone again.
    run.abort();
    assert!(run.await.unwrap_err().is_cancelled());
    let (front, _run) = laye_front::start(config(qntx, held.clone()), laye_me::fresh()).await.unwrap();
    until_state(front.addr, &session, &path, "TASK_STATE_FAILED").await;
    assert_eq!(kept(&held), 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn what_qntx_took_is_asked_of_qntx_under_layes_id() {
    let (qntx, held) = (free_addr().await, held_at("took"));
    let (front, _run) = laye_front::start(config(qntx, held), laye_me::fresh()).await.unwrap();
    let session = laye_me::fresh();
    let id = say_to(front.addr, &session, "Slate").await;
    let path = format!("/a2a/Slate/tasks/{id}");

    let up = qntx_at(qntx);
    let task = until_state(front.addr, &session, &path, "TASK_STATE_WORKING").await;
    assert_eq!(task["id"], json!(id));
    assert_eq!(task["status"]["message"]["taskId"], json!(id));
    assert_eq!(task["status"]["message"]["parts"][0]["text"], "q-1 is on it", "what was said is not touched");

    up.abort();
    assert!(up.await.unwrap_err().is_cancelled());
    let task = until_state(front.addr, &session, &path, "TASK_STATE_WORKING").await;
    let why = task["status"]["message"]["parts"][0]["text"].as_str().unwrap();
    assert!(why.contains("does not answer now"), "{why}");
}

/// A laye with no QNTX at all says it too: that is what a name nobody holds is.
#[tokio::test(flavor = "multi_thread")]
async fn a_name_nobody_held_within_the_hour_failed_with_qntx_never_up() {
    let (qntx, held) = (free_addr().await, held_at("hour"));
    let (front, run) = laye_front::start(config(qntx, held.clone()), laye_me::fresh()).await.unwrap();
    let session = laye_me::fresh();
    let id = say_to(front.addr, &session, "Nobody").await;
    let (_, own) = ask(front.addr, &session, "POST", "/a2a/message:send", &hello()).await;
    let own = own["task"]["id"].as_str().unwrap().to_string();
    assert_eq!(kept(&held), 2);
    run.abort();
    assert!(run.await.unwrap_err().is_cancelled());
    said_two_hours_ago(&held);

    let (front, _run) = laye_front::start(config(qntx, held.clone()), laye_me::fresh()).await.unwrap();
    let task = until_state(front.addr, &session, &format!("/a2a/Nobody/tasks/{id}"), "TASK_STATE_FAILED").await;
    let why = task["status"]["message"]["parts"][0]["text"].as_str().unwrap();
    assert!(why.contains("nobody held the name Nobody"), "{why}");
    // The node's own agent is no name: what was said to it waits for its node.
    until_state(front.addr, &session, &format!("/a2a/tasks/{own}"), "TASK_STATE_SUBMITTED").await;
    assert_eq!(kept(&held), 1);
}

/// Asked after in the version and binding it was said in.
#[tokio::test(flavor = "multi_thread")]
async fn a_task_is_asked_after_in_03_and_10_over_each_binding() {
    let (qntx, held) = (free_addr().await, held_at("bindings"));
    let (front, _run) = laye_front::start(config(qntx, held), laye_me::fresh()).await.unwrap();
    let session = laye_me::fresh();
    let rpc = |method: &str, params: Value| json!({ "jsonrpc": "2.0", "id": 7, "method": method, "params": params });
    let mut to_nobody = hello();
    to_nobody["tenant"] = json!("Nobody");
    let mut to_slate = hello();
    to_slate["tenant"] = json!("Slate");

    let (_, sent) = ask(front.addr, &session, "POST", "/a2a", &rpc("SendMessage", to_nobody)).await;
    let refused = sent["result"]["task"]["id"].clone();
    let (_, sent) = ask(front.addr, &session, "POST", "/a2a", &rpc("SendMessage", to_slate)).await;
    let took = sent["result"]["task"]["id"].clone();

    let (status, told) = ask(front.addr, &session, "POST", "/a2a", &rpc("GetTask", json!({ "id": refused }))).await;
    assert_eq!((status, &told["id"]), (200, &json!(7)));
    assert_eq!(told["result"]["status"]["state"], "TASK_STATE_SUBMITTED");

    let _up = qntx_at(qntx);
    let rest = format!("/a2a/Nobody/tasks/{}", refused.as_str().unwrap());
    // QNTX's refusal over JSON-RPC is a 200.
    until_state(front.addr, &session, &rest, "TASK_STATE_FAILED").await;

    let (_, told) = ask(front.addr, &session, "POST", "/a2a/0.3", &rpc("tasks/get", json!({ "id": refused }))).await;
    assert_eq!(told["result"]["kind"], "task");
    assert_eq!(told["result"]["status"]["state"], "failed");
    assert_eq!(told["result"]["status"]["message"]["parts"][0]["kind"], "text");

    let rest_03 = format!("/a2a/0.3/v1/tasks/{}", refused.as_str().unwrap());
    let told = until_state(front.addr, &session, &rest_03, "TASK_STATE_FAILED").await;
    assert!(told["status"]["message"]["content"][0]["text"].is_string());

    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        let (_, told) = ask(front.addr, &session, "POST", "/a2a", &rpc("GetTask", json!({ "id": took }))).await;
        if told["result"]["status"]["state"] == "TASK_STATE_WORKING" {
            assert_eq!(told["result"]["id"], took);
            break;
        }
        assert!(Instant::now() < deadline, "{told}");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}
