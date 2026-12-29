#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

// "the network is invite only"
// "and i own the invites"
// "and i can kick anyone off for whatever reason"
// "for inviting someone, the user story already exists in a way"

// QNTX-Web stories/1-root-invites-a-user.feature, at laye.

use std::net::SocketAddr;
use std::time::{SystemTime, UNIX_EPOCH};

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64URL;
use bytes::Bytes;
use http_body_util::{BodyExt, Full};
use hyper::Request;
use hyper_util::rt::TokioIo;
use laye_front::{Config, Node, jwt};
use laye_me::{BindingClaim, SignedBinding};

const ISSUER: &str = "https://laye.example";
const BACK: &str = "https://node.example/auth/elsewhere/back";
const ASSERTION: &str = "urn:ietf:params:oauth:client-assertion-type:jwt-bearer";
const VERIFIER: &str = "a-verifier-only-qntx-holds-and-long-enough-for-pkce";

struct World {
    at: SocketAddr,
    root: laye_me::Keypair,
    node: laye_me::Keypair,
    /// What vouches for an account: the provider ceremony's key.
    signer: laye_me::Keypair,
    /// laye's own key, which signs a person's passkey session.
    laye: laye_me::Keypair,
}

/// A root whose identity is an account, as on q.
const ROOT_ACCOUNT: &str = "google:110106507016968762213";

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

fn did(key: &laye_me::Keypair) -> String {
    laye_peer::did_of(key).unwrap()
}

fn public(key: &laye_me::Keypair) -> [u8; 32] {
    key.public().try_into_ed25519().unwrap().to_bytes()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

async fn world(name: &str) -> World {
    world_holding(name, &[]).await
}

/// 「[Fable 5.2] A laye that holds these invitations from before it started.」
async fn world_holding(name: &str, held: &[serde_json::Value]) -> World {
    let root = laye_me::fresh();
    let node = laye_me::fresh();
    let signer = laye_me::fresh();
    let laye = laye_me::fresh();
    let dir = std::env::temp_dir().join(format!("laye-invites-{name}-{}", std::process::id()));
    if let Err(e) = std::fs::remove_dir_all(&dir) {
        assert_eq!(e.kind(), std::io::ErrorKind::NotFound, "{e}");
    }
    std::fs::create_dir_all(&dir).unwrap();
    let lines: String = held.iter().map(|inv| format!("{inv}\n")).collect();
    std::fs::write(dir.join("invitations.jsonl"), lines).unwrap();
    let (front, run) = laye_front::start(
        Config {
            listen: "127.0.0.1:0".parse().unwrap(),
            qntx: "http://127.0.0.1:9".into(),
            qntx_did: did(&node),
            public_origins: vec![ISSUER.into()],
            held_at: dir.join("held.jsonl"),
            root_identities: vec![did(&root), ROOT_ACCOUNT.into()],
            binding_signers: vec![hex(&public(&signer))],
            issuer: ISSUER.into(),
            nodes: vec![Node {
                did: did(&node),
                back: BACK.into(),
            }],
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
        },
        laye.clone(),
    )
    .await
    .unwrap();
    std::mem::forget(run);
    World {
        at: front.addr,
        root,
        node,
        signer,
        laye,
    }
}

/// The cookie laye's page holds once a person pressed their passkey.
fn session_of(w: &World, person: &str, level: &str) -> String {
    let token = jwt::sign(
        &w.laye,
        &jwt::Claims {
            iss: did(&w.laye),
            sub: person.into(),
            aud: vec!["laye person".into()],
            exp: now() + 600,
            iat: now(),
            jti: jwt::fresh_jti(),
            label: level.into(),
            ..Default::default()
        },
    )
    .unwrap();
    format!("laye_person={token}")
}

/// What laye's page asks of invitations, in the person's passkey session.
async fn in_session(
    w: &World,
    cookie: &str,
    path: &str,
    body: Option<serde_json::Value>,
) -> (u16, serde_json::Value) {
    let stream = tokio::net::TcpStream::connect(w.at).await.unwrap();
    let (mut sender, conn) = hyper::client::conn::http1::handshake(TokioIo::new(stream))
        .await
        .unwrap();
    tokio::spawn(conn);
    let req = Request::builder()
        .method(if body.is_some() { "POST" } else { "GET" })
        .uri(path)
        .header("host", "laye.example")
        .header("content-type", "application/json")
        .header("cookie", cookie)
        .body(Full::new(Bytes::from(
            body.map(|b| b.to_string()).unwrap_or_default(),
        )))
        .unwrap();
    let resp = sender.send_request(req).await.unwrap();
    let status = resp.status().as_u16();
    let said = resp.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&said).unwrap_or_default())
}

