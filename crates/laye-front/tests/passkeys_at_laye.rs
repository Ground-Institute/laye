#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

// "AND LAYE OWNS IDENTITY"
// "QNTX CAN GO DOWN"
// "WHILE LAYE IS STILL THERE"
// "QNTX can be the thing that holds stuff durably"
// "why would it not be able to be many ?"
//
// The authenticator here is software: an ed25519 key answering as a platform
// passkey does, with the flags a person's touch sets. Each test runs a real
// etcd, the `etcd` on PATH or the one $ETCD names, and no QNTX answers.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64URL;
use bytes::Bytes;
use ciborium::Value;
use http_body_util::{BodyExt, Full};
use hyper::Request;
use hyper_util::rt::TokioIo;
use laye_front::passkeys::PasskeysAt;
use laye_front::{Config, NamesAt};
use laye_me::{BindingClaim, Keypair, SignedBinding};
use serde_json::json;
use sha2::{Digest, Sha256};
use tokio::net::TcpListener;

const RP: &str = "laye.example";
const AT_RP: &str = "https://laye.example";
const AT_L: &str = "https://l.example";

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
    let held = TcpListener::bind("127.0.0.1:0").await.unwrap();
    held.local_addr().unwrap()
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("laye-passkeys-{name}-{}", std::process::id()));
    if let Err(e) = std::fs::remove_dir_all(&dir) {
        assert_eq!(e.kind(), std::io::ErrorKind::NotFound, "{e}");
    }
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// 「[Fable 5.2] What etcd wrote of why, its last lines: read when it ended or never answered.」
fn last_said(log: &std::path::Path) -> String {
    let said = std::fs::read_to_string(log).unwrap_or_default();
    let lines: Vec<&str> = said.lines().collect();
    lines[lines.len().saturating_sub(6)..].join("\n")
}

// 「[Fable 5.2] Each test asks for two free ports and hands them to an etcd, and the tests of」
// 「[Fable 5.2] this file run at once. On 2026-11-29 one etcd of thirteen never answered in CI」
// 「[Fable 5.2] and the test waited its twenty seconds out, with etcd's own words thrown away.」
// 「[Fable 5.2] So what etcd says is kept, an etcd that ended is said with its reason and」
// 「[Fable 5.2] started again on other ports, and one that never answers fails with its words.」
async fn etcd(name: &str) -> Etcd {
    let binary = std::env::var("ETCD").unwrap_or_else(|_| "etcd".into());
    for start in 0..5 {
        let client = free_addr().await;
        let peer = free_addr().await;
        let data = scratch(&format!("{name}-etcd-{start}"));
        let log = data.with_extension("log");
        let said = std::fs::File::create(&log)
            .unwrap_or_else(|e| panic!("{} was not made: {e}", log.display()));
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
            .stderr(Stdio::from(said))
            .spawn()
            .unwrap_or_else(|e| panic!("{binary} did not start; these tests run a real etcd: {e}"));
        let mut etcd = Etcd {
            child,
            at: format!("http://{client}"),
            data,
        };
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            if let Ok(answer) = ask(
                client,
                "127.0.0.1",
                "POST",
                "/v3/kv/range",
                "",
                r#"{"key":"AA=="}"#,
            )
            .await
                && answer.status == 200
            {
                return etcd;
            }
            if let Ok(Some(ended)) = etcd.child.try_wait() {
                eprintln!(
                    "etcd at {client} ended ({ended}) before it answered, and is started again:\n{}",
                    last_said(&log)
                );
                break;
            }
            assert!(
                Instant::now() < deadline,
                "etcd at {client} never answered:\n{}",
                last_said(&log)
            );
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }
    panic!("etcd ended before it answered, five times: what it said each time is above");
}

struct Answer {
    status: u16,
    body: serde_json::Value,
    text: String,
    cookie: Option<String>,
    location: Option<String>,
}

async fn ask(
    to: SocketAddr,
    host: &str,
    method: &str,
    path: &str,
    cookie: &str,
    body: &str,
) -> Result<Answer, String> {
    let stream = tokio::net::TcpStream::connect(to)
        .await
        .map_err(|e| e.to_string())?;
    let (mut sender, conn) = hyper::client::conn::http1::handshake(TokioIo::new(stream))
        .await
        .map_err(|e| e.to_string())?;
    tokio::spawn(conn);
    let mut req = Request::builder()
        .method(method)
        .uri(path)
        .header("host", host)
        .header("content-type", "application/json");
    if !cookie.is_empty() {
        req = req.header("cookie", cookie);
    }
    let resp = sender
        .send_request(req.body(Full::new(Bytes::from(body.to_string()))).unwrap())
        .await
        .map_err(|e| e.to_string())?;
    let status = resp.status().as_u16();
    let cookie = resp
        .headers()
        .get("set-cookie")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(';').next())
        .map(str::to_string);
    let location = resp
        .headers()
        .get("location")
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);
    let bytes = resp
        .into_body()
        .collect()
        .await
        .map_err(|e| e.to_string())?
        .to_bytes();
    let text = String::from_utf8_lossy(&bytes).into_owned();
    Ok(Answer {
        status,
        body: serde_json::from_str(&text).unwrap_or(serde_json::Value::Null),
        text,
        cookie,
        location,
    })
}

/// A laye on this etcd, with nothing behind it: its QNTX never answers.
async fn laye(name: &str, etcd: &str, roots: Vec<String>, signers: Vec<String>) -> SocketAddr {
    laye_for(name, etcd, roots, signers, Vec::new()).await
}

/// 「[Fable 5.2] The same laye, logging people in for these nodes.」
async fn laye_for(
    name: &str,
    etcd: &str,
    roots: Vec<String>,
    signers: Vec<String>,
    nodes: Vec<laye_front::Node>,
) -> SocketAddr {
    laye_as(name, etcd, roots, signers, nodes, None).await
}

/// 「[Fable 5.2] A laye ground says is administered by `administrator`, when it names one.」
async fn laye_as(
    name: &str,
    etcd: &str,
    roots: Vec<String>,
    signers: Vec<String>,
    nodes: Vec<laye_front::Node>,
    administrator: Option<&str>,
) -> SocketAddr {
    laye_behind(
        name,
        etcd,
        roots,
        signers,
        nodes,
        administrator,
        "did:key:z6MkqntxNodeStandsHere",
    )
    .await
}

/// 「[Fable 5.2] The same laye, in front of the node that signs as `node`.」
async fn laye_behind(
    name: &str,
    etcd: &str,
    roots: Vec<String>,
    signers: Vec<String>,
    nodes: Vec<laye_front::Node>,
    administrator: Option<&str>,
    node: &str,
) -> SocketAddr {
    let nobody = free_addr().await;
    laye_before(
        name,
        etcd,
        roots,
        signers,
        nodes,
        administrator,
        node,
        nobody,
    )
    .await
}

/// 「[Opus 5.5] The same laye, where that node answers at `qntx`.」
#[allow(clippy::too_many_arguments)]
async fn laye_before(
    name: &str,
    etcd: &str,
    roots: Vec<String>,
    signers: Vec<String>,
    nodes: Vec<laye_front::Node>,
    administrator: Option<&str>,
    node: &str,
    qntx: SocketAddr,
) -> SocketAddr {
    laye_asking(name, etcd, roots, signers, nodes, administrator, node, qntx, None).await
}

