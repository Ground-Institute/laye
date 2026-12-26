#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

// "BUT I WANT LAYE TO OWN IT, LAYE IS SUPPOSED TO FALL DOWN LESS EASILY THAN QNTX"
//
// A connector, claude.ai or ChatGPT, sends a person to laye's screen, is sent
// back a code, and is handed a token and a refresh token laye keeps in etcd.
// The node asks laye who the token is. Each test runs a real etcd, the `etcd`
// on PATH or the one $ETCD names.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use base64::Engine;
use base64::engine::general_purpose::{STANDARD as B64, URL_SAFE_NO_PAD as B64URL};
use bytes::Bytes;
use http_body_util::{BodyExt, Full};
use hyper::Request;
use hyper_util::rt::TokioIo;
use laye_front::passkeys::PasskeysAt;
use laye_front::{Config, NamesAt, Node};
use laye_me::Keypair;
use sha2::{Digest, Sha256};
use tokio::net::TcpListener;

const RP: &str = "laye.example";
const AT_RP: &str = "https://laye.example";
const NODE_AT: &str = "https://api.q.example";
const CLIENT: &str = "did:key:z6MkConnectorClaudeStandsHere";
const BACK: &str = "https://claude.example/api/mcp/auth_callback";
const SECRET: &str = "qntx_the-connector-s-secret";
const VERIFIER: &str = "a-verifier-only-the-connector-holds-0123456789";
/// 「[Fable 5.2] Laye's own connector, as the node minted it.」
const LAYES: &str = "did:key:z6MkConnectorLayeStandsHere";
/// 「[Fable 5.2] The id Claude names itself with when it arrives: its document.」
const DOCUMENT: &str = "https://claude.example/oauth/its-document.json";
/// 「[Fable 5.2] The id of its second document, the one it signs an assertion as.」
const SIGNING: &str = "https://claude.example/oauth/its-document.json/confidential_client";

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
    let dir = std::env::temp_dir().join(format!("laye-connectors-{name}-{}", std::process::id()));
    if let Err(e) = std::fs::remove_dir_all(&dir) {
        assert_eq!(e.kind(), std::io::ErrorKind::NotFound, "{e}");
    }
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

async fn etcd(name: &str) -> Etcd {
    let binary = std::env::var("ETCD").unwrap_or_else(|_| "etcd".into());
    let client = free_addr().await;
    let peer = free_addr().await;
    let data = scratch(&format!("{name}-etcd"));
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
        .stderr(Stdio::null())
        .spawn()
        .unwrap_or_else(|e| panic!("{binary} did not start; these tests run a real etcd: {e}"));
    let etcd = Etcd {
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
        assert!(Instant::now() < deadline, "etcd at {client} never answered");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

struct Answer {
    status: u16,
    body: serde_json::Value,
    text: String,
    /// 「[Fable 5.2] Its WWW-Authenticate, when it carries one.」
    told: String,
    /// 「[Fable 5.2] Where it sends the browser on to, when it does.」
    sent: String,
}

async fn ask(
    to: SocketAddr,
    host: &str,
    method: &str,
    path: &str,
    authorization: &str,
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
        .header("host", host);
    if !authorization.is_empty() {
        req = req.header("authorization", authorization);
    }
    let resp = sender
        .send_request(req.body(Full::new(Bytes::from(body.to_string()))).unwrap())
        .await
        .map_err(|e| e.to_string())?;
    let status = resp.status().as_u16();
    let told = resp
        .headers()
        .get("www-authenticate")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .to_string();
    let sent = resp
        .headers()
        .get("location")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .to_string();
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
        told,
        sent,
    })
}

fn did(key: &Keypair) -> String {
    laye_peer::did_of(key).unwrap()
}

