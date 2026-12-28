#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

// "You would think that there has to be a button on the you page that lets you log out."
// "You would think that a user is allowed to log out a session from there"
// "once all sessions but the active session isn’t active anymore, that’s when a grayed out button “delete account” would be be clickable"
// "something to be said about like the root account should it be deletable. I don't think so."
//
// 「[Opus 5.6] What laye tells a person of themselves, the sessions they log out, and their account, deleted. Each test runs a real」
// 「[Opus 5.6] etcd, the `etcd` on PATH or the one $ETCD names.」

use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64URL;
use bytes::Bytes;
use http_body_util::{BodyExt, Full};
use hyper::Request;
use hyper_util::rt::TokioIo;
use laye_front::etcd::{Op, Stays};
use laye_front::passkeys::PasskeysAt;
use laye_front::{Config, NamesAt};
use laye_me::{BindingClaim, Keypair, SignedBinding};
use tokio::net::TcpListener;

const RP: &str = "laye.example";
const TIM: &str = "google:tim-1";

struct Etcd {
    child: Child,
    at: String,
    data: PathBuf,
}

impl Drop for Etcd {
    fn drop(&mut self) {
        if let Err(e) = self.child.kill() {
            eprintln!("the etcd of this test was not stopped: {e}");
        }
        if let Err(e) = self.child.wait() {
            eprintln!("the etcd of this test did not end: {e}");
        }
        if let Err(e) = std::fs::remove_dir_all(&self.data) {
            eprintln!("{} was not removed: {e}", self.data.display());
        }
    }
}

async fn free_addr() -> SocketAddr {
    TcpListener::bind("127.0.0.1:0").await.unwrap().local_addr().unwrap()
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("laye-you-{name}-{}", std::process::id()));
    if let Err(e) = std::fs::remove_dir_all(&dir) {
        assert_eq!(e.kind(), std::io::ErrorKind::NotFound, "{e}");
    }
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