async fn ask(
    at: SocketAddr,
    method: &str,
    path: &str,
    auth: Option<String>,
    body: String,
) -> (u16, String) {
    let stream = tokio::net::TcpStream::connect(at).await.unwrap();
    let (mut sender, conn) = hyper::client::conn::http1::handshake(TokioIo::new(stream))
        .await
        .unwrap();
    tokio::spawn(conn);
    let content_type = if body.starts_with('{') {
        "application/json"
    } else {
        "application/x-www-form-urlencoded"
    };
    let mut req = Request::builder()
        .method(method)
        .uri(path)
        .header("host", "laye.example")
        .header("content-type", content_type);
    if let Some(auth) = auth {
        req = req.header("authorization", auth);
    }
    let resp = sender
        .send_request(req.body(Full::new(Bytes::from(body))).unwrap())
        .await
        .unwrap();
    let status = resp.status().as_u16();
    let body = resp.into_body().collect().await.unwrap().to_bytes();
    (status, String::from_utf8_lossy(&body).into_owned())
}

fn encode(s: &str) -> String {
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
        .map(|(k, v)| format!("{k}={}", encode(v)))
        .collect::<Vec<_>>()
        .join("&")
}

/// A key signing as itself, for laye.
fn signed_by(key: &laye_me::Keypair) -> String {
    let token = jwt::sign(
        key,
        &jwt::Claims {
            iss: did(key),
            sub: did(key),
            aud: vec![ISSUER.into()],
            exp: now() + 60,
            jti: jwt::fresh_jti(),
            ..Default::default()
        },
    )
    .unwrap();
    format!("Signed {token}")
}

fn node_asserts(node: &laye_me::Keypair) -> String {
    jwt::sign(
        node,
        &jwt::Claims {
            iss: did(node),
            sub: did(node),
            aud: vec![format!("{ISSUER}/auth/token")],
            exp: now() + 60,
            iat: now(),
            jti: jwt::fresh_jti(),
            ..Default::default()
        },
    )
    .unwrap()
}

/// The friend's browser key, and the provider ceremony vouching that it holds
/// this account.
fn friend_holding(w: &World, provider: &str, account: &str) -> (laye_me::Keypair, SignedBinding) {
    let device = laye_me::fresh();
    let claim = BindingClaim {
        peer_pubkey: public(&device),
        provider: provider.into(),
        canonical_id: account.into(),
        handle: None,
        issued_at: now(),
    };
    let binding = SignedBinding {
        signature: w.signer.sign(&claim.canonical_bytes()).unwrap(),
        signer_pubkey: public(&w.signer),
        claim,
    };
    (device, binding)
}

/// The friend comes through the node to laye's screen and signs in. Some is
/// the token the node is handed, None is laye refusing.
async fn signs_in(w: &World, device: &laye_me::Keypair, binding: &SignedBinding) -> Option<String> {
    signs_in_holding(w, device, binding, None).await.ok()
}

