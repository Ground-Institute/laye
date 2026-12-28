#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

// "So laye has its own island?"
// "I havent seen it yet."
//
// laye's app proves who it is with its key, as at /laye/login, and is given a
// session; the island presents that session to keep the phone. Each test runs
// a real etcd, the `etcd` on PATH or the one $ETCD names.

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
use laye_front::passkeys::PasskeysAt;
use laye_front::{Config, NamesAt};
use laye_me::Keypair;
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

async fn etcd(name: &str) -> Etcd {
    let binary = std::env::var("ETCD").unwrap_or_else(|_| "etcd".into());
    let client = free_addr().await;
    let peer = free_addr().await;
    let data = scratch(&format!("{name}-etcd"));
    // "Make sure that nothing you create is a black box."
    // 「[Fable 5.2] What etcd itself said is kept, and said when it never answers: on lq's」
    // 「[Fable 5.2] build, 2026-12-06, one never answered and nothing said why.」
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
        .stderr(std::fs::File::create(&said).unwrap_or_else(|e| panic!("{}: {e}", said.display())))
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
    cookie: Option<String>,
}

async fn ask(
    to: SocketAddr,
    host: &str,
    method: &str,
    path: &str,
    cookie: &str,
    body: &str,
) -> Result<Answer, String> {
    asked(to, host, method, path, cookie, "", body).await
}

async fn asked(
    to: SocketAddr,
    host: &str,
    method: &str,
    path: &str,
    cookie: &str,
    authorization: &str,
    body: &str,
) -> Result<Answer, String> {
    asked_by("", to, host, method, path, cookie, authorization, body).await
}

/// 「[Opus 5.6] Asked by an island, which names its app as its User-Agent.」
#[allow(clippy::too_many_arguments)]
async fn asked_by(
    agent: &str,
    to: SocketAddr,
    host: &str,
    method: &str,
    path: &str,
    cookie: &str,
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
        .header("host", host)
        .header("content-type", "application/json");
    if !cookie.is_empty() {
        req = req.header("cookie", cookie);
    }
    if !agent.is_empty() {
        req = req.header("user-agent", agent);
    }
    if !authorization.is_empty() {
        req = req.header("authorization", authorization);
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
    })
}