fn encoded(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn form(pairs: &[(&str, &str)]) -> String {
    pairs
        .iter()
        .map(|(k, v)| format!("{}={}", encoded(k), encoded(v)))
        .collect::<Vec<_>>()
        .join("&")
}

fn hex_sha256(s: &str) -> String {
    Sha256::digest(s.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn basic() -> String {
    format!(
        "Basic {}",
        B64.encode(format!("{}:{}", encoded(CLIENT), encoded(SECRET)))
    )
}

struct At {
    laye: SocketAddr,
    node: Keypair,
    /// 「[Opus 5.6] What vouches for an account: the provider ceremony's key.」
    signer: Keypair,
}

/// A laye on this etcd that issues for one connector, ROOT's, whose tokens
/// are for the node.
async fn laye(name: &str, store: &Etcd, roots: Vec<String>) -> At {
    // 「[Fable 5.2] The node behind this laye never answers.」
    laye_in_front_of(name, store, roots, free_addr().await).await
}

/// 「[Fable 5.2] The same, in front of the node at `qntx`.」
async fn laye_in_front_of(name: &str, store: &Etcd, roots: Vec<String>, qntx: SocketAddr) -> At {
    let node = laye_me::fresh();
    let signer = laye_me::fresh();
    let dir = scratch(name);
    let (front, _run) = laye_front::start(
        Config {
            listen: "127.0.0.1:0".parse().unwrap(),
            qntx: format!("http://{qntx}"),
            qntx_did: did(&node),
            public_origins: vec![AT_RP.into(), NODE_AT.into()],
            held_at: dir.join("held.jsonl"),
            root_identities: roots,
            binding_signers: vec![hex(&public(&signer))],
            issuer: AT_RP.into(),
            nodes: vec![Node {
                did: did(&node),
                back: format!("{NODE_AT}/auth/elsewhere/back"),
            }],
            invitations_at: dir.join("invitations.jsonl"),
            ceremony_at: NODE_AT.into(),
            names: Some(NamesAt {
                etcd: store.at.clone(),
                admitters: Vec::new(),
                etcd_user: None,
                etcd_password_file: None,
            }),
            passkeys: Some(PasskeysAt {
                rp_id: RP.into(),
                origins: vec![AT_RP.into()],
            }),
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
    let client = serde_json::json!({
        "did": CLIENT,
        "label": "CLAUDEAI",
        "back": BACK,
        "secret": hex_sha256(SECRET),
        "root": true,
        "namespaces": [],
        "node": did(&node),
        "resource": NODE_AT,
    });
    let etcd_at: SocketAddr = store.at.trim_start_matches("http://").parse().unwrap();
    let put = serde_json::json!({
        "key": B64.encode(format!("/oauth/clients/{CLIENT}")),
        "value": B64.encode(client.to_string()),
    });
    let kept = ask(
        etcd_at,
        "127.0.0.1",
        "POST",
        "/v3/kv/put",
        "",
        &put.to_string(),
    )
    .await
    .unwrap();
    assert_eq!(kept.status, 200, "{}", kept.text);
    At {
        laye: front.addr,
        node,
        signer,
    }
}

fn journey() -> String {
    journey_as(CLIENT)
}

fn journey_as(client: &str) -> String {
    journey_for(client, &format!("{NODE_AT}/mcp"))
}

/// 「[Fable 5.2] The journey of a connector added by the address `resource`.」
fn journey_for(client: &str, resource: &str) -> String {
    let challenge = B64URL.encode(Sha256::digest(VERIFIER.as_bytes()));
    form(&[
        ("response_type", "code"),
        ("client_id", client),
        ("redirect_uri", BACK),
        ("code_challenge", &challenge),
        ("code_challenge_method", "S256"),
        ("state", "the-connector-s-state"),
        ("resource", resource),
    ])
}

/// A person signs in on laye's screen for the connector: the code it is sent
/// back with, or laye's refusal.
async fn signed_in(at: &At, person: &Keypair) -> Result<String, Answer> {
    signed_in_as(at, person, CLIENT).await
}

async fn signed_in_as(at: &At, person: &Keypair, client: &str) -> Result<String, Answer> {
    let challenge = ask(at.laye, RP, "GET", "/laye/challenge", "", "")
        .await
        .unwrap();
    let challenge = challenge.body["challenge"].as_str().unwrap().to_string();
    let login = serde_json::json!({
        "did": did(person),
        "signature": B64URL.encode(person.sign(challenge.as_bytes()).unwrap()),
        "challenge": challenge,
        "bindings": [],
        "authorize": journey_as(client),
    });
    let answer = ask(at.laye, RP, "POST", "/laye/login", "", &login.to_string())
        .await
        .unwrap();
    if answer.status != 200 {
        return Err(answer);
    }
    let redirect = answer.body["redirect"].as_str().unwrap().to_string();
    assert!(redirect.starts_with(&format!("{BACK}?code=")), "{redirect}");
    assert!(
        redirect.ends_with("&state=the-connector-s-state"),
        "{redirect}"
    );
    let code = redirect
        .split_once("code=")
        .unwrap()
        .1
        .split('&')
        .next()
        .unwrap()
        .to_string();
    Ok(code)
}

async fn token(at: &At, asked: &[(&str, &str)]) -> Answer {
    ask(at.laye, RP, "POST", "/auth/token", &basic(), &form(asked))
        .await
        .unwrap()
}

async fn by_code(at: &At, code: &str) -> Answer {
    token(
        at,
        &[
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", BACK),
            ("code_verifier", VERIFIER),
            ("resource", &format!("{NODE_AT}/mcp")),
        ],
    )
    .await
}

async fn by_refresh(at: &At, refresh: &str) -> Answer {
    token(
        at,
        &[
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh),
            ("resource", &format!("{NODE_AT}/mcp")),
        ],
    )
    .await
}

/// The node asks laye who a token is, signing as itself.
async fn introspected(at: &At, token: &str) -> Answer {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let assertion = laye_front::jwt::sign(
        &at.node,
        &laye_front::jwt::Claims {
            iss: did(&at.node),
            sub: did(&at.node),
            aud: vec![format!("{AT_RP}/auth/token")],
            exp: now + 60,
            iat: now,
            jti: laye_front::jwt::fresh_jti(),
            label: String::new(),
            ..Default::default()
        },
    )
    .unwrap();
    let asked = form(&[
        ("token", token),
        ("client_id", &did(&at.node)),
        (
            "client_assertion_type",
            "urn:ietf:params:oauth:client-assertion-type:jwt-bearer",
        ),
        ("client_assertion", &assertion),
    ]);
    ask(at.laye, RP, "POST", "/auth/introspect", "", &asked)
        .await
        .unwrap()
}

#[tokio::test]
async fn a_connector_signs_a_person_in_at_laye_and_the_node_asks_laye_who_its_token_is() {
    let store = etcd("signs-in").await;
    let root = laye_me::fresh();
    let at = laye("signs-in", &store, vec![did(&root)]).await;

    let page = ask(
        at.laye,
        RP,
        "GET",
        &format!("/auth/authorize?{}", journey()),
        "",
        "",
    )
    .await
    .unwrap();
    assert_eq!(page.status, 302, "{}", page.text);
    assert_eq!(page.sent, format!("{AT_RP}/signin?{}", journey()));

    let code = signed_in(&at, &root)
        .await
        .unwrap_or_else(|a| panic!("{}", a.text));
    let given = by_code(&at, &code).await;
    assert_eq!(given.status, 200, "{}", given.text);
    let access = given.body["access_token"].as_str().unwrap().to_string();
    assert!(access.starts_with("qntx_"), "{access}");
    assert!(
        given.body["refresh_token"].as_str().is_some(),
        "{}",
        given.text
    );

    let who = introspected(&at, &access).await;
    assert_eq!(who.status, 200, "{}", who.text);
    assert_eq!(who.body["active"], true, "{}", who.text);
    assert_eq!(who.body["sub"], did(&root));
    assert_eq!(who.body["level"], "ROOT");
    assert_eq!(who.body["client_id"], CLIENT);
    assert_eq!(who.body["label"], "CLAUDEAI");
    assert_eq!(who.body["iss"], AT_RP);
    assert!(
        who.body["did"]
            .as_str()
            .unwrap()
            .starts_with("did:key:z6Mk"),
        "{}",
        who.text
    );

    // A code is spent once.
    assert_eq!(by_code(&at, &code).await.status, 400);
}

#[tokio::test]
async fn a_refresh_writes_the_next_and_spends_the_one_presented_together() {
    let store = etcd("refresh").await;
    let root = laye_me::fresh();
    let at = laye("refresh", &store, vec![did(&root)]).await;
    let code = signed_in(&at, &root)
        .await
        .unwrap_or_else(|a| panic!("{}", a.text));
    let first = by_code(&at, &code).await;
    let r1 = first.body["refresh_token"].as_str().unwrap().to_string();

    let second = by_refresh(&at, &r1).await;
    assert_eq!(second.status, 200, "{}", second.text);
    let r2 = second.body["refresh_token"].as_str().unwrap().to_string();
    let a2 = second.body["access_token"].as_str().unwrap().to_string();
    assert_ne!(r1, r2);
    assert_eq!(introspected(&at, &a2).await.body["active"], true);

    let third = by_refresh(&at, &r2).await;
    assert_eq!(third.status, 200, "{}", third.text);
    let r3 = third.body["refresh_token"].as_str().unwrap().to_string();
    let a3 = third.body["access_token"].as_str().unwrap().to_string();

    // "A refresh token presented twice is still treated as stolen, as qq does now."
    let stolen = by_refresh(&at, &r1).await;
    assert_eq!(stolen.status, 400, "{}", stolen.text);
    assert_eq!(stolen.body["error"], "invalid_grant");
    assert_eq!(introspected(&at, &a3).await.body["active"], false);
    let after = by_refresh(&at, &r3).await;
    assert_eq!(after.status, 400, "{}", after.text);
    assert_eq!(after.body["error"], "invalid_grant");
}

#[tokio::test]
async fn a_connector_presenting_another_secret_is_refused() {
    let store = etcd("secret").await;
    let root = laye_me::fresh();
    let at = laye("secret", &store, vec![did(&root)]).await;
    let code = signed_in(&at, &root)
        .await
        .unwrap_or_else(|a| panic!("{}", a.text));
    let wrong = format!(
        "Basic {}",
        B64.encode(format!("{}:qntx_another", encoded(CLIENT)))
    );
    let asked = form(&[
        ("grant_type", "authorization_code"),
        ("code", &code),
        ("redirect_uri", BACK),
        ("code_verifier", VERIFIER),
    ]);
    let refused = ask(at.laye, RP, "POST", "/auth/token", &wrong, &asked)
        .await
        .unwrap();
    assert_eq!(refused.status, 401, "{}", refused.text);
    assert_eq!(refused.body["error"], "invalid_client");
}

#[tokio::test]
async fn roots_client_is_sent_no_code_for_somebody_who_is_not_root() {
    let store = etcd("not-root").await;
    let root = laye_me::fresh();
    let stranger = laye_me::fresh();
    let at = laye("not-root", &store, vec![did(&root)]).await;
    let refused = signed_in(&at, &stranger).await.err().unwrap();
    assert_eq!(refused.status, 403, "{}", refused.text);
}

#[tokio::test]
async fn a_refresh_token_laye_did_not_issue_goes_on_to_the_node() {
    let store = etcd("not-layes").await;
    let root = laye_me::fresh();
    let at = laye("not-layes", &store, vec![did(&root)]).await;
    // The node behind this laye never answers.
    let handed = by_refresh(&at, "ory_rt_one-the-node-issued").await;
    assert_eq!(handed.status, 503, "{}", handed.text);
    assert!(
        handed.text.contains("QNTX did not answer"),
        "{}",
        handed.text
    );
}

/// 「[Fable 5.2] A connector kept in etcd, as laye keeps one.」
async fn kept(store: &Etcd, id: &str, client: &serde_json::Value) {
    let etcd_at: SocketAddr = store.at.trim_start_matches("http://").parse().unwrap();
    let put = serde_json::json!({
        "key": B64.encode(format!("/oauth/clients/{id}")),
        "value": B64.encode(client.to_string()),
    });
    let kept = ask(
        etcd_at,
        "127.0.0.1",
        "POST",
        "/v3/kv/put",
        "",
        &put.to_string(),
    )
    .await
    .unwrap();
    assert_eq!(kept.status, 200, "{}", kept.text);
}

/// 「[Fable 5.2] What a connector with no secret asks the token endpoint: its id in the」
/// 「[Fable 5.2] form, and no Authorization.」
async fn with_no_secret(at: &At, asked: &[(&str, &str)]) -> Answer {
    ask(at.laye, RP, "POST", "/auth/token", "", &form(asked))
        .await
        .unwrap()
}

// "without them needing to do more than getting the MCP connector done"
// "this is not how a person would do or experience it."
#[tokio::test]
async fn claude_arrives_as_itself_and_is_asked_for_no_secret() {
    let store = etcd("arrives").await;
    let root = laye_me::fresh();
    let at = laye("arrives", &store, vec![did(&root)]).await;
    let layes = serde_json::json!({
        "did": LAYES,
        "label": "laye",
        "back": BACK,
        "secret": hex_sha256(SECRET),
        "namespaces": ["laye"],
        "node": did(&at.node),
        "resource": NODE_AT,
    });
    kept(&store, LAYES, &layes).await;
    let mut arrives = layes.clone();
    arrives["arrives"] = true.into();
    kept(&store, DOCUMENT, &arrives).await;

    let published = ask(
        at.laye,
        RP,
        "GET",
        "/.well-known/oauth-authorization-server",
        "",
        "",
    )
    .await
    .unwrap();
    assert_eq!(
        published.body["client_id_metadata_document_supported"], true,
        "{}",
        published.text
    );
    assert!(
        published.body["token_endpoint_auth_methods_supported"]
            .as_array()
            .unwrap()
            .contains(&"none".into()),
        "{}",
        published.text
    );

    let page = ask(
        at.laye,
        RP,
        "GET",
        &format!("/auth/authorize?{}", journey_as(DOCUMENT)),
        "",
        "",
    )
    .await
    .unwrap();
    assert_eq!(page.status, 302, "{}", page.text);

    let code = signed_in_as(&at, &root, DOCUMENT)
        .await
        .unwrap_or_else(|a| panic!("{}", a.text));
    let resource = format!("{NODE_AT}/mcp/laye");
    let given = with_no_secret(
        &at,
        &[
            ("grant_type", "authorization_code"),
            ("client_id", DOCUMENT),
            ("code", &code),
            ("redirect_uri", BACK),
            ("code_verifier", VERIFIER),
            ("resource", &resource),
        ],
    )
    .await;
    assert_eq!(given.status, 200, "{}", given.text);
    let access = given.body["access_token"].as_str().unwrap().to_string();
    let refresh = given.body["refresh_token"].as_str().unwrap().to_string();

    // 「[Fable 5.2] The node is told the client it minted, and what that client holds.」
    let who = introspected(&at, &access).await;
    assert_eq!(who.body["active"], true, "{}", who.text);
    assert_eq!(who.body["client_id"], LAYES);
    assert_eq!(who.body["label"], "laye");
    assert_eq!(who.body["namespaces"], serde_json::json!(["laye"]));
    assert_eq!(who.body["sub"], did(&root));

    let next = with_no_secret(
        &at,
        &[
            ("grant_type", "refresh_token"),
            ("client_id", DOCUMENT),
            ("refresh_token", &refresh),
        ],
    )
    .await;
    assert_eq!(next.status, 200, "{}", next.text);

    // 「[Fable 5.2] The verifier is what a code is held to.」
    let code = signed_in_as(&at, &root, DOCUMENT)
        .await
        .unwrap_or_else(|a| panic!("{}", a.text));
    let another = with_no_secret(
        &at,
        &[
            ("grant_type", "authorization_code"),
            ("client_id", DOCUMENT),
            ("code", &code),
            ("redirect_uri", BACK),
            (
                "code_verifier",
                "a-verifier-somebody-else-made-up-0123456789",
            ),
        ],
    )
    .await;
    assert_eq!(another.status, 400, "{}", another.text);
    assert_eq!(another.body["error"], "invalid_grant");

    // 「[Fable 5.2] By the id the node minted it under, it is still asked for its secret.」
    let code = signed_in_as(&at, &root, LAYES)
        .await
        .unwrap_or_else(|a| panic!("{}", a.text));
    let unsecret = with_no_secret(
        &at,
        &[
            ("grant_type", "authorization_code"),
            ("client_id", LAYES),
            ("code", &code),
            ("redirect_uri", BACK),
            ("code_verifier", VERIFIER),
        ],
    )
    .await;
    assert_eq!(unsecret.status, 401, "{}", unsecret.text);
    assert_eq!(unsecret.body["error"], "invalid_client");
}

// Claude "can instead present a second metadata document, whose URL ends in
// `/confidential_client`, and authenticate with a signed client assertion"
// 「[Fable 5.2] (claude.com/docs/connectors/building/authentication).」
#[tokio::test]
async fn claude_arriving_as_the_one_that_signs_is_held_to_the_verifier_too() {
    let store = etcd("signs").await;
    let root = laye_me::fresh();
    let at = laye("signs", &store, vec![did(&root)]).await;
    // 「[Fable 5.2] The client it is at the node is kept too: the node is told its label」
    // 「[Fable 5.2] and its namespace from that one.」
    let layes = serde_json::json!({
        "did": LAYES,
        "label": "laye",
        "back": BACK,
        "secret": hex_sha256(SECRET),
        "namespaces": ["laye"],
        "node": did(&at.node),
        "resource": NODE_AT,
    });
    kept(&store, LAYES, &layes).await;
    let mut arrives = layes.clone();
    arrives["arrives"] = true.into();
    kept(&store, SIGNING, &arrives).await;
    // 「[Fable 5.2] Its assertion names it and nothing else in the request does.」
    let assertion = format!(
        "{}.{}.{}",
        B64URL.encode(r#"{"alg":"ES256","typ":"JWT"}"#),
        B64URL.encode(serde_json::json!({ "iss": SIGNING, "sub": SIGNING }).to_string()),
        B64URL.encode("a-signature-laye-does-not-read"),
    );
    let asserted = [
        (
            "client_assertion_type",
            "urn:ietf:params:oauth:client-assertion-type:jwt-bearer",
        ),
        ("client_assertion", assertion.as_str()),
    ];

    let code = signed_in_as(&at, &root, SIGNING)
        .await
        .unwrap_or_else(|a| panic!("{}", a.text));
    let mut asked = vec![
        ("grant_type", "authorization_code"),
        ("code", code.as_str()),
        ("redirect_uri", BACK),
        ("code_verifier", VERIFIER),
    ];
    asked.extend(asserted);
    let given = with_no_secret(&at, &asked).await;
    assert_eq!(given.status, 200, "{}", given.text);
    let access = given.body["access_token"].as_str().unwrap().to_string();
    let who = introspected(&at, &access).await;
    assert_eq!(who.body["active"], true, "{}", who.text);
    assert_eq!(who.body["client_id"], LAYES);
    assert_eq!(who.body["label"], "laye");

    let code = signed_in_as(&at, &root, SIGNING)
        .await
        .unwrap_or_else(|a| panic!("{}", a.text));
    let mut asked = vec![
        ("grant_type", "authorization_code"),
        ("code", code.as_str()),
        ("redirect_uri", BACK),
        (
            "code_verifier",
            "a-verifier-somebody-else-made-up-0123456789",
        ),
    ];
    asked.extend(asserted);
    let another = with_no_secret(&at, &asked).await;
    assert_eq!(another.status, 400, "{}", another.text);
    assert_eq!(another.body["error"], "invalid_grant");
}

// 「[Fable 5.2] QNTX server/auth/auth.go: a token through a client the node holds no record」
// 「[Fable 5.2] of is admitted as the person. So one that arrives stands for a client that」
// 「[Fable 5.2] is kept by its did, and without it the node is told the token is nobody's.」
#[tokio::test]
async fn one_that_arrives_for_a_client_laye_does_not_keep_is_nobodys_to_the_node() {
    let store = etcd("unkept").await;
    let root = laye_me::fresh();
    let at = laye("unkept", &store, vec![did(&root)]).await;
    kept(
        &store,
        DOCUMENT,
        &serde_json::json!({
            "did": LAYES,
            "label": "laye",
            "back": BACK,
            "secret": "",
            "arrives": true,
            "namespaces": ["laye"],
            "node": did(&at.node),
            "resource": NODE_AT,
        }),
    )
    .await;
    let code = signed_in_as(&at, &root, DOCUMENT)
        .await
        .unwrap_or_else(|a| panic!("{}", a.text));
    let given = with_no_secret(
        &at,
        &[
            ("grant_type", "authorization_code"),
            ("client_id", DOCUMENT),
            ("code", &code),
            ("redirect_uri", BACK),
            ("code_verifier", VERIFIER),
        ],
    )
    .await;
    assert_eq!(given.status, 200, "{}", given.text);
    let access = given.body["access_token"].as_str().unwrap().to_string();
    let who = introspected(&at, &access).await;
    assert_eq!(who.status, 200, "{}", who.text);
    assert_eq!(who.body["active"], false, "{}", who.text);
}

#[tokio::test]
async fn roots_client_never_arrives_without_its_secret() {
    let store = etcd("root-arrives").await;
    let root = laye_me::fresh();
    let at = laye("root-arrives", &store, vec![did(&root)]).await;
    kept(
        &store,
        DOCUMENT,
        &serde_json::json!({
            "did": CLIENT,
            "label": "CLAUDEAI",
            "back": BACK,
            "secret": hex_sha256(SECRET),
            "root": true,
            "arrives": true,
            "namespaces": [],
            "node": did(&at.node),
            "resource": NODE_AT,
        }),
    )
    .await;
    let page = ask(
        at.laye,
        RP,
        "GET",
        &format!("/auth/authorize?{}", journey_as(DOCUMENT)),
        "",
        "",
    )
    .await
    .unwrap();
    assert_eq!(page.status, 400, "{}", page.text);
    assert_eq!(page.body["error"], "invalid_client");
}

/// 「[Fable 5.2] What the node says of where it is, to a connector it does not know yet.」
const THE_NODES_OWN: &str =
    "Bearer resource_metadata=\"https://api.q.example/.well-known/oauth-protected-resource\"";

/// 「[Fable 5.2] A node that asks every caller who it is, and says where the node is, as」
/// 「[Fable 5.2] QNTX answers an unsigned connector.」
async fn a_node_asking_who() -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            tokio::spawn(async move {
                let service =
                    hyper::service::service_fn(|_req: Request<hyper::body::Incoming>| async {
                        Ok::<_, std::convert::Infallible>(
                            hyper::Response::builder()
                                .status(401)
                                .header("www-authenticate", THE_NODES_OWN)
                                .body(Full::new(Bytes::from(r#"{"error":"no session"}"#)))
                                .unwrap(),
                        )
                    });
                if let Err(e) = hyper::server::conn::http1::Builder::new()
                    .serve_connection(TokioIo::new(stream), service)
                    .await
                {
                    eprintln!("the node in this test ended a connection: {e}");
                }
            });
        }
    });
    addr
}

// "laye owns identity, laye owns login, laye owns A2A"
#[tokio::test]
async fn a_connector_added_at_layes_own_name_is_told_of_that_address_and_signs_in_for_it() {
    let store = etcd("own-name").await;
    let root = laye_me::fresh();
    let at = laye_in_front_of(
        "own-name",
        &store,
        vec![did(&root)],
        a_node_asking_who().await,
    )
    .await;
    let added_by = format!("{AT_RP}/mcp/laye");

    // 「[Fable 5.2] The node's 401 comes back through laye, naming the address it was added by.」
    let unsigned = ask(at.laye, RP, "POST", "/mcp/laye", "", "{}")
        .await
        .unwrap();
    assert_eq!(unsigned.status, 401, "{}", unsigned.text);
    assert_eq!(
        unsigned.told,
        format!(
            "Bearer resource_metadata=\"{AT_RP}/.well-known/oauth-protected-resource/mcp/laye\""
        ),
    );
    let document = ask(
        at.laye,
        RP,
        "GET",
        "/.well-known/oauth-protected-resource/mcp/laye",
        "",
        "",
    )
    .await
    .unwrap();
    assert_eq!(document.status, 200, "{}", document.text);
    assert_eq!(document.body["resource"], added_by.as_str());
    assert_eq!(
        document.body["authorization_servers"],
        serde_json::json!([AT_RP])
    );

    // 「[Fable 5.2] At the node's own name the node's answer stands as it came.」
    let at_the_node = ask(at.laye, "api.q.example", "POST", "/mcp/laye", "", "{}")
        .await
        .unwrap();
    assert_eq!(at_the_node.status, 401, "{}", at_the_node.text);
    assert_eq!(at_the_node.told, THE_NODES_OWN);

    // 「[Fable 5.2] laye signs it in for that address.」
    let page = ask(
        at.laye,
        RP,
        "GET",
        &format!("/auth/authorize?{}", journey_for(CLIENT, &added_by)),
        "",
        "",
    )
    .await
    .unwrap();
    assert_eq!(page.status, 302, "{}", page.text);
    let code = signed_in(&at, &root)
        .await
        .unwrap_or_else(|a| panic!("{}", a.text));
    let given = token(
        &at,
        &[
            ("grant_type", "authorization_code"),
            ("code", &code),
            ("redirect_uri", BACK),
            ("code_verifier", VERIFIER),
            ("resource", &added_by),
        ],
    )
    .await;
    assert_eq!(given.status, 200, "{}", given.text);

    // 「[Fable 5.2] And for no address that is neither the node's nor laye's.」
    let elsewhere = ask(
        at.laye,
        RP,
        "GET",
        &format!(
            "/auth/authorize?{}",
            journey_for(CLIENT, "https://elsewhere.example/mcp/laye")
        ),
        "",
        "",
    )
    .await
    .unwrap();
    assert_eq!(elsewhere.status, 400, "{}", elsewhere.text);
    assert_eq!(elsewhere.body["error"], "invalid_target");
}

/// 「[Fable 5.2] The id Claude names itself with, and where it is sent back to, as」
/// 「[Fable 5.2] Anthropic publishes them.」
const CLAUDES: &str = "https://claude.ai/oauth/mcp-oauth-client-metadata";
const CLAUDE_IS_SENT_BACK_TO: &str = "https://claude.ai/api/mcp/auth_callback";

// "but, i think i just want to make collected messages into the hands of people, without them needing to do more than getting the MCP connector done"
// "this is what i was trying to make easier in a way."
//
// 「[Fable 5.2] Nobody minted a client and nothing was kept for it. Claude adds laye by」
// 「[Fable 5.2] laye's own name, a person signs in, and laye tells the node who the token」
// 「[Fable 5.2] is: that person, through laye's own connector, in the namespace laye.」
#[tokio::test]
async fn claude_adds_laye_and_nobody_minted_or_kept_anything() {
    let store = etcd("layes-own").await;
    let root = laye_me::fresh();
    let at = laye_in_front_of(
        "layes-own",
        &store,
        vec![did(&root)],
        a_node_asking_who().await,
    )
    .await;
    let added_by = format!("{AT_RP}/mcp/laye");
    let challenge = B64URL.encode(Sha256::digest(VERIFIER.as_bytes()));
    let authorize = form(&[
        ("response_type", "code"),
        ("client_id", CLAUDES),
        ("redirect_uri", CLAUDE_IS_SENT_BACK_TO),
        ("code_challenge", &challenge),
        ("code_challenge_method", "S256"),
        ("state", "claude-s-state"),
        ("resource", &added_by),
    ]);

    let page = ask(
        at.laye,
        RP,
        "GET",
        &format!("/auth/authorize?{authorize}"),
        "",
        "",
    )
    .await
    .unwrap();
    assert_eq!(page.status, 302, "{}", page.text);

    // 「[Fable 5.2] The person signs in on laye's screen, and Claude is sent back with a code.」
    let asked = ask(at.laye, RP, "GET", "/laye/challenge", "", "")
        .await
        .unwrap();
    let asked = asked.body["challenge"].as_str().unwrap().to_string();
    let login = serde_json::json!({
        "did": did(&root),
        "signature": B64URL.encode(root.sign(asked.as_bytes()).unwrap()),
        "challenge": asked,
        "bindings": [],
        "authorize": authorize,
    });
    let sent = ask(at.laye, RP, "POST", "/laye/login", "", &login.to_string())
        .await
        .unwrap();
    assert_eq!(sent.status, 200, "{}", sent.text);
    let redirect = sent.body["redirect"].as_str().unwrap().to_string();
    assert!(
        redirect.starts_with(&format!("{CLAUDE_IS_SENT_BACK_TO}?code=")),
        "{redirect}"
    );
    let code = redirect
        .split_once("code=")
        .unwrap()
        .1
        .split('&')
        .next()
        .unwrap()
        .to_string();

    // 「[Fable 5.2] Claude comes for its token with no secret.」
    let given = with_no_secret(
        &at,
        &[
            ("grant_type", "authorization_code"),
            ("code", &code),
            ("redirect_uri", CLAUDE_IS_SENT_BACK_TO),
            ("code_verifier", VERIFIER),
            ("client_id", CLAUDES),
            ("resource", &added_by),
        ],
    )
    .await;
    assert_eq!(given.status, 200, "{}", given.text);
    let access = given.body["access_token"].as_str().unwrap().to_string();
    let refresh = given.body["refresh_token"].as_str().unwrap().to_string();

    // 「[Fable 5.2] The node asks who it is, and laye says: a connector laye keeps itself.」
    let who = introspected(&at, &access).await;
    assert_eq!(who.status, 200, "{}", who.text);
    assert_eq!(who.body["active"], true, "{}", who.text);
    assert_eq!(who.body["sub"], did(&root).as_str());
    assert_eq!(who.body["label"], "laye");
    assert_eq!(who.body["namespaces"], serde_json::json!(["laye"]));
    assert_eq!(who.body["connector"], true, "{}", who.text);
    assert_eq!(
        who.body["instructions"],
        "Laye is your ambassador who manages everything Ground Institute related to you."
    );
    let its_id = who.body["client_id"].as_str().unwrap().to_string();
    assert!(its_id.starts_with("did:key:z"), "{its_id}");
    assert_ne!(its_id, CLAUDES);

    // 「[Fable 5.2] It refreshes as itself.」
    let next = with_no_secret(
        &at,
        &[
            ("grant_type", "refresh_token"),
            ("refresh_token", &refresh),
            ("client_id", CLAUDES),
            ("resource", &added_by),
        ],
    )
    .await;
    assert_eq!(next.status, 200, "{}", next.text);

    // 「[Fable 5.2] Whoever names its own id is it too, and is asked for no secret.」
    let by_its_id = ask(
        at.laye,
        RP,
        "GET",
        &format!(
            "/auth/authorize?{}",
            authorize.replace(&encoded(CLAUDES), &encoded(&its_id))
        ),
        "",
        "",
    )
    .await
    .unwrap();
    assert_eq!(by_its_id.status, 302, "{}", by_its_id.text);

    // 「[Fable 5.2] It is sent back to Claude and nowhere else.」
    let elsewhere = ask(
        at.laye,
        RP,
        "GET",
        &format!(
            "/auth/authorize?{}",
            authorize.replace(&encoded(CLAUDE_IS_SENT_BACK_TO), &encoded(BACK))
        ),
        "",
        "",
    )
    .await
    .unwrap();
    assert_eq!(elsewhere.status, 400, "{}", elsewhere.text);

    // 「[Fable 5.2] A connector kept for a node that minted it is said as it was.」
    let code = signed_in(&at, &root)
        .await
        .unwrap_or_else(|a| panic!("{}", a.text));
    let minted = by_code(&at, &code).await;
    assert_eq!(minted.status, 200, "{}", minted.text);
    let minted = introspected(&at, minted.body["access_token"].as_str().unwrap()).await;
    assert_eq!(minted.body["active"], true, "{}", minted.text);
    assert!(minted.body.get("connector").is_none(), "{}", minted.text);
}

/// 「[Fable 5.2] Written into the test's etcd as laye keeps it.」
async fn put(store: &Etcd, key: &str, value: &str) {
    let etcd_at: SocketAddr = store.at.trim_start_matches("http://").parse().unwrap();
    let put = serde_json::json!({ "key": B64.encode(key), "value": B64.encode(value) });
    let kept = ask(
        etcd_at,
        "127.0.0.1",
        "POST",
        "/v3/kv/put",
        "",
        &put.to_string(),
    )
    .await
    .unwrap();
    assert_eq!(kept.status, 200, "{}", kept.text);
}

// "and green when it knows its connected"
// "The page does not turn green yet; nothing tells it a connector is there."
// "lame"
//
// 「[Fable 5.2] The sign-in screen is handed the hash of the code Claude is sent back with.」
// 「[Fable 5.2] laye's page asks by it: not connected while the code waits, connected and as」
// 「[Fable 5.2] whom once Claude came for its token.」
#[tokio::test]
async fn layes_page_is_told_that_claude_came_and_as_whom_the_person_is_connected() {
    let store = etcd("came").await;
    let root = laye_me::fresh();
    let at = laye_in_front_of(
        "came",
        &store,
        vec![did(&root)],
        a_node_asking_who().await,
    )
    .await;
    let at = &at;
    let added_by = format!("{AT_RP}/mcp/laye");
    let challenge = B64URL.encode(Sha256::digest(VERIFIER.as_bytes()));
    let authorize = form(&[
        ("response_type", "code"),
        ("client_id", CLAUDES),
        ("redirect_uri", CLAUDE_IS_SENT_BACK_TO),
        ("code_challenge", &challenge),
        ("code_challenge_method", "S256"),
        ("state", "claude-s-state"),
        ("resource", &added_by),
    ]);
    let sign_in = || async {
        let asked = ask(at.laye, RP, "GET", "/laye/challenge", "", "")
            .await
            .unwrap();
        let asked = asked.body["challenge"].as_str().unwrap().to_string();
        let login = serde_json::json!({
            "did": did(&root),
            "signature": B64URL.encode(root.sign(asked.as_bytes()).unwrap()),
            "challenge": asked,
            "bindings": [],
            "authorize": authorize,
        });
        let sent = ask(at.laye, RP, "POST", "/laye/login", "", &login.to_string())
            .await
            .unwrap();
        assert_eq!(sent.status, 200, "{}", sent.text);
        let code = sent.body["redirect"]
            .as_str()
            .unwrap()
            .split_once("code=")
            .unwrap()
            .1
            .split('&')
            .next()
            .unwrap()
            .to_string();
        (code, sent.body["sent"].as_str().unwrap().to_string())
    };
    let came = |sent: String| async move {
        ask(
            at.laye,
            RP,
            "GET",
            &format!("/laye/connector/came/{sent}"),
            "",
            "",
        )
        .await
        .unwrap()
    };
    let claude_comes = |code: String| {
        let added_by = added_by.clone();
        async move {
            let given = with_no_secret(
                at,
                &[
                    ("grant_type", "authorization_code"),
                    ("code", &code),
                    ("redirect_uri", CLAUDE_IS_SENT_BACK_TO),
                    ("code_verifier", VERIFIER),
                    ("client_id", CLAUDES),
                    ("resource", &added_by),
                ],
            )
            .await;
            assert_eq!(given.status, 200, "{}", given.text);
        }
    };

    // 「[Fable 5.2] What the screen is handed is the code's hash, and it is no code.」
    let (code, sent) = sign_in().await;
    assert_eq!(sent, hex_sha256(&code));
    let waits = came(sent.clone()).await;
    assert_eq!(waits.status, 200, "{}", waits.text);
    assert_eq!(waits.body, serde_json::json!({ "connected": false }));

    // 「[Fable 5.2] Claude comes for its token. The person has said no name at laye, so」
    // 「[Fable 5.2] they are connected as what signed in.」
    claude_comes(code).await;
    let connected = came(sent.clone()).await;
    assert_eq!(connected.status, 200, "{}", connected.text);
    assert_eq!(
        connected.body,
        serde_json::json!({ "connected": true, "as": did(&root), "connector": "laye" })
    );

    // 「[Fable 5.2] A person laye keeps a name for is connected as that name.」
    put(&store, &format!("/routes/{}", did(&root)), "u-1").await;
    put(
        &store,
        "/users/u-1",
        &serde_json::json!({
            "id": "u-1",
            "name": "alice",
            "keys": [{ "did": did(&root), "origin": "BROWSER" }],
            "accounts": [],
            "by": "the test",
            "at": 0,
        })
        .to_string(),
    )
    .await;
    let named = came(sent).await;
    assert_eq!(named.body["as"], "alice", "{}", named.text);

    // 「[Fable 5.2] The code itself asks about nothing, and neither does anything else.」
    let (code, _) = sign_in().await;
    for nothing in [
        code.as_str(),
        &hex_sha256("a code laye never sent"),
        "not-a-hash",
    ] {
        let none = came(nothing.to_string()).await;
        assert_eq!(none.status, 404, "{nothing}: {}", none.text);
        assert_eq!(
            none.body["error_description"],
            "laye sent no code by this, or the connector it was sent to did not come for its token in time",
            "{nothing}"
        );
    }
}

fn public(key: &Keypair) -> [u8; 32] {
    key.public().try_into_ed25519().unwrap().to_bytes()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// 「[Opus 5.6] What Claude asks when a person adds it by `added_by`.」
fn claudes_journey(added_by: &str) -> String {
    let challenge = B64URL.encode(Sha256::digest(VERIFIER.as_bytes()));
    form(&[
        ("response_type", "code"),
        ("client_id", CLAUDES),
        ("redirect_uri", CLAUDE_IS_SENT_BACK_TO),
        ("code_challenge", &challenge),
        ("code_challenge_method", "S256"),
        ("state", "claude-s-state"),
        ("resource", added_by),
    ])
}

/// 「[Opus 5.6] A person signs in on laye's screen for Claude, added by `added_by`: the token Claude comes away with, or laye's refusal.」
async fn claude_added(
    at: &At,
    added_by: &str,
    person: &Keypair,
    bindings: serde_json::Value,
    invite: Option<&str>,
) -> Result<Answer, Answer> {
    let journey = claudes_journey(added_by);
    let page = ask(at.laye, RP, "GET", &format!("/auth/authorize?{journey}"), "", "")
        .await
        .unwrap();
    assert_eq!(page.status, 302, "{}", page.text);
    let asked = ask(at.laye, RP, "GET", "/laye/challenge", "", "")
        .await
        .unwrap();
    let asked = asked.body["challenge"].as_str().unwrap().to_string();
    let login = serde_json::json!({
        "did": did(person),
        "signature": B64URL.encode(person.sign(asked.as_bytes()).unwrap()),
        "challenge": asked,
        "bindings": bindings,
        "authorize": journey,
        "invite": invite,
    });
    let sent = ask(at.laye, RP, "POST", "/laye/login", "", &login.to_string())
        .await
        .unwrap();
    if sent.status != 200 {
        return Err(sent);
    }
    let redirect = sent.body["redirect"].as_str().unwrap().to_string();
    let code = redirect.split_once("code=").unwrap().1.split('&').next().unwrap().to_string();
    let given = with_no_secret(
        at,
        &[
            ("grant_type", "authorization_code"),
            ("code", &code),
            ("redirect_uri", CLAUDE_IS_SENT_BACK_TO),
            ("code_verifier", VERIFIER),
            ("client_id", CLAUDES),
            ("resource", added_by),
        ],
    )
    .await;
    assert_eq!(given.status, 200, "{}", given.text);
    Ok(given)
}

/// 「[Opus 5.6] Who the node is told a token is.」
async fn told_of(at: &At, given: &Answer) -> Answer {
    let who = introspected(at, given.body["access_token"].as_str().unwrap()).await;
    assert_eq!(who.body["active"], true, "{}", who.text);
    who
}

// "what if root had its own, that is not like the one that you would get if you would be invited as a normal person"
// "I just want the root MCP connector to be like clearly root."
//
// 「[Opus 5.6] ROOT adds laye by two addresses, and Claude holds two connectors that do not say the same of themselves.」
#[tokio::test]
async fn root_has_a_connector_of_its_own_beside_the_one_anybody_adds() {
    let store = etcd("roots-own").await;
    let root = laye_me::fresh();
    let node = a_node_asking_who().await;
    let at = laye_in_front_of("roots-own", &store, vec![did(&root)], node).await;
    let anybodys = format!("{AT_RP}/mcp/laye");
    let roots = format!("{AT_RP}/mcp/laye/root");

    let unsigned = ask(at.laye, RP, "POST", "/mcp/laye/root", "", "{}")
        .await
        .unwrap();
    assert_eq!(
        unsigned.told,
        format!("Bearer resource_metadata=\"{AT_RP}/.well-known/oauth-protected-resource/mcp/laye/root\""),
    );
    let document = ask(at.laye, RP, "GET", "/.well-known/oauth-protected-resource/mcp/laye/root", "", "")
        .await
        .unwrap();
    assert_eq!(document.status, 200, "{}", document.text);
    assert_eq!(document.body["resource"], roots.as_str());

    let none = serde_json::json!([]);
    let given = claude_added(&at, &roots, &root, none.clone(), None)
        .await
        .unwrap_or_else(|a| panic!("{}", a.text));
    let who = told_of(&at, &given).await;
    assert_eq!(who.body["label"], "laye-root");
    assert_eq!(who.body["level"], "ROOT");
    assert_eq!(who.body["namespaces"], serde_json::json!(["laye"]));
    assert_eq!(who.body["connector"], true, "{}", who.text);

    // 「[Opus 5.6] Refreshed, it is ROOT's still.」
    let next = with_no_secret(
        &at,
        &[
            ("grant_type", "refresh_token"),
            ("refresh_token", given.body["refresh_token"].as_str().unwrap()),
            ("client_id", CLAUDES),
            ("resource", &roots),
        ],
    )
    .await;
    assert_eq!(next.status, 200, "{}", next.text);
    let again = told_of(&at, &next).await;
    assert_eq!(again.body["label"], "laye-root");

    // 「[Opus 5.6] By the address anybody adds, ROOT holds what anybody does.」
    let other = claude_added(&at, &anybodys, &root, none, None)
        .await
        .unwrap_or_else(|a| panic!("{}", a.text));
    let other = told_of(&at, &other).await;
    assert_eq!(other.body["label"], "laye");
    assert_ne!(other.body["client_id"], who.body["client_id"]);
}

// "the one that you would get if you would be invited as a normal person"
#[tokio::test]
async fn somebody_invited_adds_the_one_and_is_refused_at_roots() {
    let store = etcd("invited-adds").await;
    let root = laye_me::fresh();
    let node = a_node_asking_who().await;
    let at = laye_in_front_of("invited-adds", &store, vec![did(&root)], node).await;
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
    let signed = laye_front::jwt::sign(
        &root,
        &laye_front::jwt::Claims {
            iss: did(&root),
            sub: did(&root),
            aud: vec![AT_RP.into()],
            exp: now + 60,
            jti: laye_front::jwt::fresh_jti(),
            ..Default::default()
        },
    )
    .unwrap();
    let made = ask(at.laye, RP, "POST", "/laye/invitations", &format!("Signed {signed}"), r#"{"seats":1}"#)
        .await
        .unwrap();
    assert_eq!(made.status, 200, "{}", made.text);
    let code = made.body["code"].as_str().unwrap().to_string();

    let friend = laye_me::fresh();
    let claim = laye_me::BindingClaim {
        peer_pubkey: public(&friend),
        provider: "google".into(),
        canonical_id: "google:42".into(),
        handle: None,
        issued_at: now,
    };
    let binding = serde_json::json!([laye_me::SignedBinding {
        signature: at.signer.sign(&claim.canonical_bytes()).unwrap(),
        signer_pubkey: public(&at.signer),
        claim,
    }]);

    let given = claude_added(&at, &format!("{AT_RP}/mcp/laye"), &friend, binding.clone(), Some(&code))
        .await
        .unwrap_or_else(|a| panic!("{}", a.text));
    let who = told_of(&at, &given).await;
    assert_eq!(who.body["sub"], "google:42");
    assert_eq!(who.body["level"], "USER");
    assert_eq!(who.body["label"], "laye");

    let refused = claude_added(&at, &format!("{AT_RP}/mcp/laye/root"), &friend, binding, None).await;
    let refused = refused.err().expect("somebody who is not ROOT was given ROOT's connector");
    assert_eq!(refused.status, 403, "{}", refused.text);
    assert_eq!(refused.body["error"], "access_denied");
}