// "invitation link with max x who can claim"
/// 「[Fable 5.2] The friend signs in, their browser holding the code of an invitation link」
/// 「[Fable 5.2] when it was opened by one. Err is what laye refused them with.」
async fn signs_in_holding(
    w: &World,
    device: &laye_me::Keypair,
    binding: &SignedBinding,
    invite: Option<&str>,
) -> Result<String, String> {
    use sha2::Digest;
    let challenge = B64URL.encode(sha2::Sha256::digest(VERIFIER.as_bytes()));
    let authorize = form(&[
        ("client_id", &did(&w.node)),
        ("redirect_uri", BACK),
        ("response_type", "code"),
        ("state", "s"),
        ("code_challenge", &challenge),
        ("code_challenge_method", "S256"),
    ]);
    let (_, issued) = ask(w.at, "GET", "/laye/challenge", None, String::new()).await;
    let issued: serde_json::Value = serde_json::from_str(&issued).unwrap();
    let said = issued["challenge"].as_str().unwrap().to_string();
    let login = serde_json::json!({
        "did": did(device),
        "signature": B64URL.encode(device.sign(said.as_bytes()).unwrap()),
        "challenge": said,
        "bindings": [binding],
        "authorize": authorize,
        "invite": invite,
    });
    let (status, went) = ask(w.at, "POST", "/laye/login", None, login.to_string()).await;
    if status != 200 {
        let refused: serde_json::Value = serde_json::from_str(&went).unwrap();
        return Err(refused["error_description"].as_str().unwrap().to_string());
    }
    let went: serde_json::Value = serde_json::from_str(&went).unwrap();
    let location = went["redirect"].as_str().unwrap();
    let code = location
        .split("code=")
        .nth(1)
        .unwrap()
        .split('&')
        .next()
        .unwrap()
        .to_string();
    let (_, token) = ask(
        w.at,
        "POST",
        "/auth/token",
        None,
        form(&[
            ("grant_type", "authorization_code"),
            ("code", &code),
            ("redirect_uri", BACK),
            ("code_verifier", VERIFIER),
            ("client_id", &did(&w.node)),
            ("client_assertion_type", ASSERTION),
            ("client_assertion", &node_asserts(&w.node)),
        ]),
    )
    .await;
    let token: serde_json::Value = serde_json::from_str(&token).unwrap();
    Ok(token["access_token"].as_str().unwrap().to_string())
}

/// 「[Fable 5.2] The root makes a link that this many may claim. What laye answers, and the」
/// 「[Fable 5.2] code the link carries.」
async fn links(w: &World, seats: u32) -> (serde_json::Value, String) {
    let (status, said) = ask(
        w.at,
        "POST",
        "/laye/invitations",
        Some(signed_by(&w.root)),
        serde_json::json!({ "seats": seats }).to_string(),
    )
    .await;
    assert_eq!(status, 200, "{said}");
    let inv: serde_json::Value = serde_json::from_str(&said).unwrap();
    let code = inv["code"].as_str().unwrap().to_string();
    (inv, code)
}

/// 「[Fable 5.2] The root kicks one who claimed a link.」
async fn kicks(w: &World, id: &str, account: &str) -> u16 {
    let asked = serde_json::json!({ "id": id, "account": account });
    ask(
        w.at,
        "POST",
        "/laye/invitations/withdraw",
        Some(signed_by(&w.root)),
        asked.to_string(),
    )
    .await
    .0
}

/// What laye tells the node a token is.
async fn who_is(w: &World, token: &str) -> serde_json::Value {
    let (_, said) = ask(
        w.at,
        "POST",
        "/auth/introspect",
        None,
        form(&[
            ("token", token),
            ("client_id", &did(&w.node)),
            ("client_assertion_type", ASSERTION),
            ("client_assertion", &node_asserts(&w.node)),
        ]),
    )
    .await;
    serde_json::from_str(&said).unwrap()
}

async fn invite(
    w: &World,
    by: &laye_me::Keypair,
    provider: &str,
    account: &str,
) -> (u16, serde_json::Value) {
    let asked = serde_json::json!({ "accounts": [{ "provider": provider, "account": account }] });
    let (status, said) = ask(
        w.at,
        "POST",
        "/laye/invitations",
        Some(signed_by(by)),
        asked.to_string(),
    )
    .await;
    (status, serde_json::from_str(&said).unwrap_or_default())
}

async fn withdraw(w: &World, id: &str) -> u16 {
    let asked = serde_json::json!({ "id": id });
    ask(
        w.at,
        "POST",
        "/laye/invitations/withdraw",
        Some(signed_by(&w.root)),
        asked.to_string(),
    )
    .await
    .0
}

#[tokio::test(flavor = "multi_thread")]
async fn root_invites_a_friend_and_the_friend_signs_in_with_the_account_root_named() {
    let w = world("invite").await;
    let (status, inv) = invite(&w, &w.root, "github", "github:42").await;
    assert_eq!(status, 200, "{inv}");
    assert_eq!(inv["invited_by"], did(&w.root));

    let (device, binding) = friend_holding(&w, "github", "github:42");
    let token = signs_in(&w, &device, &binding)
        .await
        .expect("the friend was not let in");
    let said = who_is(&w, &token).await;
    assert_eq!(said["active"], true);
    assert_eq!(said["sub"], "github:42");
    assert_eq!(said["level"], "USER", "a friend is a user, not a root");
}