/// A laye on this etcd, with nothing behind it: its QNTX never answers.
async fn laye(name: &str, etcd: &str, roots: Vec<String>, signers: Vec<String>) -> SocketAddr {
    let dir = scratch(name);
    let (front, _run) = laye_front::start(
        Config {
            listen: "127.0.0.1:0".parse().unwrap(),
            qntx: format!("http://{}", free_addr().await),
            qntx_did: "did:key:z6MkqntxNodeStandsHere".into(),
            public_origins: vec![AT_RP.into(), "https://api.q.example".into()],
            held_at: dir.join("held.jsonl"),
            root_identities: roots,
            binding_signers: signers,
            issuer: AT_RP.into(),
            nodes: Vec::new(),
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

/// What laye's app asks with: laye's challenge, signed by its key.
async fn proof(at: SocketAddr, key: &Keypair) -> String {
    let challenge = ask(at, RP, "GET", "/laye/challenge", "", "").await.unwrap();
    assert_eq!(challenge.status, 200, "{}", challenge.text);
    let challenge = challenge.body["challenge"].as_str().unwrap().to_string();
    serde_json::json!({
        "did": did(key),
        "signature": B64URL.encode(key.sign(challenge.as_bytes()).unwrap()),
        "challenge": challenge,
        "bindings": [],
    })
    .to_string()
}

#[tokio::test]
async fn the_app_is_given_a_session_and_its_island_keeps_the_phone() {
    let store = etcd("app-session").await;
    let key = laye_me::fresh();
    let at = laye("app-session", &store.at, vec![did(&key)], Vec::new()).await;

    let given = ask(at, RP, "POST", "/laye/session", "", &proof(at, &key).await)
        .await
        .unwrap();
    assert_eq!(given.status, 200, "{}", given.text);
    assert_eq!(given.body["person"], did(&key));
    assert_eq!(given.body["level"], "ROOT");
    let session = given.body["session"].as_str().unwrap().to_string();
    // The same session, as laye's own page would hold it.
    assert_eq!(given.cookie, Some(format!("laye_person={session}")));

    let phone = serde_json::json!({ "token": "ab".repeat(32) }).to_string();
    let none = ask(at, RP, "POST", "/api/phones", "", &phone)
        .await
        .unwrap();
    assert_eq!(
        none.status, 401,
        "a phone was kept with no session: {}",
        none.text
    );
    let kept = asked(
        at,
        RP,
        "POST",
        "/api/phones",
        "",
        &format!("Bearer {session}"),
        &phone,
    )
    .await
    .unwrap();
    assert_eq!(kept.status, 200, "{}", kept.text);
}

// "for the Laye root console, I did check it out. And I think it gets a go."
// 「[Opus 5.6] The app's root screens ask laye for its invitations with the cookie laye gave with the session: the app's http」
// 「[Opus 5.6] (tauri-plugin-http) keeps it and says it back.」
#[tokio::test]
async fn a_roots_app_makes_and_lists_invitations_with_the_cookie_of_its_session() {
    let store = etcd("app-root-invites").await;
    let key = laye_me::fresh();
    let at = laye("app-root-invites", &store.at, vec![did(&key)], Vec::new()).await;
    let given = ask(at, RP, "POST", "/laye/session", "", &proof(at, &key).await)
        .await
        .unwrap();
    assert_eq!(given.status, 200, "{}", given.text);
    assert_eq!(given.body["level"], "ROOT");
    let cookie = given.cookie.unwrap();

    let made = ask(at, RP, "POST", "/laye/invitations", &cookie, r#"{"seats":1}"#)
        .await
        .unwrap();
    assert_eq!(made.status, 200, "{}", made.text);
    assert_eq!(made.body["number"], 1);

    let listed = ask(at, RP, "GET", "/laye/invitations", &cookie, "")
        .await
        .unwrap();
    assert_eq!(listed.status, 200, "{}", listed.text);
    let one = &listed.body["invitations"][0];
    assert_eq!(one["link"], made.body["link"]);
    assert_eq!(one["state"], "open");
    assert!(one["created_at"].is_u64(), "{}", listed.text);

    let nobody = ask(at, RP, "GET", "/laye/invitations", "", "").await.unwrap();
    assert_eq!(nobody.status, 401, "{}", nobody.text);
}

// "laye decides who a person is, by one id"
// 「[Opus 5.5] A phone is kept under its person's one id, not the route they signed in by.」
#[tokio::test]
async fn a_phone_is_kept_under_its_persons_one_id() {
    let store = etcd("app-phone-one-id").await;
    let key = laye_me::fresh();
    let kv = laye_front::etcd::Etcd::new(
        &store.at,
        hyper_util::client::legacy::Client::builder(hyper_util::rt::TokioExecutor::new())
            .build_http(),
    );
    let user = serde_json::json!({
        "id": "one",
        "keys": [{ "did": did(&key), "origin": RP }],
        "accounts": [],
        "by": "did:key:z6MkLayeHere",
        "at": 1,
    });
    kv.txn(
        &[],
        vec![
            laye_front::etcd::Op::Put(format!("/routes/{}", did(&key)), b"one".to_vec(), laye_front::etcd::Stays::UntilTakenOut),
            laye_front::etcd::Op::Put("/users/one".into(), user.to_string().into_bytes(), laye_front::etcd::Stays::UntilTakenOut),
        ],
    )
    .await
    .unwrap();
    let at = laye("app-phone-one-id", &store.at, vec![did(&key)], Vec::new()).await;

    let given = ask(at, RP, "POST", "/laye/session", "", &proof(at, &key).await)
        .await
        .unwrap();
    assert_eq!(given.status, 200, "{}", given.text);
    let session = given.body["session"].as_str().unwrap().to_string();

    let token = "cd".repeat(32);
    let phone = serde_json::json!({ "token": token }).to_string();
    let kept = asked(
        at,
        RP,
        "POST",
        "/api/phones",
        "",
        &format!("Bearer {session}"),
        &phone,
    )
    .await
    .unwrap();
    assert_eq!(kept.status, 200, "{}", kept.text);

    assert!(
        kv.get(&format!("/island/phones/one/{token}"))
            .await
            .unwrap()
            .is_some(),
        "the phone is not kept under the one id"
    );
    assert!(
        kv.get(&format!("/island/phones/{}/{token}", did(&key)))
            .await
            .unwrap()
            .is_none(),
        "the phone is kept under the route it signed in by"
    );
}

// "and it used to be the case" / "and now its not"
//
// 「[Fable 5.2] The app hands the token of an activity that stands each time it is started」
// 「[Fable 5.2] again. The activity stands since it was first handed: its seven hours are not」
// 「[Fable 5.2] counted again from the hand-over, so the next one is started before Apple's」
// 「[Fable 5.2] eight end this one.」
#[tokio::test]
async fn an_activity_handed_again_stands_since_it_was_first_handed() {
    let store = etcd("app-stands-since").await;
    let key = laye_me::fresh();
    let kv = laye_front::etcd::Etcd::new(
        &store.at,
        hyper_util::client::legacy::Client::builder(hyper_util::rt::TokioExecutor::new())
            .build_http(),
    );
    let at = laye("app-stands-since", &store.at, vec![did(&key)], Vec::new()).await;
    let given = ask(at, RP, "POST", "/laye/session", "", &proof(at, &key).await)
        .await
        .unwrap();
    assert_eq!(given.status, 200, "{}", given.text);
    let session = given.body["session"].as_str().unwrap().to_string();

    let token = "ef".repeat(32);
    let at_key = format!("/island/stands/{token}");
    let waits = format!("laye/waits-on/{}", did(&key));
    let activity =
        serde_json::json!({ "token": token, "waits": waits, "phone": "ab".repeat(32) }).to_string();
    let bearer = format!("Bearer {session}");

    let first = asked(at, RP, "POST", "/api/phones", "", &bearer, &activity)
        .await
        .unwrap();
    assert_eq!(first.status, 200, "{}", first.text);
    let kept = kv
        .get(&at_key)
        .await
        .unwrap()
        .expect("the activity is not kept");
    let mut stood: laye_front::island::Stands = serde_json::from_slice(&kept.value).unwrap();
    assert!(stood.since > 0, "it stands since no time");

    // 「[Fable 5.2] It was started hours ago, and laye said what it shows since.」
    stood.since -= 5 * 3600;
    stood.shows = "shown".into();
    kv.txn(
        &[],
        vec![laye_front::etcd::Op::Put(
            at_key.clone(),
            serde_json::to_vec(&stood).unwrap(),
            laye_front::etcd::Stays::UntilTakenOut,
        )],
    )
    .await
    .unwrap();

    let again = asked(at, RP, "POST", "/api/phones", "", &bearer, &activity)
        .await
        .unwrap();
    assert_eq!(again.status, 200, "{}", again.text);
    let kept = kv
        .get(&at_key)
        .await
        .unwrap()
        .expect("the activity is not kept");
    let now: laye_front::island::Stands = serde_json::from_slice(&kept.value).unwrap();
    assert_eq!(
        now.since, stood.since,
        "handed again, its seven hours are counted from the hand-over"
    );
    assert_eq!(
        now.shows, "shown",
        "handed again, what it shows is forgotten"
    );
}

// "anything affecting any session of mine, needs to be observable, denyable, delyablae, releasable"
//
// 「[Fable 5.2] What laye keeps of a person's phones is said to them beside what waits on」
// 「[Fable 5.2] them: the phone, the activity laye takes to stand on it, and since when.」
#[tokio::test]
async fn what_laye_keeps_of_a_persons_phones_is_said_to_them() {
    let store = etcd("app-island-said").await;
    let key = laye_me::fresh();
    let at = laye("app-island-said", &store.at, vec![did(&key)], Vec::new()).await;
    let given = ask(at, RP, "POST", "/laye/session", "", &proof(at, &key).await)
        .await
        .unwrap();
    assert_eq!(given.status, 200, "{}", given.text);
    let bearer = format!("Bearer {}", given.body["session"].as_str().unwrap());

    let phone = "ab".repeat(32);
    let token = "ef".repeat(32);
    let waits = format!("laye/waits-on/{}", did(&key));
    for handed in [
        serde_json::json!({ "token": phone }),
        serde_json::json!({ "token": token, "waits": waits, "phone": phone }),
    ] {
        let took = asked(
            at,
            RP,
            "POST",
            "/api/phones",
            "",
            &bearer,
            &handed.to_string(),
        )
        .await
        .unwrap();
        assert_eq!(took.status, 200, "{}", took.text);
    }

    let said = asked(at, RP, "GET", "/laye/collected", "", &bearer, "")
        .await
        .unwrap();
    assert_eq!(said.status, 200, "{}", said.text);
    let island = &said.body["island"];
    assert_eq!(
        island["phones"],
        serde_json::json!(["abababab"]),
        "{island}"
    );
    let stands = &island["stands"][0];
    assert_eq!(stands["activity"], "efefefef", "{island}");
    assert_eq!(stands["phone"], "abababab", "{island}");
    let since = stands["since"].as_u64().unwrap();
    assert!(since > 0, "{island}");
    assert_eq!(stands["renewed"].as_u64().unwrap(), since + 7 * 3600);
    assert!(
        !said.text.contains(&phone) && !said.text.contains(&token),
        "a whole token is said: {}",
        said.text
    );
}

// "My phone?"
// "Like a week"
#[tokio::test]
async fn the_apps_session_lasts_a_week() {
    let store = etcd("app-session-week").await;
    let key = laye_me::fresh();
    let at = laye("app-session-week", &store.at, vec![did(&key)], Vec::new()).await;

    let before = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let given = ask(at, RP, "POST", "/laye/session", "", &proof(at, &key).await)
        .await
        .unwrap();
    assert_eq!(given.status, 200, "{}", given.text);
    let until = given.body["until"].as_u64().unwrap();
    let week = 7 * 24 * 3600;
    assert!(
        until >= before + week && until <= before + week + 60,
        "the app's session lasts until {until}, not a week after {before}"
    );
}

#[tokio::test]
async fn a_key_laye_does_not_know_is_given_no_session() {
    let store = etcd("app-stranger").await;
    let root = laye_me::fresh();
    let stranger = laye_me::fresh();
    let at = laye("app-stranger", &store.at, vec![did(&root)], Vec::new()).await;
    let given = ask(
        at,
        RP,
        "POST",
        "/laye/session",
        "",
        &proof(at, &stranger).await,
    )
    .await
    .unwrap();
    assert_eq!(given.status, 403, "{}", given.text);
}

#[tokio::test]
async fn a_spent_challenge_is_given_no_session() {
    let store = etcd("app-spent").await;
    let key = laye_me::fresh();
    let at = laye("app-spent", &store.at, vec![did(&key)], Vec::new()).await;
    let once = proof(at, &key).await;
    assert_eq!(
        ask(at, RP, "POST", "/laye/session", "", &once)
            .await
            .unwrap()
            .status,
        200
    );
    assert_eq!(
        ask(at, RP, "POST", "/laye/session", "", &once)
            .await
            .unwrap()
            .status,
        401
    );
}

// "i would have two Laye's on my phone in order to test this flow out."
// "but we know rns will be involved here."
// 「[Opus 5.6] A phone's token, and an activity's, is kept with the app Apple gave it to.」
#[tokio::test]
async fn a_token_is_kept_with_the_app_it_is_of() {
    let store = etcd("app-of-token").await;
    let key = laye_me::fresh();
    let kv = laye_front::etcd::Etcd::new(
        &store.at,
        hyper_util::client::legacy::Client::builder(hyper_util::rt::TokioExecutor::new())
            .build_http(),
    );
    let at = laye("app-of-token", &store.at, vec![did(&key)], Vec::new()).await;
    let given = ask(at, RP, "POST", "/laye/session", "", &proof(at, &key).await)
        .await
        .unwrap();
    let bearer = format!("Bearer {}", given.body["session"].as_str().unwrap());

    for (agent, phone, activity, app) in [
        ("laye-island/61 x", "aa", "bb", None),
        ("laye-app-island/62 x", "cc", "dd", Some("app.laye.ground.institute")),
    ] {
        let (phone, activity) = (phone.repeat(32), activity.repeat(32));
        let starts = serde_json::json!({ "token": phone });
        let stands =
            serde_json::json!({ "token": activity, "waits": "laye/waits-on/x", "phone": phone });
        for said in [starts, stands] {
            let said = said.to_string();
            let kept = asked_by(agent, at, RP, "POST", "/api/phones", "", &bearer, &said)
                .await
                .unwrap();
            assert_eq!(kept.status, 200, "{}", kept.text);
        }
        for held_at in [
            format!("/island/phones/{}/{phone}", did(&key)),
            format!("/island/stands/{activity}"),
        ] {
            let held = kv.get(&held_at).await.unwrap().expect("it is not kept");
            let held: serde_json::Value = serde_json::from_slice(&held.value).unwrap();
            assert_eq!(held.get("app").and_then(|a| a.as_str()), app, "{held}");
        }
    }
}
