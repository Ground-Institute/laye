#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

// "can't laye have like a normal API ?"
// "like what QNTX does"
// "and just follow that model"
// "just give laye it's own tablet"
//
// 「[Fable 5.2] laye's Tablet of Reach, asked of a running laye: as nobody, as somebody a root invited,」
// 「[Fable 5.2] as a root in their session and as a root by their key. The node behind this laye」
// 「[Fable 5.2] keeps every path it was carried, so what the floor let through is seen there.」

use std::convert::Infallible;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use bytes::Bytes;
use http_body_util::{BodyExt, Full};
use hyper::{Request, Response};
use hyper_util::rt::TokioIo;
use laye_front::{Config, jwt};
use tokio::net::TcpListener;

const ISSUER: &str = "https://laye.example";
const AT_LAYE: &str = "laye.example";
const ROOT: &str = "google:110106507016968762213";
const INVITED: &str = "github:42";

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

fn did(key: &laye_me::Keypair) -> String {
    laye_peer::did_of(key).unwrap()
}

/// 「[Fable 5.2] The node behind laye: it answers everything, and keeps the path of each request.」
async fn node(carried: Arc<Mutex<Vec<String>>>) -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        loop {
            let Ok((stream, _)) = listener.accept().await else {
                return;
            };
            let carried = carried.clone();
            tokio::spawn(async move {
                let service =
                    hyper::service::service_fn(move |req: Request<hyper::body::Incoming>| {
                        let carried = carried.clone();
                        async move {
                            carried
                                .lock()
                                .unwrap()
                                .push(format!("{} {}", req.method(), req.uri().path()));
                            Ok::<_, Infallible>(Response::new(Full::new(Bytes::from_static(
                                b"the node answered",
                            ))))
                        }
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

struct World {
    at: SocketAddr,
    laye: laye_me::Keypair,
    root_key: laye_me::Keypair,
    carried: Arc<Mutex<Vec<String>>>,
}

impl World {
    /// 「[Fable 5.2] Whether the node was carried this request since it was last asked.」
    fn carried(&self, what: &str) -> bool {
        let mut carried = self.carried.lock().unwrap();
        let was = carried.iter().any(|c| c == what);
        carried.clear();
        was
    }

    /// 「[Fable 5.2] A session this laye issued, for somebody at a level.」
    fn session(&self, who: &str, level: &str) -> String {
        let token = jwt::sign(
            &self.laye,
            &jwt::Claims {
                iss: did(&self.laye),
                sub: who.into(),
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
}

/// 「[Fable 5.2] A request signed by a key, as a session signs one.」
fn signed(by: &laye_me::Keypair) -> String {
    let token = jwt::sign(
        by,
        &jwt::Claims {
            iss: did(by),
            sub: did(by),
            aud: vec![ISSUER.into()],
            exp: now() + 60,
            iat: now(),
            jti: jwt::fresh_jti(),
            ..Default::default()
        },
    )
    .unwrap();
    format!("Signed {token}")
}

async fn world(name: &str) -> World {
    world_under(name, laye_front::reach::TABLET).await
}

/// 「[Opus 5.6] The same laye, under the tablet of another deployer.」
async fn world_under(name: &str, tablet: &str) -> World {
    let laye = laye_me::fresh();
    let root_key = laye_me::fresh();
    let carried = Arc::new(Mutex::new(Vec::new()));
    let node_at = node(carried.clone()).await;
    let dir = std::env::temp_dir().join(format!("laye-tablet-{name}-{}", std::process::id()));
    if let Err(e) = std::fs::remove_dir_all(&dir) {
        assert_eq!(e.kind(), std::io::ErrorKind::NotFound, "{e}");
    }
    std::fs::create_dir_all(&dir).unwrap();
    let (front, run) = laye_front::start_under(
        Config {
            listen: "127.0.0.1:0".parse().unwrap(),
            qntx: format!("http://{node_at}"),
            qntx_did: did(&laye_me::fresh()),
            public_origins: vec![ISSUER.into()],
            held_at: dir.join("held.jsonl"),
            root_identities: vec![ROOT.into(), did(&root_key)],
            binding_signers: Vec::new(),
            issuer: ISSUER.into(),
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
        },
        laye.clone(),
        tablet,
    )
    .await
    .unwrap();
    std::mem::forget(run);
    World {
        at: front.addr,
        laye,
        root_key,
        carried,
    }
}

struct Answer {
    status: u16,
    text: String,
}

async fn ask(w: &World, host: &str, method: &str, path: &str, cookie: &str, by: &str) -> Answer {
    let stream = tokio::net::TcpStream::connect(w.at).await.unwrap();
    let (mut sender, conn) = hyper::client::conn::http1::handshake(TokioIo::new(stream))
        .await
        .unwrap();
    tokio::spawn(conn);
    let mut req = Request::builder().method(method).uri(path).header("host", host);
    if !cookie.is_empty() {
        req = req.header("cookie", cookie);
    }
    if !by.is_empty() {
        req = req.header("authorization", by);
    }
    let resp = sender
        .send_request(req.body(Full::new(Bytes::new())).unwrap())
        .await
        .unwrap();
    let status = resp.status().as_u16();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    Answer {
        status,
        text: String::from_utf8_lossy(&bytes).into_owned(),
    }
}

fn not_held(path: &str) -> String {
    let says = laye_said::governance::say(
        "the-tablet-of-reach-does-not-hold-it-for-you",
        &[("path", path)],
    );
    assert!(!says.is_empty(), "governance says whom the tablet does not hold a path for");
    serde_json::json!({ "error": says }).to_string()
}

#[tokio::test(flavor = "multi_thread")]
async fn nobody_reaches_what_a_line_holds_for_a_level() {
    let w = world("nobody").await;
    for path in ["/laye/passkey/me", "/laye/passkey/roots", "/laye/invitations", "/laye/collected"] {
        let asked = ask(&w, AT_LAYE, "GET", path, "", "").await;
        assert_eq!(asked.status, 401, "{path}: {}", asked.text);
        assert!(!w.carried(&format!("GET {path}")), "{path} was carried to the node");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn somebody_a_root_invited_reaches_what_is_users_and_not_what_is_roots() {
    let w = world("invited").await;
    let invited = w.session(INVITED, "USER");

    // 「[Fable 5.2] This laye keeps no passkeys, so nothing of it answers there: let through, the」
    // 「[Fable 5.2] request is the node's.」
    let theirs = ask(&w, AT_LAYE, "GET", "/laye/passkey/me", &invited, "").await;
    assert_eq!(theirs.status, 200, "{}", theirs.text);
    assert!(w.carried("GET /laye/passkey/me"));

    for path in ["/laye/passkey/roots", "/laye/invitations"] {
        let roots = ask(&w, AT_LAYE, "GET", path, &invited, "").await;
        assert_eq!(roots.status, 403, "{path}: {}", roots.text);
        assert_eq!(roots.text, not_held(path));
        assert!(!w.carried(&format!("GET {path}")));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_root_reaches_everything_in_their_session_and_by_their_key() {
    let w = world("root").await;
    let root = w.session(ROOT, "ROOT");

    let roots = ask(&w, AT_LAYE, "GET", "/laye/passkey/roots", &root, "").await;
    assert_eq!(roots.status, 200, "{}", roots.text);
    assert!(w.carried("GET /laye/passkey/roots"));

    let invitations = ask(&w, AT_LAYE, "GET", "/laye/invitations", &root, "").await;
    assert_eq!(invitations.status, 200, "{}", invitations.text);

    // 「[Fable 5.2] A signature is spent once: the floor read it, and what answers is handed who signed.」
    let by_key = ask(&w, AT_LAYE, "GET", "/laye/invitations", "", &signed(&w.root_key)).await;
    assert_eq!(by_key.status, 200, "{}", by_key.text);

    let stranger = laye_me::fresh();
    let by_another = ask(&w, AT_LAYE, "GET", "/laye/invitations", "", &signed(&stranger)).await;
    assert_eq!(by_another.status, 403, "{}", by_another.text);
    assert_eq!(by_another.text, not_held("/laye/invitations"));

    let unsigned = ask(&w, AT_LAYE, "GET", "/laye/invitations", "", "Signed not.a.signature").await;
    assert_eq!(unsigned.status, 401, "{}", unsigned.text);
}

// "and i own the invites"
/// 「[Opus 5.6] Whoever claims an invitation is a USER. Reaching the path that makes one is not enough」
/// 「[Opus 5.6] to make it: who may grant USER is what a line names after `by`.」
#[tokio::test(flavor = "multi_thread")]
async fn an_invitation_is_made_by_whom_the_tablet_names_after_by() {
    const MAKE: &str = "/laye/invitations/make";
    let own = laye_front::reach::TABLET;
    let line = own.lines().find(|line| line.contains(MAKE)).unwrap();
    let reached = own.replace(line, &format!("REACH is '{MAKE}' of ROOT USER"));
    let granted = own.replace(line, &format!("REACH is '{MAKE}' of ROOT USER by ROOT USER"));
    let says = laye_said::governance::say(
        "the-tablet-of-reach-does-not-let-you-grant",
        &[("level", "USER")],
    );

    let w = world_under("reached", &reached).await;
    let by_a_user = ask(&w, AT_LAYE, "POST", MAKE, &w.session(INVITED, "USER"), "").await;
    assert_eq!(by_a_user.status, 403, "{}", by_a_user.text);
    assert_eq!(by_a_user.text, serde_json::json!({ "error": says }).to_string());
    let by_root = ask(&w, AT_LAYE, "POST", MAKE, &w.session(ROOT, "ROOT"), "").await;
    assert_eq!(by_root.status, 200, "{}", by_root.text);
    let by_roots_key = ask(&w, AT_LAYE, "POST", MAKE, "", &signed(&w.root_key)).await;
    assert_eq!(by_roots_key.status, 200, "{}", by_roots_key.text);

    let w = world_under("granted", &granted).await;
    let by_a_user = ask(&w, AT_LAYE, "POST", MAKE, &w.session(INVITED, "USER"), "").await;
    assert_eq!(by_a_user.status, 200, "{}", by_a_user.text);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_path_under_laye_no_line_names_is_roots_and_nobody_elses() {
    let w = world("unnamed").await;
    let path = "/laye/never-named";

    let nobody = ask(&w, AT_LAYE, "GET", path, "", "").await;
    assert_eq!(nobody.status, 401, "{}", nobody.text);

    let invited = ask(&w, AT_LAYE, "GET", path, &w.session(INVITED, "USER"), "").await;
    assert_eq!(invited.status, 403, "{}", invited.text);
    assert_eq!(invited.text, not_held(path));

    let by_a_key = ask(&w, AT_LAYE, "GET", path, "", &signed(&laye_me::fresh())).await;
    assert_eq!(by_a_key.status, 403, "{}", by_a_key.text);
    assert!(!w.carried(&format!("GET {path}")));

    let root = ask(&w, AT_LAYE, "GET", path, &w.session(ROOT, "ROOT"), "").await;
    assert_eq!(root.status, 200, "{}", root.text);
    assert!(w.carried(&format!("GET {path}")));
}

#[tokio::test(flavor = "multi_thread")]
async fn what_is_anyones_is_answered_without_asking_who_is_calling() {
    let w = world("anyone").await;

    let challenge = ask(&w, AT_LAYE, "GET", "/laye/challenge", "", "").await;
    assert_eq!(challenge.status, 200, "{}", challenge.text);
    let gone = ask(&w, AT_LAYE, "GET", "/laye/me", "", "").await;
    assert_ne!(gone.status, 401, "{}", gone.text);

    // 「[Fable 5.2] What laye does not answer itself it carries, and the node says who is in.」
    let the_nodes = ask(&w, AT_LAYE, "GET", "/api/attestations", "", "").await;
    assert_eq!(the_nodes.status, 200, "{}", the_nodes.text);
    assert!(w.carried("GET /api/attestations"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_preflight_and_another_name_are_carried_as_they_came() {
    let w = world("carried").await;

    let preflight = ask(&w, AT_LAYE, "OPTIONS", "/api/phones", "", "").await;
    assert_eq!(preflight.status, 200, "{}", preflight.text);
    assert!(w.carried("OPTIONS /api/phones"));

    // 「[Fable 5.2] The lines hold at laye's own names. At the node's name the path is the node's.」
    let at_the_node = ask(&w, "node.example", "POST", "/api/phones", "", "").await;
    assert_eq!(at_the_node.status, 200, "{}", at_the_node.text);
    assert!(w.carried("POST /api/phones"));

    let at_laye = ask(&w, AT_LAYE, "POST", "/api/phones", "", "").await;
    assert_eq!(at_laye.status, 401, "{}", at_laye.text);
    assert!(!w.carried("POST /api/phones"));
}