#[tokio::test(flavor = "multi_thread")]
async fn an_account_nobody_invited_is_not_let_in() {
    let w = world("uninvited").await;
    invite(&w, &w.root, "github", "github:42").await;
    let (device, binding) = friend_holding(&w, "github", "github:7");
    assert!(signs_in(&w, &device, &binding).await.is_none());
    let (device, binding) = friend_holding(&w, "google", "github:42");
    assert!(
        signs_in(&w, &device, &binding).await.is_none(),
        "the same name at another provider is somebody else"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn root_cancels_the_invitation_and_the_friend_is_not_let_in() {
    let w = world("cancel").await;
    let (_, inv) = invite(&w, &w.root, "github", "github:42").await;
    assert_eq!(withdraw(&w, inv["id"].as_str().unwrap()).await, 200);
    let (device, binding) = friend_holding(&w, "github", "github:42");
    assert!(signs_in(&w, &device, &binding).await.is_none());
}

#[tokio::test(flavor = "multi_thread")]
async fn root_kicks_a_friend_who_got_in_and_their_token_stops() {
    let w = world("kick").await;
    let (_, inv) = invite(&w, &w.root, "github", "github:42").await;
    let (device, binding) = friend_holding(&w, "github", "github:42");
    let token = signs_in(&w, &device, &binding).await.unwrap();
    assert_eq!(who_is(&w, &token).await["active"], true);

    assert_eq!(withdraw(&w, inv["id"].as_str().unwrap()).await, 200);
    assert_eq!(
        who_is(&w, &token).await["active"],
        false,
        "a kicked friend's token still stands"
    );
    let (device, binding) = friend_holding(&w, "github", "github:42");
    assert!(
        signs_in(&w, &device, &binding).await.is_none(),
        "a kicked friend signed in again"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn only_a_root_invites() {
    let w = world("only-root").await;
    let stranger = laye_me::fresh();
    let (status, _) = invite(&w, &stranger, "github", "github:42").await;
    assert_eq!(status, 403);
    let asked =
        serde_json::json!({ "accounts": [{ "provider": "github", "account": "github:42" }] });
    let (status, _) = ask(w.at, "POST", "/laye/invitations", None, asked.to_string()).await;
    assert_eq!(status, 401);
}

/// "and i own the invites"
/// The root is an account and holds no key laye knows: it invites, sees,
/// cancels and kicks from laye's page, in its passkey session.
#[tokio::test(flavor = "multi_thread")]
async fn a_root_invites_and_kicks_from_its_passkey_session() {
    let w = world("session").await;
    let root = session_of(&w, ROOT_ACCOUNT, "ROOT");
    let asked =
        serde_json::json!({ "accounts": [{ "provider": "github", "account": "github:42" }] });
    let (status, inv) = in_session(&w, &root, "/laye/invitations", Some(asked)).await;
    assert_eq!(status, 200, "{inv}");
    assert_eq!(inv["invited_by"], ROOT_ACCOUNT);

    let (status, listed) = in_session(&w, &root, "/laye/invitations", None).await;
    assert_eq!(status, 200, "{listed}");
    assert_eq!(listed["invitations"][0]["id"], inv["id"]);

    let (device, binding) = friend_holding(&w, "github", "github:42");
    let token = signs_in(&w, &device, &binding)
        .await
        .expect("the friend was not let in");
    let id = serde_json::json!({ "id": inv["id"] });
    let (status, kicked) = in_session(&w, &root, "/laye/invitations/withdraw", Some(id)).await;
    assert_eq!(status, 200, "{kicked}");
    assert!(kicked["kicked_at"].is_u64(), "{kicked}");
    assert_eq!(who_is(&w, &token).await["active"], false);
}

/// A person who is not a root, in their own session, invites nobody.
#[tokio::test(flavor = "multi_thread")]
async fn a_session_that_is_not_a_root_invites_nobody() {
    let w = world("session-user").await;
    let friend = session_of(&w, "github:42", "USER");
    let asked =
        serde_json::json!({ "accounts": [{ "provider": "github", "account": "github:7" }] });
    let (status, _) = in_session(&w, &friend, "/laye/invitations", Some(asked)).await;
    assert_eq!(status, 403);
    let (status, _) = in_session(&w, &friend, "/laye/invitations", None).await;
    assert_eq!(status, 403);
}

// "invitation link with max x who can claim"
#[tokio::test(flavor = "multi_thread")]
async fn a_link_lets_in_as_many_as_may_claim_it_and_nobody_after() {
    let w = world("link").await;
    let (inv, code) = links(&w, 2).await;
    assert_eq!(inv["link"], format!("{ISSUER}/invite?invite={code}"));
    assert_eq!(inv["seats_left"], 2);

    let (first, hers) = friend_holding(&w, "github", "github:1");
    let token = signs_in_holding(&w, &first, &hers, Some(&code))
        .await
        .expect("the first to open the link was not let in");
    let said = who_is(&w, &token).await;
    assert_eq!(said["sub"], "github:1");
    assert_eq!(said["level"], "USER");

    let (second, his) = friend_holding(&w, "google", "google:2");
    signs_in_holding(&w, &second, &his, Some(&code))
        .await
        .expect("the second to open the link was not let in");

    let (third, theirs) = friend_holding(&w, "github", "github:3");
    assert_eq!(
        signs_in_holding(&w, &third, &theirs, Some(&code)).await,
        Err("the invitation link let 2 in, and every one of them is taken".into())
    );

    // 「[Fable 5.2] Who claimed a seat comes in again by the account alone, on another browser.」
    let (again, hers) = friend_holding(&w, "github", "github:1");
    signs_in_holding(&w, &again, &hers, None)
        .await
        .expect("one who claimed the link was not let in again");

    let (_, listed) = ask(
        w.at,
        "GET",
        "/laye/invitations",
        Some(signed_by(&w.root)),
        String::new(),
    )
    .await;
    let listed: serde_json::Value = serde_json::from_str(&listed).unwrap();
    let held = &listed["invitations"][0];
    assert_eq!(held["state"], "full");
    assert_eq!(held["seats_left"], 0);
    assert_eq!(held["claimed"][0]["account"], "github:1");
    assert_eq!(held["claimed"][1]["account"], "google:2");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_link_lets_in_nobody_who_does_not_hold_its_code() {
    let w = world("link-no-code").await;
    links(&w, 5).await;
    let (device, binding) = friend_holding(&w, "github", "github:1");
    assert_eq!(
        signs_in_holding(&w, &device, &binding, None).await,
        Err("nothing presented is a root, or an account a root invited".into())
    );
    assert_eq!(
        signs_in_holding(&w, &device, &binding, Some("not-the-code")).await,
        Err("laye holds no invitation link with the code this browser carries".into())
    );
}

// "and i can kick anyone off for whatever reason"
#[tokio::test(flavor = "multi_thread")]
async fn root_kicks_one_who_claimed_a_link_and_the_others_stay() {
    let w = world("link-kick").await;
    let (inv, code) = links(&w, 3).await;
    let id = inv["id"].as_str().unwrap();
    let (first, hers) = friend_holding(&w, "github", "github:1");
    let out = signs_in_holding(&w, &first, &hers, Some(&code)).await.unwrap();
    let (second, his) = friend_holding(&w, "github", "github:2");
    let stays = signs_in_holding(&w, &second, &his, Some(&code)).await.unwrap();

    assert_eq!(kicks(&w, id, "github:1").await, 200);
    assert_eq!(who_is(&w, &out).await["active"], false);
    assert_eq!(who_is(&w, &stays).await["active"], true);
    assert_eq!(
        signs_in_holding(&w, &first, &hers, Some(&code)).await,
        Err("github:1 was kicked from this invitation link".into())
    );
    assert_eq!(kicks(&w, id, "github:1").await, 400, "kicked twice");
    assert_eq!(kicks(&w, id, "github:9").await, 400, "never claimed it");

    // 「[Fable 5.2] The seat a kicked one took stays taken: one is left of three.」
    let (third, theirs) = friend_holding(&w, "github", "github:3");
    signs_in_holding(&w, &third, &theirs, Some(&code)).await.unwrap();
    let (fourth, last) = friend_holding(&w, "github", "github:4");
    assert!(signs_in_holding(&w, &fourth, &last, Some(&code)).await.is_err());
}

#[tokio::test(flavor = "multi_thread")]
async fn root_closes_a_link_and_everyone_it_let_in_is_out() {
    let w = world("link-close").await;
    let (inv, code) = links(&w, 3).await;
    let (first, hers) = friend_holding(&w, "github", "github:1");
    let token = signs_in_holding(&w, &first, &hers, Some(&code)).await.unwrap();

    assert_eq!(withdraw(&w, inv["id"].as_str().unwrap()).await, 200);
    assert_eq!(who_is(&w, &token).await["active"], false);
    let (second, his) = friend_holding(&w, "github", "github:2");
    assert_eq!(
        signs_in_holding(&w, &second, &his, Some(&code)).await,
        Err("the invitation link this browser carries was withdrawn".into())
    );
    assert!(signs_in_holding(&w, &first, &hers, None).await.is_err());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_link_has_seats_and_names_no_accounts() {
    let w = world("link-shape").await;
    for asked in [
        serde_json::json!({ "seats": 0 }),
        serde_json::json!({ "seats": 2, "accounts": [{ "provider": "github", "account": "github:42" }] }),
        serde_json::json!({}),
    ] {
        let (status, said) = ask(
            w.at,
            "POST",
            "/laye/invitations",
            Some(signed_by(&w.root)),
            asked.to_string(),
        )
        .await;
        assert_eq!(status, 400, "{asked}: {said}");
    }
}

// "i want both link and qr code and mail"
#[tokio::test(flavor = "multi_thread")]
async fn a_root_is_shown_the_link_as_a_qr_code() {
    let w = world("link-qr").await;
    let (inv, _) = links(&w, 1).await;
    let at = format!("/laye/invitations/qr?id={}", inv["id"].as_str().unwrap());
    let (status, svg) = ask(w.at, "GET", &at, Some(signed_by(&w.root)), String::new()).await;
    assert_eq!(status, 200, "{svg}");
    assert!(svg.contains("<svg"), "{svg}");

    let stranger = laye_me::fresh();
    let (status, _) = ask(w.at, "GET", &at, Some(signed_by(&stranger)), String::new()).await;
    assert_eq!(status, 403, "only a root is shown it");

    let (_, named) = invite(&w, &w.root, "github", "github:42").await;
    let at = format!("/laye/invitations/qr?id={}", named["id"].as_str().unwrap());
    let (status, said) = ask(w.at, "GET", &at, Some(signed_by(&w.root)), String::new()).await;
    assert_eq!(status, 400, "{said}");
}

// "# invitations_ / joined / list / make"
// "can't laye have like a normal API ?"

const DAY: u64 = 24 * 60 * 60;

/// 「[Fable 5.2] What the phone's app asks of a sigil, in the person's passkey session.」
async fn sigil(w: &World, cookie: &str, name: &str) -> (u16, serde_json::Value) {
    let takes_nothing = (name == "make").then(|| serde_json::json!({}));
    in_session(w, cookie, &format!("/laye/invitations/{name}"), takes_nothing).await
}

fn code_of(link: &serde_json::Value) -> String {
    let link = link.as_str().unwrap();
    let (page, code) = link.split_once("?invite=").unwrap();
    assert_eq!(page, format!("{ISSUER}/invite"));
    code.to_string()
}

#[tokio::test(flavor = "multi_thread")]
async fn the_administrator_makes_an_invitation_sees_it_listed_and_sees_who_joined() {
    let w = world("signum").await;
    let root = session_of(&w, ROOT_ACCOUNT, "ROOT");

    let (status, joined) = sigil(&w, &root, "joined").await;
    assert_eq!(status, 200, "{joined}");
    assert_eq!(joined["days"], serde_json::json!(vec![0; 20]), "nobody joined yet");

    let (status, made) = sigil(&w, &root, "make").await;
    assert_eq!(status, 200, "{made}");
    assert_eq!(made["number"], 1);
    let code = code_of(&made["link"]);

    let (status, listed) = sigil(&w, &root, "list").await;
    assert_eq!(status, 200, "{listed}");
    assert_eq!(
        listed,
        serde_json::json!({ "invitations": [
            { "number": 1, "state": "not claimed", "link": made["link"] },
        ] })
    );

    let (friend, hers) = friend_holding(&w, "github", "github:1");
    signs_in_holding(&w, &friend, &hers, Some(&code))
        .await
        .expect("the one who opened the link was not let in");
    let (another, his) = friend_holding(&w, "github", "github:2");
    assert_eq!(
        signs_in_holding(&w, &another, &his, Some(&code)).await,
        Err("the invitation link let 1 in, and every one of them is taken".into()),
        "one person can claim it"
    );

    let (_, made_next) = sigil(&w, &root, "make").await;
    assert_eq!(made_next["number"], 2);
    let (_, listed) = sigil(&w, &root, "list").await;
    assert_eq!(
        listed,
        serde_json::json!({ "invitations": [
            { "number": 1, "state": "claimed" },
            { "number": 2, "state": "not claimed", "link": made_next["link"] },
        ] }),
        "a claimed one gives no link"
    );

    let (_, joined) = sigil(&w, &root, "joined").await;
    let days: Vec<u64> = joined["days"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n.as_u64().unwrap())
        .collect();
    assert_eq!(days.len(), 20);
    assert_eq!(days[19], 1, "she joined today: {joined}");
    assert_eq!(days.iter().sum::<u64>(), 1);
    assert_eq!(joined["undated"], 0);
    let today = chrono::Utc::now().format("%Y-%m-%d").to_string();
    assert_eq!(joined["today"], today);
}

// "and i own the invites"
#[tokio::test(flavor = "multi_thread")]
async fn the_tablet_of_reach_holds_the_invitations_sigils_for_root_alone() {
    let w = world("signum-reach").await;
    let friend = session_of(&w, "github:42", "USER");
    for name in ["joined", "list", "make"] {
        let path = format!("/laye/invitations/{name}");
        let (status, said) = sigil(&w, &friend, name).await;
        assert_eq!(status, 403, "{name}: {said}");
        assert_eq!(
            said["error"],
            format!("laye's Tablet of Reach does not hold {path} for you."),
        );
        let method = if name == "make" { "POST" } else { "GET" };
        let stranger = laye_me::fresh();
        let (status, _) = ask(w.at, method, &path, Some(signed_by(&stranger)), String::new()).await;
        assert_eq!(status, 403, "{name}, signed by a key that is no root");
        let (status, _) = ask(w.at, method, &path, None, String::new()).await;
        assert_eq!(status, 401, "{name}, asked by nobody");
    }
    let root = session_of(&w, ROOT_ACCOUNT, "ROOT");
    let (_, listed) = sigil(&w, &root, "list").await;
    assert_eq!(listed["invitations"], serde_json::json!([]), "none of them made one");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_root_s_own_key_makes_one_too() {
    let w = world("signum-key").await;
    let (status, made) = ask(
        w.at,
        "POST",
        "/laye/invitations/make",
        Some(signed_by(&w.root)),
        String::new(),
    )
    .await;
    assert_eq!(status, 200, "{made}");
    let made: serde_json::Value = serde_json::from_str(&made).unwrap();
    assert_eq!(made["number"], 1);
    code_of(&made["link"]);
}

/// 「[Fable 5.2] What laye held before: links of several ages, one taken back, and a friend let in」
/// 「[Fable 5.2] before laye kept the day.」
#[tokio::test(flavor = "multi_thread")]
async fn an_invitation_is_said_as_what_it_is_and_a_link_lasts_a_week() {
    let t = now();
    let link = |id: &str, made_ago: u64| {
        serde_json::json!({
            "id": id, "accounts": [], "invited_by": ROOT_ACCOUNT,
            "created_at": t - made_ago, "code": format!("code-{id}"), "seats": 1,
        })
    };
    let mut claimed = link("c", 5 * DAY);
    claimed["claimed"] = serde_json::json!([{ "account": "github:5", "at": t - 3 * DAY }]);
    let mut taken_back = link("w", 2 * DAY);
    taken_back["cancelled_at"] = serde_json::json!(t - DAY);
    let before_the_day = serde_json::json!({
        "id": "n", "accounts": [{ "provider": "github", "account": "github:9" }],
        "invited_by": ROOT_ACCOUNT, "created_at": t - 30 * DAY, "accepted_by": "github:9",
    });
    let w = world_holding(
        "signum-held",
        &[link("e", 8 * DAY), link("o", 6 * DAY), claimed, taken_back, before_the_day],
    )
    .await;
    let root = session_of(&w, ROOT_ACCOUNT, "ROOT");

    let (status, listed) = sigil(&w, &root, "list").await;
    assert_eq!(status, 200, "{listed}");
    assert_eq!(
        listed,
        serde_json::json!({ "invitations": [
            { "number": 1, "state": "expired" },
            { "number": 2, "state": "not claimed", "link": format!("{ISSUER}/invite?invite=code-o") },
            { "number": 3, "state": "claimed" },
            { "number": 4, "state": "withdrawn" },
            { "number": 5, "state": "claimed" },
        ] })
    );

    let (_, joined) = sigil(&w, &root, "joined").await;
    let mut days = [0; 20];
    days[16] = 1;
    assert_eq!(joined["days"], serde_json::json!(days), "three days ago: {joined}");
    assert_eq!(joined["undated"], 1, "the friend let in before laye kept the day");

    let (late, theirs) = friend_holding(&w, "github", "github:8");
    assert_eq!(
        signs_in_holding(&w, &late, &theirs, Some("code-e")).await,
        Err("the invitation link this browser carries expired: nobody claimed it within a week of its making".into())
    );
    let (in_time, hers) = friend_holding(&w, "github", "github:6");
    signs_in_holding(&w, &in_time, &hers, Some("code-o"))
        .await
        .expect("a link six days old was not claimed");

    let (_, made) = sigil(&w, &root, "make").await;
    assert_eq!(made["number"], 6, "a number is given once, counting on");
}

// "with like openapi json"
#[tokio::test(flavor = "multi_thread")]
async fn laye_serves_its_openapi_document_to_who_the_tablet_holds_it_for() {
    let w = world("signum-openapi").await;
    let root = session_of(&w, ROOT_ACCOUNT, "ROOT");
    let (status, document) = in_session(&w, &root, "/laye/openapi.json", None).await;
    assert_eq!(status, 200, "{document}");
    assert_eq!(document["openapi"], "3.1.0");
    let make = &document["paths"]["/laye/invitations/make"]["post"];
    assert_eq!(make["x-laye-sigil"], "invitations_make");
    assert_eq!(make["summary"], "Makes one invitation and gives its number and its link.");
    assert_eq!(make["x-laye-reach"], serde_json::json!(["ROOT"]));
    assert_eq!(
        document["paths"]["/laye/invitations/joined"]["get"]["x-laye-sigil"],
        "invitations_joined"
    );
    assert_eq!(
        document["paths"]["/laye/invitations/list"]["get"]["x-laye-sigil"],
        "invitations_list"
    );

    let friend = session_of(&w, "github:42", "USER");
    let (status, _) = in_session(&w, &friend, "/laye/openapi.json", None).await;
    assert_eq!(status, 403);
}

/// 「[Opus 5.6] What laye tells whoever opened a link, before they sign in.」
async fn opened(w: &World, code: &str) -> (u16, serde_json::Value) {
    let at = format!("/laye/invitations/opened?invite={}", encode(code));
    let (status, said) = ask(w.at, "GET", &at, None, String::new()).await;
    (status, serde_json::from_str(&said).unwrap())
}

// "one button, one invite, one person, used once"
#[tokio::test(flavor = "multi_thread")]
async fn an_invitation_for_one_person_is_claimed_once() {
    let w = world("one").await;
    let (inv, code) = links(&w, 1).await;
    assert_eq!(inv["state"], "open");
    assert_eq!(opened(&w, &code).await, (200, serde_json::json!({ "state": "open" })));
    assert_eq!(
        opened(&w, &code).await.1["state"],
        "open",
        "opening the link spent it"
    );

    let (first, hers) = friend_holding(&w, "github", "github:1");
    signs_in_holding(&w, &first, &hers, Some(&code)).await.unwrap();
    assert_eq!(opened(&w, &code).await, (200, serde_json::json!({ "state": "claimed" })));

    let (second, his) = friend_holding(&w, "github", "github:2");
    assert_eq!(
        signs_in_holding(&w, &second, &his, Some(&code)).await,
        Err("this invitation has already been claimed".into())
    );
    signs_in_holding(&w, &first, &hers, Some(&code))
        .await
        .expect("the one who claimed it is not let in again");
    assert_eq!(opened(&w, "not-the-code").await.0, 404);
    assert_eq!(opened(&w, "").await.0, 404);
}

// "just number them sequentially"
#[tokio::test(flavor = "multi_thread")]
async fn links_are_numbered() {
    let w = world("numbered").await;
    let (one, _) = links(&w, 1).await;
    let (_, named) = invite(&w, &w.root, "github", "github:42").await;
    let (two, _) = links(&w, 5).await;
    assert_eq!(withdraw(&w, two["id"].as_str().unwrap()).await, 200);
    let (three, _) = links(&w, 1).await;
    assert_eq!(one["number"], 1);
    assert_eq!(two["number"], 2);
    assert_eq!(three["number"], 3, "the number of a withdrawn one was given again");
    assert!(named["number"].is_null(), "{named}");
}