async fn etcd(name: &str) -> Etcd {
    let binary = std::env::var("ETCD").unwrap_or_else(|_| "etcd".into());
    let (client, peer) = (free_addr().await, free_addr().await);
    let data = scratch(&format!("{name}-etcd"));
    let said = scratch(&format!("{name}-etcd-said")).join("stderr");
    let child = Command::new(&binary)
        .args(["--name", "t", "--data-dir"])
        .arg(&data)
        .args([
            "--listen-client-urls",
            &format!("http://{client}"),
            "--advertise-client-urls",
            &format!("http://{client}"),
            "--listen-peer-urls",
            &format!("http://{peer}"),
            "--initial-advertise-peer-urls",
            &format!("http://{peer}"),
            "--initial-cluster",
            &format!("t=http://{peer}"),
        ])
        .stdout(Stdio::null())
        .stderr(std::fs::File::create(&said).unwrap())
        .spawn()
        .unwrap_or_else(|e| panic!("{binary} did not start; these tests run a real etcd: {e}"));
    let etcd = Etcd { child, at: format!("http://{client}"), data };
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        if let Ok(answer) = ask(client, "POST", "/v3/kv/range", "", r#"{"key":"AA=="}"#).await
            && answer.status == 200
        {
            return etcd;
        }
        assert!(
            Instant::now() < deadline,
            "etcd at {client} never answered; it said: {}",
            std::fs::read_to_string(&said).unwrap_or_else(|e| e.to_string())
        );
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

struct Answer {
    status: u16,
    body: serde_json::Value,
    text: String,
}

/// 「[Opus 5.6] Asks as the app does: with the session it holds, as its bearer and as laye's cookie.」
async fn ask(to: SocketAddr, method: &str, path: &str, session: &str, body: &str) -> Result<Answer, String> {
    let stream = tokio::net::TcpStream::connect(to).await.map_err(|e| e.to_string())?;
    let (mut sender, conn) = hyper::client::conn::http1::handshake(TokioIo::new(stream))
        .await
        .map_err(|e| e.to_string())?;
    tokio::spawn(conn);
    let mut req = Request::builder()
        .method(method)
        .uri(path)
        .header("host", RP)
        .header("content-type", "application/json");
    if !session.is_empty() {
        req = req.header("authorization", format!("Bearer {session}")).header("cookie", format!("laye_person={session}"));
    }
    let resp = sender
        .send_request(req.body(Full::new(Bytes::from(body.to_string()))).unwrap())
        .await
        .map_err(|e| e.to_string())?;
    let status = resp.status().as_u16();
    let bytes = resp.into_body().collect().await.map_err(|e| e.to_string())?.to_bytes();
    let text = String::from_utf8_lossy(&bytes).into_owned();
    Ok(Answer { status, body: serde_json::from_str(&text).unwrap_or(serde_json::Value::Null), text })
}

async fn get(to: SocketAddr, path: &str, session: &str) -> Answer {
    ask(to, "GET", path, session, "").await.unwrap()
}

async fn post(to: SocketAddr, path: &str, session: &str, body: &serde_json::Value) -> Answer {
    ask(to, "POST", path, session, &body.to_string()).await.unwrap()
}

async fn laye(name: &str, etcd: &str, roots: Vec<String>, signer: &Keypair) -> SocketAddr {
    let dir = scratch(name);
    let (front, _run) = laye_front::start(
        Config {
            listen: "127.0.0.1:0".parse().unwrap(),
            qntx: format!("http://{}", free_addr().await),
            qntx_did: "did:key:z6MkqntxNodeStandsHere".into(),
            public_origins: vec![format!("https://{RP}")],
            held_at: dir.join("held.jsonl"),
            root_identities: roots,
            binding_signers: vec![hex(&public(signer))],
            issuer: format!("https://{RP}"),
            nodes: Vec::new(),
            invitations_at: dir.join("invitations.jsonl"),
            ceremony_at: "https://node.example".into(),
            names: Some(NamesAt {
                etcd: etcd.into(),
                admitters: Vec::new(),
                etcd_user: None,
                etcd_password_file: None,
            }),
            passkeys: Some(PasskeysAt { rp_id: RP.into(), origins: vec![format!("https://{RP}")] }),
            web: None,
            apns: None,
            pack_nodes: Vec::new(),
            pack_at: std::collections::BTreeMap::new(),
            governed: None,
            provenance: None,
            c: None,
            nats: None,
            rns: None,
        },
        laye_me::fresh(),
    )
    .await
    .unwrap();
    front.addr
}

fn did(key: &Keypair) -> String {
    laye_peer::did_of(key).unwrap()
}

fn public(key: &Keypair) -> [u8; 32] {
    laye_me::didkey::decode(&did(key)).unwrap()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs()
}

/// 「[Opus 5.6] The account a key is bound to, as the ceremony signs it, `at` a second.」
fn bound(signer: &Keypair, key: &Keypair, account: &str, at: u64) -> SignedBinding {
    let claim = BindingClaim {
        peer_pubkey: public(key),
        provider: "google".into(),
        canonical_id: account.into(),
        handle: Some("tim@example.com".into()),
        issued_at: at,
    };
    let signature = signer.sign(&claim.canonical_bytes()).unwrap();
    SignedBinding { claim, signature, signer_pubkey: public(signer) }
}

/// 「[Opus 5.6] The app, signing in at laye with its key.」
async fn signs_in(at: SocketAddr, key: &Keypair, bindings: &[SignedBinding], invite: Option<&str>) -> Answer {
    let challenge = get(at, "/laye/challenge", "").await.body["challenge"].as_str().unwrap().to_string();
    let proof = serde_json::json!({
        "did": did(key),
        "signature": B64URL.encode(key.sign(challenge.as_bytes()).unwrap()),
        "challenge": challenge,
        "bindings": bindings,
        "invite": invite,
    });
    post(at, "/laye/session", "", &proof).await
}

fn session(given: &Answer) -> String {
    assert_eq!(given.status, 200, "{}", given.text);
    given.body["session"].as_str().unwrap().to_string()
}

/// 「[Opus 5.6] An invitation of the root's, for one: its code.」
async fn invited(at: SocketAddr, root: &str) -> String {
    let made = post(at, "/laye/invitations", root, &serde_json::json!({ "seats": 1 })).await;
    assert_eq!(made.status, 200, "{}", made.text);
    made.body["code"].as_str().unwrap().to_string()
}

fn kept(etcd: &Etcd) -> laye_front::etcd::Etcd {
    laye_front::etcd::Etcd::new(
        &etcd.at,
        hyper_util::client::legacy::Client::builder(hyper_util::rt::TokioExecutor::new()).build_http(),
    )
}

/// 「[Opus 5.6] A second later: what is signed in after a log out is told from what was before it by the second.」
async fn a_second_later() {
    tokio::time::sleep(Duration::from_millis(1100)).await;
}

fn keys_of(you: &Answer) -> Vec<(String, String, bool)> {
    you.body["sessions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| (s["key"].as_str().unwrap().into(), s["type"].as_str().unwrap().into(), s["active"].as_bool().unwrap()))
        .collect()
}

// Tim: the happy path.

#[tokio::test]
async fn tim_is_told_who_he_is_and_where_he_is_signed_in() {
    let (store, signer, root, phone, desk) = (etcd("told").await, laye_me::fresh(), laye_me::fresh(), laye_me::fresh(), laye_me::fresh());
    let at = laye("told", &store.at, vec![did(&root)], &signer).await;
    let roots = session(&signs_in(at, &root, &[], None).await);
    let code = invited(at, &roots).await;

    let on_phone = session(&signs_in(at, &phone, &[bound(&signer, &phone, TIM, now())], Some(&code)).await);
    session(&signs_in(at, &desk, &[bound(&signer, &desk, TIM, now())], None).await);

    let you = get(at, "/laye/you", &on_phone).await;
    assert_eq!(you.status, 200, "{}", you.text);
    assert_eq!(you.body["level"], "USER");
    assert_eq!(you.body["identities"], serde_json::json!([{ "provider": "google", "account": "tim@example.com" }]));
    assert!(you.body["connector"].is_null(), "root's connector is told to somebody who is no root: {}", you.text);
    let mut keys = keys_of(&you);
    assert_eq!(keys.remove(0), (did(&phone), "device".into(), true), "the active one stands first");
    assert_eq!(keys, [(did(&desk), "device".to_string(), false)]);
}

#[tokio::test]
async fn tim_logs_out_a_session_and_it_is_out() {
    let (store, signer, root, phone, desk) = (etcd("out").await, laye_me::fresh(), laye_me::fresh(), laye_me::fresh(), laye_me::fresh());
    let at = laye("out", &store.at, vec![did(&root)], &signer).await;
    let roots = session(&signs_in(at, &root, &[], None).await);
    let code = invited(at, &roots).await;
    let old = bound(&signer, &desk, TIM, now());
    let on_phone = session(&signs_in(at, &phone, &[bound(&signer, &phone, TIM, now())], Some(&code)).await);
    let on_desk = session(&signs_in(at, &desk, std::slice::from_ref(&old), None).await);

    let out = post(at, "/laye/you/out", &on_phone, &serde_json::json!({ "key": did(&desk) })).await;
    assert_eq!(out.status, 200, "{}", out.text);

    assert_eq!(get(at, "/laye/you", &on_desk).await.status, 401, "a session that was logged out is still taken");
    assert_eq!(keys_of(&get(at, "/laye/you", &on_phone).await).len(), 1);
    let again = signs_in(at, &desk, std::slice::from_ref(&old), None).await;
    assert_eq!(again.status, 403, "it came back in with what it still held: {}", again.text);

    // 「[Opus 5.6] Whoever signs in there again, at Google, is in again.」
    a_second_later().await;
    let proven = signs_in(at, &desk, &[bound(&signer, &desk, TIM, now())], None).await;
    assert_eq!(get(at, "/laye/you", &session(&proven)).await.status, 200);
}

#[tokio::test]
async fn tim_deletes_his_account_once_the_active_session_is_the_only_one() {
    let (store, signer, root, phone, desk) = (etcd("deleted").await, laye_me::fresh(), laye_me::fresh(), laye_me::fresh(), laye_me::fresh());
    let at = laye("deleted", &store.at, vec![did(&root)], &signer).await;
    let roots = session(&signs_in(at, &root, &[], None).await);
    let code = invited(at, &roots).await;
    let proof = bound(&signer, &phone, TIM, now());
    let on_phone = session(&signs_in(at, &phone, std::slice::from_ref(&proof), Some(&code)).await);
    session(&signs_in(at, &desk, &[bound(&signer, &desk, TIM, now())], None).await);
    let phones = serde_json::json!({ "token": "ab".repeat(32) });
    assert_eq!(post(at, "/api/phones", &on_phone, &phones).await.status, 200);

    let early = post(at, "/laye/you/delete", &on_phone, &serde_json::json!({})).await;
    assert_eq!(early.status, 409, "deleted while another session stands: {}", early.text);

    post(at, "/laye/you/out", &on_phone, &serde_json::json!({ "key": did(&desk) })).await;
    let gone = post(at, "/laye/you/delete", &on_phone, &serde_json::json!({})).await;
    assert_eq!(gone.status, 200, "{}", gone.text);

    assert_eq!(get(at, "/laye/you", &on_phone).await.status, 401, "the session of a deleted account is still taken");
    let back = signs_in(at, &phone, std::slice::from_ref(&proof), None).await;
    assert_eq!(back.status, 403, "{}", back.text);
    let etcd = kept(&store);
    for under in ["/people/", "/island/phones/", "/users/in/"] {
        let left: Vec<String> = etcd.under(under).await.unwrap().into_iter().map(|(at, _)| at).filter(|at| !at.contains(&did(&root))).collect();
        assert!(left.is_empty(), "left of a deleted account: {left:?}");
    }
    // 「[Opus 5.6] A deleted account is let in as anybody is: by an invitation.」
    a_second_later().await;
    let code = invited(at, &roots).await;
    let new = signs_in(at, &phone, &[bound(&signer, &phone, TIM, now())], Some(&code)).await;
    assert_eq!(get(at, "/laye/you", &session(&new)).await.status, 200);
}

// Spike: what is refused.

#[tokio::test]
async fn spike_cannot_delete_the_root_account() {
    let (store, signer, root) = (etcd("root").await, laye_me::fresh(), laye_me::fresh());
    let at = laye("root", &store.at, vec![did(&root)], &signer).await;
    let roots = session(&signs_in(at, &root, &[], None).await);
    let you = get(at, "/laye/you", &roots).await;
    assert_eq!(you.body["deletable"], false, "{}", you.text);
    assert_eq!(you.body["connector"], false, "nobody added root's connector: {}", you.text);
    let gone = post(at, "/laye/you/delete", &roots, &serde_json::json!({})).await;
    assert_eq!(gone.status, 403, "{}", gone.text);
    assert_eq!(get(at, "/laye/you", &roots).await.status, 200);
}

#[tokio::test]
async fn spike_cannot_log_out_somebody_else_or_ask_as_nobody() {
    let (store, signer, root, phone) = (etcd("theirs").await, laye_me::fresh(), laye_me::fresh(), laye_me::fresh());
    let at = laye("theirs", &store.at, vec![did(&root)], &signer).await;
    let roots = session(&signs_in(at, &root, &[], None).await);
    let code = invited(at, &roots).await;
    let tims = session(&signs_in(at, &phone, &[bound(&signer, &phone, TIM, now())], Some(&code)).await);

    let theirs = post(at, "/laye/you/out", &tims, &serde_json::json!({ "key": did(&root) })).await;
    assert_eq!(theirs.status, 404, "{}", theirs.text);
    assert_eq!(get(at, "/laye/you", &roots).await.status, 200);
    for path in ["/laye/you/out", "/laye/you/delete"] {
        assert_eq!(post(at, path, "", &serde_json::json!({ "key": did(&root) })).await.status, 401);
    }
    assert_eq!(get(at, "/laye/you", "").await.status, 401);
}

// Jenny: several ways in, one human, and everything laye kept of them.

#[tokio::test]
async fn jennys_two_accounts_are_one_person_and_all_of_it_goes() {
    let (store, signer, root, phone, desk) = (etcd("jenny").await, laye_me::fresh(), laye_me::fresh(), laye_me::fresh(), laye_me::fresh());
    let at = laye("jenny", &store.at, vec![did(&root)], &signer).await;
    let roots = session(&signs_in(at, &root, &[], None).await);
    let (first, second) = (invited(at, &roots).await, invited(at, &roots).await);
    let kv = kept(&store);
    let user = serde_json::json!({
        "id": "jenny", "name": "Jenny", "by": "did:key:z6MkLayeHere", "at": 1,
        "keys": [{ "did": did(&phone), "origin": "DEVICE" }],
        "accounts": [{ "provider": "google", "canonical_id": "google:jenny", "handle": "jenny@example.com" }, { "provider": "github", "canonical_id": "github:jenny", "handle": "jenny" }],
    });
    let put = |at: &str, value: String| Op::Put(at.into(), value.into_bytes(), Stays::UntilTakenOut);
    let yes = |person: &str| serde_json::json!({ "person": person, "level": "USER", "label": "ag", "at": 1, "by": "did:key:z6MkLayeHere" }).to_string();
    kv.txn(&[], vec![
        put("/users/jenny", user.to_string()), put("/users/named/jenny", "jenny".into()),
        put("/routes/google:jenny", "jenny".into()), put("/routes/github:jenny", "jenny".into()), put(&format!("/routes/{}", did(&phone)), "jenny".into()),
        put("/people/google:jenny", r#"{"name":"Jenny","picture":"","account":"jenny@example.com"}"#.into()),
        put("/keys/did:key:z6MkHerAgent", yes("jenny")), put("/keys/did:key:z6MkAnothers", yes(TIM)),
    ]).await.unwrap();

    let on_phone = session(&signs_in(at, &phone, &[bound(&signer, &phone, "google:jenny", now())], Some(&first)).await);
    let on_desk = session(&signs_in(at, &desk, &[bound(&signer, &desk, "github:jenny", now())], Some(&second)).await);
    let you = get(at, "/laye/you", &on_phone).await;
    assert_eq!(you.body["name"], "Jenny", "{}", you.text);
    assert_eq!(you.body["identities"].as_array().unwrap().len(), 2, "{}", you.text);
    assert_eq!(keys_of(&you).len(), 2, "{}", you.text);

    assert_eq!(post(at, "/laye/you/out", &on_phone, &serde_json::json!({ "key": did(&desk) })).await.status, 200);
    assert_eq!(get(at, "/laye/you", &on_desk).await.status, 401);
    let gone = post(at, "/laye/you/delete", &on_phone, &serde_json::json!({})).await;
    assert_eq!(gone.status, 200, "{}", gone.text);

    for at in ["/users/jenny", "/users/named/jenny", "/routes/google:jenny", "/routes/github:jenny", &format!("/routes/{}", did(&phone)), "/people/google:jenny", "/keys/did:key:z6MkHerAgent"] {
        assert!(kv.get(at).await.unwrap().is_none(), "{at} is left of a deleted account");
    }
    assert!(kv.get("/keys/did:key:z6MkAnothers").await.unwrap().is_some(), "another's agent went with her");
    for (key, account) in [(&phone, "google:jenny"), (&desk, "github:jenny")] {
        a_second_later().await;
        let back = signs_in(at, key, &[bound(&signer, key, account, now())], None).await;
        assert_eq!(back.status, 403, "{account} still comes in: {}", back.text);
    }
}