/// 「[Opus 5.6] The same laye, asking on the phone of who administers it.」
#[allow(clippy::too_many_arguments)]
async fn laye_asking(
    name: &str,
    etcd: &str,
    roots: Vec<String>,
    signers: Vec<String>,
    nodes: Vec<laye_front::Node>,
    administrator: Option<&str>,
    node: &str,
    qntx: SocketAddr,
    rns: Option<laye_front::asks_the_phone::RnsAt>,
) -> SocketAddr {
    let dir = scratch(name);
    let (front, _run) = laye_front::start(
        Config {
            listen: "127.0.0.1:0".parse().unwrap(),
            qntx: format!("http://{qntx}"),
            qntx_did: node.into(),
            public_origins: vec![AT_RP.into(), "https://api.q.example".into()],
            held_at: dir.join("held.jsonl"),
            root_identities: roots,
            binding_signers: signers,
            issuer: AT_RP.into(),
            nodes,
            invitations_at: dir.join("invitations.jsonl"),
            ceremony_at: "https://node.example".into(),
            names: Some(NamesAt {
                etcd: etcd.into(),
                admitters: Vec::new(),
                etcd_user: None,
                etcd_password_file: None,
            }),
            passkeys: Some(PasskeysAt {
                rp_id: RP.into(),
                origins: vec![AT_RP.into(), AT_L.into()],
            }),
            web: None,
            pack_nodes: Vec::new(),
            pack_at: std::collections::BTreeMap::new(),
            governed: administrator.map(|who| laye_front::Governed {
                url: AT_RP.into(),
                org: "Ground-Institute".into(),
                administrator: who.into(),
            }),
            c: None,
            nats: None,
            rns,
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
    key.clone().try_into_ed25519().unwrap().public().to_bytes()
}

fn host(origin: &str) -> &str {
    origin.split_once("://").unwrap().1
}

/// A passkey, as software: its key, its id, and what its counter says next.
struct Authenticator {
    key: Keypair,
    id: Vec<u8>,
    count: u32,
    /// The key the passkey derives on this device (the PRF's).
    owner: Keypair,
}

impl Authenticator {
    fn new() -> Self {
        Authenticator {
            key: laye_me::fresh(),
            id: rand::random::<[u8; 16]>().to_vec(),
            count: 0,
            owner: laye_me::fresh(),
        }
    }

    fn auth_data(&self, flags: u8, with_key: bool) -> Vec<u8> {
        let mut data = Sha256::digest(RP.as_bytes()).to_vec();
        data.push(flags);
        data.extend(self.count.to_be_bytes());
        if with_key {
            data.extend([0u8; 16]);
            data.extend(u16::try_from(self.id.len()).unwrap().to_be_bytes());
            data.extend(&self.id);
            let cose = Value::Map(vec![
                (Value::from(1), Value::from(1)),
                (Value::from(3), Value::from(-8)),
                (Value::from(-1), Value::from(6)),
                (Value::from(-2), Value::Bytes(public(&self.key).to_vec())),
            ]);
            ciborium::into_writer(&cose, &mut data).unwrap();
        }
        data
    }

    fn client_data(kind: &str, challenge: &str, origin: &str) -> Vec<u8> {
        json!({ "type": kind, "challenge": challenge, "origin": origin, "crossOrigin": false })
            .to_string()
            .into_bytes()
    }

    fn owner_proof(&self, challenge: &str) -> serde_json::Value {
        json!({
            "user_did": did(&self.owner),
            "user_did_signature": B64URL.encode(self.owner.sign(challenge.as_bytes()).unwrap()),
        })
    }

    /// navigator.credentials.create, answered.
    fn create(&self, challenge: &str, origin: &str) -> serde_json::Value {
        let auth = self.auth_data(0x01 | 0x04 | 0x40, true);
        let attested = Value::Map(vec![
            (Value::from("fmt"), Value::from("none")),
            (Value::from("attStmt"), Value::Map(Vec::new())),
            (Value::from("authData"), Value::Bytes(auth)),
        ]);
        let mut object = Vec::new();
        ciborium::into_writer(&attested, &mut object).unwrap();
        let mut made = json!({
            "id": B64URL.encode(&self.id),
            "rawId": B64URL.encode(&self.id),
            "type": "public-key",
            "response": {
                "clientDataJSON": B64URL.encode(Self::client_data("webauthn.create", challenge, origin)),
                "attestationObject": B64URL.encode(object),
            },
        });
        made.as_object_mut()
            .unwrap()
            .extend(self.owner_proof(challenge).as_object().unwrap().clone());
        made
    }

    /// navigator.credentials.get, answered, with the person's touch.
    fn get(&mut self, challenge: &str, origin: &str) -> serde_json::Value {
        self.count += 1;
        let auth = self.auth_data(0x01 | 0x04, false);
        let client = Self::client_data("webauthn.get", challenge, origin);
        let mut signed = auth.clone();
        signed.extend(Sha256::digest(&client));
        let mut got = json!({
            "id": B64URL.encode(&self.id),
            "rawId": B64URL.encode(&self.id),
            "type": "public-key",
            "response": {
                "clientDataJSON": B64URL.encode(&client),
                "authenticatorData": B64URL.encode(auth),
                "signature": B64URL.encode(self.key.sign(&signed).unwrap()),
                "userHandle": "",
            },
        });
        got.as_object_mut()
            .unwrap()
            .extend(self.owner_proof(challenge).as_object().unwrap().clone());
        got
    }
}

/// laye's page, proving the browser's key: the challenge laye issued, signed.
async fn first_half(
    front: SocketAddr,
    origin: &str,
    browser: &Keypair,
    bindings: &[SignedBinding],
) -> serde_json::Value {
    let challenge = ask(front, host(origin), "GET", "/laye/challenge", "", "")
        .await
        .unwrap()
        .body["challenge"]
        .as_str()
        .unwrap()
        .to_string();
    json!({
        "did": did(browser),
        "signature": B64URL.encode(browser.sign(challenge.as_bytes()).unwrap()),
        "challenge": challenge,
        "bindings": bindings,
    })
}

/// A passkey made at `origin` for whoever `browser` proves.
async fn enrol(
    front: SocketAddr,
    origin: &str,
    browser: &Keypair,
    bindings: &[SignedBinding],
    passkey: &Authenticator,
) -> Answer {
    let login = first_half(front, origin, browser, bindings).await;
    let begun = ask(
        front,
        host(origin),
        "POST",
        "/laye/passkey/enrol/begin",
        "",
        &login.to_string(),
    )
    .await
    .unwrap();
    assert_eq!(begun.status, 200, "{}", begun.text);
    assert_eq!(begun.body["publicKey"]["rp"]["id"], RP);
    let challenge = begun.body["publicKey"]["challenge"].as_str().unwrap();
    let made = passkey.create(challenge, origin);
    ask(
        front,
        host(origin),
        "POST",
        "/laye/passkey/enrol/finish",
        "",
        &made.to_string(),
    )
    .await
    .unwrap()
}

async fn sign_in(front: SocketAddr, origin: &str, passkey: &mut Authenticator) -> Answer {
    let begun = ask(
        front,
        host(origin),
        "POST",
        "/laye/passkey/signin/begin",
        "",
        "{}",
    )
    .await
    .unwrap();
    assert_eq!(begun.status, 200, "{}", begun.text);
    let challenge = begun.body["publicKey"]["challenge"]
        .as_str()
        .unwrap()
        .to_string();
    let got = passkey.get(&challenge, origin);
    ask(
        front,
        host(origin),
        "POST",
        "/laye/passkey/signin/finish",
        "",
        &got.to_string(),
    )
    .await
    .unwrap()
}

async fn kept(etcd: &str, passkey: &Authenticator) -> serde_json::Value {
    let to: SocketAddr = etcd.trim_start_matches("http://").parse().unwrap();
    let key = base64::engine::general_purpose::STANDARD
        .encode(format!("/passkeys/{}", B64URL.encode(&passkey.id)));
    let answer = ask(
        to,
        "127.0.0.1",
        "POST",
        "/v3/kv/range",
        "",
        &json!({ "key": key }).to_string(),
    )
    .await
    .unwrap();
    let value = answer.body["kvs"][0]["value"].as_str().unwrap();
    serde_json::from_slice(
        &base64::engine::general_purpose::STANDARD
            .decode(value)
            .unwrap(),
    )
    .unwrap()
}

fn binding(by: &Keypair, browser: &Keypair, account: &str) -> SignedBinding {
    let claim = BindingClaim {
        peer_pubkey: public(browser),
        provider: "github".into(),
        canonical_id: account.into(),
        handle: Some("onf".into()),
        issued_at: 1,
    };
    SignedBinding {
        signature: by.sign(&claim.canonical_bytes()).unwrap(),
        claim,
        signer_pubkey: public(by),
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// "I want that page and its code gone"
///
/// 「[Fable 5.2] Where laye's page for a person stood, laye says it is gone, to anyone who asks.」
#[tokio::test(flavor = "multi_thread")]
async fn the_page_for_a_person_is_gone() {
    let etcd = etcd("gone").await;
    let browser = laye_me::fresh();
    let on_q = laye("gone-q", &etcd.at, vec![did(&browser)], Vec::new()).await;

    let asked = ask(on_q, RP, "GET", "/laye/me", "", "").await.unwrap();
    assert_eq!(asked.status, 410, "{}", asked.text);
    let gone = laye_said::governance::say("the-page-for-a-person-is-gone", &[]);
    assert!(!gone.is_empty(), "governance says that it is gone");
    assert_eq!(asked.text, gone);
}

/// "kept. kept bro, i want to put my finger on, and then not have to thing about it anymore"
///
/// 「[Fable 5.2] Whoever mycelia sends to sign in is sent on to the door's page with the journey's」
/// 「[Fable 5.2] ticket, and not to the page that is gone. A door laye does not know is sent nowhere.」
#[tokio::test(flavor = "multi_thread")]
async fn mycelias_door_sends_a_person_to_the_doors_page() {
    let etcd = etcd("door").await;
    let browser = laye_me::fresh();
    let on_q = laye("door-q", &etcd.at, vec![did(&browser)], Vec::new()).await;

    let sent = ask(on_q, RP, "GET", "/laye/door/home?door=mycelia%3A%2F%2Fdoor", "", "")
        .await
        .unwrap();
    assert_eq!(sent.status, 302, "{}", sent.text);
    assert_eq!(sent.location.as_deref(), Some("/door"));
    let ticket = sent.cookie.expect("the journey's ticket");
    assert!(ticket.starts_with("laye_door="), "{ticket}");

    let elsewhere = ask(on_q, RP, "GET", "/laye/door/home?door=elsewhere%3A%2F%2Fdoor", "", "")
        .await
        .unwrap();
    assert_eq!(elsewhere.status, 401, "{}", elsewhere.text);
    assert_eq!(elsewhere.location, None);
}

///
/// A passkey made at one laye signs in at another on the same etcd, at
/// another origin of the same relying party, with no QNTX answering either.
/// The session it makes is the person's, and the cookie alone names them.
#[tokio::test(flavor = "multi_thread")]
async fn made_at_one_laye_and_signed_in_at_another_without_qntx() {
    let etcd = etcd("many").await;
    let browser = laye_me::fresh();
    let roots = vec![did(&browser)];
    let on_q = laye("many-q", &etcd.at, roots.clone(), Vec::new()).await;
    let on_l = laye("many-l", &etcd.at, roots, Vec::new()).await;

    let mut passkey = Authenticator::new();
    let made = enrol(on_q, AT_RP, &browser, &[], &passkey).await;
    assert_eq!(made.status, 200, "{}", made.text);
    assert_eq!(made.body["person"], did(&browser));
    assert_eq!(made.body["level"], "ROOT");

    let record = kept(&etcd.at, &passkey).await;
    assert_eq!(record["person"], did(&browser));
    assert_eq!(record["owners"], json!([did(&passkey.owner)]));

    let signed_in = sign_in(on_l, AT_L, &mut passkey).await;
    assert_eq!(signed_in.status, 200, "{}", signed_in.text);
    let cookie = signed_in.cookie.expect("a session cookie");
    let me = ask(on_l, host(AT_L), "GET", "/laye/passkey/me", &cookie, "")
        .await
        .unwrap();
    assert_eq!(me.status, 200, "{}", me.text);
    assert_eq!(me.body["person"], did(&browser));

    // The relying party names every origin that may ask for its passkeys.
    let related = ask(on_l, RP, "GET", "/.well-known/webauthn", "", "")
        .await
        .unwrap();
    assert_eq!(related.body["origins"], json!([AT_RP, AT_L]));
}

/// The binding that reached the person is asked again at each sign-in, at
/// whichever laye: one that does not trust its signer lets nobody in on it.
#[tokio::test(flavor = "multi_thread")]
async fn a_binding_whose_signer_is_not_trusted_signs_nobody_in() {
    let etcd = etcd("signer").await;
    let node = laye_me::fresh();
    let browser = laye_me::fresh();
    let roots = vec!["github:1739143".to_string()];
    let trusting = laye(
        "signer-q",
        &etcd.at,
        roots.clone(),
        vec![hex(&public(&node))],
    )
    .await;
    let not = laye("signer-l", &etcd.at, roots, Vec::new()).await;

    let mut passkey = Authenticator::new();
    let held = [binding(&node, &browser, "github:1739143")];
    let made = enrol(trusting, AT_RP, &browser, &held, &passkey).await;
    assert_eq!(made.status, 200, "{}", made.text);
    assert_eq!(made.body["person"], "github:1739143");

    let refused = sign_in(not, AT_L, &mut passkey).await;
    assert_eq!(refused.status, 403, "{}", refused.text);
    assert!(refused.cookie.is_none());

    let signed_in = sign_in(trusting, AT_RP, &mut passkey).await;
    assert_eq!(signed_in.status, 200, "{}", signed_in.text);
}

/// A passkey whose counter did not move is a copy, and a ceremony answers once.
#[tokio::test(flavor = "multi_thread")]
async fn a_copied_passkey_and_a_replayed_answer_are_refused() {
    let etcd = etcd("copied").await;
    let browser = laye_me::fresh();
    let on_q = laye("copied-q", &etcd.at, vec![did(&browser)], Vec::new()).await;

    let mut passkey = Authenticator::new();
    assert_eq!(
        enrol(on_q, AT_RP, &browser, &[], &passkey).await.status,
        200
    );

    let begun = ask(on_q, RP, "POST", "/laye/passkey/signin/begin", "", "{}")
        .await
        .unwrap();
    let challenge = begun.body["publicKey"]["challenge"]
        .as_str()
        .unwrap()
        .to_string();
    let got = passkey.get(&challenge, AT_RP).to_string();
    let first = ask(on_q, RP, "POST", "/laye/passkey/signin/finish", "", &got)
        .await
        .unwrap();
    assert_eq!(first.status, 200, "{}", first.text);
    let again = ask(on_q, RP, "POST", "/laye/passkey/signin/finish", "", &got)
        .await
        .unwrap();
    assert_eq!(again.status, 401, "{}", again.text);

    passkey.count -= 1;
    let copied = sign_in(on_q, AT_RP, &mut passkey).await;
    assert_eq!(copied.status, 401, "{}", copied.text);
    assert!(copied.text.contains("copied"), "{}", copied.text);
}

/// Nobody laye does not let in makes a passkey, and a passkey answering from
/// an origin laye does not take is refused.
#[tokio::test(flavor = "multi_thread")]
async fn a_stranger_makes_no_passkey_and_another_origin_signs_nobody_in() {
    let etcd = etcd("stranger").await;
    let root = laye_me::fresh();
    let on_q = laye("stranger-q", &etcd.at, vec![did(&root)], Vec::new()).await;

    let stranger = laye_me::fresh();
    let login = first_half(on_q, AT_RP, &stranger, &[]).await;
    let begun = ask(
        on_q,
        RP,
        "POST",
        "/laye/passkey/enrol/begin",
        "",
        &login.to_string(),
    )
    .await
    .unwrap();
    assert_eq!(begun.status, 403, "{}", begun.text);

    let mut passkey = Authenticator::new();
    assert_eq!(enrol(on_q, AT_RP, &root, &[], &passkey).await.status, 200);
    let begun = ask(on_q, RP, "POST", "/laye/passkey/signin/begin", "", "{}")
        .await
        .unwrap();
    let challenge = begun.body["publicKey"]["challenge"]
        .as_str()
        .unwrap()
        .to_string();
    let got = passkey.get(&challenge, "https://evil.example").to_string();
    let elsewhere = ask(on_q, RP, "POST", "/laye/passkey/signin/finish", "", &got)
        .await
        .unwrap();
    assert_eq!(elsewhere.status, 400, "{}", elsewhere.text);
    assert!(
        elsewhere.text.contains("not an origin"),
        "{}",
        elsewhere.text
    );
}

/// A key signing as itself is no person: laye's session is made by a passkey.
#[tokio::test(flavor = "multi_thread")]
async fn a_key_opens_no_session() {
    let etcd = etcd("key").await;
    let on_q = laye("key-q", &etcd.at, Vec::new(), Vec::new()).await;
    let key = laye_me::fresh();
    let forged = laye_front::jwt::sign(
        &key,
        &laye_front::jwt::Claims {
            iss: did(&key),
            sub: did(&key),
            aud: vec!["laye person".into()],
            exp: u64::MAX / 2,
            jti: laye_front::jwt::fresh_jti(),
            ..Default::default()
        },
    )
    .unwrap();
    let me = ask(
        on_q,
        RP,
        "GET",
        "/laye/passkey/me",
        &format!("laye_person={forged}"),
        "",
    )
    .await
    .unwrap();
    assert_eq!(me.status, 401, "{}", me.text);
}

async fn form(front: SocketAddr, path: &str, authorization: &str, body: &str) -> Answer {
    let stream = tokio::net::TcpStream::connect(front).await.unwrap();
    let (mut sender, conn) = hyper::client::conn::http1::handshake(TokioIo::new(stream))
        .await
        .unwrap();
    tokio::spawn(conn);
    let mut req = Request::post(path)
        .header("host", host(AT_L))
        .header("content-type", "application/x-www-form-urlencoded");
    if !authorization.is_empty() {
        req = req.header("authorization", authorization);
    }
    let resp = sender
        .send_request(req.body(Full::new(Bytes::from(body.to_string()))).unwrap())
        .await
        .unwrap();
    let status = resp.status().as_u16();
    let text =
        String::from_utf8_lossy(&resp.into_body().collect().await.unwrap().to_bytes()).into_owned();
    Answer {
        status,
        body: serde_json::from_str(&text).unwrap_or(serde_json::Value::Null),
        text,
        cookie: None,
        location: None,
    }
}

/// One request's signature by `key`, as itself, for laye's origin.
fn signed(key: &Keypair) -> String {
    let did = did(key);
    let token = laye_front::jwt::sign(
        key,
        &laye_front::jwt::Claims {
            iss: did.clone(),
            sub: did,
            aud: vec![AT_RP.into()],
            exp: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs()
                + 60,
            jti: laye_front::jwt::fresh_jti(),
            ..Default::default()
        },
    )
    .unwrap();
    format!("Signed {token}")
}

/// A key asks at l to be the person's; the person says yes at q, in their
/// passkey session, and nowhere else; the key is then theirs at every laye,
/// and admits a session's key as a key laye's settings name does.
#[tokio::test(flavor = "multi_thread")]
async fn a_key_is_a_persons_once_they_say_yes_with_their_passkey() {
    let etcd = etcd("yes").await;
    let browser = laye_me::fresh();
    let roots = vec![did(&browser)];
    let on_q = laye("yes-q", &etcd.at, roots.clone(), Vec::new()).await;
    let on_l = laye("yes-l", &etcd.at, roots, Vec::new()).await;

    let agent = laye_me::fresh();
    let asked = form(
        on_l,
        "/laye/device",
        "",
        &format!("label=l&did={}", did(&agent).replace(':', "%3A")),
    )
    .await;
    assert_eq!(asked.status, 200, "{}", asked.text);
    let device_code = asked.body["device_code"].as_str().unwrap().to_string();
    let user_code = asked.body["user_code"].as_str().unwrap().to_string();
    assert_eq!(
        asked.body["verification_uri_complete"],
        format!("{AT_RP}/laye/me?user_code={user_code}")
    );

    let pending = form(
        on_l,
        "/laye/device/token",
        "",
        &format!("device_code={device_code}"),
    )
    .await;
    assert_eq!(
        pending.body["error"], "authorization_pending",
        "{}",
        pending.text
    );

    // Nobody without a passkey session says yes, a key signing as itself least.
    let yes = json!({ "user_code": user_code }).to_string();
    let unsigned = ask(on_q, RP, "POST", "/laye/device/approve", "", &yes)
        .await
        .unwrap();
    assert_eq!(unsigned.status, 401, "{}", unsigned.text);

    let mut passkey = Authenticator::new();
    assert_eq!(
        enrol(on_q, AT_RP, &browser, &[], &passkey).await.status,
        200
    );
    let session = sign_in(on_q, AT_RP, &mut passkey).await.cookie.unwrap();
    let shown = ask(
        on_q,
        RP,
        "GET",
        &format!("/laye/device/shown?user_code={}", user_code.to_lowercase()),
        &session,
        "",
    )
    .await
    .unwrap();
    assert_eq!(shown.body["did"], did(&agent), "{}", shown.text);
    let said = ask(on_q, RP, "POST", "/laye/device/approve", &session, &yes)
        .await
        .unwrap();
    assert_eq!(said.status, 200, "{}", said.text);

    let answered = form(
        on_l,
        "/laye/device/token",
        "",
        &format!("device_code={device_code}"),
    )
    .await;
    assert_eq!(answered.status, 200, "{}", answered.text);
    // 「[Opus 5.5] Whose it is, is the one id laye keeps for them.」
    assert_eq!(
        answered.body["person"].as_str().map(str::to_string),
        user_reached_by(&etcd.at, &did(&browser)).await
    );
    assert_eq!(answered.body["did"], did(&agent));
    let again = form(
        on_l,
        "/laye/device/token",
        "",
        &format!("device_code={device_code}"),
    )
    .await;
    assert_eq!(again.status, 400, "{}", again.text);

    // The key the person said yes to admits a session's key, at l.
    let session_key = laye_me::fresh();
    let admitted = form(
        on_l,
        "/auth/admit",
        &signed(&agent),
        &format!("did={}&label=a", did(&session_key).replace(':', "%3A")),
    )
    .await;
    assert_eq!(admitted.status, 200, "{}", admitted.text);
    let stranger = laye_me::fresh();
    let refused = form(
        on_l,
        "/auth/admit",
        &signed(&stranger),
        &format!("did={}&label=b", did(&laye_me::fresh()).replace(':', "%3A")),
    )
    .await;
    assert_eq!(refused.status, 403, "{}", refused.text);
}

/// 「[Opus 5.6] RNS as laye asks it: each ask kept with the key that signed it, and answered in turn.」
struct Phone {
    at: String,
    asked: std::sync::Arc<std::sync::Mutex<Vec<(String, serde_json::Value)>>>,
}

async fn phone(answers: &[(u16, &str)]) -> Phone {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let at = format!("http://{}", listener.local_addr().unwrap());
    let asked: std::sync::Arc<std::sync::Mutex<Vec<(String, serde_json::Value)>>> =
        std::sync::Arc::default();
    let mut answers: std::collections::VecDeque<(u16, String)> = answers
        .iter()
        .map(|(status, said)| (*status, (*said).to_string()))
        .collect();
    let (kept, audience) = (asked.clone(), at.clone());
    tokio::spawn(async move {
        while let Some((status, said)) = answers.pop_front() {
            let (stream, _) = listener.accept().await.unwrap();
            let (kept, audience) = (kept.clone(), audience.clone());
            let service = hyper::service::service_fn(move |req: Request<hyper::body::Incoming>| {
                let (kept, audience, said) = (kept.clone(), audience.clone(), said.clone());
                async move {
                    assert_eq!(req.uri().path(), "/rns.v1.ApprovalService/Ask");
                    let signed = req.headers()["authorization"].to_str().unwrap();
                    let token = signed.strip_prefix("Signed ").unwrap();
                    let claims = laye_front::jwt::read(token).unwrap();
                    assert_eq!(claims.aud, [audience]);
                    let body = req.into_body().collect().await.unwrap().to_bytes();
                    kept.lock()
                        .unwrap()
                        .push((claims.iss, serde_json::from_slice(&body).unwrap()));
                    Ok::<_, std::convert::Infallible>(
                        hyper::Response::builder()
                            .status(status)
                            .header("content-type", "application/json")
                            .body(Full::new(Bytes::from(said)))
                            .unwrap(),
                    )
                }
            });
            hyper::server::conn::http1::Builder::new()
                .serve_connection(TokioIo::new(stream), service)
                .await
                .unwrap();
        }
    });
    Phone { at, asked }
}

/// 「[Opus 5.6] A machine that asked at this laye: its key, its user code and its device code.」
async fn machine(at: SocketAddr, label: &str) -> (Keypair, String, String) {
    let key = laye_me::fresh();
    let asked = form(
        at,
        "/laye/device",
        "",
        &format!("label={label}&did={}", did(&key).replace(':', "%3A")),
    )
    .await;
    assert_eq!(asked.status, 200, "{}", asked.text);
    let of = |name: &str| asked.body[name].as_str().unwrap().to_string();
    let (user_code, device_code) = (of("user_code"), of("device_code"));
    (key, user_code, device_code)
}

// "but why cant i receive a live activity on my phone and in that press yes"
/// 「[Opus 5.6] A machine asks to be the person's, one of the person's own keys puts that on their phone, and」
/// 「[Opus 5.6] their press there makes it theirs, or not. A stranger's key puts nothing on it.」
#[tokio::test(flavor = "multi_thread")]
async fn a_machine_is_a_persons_once_they_approve_it_on_their_phone() {
    let etcd = etcd("phone").await;
    let theirs = laye_me::fresh();
    let phone = phone(&[
        (200, "{}"),
        (503, r#"{"code":"unavailable","message":"the phone has not said it has it"}"#),
        (200, r#"{"answer":"APPROVAL_APPROVED"}"#),
        (200, r#"{"answer":"APPROVAL_DENIED"}"#),
        (400, r#"{"code":"failed_precondition","message":"no face is registered"}"#),
    ])
    .await;
    let at = laye_asking(
        "phone",
        &etcd.at,
        vec![did(&theirs)],
        Vec::new(),
        Vec::new(),
        None,
        "did:key:z6MkqntxNodeStandsHere",
        free_addr().await,
        Some(laye_front::asks_the_phone::RnsAt {
            origin: phone.at.clone(),
            phone: "iphone".into(),
        }),
    )
    .await;
    // 「[Opus 5.6] A key of theirs, as laye keeps one they said yes to.」
    let laptop = laye_me::fresh();
    let kept = laye_front::etcd::Etcd::new(
        &etcd.at,
        hyper_util::client::legacy::Client::builder(hyper_util::rt::TokioExecutor::new())
            .build_http(),
    );
    let yes = json!({ "person": did(&theirs), "level": "ROOT", "label": "l", "at": 1, "by": "x" });
    assert!(
        kept.txn(
            &[],
            vec![laye_front::etcd::Op::Put(
                format!("/keys/{}", did(&laptop)),
                yes.to_string().into_bytes(),
                laye_front::etcd::Stays::UntilTakenOut,
            )],
        )
        .await
        .unwrap()
    );

    let (t, user_code, device_code) = machine(at, "T").await;
    let put = format!("user_code={user_code}");
    let unsigned = form(at, "/laye/device/ask", "", &put).await;
    assert_eq!(unsigned.status, 401, "{}", unsigned.text);
    for stranger in [&laye_me::fresh(), &t] {
        let refused = form(at, "/laye/device/ask", &signed(stranger), &put).await;
        assert_eq!(refused.status, 403, "{}", refused.text);
    }
    assert!(phone.asked.lock().unwrap().is_empty());

    let approved = form(at, "/laye/device/ask", &signed(&laptop), &put).await;
    assert_eq!(approved.status, 200, "{}", approved.text);
    {
        let asked = phone.asked.lock().unwrap();
        assert_eq!(asked.len(), 3);
        assert_eq!(asked[0], asked[2], "the same asking, each time");
        assert_eq!(asked[0].1["phone"], "iphone");
        assert_eq!(asked[0].1["approval"], format!("machine/{user_code}"));
        assert!(asked[0].1["question"].as_str().unwrap().contains('T'));
        assert!(asked[0].1["word"].as_str().unwrap().len() < 8);
    }
    let answered = form(at, "/laye/device/token", "", &format!("device_code={device_code}")).await;
    assert_eq!(answered.status, 200, "{}", answered.text);
    assert_eq!(answered.body["did"], did(&t));
    assert_eq!(answered.body["level"], "ROOT");
    let admitted = form(
        at,
        "/auth/admit",
        &signed(&t),
        &format!("did={}&label=a", did(&laye_me::fresh()).replace(':', "%3A")),
    )
    .await;
    assert_eq!(admitted.status, 200, "{}", admitted.text);

    let (other, user_code, device_code) = machine(at, "other").await;
    let put = format!("user_code={user_code}");
    let denied = form(at, "/laye/device/ask", &signed(&laptop), &put).await;
    assert_eq!(denied.status, 403, "{}", denied.text);
    assert_eq!(denied.body["error"], "access_denied");
    let heard = form(at, "/laye/device/token", "", &format!("device_code={device_code}")).await;
    assert_eq!(heard.body["error"], "access_denied", "{}", heard.text);
    let again = form(at, "/laye/device/ask", &signed(&laptop), &put).await;
    assert_eq!(again.status, 409, "{}", again.text);
    let refused = form(
        at,
        "/auth/admit",
        &signed(&other),
        &format!("did={}&label=b", did(&laye_me::fresh()).replace(':', "%3A")),
    )
    .await;
    assert_eq!(refused.status, 403, "{}", refused.text);

    let (_, user_code, _) = machine(at, "third").await;
    let failed = form(
        at,
        "/laye/device/ask",
        &signed(&laptop),
        &format!("user_code={user_code}"),
    )
    .await;
    assert_eq!(failed.status, 502, "{}", failed.text);
    assert!(failed.text.contains("no face is registered"), "{}", failed.text);
}

type Heard = std::sync::Arc<std::sync::Mutex<Vec<(String, Bytes)>>>;

/// 「[Opus 5.6] RNS as laye calls it: each call kept, and taken.」
async fn activities() -> (String, Heard) {
    activities_of(OnThePhone::Stands).await
}

#[derive(Clone, Copy, PartialEq)]
enum OnThePhone {
    Stands,
    NoToken,
    /// 「[Opus 5.6] Off the phone once its question was answered.」
    OffOnceAnswered,
}

/// 「[Fable 5.2] As on 2026-12-29: the phone hands the service no token for what was started, so the service starts」
/// 「[Fable 5.2] and then refuses every feed, ask and end.」
async fn activities_of(phone: OnThePhone) -> (String, Heard) {
    use laye_front::rns::v1;
    use prost::Message;

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let at = format!("http://{}", listener.local_addr().unwrap());
    let heard = Heard::default();
    let kept = heard.clone();
    tokio::spawn(async move {
        loop {
            let (stream, _) = listener.accept().await.unwrap();
            let kept = kept.clone();
            tokio::spawn(async move {
                let service =
                    hyper::service::service_fn(move |req: Request<hyper::body::Incoming>| {
                        let kept = kept.clone();
                        async move {
                            let method = req.uri().path().rsplit('/').next().unwrap().to_string();
                            let speaks = req.uri().path().starts_with("/rns.v1.A2A2HService/");
                            let body = req.into_body().collect().await.unwrap().to_bytes();
                            if speaks {
                                let said = spoken(&method, body, &mut kept.lock().unwrap());
                                return Ok(hyper::Response::new(Full::new(Bytes::from(said))));
                            }
                            if phone == OnThePhone::NoToken
                                && matches!(method.as_str(), "Feed" | "Ask" | "End") {
                                kept.lock().unwrap().push((method, body));
                                let refused = hyper::Response::builder()
                                    .status(503)
                                    .body(Full::new(Bytes::from(NO_TOKEN)));
                                return Ok(refused.unwrap());
                            }
                            let off = phone == OnThePhone::OffOnceAnswered
                                && kept.lock().unwrap().iter().any(|(called, _)| called == "Ask");
                            if off && method == "Feed" {
                                kept.lock().unwrap().push((method, body));
                                let refused = hyper::Response::builder()
                                    .status(404)
                                    .body(Full::new(Bytes::from(ENDED)));
                                return Ok(refused.unwrap());
                            }
                            let going = |(called, _): &(String, Bytes)| called == "Start";
                            if method == "Start" && !off && kept.lock().unwrap().iter().any(going) {
                                let refused = hyper::Response::builder()
                                    .status(409)
                                    .body(Full::new(Bytes::from(NAME_TAKEN)));
                                return Ok(refused.unwrap());
                            }
                            let said = match method.as_str() {
                                "Start" => v1::StartResponse {
                                    start: "laye/Cumulus#1".into(),
                                    at: None,
                                }
                                .encode_to_vec(),
                                "Answer" => pressed(&kept.lock().unwrap()).encode_to_vec(),
                                _ => Vec::new(),
                            };
                            if method != "Answer" {
                                kept.lock().unwrap().push((method, body));
                            }
                            Ok::<_, std::convert::Infallible>(hyper::Response::new(Full::new(
                                Bytes::from(said),
                            )))
                        }
                    });
                hyper::server::conn::http1::Builder::new()
                    .serve_connection(TokioIo::new(stream), service)
                    .await
                    .unwrap();
            });
        }
    });
    (at, heard)
}

const NO_TOKEN: &str = r#"{"code":"unavailable","message":"Cumulus's phone has not said the activity's own token yet","details":[{"type":"google.rpc.ErrorInfo","value":"CgxSRUFTT05fQUdBSU4SG3JlbW90ZS1ub3RpZmljYXRpb24tc2VydmljZQ=="}]}"#;

const ENDED: &str = r#"{"code":"not_found","message":"Cumulus was ended","details":[{"type":"google.rpc.ErrorInfo","value":"CgxSRUFTT05fRU5ERUQSG3JlbW90ZS1ub3RpZmljYXRpb24tc2VydmljZQ=="}]}"#;

const NAME_TAKEN: &str = r#"{"code":"already_exists","message":"Cumulus was not started","details":[{"type":"google.rpc.ErrorInfo","value":"ChFSRUFTT05fTkFNRV9UQUtFThIbcmVtb3RlLW5vdGlmaWNhdGlvbi1zZXJ2aWNl"}]}"#;

/// 「[Opus 5.6] The person pressed blue on the first question asked with options, and nothing after it.」
fn pressed(heard: &[(String, Bytes)]) -> laye_front::rns::v1::AnswerResponse {
    use laye_front::rns::v1;
    use prost::Message;
    let asked: Vec<v1::AskRequest> = heard
        .iter()
        .filter(|(method, _)| method == "Ask")
        .map(|(_, body)| v1::AskRequest::decode(body.clone()).unwrap())
        .collect();
    v1::AnswerResponse {
        start: "laye/Cumulus#1".into(),
        proposal: asked.last().unwrap().proposal.clone(),
        answer: (asked.len() == 1).then(|| v1::Answer {
            option: "blue".into(),
            action: None,
            closes: None,
        }),
    }
}

/// 「[Opus 5.6] The person pressed send now on the second one that came up, and nothing else.」
fn spoken(method: &str, body: Bytes, heard: &mut Vec<(String, Bytes)>) -> Vec<u8> {
    use laye_front::rns::v1;
    use prost::Message;
    let starts: Vec<v1::A2a2hServiceStartRequest> = heard
        .iter()
        .filter(|(method, _)| method == "Start")
        .map(|(_, body)| v1::A2a2hServiceStartRequest::decode(body.clone()).unwrap())
        .collect();
    if method != "Answer" {
        heard.push((method.into(), body));
        let start = format!("a2a2h:laye/Alder#{}", starts.len() + 1);
        return match method {
            "Start" => v1::A2a2hServiceStartResponse { start, at: None }.encode_to_vec(),
            _ => Vec::new(),
        };
    }
    let after = v1::A2a2hServiceAnswerRequest::decode(body).unwrap().after;
    let number = 4_000_000_000_000;
    let presses = match starts.get(1) {
        Some(second) if after < number => vec![v1::Pressed {
            number,
            option: "send now".into(),
            action: Some(pressed_on(&second.a2ui[0])),
            at: None,
        }],
        _ => Vec::new(),
    };
    v1::A2a2hServiceAnswerResponse { start: String::new(), presses }.encode_to_vec()
}

/// 「[Opus 5.6] A2UI's action, as the island says it of an Approval's press (ios-common, Shown.swift).」
fn pressed_on(shown: &prost_types::Struct) -> prost_types::Struct {
    use prost_types::value::Kind;
    let within = |s: &prost_types::Struct, name: &str| match s.fields[name].kind.clone() {
        Some(Kind::StructValue(s)) => s,
        other => panic!("{name} is {other:?}"),
    };
    let one = |name: &str, s: prost_types::Struct| prost_types::Struct {
        fields: [(name.to_string(), prost_types::Value { kind: Some(Kind::StructValue(s)) })]
            .into_iter()
            .collect(),
    };
    let Some(Kind::ListValue(components)) =
        within(shown, "createSurface").fields["components"].kind.clone()
    else {
        panic!("no components");
    };
    let Some(Kind::StructValue(approval)) = components.values[1].kind.clone() else {
        panic!("no Approval");
    };
    let context = within(&within(&within(&approval, "action"), "event"), "context");
    one("action", one("context", context))
}

/// 「[Opus 5.6] The call that came after `before` others, waited for.」
async fn called(heard: &Heard, before: usize) -> (String, Bytes) {
    for _ in 0..300 {
        if let Some(call) = heard.lock().unwrap().get(before) {
            return call.clone();
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("the service was called {before} times, and not once more in 30 seconds");
}

struct OnTheIsland {
    _etcd: Etcd,
    kept: laye_front::etcd::Etcd,
    at: SocketAddr,
    laptop: Keypair,
    session: Keypair,
    heard: Heard,
}

/// 「[Opus 5.6] A session called Cumulus, whose person's laye puts its questions on their phone.」
async fn on_the_island(named: &'static str) -> OnTheIsland {
    on_the_island_of(named, activities().await).await
}

async fn on_the_island_of(named: &'static str, (rns, heard): (String, Heard)) -> OnTheIsland {
    let etcd = etcd(named).await;
    let theirs = laye_me::fresh();
    let at = laye_asking(
        named,
        &etcd.at,
        vec![did(&theirs)],
        Vec::new(),
        Vec::new(),
        None,
        "did:key:z6MkqntxNodeStandsHere",
        free_addr().await,
        Some(laye_front::asks_the_phone::RnsAt {
            origin: rns,
            phone: "iphone".into(),
        }),
    )
    .await;
    let laptop = laye_me::fresh();
    let kept = laye_front::etcd::Etcd::new(
        &etcd.at,
        hyper_util::client::legacy::Client::builder(hyper_util::rt::TokioExecutor::new())
            .build_http(),
    );
    let yes = json!({ "person": did(&theirs), "level": "ROOT", "label": "l", "at": 1, "by": "x" });
    assert!(
        kept.txn(
            &[],
            vec![laye_front::etcd::Op::Put(
                format!("/keys/{}", did(&laptop)),
                yes.to_string().into_bytes(),
                laye_front::etcd::Stays::UntilTakenOut,
            )],
        )
        .await
        .unwrap()
    );
    let session = laye_me::fresh();
    let admitted = form(
        at,
        "/auth/admit",
        &signed(&laptop),
        &format!("did={}&label=Cumulus", did(&session).replace(':', "%3A")),
    )
    .await;
    assert_eq!(admitted.status, 200, "{}", admitted.text);
    OnTheIsland { _etcd: etcd, kept, at, laptop, session, heard }
}

async fn off_the_phone(kept: &laye_front::etcd::Etcd) {
    for _ in 0..100 {
        if kept.under(laye_front::rns::ON_THE_PHONE).await.unwrap().is_empty() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("the question is off the phone, and is still kept as on it");
}

// "you think you can make a start on the laye side? start and end  ?"
#[tokio::test(flavor = "multi_thread")]
async fn a_question_stands_on_the_phone_until_it_is_answered() {
    use laye_front::rns::v1;
    use prost::Message;

    let OnTheIsland { _etcd, kept, at, session, heard, .. } = on_the_island("asks").await;
    let questions = json!({ "questions": [
        { "question": "Which colour?", "options": [{ "label": "red" }, { "label": "blue" }] },
        { "question": "Ship it?", "options": [{ "label": "yes" }, { "label": "no" }] },
    ] });
    let asked = form(at, "/laye/asked", &signed(&session), &questions.to_string()).await;
    assert_eq!(asked.status, 200, "{}", asked.text);
    let id = asked.body["id"].as_str().unwrap().to_string();

    let (method, body) = called(&heard, 0).await;
    let start = v1::StartRequest::decode(body).unwrap();
    assert_eq!((method.as_str(), start.activity.as_str()), ("Start", "Cumulus"));
    assert!(format!("{:?}", start.a2ui).contains("Which colour?"));

    let (method, body) = called(&heard, 1).await;
    let feed = v1::FeedRequest::decode(body).unwrap();
    assert_eq!((method.as_str(), feed.name.as_str()), ("Feed", "1 of 2: Which colour?"));
    let (method, body) = called(&heard, 2).await;
    let first = v1::AskRequest::decode(body).unwrap();
    assert_eq!((method.as_str(), first.of.as_str()), ("Ask", "1 of 2: Which colour?"));
    let shows = format!("{:?}", first.a2ui);
    assert!(shows.contains("red") && shows.contains("blue"), "{shows}");

    let (method, body) = called(&heard, 3).await;
    let feed = v1::FeedRequest::decode(body).unwrap();
    assert_eq!((method.as_str(), feed.name.as_str()), ("Feed", "2 of 2: Ship it?"));
    assert!(format!("{:?}", feed.a2ui).contains("Ship it?"));
    let (method, body) = called(&heard, 4).await;
    let second = v1::AskRequest::decode(body).unwrap();
    assert_eq!((method.as_str(), second.proposal.as_str()), ("Ask", "2 of 2: Ship it?"));
    let so_far = signed_get(at, &format!("/laye/asked/{id}"), &session).await;
    assert_eq!(so_far.body["answered"], 1, "blue, pressed on the island, is the first's answer: {}", so_far.text);

    let answered = form(
        at,
        &format!("/laye/asked/{id}/answered"),
        &signed(&session),
        &json!({ "answers": { "Ship it?": "yes" } }).to_string(),
    )
    .await;
    assert_eq!(answered.status, 200, "{}", answered.text);
    let (method, body) = called(&heard, 5).await;
    let end = v1::EndRequest::decode(body).unwrap();
    assert_eq!((method.as_str(), end.start.as_str()), ("End", "laye/Cumulus#1"));
    off_the_phone(&kept).await;
}

const SAFETY_CHECK: &str = "Permission for this command was denied by a built-in Claude Code safety check, not by the user.";

/// 「[Opus 5.6] A question answered blue on the phone, and refused after: its id, and how often RNS was called before.」
async fn allowed_and_refused(island: &OnTheIsland) -> (String, usize) {
    let (at, session) = (island.at, &island.session);
    let questions = json!({ "questions": [
        { "question": "Which colour?", "options": [{ "label": "red" }, { "label": "blue" }] },
    ] });
    let asked = form(at, "/laye/asked", &signed(session), &questions.to_string()).await;
    assert_eq!(asked.status, 200, "{}", asked.text);
    let id = asked.body["id"].as_str().unwrap().to_string();
    let refused = format!("/laye/asked/{id}/refused");
    let why = json!({ "why": SAFETY_CHECK }).to_string();
    let early = form(at, &refused, &signed(session), &why).await;
    assert_eq!(early.status, 404, "it has no answer yet: {}", early.text);

    assert_eq!(called(&island.heard, 2).await.0, "Ask");
    for _ in 0..100 {
        let now = signed_get(at, &format!("/laye/asked/{id}"), session).await;
        if now.body["state"] == "answered" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    off_the_phone(&island.kept).await;
    let before = island.heard.lock().unwrap().len();
    let told = form(at, &refused, &signed(session), &why).await;
    assert_eq!(told.status, 200, "{}", told.text);
    (id, before)
}

// "the phone did not tell me, the activity is still there."
#[tokio::test(flavor = "multi_thread")]
async fn what_was_allowed_on_the_phone_and_refused_after_is_said_where_it_was_allowed() {
    use laye_front::rns::v1;
    use prost::Message;

    let island = on_the_island("refusedafter").await;
    let (_, before) = allowed_and_refused(&island).await;
    let (method, body) = called(&island.heard, before).await;
    let feed = v1::FeedRequest::decode(body).unwrap();
    assert_eq!((method.as_str(), feed.activity.as_str()), ("Feed", "Cumulus"));
    let shows = format!("{:?}", feed.a2ui);
    assert!(shows.contains("You said blue, and it was refused: ") && shows.contains(SAFETY_CHECK), "{shows}");
    off_the_phone(&island.kept).await;
    assert_eq!(island.heard.lock().unwrap().len(), before + 1, "it is said once");
}

#[tokio::test(flavor = "multi_thread")]
async fn what_was_refused_after_comes_up_by_itself_where_the_activity_is_off_the_phone() {
    use laye_front::rns::v1;
    use prost::Message;

    let island = on_the_island_of("refusedgone", activities_of(OnThePhone::OffOnceAnswered).await).await;
    let (_, before) = allowed_and_refused(&island).await;
    assert_eq!(called(&island.heard, before).await.0, "Feed");
    let (method, body) = called(&island.heard, before + 1).await;
    let start = v1::StartRequest::decode(body).unwrap();
    assert_eq!((method.as_str(), start.title.as_str()), ("Start", "Cumulus"));
    assert_eq!(start.body, "what you allowed was refused");
    assert!(format!("{:?}", start.a2ui).contains(SAFETY_CHECK));
    assert!(start.ends.is_some(), "RNS takes it off again by itself");
    off_the_phone(&island.kept).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn what_was_allowed_in_the_terminal_and_refused_after_is_not_put_on_the_phone() {
    let island = on_the_island("refusedhere").await;
    let questions = json!({ "questions": [
        { "question": "Which colour?", "options": [{ "label": "red" }, { "label": "blue" }], "multiSelect": true },
    ] });
    let asked = form(island.at, "/laye/asked", &signed(&island.session), &questions.to_string()).await;
    let id = asked.body["id"].as_str().unwrap().to_string();
    let answers = json!({ "answers": { "Which colour?": "red" } }).to_string();
    let here = form(island.at, &format!("/laye/asked/{id}/answered"), &signed(&island.session), &answers).await;
    assert_eq!(here.status, 200, "{}", here.text);
    let why = json!({ "why": SAFETY_CHECK }).to_string();
    let refused = form(island.at, &format!("/laye/asked/{id}/refused"), &signed(&island.session), &why).await;
    assert_eq!(refused.status, 404, "{}", refused.text);
}

/// 「[Fable 5.2] What laye keeps as refused last of the one question on the phone.」
async fn refused_on_the_phone(kept: &laye_front::etcd::Etcd) -> String {
    let rows = kept.under(laye_front::rns::ON_THE_PHONE).await.unwrap();
    let Some((_, kv)) = rows.first() else {
        return String::new();
    };
    let row: serde_json::Value = serde_json::from_slice(&kv.value).unwrap();
    row["refused"].as_str().unwrap_or_default().to_string()
}

// "we make sure its not hidden"
// "i cant do anything with it"
#[tokio::test(flavor = "multi_thread")]
async fn a_question_the_phone_gives_no_token_for_says_so_to_its_session() {
    let island = on_the_island_of("notoken", activities_of(OnThePhone::NoToken).await).await;
    let OnTheIsland { _etcd, kept, at, session, heard, .. } = island;
    let questions = json!({ "questions": [
        { "question": "Which colour?", "options": [{ "label": "red" }, { "label": "blue" }] },
    ] });
    let asked = form(at, "/laye/asked", &signed(&session), &questions.to_string()).await;
    assert_eq!(asked.status, 200, "{}", asked.text);
    let id = asked.body["id"].as_str().unwrap().to_string();

    assert_eq!(called(&heard, 0).await.0, "Start");
    assert_eq!(called(&heard, 1).await.0, "Feed");
    let mut was = String::new();
    for _ in 0..100 {
        was = refused_on_the_phone(&kept).await;
        if !was.is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(was, "Feed REASON_AGAIN");
    let so_far = signed_get(at, &format!("/laye/asked/{id}"), &session).await;
    assert_eq!(so_far.body["state"], "waiting", "{}", so_far.text);
    let phone = so_far.body["phone"].as_str().unwrap_or_default();
    assert!(phone.contains("has not said the activity's own token yet"), "{}", so_far.text);

    let answered = form(
        at,
        &format!("/laye/asked/{id}/answered"),
        &signed(&session),
        &json!({ "answers": { "Which colour?": "red" } }).to_string(),
    )
    .await;
    assert_eq!(answered.status, 200, "{}", answered.text);
    let before = heard.lock().unwrap().len();
    for at in before..before + 40 {
        if called(&heard, at).await.0 == "End" {
            break;
        }
    }
    for _ in 0..100 {
        was = refused_on_the_phone(&kept).await;
        if was.starts_with("End") {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(was, "End REASON_AGAIN", "an end that is refused is another refusal than the feed's, and is said");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_next_question_follows_on_the_activity_that_stays_after_an_answer() {
    use laye_front::rns::v1;
    use prost::Message;

    let OnTheIsland { _etcd, kept, at, session, heard, .. } = on_the_island("asks-next").await;
    let question = json!({ "questions": [
        { "question": "Which colour?", "options": [{ "label": "red" }, { "label": "blue" }] },
    ] })
    .to_string();
    let first = form(at, "/laye/asked", &signed(&session), &question).await;
    assert_eq!(first.status, 200, "{}", first.text);
    let (method, body) = called(&heard, 2).await;
    let asked = v1::AskRequest::decode(body).unwrap();
    assert_eq!((method.as_str(), asked.proposal.as_str()), ("Ask", "Which colour?"));
    off_the_phone(&kept).await;
    assert_eq!(heard.lock().unwrap().len(), 3, "an answered activity is not ended by laye");

    let next = form(at, "/laye/asked", &signed(&session), &question).await;
    assert_eq!(next.status, 200, "{}", next.text);
    let id = next.body["id"].as_str().unwrap().to_string();
    let (method, body) = called(&heard, 3).await;
    let feed = v1::FeedRequest::decode(body).unwrap();
    assert_eq!((method.as_str(), feed.name.as_str()), ("Feed", "Which colour? (again)"));
    let (method, body) = called(&heard, 4).await;
    let asked = v1::AskRequest::decode(body).unwrap();
    assert_eq!((method.as_str(), asked.proposal.as_str()), ("Ask", "Which colour? (again)"));

    let answered = form(
        at,
        &format!("/laye/asked/{id}/answered"),
        &signed(&session),
        &json!({ "answers": { "Which colour?": "red" } }).to_string(),
    )
    .await;
    assert_eq!(answered.status, 200, "{}", answered.text);
    let (method, body) = called(&heard, 5).await;
    let end = v1::EndRequest::decode(body).unwrap();
    assert_eq!((method.as_str(), end.start.as_str()), ("End", "laye/Cumulus#1"));
    off_the_phone(&kept).await;
}

// "The live activity starts on the phone. It says A wants to speak to B, and the message."
// "If the live activity is not on the phone, it comes up again."
#[tokio::test(flavor = "multi_thread")]
async fn an_agent_that_wants_to_speak_to_another_comes_up_on_the_phone() {
    use laye_front::rns::v1;
    use prost::Message;

    let OnTheIsland { _etcd, kept, at, laptop, session, heard } = on_the_island("speaks").await;
    let alder = laye_me::fresh();
    let admitted = form(
        at,
        "/auth/admit",
        &signed(&laptop),
        &format!("did={}&label=Alder", did(&alder).replace(':', "%3A")),
    )
    .await;
    assert_eq!(admitted.status, 200, "{}", admitted.text);
    for (key, name) in [(&alder, "Alder"), (&session, "Cumulus")] {
        let given = json!({ "name": name, "given": "itself" }).to_string();
        let named = signed_ask(at, "POST", "/i/name", key, &given).await;
        assert_eq!(named.status, 200, "{}", named.text);
    }

    let mut tasks = Vec::new();
    for (nth, says) in ["The tide is in.", "And going out."].into_iter().enumerate() {
        let send = json!({
            "message": { "messageId": format!("say-{nth}"), "role": "ROLE_USER", "parts": [{ "text": says }] },
            "configuration": { "returnImmediately": true },
        });
        let sent =
            signed_ask(at, "POST", "/a2a/Cumulus/message:send", &alder, &send.to_string()).await;
        assert_eq!(sent.status, 200, "{}", sent.text);
        assert_eq!(
            sent.body["task"]["status"]["state"], "TASK_STATE_INPUT_REQUIRED",
            "{}",
            sent.text
        );
        tasks.push(sent.body["task"]["id"].as_str().unwrap().to_string());

        let (method, body) = called(&heard, nth).await;
        assert_eq!(method, "Start");
        let start = v1::A2a2hServiceStartRequest::decode(body).unwrap();
        assert_eq!((start.activity.as_str(), start.to.as_str()), ("Alder", "Cumulus"));
        assert_eq!(start.title, "Alder wants to speak to Cumulus");
        assert_eq!(start.body, says);
        let shows = format!("{:?}", start.a2ui);
        assert!(shows.contains("The tide is in.") && shows.contains(says), "{shows}");
        assert!(shows.contains("send now") && !shows.contains("delay"), "{shows}");
    }

    // "a press should not take it off my phone"
    let (method, body) = called(&heard, 2).await;
    let fed = v1::A2a2hServiceFeedRequest::decode(body).unwrap();
    assert_eq!((method.as_str(), fed.activity.as_str()), ("Feed", "Alder"));
    let shows = format!("{:?}", fed.a2ui);
    assert!(shows.contains("released to Cumulus") && shows.contains("And going out."), "{shows}");
    assert!(!shows.contains("send now"), "nothing is left to decide: {shows}");
    for task in tasks {
        let one = signed_get(at, &format!("/a2a/Cumulus/tasks/{task}"), &alder).await;
        assert_ne!(
            one.body["status"]["state"], "TASK_STATE_INPUT_REQUIRED",
            "pressed on the island, it no longer waits: {}",
            one.text
        );
    }

    // 「[Fable 5.2] Cumulus takes it from its row: that is the end of it on the phone.」
    let on_the_row = kept.under(laye_front::collected::NEWS).await.unwrap();
    let [(news, _)] = on_the_row.as_slice() else {
        panic!("what was let go is one item on the row of Cumulus: {}", on_the_row.len());
    };
    let id = news.to_string();
    let id = id.strip_prefix(laye_front::collected::NEWS).unwrap();
    let whole = signed_get(at, &format!("/am/statusline/{id}"), &session).await;
    assert_eq!(whole.status, 200, "{}", whole.text);
    let (method, body) = called(&heard, 3).await;
    let end = v1::A2a2hServiceEndRequest::decode(body).unwrap();
    assert_eq!((method.as_str(), end.activity.as_str()), ("End", "Alder"));
    for _ in 0..100 {
        if kept.under(laye_front::speaks::SPEAKS).await.unwrap().is_empty() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("nothing of Alder is on the phone, and it is still kept as on it");
}

async fn signed_get(front: SocketAddr, path: &str, by: &Keypair) -> Answer {
    signed_ask(front, "GET", path, by, "").await
}

async fn signed_ask(
    front: SocketAddr,
    method: &str,
    path: &str,
    by: &Keypair,
    body: &str,
) -> Answer {
    let stream = tokio::net::TcpStream::connect(front).await.unwrap();
    let (mut sender, conn) = hyper::client::conn::http1::handshake(TokioIo::new(stream))
        .await
        .unwrap();
    tokio::spawn(conn);
    let req = Request::builder()
        .method(method)
        .uri(path)
        .header("host", "api.q.example")
        .header("content-type", "application/json")
        .header("authorization", signed(by))
        .body(Full::new(Bytes::from(body.to_string())))
        .unwrap();
    let resp = sender.send_request(req).await.unwrap();
    let status = resp.status().as_u16();
    let text =
        String::from_utf8_lossy(&resp.into_body().collect().await.unwrap().to_bytes()).into_owned();
    Answer {
        status,
        body: serde_json::from_str(&text).unwrap_or(serde_json::Value::Null),
        text,
        cookie: None,
        location: None,
    }
}

/// `P2P2A2A_A_001_01`, with no QNTX answering at all.
///
/// "i want laye to also be tht A2A layer collections get placed into and be added or removed from and be released."
///
/// One session says something to another by name. It is collected, and waits;
/// the person releases it in their passkey session; it stands on the row their
/// key polls; the session it was said to takes it, and the Task completes.
#[tokio::test(flavor = "multi_thread")]
async fn one_session_says_to_another_through_laye_and_it_arrives() {
    let etcd = etcd("arrives").await;
    let browser = laye_me::fresh();
    let front = laye("arrives-q", &etcd.at, vec![did(&browser)], Vec::new()).await;

    // The person, in their passkey session.
    let mut passkey = Authenticator::new();
    assert_eq!(
        enrol(front, AT_RP, &browser, &[], &passkey).await.status,
        200
    );
    let session = sign_in(front, AT_RP, &mut passkey).await.cookie.unwrap();

    // ~/.qntx/key, said yes to.
    let qntx_key = laye_me::fresh();
    let asked = form(
        front,
        "/laye/device",
        "",
        &format!("label=laptop&did={}", did(&qntx_key).replace(':', "%3A")),
    )
    .await;
    let yes = json!({ "user_code": asked.body["user_code"] }).to_string();
    let said_yes = ask(front, RP, "POST", "/laye/device/approve", &session, &yes)
        .await
        .unwrap();
    assert_eq!(said_yes.status, 200, "{}", said_yes.text);

    // Two sessions, admitted by it, each named.
    let (alder, birch) = (laye_me::fresh(), laye_me::fresh());
    for (key, name) in [(&alder, "Alder"), (&birch, "Birch")] {
        let admitted = form(
            front,
            "/auth/admit",
            &signed(&qntx_key),
            &format!("did={}&label={name}", did(key).replace(':', "%3A")),
        )
        .await;
        assert_eq!(admitted.status, 200, "{}", admitted.text);
        let named = signed_ask(
            front,
            "POST",
            "/i/name",
            key,
            &json!({ "name": name, "given": "itself" }).to_string(),
        )
        .await;
        assert_eq!(named.status, 200, "{}", named.text);
    }

    // Alder says something to Birch, as ground say does.
    let send = json!({
        "message": { "messageId": "ground-say-1", "role": "ROLE_USER", "parts": [{ "text": "the tide is in" }] },
        "configuration": { "returnImmediately": true },
    });
    let sent = signed_ask(
        front,
        "POST",
        "/a2a/Birch/message:send",
        &alder,
        &send.to_string(),
    )
    .await;
    assert_eq!(sent.status, 200, "{}", sent.text);
    let task = sent.body["task"]["id"].as_str().unwrap().to_string();
    assert_eq!(
        sent.body["task"]["status"]["state"], "TASK_STATE_INPUT_REQUIRED",
        "{}",
        sent.text
    );

    // As ground heard asks.
    let heard = signed_get(front, &format!("/a2a/Birch/tasks/{task}"), &alder).await;
    assert_eq!(
        heard.body["status"]["state"], "TASK_STATE_INPUT_REQUIRED",
        "{}",
        heard.text
    );

    // It waits, for Birch, from Alder; nothing stands on the row yet.
    let waits = ask(front, RP, "GET", "/laye/collected", &session, "")
        .await
        .unwrap();
    assert_eq!(waits.status, 200, "{}", waits.text);
    let one = &waits.body["collected"][0];
    assert_eq!(one["to"], "Birch");
    assert_eq!(one["waiting"][0]["from"], "Alder");
    assert_eq!(one["waiting"][0]["from_did"], did(&alder));
    assert_eq!(one["waiting"][0]["says"], "the tide is in");
    assert!(one["waiting"][0].get("a2ui").is_none(), "{}", waits.text);

    // "Getting A2UI pieces to show up in another session from this one"
    // Alder says a surface beside its words, as ground say --a2ui does: the
    // A2UI messages are kept as they were said, beside what it says.
    let surface = json!([{
        "version": "1.0",
        "createSurface": {
            "surfaceId": "which-first",
            "catalogId": "https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json",
            "components": [{ "id": "root", "component": "Text", "text": "Which do I do first?" }],
        },
    }]);
    let send = json!({
        "message": { "messageId": "ground-say-2", "role": "ROLE_USER", "parts": [
            { "text": "Which do I do first?" },
            { "data": surface, "mediaType": "application/a2ui+json", "metadata": { "mimeType": "application/a2ui+json" } },
        ] },
        "configuration": { "returnImmediately": true },
    });
    let sent = signed_ask(
        front,
        "POST",
        "/a2a/Birch/message:send",
        &alder,
        &send.to_string(),
    )
    .await;
    assert_eq!(sent.status, 200, "{}", sent.text);
    let waits = ask(front, RP, "GET", "/laye/collected", &session, "")
        .await
        .unwrap();
    let one = &waits.body["collected"][0];
    assert_eq!(
        one["waiting"][1]["says"], "Which do I do first?",
        "{}",
        waits.text
    );
    assert_eq!(one["waiting"][1]["a2ui"], surface, "{}", waits.text);

    // A2UI whose data is no list of messages is refused, and says why;
    // nothing more waits.
    let send = json!({
        "message": { "messageId": "ground-say-3", "role": "ROLE_USER", "parts": [
            { "text": "x" },
            { "data": surface[0], "metadata": { "mimeType": "application/a2ui+json" } },
        ] },
        "configuration": { "returnImmediately": true },
    });
    let refused = signed_ask(
        front,
        "POST",
        "/a2a/Birch/message:send",
        &alder,
        &send.to_string(),
    )
    .await;
    assert_eq!(refused.status, 400, "{}", refused.text);
    assert!(
        refused
            .text
            .contains("A2UI data is a list of A2UI messages, and part 1's is not"),
        "{}",
        refused.text
    );
    let waits = ask(front, RP, "GET", "/laye/collected", &session, "")
        .await
        .unwrap();
    assert_eq!(
        waits.body["collected"][0]["waiting"]
            .as_array()
            .unwrap()
            .len(),
        2,
        "{}",
        waits.text
    );
    let row = signed_get(front, "/am/statusline?format=json", &qntx_key).await;
    assert_eq!(row.body["items"], json!([]), "{}", row.text);

    // "So, actually, I do think it would be better if agents could like retract something of theirs in a waking collection"
    // 「[Opus 5.6] Alder takes back its second. Birch, to whom it was said, does not take it back.」
    let second = format!(
        "/a2a/Birch/tasks/{}:cancel",
        waits.body["collected"][0]["waiting"][1]["task"].as_str().unwrap()
    );
    let by_birch = signed_ask(front, "POST", &second, &birch, "{}").await;
    assert_eq!(by_birch.status, 403, "{}", by_birch.text);
    let back = signed_ask(front, "POST", &second, &alder, "{}").await;
    assert_eq!(back.status, 200, "{}", back.text);
    assert_eq!(back.body["status"]["state"], "TASK_STATE_CANCELED", "{}", back.text);
    let waits = ask(front, RP, "GET", "/laye/collected", &session, "")
        .await
        .unwrap();
    let left = waits.body["collected"][0]["waiting"].as_array().unwrap();
    assert_eq!(left.len(), 1, "{}", waits.text);
    assert_eq!(left[0]["says"], "the tide is in", "{}", waits.text);

    // A key never releases: only the person's passkey session.
    let by_key = signed_ask(
        front,
        "POST",
        "/laye/collected/act",
        &qntx_key,
        &json!({ "did": did(&birch), "act": "release" }).to_string(),
    )
    .await;
    assert_ne!(by_key.status, 200, "{}", by_key.text);
    let released = ask(
        front,
        RP,
        "POST",
        "/laye/collected/act",
        &session,
        &json!({ "did": did(&birch), "act": "release" }).to_string(),
    )
    .await
    .unwrap();
    assert_eq!(released.status, 200, "{}", released.text);
    assert_eq!(released.body["waiting"], json!([]));

    // On the person's row, drawn for tmux too, with its id.
    let row = signed_get(front, "/am/statusline?format=json", &qntx_key).await;
    let item = &row.body["items"][0];
    let id = item["id"].as_str().unwrap().to_string();
    assert!(id.len() <= 15, "{id} is longer than a tmux range holds");
    assert!(
        item["note"].as_str().unwrap().contains("the tide is in"),
        "{}",
        row.text
    );
    // "ROOT released this to you from the island: Weft said it at 11:25."
    // 「[Fable 5.2] What went begins with who let it go and where they pressed: here, laye's page.」
    assert!(
        item["note"]
            .as_str()
            .unwrap()
            .lines()
            .next()
            .unwrap()
            .contains(" released this to you from laye's page: "),
        "{}",
        row.text
    );
    let drawn = signed_get(front, "/am/statusline?format=tmux", &qntx_key).await;
    assert!(
        drawn.text.contains(&format!("#[range=user|{id}]")),
        "{}",
        drawn.text
    );
    let heard = signed_get(front, &format!("/a2a/Birch/tasks/{task}"), &alder).await;
    assert_eq!(
        heard.body["status"]["state"], "TASK_STATE_WORKING",
        "{}",
        heard.text
    );

    // 「[Opus 5.6] Let go, it is Birch's: Alder does not take it back any more.」
    let late = signed_ask(front, "POST", &format!("/a2a/Birch/tasks/{task}:cancel"), &alder, "{}").await;
    assert_eq!(late.status, 400, "{}", late.text);
    let heard = signed_get(front, &format!("/a2a/Birch/tasks/{task}"), &alder).await;
    assert_eq!(heard.body["status"]["state"], "TASK_STATE_WORKING", "{}", heard.text);

    // Alder is the same person's, not Birch: it is answered the whole, as a
    // ground taking it off the row is (QNTX a2a_named.go), and that is not
    // Birch receiving it.
    let not_birch = signed_get(front, &format!("/am/statusline/{id}"), &alder).await;
    assert_eq!(not_birch.status, 200, "{}", not_birch.text);
    let heard = signed_get(front, &format!("/a2a/Birch/tasks/{task}"), &alder).await;
    assert_eq!(
        heard.body["status"]["state"], "TASK_STATE_WORKING",
        "{}",
        heard.text
    );
    // Someone else's key is answered nothing of it.
    let stranger = signed_get(front, &format!("/am/statusline/{id}"), &laye_me::fresh()).await;
    assert_ne!(stranger.status, 200, "{}", stranger.text);

    // Birch asks for the whole of it, as sky does handing it over: received.
    let whole = signed_get(front, &format!("/am/statusline/{id}"), &birch).await;
    assert_eq!(whole.status, 200, "{}", whole.text);
    assert!(
        whole.body["note"]
            .as_str()
            .unwrap()
            .contains("the tide is in")
    );
    let heard = signed_get(front, &format!("/a2a/Birch/tasks/{task}"), &alder).await;
    assert_eq!(
        heard.body["status"]["state"], "TASK_STATE_COMPLETED",
        "{}",
        heard.text
    );
    let row = signed_get(front, "/am/statusline?format=json", &qntx_key).await;
    assert_eq!(row.body["items"], json!([]), "{}", row.text);
}

/// 「[Fable 5.2] A name laye holds for a key it never admitted is a node's own agent's, whose」
/// 「[Fable 5.2] name is the node's to give. What an agent says to it is not collected here:」
/// 「[Fable 5.2] it goes on to the node, which hands it back with whose it is. Collected here,」
/// 「[Fable 5.2] it waited on a person laye could not name, and its release was refused.」
#[tokio::test(flavor = "multi_thread")]
async fn what_is_said_to_a_name_laye_never_admitted_goes_on_to_the_node() {
    let etcd = etcd("goes-on").await;
    let browser = laye_me::fresh();
    let front = laye("goes-on-q", &etcd.at, vec![did(&browser)], Vec::new()).await;

    let mut passkey = Authenticator::new();
    assert_eq!(
        enrol(front, AT_RP, &browser, &[], &passkey).await.status,
        200
    );
    let session = sign_in(front, AT_RP, &mut passkey).await.cookie.unwrap();

    let qntx_key = laye_me::fresh();
    let asked = form(
        front,
        "/laye/device",
        "",
        &format!("label=laptop&did={}", did(&qntx_key).replace(':', "%3A")),
    )
    .await;
    let yes = json!({ "user_code": asked.body["user_code"] }).to_string();
    let said_yes = ask(front, RP, "POST", "/laye/device/approve", &session, &yes)
        .await
        .unwrap();
    assert_eq!(said_yes.status, 200, "{}", said_yes.text);

    let (alder, hearth) = (laye_me::fresh(), laye_me::fresh());
    for (key, name) in [(&alder, "Alder"), (&hearth, "Hearth")] {
        let admitted = form(
            front,
            "/auth/admit",
            &signed(&qntx_key),
            &format!("did={}&label={name}", did(key).replace(':', "%3A")),
        )
        .await;
        assert_eq!(admitted.status, 200, "{}", admitted.text);
        let named = signed_ask(
            front,
            "POST",
            "/i/name",
            key,
            &json!({ "name": name, "given": "itself" }).to_string(),
        )
        .await;
        assert_eq!(named.status, 200, "{}", named.text);
    }

    // 「[Fable 5.2] Hearth's name is all laye holds of it: no key laye takes admitted its key.」
    forget(&etcd.at, &format!("/admitted/{}", did(&hearth))).await;

    let send = json!({
        "message": { "messageId": "ground-say-1", "role": "ROLE_USER", "parts": [{ "text": "the unit runs" }] },
        "configuration": { "returnImmediately": true },
    })
    .to_string();
    let sent = signed_ask(front, "POST", "/a2a/Hearth/message:send", &alder, &send).await;
    // 「[Fable 5.2] No QNTX answers behind this laye, so what goes on is held for it: the」
    // 「[Fable 5.2] Task is one laye holds for the node, submitted, and none laye collected.」
    assert_eq!(sent.status, 200, "{}", sent.text);
    assert_eq!(
        sent.body["task"]["status"]["state"], "TASK_STATE_SUBMITTED",
        "{}",
        sent.text
    );
    assert!(
        sent.body["task"]["id"]
            .as_str()
            .is_some_and(|id| id.starts_with("laye-held-")),
        "{}",
        sent.text
    );
    let waits = ask(front, RP, "GET", "/laye/collected", &session, "")
        .await
        .unwrap();
    assert_eq!(waits.status, 200, "{}", waits.text);
    let for_hearth = waits.body["collected"]
        .as_array()
        .is_some_and(|all| all.iter().any(|c| c["to"] == "Hearth"));
    assert!(!for_hearth, "{}", waits.text);

    // 「[Fable 5.2] Admitted, the same words are laye's to collect.」
    let admitted = form(
        front,
        "/auth/admit",
        &signed(&qntx_key),
        &format!("did={}&label=Hearth", did(&hearth).replace(':', "%3A")),
    )
    .await;
    assert_eq!(admitted.status, 200, "{}", admitted.text);
    let sent = signed_ask(front, "POST", "/a2a/Hearth/message:send", &alder, &send).await;
    assert_eq!(sent.status, 200, "{}", sent.text);
    assert_eq!(
        sent.body["task"]["status"]["state"], "TASK_STATE_INPUT_REQUIRED",
        "{}",
        sent.text
    );
}

/// "but what ChatGPT or anyone should receive is an easy way to check later what the result is no?"
///
/// 「[Fable 5.2] The node keeps none of what laye collected for its agent, so whoever asks the」
/// 「[Fable 5.2] node after such a Task is answered by the node asking laye, signed as itself.」
/// 「[Fable 5.2] laye answers it from what it keeps of what was said to that name, and says so」
/// 「[Fable 5.2] when it keeps none. Only the node is answered: no QNTX answers behind this」
/// 「[Fable 5.2] laye, so what another key asks goes on to it and is a 503.」
#[tokio::test(flavor = "multi_thread")]
async fn the_node_asks_after_a_task_laye_collected_for_its_agent() {
    let etcd = etcd("node-asks").await;
    let node = laye_me::fresh();
    let front = laye_behind(
        "node-asks-q",
        &etcd.at,
        Vec::new(),
        Vec::new(),
        Vec::new(),
        None,
        &did(&node),
    )
    .await;

    let said = signed_ask(
        front,
        "POST",
        "/laye/collected/said",
        &node,
        &json!({
            "to": "Lamplighter", "to_did": "did:key:z6MkLamplighter",
            "from_did": "did:key:z6MkConnector", "from": "a connector",
            "says": "how long has the box been up?", "context": "c1",
            "person": "google:1", "node": true,
        })
        .to_string(),
    )
    .await;
    assert_eq!(said.status, 200, "{}", said.text);
    let id = said.body["task"]["id"].as_str().unwrap().to_string();

    let after = |to: &str, id: &str| json!({ "id": id, "to": to }).to_string();
    let asked = signed_ask(
        front,
        "POST",
        laye_front::TASK_ASKED,
        &node,
        &after("Lamplighter", &id),
    )
    .await;
    assert_eq!(asked.status, 200, "{}", asked.text);
    assert_eq!(asked.body["id"], id.as_str(), "{}", asked.text);
    assert_eq!(
        asked.body["status"]["state"], "TASK_STATE_INPUT_REQUIRED",
        "{}",
        asked.text
    );

    let none = signed_ask(
        front,
        "POST",
        laye_front::TASK_ASKED,
        &node,
        &after("Lamplighter", "no-such-task"),
    )
    .await;
    assert_eq!(none.status, 404, "{}", none.text);
    assert!(none.text.contains("laye keeps no Task"), "{}", none.text);

    // 「[Fable 5.2] Nor is it a Task of what was said to another name.」
    let another = signed_ask(
        front,
        "POST",
        laye_front::TASK_ASKED,
        &node,
        &after("Hearth", &id),
    )
    .await;
    assert_eq!(another.status, 404, "{}", another.text);

    let stranger = signed_ask(
        front,
        "POST",
        laye_front::TASK_ASKED,
        &laye_me::fresh(),
        &after("Lamplighter", &id),
    )
    .await;
    assert_eq!(stranger.status, 503, "{}", stranger.text);
}

/// 「[Opus 5.5] A person the node admitted holds the node's session, which laye does not read.」
/// 「[Opus 5.5] The node asks laye, signed as itself and naming the route that person came in by,」
/// 「[Opus 5.5] what waits for them, and presses for them. laye says whose it is, and who is」
/// 「[Opus 5.5] root, as for a session of its own: the node names the person and nothing more.」
#[tokio::test(flavor = "multi_thread")]
async fn the_node_asks_what_waits_for_a_person_it_admitted_and_presses_for_them() {
    let etcd = etcd("node-asks-for").await;
    let node = laye_me::fresh();
    let front = laye_behind(
        "node-asks-for-q",
        &etcd.at,
        vec!["google:root".into()],
        Vec::new(),
        Vec::new(),
        None,
        &did(&node),
    )
    .await;

    let said = signed_ask(
        front,
        "POST",
        laye_front::CONNECTOR_SAID,
        &node,
        &json!({
            "to": "Lamplighter", "to_did": "did:key:z6MkLamplighter",
            "from_did": "did:key:z6MkConnector", "from": "a connector",
            "says": "how long has the box been up?", "context": "c1",
            "person": "google:1", "node": true,
        })
        .to_string(),
    )
    .await;
    assert_eq!(said.status, 200, "{}", said.text);

    let for_whom = |person: &str| json!({ "person": person }).to_string();
    let waits_for = |answer: &Answer| {
        answer.body["collected"]
            .as_array()
            .is_some_and(|all| all.iter().any(|c| c["to"] == "Lamplighter"))
    };

    let theirs = signed_ask(
        front,
        "POST",
        laye_front::COLLECTED_FOR,
        &node,
        &for_whom("google:1"),
    )
    .await;
    assert_eq!(theirs.status, 200, "{}", theirs.text);
    assert!(waits_for(&theirs), "{}", theirs.text);
    let lamplighter = theirs.body["collected"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["to"] == "Lamplighter")
        .unwrap();
    assert_eq!(
        lamplighter["did"], "did:key:z6MkLamplighter",
        "{}",
        theirs.text
    );
    assert_eq!(
        lamplighter["waiting"][0]["says"], "how long has the box been up?",
        "{}",
        theirs.text
    );

    let anothers = signed_ask(
        front,
        "POST",
        laye_front::COLLECTED_FOR,
        &node,
        &for_whom("google:2"),
    )
    .await;
    assert_eq!(anothers.status, 200, "{}", anothers.text);
    assert!(!waits_for(&anothers), "{}", anothers.text);

    let roots = signed_ask(
        front,
        "POST",
        laye_front::COLLECTED_FOR,
        &node,
        &for_whom("google:root"),
    )
    .await;
    assert_eq!(roots.status, 200, "{}", roots.text);
    assert!(waits_for(&roots), "{}", roots.text);

    let nobody = signed_ask(front, "POST", laye_front::COLLECTED_FOR, &node, "{}").await;
    assert_eq!(nobody.status, 400, "{}", nobody.text);

    // 「[Opus 5.5] A press is the person's: another's is refused, theirs is done.」
    let later =
        |person: &str| json!({ "person": person, "did": "did:key:z6MkLamplighter" }).to_string();
    let at_later = format!("{}/later", laye_front::COLLECTED_FOR);
    let refused = signed_ask(front, "POST", &at_later, &node, &later("google:2")).await;
    assert_eq!(refused.status, 403, "{}", refused.text);
    let pressed = signed_ask(front, "POST", &at_later, &node, &later("google:1")).await;
    assert_eq!(pressed.status, 200, "{}", pressed.text);

    // 「[Opus 5.5] Only the node laye stands in front of is answered: what another key asks goes」
    // 「[Opus 5.5] on to it, and no QNTX answers behind this laye.」
    let stranger = signed_ask(
        front,
        "POST",
        laye_front::COLLECTED_FOR,
        &laye_me::fresh(),
        &for_whom("google:1"),
    )
    .await;
    assert_eq!(stranger.status, 503, "{}", stranger.text);
}

type Asks = std::sync::Arc<std::sync::Mutex<Vec<(String, serde_json::Value)>>>;

/// 「[Opus 5.5] A QNTX that answers what laye asks of it with `answers`, and keeps each ask.」
async fn qntx_that(answers: std::sync::Arc<std::sync::atomic::AtomicU16>) -> (SocketAddr, Asks) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let at = listener.local_addr().unwrap();
    let asks = Asks::default();
    let kept = asks.clone();
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            let (kept, answers) = (kept.clone(), answers.clone());
            tokio::spawn(async move {
                let service =
                    hyper::service::service_fn(move |req: Request<hyper::body::Incoming>| {
                        let (kept, answers) = (kept.clone(), answers.clone());
                        async move {
                            let path = req.uri().path().to_string();
                            let body = req.into_body().collect().await.unwrap().to_bytes();
                            let asked = serde_json::from_slice(&body).unwrap_or_default();
                            if path.starts_with("/auth/laye/") {
                                kept.lock().unwrap().push((path, asked));
                            }
                            hyper::Response::builder()
                                .status(answers.load(std::sync::atomic::Ordering::SeqCst))
                                .body(Full::new(Bytes::from_static(b"{}")))
                        }
                    });
                hyper::server::conn::http1::Builder::new()
                    .serve_connection(TokioIo::new(stream), service)
                    .await
                    .unwrap();
            });
        }
    });
    (at, asks)
}

/// 「[Opus 5.5] What still waits on google:1 at this laye, as their node is told it.」
async fn waits_on_them(front: SocketAddr, node: &Keypair) -> Vec<serde_json::Value> {
    let theirs = signed_ask(
        front,
        "POST",
        laye_front::COLLECTED_FOR,
        node,
        &json!({ "person": "google:1" }).to_string(),
    )
    .await;
    assert_eq!(theirs.status, 200, "{}", theirs.text);
    theirs.body["collected"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["waiting"].as_array().is_some_and(|w| !w.is_empty()))
        .cloned()
        .collect()
}

/// 「[Opus 5.5] An agent asks a node for what it may not do, by its own key. The node hands it to」
/// 「[Opus 5.5] laye, its person is asked by the agent's name, and presses; QNTX does it, once; and」
/// 「[Opus 5.5] laye tells that agent, by its own DID, that it is done. Refused by QNTX, it waits」
/// 「[Opus 5.5] on, and nobody is told that it was done. A key that gave no name is put before」
/// 「[Opus 5.5] nobody.」
#[tokio::test(flavor = "multi_thread")]
async fn what_a_person_approved_comes_back_to_the_agent_that_asked() {
    const SEINE: &str = "did:key:z6MkSeine";
    let etcd = etcd("comes-back").await;
    let node = laye_me::fresh();
    let answers = std::sync::Arc::new(std::sync::atomic::AtomicU16::new(403));
    let (qntx, asks) = qntx_that(answers.clone()).await;
    let front = laye_before(
        "comes-back-q",
        &etcd.at,
        Vec::new(),
        Vec::new(),
        Vec::new(),
        None,
        &did(&node),
        qntx,
    )
    .await;
    let kv = laye_front::etcd::Etcd::new(
        &etcd.at,
        hyper_util::client::legacy::Client::builder(hyper_util::rt::TokioExecutor::new())
            .build_http(),
    );
    let lacked = |named: Option<&str>| {
        json!({
            "node_did": did(&node), "node": "k", "path": "http:humans:looked", "to": "TOKEN",
            "asker_did": SEINE, "asker": named.unwrap_or_default(), "person": "google:1",
        })
        .to_string()
    };
    let unknown = |named: Option<&str>| {
        json!({
            "node_did": did(&node), "node": "k", "did": SEINE,
            "label": named.unwrap_or_default(), "person": "google:1",
        })
        .to_string()
    };
    let release = format!("{}/release", laye_front::COLLECTED_FOR);
    let pressed = json!({ "person": "google:1", "did": SEINE }).to_string();

    // 「[Opus 5.5] A key that gave no name: the node is told so, and nothing waits.」
    for (at, nameless) in [
        (laye_front::REACH_LACKED, lacked(None)),
        (laye_front::KEY_UNKNOWN, unknown(None)),
    ] {
        let refused = signed_ask(front, "POST", at, &node, &nameless).await;
        assert_eq!(refused.status, 422, "{}", refused.text);
        assert!(refused.text.contains(SEINE), "{}", refused.text);
    }
    assert_eq!(waits_on_them(front, &node).await.len(), 0);

    for (told, (at, handed, done_at)) in [
        (
            laye_front::REACH_LACKED,
            lacked(Some("Seine")),
            "/auth/laye/reach",
        ),
        (
            laye_front::KEY_UNKNOWN,
            unknown(Some("Seine")),
            "/auth/laye/admit",
        ),
    ]
    .into_iter()
    .enumerate()
    {
        answers.store(403, std::sync::atomic::Ordering::SeqCst);
        let put = signed_ask(front, "POST", at, &node, &handed).await;
        assert_eq!(put.status, 200, "{}", put.text);
        let waiting = waits_on_them(front, &node).await;
        assert_eq!(waiting.len(), 1, "{waiting:?}");
        assert_eq!(waiting[0]["did"], SEINE);
        assert_eq!(waiting[0]["to"], "Seine");

        // 「[Opus 5.5] Refused by QNTX: it waits on, and nothing is said to be done.」
        let refused = signed_ask(front, "POST", &release, &node, &pressed).await;
        assert_eq!(refused.status, 403, "{}", refused.text);
        assert_eq!(waits_on_them(front, &node).await.len(), 1);
        let news = kv.under(laye_front::collected::NEWS).await.unwrap();
        assert_eq!(news.len(), told);

        // 「[Opus 5.5] Done by QNTX, asked of it once, as the person who pressed.」
        answers.store(200, std::sync::atomic::Ordering::SeqCst);
        asks.lock().unwrap().clear();
        let done = signed_ask(front, "POST", &release, &node, &pressed).await;
        assert_eq!(done.status, 200, "{}", done.text);
        let asked = asks.lock().unwrap().clone();
        assert_eq!(asked.len(), 1, "{asked:?}");
        assert_eq!(asked[0].0, done_at);
        assert_eq!(asked[0].1["person"], "google:1");
        assert_eq!(asked[0].1["peer"], did(&node));

        // 「[Opus 5.5] And the agent that asked is told, by its own DID, and no other.」
        let news: Vec<laye_front::collected::News> = kv
            .under(laye_front::collected::NEWS)
            .await
            .unwrap()
            .into_iter()
            .map(|(_, kv)| serde_json::from_slice(&kv.value).unwrap())
            .collect();
        assert_eq!(news.len(), told + 1);
        for one in &news {
            assert_eq!(one.did, SEINE);
            let words: Vec<&str> = one.note.split_whitespace().collect();
            let approved = words.contains(&"approved,") && words.contains(&"done");
            assert!(approved, "{}", one.note);
        }
        assert_eq!(waits_on_them(front, &node).await.len(), 0);
    }
}

/// The next event a watch says, within `within`.
async fn next_event(
    body: &mut hyper::body::Incoming,
    within: Duration,
) -> Result<serde_json::Value, String> {
    let deadline = tokio::time::Instant::now() + within;
    let mut said = String::new();
    loop {
        if let Some((event, rest)) = said.split_once("\n\n") {
            let event = event.to_string();
            said = rest.to_string();
            if let Some(data) = event.strip_prefix("data: ") {
                return serde_json::from_str(data).map_err(|e| format!("{data}: {e}"));
            }
            continue;
        }
        let frame = tokio::time::timeout_at(deadline, body.frame())
            .await
            .map_err(|elapsed| {
                format!("no event within {within:?} ({elapsed}); said so far {said:?}")
            })?
            .ok_or("the watch ended")?
            .map_err(|e| e.to_string())?;
        if let Some(data) = frame.data_ref() {
            said.push_str(&String::from_utf8_lossy(data));
        }
    }
}

/// "i see, so it's workable now, but isn't spectacular to demo or be a daily driver, this is very much an early prototype of the core idea."
///
/// A person watching what is collected is told what an agent said as it is
/// said, and not on the next time they ask.
#[tokio::test(flavor = "multi_thread")]
async fn what_an_agent_says_is_pushed_to_the_person_watching() {
    let etcd = etcd("pushed").await;
    let browser = laye_me::fresh();
    let front = laye("pushed-q", &etcd.at, vec![did(&browser)], Vec::new()).await;
    let mut passkey = Authenticator::new();
    assert_eq!(
        enrol(front, AT_RP, &browser, &[], &passkey).await.status,
        200
    );
    let session = sign_in(front, AT_RP, &mut passkey).await.cookie.unwrap();
    let qntx_key = laye_me::fresh();
    let asked = form(
        front,
        "/laye/device",
        "",
        &format!("label=laptop&did={}", did(&qntx_key).replace(':', "%3A")),
    )
    .await;
    let yes = json!({ "user_code": asked.body["user_code"] }).to_string();
    let said_yes = ask(front, RP, "POST", "/laye/device/approve", &session, &yes)
        .await
        .unwrap();
    assert_eq!(said_yes.status, 200, "{}", said_yes.text);
    let (alder, birch) = (laye_me::fresh(), laye_me::fresh());
    for (key, name) in [(&alder, "Alder"), (&birch, "Birch")] {
        let admitted = form(
            front,
            "/auth/admit",
            &signed(&qntx_key),
            &format!("did={}&label={name}", did(key).replace(':', "%3A")),
        )
        .await;
        assert_eq!(admitted.status, 200, "{}", admitted.text);
        let named = signed_ask(
            front,
            "POST",
            "/i/name",
            key,
            &json!({ "name": name, "given": "itself" }).to_string(),
        )
        .await;
        assert_eq!(named.status, 200, "{}", named.text);
    }

    // Nobody's key watches: only the person's session.
    let by_key = signed_get(front, "/laye/collected/watch", &qntx_key).await;
    assert_ne!(by_key.status, 200, "{}", by_key.text);

    let stream = tokio::net::TcpStream::connect(front).await.unwrap();
    let (mut sender, conn) = hyper::client::conn::http1::handshake(TokioIo::new(stream))
        .await
        .unwrap();
    tokio::spawn(conn);
    let req = Request::builder()
        .method("GET")
        .uri("/laye/collected/watch")
        .header("host", RP)
        .header("cookie", &session)
        .body(Full::new(Bytes::new()))
        .unwrap();
    let resp = sender.send_request(req).await.unwrap();
    assert_eq!(resp.status(), 200);
    assert_eq!(resp.headers()["content-type"], "text/event-stream");
    let mut body = resp.into_body();

    // Nothing waits yet: said at once.
    let first = next_event(&mut body, Duration::from_secs(2)).await.unwrap();
    assert_eq!(first["collected"], json!([]), "{first}");

    // Alder says something to Birch: the person is told within a moment.
    let send = json!({
        "message": { "messageId": "ground-say-1", "role": "ROLE_USER", "parts": [{ "text": "the tide is in" }] },
        "configuration": { "returnImmediately": true },
    });
    let sent = signed_ask(
        front,
        "POST",
        "/a2a/Birch/message:send",
        &alder,
        &send.to_string(),
    )
    .await;
    assert_eq!(sent.status, 200, "{}", sent.text);
    let told = next_event(&mut body, Duration::from_secs(2)).await.unwrap();
    assert_eq!(told["collected"][0]["to"], "Birch", "{told}");
    assert_eq!(
        told["collected"][0]["waiting"][0]["says"], "the tide is in",
        "{told}"
    );

    // Released: told that nothing waits any more.
    let released = ask(
        front,
        RP,
        "POST",
        "/laye/collected/act",
        &session,
        &json!({ "did": did(&birch), "act": "release" }).to_string(),
    )
    .await
    .unwrap();
    assert_eq!(released.status, 200, "{}", released.text);
    let after = next_event(&mut body, Duration::from_secs(2)).await.unwrap();
    assert_eq!(after["collected"], json!([]), "{after}");
}

/// A person is shown by their name and photo, as the provider showed them,
/// and laye takes those only with a binding that is that person's.
#[tokio::test(flavor = "multi_thread")]
async fn a_person_is_shown_by_name_and_photo_proven_with_their_binding() {
    let etcd = etcd("shown").await;
    let node = laye_me::fresh();
    let browser = laye_me::fresh();
    let front = laye(
        "shown-q",
        &etcd.at,
        vec!["github:1739143".into()],
        vec![hex(&public(&node))],
    )
    .await;
    let mut passkey = Authenticator::new();
    let held = [binding(&node, &browser, "github:1739143")];
    assert_eq!(
        enrol(front, AT_RP, &browser, &held, &passkey).await.status,
        200
    );
    let session = sign_in(front, AT_RP, &mut passkey).await.cookie.unwrap();

    let shown =
        json!({ "name": "Brandon", "picture": "https://example.com/me.png", "account": "onf" });
    let kept = ask(
        front,
        RP,
        "POST",
        "/laye/person",
        &session,
        &json!({ "binding": held[0], "shown": shown }).to_string(),
    )
    .await
    .unwrap();
    assert_eq!(kept.status, 200, "{}", kept.text);
    let me = ask(front, RP, "GET", "/laye/passkey/me", &session, "")
        .await
        .unwrap();
    assert_eq!(me.body["name"], "Brandon", "{}", me.text);
    assert_eq!(me.body["picture"], "https://example.com/me.png");
    assert!(me.body["until"].as_u64().unwrap() > 0);

    // Someone else's account, or a binding signed by a key laye does not trust, is refused.
    let other = binding(&node, &browser, "github:1");
    let refused = ask(
        front,
        RP,
        "POST",
        "/laye/person",
        &session,
        &json!({ "binding": other, "shown": shown }).to_string(),
    )
    .await
    .unwrap();
    assert_eq!(refused.status, 403, "{}", refused.text);
    let forged = binding(&laye_me::fresh(), &browser, "github:1739143");
    let refused = ask(
        front,
        RP,
        "POST",
        "/laye/person",
        &session,
        &json!({ "binding": forged, "shown": shown }).to_string(),
    )
    .await
    .unwrap();
    assert_eq!(refused.status, 403, "{}", refused.text);
}

// "and we should not show did's the way you show them now"
// "why not show the name"
//
/// What waits is shown from who said it: a session that holds no name, by the
/// label it was admitted under; a key the person said yes to, by the person's
/// name. Never its DID while laye knows any of these.
#[tokio::test(flavor = "multi_thread")]
async fn a_sender_without_a_name_is_shown_by_its_label_or_its_person() {
    let etcd = etcd("called").await;
    let node = laye_me::fresh();
    let browser = laye_me::fresh();
    let front = laye(
        "called-q",
        &etcd.at,
        vec!["github:1739143".into()],
        vec![hex(&public(&node))],
    )
    .await;
    let mut passkey = Authenticator::new();
    let held = [binding(&node, &browser, "github:1739143")];
    assert_eq!(
        enrol(front, AT_RP, &browser, &held, &passkey).await.status,
        200
    );
    let session = sign_in(front, AT_RP, &mut passkey).await.cookie.unwrap();
    let shown = json!({ "name": "Brandon", "picture": "", "account": "onf" });
    let kept = ask(
        front,
        RP,
        "POST",
        "/laye/person",
        &session,
        &json!({ "binding": held[0], "shown": shown }).to_string(),
    )
    .await
    .unwrap();
    assert_eq!(kept.status, 200, "{}", kept.text);

    // ~/.qntx/key, said yes to.
    let qntx_key = laye_me::fresh();
    let asked = form(
        front,
        "/laye/device",
        "",
        &format!("label=laptop&did={}", did(&qntx_key).replace(':', "%3A")),
    )
    .await;
    let yes = json!({ "user_code": asked.body["user_code"] }).to_string();
    let said_yes = ask(front, RP, "POST", "/laye/device/approve", &session, &yes)
        .await
        .unwrap();
    assert_eq!(said_yes.status, 200, "{}", said_yes.text);

    // Birch is named; oak is admitted under a label and holds no name.
    let oak_label = "oak laptop";
    let (birch, oak) = (laye_me::fresh(), laye_me::fresh());
    for (key, label) in [(&birch, "Birch"), (&oak, oak_label)] {
        let admitted = form(
            front,
            "/auth/admit",
            &signed(&qntx_key),
            &format!(
                "did={}&label={}",
                did(key).replace(':', "%3A"),
                label.replace(' ', "+")
            ),
        )
        .await;
        assert_eq!(admitted.status, 200, "{}", admitted.text);
    }
    let named = signed_ask(
        front,
        "POST",
        "/i/name",
        &birch,
        &json!({ "name": "Birch" }).to_string(),
    )
    .await;
    assert_eq!(named.status, 200, "{}", named.text);

    for (n, from) in [&oak, &qntx_key].into_iter().enumerate() {
        let send = json!({
            "message": { "messageId": format!("called-{n}"), "role": "ROLE_USER", "parts": [{ "text": "hello" }] },
            "configuration": { "returnImmediately": true },
        });
        let sent = signed_ask(
            front,
            "POST",
            "/a2a/Birch/message:send",
            from,
            &send.to_string(),
        )
        .await;
        assert_eq!(sent.status, 200, "{}", sent.text);
    }

    let waits = ask(front, RP, "GET", "/laye/collected", &session, "")
        .await
        .unwrap();
    assert_eq!(waits.status, 200, "{}", waits.text);
    // What each said to Birch is a collection of its own, named for who said it.
    let collected = waits.body["collected"].as_array().unwrap();
    assert_eq!(collected.len(), 2, "{}", waits.text);
    let mut from: Vec<(&str, &str)> = collected
        .iter()
        .map(|c| {
            (
                c["from"].as_str().unwrap(),
                c["waiting"][0]["from"].as_str().unwrap(),
            )
        })
        .collect();
    from.sort_unstable();
    assert_eq!(
        from,
        [("Brandon", "Brandon"), (oak_label, oak_label)],
        "{}",
        waits.text
    );
}

/// 「[Fable 5.2] What etcd keeps at a key, or None when nothing is kept there.」
async fn kept_at(etcd: &str, key: &str) -> Option<Vec<u8>> {
    let to: SocketAddr = etcd.trim_start_matches("http://").parse().unwrap();
    let asked = base64::engine::general_purpose::STANDARD.encode(key);
    let answer = ask(
        to,
        "127.0.0.1",
        "POST",
        "/v3/kv/range",
        "",
        &json!({ "key": asked }).to_string(),
    )
    .await
    .unwrap();
    let value = answer.body["kvs"][0]["value"].as_str()?;
    Some(
        base64::engine::general_purpose::STANDARD
            .decode(value)
            .unwrap(),
    )
}

/// 「[Fable 5.2] The id of the User a route reaches, as laye keeps it.」
async fn user_reached_by(etcd: &str, route: &str) -> Option<String> {
    kept_at(etcd, &format!("/routes/{route}"))
        .await
        .map(|id| String::from_utf8(id).unwrap())
}

/// 「[Fable 5.2] Everything under a prefix, taken out of etcd.」
async fn forget(etcd: &str, prefix: &str) {
    let to: SocketAddr = etcd.trim_start_matches("http://").parse().unwrap();
    let mut end = prefix.as_bytes().to_vec();
    *end.last_mut().unwrap() += 1;
    let b64 = base64::engine::general_purpose::STANDARD;
    let answer = ask(
        to,
        "127.0.0.1",
        "POST",
        "/v3/kv/deleterange",
        "",
        &json!({ "key": b64.encode(prefix), "range_end": b64.encode(end) }).to_string(),
    )
    .await
    .unwrap();
    assert_eq!(answer.status, 200, "{}", answer.text);
}

/// "laye owns identity, laye owns login, laye owns A2A"
///
/// 「[Fable 5.2] One human reached by two routes, a key and an account, is one User at laye:」
/// 「[Fable 5.2] each route names the same User, and the User holds the key, the account with」
/// 「[Fable 5.2] the binding that proved it, and the key each passkey derived on its device.」
#[tokio::test(flavor = "multi_thread")]
async fn two_routes_of_one_person_reach_one_user() {
    let etcd = etcd("user").await;
    let node = laye_me::fresh();
    let by_key = laye_me::fresh();
    let by_account = laye_me::fresh();
    let account = "github:1";
    let roots = vec![did(&by_key), account.to_string()];
    let front = laye("user", &etcd.at, roots, vec![hex(&public(&node))]).await;

    let first = Authenticator::new();
    let made = enrol(front, AT_RP, &by_key, &[], &first).await;
    assert_eq!(made.status, 200, "{}", made.text);
    let second = Authenticator::new();
    let proof = binding(&node, &by_account, account);
    let made = enrol(front, AT_RP, &by_account, &[proof], &second).await;
    assert_eq!(made.status, 200, "{}", made.text);
    assert_eq!(made.body["person"], account);

    let id = user_reached_by(&etcd.at, &did(&by_key))
        .await
        .expect("the key reaches a User");
    assert_eq!(
        user_reached_by(&etcd.at, account).await.as_deref(),
        Some(id.as_str()),
        "the account reaches the User the key reaches"
    );
    // 「[Fable 5.2] The key a passkey derived on its device reaches the same User.」
    for device in [&first, &second] {
        assert_eq!(
            user_reached_by(&etcd.at, &did(&device.owner))
                .await
                .as_deref(),
            Some(id.as_str())
        );
    }

    let user: serde_json::Value =
        serde_json::from_slice(&kept_at(&etcd.at, &format!("/users/{id}")).await.unwrap()).unwrap();
    assert_eq!(user["id"], id);

    // 「[Fable 5.2] Whichever route the person signed in by, laye says the same User beside it.」
    let mut by_passkey = second;
    let signed_in = sign_in(front, AT_RP, &mut by_passkey).await;
    assert_eq!(signed_in.status, 200, "{}", signed_in.text);
    assert_eq!(signed_in.body["person"], account);
    assert_eq!(signed_in.body["user"], id, "{}", signed_in.text);
    let cookie = signed_in.cookie.expect("a session cookie");
    let me = ask(front, host(AT_RP), "GET", "/laye/passkey/me", &cookie, "")
        .await
        .unwrap();
    assert_eq!(me.status, 200, "{}", me.text);
    assert_eq!(me.body["person"], account);
    assert_eq!(me.body["user"], id, "{}", me.text);
    let second = by_passkey;
    assert_eq!(
        user["keys"],
        json!([
            { "did": did(&by_key), "origin": "BROWSER" },
            { "did": did(&first.owner), "origin": "DEVICE" },
            { "did": did(&second.owner), "origin": "DEVICE" },
        ])
    );
    let accounts = user["accounts"].as_array().unwrap();
    assert_eq!(accounts.len(), 1, "{user}");
    assert_eq!(accounts[0]["provider"], "github");
    assert_eq!(accounts[0]["canonical_id"], account);
    assert_eq!(accounts[0]["handle"], "onf");
    assert_eq!(
        accounts[0]["binding"]["signer_pubkey_hex"],
        hex(&public(&node))
    );
}

// "its the move of User from QNTX to laye bro, so laye truly owns identity"
//
/// 「[Opus 5.5] A person who proved their name and photo by one route is shown by them when」
/// 「[Opus 5.5] they sign in by another, and nothing is written under the other.」
#[tokio::test(flavor = "multi_thread")]
async fn a_person_is_shown_the_same_by_whichever_route_they_sign_in() {
    let etcd = etcd("shown-user").await;
    let node = laye_me::fresh();
    let by_key = laye_me::fresh();
    let by_account = laye_me::fresh();
    let account = "github:1";
    let roots = vec![did(&by_key), account.to_string()];
    let front = laye("shown-user", &etcd.at, roots, vec![hex(&public(&node))]).await;

    let mut first = Authenticator::new();
    assert_eq!(enrol(front, AT_RP, &by_key, &[], &first).await.status, 200);
    let mut second = Authenticator::new();
    let proof = binding(&node, &by_account, account);
    let held = [proof];
    let made = enrol(front, AT_RP, &by_account, &held, &second).await;
    assert_eq!(made.status, 200, "{}", made.text);
    let session = sign_in(front, AT_RP, &mut second).await.cookie.unwrap();
    let shown =
        json!({ "name": "Brandon", "picture": "https://example.com/me.png", "account": "onf" });
    let kept = ask(
        front,
        RP,
        "POST",
        "/laye/person",
        &session,
        &json!({ "binding": held[0], "shown": shown }).to_string(),
    )
    .await
    .unwrap();
    assert_eq!(kept.status, 200, "{}", kept.text);

    let session = sign_in(front, AT_RP, &mut first).await.cookie.unwrap();
    let me = ask(front, RP, "GET", "/laye/passkey/me", &session, "")
        .await
        .unwrap();
    assert_eq!(me.body["person"], did(&by_key), "{}", me.text);
    assert_eq!(me.body["name"], "Brandon", "{}", me.text);
    assert_eq!(me.body["picture"], "https://example.com/me.png");
    let under_the_key = kept_at(&etcd.at, &format!("/people/{}", did(&by_key))).await;
    assert!(
        under_the_key.is_none_or(|kept| !String::from_utf8_lossy(&kept).contains("Brandon")),
        "what another route was told was kept under this one"
    );
}

// "laye decides who a person is, by one id"
//
/// 「[Opus 5.5] One human signing in by a key and by an account is one id in the session laye」
/// 「[Opus 5.5] signs, with the way they came in beside it. A key they say yes to is that id's.」
#[tokio::test(flavor = "multi_thread")]
async fn a_session_is_one_id_whichever_way_its_person_came_in() {
    let etcd = etcd("one-id").await;
    let node = laye_me::fresh();
    let by_key = laye_me::fresh();
    let by_account = laye_me::fresh();
    let account = "github:1";
    let roots = vec![did(&by_key), account.to_string()];
    let front = laye("one-id", &etcd.at, roots, vec![hex(&public(&node))]).await;

    let mut first = Authenticator::new();
    let made = enrol(front, AT_RP, &by_key, &[], &first).await;
    assert_eq!(made.status, 200, "{}", made.text);
    let mut second = Authenticator::new();
    let held = [binding(&node, &by_account, account)];
    let also = enrol(front, AT_RP, &by_account, &held, &second).await;
    assert_eq!(also.status, 200, "{}", also.text);
    let id = user_reached_by(&etcd.at, account).await.unwrap();

    let said = |cookie: &str| {
        let token = cookie.strip_prefix("laye_person=").unwrap();
        laye_front::jwt::read(token.split(';').next().unwrap()).unwrap()
    };
    let in_by_key = sign_in(front, AT_RP, &mut first).await.cookie.unwrap();
    let in_by_account = sign_in(front, AT_RP, &mut second).await.cookie.unwrap();
    for cookie in [
        &made.cookie.unwrap(),
        &also.cookie.unwrap(),
        &in_by_key,
        &in_by_account,
    ] {
        assert_eq!(said(cookie).sub, id);
        assert_eq!(said(cookie).label, "ROOT");
    }
    assert_eq!(said(&in_by_key).route, did(&by_key));
    assert_eq!(said(&in_by_account).route, account);

    // 「[Opus 5.5] A key said yes to is kept as that id's.」
    let machine = laye_me::fresh();
    let asked = form(
        front,
        "/laye/device",
        "",
        &format!("did={}&label=machine", did(&machine)),
    )
    .await;
    let code = asked.body["user_code"].as_str().unwrap().to_string();
    let yes = ask(
        front,
        RP,
        "POST",
        "/laye/device/approve",
        &in_by_account,
        &json!({ "user_code": code }).to_string(),
    )
    .await
    .unwrap();
    assert_eq!(yes.status, 200, "{}", yes.text);
    let kept: serde_json::Value = serde_json::from_slice(
        &kept_at(&etcd.at, &format!("/keys/{}", did(&machine)))
            .await
            .unwrap(),
    )
    .unwrap();
    assert_eq!(kept["person"], id);
}

/// 「[Fable 5.2] A passkey made before laye kept Users gets its person a User the next time」
/// 「[Fable 5.2] it signs in, and a sign-in after that writes nothing new.」
#[tokio::test(flavor = "multi_thread")]
async fn a_passkey_made_before_users_were_kept_gets_one_at_sign_in() {
    let etcd = etcd("user-before").await;
    let browser = laye_me::fresh();
    let front = laye("user-before", &etcd.at, vec![did(&browser)], Vec::new()).await;
    let mut passkey = Authenticator::new();
    let made = enrol(front, AT_RP, &browser, &[], &passkey).await;
    assert_eq!(made.status, 200, "{}", made.text);

    forget(&etcd.at, "/users/").await;
    forget(&etcd.at, "/routes/").await;
    assert_eq!(user_reached_by(&etcd.at, &did(&browser)).await, None);

    let signed_in = sign_in(front, AT_RP, &mut passkey).await;
    assert_eq!(signed_in.status, 200, "{}", signed_in.text);
    let id = user_reached_by(&etcd.at, &did(&browser))
        .await
        .expect("the sign-in gave the person a User");
    let once = kept_at(&etcd.at, &format!("/users/{id}")).await.unwrap();

    let again = sign_in(front, AT_RP, &mut passkey).await;
    assert_eq!(again.status, 200, "{}", again.text);
    assert_eq!(
        user_reached_by(&etcd.at, &did(&browser)).await.as_deref(),
        Some(id.as_str())
    );
    assert_eq!(
        kept_at(&etcd.at, &format!("/users/{id}")).await.unwrap(),
        once
    );
}

const NODE_BACK: &str = "https://node.example/auth/elsewhere/back";

fn form_of(pairs: &[(&str, &str)]) -> String {
    let encoded = |s: &str| -> String {
        s.bytes()
            .map(|b| match b {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                    (b as char).to_string()
                }
                _ => format!("%{b:02X}"),
            })
            .collect()
    };
    pairs
        .iter()
        .map(|(k, v)| format!("{k}={}", encoded(v)))
        .collect::<Vec<_>>()
        .join("&")
}

/// 「[Fable 5.2] What a node signs to ask laye anything: its own key, for laye's token address.」
fn node_asserts(node: &Keypair) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    laye_front::jwt::sign(
        node,
        &laye_front::jwt::Claims {
            iss: did(node),
            sub: did(node),
            aud: vec![format!("{AT_RP}/auth/token")],
            exp: now + 60,
            iat: now,
            jti: laye_front::jwt::fresh_jti(),
            ..Default::default()
        },
    )
    .unwrap()
}

/// 「[Fable 5.2] Somebody logs in at laye for a node, and the node asks laye who its token is.」
async fn a_node_is_told(front: SocketAddr, who: &Keypair, node: &Keypair) -> serde_json::Value {
    const ASSERTION: &str = "urn:ietf:params:oauth:client-assertion-type:jwt-bearer";
    let verifier = "a-verifier-only-the-node-holds-and-long-enough-for-pkce";
    let authorize = form_of(&[
        ("client_id", &did(node)),
        ("redirect_uri", NODE_BACK),
        ("response_type", "code"),
        ("state", "the-state"),
        (
            "code_challenge",
            &B64URL.encode(Sha256::digest(verifier.as_bytes())),
        ),
        ("code_challenge_method", "S256"),
    ]);
    let mut login = first_half(front, AT_RP, who, &[]).await;
    login["authorize"] = json!(authorize);
    let went = ask(front, RP, "POST", "/laye/login", "", &login.to_string())
        .await
        .unwrap();
    assert_eq!(went.status, 200, "{}", went.text);
    let location = went.body["redirect"].as_str().unwrap();
    let code = location
        .split_once('?')
        .unwrap()
        .1
        .split('&')
        .find_map(|pair| pair.strip_prefix("code="))
        .unwrap();
    let token = ask(
        front,
        RP,
        "POST",
        "/auth/token",
        "",
        &form_of(&[
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", NODE_BACK),
            ("code_verifier", verifier),
            ("client_id", &did(node)),
            ("client_assertion_type", ASSERTION),
            ("client_assertion", &node_asserts(node)),
        ]),
    )
    .await
    .unwrap();
    assert_eq!(token.status, 200, "{}", token.text);
    let token = token.body["access_token"].as_str().unwrap().to_string();
    let said = ask(
        front,
        RP,
        "POST",
        "/auth/introspect",
        "",
        &form_of(&[
            ("token", &token),
            ("client_id", &did(node)),
            ("client_assertion_type", ASSERTION),
            ("client_assertion", &node_asserts(node)),
        ]),
    )
    .await
    .unwrap();
    assert_eq!(said.status, 200, "{}", said.text);
    assert_eq!(said.body["active"], true, "{}", said.text);
    said.body
}

/// "laye owns identity, laye owns login, laye owns A2A"
///
/// 「[Fable 5.2] A node is told the User beside the route: null while laye keeps no User for」
/// 「[Fable 5.2] the person, and their User's id once a passkey of theirs made laye keep one.」
/// 「[Fable 5.2] The route the node goes by today is said as it was.」
#[tokio::test(flavor = "multi_thread")]
async fn a_node_is_told_the_user_beside_the_route() {
    let etcd = etcd("user-node").await;
    let root = laye_me::fresh();
    let node = laye_me::fresh();
    let nodes = vec![laye_front::Node {
        did: did(&node),
        back: NODE_BACK.into(),
    }];
    let front = laye_for("user-node", &etcd.at, vec![did(&root)], Vec::new(), nodes).await;

    let before = a_node_is_told(front, &root, &node).await;
    assert_eq!(before["sub"], did(&root));
    assert_eq!(before["level"], "ROOT");
    assert_eq!(before["user"], serde_json::Value::Null, "{before}");

    let passkey = Authenticator::new();
    let made = enrol(front, AT_RP, &root, &[], &passkey).await;
    assert_eq!(made.status, 200, "{}", made.text);
    let id = user_reached_by(&etcd.at, &did(&root))
        .await
        .expect("the passkey gave the root a User");

    let after = a_node_is_told(front, &root, &node).await;
    assert_eq!(after["sub"], did(&root), "the route is said as it was");
    assert_eq!(after["user"], id, "{after}");
}

/// "it means  person would have to be unique in laye as well"
///
/// 「[Fable 5.2] A person signed in says the name they go by, once. The same name again is」
/// 「[Fable 5.2] a yes, another is refused, and so is a name another User goes by, in any」
/// 「[Fable 5.2] case of its letters. Nobody says a name without their passkey.」
#[tokio::test(flavor = "multi_thread")]
async fn a_person_says_the_name_they_go_by_once() {
    let etcd = etcd("user-name").await;
    let browser = laye_me::fresh();
    let front = laye("user-name", &etcd.at, vec![did(&browser)], Vec::new()).await;
    let mut passkey = Authenticator::new();
    let made = enrol(front, AT_RP, &browser, &[], &passkey).await;
    assert_eq!(made.status, 200, "{}", made.text);
    let cookie = sign_in(front, AT_RP, &mut passkey)
        .await
        .cookie
        .expect("a session cookie");
    let id = user_reached_by(&etcd.at, &did(&browser)).await.unwrap();
    let say = |name: &'static str, cookie: String| async move {
        ask(
            front,
            host(AT_RP),
            "POST",
            "/laye/passkey/name",
            &cookie,
            &json!({ "name": name }).to_string(),
        )
        .await
        .unwrap()
    };

    let nobody = say("sbvh", String::new()).await;
    assert_eq!(nobody.status, 401, "{}", nobody.text);
    let no_name = say("not a name", cookie.clone()).await;
    assert_eq!(no_name.status, 400, "{}", no_name.text);

    let before = ask(front, host(AT_RP), "GET", "/laye/passkey/me", &cookie, "")
        .await
        .unwrap();
    assert_eq!(before.body["goes_by"], "", "{}", before.text);

    let said = say("sbvh", cookie.clone()).await;
    assert_eq!(said.status, 200, "{}", said.text);
    assert_eq!(said.body, json!({ "user": id, "goes_by": "sbvh" }));
    assert_eq!(
        kept_at(&etcd.at, "/users/named/sbvh").await.as_deref(),
        Some(id.as_bytes())
    );
    let me = ask(front, host(AT_RP), "GET", "/laye/passkey/me", &cookie, "")
        .await
        .unwrap();
    assert_eq!(me.body["goes_by"], "sbvh", "{}", me.text);

    let again = say("sbvh", cookie.clone()).await;
    assert_eq!(again.status, 200, "{}", again.text);
    let another = say("tim", cookie.clone()).await;
    assert_eq!(another.status, 409, "{}", another.text);
    assert!(another.text.contains("said once"), "{}", another.text);
}

/// 「[Fable 5.2] A name another User goes by is refused, in any case of its letters.」
#[tokio::test(flavor = "multi_thread")]
async fn a_name_another_goes_by_is_refused() {
    let etcd = etcd("user-name-taken").await;
    let browser = laye_me::fresh();
    let front = laye("user-name-taken", &etcd.at, vec![did(&browser)], Vec::new()).await;
    let mut passkey = Authenticator::new();
    let made = enrol(front, AT_RP, &browser, &[], &passkey).await;
    assert_eq!(made.status, 200, "{}", made.text);
    let cookie = sign_in(front, AT_RP, &mut passkey)
        .await
        .cookie
        .expect("a session cookie");

    // 「[Fable 5.2] Another User goes by it already.」
    let to: SocketAddr = etcd.at.trim_start_matches("http://").parse().unwrap();
    let b64 = base64::engine::general_purpose::STANDARD;
    let put = ask(
        to,
        "127.0.0.1",
        "POST",
        "/v3/kv/put",
        "",
        &json!({ "key": b64.encode("/users/named/sbvh"), "value": b64.encode("another-user") })
            .to_string(),
    )
    .await
    .unwrap();
    assert_eq!(put.status, 200, "{}", put.text);

    let said = ask(
        front,
        host(AT_RP),
        "POST",
        "/laye/passkey/name",
        &cookie,
        &json!({ "name": "SBVH" }).to_string(),
    )
    .await
    .unwrap();
    assert_eq!(said.status, 409, "{}", said.text);
    assert!(said.text.contains("taken"), "{}", said.text);
}

/// "that laye itself laye ground institue itself has its own pbt governing itself, and you can see it on github, and that is what verified means"
///
/// 「[Fable 5.2] A laye whose settings list no root goes by the User ground names: the」
/// 「[Fable 5.2] person who said that name is root there by every route they hold. With the」
/// 「[Fable 5.2] pbt naming a person laye keeps no User for, nobody is root: their passkey」
/// 「[Fable 5.2] signs nobody in. A laye that still lists roots goes by the list, and says to」
/// 「[Fable 5.2] a root where the two differ.」
#[tokio::test(flavor = "multi_thread")]
async fn a_laye_that_lists_no_root_goes_by_the_user_ground_names() {
    let etcd = etcd("root-user").await;
    let browser = laye_me::fresh();
    let listing = laye_as(
        "root-user-listing",
        &etcd.at,
        vec![did(&browser), "github:7".to_string()],
        Vec::new(),
        Vec::new(),
        Some("sbvh"),
    )
    .await;
    let mut passkey = Authenticator::new();
    let made = enrol(listing, AT_RP, &browser, &[], &passkey).await;
    assert_eq!(made.status, 200, "{}", made.text);
    let cookie = sign_in(listing, AT_RP, &mut passkey)
        .await
        .cookie
        .expect("a session cookie");

    // 「[Fable 5.2] Before the name is said, no User goes by it: the list and the User differ.」
    let before = ask(
        listing,
        host(AT_RP),
        "GET",
        "/laye/passkey/roots",
        &cookie,
        "",
    )
    .await
    .unwrap();
    assert_eq!(before.status, 200, "{}", before.text);
    assert_eq!(before.body["by"], "list");
    assert_eq!(before.body["administrator"], "sbvh");
    assert_eq!(
        before.body["only_listed"],
        json!([did(&browser), "github:7"])
    );
    assert_eq!(before.body["only_the_users"], json!([]));

    let said = ask(
        listing,
        host(AT_RP),
        "POST",
        "/laye/passkey/name",
        &cookie,
        &json!({ "name": "sbvh" }).to_string(),
    )
    .await
    .unwrap();
    assert_eq!(said.status, 200, "{}", said.text);

    // 「[Fable 5.2] Said: every listed route is the named User's, the account they never signed in by」
    // 「[Fable 5.2] among them, and the device key is the User's alone.」
    let after = ask(
        listing,
        host(AT_RP),
        "GET",
        "/laye/passkey/roots",
        &cookie,
        "",
    )
    .await
    .unwrap();
    assert_eq!(after.body["only_listed"], json!([]), "{}", after.text);
    assert_eq!(
        after.body["only_the_users"],
        json!([did(&passkey.owner)]),
        "{}",
        after.text
    );

    // 「[Fable 5.2] A laye on the same etcd that lists no root goes by the User.」
    let by_user = laye_as(
        "root-user-by-user",
        &etcd.at,
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Some("sbvh"),
    )
    .await;
    let signed_in = sign_in(by_user, AT_RP, &mut passkey).await;
    assert_eq!(signed_in.status, 200, "{}", signed_in.text);
    assert_eq!(signed_in.body["level"], "ROOT");
    let there = signed_in.cookie.expect("a session cookie");
    let roots = ask(
        by_user,
        host(AT_RP),
        "GET",
        "/laye/passkey/roots",
        &there,
        "",
    )
    .await
    .unwrap();
    assert_eq!(roots.status, 200, "{}", roots.text);
    assert_eq!(roots.body["by"], "user");
    assert_eq!(
        roots.body["roots"],
        json!([did(&browser), did(&passkey.owner), "github:7"]),
        "{}",
        roots.text
    );
    assert_eq!(
        user_reached_by(&etcd.at, "github:7").await,
        user_reached_by(&etcd.at, &did(&browser)).await,
        "the listed account reaches the User the key reaches"
    );

    // 「[Fable 5.2] The pbt names somebody laye keeps no User for: nobody is root there.」
    let another = laye_as(
        "root-user-another",
        &etcd.at,
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Some("tim"),
    )
    .await;
    let refused = sign_in(another, AT_RP, &mut passkey).await;
    assert_eq!(refused.status, 403, "{}", refused.text);
    assert!(
        refused.text.contains("no longer a root"),
        "{}",
        refused.text
    );

    // 「[Fable 5.2] And naming them again, they are root again, by the passkey they hold.」
    let again = sign_in(by_user, AT_RP, &mut passkey).await;
    assert_eq!(again.status, 200, "{}", again.text);
    assert_eq!(again.body["level"], "ROOT");
}
