//! laye in front of QNTX.
//!
//! Every request reaches laye first. A session's own signature is checked
//! here, and QNTX is told by laye whose request it is: laye owns identity.
//! Who that is as a User stays QNTX's to say. What a session says while QNTX
//! is down is kept, and handed over when QNTX is back.

// "LAYE IN FRONT OF QNTX"
// "QNTX CAN GO DOWN"
// "WHILE LAYE IS STILL THERE"
// "AND LAYE OWNS IDENTITY"
// "BUT LAYE DOES NOT REALLY OWN USER, THE QNTX WAY"

pub mod a2a_card;
pub mod a2a_spoken;
pub mod a2ui;
pub mod apns;
pub mod asks_the_phone;
pub mod c_first;
pub mod carried;
// 「[Opus 5.5] What is said, whose key speaks for whom, who holds which name, and the」
// 「[Opus 5.5] signature a request carries: laye-said's, kept in etcd here and in C's」
// 「[Opus 5.5] Durable Object there.」
pub use laye_said::{collected, devices, jwt, names, wire};
mod connectors;
pub mod door;
pub mod etcd;
pub mod handed;
pub mod invitations;
pub mod island;
pub mod old_rows;
mod origin;
mod issuer;
pub mod itself;
mod kept_at_c;
mod mail;
pub mod passkeys;
pub mod rns;
pub mod speaks;
pub mod roots;
pub mod users;
pub mod watched;
mod you;

pub use issuer::Node;

use std::collections::HashMap;
use std::convert::Infallible;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use bytes::Bytes;
use http_body_util::{BodyExt, Full};
use hyper::{Request, Response, StatusCode};
use hyper_util::client::legacy::Client;
use hyper_util::client::legacy::connect::HttpConnector;
use hyper_util::rt::{TokioExecutor, TokioIo};
use laye_me::Keypair;
use laye_said::sessions::Who;
use sacred_error::Error;
use serde::{Deserialize, Serialize};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;

/// The scheme a signed request carries, as QNTX reads it.
const SIGNED: &str = "Signed ";

/// How long laye's own signature for one carried request lasts, as QNTX's
/// primary signs (carriedLife).
const CARRIED_LIFE: u64 = 60;

/// How often laye tries to hand over what it kept while QNTX was down.
const RETRY: Duration = Duration::from_secs(1);

/// 「[Opus 5.6] How many ticks between bringing C what goes to it: five minutes.」
const BROUGHT_TO_C: u64 = 300;

/// 「[Opus 5.6] How many ticks until C is told again who signs in, unchanged: an hour.」
const SAID_AGAIN: u64 = 3600;

/// 「[Fable 5.2] How often a laye that goes by the User asks again who is root as it starts,」
/// 「[Fable 5.2] a second apart, while etcd does not answer.」
const ROOT_READS_AT_START: u32 = 60;

pub struct Config {
    /// Where laye takes requests: what Caddy hands them to.
    pub listen: SocketAddr,
    /// QNTX behind laye, as an origin: http://127.0.0.1:8770.
    pub qntx: String,
    /// QNTX's own did:key: what laye's signature is for.
    pub qntx_did: String,
    /// The origins sessions sign for: https://laye.ground.institute, and
    /// whatever else hands requests to laye.
    pub public_origins: Vec<String>,
    /// Where what was said while QNTX was down is kept.
    pub held_at: PathBuf,
    /// Who administers the network: a did:key, or an account a trusted
    /// signer bound to a key. Nobody else logs in through laye.
    pub root_identities: Vec<String>,
    /// Whose signature on a binding counts, as hex ed25519 keys.
    pub binding_signers: Vec<String>,
    /// laye's own origin, where people log in: https://laye.ground.institute.
    pub issuer: String,
    /// The nodes whose people log in at laye.
    pub nodes: Vec<Node>,
    /// Where the invitations a root made are kept.
    pub invitations_at: PathBuf,
    /// Where an account proves itself, for laye's login screen: the origin
    /// of the provider ceremony, https://api.q.sbvh.nl.
    pub ceremony_at: String,
    /// Where laye keeps who is admitted and the names sessions hold. None
    /// leaves both to QNTX.
    pub names: Option<NamesAt>,
    /// laye's passkeys, kept in the etcd names are. None makes none.
    pub passkeys: Option<passkeys::PasskeysAt>,
    /// Where laye's wasm is, for laye's own page: laye-web. None is beside
    /// the binary, at ../share/laye/web.
    pub web: Option<PathBuf>,
    /// Apple, for laye's own island. None starts nothing on a phone.
    pub apns: Option<apns::ApnsAt>,
    /// The nodes, beside QNTX in front of which laye stands, that hand laye
    /// the reach a refused request lacked, by their did:key.
    pub pack_nodes: Vec<String>,
    // "no, laye should be the only way"
    /// 「[Fable 5.2] Where each of those nodes takes what is released for its own agent, by」
    /// 「[Fable 5.2] its did:key: its origin, as laye reaches it.」
    pub pack_at: std::collections::BTreeMap<String, String>,
    /// What ground's pbt says of this laye. None says it was given nothing.
    pub governed: Option<Governed>,
    /// 「[Opus 5.5] The node QNTX-Provenance runs on, told what laye does to each Live」
    /// 「[Opus 5.5] Activity (island::told). None tells nobody.」
    pub provenance: Option<ProvenanceAt>,
    // "so comms stay online, even when working on a QNTX heavily"
    /// 「[Opus 5.5] C at its own name, https://c.sbvh.nl: what a key says of names and to a」
    /// 「[Opus 5.5] name is asked of C first (c_first.rs). None answers all of it here.」
    pub c: Option<String>,
    // "Just use NATS"
    /// 「[Fable 5.2] The person's NATS, which carries what is released to their agents」
    /// 「[Fable 5.2] (carried.rs). None leaves it on the row.」
    pub nats: Option<carried::NatsAt>,
    // "utlimately it needs to be remote notification service"
    /// 「[Opus 5.6] Remote Notification Service, and the phone of who administers this laye. None asks no phone.」
    pub rns: Option<asks_the_phone::RnsAt>,
}

/// "yes, i want the live activity, its the point, an agent could know this"
///
/// 「[Opus 5.5] The node QNTX-Provenance runs on: where its attestations are taken, and」
/// 「[Opus 5.5] what laye's signature is for there. laye signs as itself, and a key signing as」
/// 「[Opus 5.5] itself is held to the node's public origin (QNTX server/auth/signed.go), not its」
/// 「[Opus 5.5] did:key: k answered 401 "the signature is for [did:key:…TTXX], and this node is」
/// 「[Opus 5.5] http://k.localhost:8770" (2026-11-28 23:45).」
#[derive(Clone, Debug, Deserialize)]
pub struct ProvenanceAt {
    /// 「[Opus 5.5] Where the node is asked, as an origin laye's plain-http client reaches:」
    /// 「[Opus 5.5] http://10.88.0.2:8770.」
    pub origin: String,
    /// 「[Opus 5.5] The node's public origin, which laye's signature is for:」
    /// 「[Opus 5.5] http://k.localhost:8770.」
    pub audience: String,
}

/// Where names are kept, and whose key admits a session's.
#[derive(Clone, Debug, Deserialize)]
pub struct NamesAt {
    /// etcd, as its clients reach it: http://127.0.0.1:2379.
    pub etcd: String,
    /// The did:keys whose signature admits a session's key.
    pub admitters: Vec<String>,
    // "names and collections and just smaller things, messages say's status"
    /// The etcd user laye asks as, whose role reaches only what laye keeps.
    /// None asks as nobody, as etcd without authentication is asked.
    #[serde(default)]
    pub etcd_user: Option<String>,
    /// The file holding that user's password.
    #[serde(default)]
    pub etcd_password_file: Option<PathBuf>,
}

impl NamesAt {
    /// etcd as laye asks it: as `etcd_user`, when one is named.
    fn etcd(
        &self,
        client: Client<HttpConnector, Full<Bytes>>,
    ) -> Result<etcd::Etcd, Box<sacred_error::Error>> {
        let Some(user) = &self.etcd_user else {
            return Ok(etcd::Etcd::new(&self.etcd, client));
        };
        let Some(file) = &self.etcd_password_file else {
            return Err(laye_peer::error(
                "names",
                "laye is told to ask etcd as a user, and not where its password is",
                format!("[names] etcd_user = {user:?} names no etcd_password_file"),
            ));
        };
        let password = std::fs::read_to_string(file).map_err(|e| {
            laye_peer::error(
                "names",
                "the password laye asks etcd with was not read",
                format!("{}: {e}", file.display()),
            )
        })?;
        Ok(etcd::Etcd::new(&self.etcd, client).as_user(user, password.trim()))
    }
}

pub struct Front {
    pub addr: SocketAddr,
    pub did: String,
}

/// A request kept while QNTX did not answer, as it will be handed over.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Held {
    path: String,
    headers: Vec<(String, String)>,
    body: String,
    /// The session that signed it.
    subject: String,
}

#[derive(Default)]
struct SignsAtC {
    signs: Option<String>,
    told: Vec<u8>,
    /// 「[Opus 5.6] The tick C is told again at, changed or not.」
    again: u64,
}

impl SignsAtC {
    /// 「[Opus 5.6] Whether C is told this now. Until it is taken, it counts as not told.」
    fn is_said_now(&mut self, said: &[u8], tick: u64) -> bool {
        if tick < self.again && (self.told == said || self.told.is_empty()) {
            return false;
        }
        self.told.clear();
        self.again = tick + BROUGHT_TO_C;
        true
    }
}

struct Inner {
    config: Config,
    /// 「[Fable 5.2] Who is root at this laye (roots.rs): asked here, and nowhere of the settings.」
    roots: roots::Roots,
    key: Keypair,
    did: String,
    client: Client<HttpConnector, Full<Bytes>>,
    /// QNTX over HTTP/2 without TLS, for what arrived in HTTP/2: gRPC.
    h2c: Client<HttpConnector, Full<Bytes>>,
    /// Signatures presented, by id, until they expire: each is spent once.
    seen: Mutex<HashMap<String, u64>>,
    held: Mutex<Vec<Held>>,
    issued: issuer::Issued,
    invitations: invitations::Invitations,
    /// 「[Opus 5.6] What was logged out, and when.」
    out: you::Out,
    names: Option<names::Names<etcd::Etcd>>,
    passkeys: Option<passkeys::Passkeys>,
    web: Option<PathBuf>,
    /// 「[Opus 5.6] A question was asked or answered here: rns.rs brings the phone up to date.」
    asks_changed: tokio::sync::watch::Sender<()>,
    /// 「[Opus 5.6] What waits for an agent changed here: speaks.rs brings the phone up to date.」
    collected_changed: tokio::sync::watch::Sender<()>,
    /// laye's sender to Apple, for its island.
    apns: Option<apns::Apns>,
    /// 「[Opus 5.5] C, asked first of names and what is said to them.」
    c: Option<c_first::C>,
    /// 「[Opus 5.6] Who C was told signs in, and who signs what C says of them.」
    signs_at_c: Mutex<SignsAtC>,
    /// 「[Opus 5.6] What waits there on the person whose phone this laye holds.」
    kept_at_c: kept_at_c::KeptAtC,
    /// 「[Fable 5.2] The person's NATS, handed what is released.」
    carrier: Option<carried::Carrier>,
    rns: Option<asks_the_phone::Rns>,
}

/// laye, listening in front of QNTX. The handle runs it; abort it to stop.
pub async fn start(config: Config, key: Keypair) -> Result<(Front, JoinHandle<()>), Box<Error>> {
    let did = laye_peer::did_of(&key)
        .ok_or_else(|| laye_peer::error("key", "laye's key is not an ed25519 key", ""))?;
    let held = load(&config.held_at)?;
    let invited = invitations::Invitations::load(&config.invitations_at).map_err(|why| {
        laye_peer::error("invitations", "the invitations laye keeps do not read", why)
    })?;
    let listener = TcpListener::bind(config.listen).await.map_err(|e| {
        laye_peer::error(
            "listen",
            "laye does not listen",
            format!("{}: {e}", config.listen),
        )
    })?;
    let addr = listener
        .local_addr()
        .map_err(|e| laye_peer::error("listen", "laye's address is not known", e.to_string()))?;
    let client: Client<HttpConnector, Full<Bytes>> =
        Client::builder(TokioExecutor::new()).build_http();
    let names = match config.names.as_ref() {
        Some(at) => Some(names::Names {
            kept: at.etcd(client.clone())?,
            admitters: at.admitters.clone(),
        }),
        None => None,
    };
    let passkeys = match (&config.passkeys, &config.names) {
        (Some(at), Some(names)) => Some(passkeys::Passkeys::new(
            names.etcd(client.clone())?,
            at.clone(),
        )),
        (Some(_), None) => {
            return Err(laye_peer::error(
                "passkeys",
                "laye keeps passkeys in the etcd it keeps names in, and names none",
                "",
            ));
        }
        _ => None,
    };
    let web = config.web.clone().or_else(|| {
        std::env::current_exe()
            .ok()
            .and_then(|exe| Some(exe.parent()?.parent()?.join("share/laye/web")))
    });
    let apns = match config.apns.clone() {
        Some(at) => Some(
            apns::Apns::new(at)
                .map_err(|why| laye_peer::error("apns", "laye does not reach Apple", why))?,
        ),
        None => None,
    };
    let c = match config.c.as_deref() {
        Some(origin) => Some(
            c_first::C::new(origin)
                .map_err(|why| laye_peer::error("c", "laye does not reach C", why))?,
        ),
        None => None,
    };
    let carrier = match config.nats.as_ref() {
        Some(at) => Some(
            carried::Carrier::new(at, &key)
                .await
                .map_err(|why| laye_peer::error("nats", "laye does not reach NATS", why))?,
        ),
        None => None,
    };
    let rns = match config.rns.clone() {
        Some(at) => Some(
            asks_the_phone::Rns::new(at)
                .map_err(|why| laye_peer::error("rns", "laye does not reach RNS", why))?,
        ),
        None => None,
    };
    let inner = Arc::new(Inner {
        c,
        kept_at_c: kept_at_c::KeptAtC::default(),
        carrier,
        rns,
        roots: roots::Roots::governed(
            config.root_identities.clone(),
            config.governed.as_ref().map(|g| g.administrator.clone()),
        ),
        apns,
        passkeys,
        web,
        config,
        key,
        did: did.clone(),
        client,
        names,
        h2c: Client::builder(TokioExecutor::new())
            .http2_only(true)
            .build_http(),
        seen: Mutex::new(HashMap::new()),
        held: Mutex::new(held),
        issued: issuer::Issued::default(),
        invitations: invited,
        out: you::Out::default(),
        asks_changed: tokio::sync::watch::Sender::new(()),
        collected_changed: tokio::sync::watch::Sender::new(()),
        signs_at_c: Mutex::default(),
    });
    // 「[Fable 5.2] Who is root by the User is read before anybody is answered. A laye that」
    // 「[Fable 5.2] goes by the User has nobody as root until it is read once: on q, 2026-11-29,」
    // 「[Fable 5.2] etcd refused a read during a leader change four seconds after a start. So」
    // 「[Fable 5.2] such a laye asks again, for up to a minute, before it answers anybody.」
    let mut asked = 0;
    while !roots_read(&inner).await && inner.roots.by_the_user() && asked < ROOT_READS_AT_START {
        asked += 1;
        tokio::time::sleep(RETRY).await;
    }
    // 「[Opus 5.6] What was logged out is read before anybody is answered too, for as long.」
    let mut asked = 0;
    while !out_read(&inner).await && asked < ROOT_READS_AT_START {
        asked += 1;
        tokio::time::sleep(RETRY).await;
    }
    // "so the idea was always for laye to keep working even when QNTX is down"
    //
    // 「[Opus 5.5] What laye does on its own each second runs beside what it answers, never」
    // 「[Opus 5.5] before it. On q, 2026-11-30, k's tunnel stopped and laye waited on telling」
    // 「[Opus 5.5] k's Provenance, so nobody was answered: q's front door said 502 to all.」
    let ticking = inner.clone();
    let ticker = tokio::spawn(async move {
        let inner = ticking;
        let mut tick = tokio::time::interval(RETRY);
        let mut ticks: u64 = 0;
        let mut old_rows_end = false;
        loop {
            tick.tick().await;
            hand_over(&inner).await;
            ticks += 1;
            // 「[Opus 5.5] What was released for QNTX's own agent goes to QNTX.」
            if ticks.is_multiple_of(5) {
                roots_read(&inner).await;
                out_read(&inner).await;
            }
            if ticks.is_multiple_of(5)
                && let Some(keys) = &inner.passkeys
            {
                for why in hand_to_node(&inner, &keys.etcd).await {
                    eprintln!(
                        "laye-front: what was released for QNTX's agent was not handed to QNTX: {why}"
                    );
                }
            }
            if ticks.is_multiple_of(5)
                && let Some(keys) = &inner.passkeys
            {
                carry(&inner, &keys.etcd).await;
            }
            // "laye should get it's own island as well"
            if ticks.is_multiple_of(15)
                && let (Some(keys), Some(apns)) = (&inner.passkeys, &inner.apns)
            {
                let held = collected::Collections {
                    kept: &keys.etcd,
                    laye: &inner.did,
                };
                let (failed, done) = island::show(&held, apns, &inner.roots.all(), inner.rns.is_some(), now()).await;
                for why in failed {
                    eprintln!(
                        "laye-front: what waits was not shown on the island as it stands: {why}"
                    );
                }
                for why in tell_provenance(&inner, &done).await {
                    eprintln!(
                        "laye-front: what was done to a Live Activity was not told to Provenance: {why}"
                    );
                }
            }
            if ticks.is_multiple_of(5) {
                say_who_signs_in(&inner, ticks).await;
            }
            if ticks.is_multiple_of(BROUGHT_TO_C) {
                bring_to_c(&inner, &GOES_TO_C).await;
            }
            // "the problem is simple comprehension, i dont have it the way its given to me"
            // 「[Opus 5.5] Who C admitted and the names it holds are kept here too, each where this」
            // 「[Opus 5.5] laye keeps none yet, so an agent C admitted is known here by its name.」
            if ticks.is_multiple_of(BROUGHT_TO_C) {
                keep_what_c_admitted(&inner).await;
            }
            if ticks.is_multiple_of(60)
                && let Some(keys) = &inner.passkeys
            {
                let held = collected::Collections {
                    kept: &keys.etcd,
                    laye: &inner.did,
                };
                let undelivered = match &inner.carrier {
                    Some(carrier) => carrier.deliver_due(&held, now()).await,
                    None => held.deliver_due(now()).await,
                };
                for why in undelivered {
                    eprintln!("laye-front: what was collected and due was not delivered: {why}");
                }
                // 「[Opus 5.6] Until it was done whole, once: every row written since has its end.」
                if !old_rows_end {
                    let (given, failed) = old_rows::end(&keys.etcd, &inner.did, now()).await;
                    eprintln!("laye-front: {given} rows from before rows had an end were given one");
                    old_rows_end = failed.is_empty();
                    for why in failed {
                        eprintln!("laye-front: a row from before rows had an end: {why}");
                    }
                }
                for why in connectors::sweep(&keys.etcd, now()).await {
                    eprintln!("laye-front: a connector's ended code or token was not swept: {why}");
                }
            }
        }
    });
    let on_the_phone = tokio::spawn(rns::keeps_the_phone(inner.clone()));
    let speaks_on_the_phone = tokio::spawn(speaks::keeps_the_phone(inner.clone()));
    let watches_c = tokio::spawn(kept_at_c::watches(inner.clone()));
    let run = tokio::spawn(async move {
        // 「[Opus 5.5] The ticking ends with the answering.」
        let _ticker = AbortOnDrop(ticker);
        let _on_the_phone = AbortOnDrop(on_the_phone);
        let _speaks_on_the_phone = AbortOnDrop(speaks_on_the_phone);
        let _watches_c = AbortOnDrop(watches_c);
        loop {
            // 「[Opus 5.5] An accept that fails is said, and the next waits a moment: with no」
            // 「[Opus 5.5] descriptor left, accept fails at once, and asking again at once spins.」
            let stream = match listener.accept().await {
                Ok((stream, _)) => stream,
                Err(e) => {
                    eprintln!("laye-front: a connection was not accepted: {e}");
                    tokio::time::sleep(Duration::from_millis(100)).await;
                    continue;
                }
            };
            let inner = inner.clone();
            tokio::spawn(async move {
                let service = hyper::service::service_fn(move |req| {
                    let inner = inner.clone();
                    async move {
                        let (method, path) = (req.method().clone(), req.uri().path().to_string());
                        let answered = answer(&inner, req).await;
                        reported(&method, &path, &answered);
                        Ok::<_, Infallible>(answered)
                    }
                });
                // 「[Opus 5.5] HTTP/1, and HTTP/2 without TLS: gRPC is HTTP/2, and」
                // 「[Opus 5.5] arrives from the front door that ended TLS without it,」
                // 「[Opus 5.5] as QNTX takes it (server/lifecycle.go).」
                if let Err(e) = hyper_util::server::conn::auto::Builder::new(TokioExecutor::new())
                    .serve_connection_with_upgrades(TokioIo::new(stream), service)
                    .await
                {
                    eprintln!("laye-front: a connection ended: {e}");
                }
            });
        }
    });
    Ok((Front { addr, did }, run))
}

struct AbortOnDrop(tokio::task::JoinHandle<()>);

impl Drop for AbortOnDrop {
    fn drop(&mut self) {
        self.0.abort();
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn laye_of(inner: &Inner) -> issuer::Laye<'_> {
    issuer::Laye {
        issuer: &inner.config.issuer,
        did: &inner.did,
        nodes: &inner.config.nodes,
        roots: &inner.roots,
        signers: &inner.config.binding_signers,
        issued: &inner.issued,
        invitations: &inner.invitations,
        out: &inner.out,
        ceremony: &inner.config.ceremony_at,
        in_front_of: &inner.config.qntx_did,
        now: now(),
    }
}

fn host_of(parts: &hyper::http::request::Parts) -> &str {
    parts
        .headers
        .get(hyper::header::HOST)
        .and_then(|h| h.to_str().ok())
        .unwrap_or_default()
}

fn named_by(origin: &str, host: &str) -> bool {
    origin
        .split_once("://")
        .is_some_and(|(_, name)| name.trim_end_matches('/') == host)
}

// "laye decides who a person is, by one id"
/// 「[Opus 5.5] Who a request's session cookie is, at this laye: their one id, and the route」
/// 「[Opus 5.5] they came in by.」
fn session_asking(inner: &Inner, parts: &hyper::http::request::Parts) -> Result<Who, String> {
    let token = parts
        .headers
        .get_all(hyper::header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .find_map(|c| {
            c.trim()
                .strip_prefix(passkeys::SESSION_COOKIE)
                .and_then(|rest| rest.strip_prefix('='))
        })
        .ok_or(laye_said::governance::say("no-persons-session-is-presented", &[]))?;
    laye_said::sessions::of_any(&signs_here(inner), |laye| laye_said::sessions::who(token, laye, now()))
        .and_then(|who| still_in(inner, who))
}

// "a user is allowed to log out a session from there"
/// 「[Opus 5.6] A session, unless its key was logged out or its account deleted since it was issued.」
fn still_in(inner: &Inner, who: Who) -> Result<Who, String> {
    if inner.out.since(&who.key, &who.route, who.at) {
        return Err(laye_said::governance::say("the-session-was-logged-out", &[]));
    }
    Ok(who)
}

/// 「[Opus 5.6] What was logged out, read. Whether it was, or there is no etcd to read it from.」
async fn out_read(inner: &Inner) -> bool {
    let Some(keys) = &inner.passkeys else {
        return true;
    };
    match inner.out.read(&keys.etcd).await {
        Ok(()) => true,
        Err(why) => {
            eprintln!("laye-front: what was logged out was not read, and stands as it was last read: {why}");
            false
        }
    }
}

// "it's just a shame i cant do it on my phone."
/// 「[Opus 5.6] Who the session laye's app holds is (APP_SESSION), presented as a bearer: the app's」
/// 「[Opus 5.6] page is at another site than laye, so its session is no cookie.」
fn app_asking(inner: &Inner, parts: &hyper::http::request::Parts) -> Result<Who, String> {
    let token = parts
        .headers
        .get(hyper::header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .ok_or(laye_said::governance::say("no-persons-session-is-presented", &[]))?;
    laye_said::sessions::who(token.trim(), &inner.did, now())
}

// "and users and login"
/// 「[Opus 5.6] Whose sessions are taken here: this laye's own, and C's, once C said it signs people in by」
/// 「[Opus 5.6] the passkeys this laye told it.」
fn signs_here(inner: &Inner) -> Vec<String> {
    let at_c = inner.signs_at_c.lock().unwrap_or_else(|p| p.into_inner());
    std::iter::once(inner.did.clone()).chain(at_c.signs.clone()).collect()
}

/// A cookie the request carries, by name.
fn cookie_of<'a>(parts: &'a hyper::http::request::Parts, name: &str) -> Option<&'a str> {
    parts
        .headers
        .get_all(hyper::header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .find_map(|c| c.trim().strip_prefix(name)?.strip_prefix('='))
}

/// The person what is collected is shown to and acted on for: their passkey
/// session, or the session mycelia's door collected for them.
fn collecting_for(inner: &Inner, parts: &hyper::http::request::Parts) -> Result<Who, String> {
    let bearer = parts
        .headers
        .get(hyper::header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "));
    // A bearer is mycelia's door ticket, or the session laye's app holds and
    // its island presents (APP_SESSION).
    match bearer {
        Some(token) => laye_said::sessions::of_any(&signs_here(inner), |laye| {
            laye_said::sessions::door_who(token.trim(), laye, now()).or_else(|door| {
                laye_said::sessions::who(token.trim(), laye, now())
                    .map_err(|session| format!("{door}; {session}"))
            })
        })
        .and_then(|who| still_in(inner, who)),
        None => session_asking(inner, parts),
    }
}

use laye_said::door::cookie as door_cookie;
use laye_said::passkeys::cookie as session_cookie;

/// laye's page for a person, and what it asks: their passkeys and their
/// session, at laye's own name and at every origin its passkeys answer at.
async fn as_person(
    inner: &Inner,
    parts: &hyper::http::request::Parts,
    body: &[u8],
) -> Option<Response<Body>> {
    let keys = inner.passkeys.as_ref()?;
    let host = host_of(parts);
    let ours =
        named_by(&inner.config.issuer, host) || keys.at.origins.iter().any(|o| named_by(o, host));
    if !ours {
        return None;
    }
    let get = parts.method == hyper::Method::GET;
    let post = parts.method == hyper::Method::POST;
    let path = parts.uri.path();
    if get && let Some(file) = path.strip_prefix("/laye/web/") {
        return Some(web_file(inner, file));
    }
    let answered = match path {
        "/.well-known/webauthn" if get && host == keys.at.rp_id => passkeys::Answer {
            status: 200,
            body: keys.related(),
            session: None,
        },
        // "this was never the real thing"
        // "I want that page and its code gone"
        // 「[Fable 5.2] The page that stood here is gone. Its address says so to whoever a key, mycelia's」
        // 「[Fable 5.2] door or a mail still sends: LOST.md has what it did.」
        "/laye/me" if get => {
            return Some(said(
                StatusCode::GONE,
                laye_said::governance::say("the-page-for-a-person-is-gone", &[]),
            ));
        }
        // "So laye has its own island?"
        // "I havent seen it yet."
        // laye's app proves who it is with its key and the account it is
        // bound to, as at /laye/login, and holds the session it is given
        // where the island reads one (ios-common island/app/WaitsNode.swift).
        APP_SESSION if post => {
            let (login, person, level) = match laye_of(inner).proven(body) {
                Ok(proven) => proven,
                Err((status, _, text)) => {
                    return Some(json(
                        StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
                        text,
                    ));
                }
            };
            you::came_in(&laye_of(inner), &keys.etcd, body, you::At::Device).await;
            let t = now();
            let who = user_of(&keys.etcd, &person)
                .await
                .unwrap_or_else(|| person.clone());
            match passkeys::session_of(
                &who,
                &person,
                level,
                &login.did,
                &inner.did,
                &inner.key,
                t,
                passkeys::APP_SESSION_LIFE,
            ) {
                Ok(token) => passkeys::Answer {
                    status: 200,
                    body: serde_json::json!({
                        "person": person, "level": level, "session": token,
                        "until": t + passkeys::APP_SESSION_LIFE,
                    }),
                    session: Some(token),
                },
                Err(why) => passkeys::Answer {
                    status: 500,
                    body: serde_json::json!({ "error": laye_said::governance::say("the-session-was-not-signed", &[("error", &why.to_string())]) }),
                    session: None,
                },
            }
        }
        "/laye/challenge" if get => {
            let (status, _, text) = laye_of(inner).challenge();
            return Some(json(
                StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
                text,
            ));
        }
        "/laye/passkey/me" if get => match session_asking(inner, parts) {
            Ok(Who {
                route: person,
                level,
                until,
                ..
            }) => {
                let shown = shown_for(inner, keys, &person).await;
                let (user, goes_by) = user_and_name_of(&keys.etcd, &person).await;
                passkeys::Answer {
                    status: 200,
                    body: serde_json::json!({
                        "person": person, "user": user, "goes_by": goes_by,
                        "level": level, "until": until,
                        "name": shown.name, "picture": shown.picture, "account": shown.account,
                    }),
                    session: None,
                }
            }
            Err(why) => passkeys::Answer {
                status: 401,
                body: serde_json::json!({ "error": why }),
                session: None,
            },
        },
        // 「[Fable 5.2] Where the list and the routes of the User ground names differ, to a」
        // 「[Fable 5.2] root in their passkey session: what is to be the same before a laye's」
        // 「[Fable 5.2] settings stop listing roots.」
        "/laye/passkey/roots" if get => match session_asking(inner, parts) {
            Ok(Who { level, .. }) if level == issuer::ROOT => {
                roots_read(inner).await;
                let differ = inner.roots.differ();
                passkeys::Answer {
                    status: 200,
                    body: serde_json::json!({
                        "administrator": inner.roots.administrator(),
                        "by": if inner.roots.by_the_user() { "user" } else { "list" },
                        "roots": inner.roots.all(),
                        "only_listed": differ.only_listed,
                        "only_the_users": differ.only_the_users,
                    }),
                    session: None,
                }
            }
            Ok(_) => passkeys::Answer {
                status: 403,
                body: serde_json::json!({ "error": laye_said::governance::say("who-is-root-is-said-to-a", &[]) }),
                session: None,
            },
            Err(why) => passkeys::Answer {
                status: 401,
                body: serde_json::json!({ "error": why }),
                session: None,
            },
        },
        // "it means  person would have to be unique in laye as well"
        // 「[Fable 5.2] The person signed in says the name they go by at laye, once.」
        "/laye/passkey/name" if post => match session_asking(inner, parts) {
            Ok(Who { route: person, .. }) => {
                #[derive(serde::Deserialize)]
                struct Said {
                    name: String,
                }
                match serde_json::from_slice::<Said>(body) {
                    Ok(said) => match users::named(&keys.etcd, &person, &said.name).await {
                        Ok(user) => {
                            roots_read(inner).await;
                            passkeys::Answer {
                                status: 200,
                                body: serde_json::json!({ "user": user.id, "goes_by": user.name }),
                                session: None,
                            }
                        }
                        Err((status, why)) => passkeys::Answer {
                            status,
                            body: serde_json::json!({ "error": why }),
                            session: None,
                        },
                    },
                    Err(e) => passkeys::Answer {
                        status: 400,
                        body: serde_json::json!({ "error": laye_said::governance::say("a-name-is-said-as-name", &[("error", &e.to_string())]) }),
                        session: None,
                    },
                }
            }
            Err(why) => passkeys::Answer {
                status: 401,
                body: serde_json::json!({ "error": why }),
                session: None,
            },
        },
        "/laye/passkey/enrol/begin" if post => match serde_json::from_slice::<door::Login>(body) {
            Ok(login) => match laye_of(inner).first_half(&login) {
                Ok(first) => keys.enrol_begin(first, shown_in(body), now()),
                Err((status, why)) => passkeys::Answer {
                    status,
                    body: serde_json::json!({ "error": why }),
                    session: None,
                },
            },
            Err(e) => passkeys::Answer {
                status: 400,
                body: serde_json::json!({ "error": laye_said::governance::say("the-login-does-not-read", &[("error", &e.to_string())]) }),
                session: None,
            },
        },
        "/laye/passkey/enrol/finish" if post => {
            let (answer, kept) = keys.enrol_finish(body, &inner.did, &inner.key, now()).await;
            match &kept {
                Some(kept) => {
                    going_by_user(inner, answer, kept, user_kept(inner, keys, kept).await)
                }
                None => answer,
            }
        }
        "/laye/passkey/signin/begin" if post => keys.sign_in_begin(body, &inner.key, now()).await,
        "/laye/passkey/signin/finish" if post => {
            let laye = laye_of(inner);
            let (answer, kept) = keys
                .sign_in_finish(
                    body,
                    |kept| laye.still_vouched(&kept.person, &kept.level, kept.binding.as_ref()),
                    &signs_here(inner),
                    &inner.did,
                    &inner.key,
                    now(),
                )
                .await;
            match &kept {
                Some(kept) => {
                    going_by_user(inner, answer, kept, user_kept(inner, keys, kept).await)
                }
                None => answer,
            }
        }
        "/laye/device" if post => {
            let asked = issuer::form(&String::from_utf8_lossy(body));
            let field = |name: &str| asked.get(name).map_or("", |v| v.trim());
            let (status, body) = devices_of(inner, keys)
                .ask(field("did"), field("label"), now())
                .await;
            return Some(json(code(status), body.to_string()));
        }
        "/laye/device/token" if post => {
            let asked = issuer::form(&String::from_utf8_lossy(body));
            let device_code = asked.get("device_code").map_or("", |v| v.trim());
            let (status, body) = devices_of(inner, keys).token(device_code, now()).await;
            return Some(json(code(status), body.to_string()));
        }
        "/laye/device/shown" | "/laye/device/approve" => {
            // A key never says yes for a person: only their passkey session does.
            let Who {
                person,
                route,
                level,
                ..
            } = match session_asking(inner, parts) {
                Ok(who) => who,
                Err(why) => {
                    return Some(json(
                        StatusCode::UNAUTHORIZED,
                        serde_json::json!({ "error": why }).to_string(),
                    ));
                }
            };
            let devices = devices_of(inner, keys);
            let (status, body) = if path == "/laye/device/shown" && get {
                let query = issuer::form(parts.uri.query().unwrap_or_default());
                let user_code = query.get("user_code").map_or("", String::as_str);
                devices.shown(user_code, now()).await
            } else if path == "/laye/device/approve" && post {
                #[derive(Deserialize)]
                struct Asked {
                    user_code: String,
                }
                match serde_json::from_slice::<Asked>(body) {
                    Ok(asked) => {
                        devices
                            .approve(&asked.user_code, &person, &route, &level, now())
                            .await
                    }
                    Err(e) => (
                        400,
                        serde_json::json!({ "error": laye_said::governance::say("a-yes-is-user-code", &[("error", &e.to_string())]) }),
                    ),
                }
            } else {
                return None;
            };
            // 「[Opus 5.6] Said yes is yes at C as well before the page says it is done.」
            if path == "/laye/device/approve" && status == 200 {
                bring_to_c(inner, &[devices::KEYS]).await;
            }
            return Some(json(code(status), body.to_string()));
        }
        // "kept. kept bro, i want to put my finger on, and then not have to thing about it anymore"
        // 「[Opus 5.5] mycelia's door: the journey opens here, the passkey is done」
        // 「[Opus 5.5] on laye's page, and the browser goes back with a ticket.」
        // 「[Fable 5.2] That page is the door's own now (laye_said::door::PAGE).」
        "/laye/door/home" if get => {
            let query = issuer::form(parts.uri.query().unwrap_or_default());
            let door = query.get("door").map_or("", String::as_str);
            let ticket = match laye_said::door::open(&inner.key, &laye_said::door::mycelias(), door, now()) {
                Ok(ticket) => ticket,
                Err(why) => {
                    return Some(json(
                        StatusCode::UNAUTHORIZED,
                        serde_json::json!({ "error": why }).to_string(),
                    ));
                }
            };
            let mut resp = said(StatusCode::FOUND, "");
            let headers = resp.headers_mut();
            headers.insert(
                hyper::header::LOCATION,
                hyper::header::HeaderValue::from_static(laye_said::door::PAGE),
            );
            if let Ok(cookie) = hyper::header::HeaderValue::from_str(&door_cookie(Some(&ticket))) {
                headers.insert(hyper::header::SET_COOKIE, cookie);
            }
            return Some(resp);
        }
        "/laye/door/send" if post => {
            let who = match session_asking(inner, parts) {
                Ok(who) => who,
                Err(why) => {
                    return Some(json(
                        StatusCode::UNAUTHORIZED,
                        serde_json::json!({ "error": why }).to_string(),
                    ));
                }
            };
            let ticket = cookie_of(parts, laye_said::door::COOKIE).unwrap_or_default();
            let (status, body) =
                match laye_said::door::send(
                    &keys.etcd,
                    ticket,
                    &laye_said::door::Doors { to: &laye_said::door::mycelias(), begun_by: &signs_here(inner) },
                    &who,
                    &inner.did,
                    &inner.key,
                    now(),
                )
                .await
                {
                    Ok(to) => (200, serde_json::json!({ "to": to })),
                    Err((status, why)) => (status, serde_json::json!({ "error": why })),
                };
            let mut resp = json(code(status), body.to_string());
            if let Ok(cookie) = hyper::header::HeaderValue::from_str(&door_cookie(None)) {
                resp.headers_mut().insert(hyper::header::SET_COOKIE, cookie);
            }
            return Some(resp);
        }
        "/laye/door/home/result" if get => {
            let query = issuer::form(parts.uri.query().unwrap_or_default());
            let ticket = query.get("home").map_or("", String::as_str);
            let door = query.get("door").map_or("", String::as_str);
            let doors = laye_said::door::Doors { to: &laye_said::door::mycelias(), begun_by: &signs_here(inner) };
            let collected = laye_said::door::collect(&keys.etcd, ticket, door, &doors, now()).await;
            let (status, body) = match collected {
                Ok(got) => {
                    let shown = shown_for(inner, keys, &got.person).await;
                    (
                        200,
                        serde_json::json!({
                            "admitted_as": got.person,
                            "name": shown.name,
                            "picture": shown.picture,
                            "until": got.until,
                            "session": got.token,
                        }),
                    )
                }
                Err((status, why)) => (status, serde_json::json!({ "error": why })),
            };
            return Some(json(code(status), body.to_string()));
        }
        // "ag's presses go to laye"
        // 「[Opus 5.5] A press as ag makes it at the node, /api/collected/<act> with」
        // 「[Opus 5.5] {"to", ...}, is made here at /laye/collected/<act>.」
        // A press on laye's island asks under /api/, as every island's press
        // does (ios-common island/app/WaitsNode.swift): the same act.
        _ if post
            && path
                .strip_prefix("/api")
                .unwrap_or(path)
                .strip_prefix("/laye/collected/")
                .is_some_and(|act| ACTS.contains(&act)) =>
        {
            let act = path
                .strip_prefix("/api")
                .unwrap_or(path)
                .strip_prefix("/laye/collected/")
                .unwrap_or_default();
            let who = match collecting_for(inner, parts) {
                Ok(who) => who,
                Err(why) => {
                    return Some(json(
                        StatusCode::UNAUTHORIZED,
                        serde_json::json!({ "error": why }).to_string(),
                    ));
                }
            };
            let held = collected::Collections {
                kept: &keys.etcd,
                laye: &inner.did,
            };
            // "ag's presses go to laye, through a laye door for mycelia."
            // 「[Fable 5.2] ag presses here through mycelia, at /laye/collected/<act> (mycelia.d,」
            // 「[Fable 5.2] layePressUrlInto). Under /api/ laye is not told which island pressed.」
            let from = if path.starts_with("/api") { "" } else { "ag" };
            let (status, body) = act_on(inner, &held, &who, from, Some(act), body).await;
            return Some(json(code(status), body.to_string()));
        }
        // "i see the island as a way to open the App and decide in the App via its own element"
        // 「[Opus 5.5] The question the island opens the App at (island::asked_link), as the App draws it:」
        // 「[Opus 5.5] for the person it waits on, in their session. Its press is the island's, an action.」
        _ if get && path.starts_with(APP_ASKED) => {
            let who = match collecting_for(inner, parts) {
                Ok(who) => who,
                Err(why) => {
                    return Some(json(
                        StatusCode::UNAUTHORIZED,
                        serde_json::json!({ "error": why }).to_string(),
                    ));
                }
            };
            let Some((did, id)) = path
                .get(APP_ASKED.len()..)
                .and_then(|rest| rest.rsplit_once('/'))
            else {
                return Some(said(
                    StatusCode::NOT_FOUND,
                    laye_said::governance::say("a-question-is-asked-after-at-did", &[("app-asked", APP_ASKED)]),
                ));
            };
            let held = collected::Collections {
                kept: &keys.etcd,
                laye: &inner.did,
            };
            // 「[Opus 5.5] Whose it is to see is whose it is to act on (act_on).」
            if !held.theirs(did, &who.person, &who.level).await {
                return Some(said(
                    StatusCode::FORBIDDEN,
                    laye_said::governance::say("what-waits-for-is-not-s-to", &[("did", did), ("route", &who.route.to_string())]),
                ));
            }
            return Some(match held.asking(did, id).await {
                Ok(Some(c)) => match island::asked_surface(&c) {
                    Some(surface) => json(StatusCode::OK, surface.to_string()),
                    None => said(StatusCode::NOT_FOUND, laye_said::governance::say("is-no-question", &[("id", id)])),
                },
                Ok(None) => json(
                    StatusCode::GONE,
                    serde_json::json!({ "gone": laye_said::governance::say("asks-nothing-that-is-now-it-was", &[("did", did), ("id", id)]) }).to_string(),
                ),
                Err(why) => said(StatusCode::SERVICE_UNAVAILABLE, why),
            });
        }
        // "and it should be A2UI native as well"
        // 「[Opus 5.5] A press on the island is A2UI's action (renderer_to_agent), as every island」
        // 「[Opus 5.5] sends it (ios-common island/shared/WaitsPress.swift): the option it says is the act」
        // 「[Opus 5.5] on the collection its context names. A refusal is A2UI's error message, which the」
        // 「[Opus 5.5] island receives as one.」
        "/api/phones/action" if post => {
            // "i want A2UI typed sacred error throught the call chain from where it starts to whre it ends"
            // 「[Opus 5.5] What a press did not do is laye's Error, made where it broke and passed on with」
            // 「[Opus 5.5] each hop's one line, answered whole: the island receives it as it was made.」
            let who = match collecting_for(inner, parts) {
                Ok(who) => who,
                Err(why) => {
                    let failure = made(
                        401,
                        "a press on the island carries no session laye admits".into(),
                        why,
                    );
                    return Some(json(
                        StatusCode::UNAUTHORIZED,
                        answer_of(&failure).to_string(),
                    ));
                }
            };
            let (surface, act, asked) = match island::action(body) {
                Ok(read) => read,
                Err((surface, why)) => {
                    let failure = made(
                        400,
                        format!(
                            "a press on {} is no press laye said",
                            if surface.is_empty() {
                                "the island"
                            } else {
                                &surface
                            }
                        ),
                        why,
                    );
                    return Some(json(
                        StatusCode::BAD_REQUEST,
                        answer_of(&failure).to_string(),
                    ));
                }
            };
            let held = collected::Collections {
                kept: &keys.etcd,
                laye: &inner.did,
            };
            // 「[Opus 5.5] A question's press in the App is said to come from the App.」
            let pressed_in = if surface.starts_with("laye/asked/") {
                "the App"
            } else {
                "the island"
            };
            let (status, answered) = act_on(
                inner,
                &held,
                &who,
                pressed_in,
                Some(act),
                asked.to_string().as_bytes(),
            )
            .await;
            if (200..300).contains(&status) {
                // 「[Opus 5.6] Done, whatever becomes of this: what is not kept here is said, and the press stands.」
                if pressed_in == "the island"
                    && island::leaves(act)
                    && let Err(why) = island::pressed_off(&held, &who.person, now()).await
                {
                    eprintln!(
                        "laye-front: {} pressed {act}, and that their activity is off the phone was not kept: {why}",
                        who.route
                    );
                }
                return Some(json(code(status), answered.to_string()));
            }
            let failure = received_and_passed(
                "laye's act on what waits",
                &answered.to_string(),
                format!(
                    "laye took {}'s {act} on {surface} from {pressed_in}",
                    who.route
                ),
            );
            return Some(json(code(status), answer_of(&failure).to_string()));
        }
        "/api/phones" if post => {
            // The tokens Apple gave laye's app, handed in the person's session,
            // where every island hands them (ios-common island/app/WaitsTokens.swift).
            // "laye decides who a person is, by one id"
            // 「[Opus 5.5] A phone is kept under the one id, whichever way its person signed in.」
            let Who { person, .. } = match collecting_for(inner, parts) {
                Ok(who) => who,
                Err(why) => {
                    return Some(json(
                        StatusCode::UNAUTHORIZED,
                        serde_json::json!({ "error": why }).to_string(),
                    ));
                }
            };
            let handed = match serde_json::from_slice::<island::Handed>(body) {
                Ok(handed) => handed,
                Err(e) => {
                    return Some(said(
                        StatusCode::BAD_REQUEST,
                        laye_said::governance::say("a-phones-token-is-token-waits-phone", &[("error", &e.to_string())]),
                    ));
                }
            };
            let held = collected::Collections {
                kept: &keys.etcd,
                laye: &inner.did,
            };
            return Some(match island::keep(&held, &person, &handed, now()).await {
                Ok(()) => json(StatusCode::OK, String::from("{}")),
                Err(why) => said(StatusCode::BAD_REQUEST, why),
            });
        }
        "/laye/collected" | "/laye/collected/act" => {
            // "and as a human i can dial it"
            // What waits is the person's to see and to act on, in their
            // passkey session or the one mycelia's door collected for them:
            // no key does either.
            let who = match collecting_for(inner, parts) {
                Ok(who) => who,
                Err(why) => {
                    return Some(json(
                        StatusCode::UNAUTHORIZED,
                        serde_json::json!({ "error": why }).to_string(),
                    ));
                }
            };
            let held = collected::Collections {
                kept: &keys.etcd,
                laye: &inner.did,
            };
            let (status, body) = if path == "/laye/collected" && get {
                collected_for(&held, &who.person, &who.level).await
            } else if path == "/laye/collected/act" && post {
                act_on(inner, &held, &who, "laye's page", None, body).await
            } else {
                return None;
            };
            return Some(json(code(status), body.to_string()));
        }
        // "You would think that there has to be a button on the you page that lets you log out."
        you::YOU | you::LOG_OUT | you::DELETE => {
            let who = match collecting_for(inner, parts) {
                Ok(who) => who,
                Err(why) => {
                    return Some(json(StatusCode::UNAUTHORIZED, serde_json::json!({ "error": why }).to_string()));
                }
            };
            let laye = laye_of(inner);
            let (status, words) = match path {
                you::YOU if get => you::told(&laye, &keys.etcd, &who).await,
                you::LOG_OUT if post => you::log_out(&laye, &keys.etcd, &who, body).await,
                you::DELETE if post => you::delete(&laye, &keys.etcd, &who).await,
                _ => return None,
            };
            return Some(json(code(status), words.to_string()));
        }
        "/laye/person" if post => {
            // A person's name and photo, as the provider showed them: taken
            // only with a binding that is theirs, signed by a key laye trusts.
            let Who { route: person, .. } = match session_asking(inner, parts) {
                Ok(who) => who,
                Err(why) => {
                    return Some(json(
                        StatusCode::UNAUTHORIZED,
                        serde_json::json!({ "error": why }).to_string(),
                    ));
                }
            };
            let (status, words) = shown_by(inner, keys, &person, body).await;
            return Some(json(code(status), words.to_string()));
        }
        "/laye/passkey/out" if post => {
            let mut resp = json(StatusCode::OK, "{}");
            if let Ok(cookie) = hyper::header::HeaderValue::from_str(&session_cookie(None)) {
                resp.headers_mut().insert(hyper::header::SET_COOKIE, cookie);
            }
            return Some(resp);
        }
        _ => return None,
    };
    let mut resp = json(
        StatusCode::from_u16(answered.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
        answered.body.to_string(),
    );
    if let Some(token) = answered.session
        && let Ok(cookie) = hyper::header::HeaderValue::from_str(&session_cookie(Some(&token)))
    {
        resp.headers_mut().insert(hyper::header::SET_COOKIE, cookie);
    }
    Some(resp)
}

/// 「[Opus 5.5] What waits for the agents a person sees: laye-said's, as C shows it too.」
async fn collected_for(
    held: &collected::Collections<'_, etcd::Etcd>,
    person: &str,
    level: &str,
) -> (u16, serde_json::Value) {
    let seen = match held.shown_to(person, level).await {
        Ok(seen) => seen,
        Err(why) => return (503, serde_json::json!({ "error": why })),
    };
    match island::kept_for(held, person).await {
        Ok(island) => (
            200,
            serde_json::json!({ "collected": seen, "island": island }),
        ),
        Err(why) => (503, serde_json::json!({ "error": why })),
    }
}

/// Where laye hands QNTX what a person released, or what came due, for
/// QNTX's own agent (QNTX server/auth/laye_delivered.go).
const DELIVERED_TO_NODE: &str = "/auth/laye/delivered";

/// 「[Opus 5.5] laye's signature for one request to the node whose did:key is `did`.」
fn signed_for(inner: &Inner, did: &str) -> Result<String, String> {
    let t = now();
    jwt::sign(
        &inner.key,
        &jwt::Claims {
            iss: inner.did.clone(),
            sub: inner.did.clone(),
            aud: vec![did.to_string()],
            exp: t + 60,
            iat: t,
            jti: jwt::fresh_jti(),
            label: "laye".into(),
            ..Default::default()
        },
    )
    .map(|signed| format!("Signed {signed}"))
    .map_err(|e| e.to_string())
}

/// "yes, i want the live activity, its the point, an agent could know this"
///
/// 「[Opus 5.5] Each row of what was done to a Live Activity, written as laye at the node」
/// 「[Opus 5.5] QNTX-Provenance runs on. Why each one was not.」
async fn tell_provenance(inner: &Inner, rows: &[serde_json::Value]) -> Vec<String> {
    let Some(at) = &inner.config.provenance else {
        return Vec::new();
    };
    let mut failed = Vec::new();
    for row in rows {
        let signed = match signed_for(inner, &at.audience) {
            Ok(signed) => signed,
            Err(why) => {
                failed.push(why);
                continue;
            }
        };
        let Ok(req) = Request::post(format!("{}/api/attestations", at.origin))
            .header(hyper::header::AUTHORIZATION, signed)
            .header(hyper::header::CONTENT_TYPE, "application/json")
            .body(Full::new(Bytes::from(row.to_string())))
        else {
            failed.push(format!("the row for {} was not made", at.origin));
            continue;
        };
        let resp = match inner.client.request(req).await {
            Ok(resp) => resp,
            Err(e) => {
                failed.push(format!("{} did not answer: {e}", at.origin));
                continue;
            }
        };
        let status = resp.status();
        if !status.is_success() {
            let answered = resp
                .into_body()
                .collect()
                .await
                .map(|b| String::from_utf8_lossy(&b.to_bytes()).into_owned())
                .unwrap_or_default();
            failed.push(format!("{} answered {status} {answered}", at.origin));
        }
    }
    failed
}

/// 「[Fable 5.2] What was released is handed to NATS; what NATS did not take is handed again.」
/// 「[Fable 5.2] What a session took from NATS is received.」
async fn carry(inner: &Inner, etcd: &etcd::Etcd) {
    if let Some(carrier) = &inner.carrier {
        let held = collected::Collections {
            kept: etcd,
            laye: &inner.did,
        };
        let passed = carrier.pass(&held, now, |what| eprintln!("laye-front: {what}")).await;
        // 「[Opus 5.6] The log is read by nobody until something is looked for in it.」
        for why in passed.anew {
            sacred_error::report::shown(&made(500, laye_said::governance::say("not-carried", &[]), why));
        }
    }
}

/// "yeah, because right now, i dont even see the outgoing towards node agent in ag right? yeah thats fucked up as well"
///
/// Each delivery of what was collected for QNTX's own agent, handed to QNTX,
/// which runs it as the agent's turn; once QNTX took it, it is gone from the
/// news. What QNTX did not take stays, and is handed again. Why each one was
/// not handed.
async fn hand_to_node(inner: &Inner, etcd: &etcd::Etcd) -> Vec<String> {
    let all = match etcd.under(collected::NEWS).await {
        Ok(all) => all,
        Err(why) => return vec![why],
    };
    let mut failed = Vec::new();
    for (key, kv) in all {
        let Ok(news) = serde_json::from_slice::<collected::News>(&kv.value) else {
            continue;
        };
        if !news.node {
            continue;
        }
        // 「[Fable 5.2] The node laye stands in front of, or the node beside it that handed what」
        // 「[Fable 5.2] was collected: where laye.toml says that node is reached (pack_at).」
        let (origin, node) = if news.node_did.is_empty() {
            (inner.config.qntx.as_str(), inner.config.qntx_did.as_str())
        } else {
            match inner.config.pack_at.get(&news.node_did) {
                Some(origin) => (origin.as_str(), news.node_did.as_str()),
                None => {
                    failed.push(format!(
                        "{}: laye.toml says nowhere {} is reached (pack_at), so what was released for its agent stays",
                        news.to, news.node_did
                    ));
                    continue;
                }
            }
        };
        let signed = match signed_for(inner, node) {
            Ok(signed) => signed,
            Err(why) => {
                failed.push(why);
                continue;
            }
        };
        let body = serde_json::json!({
            "did": news.did, "to": news.to, "from": news.from, "says": news.note, "tasks": news.tasks,
        });
        let Ok(req) = Request::post(format!("{origin}{DELIVERED_TO_NODE}"))
            .header(hyper::header::AUTHORIZATION, signed)
            .header(hyper::header::CONTENT_TYPE, "application/json")
            .body(Full::new(Bytes::from(body.to_string())))
        else {
            failed.push(format!("the delivery to {} was not made", news.to));
            continue;
        };
        let resp = match inner.client.request(req).await {
            Ok(resp) => resp,
            Err(e) => {
                failed.push(format!("{}: QNTX at {origin} did not answer: {e}", news.to));
                continue;
            }
        };
        let status = resp.status();
        let answered = resp
            .into_body()
            .collect()
            .await
            .map(|b| String::from_utf8_lossy(&b.to_bytes()).into_owned())
            .unwrap_or_default();
        if !status.is_success() {
            failed.push(format!(
                "{}: QNTX at {origin} answered {status} {answered}",
                news.to
            ));
            continue;
        }
        if let Err(why) = etcd.txn(&[], vec![etcd::Op::Delete(key.clone())]).await {
            failed.push(format!(
                "{} was handed to QNTX and {key} stays: {why}",
                news.to
            ));
            continue;
        }
        eprintln!(
            "laye-front: what was released for {} is handed to QNTX: {answered}",
            news.to
        );
    }
    failed
}

/// Where laye asks QNTX, the primary, to write an approved reach line on a peer.
const REACH_ON_PEER: &str = "/auth/laye/reach";

/// Where laye asks QNTX, the primary, to admit an approved key on a peer.
const ADMIT_ON_PEER: &str = "/auth/laye/admit";

/// "i dont want to do it. i am pleasing begging for it to be via ag and live activity via laye"
///
/// Writes each reach line, and admits each key, among what is released, as
/// the person who released it, through the primary. Each one done says so in
/// what is delivered; one that is not stops the release, with why.
///
/// "why isnt it threaded through"
/// 「[Opus 5.5] One that is not done comes back with the status the node gave it: its」
/// 「[Opus 5.5] refusal is the node's answer, and reaches the person as the node said it.」
/// 「[Opus 5.5] 502 is only for a node that did not answer at all: a 502 is what」
/// 「[Opus 5.5] Cloudflare puts its own page over, and the node's words were lost under it.」
async fn reach_approved(
    inner: &Inner,
    held: &collected::Collections<'_, etcd::Etcd>,
    did: &str,
    ids: &[String],
    person: &str,
    by: &str,
) -> Result<(), (u16, Error)> {
    let all = held
        .all()
        .await
        .map_err(|why| (502, made(502, "what waits was not read".into(), why)))?;
    for one in all
        .into_iter()
        .filter(|c| c.did == did)
        .flat_map(|c| c.waiting)
    {
        let (path, asked, line, peer) = if let Some(reach) = one.reach.as_ref() {
            (
                REACH_ON_PEER,
                serde_json::json!({
                    "person": person, "peer": reach.peer, "path": reach.path, "to": reach.to,
                }),
                reach.line(),
                reach.peer.clone(),
            )
        } else if let Some(admit) = one.admit.as_ref() {
            (
                ADMIT_ON_PEER,
                serde_json::json!({
                    "person": person, "peer": admit.peer, "did": admit.did, "label": admit.named(),
                }),
                admit.line(),
                admit.peer.clone(),
            )
        } else {
            continue;
        };
        if !ids.is_empty() && !ids.contains(&one.id) {
            continue;
        }
        let t = now();
        let signed = jwt::sign(
            &inner.key,
            &jwt::Claims {
                iss: inner.did.clone(),
                sub: inner.did.clone(),
                aud: vec![inner.config.qntx_did.clone()],
                exp: t + 60,
                iat: t,
                jti: jwt::fresh_jti(),
                label: "laye".into(),
                ..Default::default()
            },
        )
        .map_err(|e| {
            (
                500,
                made(500, "the ask was not signed".into(), e.to_string()),
            )
        })?;
        let req = Request::post(format!("{}{path}", inner.config.qntx))
            .header(hyper::header::AUTHORIZATION, format!("Signed {signed}"))
            .header(hyper::header::CONTENT_TYPE, "application/json")
            .body(Full::new(Bytes::from(asked.to_string())))
            .map_err(|e| (500, made(500, "the ask was not made".into(), e.to_string())))?;
        let resp = inner.client.request(req).await.map_err(|e| {
            (
                502,
                made(
                    502,
                    format!("QNTX did not answer laye's ask to do {line}"),
                    e.to_string(),
                ),
            )
        })?;
        let status = resp.status();
        let answered = resp
            .into_body()
            .collect()
            .await
            .map(|b| String::from_utf8_lossy(&b.to_bytes()).into_owned())
            .unwrap_or_default();
        if !approved_is_done(path, status) {
            // "it means threaded through"
            // "each step in the thread should only say their thing, nothing more"
            // 「[Opus 5.5] What QNTX answered, passed on as it came, with laye's one line.」
            return Err((
                status.as_u16(),
                received_and_passed(
                    &format!("QNTX {path}"),
                    &answered,
                    format!("laye asked QNTX to do what {by} approved: {line}"),
                ),
            ));
        }
        eprintln!("laye-front: {by} approved {line} on {peer}, and it is done");
        held.act(
            did,
            None,
            &collected::Act::Edit {
                id: one.id.clone(),
                says: laye_said::governance::say(
                    "approved-and-done",
                    &[("by", by), ("node", &peer), ("asked", &line)],
                ),
            },
            by,
            now(),
        )
        .await
        .map_err(|failure| {
            (
                502,
                failure.pass(format!(
                    "{line} is done on {peer}, and laye did not write that down"
                )),
            )
        })?;
    }
    Ok(())
}

// "and what get's sent to sentry or anything else , is the user experience of an error,"
// "something that makes it easy for us to see and fix, because the experience being bad is immediatly clear and why"
/// 「[Fable 5.2] laye, as the layer that makes and receives Errors.」
pub(crate) static HERE: sacred_error::Origin = sacred_error::Origin::new("laye", clock);

// "i want A2UI typed sacred error throught the call chain from where it starts to whre it ends"
/// 「[Opus 5.5] Whose word an Error's code is: every Error laye makes carries A2UI's code, so each can」
/// 「[Opus 5.5] be said as A2UI's error wherever it ends.」
pub(crate) const A2UI: &str = "a2ui.org";

fn clock() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

/// 「[Opus 5.5] An Error laye makes itself, where laye is where it broke: what was not done,」
/// 「[Opus 5.5] and what was said of it.」
#[track_caller]
fn made(status: u16, title: String, why: String) -> Error {
    let severity = if status >= 500 && status != 503 {
        sacred_error::Severity::Error
    } else {
        sacred_error::Severity::Warn
    };
    let mut what = sacred_error::What::new(severity, "collected", title, why);
    // 「[Opus 5.5] What was asked wrongly is A2UI's validation failure; anything else is an act not done.」
    let reason = if status == 400 {
        "VALIDATION_FAILED"
    } else {
        "EXECUTION_ERROR"
    };
    what.code = Some(sacred_error::Code::new(A2UI, reason));
    HERE.make(what)
}

/// 「[Opus 5.5] The Error as the answer's body.」
fn answer_of(failure: &Error) -> serde_json::Value {
    serde_json::to_value(failure).unwrap_or_else(|e| {
        serde_json::json!({ "title": failure.title(), "why": format!("{} (the Error did not encode: {e})", failure.why()), "raw": format!("{failure:?}") })
    })
}

/// "it means threaded through"
/// "each step in the thread should only say their thing, nothing more"
/// 「[Fable 5.2] What `asked` answered is received as it was made and passed on with」
/// 「[Fable 5.2] laye's one line. This is every hop: receive, pass, write.」
#[track_caller]
fn received_and_passed(asked: &str, answered: &str, hop: String) -> Error {
    HERE.receive(asked, answered).pass(hop)
}

/// 「[Opus 5.5] laye's own refusals, made where laye refuses.」
fn shown(status: u16, title: String) -> (u16, serde_json::Value) {
    (status, answer_of(&made(status, title, String::new())))
}

/// 「[Opus 5.5] Whether what the node answered an approve with means it is done. A key」
/// 「[Opus 5.5] the peer already holds is done: QNTX answers its admit 409, and nothing」
/// 「[Opus 5.5] else (server/auth/admit.go). The same admit approved on each of its」
/// 「[Opus 5.5] duplicates was answered 409 after the first was done (q, 2026-11-28」
/// 「[Opus 5.5] 10:36:24), and laye called it a failure.」
fn approved_is_done(path: &str, status: StatusCode) -> bool {
    status.is_success() || (path == ADMIT_ON_PEER && status == StatusCode::CONFLICT)
}

/// What a person does with what waits for an agent.
const ACTS: [&str; 8] = [
    "into",
    "release", "hold", "later", "cancel", "edit", "choose", "next",
];

/// A person's act on what waits for one agent:
/// {"did", "act": release|hold|later|cancel|edit, "collection", "ids", "says", "until", "id"}.
/// `collection` is the one acted on; without it, each the act is of.
/// An act the path names stands for the body's, and `to` for `did`, as ag
/// asks the node (QNTX server/collected.go).
async fn act_on(
    inner: &Inner,
    held: &collected::Collections<'_, etcd::Etcd>,
    who: &Who,
    from: &str,
    named: Option<&str>,
    body: &[u8],
) -> (u16, serde_json::Value) {
    // 「[Opus 5.5] Whose it is, and who approves at a node, goes by their id. What is said」
    // 「[Opus 5.5] of them names the route they came in by, as it did.」
    let (person, level, by) = (who.person.as_str(), who.level.as_str(), who.route.as_str());
    let refused = |status: u16, why: String| shown(status, why);
    // 「[Opus 5.5] The press, read as C reads it (laye-said collected::press).」
    let (did, collection, act) = match collected::press(named, body) {
        Ok(pressed) => pressed,
        Err((status, why)) => return refused(status, why),
    };
    if !held.theirs(&did, person, level).await {
        return refused(403, laye_said::governance::say("what-waits-for-is-not-s-to", &[("did", &did.to_string()), ("route", by)]));
    }
    // A reach line asked for is written before what waits is released: the
    // asker hears that it was written, or nothing is released.
    if let collected::Act::Release { ids, .. } = &act
        && let Err((status, failure)) = reach_approved(inner, held, &did, ids, person, by).await
    {
        return (status, answer_of(&failure));
    }
    // "in truth there is always the Agent name,  and yes indeed that me a person, and in this case ROOT <-- so listen to it"
    // "and if it was via a live-activity or via ag"
    let let_go = collected::By::pressed(by, level == laye_said::sessions::ROOT, from);
    let on_a_question = matches!(act, collected::Act::Choose { .. } | collected::Act::Next)
        || held.all().await.is_ok_and(|all| {
            all.iter().any(|c| {
                c.did == did
                    && collection.as_deref().is_none_or(|id| c.id == id)
                    && c.waiting.iter().any(|s| s.asked.is_some())
            })
        });
    let acted = held
        .act(&did, collection.as_deref(), &act, let_go, now())
        .await;
    if acted.is_ok() && matches!(act, collected::Act::Release { .. }) {
        carry(inner, held.kept).await;
    }
    // 「[Opus 5.5] A press on a question is answered on the phone at once: its next option, the」
    // 「[Opus 5.5] next question, or nothing left to press.」
    if on_a_question && acted.is_ok() {
        let at = if from.is_empty() {
            String::new()
        } else {
            format!(", from {from}")
        };
        eprintln!("laye-front: {by} pressed on a question {did} asks{at}");
        shown_now(inner, held).await;
    }
    match acted {
        // One collection acted on is answered as itself, as it always was.
        Ok(mut after) if after.len() == 1 => (200, serde_json::json!(after.remove(0))),
        Ok(after) => (200, serde_json::json!({ "collected": after })),
        // 「[Opus 5.6] What laye could not keep is laye's own failure, reported as one (reported). As a」
        // 「[Opus 5.6] 409, seven presses failed on q and nothing said so (2026-12-24 20:09:27).」
        Err(failure) => {
            let status = if failure.severity() == sacred_error::Severity::Error { 500 } else { 409 };
            eprintln!("laye-front: what {by} asked of what waits for {did} is not done: {}: {}", failure.title(), failure.why());
            (
                status,
                answer_of(&failure.pass(format!("laye did what {by} asked of what waits for {did}"))),
            )
        }
    }
}

// "why do you make the user click on, if your photo doesnt show here, thing."
//
/// What a person is shown as: what laye keeps, or else what laye can find
/// itself, which it then keeps. The account is the one their passkey's
/// binding proved. The name and photo are their record at the node, asked as
/// a key they said yes to; kept, they show while the node is down too.
/// Nothing here asks the person to do anything.
async fn shown_for(inner: &Inner, keys: &passkeys::Passkeys, person: &str) -> passkeys::Shown {
    let mut shown = shown_by_route(inner, keys, person).await;
    // "its the move of User from QNTX to laye bro, so laye truly owns identity"
    // 「[Opus 5.5] One human is shown as one: what this route was never told is what another」
    // 「[Opus 5.5] route of their User was. It is not kept under this one, so it stays as it is」
    // 「[Opus 5.5] there. A name that is only the account is none a person was told by.」
    let unnamed = shown.name.is_empty() || shown.name == shown.account;
    if !unnamed && !shown.picture.is_empty() {
        return shown;
    }
    let routes = match users::reached(&keys.etcd, person).await {
        Ok(Some(user)) => user.routes(),
        Ok(None) => return shown,
        Err(why) => {
            eprintln!("laye-front: no User was read for {person}: {why}");
            return shown;
        }
    };
    let mut named = !unnamed;
    for route in routes.iter().filter(|r| r.as_str() != person) {
        let other = match passkeys::shown_of(&keys.etcd, route).await {
            Ok(Some(other)) => other,
            Ok(None) => continue,
            Err(why) => {
                eprintln!("laye-front: {why}");
                continue;
            }
        };
        if !named && !other.name.is_empty() && other.name != other.account {
            shown.name = other.name;
            named = true;
        }
        if shown.picture.is_empty() {
            shown.picture = other.picture;
        }
    }
    shown
}

/// 「[Opus 5.5] What a person is shown as by the one route that admitted them.」
async fn shown_by_route(inner: &Inner, keys: &passkeys::Passkeys, person: &str) -> passkeys::Shown {
    let mut shown = passkeys::shown_of(&keys.etcd, person)
        .await
        .ok()
        .flatten()
        .unwrap_or_default();
    if !shown.name.is_empty() && !shown.picture.is_empty() && !shown.account.is_empty() {
        return shown;
    }
    let before = shown.clone();
    if shown.account.is_empty() {
        shown.account = account_of(keys, person).await.unwrap_or_default();
    }
    if (shown.name.is_empty() || shown.picture.is_empty())
        && let Some(record) = record_of(inner, keys, person).await
    {
        let field = |name: &str| {
            record
                .get(name)
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string()
        };
        if shown.picture.is_empty() {
            shown.picture = field("picture");
        }
        if shown.name.is_empty() {
            shown.name = field("display_name");
        }
    }
    if shown.name.is_empty() {
        shown.name = shown.account.clone();
    }
    if shown != before
        && let Ok(value) = serde_json::to_vec(&shown)
        && let Err(why) = keys
            .etcd
            .txn(
                &[],
                vec![etcd::Op::Put(
                    format!("{}{person}", passkeys::PEOPLE),
                    value,
                    etcd::Stays::UntilTakenOut,
                )],
            )
            .await
    {
        eprintln!("laye-front: what {person} is shown as was not kept: {why}");
    }
    shown
}

/// The account a person's passkey was made on, as its provider names it.
async fn account_of(keys: &passkeys::Passkeys, person: &str) -> Option<String> {
    let all = keys.etcd.under(passkeys::PASSKEYS).await.ok()?;
    all.iter().find_map(|(_, kv)| {
        let kept: passkeys::Passkey = serde_json::from_slice(&kv.value).ok()?;
        let binding = kept.binding.filter(|_| kept.person == person)?;
        Some(binding.claim.handle.unwrap_or(binding.claim.canonical_id))
    })
}

/// The person's record at the node (QNTX `/i/`), asked as a key they said
/// yes to at laye. None when no such key is kept, or the node did not answer.
async fn record_of(
    inner: &Inner,
    keys: &passkeys::Passkeys,
    person: &str,
) -> Option<serde_json::Value> {
    let theirs = keys.etcd.under(devices::KEYS).await.ok()?;
    let mut key = None;
    for (at, kv) in &theirs {
        let Ok(yes) = serde_json::from_slice::<devices::Yes>(&kv.value) else {
            continue;
        };
        match laye_said::people::same(&keys.etcd, &yes.person, person).await {
            Ok(true) => {
                key = at.strip_prefix(devices::KEYS).map(str::to_string);
                break;
            }
            Ok(false) => {}
            Err(why) => eprintln!("laye-front: whether {at} is {person}'s was not read: {why}"),
        }
    }
    let key = key?;
    let resp = forward(
        inner,
        hyper::Version::HTTP_11,
        &hyper::Method::GET,
        "/i/",
        &[],
        Some(&key),
        Bytes::new(),
    )
    .await
    .ok()?;
    if resp.status() != StatusCode::OK {
        return None;
    }
    let body = resp.into_body().collect().await.ok()?.to_bytes();
    serde_json::from_slice(&body).ok()
}

/// What a person is shown as, when a page sends it beside what it asks.
fn shown_in(body: &[u8]) -> Option<passkeys::Shown> {
    let asked: serde_json::Value = serde_json::from_slice(body).ok()?;
    serde_json::from_value(asked.get("shown")?.clone()).ok()
}

/// Keeps what `person` is shown as, from the provider's answer to a ceremony
/// that proved the account `person` is.
async fn shown_by(
    inner: &Inner,
    keys: &passkeys::Passkeys,
    person: &str,
    body: &[u8],
) -> (u16, serde_json::Value) {
    #[derive(Deserialize)]
    struct Asked {
        binding: laye_me::SignedBinding,
        shown: passkeys::Shown,
    }
    let refused = |status: u16, why: String| (status, serde_json::json!({ "error": why }));
    let asked: Asked = match serde_json::from_slice(body) {
        Ok(asked) => asked,
        Err(e) => return refused(400, laye_said::governance::say("this-is-binding-shown", &[("error", &e.to_string())])),
    };
    if asked.binding.claim.canonical_id != person {
        return refused(403, laye_said::governance::say("the-account-proven-is-not", &[("person", person)]));
    }
    if asked.binding.verify().is_err()
        || !inner
            .config
            .binding_signers
            .contains(&door::hex(&asked.binding.signer_pubkey))
    {
        return refused(403, laye_said::governance::say("the-binding-is-not-signed-by-a", &[]));
    }
    let value = match serde_json::to_vec(&asked.shown) {
        Ok(value) => value,
        Err(e) => return refused(500, e.to_string()),
    };
    match keys
        .etcd
        .txn(
            &[],
            vec![etcd::Op::Put(
                format!("{}{person}", passkeys::PEOPLE),
                value,
                etcd::Stays::UntilTakenOut,
            )],
        )
        .await
    {
        Ok(_) => (200, serde_json::json!(asked.shown)),
        Err(why) => refused(503, why),
    }
}

fn code(status: u16) -> StatusCode {
    StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR)
}

/// The device flow, at the etcd passkeys are kept in; the person says yes at
/// laye's page on the first origin its passkeys answer at.
// "laye owns identity, laye owns login, laye owns A2A"
//
/// 「[Fable 5.2] The User a passkey's person is, kept: the route that admitted them and the」
/// 「[Fable 5.2] key each device derived are written onto the one User they reach. A root is」
/// 「[Fable 5.2] the human every root identity reaches. Nothing asks a User yet, so one that」
/// 「[Fable 5.2] was not kept is said here and the sign-in stands, as it stood before. The」
/// 「[Fable 5.2] User's id, when it was kept.」
async fn user_kept(
    inner: &Inner,
    keys: &passkeys::Passkeys,
    kept: &passkeys::Passkey,
) -> Option<String> {
    let same_as: Vec<String> = if kept.level == issuer::ROOT {
        inner.roots.all()
    } else {
        Vec::new()
    };
    let proven = users::Proven {
        route: &kept.person,
        binding: kept.binding.as_ref(),
        devices: &kept.owners,
        same_as: &same_as,
    };
    match users::joined(&keys.etcd, &inner.did, &proven, now()).await {
        Ok(user) => {
            // 「[Fable 5.2] A route just written onto the User ground names is root at once.」
            roots_read(inner).await;
            Some(user.id)
        }
        Err(why) => {
            eprintln!("laye-front: no User was kept for {}: {why}", kept.person);
            None
        }
    }
}

// "laye decides who a person is, by one id"
/// 「[Opus 5.5] The answer to a passkey, and its session by the id of the User the person is.」
/// 「[Opus 5.5] Where no User could be kept, the session stands by the route, as before.」
fn going_by_user(
    inner: &Inner,
    mut answer: passkeys::Answer,
    kept: &passkeys::Passkey,
    user: Option<String>,
) -> passkeys::Answer {
    if answer.session.is_some()
        && let Some(id) = user.as_deref()
    {
        match passkeys::session_of(
            id,
            &kept.person,
            &kept.level,
            "",
            &inner.did,
            &inner.key,
            now(),
            passkeys::SESSION_LIFE,
        ) {
            Ok(token) => answer.session = Some(token),
            Err(why) => eprintln!("laye-front: a session by the User {id} was not signed: {why}"),
        }
    }
    saying_user(answer, user)
}

/// 「[Fable 5.2] The answer to a passkey, with the User the person is said beside the string」
/// 「[Fable 5.2] laye keys them by: `user`, null where laye keeps none.」
fn saying_user(mut answer: passkeys::Answer, user: Option<String>) -> passkeys::Answer {
    if answer.status == 200
        && let Some(said) = answer.body.as_object_mut()
    {
        said.insert("user".into(), serde_json::json!(user));
    }
    answer
}

// "laye owns identity, laye owns login, laye owns A2A"
//
/// 「[Fable 5.2] Who a token is, to the node it was issued for or the connector's node, with」
/// 「[Fable 5.2] the User said beside the route: `user`, the id of the User the route reaches,」
/// 「[Fable 5.2] null where laye keeps none. The route is said as it was, so a node that goes」
/// 「[Fable 5.2] by it is told nothing different. An answer that is no standing token is left.」
async fn with_user(etcd: &etcd::Etcd, (status, kind, text): issuer::Said) -> issuer::Said {
    let Ok(mut said) = serde_json::from_str::<serde_json::Value>(&text) else {
        return (status, kind, text);
    };
    let route = said
        .get("sub")
        .and_then(serde_json::Value::as_str)
        .map(str::to_string);
    let stands = status == 200 && said.get("active") == Some(&serde_json::json!(true));
    if stands
        && let Some(route) = route
        && let Some(fields) = said.as_object_mut()
    {
        let user = user_of(etcd, &route).await;
        fields.insert("user".into(), serde_json::json!(user));
        return (status, kind, said.to_string());
    }
    (status, kind, text)
}

// "that laye itself laye ground institue itself has its own pbt governing itself, and you can see it on github, and that is what verified means"
//
/// 「[Fable 5.2] Who is root by the User, read: every route of the User that goes by the name」
/// 「[Fable 5.2] ground says administers this laye. Read as laye starts, every few ticks, and」
/// 「[Fable 5.2] when a User is written. An etcd that does not answer is said, and who is root」
/// 「[Fable 5.2] stands as it was last read. Whether it was read, or there was none to read.」
async fn roots_read(inner: &Inner) -> bool {
    let (Some(keys), Some(administrator)) = (&inner.passkeys, inner.roots.administrator()) else {
        return true;
    };
    // 「[Fable 5.2] While the settings still list roots, each listed route is the named User's.」
    if !inner.roots.by_the_user()
        && let Err(why) =
            users::hold_listed(&keys.etcd, administrator, inner.roots.as_listed()).await
    {
        eprintln!(
            "laye-front: a route listed as a root was not written onto the User {administrator}: {why}"
        );
    }
    match users::routes_of(&keys.etcd, administrator).await {
        Ok(routes) => {
            inner.roots.told(routes);
            true
        }
        Err(why) => {
            eprintln!(
                "laye-front: who is root by the User {administrator} was not read, and stands as it was last read: {why}"
            );
            false
        }
    }
}

/// 「[Fable 5.2] The id of the User a person is and the name they go by at laye, which is」
/// 「[Fable 5.2] empty until they said one. None where laye keeps no User for them, or could」
/// 「[Fable 5.2] not read one, which is said here.」
async fn user_and_name_of(etcd: &etcd::Etcd, person: &str) -> (Option<String>, String) {
    match users::reached(etcd, person).await {
        Ok(Some(user)) => (Some(user.id), user.name),
        Ok(None) => (None, String::new()),
        Err(why) => {
            eprintln!("laye-front: no User was read for {person}: {why}");
            (None, String::new())
        }
    }
}

/// 「[Fable 5.2] The id of the User a person is, as their route names it: none where laye」
/// 「[Fable 5.2] keeps no User for them yet, or could not read one, which is said here.」
async fn user_of(etcd: &etcd::Etcd, person: &str) -> Option<String> {
    match users::reached(etcd, person).await {
        Ok(user) => user.map(|u| u.id),
        Err(why) => {
            eprintln!("laye-front: no User was read for {person}: {why}");
            None
        }
    }
}

fn devices_of<'a>(
    inner: &'a Inner,
    keys: &'a passkeys::Passkeys,
) -> devices::Devices<'a, etcd::Etcd> {
    devices::Devices {
        kept: &keys.etcd,
        approve_at: keys.at.origins.first().map_or("", String::as_str),
        laye: &inner.did,
    }
}

/// What vitreous ships (its package.json files): the glass laye's pages wear.
const VITREOUS: [&str; 6] = [
    "vitreous/vitreous.css",
    "vitreous/glass.css",
    "vitreous/shadow.css",
    "vitreous/motion.css",
    "vitreous/hover.css",
    "vitreous/click.css",
];

/// laye's wasm, the JS that loads it, and vitreous's stylesheets, from laye-web.
fn web_file(inner: &Inner, file: &str) -> Response<Body> {
    let kind = match file {
        "laye_p2p.js" => "text/javascript",
        "laye_p2p_bg.wasm" => "application/wasm",
        _ if VITREOUS.contains(&file) => "text/css",
        _ => {
            return said(
                StatusCode::NOT_FOUND,
                laye_said::governance::say("laye-serves-its-wasm-its-js-and", &[]),
            );
        }
    };
    let Some(dir) = &inner.web else {
        return said(
            StatusCode::SERVICE_UNAVAILABLE,
            laye_said::governance::say("laye-does-not-know-where-its-wasm", &[]),
        );
    };
    match std::fs::read(dir.join(file)) {
        Ok(bytes) => {
            let mut resp = Response::new(whole(bytes));
            resp.headers_mut().insert(
                hyper::header::CONTENT_TYPE,
                hyper::header::HeaderValue::from_static(kind),
            );
            resp
        }
        Err(e) => said(
            StatusCode::SERVICE_UNAVAILABLE,
            laye_said::governance::say("layes-wasm-is-not-at", &[("dir", &dir.display().to_string()), ("error", &e.to_string())]),
        ),
    }
}

/// What laye answers itself, at its own name: where people log in. Anything
/// else, and every other name, goes on to QNTX.
fn as_laye(
    inner: &Inner,
    parts: &hyper::http::request::Parts,
    body: &[u8],
) -> Option<Response<Body>> {
    if !at_laye(inner, parts) {
        return None;
    }
    let laye = laye_of(inner);
    let get = parts.method == hyper::Method::GET;
    let post = parts.method == hyper::Method::POST;
    if get
        && let Some(at) = parts.uri.path().strip_prefix(ADDRESS_OF)
        && an_mcp_address(at)
    {
        return Some(answered(laye.its_address(at)));
    }
    let (status, kind, text) = match parts.uri.path() {
        "/.well-known/oauth-authorization-server" if get => laye.metadata(),
        "/auth/authorize" if get => laye.authorize(parts.uri.query().unwrap_or_default()),
        "/laye/challenge" if get => laye.challenge(),
        "/laye/back" if get => laye.back(parts.uri.query().unwrap_or_default()),
        "/laye/ceremony" if get => laye.proven_at(),
        "/laye/login" if post => laye.login(body),
        "/auth/token" if post => laye.token(body),
        "/auth/introspect" if post => laye.introspect(body),
        "/laye/roots" if post => laye.roots(body),
        "/laye/invitations/opened" if get => {
            laye.opened(parts.uri.query().unwrap_or_default())
        }
        "/laye/invitations" | "/laye/invitations/withdraw" | "/laye/invitations/qr" => {
            // "and i own the invites"
            // A root's own key, or a root in its passkey session at laye's page.
            let signer = match signer_of(inner, parts) {
                Ok(Some(signer)) => Some(signer),
                Ok(None) => session_asking(inner, parts)
                    .or_else(|_| app_asking(inner, parts))
                    .ok()
                    .map(|who| who.route),
                Err(why) => return Some(said(StatusCode::UNAUTHORIZED, why)),
            };
            match (parts.uri.path(), get, post) {
                ("/laye/invitations", true, _) => laye.invitations(signer.as_deref()),
                ("/laye/invitations", _, true) => laye.invite(signer.as_deref(), body),
                ("/laye/invitations/withdraw", _, true) => laye.withdraw(signer.as_deref(), body),
                // "i want both link and qr code and mail"
                ("/laye/invitations/qr", true, _) => {
                    laye.qr(signer.as_deref(), parts.uri.query().unwrap_or_default())
                }
                _ => return None,
            }
        }
        _ => return None,
    };
    Some(answered((status, kind, text)))
}

/// 「[Fable 5.2] Where a connector reads of the address it was added by (RFC 9728).」
const ADDRESS_OF: &str = "/.well-known/oauth-protected-resource";

/// 「[Opus 5.6] An address a connector is added by: the node's MCP server, a signum's, or ROOT's own of laye's.」
fn an_mcp_address(path: &str) -> bool {
    path == "/mcp"
        || path == connectors::ROOTS_ADDRESS
        || path
            .strip_prefix("/mcp/")
            .is_some_and(|namespace| !namespace.is_empty() && !namespace.contains('/'))
}

/// 「[Opus 5.6] A sign-in on laye's page, for a node or a connector, is kept as the key that browser holds.」
async fn signed_in_there(inner: &Inner, parts: &hyper::http::request::Parts, body: &[u8], answered: &Response<Body>) {
    let signed_in = parts.method == hyper::Method::POST && parts.uri.path() == "/laye/login" && answered.status() == StatusCode::OK;
    if let (true, Some(keys)) = (signed_in, &inner.passkeys) {
        you::came_in(&laye_of(inner), &keys.etcd, body, you::At::Browser).await;
    }
}

/// Whether a request is to laye's own name.
fn at_laye(inner: &Inner, parts: &hyper::http::request::Parts) -> bool {
    let host = parts
        .headers
        .get(hyper::header::HOST)
        .and_then(|h| h.to_str().ok())
        .unwrap_or_default();
    inner
        .config
        .issuer
        .split_once("://")
        .is_some_and(|(_, name)| name.trim_end_matches('/') == host)
}

/// An issuer's answer, as a response.
fn answered((status, kind, text): issuer::Said) -> Response<Body> {
    if kind == issuer::SENT_ON {
        return match hyper::header::HeaderValue::from_str(&text) {
            Ok(to) => {
                let mut resp = said(StatusCode::FOUND, text);
                resp.headers_mut().insert(hyper::header::LOCATION, to);
                resp
            }
            Err(e) => said(
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("laye did not send the browser on to {text}: {e}"),
            ),
        };
    }
    let mut resp = said(
        StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
        text,
    );
    if let Ok(kind) = hyper::header::HeaderValue::from_str(kind) {
        resp.headers_mut().insert(hyper::header::CONTENT_TYPE, kind);
    }
    resp
}

/// 「[Fable 5.2] Where laye's page asks whether a connector came, by the hash of the code」
/// 「[Fable 5.2] the sign-in screen was handed.」
const CAME_AT: &str = "/laye/connector/came/";

// "BUT I WANT LAYE TO OWN IT, LAYE IS SUPPOSED TO FALL DOWN LESS EASILY THAN QNTX"
//
/// The connectors' authorization server, at laye's own name, in the etcd laye
/// keeps passkeys in: a client laye issues for is answered here, and any
/// other goes on to the node's sign-in below (as_laye).
async fn as_connectors(
    inner: &Inner,
    parts: &hyper::http::request::Parts,
    body: &Bytes,
) -> Option<Response<Body>> {
    let keys = inner.passkeys.as_ref()?;
    if !at_laye(inner, parts) {
        return None;
    }
    let laye = laye_of(inner);
    let etcd = &keys.etcd;
    let get = parts.method == hyper::Method::GET;
    let post = parts.method == hyper::Method::POST;
    let known = |found: Result<Option<connectors::Client>, String>| match found {
        Ok(found) => found.map(Ok),
        Err(why) => Some(Err(said(
            StatusCode::SERVICE_UNAVAILABLE,
            laye_said::governance::say("laye-did-not-read-its-connectors", &[("error", &why.to_string())]),
        ))),
    };
    let answer = match parts.uri.path() {
        "/auth/authorize" if get => {
            let query = parts.uri.query().unwrap_or_default();
            let asked = issuer::form(query);
            let id = asked.get("client_id").cloned().unwrap_or_default();
            match known(connectors::client(&laye, etcd, &id).await)? {
                Ok(client) => {
                    let client = connectors::added_by(&laye, client, &asked);
                    connectors::authorize(&laye, &client, query)
                }
                Err(refused) => return Some(refused),
            }
        }
        "/laye/login" if post => {
            #[derive(Deserialize)]
            struct Journey {
                authorize: String,
            }
            let journey = serde_json::from_slice::<Journey>(body).ok()?;
            let asked = issuer::form(&journey.authorize);
            let id = asked.get("client_id").cloned().unwrap_or_default();
            match known(connectors::client(&laye, etcd, &id).await)? {
                Ok(client) => {
                    let client = connectors::added_by(&laye, client, &asked);
                    connectors::login(&laye, etcd, &client, &journey.authorize, body).await
                }
                Err(refused) => return Some(refused),
            }
        }
        // "and green when it knows its connected"
        path if get && path.starts_with(CAME_AT) => {
            let sent = path.strip_prefix(CAME_AT).unwrap_or_default();
            connectors::came(etcd, now(), sent).await
        }
        "/auth/token" if post => {
            let asked = issuer::form(&String::from_utf8_lossy(body));
            let authorization = parts
                .headers
                .get(hyper::header::AUTHORIZATION)
                .and_then(|v| v.to_str().ok());
            let (id, secret) = connectors::presented(authorization, &asked);
            let client = match known(connectors::client(&laye, etcd, &id).await)? {
                Ok(client) => client,
                Err(refused) => return Some(refused),
            };
            match connectors::token(&laye, etcd, &client, &secret, &asked).await {
                connectors::Answered::Said(answer) => answer,
                // A refresh token QNTX issued, before laye issued for the
                // connectors: QNTX answers it, as it did.
                connectors::Answered::NotLayes => {
                    let headers = passed_on(parts);
                    return Some(
                        match forward(
                            inner,
                            parts.version,
                            &parts.method,
                            "/auth/token",
                            &headers,
                            None,
                            body.clone(),
                        )
                        .await
                        {
                            Ok(resp) => resp,
                            Err(why) => said(
                                StatusCode::SERVICE_UNAVAILABLE,
                                laye_said::governance::say("qntx-did-not-answer-for-the-refresh", &[("error", &why.to_string())]),
                            ),
                        },
                    );
                }
            }
        }
        "/auth/introspect" if post => {
            with_user(etcd, connectors::introspect(&laye, etcd, body).await).await
        }
        _ => return None,
    };
    Some(answered(answer))
}

/// The key a request is signed by, when it carries a signature: checked as a
/// session's is. None is a request that carries none.
fn signer_of(inner: &Inner, parts: &hyper::http::request::Parts) -> Result<Option<String>, String> {
    match parts
        .headers
        .get(hyper::header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix(SIGNED))
    {
        Some(token) => who_signed(inner, token.trim()).map(Some),
        None => Ok(None),
    }
}

// "so everything goes to QNTX, we make nice errors to send to Sentry"
/// 「[Opus 5.5] A failure laye answered with is reported as laye's Error: every 5xx laye said itself.」
/// 「[Opus 5.5] One that carries X-QNTX-Error-Id is the node's answer passed on, and the node keeps it.」
fn reported(method: &hyper::Method, path: &str, answered: &Response<Body>) {
    let status = answered.status();
    if !status.is_server_error() || answered.headers().contains_key("x-qntx-error-id") {
        return;
    }
    let surface = path
        .trim_start_matches('/')
        .split('/')
        .next()
        .filter(|first| !first.is_empty())
        .unwrap_or("laye");
    sacred_error::report::shown(&HERE.make(sacred_error::What::new(
        sacred_error::Severity::Error,
        surface,
        format!("laye answered {status}"),
        format!("{method} {path}"),
    )));
}

fn said(status: StatusCode, words: impl Into<String>) -> Response<Body> {
    let mut resp = Response::new(whole(words.into()));
    *resp.status_mut() = status;
    resp
}

/// What is collected for the person asking, pushed as it changes, at laye's
/// own names; None for anything else.
fn watch_collected(
    inner: &Arc<Inner>,
    parts: &hyper::http::request::Parts,
) -> Option<Response<Body>> {
    let keys = inner.passkeys.as_ref()?;
    let host = host_of(parts);
    let ours =
        named_by(&inner.config.issuer, host) || keys.at.origins.iter().any(|o| named_by(o, host));
    if !ours || parts.method != hyper::Method::GET || parts.uri.path() != "/laye/collected/watch" {
        return None;
    }
    let Who { person, level, .. } = match collecting_for(inner, parts) {
        Ok(who) => who,
        Err(why) => {
            return Some(json(
                StatusCode::UNAUTHORIZED,
                serde_json::json!({ "error": why }).to_string(),
            ));
        }
    };
    let mut resp = Response::new(watched::watch(inner.clone(), person, level).boxed());
    let headers = resp.headers_mut();
    headers.insert(
        hyper::header::CONTENT_TYPE,
        hyper::header::HeaderValue::from_static("text/event-stream"),
    );
    headers.insert(
        hyper::header::CACHE_CONTROL,
        hyper::header::HeaderValue::from_static("no-store"),
    );
    Some(resp)
}

// "its the story of someone verifying they can trust laye the network they are about to join, with their agent"
// "can't we have it work in a way that we dont need to build the same parser twice?"
//
/// What ground's pbt says of a laye, as `ground laye json` writes it
/// (Ground-Code source/administers.d asData): laye reads it, and no pbt.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Governed {
    /// The laye the pbt names.
    pub url: String,
    /// The org that governs it.
    pub org: String,
    /// The person who administers that org.
    pub administrator: String,
}

/// Where laye says whether the account a name is administers it.
const ADMINISTRATOR: &str = "/laye/administrator/";

/// Whether the account a name is administers this laye, as ground says; and
/// nothing else about anyone. A laye ground said nothing of says so.
fn administers(governed: Option<&Governed>, name: &str) -> Response<Body> {
    let Some(governed) = governed else {
        return said(
            StatusCode::SERVICE_UNAVAILABLE,
            laye_said::governance::say("this-laye-was-given-nothing-ground-says", &[]),
        );
    };
    json(
        StatusCode::OK,
        serde_json::json!({ "administrator": name, "administers": governed.administrator == name })
            .to_string(),
    )
}

async fn answer(inner: &Arc<Inner>, mut req: Request<hyper::body::Incoming>) -> Response<Body> {
    // A request asking to upgrade (QNTX's page's WebSocket) is carried
    // through once both sides have switched.
    let upgrading = req
        .headers()
        .contains_key(hyper::header::UPGRADE)
        .then(|| hyper::upgrade::on(&mut req));
    let (parts, body) = req.into_parts();
    if let Some(watching) = watch_collected(inner, &parts) {
        return watching;
    }
    if parts.method == hyper::Method::GET
        && let Some(name) = parts.uri.path().strip_prefix(ADMINISTRATOR)
    {
        return administers(inner.config.governed.as_ref(), name);
    }
    let body = match body.collect().await {
        Ok(collected) => collected.to_bytes(),
        Err(e) => {
            return said(
                StatusCode::BAD_REQUEST,
                laye_said::governance::say("the-body-did-not-arrive", &[("error", &e.to_string())]),
            );
        }
    };

    if let Some(answered) = asked_of_c(inner, &parts, &body).await {
        return answered;
    }

    if let Some(answered) = asks_the_phone::asked(inner, &parts, &body).await {
        return answered;
    }

    if let Some(answered) = as_person(inner, &parts, &body).await {
        return answered;
    }

    if let Some(answered) = as_connectors(inner, &parts, &body).await {
        signed_in_there(inner, &parts, &body, &answered).await;
        return answered;
    }

    let inviting = parts.method == hyper::Method::POST && parts.uri.path() == "/laye/invitations";
    if let Some(answered) = as_laye(inner, &parts, &body) {
        signed_in_there(inner, &parts, &body, &answered).await;
        if inviting && answered.status() == StatusCode::OK {
            return mailed(inner, answered).await;
        }
        return answered;
    }

    // The card is laye's own, QNTX up or not: laye is where agents are reached.
    if is_the_card(&parts) {
        let in_front_of = itself::in_front_of(&inner.config.qntx_did, node_card(inner).await);
        return match a2a_card::card(
            origin_of(inner, &parts),
            &inner.did,
            &inner.key,
            in_front_of,
        ) {
            Ok(card) => json(StatusCode::OK, card),
            Err(why) => said(
                StatusCode::INTERNAL_SERVER_ERROR,
                laye_said::governance::say("layes-card-was-not-made", &[("error", &why.to_string())]),
            ),
        };
    }

    // laye's key, at laye's address.
    if parts.method == hyper::Method::GET && parts.uri.path() == itself::PATH {
        return json(StatusCode::OK, itself::document(&inner.did).to_string());
    }

    // Who is admitted, and the name a session holds, are laye's when it keeps
    // names: QNTX up or not.
    if let Some(names) = &inner.names
        && parts.method == hyper::Method::POST
        && matches!(parts.uri.path(), ADMIT_PATH | NAME_PATH)
    {
        return at_names(inner, names, &parts, body).await;
    }

    let presented = parts
        .headers
        .get(hyper::header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix(SIGNED))
        .map(str::trim);
    let subject = match presented {
        Some(token) => match who_signed(inner, token) {
            Ok(subject) => Some(subject),
            Err(why) => return said(StatusCode::UNAUTHORIZED, why),
        },
        None => None,
    };

    let path = parts
        .uri
        .path_and_query()
        .map(|p| p.as_str().to_string())
        .unwrap_or_else(|| "/".into());

    // A session's own signature is laye's to read, and goes no further: laye
    // says who it is in its place. Any other credential is QNTX's own, a
    // session QNTX made and checks itself (QNTX-Web ts/client/session.ts),
    // and is handed on as it came. Taken away, every request of a person
    // logged in at QNTX reached it as a stranger, and their app asked them
    // to log in, again and again.
    let headers = passed_on(&parts);

    // "laye owning collections, with the island in laye."
    // What a person's connector says to a session arrives at QNTX, which
    // hands it here, signed as itself: it is collected, and goes when the
    // person releases it.
    if let (Some(keys), Some(subject)) = (&inner.passkeys, subject.as_deref())
        && collects_here(inner, subject)
        && parts.method == hyper::Method::POST
        && parts.uri.path() == CONNECTOR_SAID
    {
        return connector_said(inner, keys, subject, &body).await;
    }

    // "but what ChatGPT or anyone should receive is an easy way to check later what the result is no?"
    // 「[Fable 5.2] The node that ran the turn a released say became says how it ended, signed」
    // 「[Fable 5.2] as itself: it is kept on the say's Task, where whoever said it asks.」
    if let (Some(keys), Some(subject)) = (&inner.passkeys, subject.as_deref())
        && collects_here(inner, subject)
        && parts.method == hyper::Method::POST
        && parts.uri.path() == TURNED
    {
        return turned(inner, keys, &body).await;
    }

    // "but what ChatGPT or anyone should receive is an easy way to check later what the result is no?"
    // 「[Fable 5.2] Whoever said something through a connector asks the node after its Task, and」
    // 「[Fable 5.2] the node, which keeps none of what laye collected, asks here, signed as」
    // 「[Fable 5.2] itself. laye answers from what it keeps.」
    if let (Some(keys), Some(subject)) = (&inner.passkeys, subject.as_deref())
        && collects_here(inner, subject)
        && parts.method == hyper::Method::POST
        && parts.uri.path() == TASK_ASKED
    {
        return task_asked(inner, keys, &body).await;
    }

    // 「[Opus 5.5] A person the node admitted holds the node's session, which laye does not」
    // 「[Opus 5.5] read: the node asks what waits for them, and presses for them, signed as」
    // 「[Opus 5.5] itself.」
    if let (Some(keys), Some(subject)) = (&inner.passkeys, subject.as_deref())
        && collects_here(inner, subject)
        && parts.method == hyper::Method::POST
        && let Some(act) = asked_for_a_person(parts.uri.path())
    {
        return for_a_person(inner, keys, act, &body).await;
    }

    // "SESSION CANT REACH, IT NEEDS REACH LINE(S), IT GETS IN FRONT OF MY VIA AG OR LIVE ACTIVITY AS SOMETHING TO APPROVE,"
    // A node that refused a request for reach hands laye what it lacked,
    // signed as itself: it waits in the person's pack.
    if let (Some(keys), Some(subject)) = (&inner.passkeys, subject.as_deref())
        && (subject == inner.config.qntx_did
            || inner.config.pack_nodes.iter().any(|n| n == subject))
        && parts.method == hyper::Method::POST
        && parts.uri.path() == REACH_LACKED
    {
        return reach_lacked(inner, keys, subject, &body).await;
    }

    // "CAN WE PLEASE STOP EXPECTING AN AGENT TO REQUEST IT OWN PERMISSIONS AND ALSO BE PERFECT?"
    // A node that holds nothing for a key that signed for it hands laye the
    // key, signed as itself: admitting it waits in its ROOT's pack.
    if let (Some(keys), Some(subject)) = (&inner.passkeys, subject.as_deref())
        && (subject == inner.config.qntx_did
            || inner.config.pack_nodes.iter().any(|n| n == subject))
        && parts.method == hyper::Method::POST
        && parts.uri.path() == KEY_UNKNOWN
    {
        return key_unknown(inner, keys, subject, &body).await;
    }

    // "it arrives to me on my phone / via laye / as a live activity / and i answer from my phone"
    // 「[Opus 5.5] A session asks its person, by its own key, and asks after the answer the same」
    // 「[Opus 5.5] way: laye's, QNTX up or not.」
    if let (Some(keys), Some(subject)) = (&inner.passkeys, subject.as_deref())
        && let Some(rest) = parts.uri.path().strip_prefix(ASKED_PATH)
    {
        return asked(inner, keys, subject, &parts.method, rest, &body).await;
    }

    // What an agent says to an agent, its Task, and the row it is delivered
    // on are laye's when it keeps passkeys: QNTX up or not.
    if let (Some(keys), Some(subject)) = (&inner.passkeys, subject.as_deref())
        && let Some(answered) = as_collections(inner, keys, &parts, &body, subject, &headers).await
    {
        return answered;
    }

    if let Some(upgrading) = upgrading {
        return carry_upgrade(
            inner,
            &parts.method,
            &path,
            &headers,
            subject.as_deref(),
            upgrading,
        )
        .await;
    }

    match forward(
        inner,
        parts.version,
        &parts.method,
        &path,
        &headers,
        subject.as_deref(),
        body.clone(),
    )
    .await
    {
        Ok(mut resp) => {
            // "laye owns identity, laye owns login, laye owns A2A"
            // 「[Fable 5.2] The node asks an unsigned connector who it is, and says where the node」
            // 「[Fable 5.2] is. Added at laye's own name, the connector is told of that address.」
            if resp.status() == StatusCode::UNAUTHORIZED
                && at_laye(inner, &parts)
                && an_mcp_address(parts.uri.path())
            {
                let told = format!(
                    "Bearer resource_metadata=\"{}{ADDRESS_OF}{}\"",
                    inner.config.issuer.trim_end_matches('/'),
                    parts.uri.path()
                );
                match hyper::header::HeaderValue::from_str(&told) {
                    Ok(told) => {
                        resp.headers_mut()
                            .insert(hyper::header::WWW_AUTHENTICATE, told);
                    }
                    Err(e) => {
                        eprintln!("laye-front: {told} is no header, and the node's own stands: {e}")
                    }
                }
            }
            resp
        }
        Err(why) => {
            let send = (parts.method == hyper::Method::POST)
                .then(|| a2a_spoken::send_of(&path, &body))
                .flatten();
            match (subject, send) {
                (Some(subject), Some(send)) => keep(inner, path, headers, subject, &body, &send),
                _ if is_grpc(&parts) => unavailable_over_grpc(&why),
                _ => said(
                    StatusCode::SERVICE_UNAVAILABLE,
                    laye_said::governance::say("qntx-did-not-answer-and-laye-is", &[("error", &why.to_string())]),
                ),
            }
        }
    }
}

/// Where a key the person said yes to admits a session's key (QNTX's
/// `/auth/admit`).
const ADMIT_PATH: &str = "/auth/admit";
/// Where a session names itself (QNTX's `i name`).
const NAME_PATH: &str = "/i/name";

/// An admission or a naming, answered by laye from what it keeps. What laye
/// gave is then handed to QNTX as every kept request is, so QNTX knows it too.
async fn at_names(
    inner: &Inner,
    names: &names::Names<etcd::Etcd>,
    parts: &hyper::http::request::Parts,
    body: Bytes,
) -> Response<Body> {
    let signer = match signer_of(inner, parts) {
        Ok(Some(signer)) => signer,
        Ok(None) => {
            return said(
                StatusCode::UNAUTHORIZED,
                laye_said::governance::say("only-as-itself", &[]),
            );
        }
        Err(why) => return said(StatusCode::UNAUTHORIZED, why),
    };
    let path = parts.uri.path();
    let (status, words) = if path == ADMIT_PATH {
        let asked = issuer::form(&String::from_utf8_lossy(&body));
        let field = |name: &str| asked.get(name).map_or("", |v| v.trim());
        names
            .admit(&signer, field("did"), field("label"), now())
            .await
    } else {
        #[derive(Deserialize)]
        struct Asked {
            name: String,
            #[serde(default)]
            given: Option<String>,
        }
        match serde_json::from_slice::<Asked>(&body) {
            Ok(asked) => {
                names
                    .name(&signer, &asked.name, asked.given.as_deref(), now())
                    .await
            }
            Err(e) => (
                400,
                laye_said::governance::say("a-name-is-asked-for-as-name", &[("error", &e.to_string())]),
            ),
        }
    };
    // An admission laye already holds (409) is told too: it may have been made
    // at another laye on the same etcd, and this QNTX not told of it.
    if status == 200 || (status == 409 && path == ADMIT_PATH) {
        let told = Held {
            path: path.to_string(),
            headers: passed_on(parts),
            body: B64.encode(&body),
            subject: signer,
        };
        if let Err(why) = hold(inner, told) {
            eprintln!("laye-front: QNTX will not be told of {path}: {why}");
        }
    }
    let status = StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    if status == StatusCode::OK {
        json(status, words)
    } else {
        said(status, words)
    }
}

// "so comms stay online, even when working on a QNTX heavily"
/// 「[Opus 5.5] What a key says of names, or to a name, answered by C when C holds it.」
/// 「[Opus 5.5] An admission or a name C gave is told to QNTX as one given here is.」
async fn asked_of_c(
    inner: &Inner,
    parts: &hyper::http::request::Parts,
    body: &Bytes,
) -> Option<Response<Body>> {
    let c = inner.c.as_ref()?;
    let path = parts.uri.path();
    let signed = parts
        .headers
        .get(hyper::header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.starts_with(SIGNED));
    if !signed
        || !c_first::asked_of_c(&parts.method, path)
        || c_first::handed_on_by_c(&parts.headers)
    {
        return None;
    }
    let full = parts.uri.path_and_query().map_or(path, |p| p.as_str());
    let answered = match c
        .ask(&parts.method, full, &parts.headers, body.clone())
        .await
    {
        Ok(Some(answered)) => answered,
        Ok(None) => return None,
        Err(why) => {
            eprintln!("laye-front: C was not asked {path}, laye answers it: {why}");
            return None;
        }
    };
    if answered.status == StatusCode::OK && matches!(path, ADMIT_PATH | NAME_PATH) {
        match signer_of(inner, parts) {
            Ok(Some(subject)) => {
                let told = Held {
                    path: path.to_string(),
                    headers: passed_on(parts),
                    body: B64.encode(body),
                    subject,
                };
                if let Err(why) = hold(inner, told) {
                    eprintln!("laye-front: QNTX will not be told of {path}: {why}");
                }
            }
            Ok(None) => {}
            Err(why) => eprintln!("laye-front: QNTX will not be told of {path}: {why}"),
        }
    }
    let mut resp = Response::new(whole(answered.body));
    *resp.status_mut() = answered.status;
    if let Some(kind) = answered.content_type
        && let Ok(kind) = hyper::header::HeaderValue::from_str(&kind)
    {
        resp.headers_mut().insert(hyper::header::CONTENT_TYPE, kind);
    }
    Some(resp)
}

/// A2A 1.0 over HTTP+JSON, beneath a tenant: `/a2a/<Name>/<rest>`.
fn at_a_name(path: &str) -> Option<(&str, &str)> {
    let rest = path.strip_prefix("/a2a/")?;
    let (name, rest) = rest.split_once('/')?;
    (!name.is_empty() && !name.contains('.')).then_some((name, rest))
}

/// The agent holding a name at laye: its DID and the name as it holds it.
async fn named(etcd: &etcd::Etcd, name: &str) -> Result<Option<(String, String)>, String> {
    let name = name.replace("%20", " ");
    let Some(kv) = etcd
        .get(&format!("/names/{}", name.to_ascii_lowercase()))
        .await?
    else {
        return Ok(None);
    };
    let held: serde_json::Value = serde_json::from_slice(&kv.value)
        .map_err(|e| laye_said::governance::say("the-name-does-not-read", &[("name", &name.to_string()), ("error", &e.to_string())]))?;
    Ok(held.get("did").and_then(|d| d.as_str()).map(|did| {
        let called = held
            .get("name")
            .and_then(|n| n.as_str())
            .unwrap_or(&name)
            .to_string();
        (did.to_string(), called)
    }))
}

/// 「[Opus 5.5] A Task laye answers with, in A2A 1.0's ProtoJSON: laye-said's, as C answers too.」
fn task_json(t: &collected::Tasked) -> serde_json::Value {
    t.a2a()
}

/// 「[Opus 5.5] Where laye's app is given a session for its key (app/web/laye.ts).」
pub const APP_SESSION: &str = "/laye/session";

/// Where a node hands the reach a refused request lacked (QNTX server/out_of_reach.go).
pub const REACH_LACKED: &str = "/laye/pack/reach";

/// The reach a refused request lacked, as the node that refused it says.
#[derive(Deserialize)]
struct Lacked {
    node_did: String,
    #[serde(default)]
    node: String,
    path: String,
    to: String,
    asker_did: String,
    #[serde(default)]
    asker: String,
    person: String,
}

/// Puts what a refused request lacked into its person's pack.
async fn reach_lacked(
    inner: &Inner,
    keys: &passkeys::Passkeys,
    signer: &str,
    body: &Bytes,
) -> Response<Body> {
    let lacked = match serde_json::from_slice::<Lacked>(body) {
        Ok(l)
            if !l.path.is_empty()
                && !l.to.is_empty()
                && !l.asker_did.is_empty()
                && !l.person.is_empty() =>
        {
            l
        }
        Ok(_) => {
            return said(
                StatusCode::BAD_REQUEST,
                laye_said::governance::say("path-to-asker-did-and-person-are", &[]),
            );
        }
        Err(e) => {
            return said(
                StatusCode::BAD_REQUEST,
                laye_said::governance::say("not-what-a-refusal-lacked", &[("error", &e.to_string())]),
            );
        }
    };
    // A node speaks for its own refusals, and no other node's.
    if lacked.node_did != signer {
        return said(
            StatusCode::FORBIDDEN,
            laye_said::governance::say("hands-what-refused", &[("signer", signer), ("node-did", &lacked.node_did.to_string())]),
        );
    }
    let held = collected::Collections {
        kept: &keys.etcd,
        laye: &inner.did,
    };
    let node = if lacked.node.is_empty() {
        lacked.node_did.clone()
    } else {
        lacked.node
    };
    // "raw did sessions should be demanded to have a name before they can even think of spamming me"
    // 「[Opus 5.5] As a key to admit is (asked_by): a person was asked whether a bare did:key may reach」
    // 「[Opus 5.5] humans looked on k (2026-12-19).」
    let asker = match who_asks(&held, &lacked.asker_did, &lacked.asker).await {
        Ok(asker) => asker,
        Err(refused) => return refused,
    };
    let reach = collected::Ask::Reach(collected::Reach {
        peer: lacked.node_did,
        path: lacked.path,
        to: lacked.to,
    });
    match held
        .lacked(
            &reach,
            &node,
            &lacked.asker_did,
            &asker,
            &lacked.person,
            now(),
        )
        .await
    {
        Ok(put) => json(
            StatusCode::OK,
            serde_json::json!({ "put": put }).to_string(),
        ),
        Err(why) => said(StatusCode::SERVICE_UNAVAILABLE, why),
    }
}

/// Where a node hands a key it holds nothing for (QNTX server/unknown_key.go).
pub const KEY_UNKNOWN: &str = "/laye/pack/admit";

// "and a name can always be given, no request needed for it"
// "raw did sessions should be demanded to have a name before they can even think of spamming me"
/// 「[Opus 5.5] The name a key to admit is put before a person by: what laye calls it, else」
/// 「[Opus 5.5] what the node handed. A key that has given no name is put before nobody, and」
/// 「[Opus 5.5] the node is told why, to say where the key's refusal is said.」
fn asked_by(called: &str, did: &str, handed: &str) -> Result<String, String> {
    if called != did && !called.trim().is_empty() {
        return Ok(called.to_string());
    }
    if !handed.trim().is_empty() {
        return Ok(handed.trim().to_string());
    }
    Err(laye_said::governance::say("gave-no-name", &[("did", did)]))
}

/// 「[Opus 5.5] Who asks, by the name a person is shown (asked_by), or the answer to a node that」
/// 「[Opus 5.5] handed a key with none.」
async fn who_asks(
    held: &collected::Collections<'_, etcd::Etcd>,
    did: &str,
    handed: &str,
) -> Result<String, Response<Body>> {
    let called = held
        .called(did)
        .await
        .map_err(|why| said(StatusCode::SERVICE_UNAVAILABLE, why))?;
    asked_by(&called, did, handed).map_err(|why| said(StatusCode::UNPROCESSABLE_ENTITY, why))
}

/// A key a node holds nothing for, as the node says.
#[derive(Deserialize)]
struct Unknown {
    node_did: String,
    #[serde(default)]
    node: String,
    did: String,
    #[serde(default)]
    label: String,
    person: String,
}

/// Puts admitting a key into its node's ROOT's pack.
async fn key_unknown(
    inner: &Inner,
    keys: &passkeys::Passkeys,
    signer: &str,
    body: &Bytes,
) -> Response<Body> {
    let unknown = match serde_json::from_slice::<Unknown>(body) {
        Ok(u) if !u.did.is_empty() && !u.person.is_empty() => u,
        Ok(_) => return said(StatusCode::BAD_REQUEST, laye_said::governance::say("did-and-person-are-each-named", &[])),
        Err(e) => {
            return said(
                StatusCode::BAD_REQUEST,
                laye_said::governance::say("not-a-key-a-node-holds-nothing", &[("error", &e.to_string())]),
            );
        }
    };
    // A node speaks for its own keys, and no other node's.
    if unknown.node_did != signer {
        return said(
            StatusCode::FORBIDDEN,
            laye_said::governance::say("hands-what-holds-nothing-for", &[("signer", signer), ("node-did", &unknown.node_did.to_string())]),
        );
    }
    let held = collected::Collections {
        kept: &keys.etcd,
        laye: &inner.did,
    };
    let node = if unknown.node.is_empty() {
        unknown.node_did.clone()
    } else {
        unknown.node
    };
    // "why isnt name laye's"
    // 「[Opus 5.5] The key is named by laye, from what it holds of it; what the node handed」
    // 「[Opus 5.5] stands only where laye holds no name.」
    let label = match who_asks(&held, &unknown.did, &unknown.label).await {
        Ok(label) => label,
        Err(refused) => return refused,
    };
    let asker = label.clone();
    let admit = collected::Ask::Admit(collected::Admit {
        peer: unknown.node_did,
        did: unknown.did.clone(),
        label,
    });
    match held
        .lacked(&admit, &node, &unknown.did, &asker, &unknown.person, now())
        .await
    {
        Ok(put) => json(
            StatusCode::OK,
            serde_json::json!({ "put": put }).to_string(),
        ),
        Err(why) => said(StatusCode::SERVICE_UNAVAILABLE, why),
    }
}

// "laye decides who a person is, by one id"
// "yes, i want to reach any agent from anywhere"
/// 「[Opus 5.5] Which User each route reaches is brought to C, so one human is one person there too.」
/// 「[Opus 5.6] And which keys a person said yes to: C lets a session have a name when such a key asks, and」
/// 「[Opus 5.6] knows of a yes only what is brought to it.」
const GOES_TO_C: [&str; 2] = [users::ROUTES, devices::KEYS];

/// 「[Opus 5.6] Hands C what is kept under each of these. C keeps only what it holds none of yet.」
async fn bring_to_c(inner: &Inner, these: &[&str]) {
    let (Some(c), Some(keys)) = (&inner.c, &inner.passkeys) else {
        return;
    };
    for under in these {
        let kvs = match keys.etcd.under(under).await {
            Ok(kvs) if kvs.is_empty() => continue,
            Ok(kvs) => kvs,
            Err(why) => {
                eprintln!("laye-front: {under} was not read to bring to C: {why}");
                continue;
            }
        };
        let brought = kvs
            .into_iter()
            .filter_map(|(key, kv)| match String::from_utf8(kv.value) {
                Ok(value) => Some((key, value)),
                Err(why) => {
                    eprintln!("laye-front: {key} does not read, and is not brought to C: {why}");
                    None
                }
            })
            .collect();
        match c.bring(&inner.key, &inner.did, &brought, now()).await {
            Ok(said) => eprintln!("laye-front: {under} brought to C: {said}"),
            Err(why) => eprintln!("laye-front: {under} was not brought to C: {why}"),
        }
    }
}

// "and users and login"
/// 「[Opus 5.6] Says C who signs in, whole, within seconds of it changing here: somebody no longer let in」
/// 「[Opus 5.6] here is not signed in there either. Unchanged, it is said again each hour. Not taken, it is」
/// 「[Opus 5.6] said again after BROUGHT_TO_C.」
async fn say_who_signs_in(inner: &Inner, tick: u64) {
    let (Some(c), Some(keys)) = (&inner.c, &inner.passkeys) else {
        return;
    };
    let laye = laye_of(inner);
    let mut these = match keys
        .let_in(|kept| laye.still_vouched(&kept.person, &kept.level, kept.binding.as_ref()))
        .await
    {
        Ok(these) if these.is_empty() => return,
        Ok(these) => these,
        Err(why) => {
            eprintln!("laye-front: who signs in at C was not read: {why}");
            return;
        }
    };
    // 「[Opus 5.6] And what each is shown as, as it is kept here: C asks no node for it.」
    for kept in these.values_mut() {
        let mut shown = match passkeys::shown_of(&keys.etcd, &kept.person).await {
            Ok(shown) => shown.unwrap_or_default(),
            Err(why) => {
                eprintln!("laye-front: who signs in at C was not read: {why}");
                return;
            }
        };
        shown.goes_by = user_and_name_of(&keys.etcd, &kept.person).await.1;
        kept.shown = Some(shown);
    }
    let said = match serde_json::to_vec(&these) {
        Ok(said) => said,
        Err(why) => {
            eprintln!("laye-front: who signs in at C was not written: {why}");
            return;
        }
    };
    if !inner.signs_at_c.lock().unwrap_or_else(|p| p.into_inner()).is_said_now(&said, tick) {
        return;
    }
    match c.let_in(&inner.key, &inner.did, &said, now()).await {
        Ok(signs) => {
            eprintln!("laye-front: C signs in {} passkeys, as {signs}", these.len());
            let mut at_c = inner.signs_at_c.lock().unwrap_or_else(|p| p.into_inner());
            *at_c = SignsAtC { signs: Some(signs), told: said, again: tick + SAID_AGAIN };
        }
        Err(why) => eprintln!("laye-front: C was not told who signs in: {why}"),
    }
}

// "the problem is simple comprehension, i dont have it the way its given to me"
/// 「[Opus 5.5] Who C admitted and the names it holds are kept here too (names as_c_holds), so an」
/// 「[Opus 5.5] agent C admitted is known here by its name. False where there is no C, or C was not」
/// 「[Opus 5.5] reached.」
async fn keep_what_c_admitted(inner: &Inner) -> bool {
    let (Some(c), Some(names)) = (&inner.c, &inner.names) else {
        return false;
    };
    match c.admitted(&inner.key, &inner.did, now()).await {
        Ok(handed) => {
            match names.as_c_holds(&handed).await {
                Ok((kept, already)) => eprintln!(
                    "laye-front: what C admitted is kept here: {{\"already\":{already},\"kept\":{kept}}}"
                ),
                Err(why) => {
                    eprintln!("laye-front: what C admitted was not kept: {why}");
                    return false;
                }
            }
            true
        }
        Err(why) => {
            eprintln!("laye-front: what C admitted was not taken: {why}");
            false
        }
    }
}

/// 「[Opus 5.5] Where a session asks its person (POST), asks after the answer (GET /<id>), and」
/// 「[Opus 5.5] says its terminal took the answer first (POST /<id>/answered) (Ground-Code source/asked.d).」
pub const ASKED_PATH: &str = "/laye/asked";

/// 「[Opus 5.5] Where the App asks after the question it was opened at: <did>/<id> after it.」
pub const APP_ASKED: &str = "/api/laye/asked/";

/// 「[Opus 5.5] What a session asks: AskUserQuestion's input, of which laye reads the questions.」
#[derive(Deserialize)]
struct Asking {
    questions: Vec<collected::Question>,
    // "the provenance line being accurate in it is important to me."
    /// 「[Opus 5.5] Beside AskUserQuestion's input, what the session hands with it (ground asked.d): its provenance line」
    /// 「[Opus 5.5] before the turn it asks in, and the last of what was said, which the App draws above the question.」
    #[serde(default)]
    line: String,
    #[serde(default)]
    said: Vec<collected::Spoken>,
}

// "the next time i will be randomly facing a multiple choice question in a terminal screen in tmux on my laptop, while i am somewhere else"
// "it arrives to me on my phone / via laye / as a live activity / and i answer from my phone"
/// 「[Opus 5.5] A session's question to its person: kept for them and shown on their phone at」
/// 「[Opus 5.5] once; what became of it; or that its terminal answered it.」
async fn asked(
    inner: &Inner,
    keys: &passkeys::Passkeys,
    subject: &str,
    method: &hyper::Method,
    rest: &str,
    body: &Bytes,
) -> Response<Body> {
    let held = collected::Collections {
        kept: &keys.etcd,
        laye: &inner.did,
    };
    let post = *method == hyper::Method::POST;
    let get = *method == hyper::Method::GET;
    match rest
        .strip_prefix('/')
        .map(|r| r.split_once('/').unwrap_or((r, "")))
    {
        None if post && rest.is_empty() => {}
        Some((id, "")) if get && !id.is_empty() => {
            return match held.asked_now(subject, id).await {
                Ok(Some(mut now)) => {
                    // "control is hidden from me"
                    // 「[Fable 5.2] A question the phone does not show as it should says so to the session that waits on it.」
                    if now.get("state").and_then(|s| s.as_str()) == Some("waiting") {
                        match rns::refusal(inner, &keys.etcd, id).await {
                            Ok(Some(said)) => now["phone"] = serde_json::Value::String(said),
                            Ok(None) => {}
                            Err(why) => now["phone"] = serde_json::Value::String(why),
                        }
                    }
                    json(StatusCode::OK, now.to_string())
                }
                Ok(None) => said(
                    StatusCode::NOT_FOUND,
                    laye_said::governance::say("asked-nothing-at-laye-that-is", &[("subject", subject), ("id", id)]),
                ),
                Err(why) => said(StatusCode::SERVICE_UNAVAILABLE, why),
            };
        }
        // 「[Opus 5.5] The session's terminal took the answer first: the phone no longer shows it.」
        Some((id, "answered")) if post && !id.is_empty() => {
            #[derive(Deserialize)]
            struct Here {
                #[serde(default)]
                answers: serde_json::Map<String, serde_json::Value>,
            }
            let here = match serde_json::from_slice::<Here>(body) {
                Ok(here) => here,
                Err(e) => {
                    return said(
                        StatusCode::BAD_REQUEST,
                        laye_said::governance::say("what-the-terminal-answered-is-answers", &[("error", &e.to_string())]),
                    );
                }
            };
            let became = if here.answers.is_empty() {
                "is no longer waited for, and has no answer"
            } else {
                "was answered in its terminal"
            };
            return match held.asked_here(subject, id, here.answers, now()).await {
                Ok(true) => {
                    eprintln!(
                        "laye-front: {subject}'s question {id} {became}: the phone no longer shows it"
                    );
                    shown_now(inner, &held).await;
                    json(
                        StatusCode::OK,
                        serde_json::json!({ "answered": id }).to_string(),
                    )
                }
                Ok(false) => said(
                    StatusCode::NOT_FOUND,
                    laye_said::governance::say("asks-nothing-at-laye-that-is", &[("subject", subject), ("id", id)]),
                ),
                Err(why) => said(StatusCode::SERVICE_UNAVAILABLE, why),
            };
        }
        _ => {
            return said(
                StatusCode::NOT_FOUND,
                laye_said::governance::say("is-asked-with-post-and-what-became", &[("asked-path", ASKED_PATH)]),
            );
        }
    }
    // 「[Opus 5.5] C admits sessions, and what it admitted is kept here every BROUGHT_TO_C ticks. On」
    // 「[Opus 5.5] 2026-12-14 a session asked 30 s after it started, before that, and was answered 403:」
    // 「[Opus 5.5] a session that is not admitted here yet is asked of C at once.」
    let admitted = match held.admitted(subject).await {
        Ok(false) if keep_what_c_admitted(inner).await => held.admitted(subject).await,
        other => other,
    };
    match admitted {
        Ok(true) => {}
        Ok(false) => {
            return said(
                StatusCode::FORBIDDEN,
                laye_said::governance::say("no-person-to-ask", &[("did", subject)]),
            );
        }
        Err(why) => return said(StatusCode::SERVICE_UNAVAILABLE, why),
    }
    let questions = match serde_json::from_slice::<Asking>(body)
        .map_err(|e| laye_said::governance::say("what-is-asked-is-askuserquestions-input-with", &[("error", &e.to_string())]))
        .and_then(|a| {
            collected::Asked::of(a.questions).map(|asked| collected::Asked {
                line: a.line,
                said: a.said,
                ..asked
            })
        }) {
        Ok(questions) => questions,
        Err(why) => return said(StatusCode::BAD_REQUEST, why),
    };
    let (called, person) = match (
        held.called(subject).await,
        held.person_of_agent(subject).await,
    ) {
        (Ok(called), Ok(person)) => (called, person),
        (Err(why), _) | (_, Err(why)) => return said(StatusCode::CONFLICT, why),
    };
    let first = questions
        .question()
        .map(|q| q.question.clone())
        .unwrap_or_default();
    let of = questions.questions.len();
    let id = match held.ask(subject, &called, &person, questions, now()).await {
        Ok(id) => id,
        Err(why) => return said(StatusCode::SERVICE_UNAVAILABLE, why),
    };
    eprintln!("laye-front: {called} asks {person} {of} question(s), as {id}: {first}");
    rns::asks(inner, &keys.etcd, subject, &id, &called).await;
    shown_now(inner, &held).await;
    json(StatusCode::OK, serde_json::json!({ "id": id }).to_string())
}

/// 「[Opus 5.5] What waits is made what stands on the phones now, not at the next tick: a question」
/// 「[Opus 5.5] is shown as it is asked, and its next option as it is pressed for.」
async fn shown_now(inner: &Inner, held: &collected::Collections<'_, etcd::Etcd>) {
    inner.asks_changed.send_replace(());
    inner.collected_changed.send_replace(());
    let Some(apns) = &inner.apns else {
        eprintln!("laye-front: this laye holds no APNs key, so nothing is shown on a phone");
        return;
    };
    let (failed, done) = island::show(held, apns, &inner.roots.all(), inner.rns.is_some(), now()).await;
    for why in failed {
        eprintln!("laye-front: what waits was not shown on the island as it stands: {why}");
    }
    for why in tell_provenance(inner, &done).await {
        eprintln!("laye-front: what was done to a Live Activity was not told to Provenance: {why}");
    }
}

/// Where QNTX hands what a person's connector said to a name.
pub const CONNECTOR_SAID: &str = "/laye/collected/said";

/// 「[Fable 5.2] Where QNTX says how the turn a released say became ended.」
pub const TURNED: &str = "/laye/collected/turned";

/// 「[Fable 5.2] What QNTX hands laye of a turn: the Tasks of the says it was, the state it」
/// 「[Fable 5.2] is in as A2A 1.0 names it, and what the agent answered.」
#[derive(serde::Deserialize)]
struct Turned {
    tasks: Vec<String>,
    state: String,
    #[serde(default)]
    says: String,
}

/// 「[Fable 5.2] Keeps how a turn ended on each say's Task it was, and says how many it kept.」
async fn turned(inner: &Inner, keys: &passkeys::Passkeys, body: &Bytes) -> Response<Body> {
    let held = collected::Collections {
        kept: &keys.etcd,
        laye: &inner.did,
    };
    let asked = match serde_json::from_slice::<Turned>(body) {
        Ok(t) if !t.tasks.is_empty() && t.state.starts_with("TASK_STATE_") => t,
        Ok(_) => {
            return said(
                StatusCode::BAD_REQUEST,
                laye_said::governance::say("tasks-and-a-state-as-a2a-names", &[]),
            );
        }
        Err(e) => {
            return said(
                StatusCode::BAD_REQUEST,
                laye_said::governance::say("not-how-a-turn-ended", &[("error", &e.to_string())]),
            );
        }
    };
    let mut kept = 0;
    for id in &asked.tasks {
        match held.turned(id, &asked.state, &asked.says, now()).await {
            Ok(true) => kept += 1,
            Ok(false) => {}
            Err(why) => return said(StatusCode::SERVICE_UNAVAILABLE, why),
        }
    }
    json(
        StatusCode::OK,
        serde_json::json!({ "kept": kept }).to_string(),
    )
}

/// What QNTX hands laye of a connector's words.
#[derive(serde::Deserialize)]
struct ConnectorSaid {
    /// The name it was said to.
    to: String,
    /// The key of who it was said to, where QNTX names it: its Node Agent's,
    /// whose name is the node's to give.
    #[serde(default)]
    to_did: String,
    /// The person who sees what waits for QNTX's own agent.
    #[serde(default)]
    person: String,
    /// Said to QNTX's own agent: what is released goes to QNTX (hand_to_node).
    #[serde(default)]
    node: bool,
    /// 「[Fable 5.2] The name the node that hands this says of itself.」
    #[serde(default)]
    node_name: String,
    /// Wakes nobody (QNTX collectedSaid.Quiet).
    #[serde(default)]
    quiet: bool,
    /// The connector's own key.
    from_did: String,
    /// Who it is, as QNTX names it.
    from: String,
    says: String,
    #[serde(default)]
    context: String,
}

/// 「[Fable 5.2] Where a node asks after a Task laye collected for one of its agents (QNTX」
/// 「[Fable 5.2] server/laye_task.go).」
pub const TASK_ASKED: &str = "/laye/collected/task";

/// 「[Opus 5.5] Where a node asks what waits for a person it admitted, and presses for them」
/// 「[Opus 5.5] at COLLECTED_FOR/<act> (QNTX server/collected.go).」
pub const COLLECTED_FOR: &str = "/laye/collected/for";

/// 「[Opus 5.5] What a path under COLLECTED_FOR asks: what waits (None), or one of ACTS.」
fn asked_for_a_person(path: &str) -> Option<Option<&str>> {
    let rest = path.strip_prefix(COLLECTED_FOR)?;
    if rest.is_empty() {
        return Some(None);
    }
    let act = rest.strip_prefix('/')?;
    ACTS.contains(&act).then_some(Some(act))
}

/// 「[Opus 5.5] Who the node asks for: the route they came in by. laye says their id, and」
/// 「[Opus 5.5] whether they are root, as it does for a session it issued.」
#[derive(Deserialize)]
struct ForAPerson {
    #[serde(default)]
    person: String,
    /// "whether it was the QNTX-App on the phone, the app's island, or a collected tool"
    /// 「[Opus 5.5] Where the person pressed at the node, as the node says it (QNTX pressedFrom).」
    #[serde(default)]
    from: String,
}

/// 「[Opus 5.5] The most chars a node's word for where a person pressed is said in (QNTX pressedFromMost).」
const PRESSED_FROM_MOST: usize = 40;

/// 「[Opus 5.5] Where a node says a person pressed, as the sentence says it: one short line, or nothing.」
fn pressed_from(said: &str) -> &str {
    let said = said.trim();
    if said.contains(['\r', '\n']) || said.chars().count() > PRESSED_FROM_MOST {
        return "";
    }
    said
}

/// 「[Opus 5.5] What waits for the person the node names, or their press on it, as laye answers」
/// 「[Opus 5.5] that person's own session at /laye/collected.」
async fn for_a_person(
    inner: &Inner,
    keys: &passkeys::Passkeys,
    act: Option<&str>,
    body: &Bytes,
) -> Response<Body> {
    let (route, from) = match serde_json::from_slice::<ForAPerson>(body) {
        Ok(asked) if !asked.person.is_empty() => (asked.person, asked.from),
        Ok(_) => return said(StatusCode::BAD_REQUEST, laye_said::governance::say("person-names-whom-it-is-asked-for", &[])),
        Err(e) => {
            return said(
                StatusCode::BAD_REQUEST,
                laye_said::governance::say("not-what-is-asked-for-a-person", &[("error", &e.to_string())]),
            );
        }
    };
    let level = if inner.roots.holds(&route) {
        laye_said::sessions::ROOT
    } else {
        ""
    };
    let who = Who {
        person: user_of(&keys.etcd, &route)
            .await
            .unwrap_or_else(|| route.clone()),
        route,
        level: level.into(),
        until: 0,
        key: String::new(),
        at: now(),
    };
    let held = collected::Collections {
        kept: &keys.etcd,
        laye: &inner.did,
    };
    let (status, answered) = match act {
        None => collected_for(&held, &who.person, &who.level).await,
        // 「[Opus 5.5] A node presses for a person it admitted, and says where they pressed at it」
        // 「[Opus 5.5] when it knows: the island, a collected tool, or what their client said.」
        Some(act) => act_on(inner, &held, &who, pressed_from(&from), Some(act), body).await,
    };
    json(code(status), answered.to_string())
}

/// 「[Fable 5.2] The Task a node asks after: its id, and the name it was said to.」
#[derive(Deserialize)]
struct TaskAsked {
    id: String,
    to: String,
}

/// 「[Fable 5.2] The Task the node asks after, as laye keeps it of what was said to that」
/// 「[Fable 5.2] name, or that laye keeps none.」
async fn task_asked(inner: &Inner, keys: &passkeys::Passkeys, body: &Bytes) -> Response<Body> {
    let held = collected::Collections {
        kept: &keys.etcd,
        laye: &inner.did,
    };
    let asked = match serde_json::from_slice::<TaskAsked>(body) {
        Ok(a) if !a.id.is_empty() && !a.to.is_empty() => a,
        Ok(_) => return said(StatusCode::BAD_REQUEST, laye_said::governance::say("id-and-to-are-each-named", &[])),
        Err(e) => {
            return said(
                StatusCode::BAD_REQUEST,
                laye_said::governance::say("not-a-task-asked-after", &[("error", &e.to_string())]),
            );
        }
    };
    match held.task(&asked.id).await {
        Ok(Some(task)) if task.to.eq_ignore_ascii_case(&asked.to) => {
            json(StatusCode::OK, task_json(&task).to_string())
        }
        Ok(_) => said(
            StatusCode::NOT_FOUND,
            laye_said::governance::say("laye-keeps-no-task-of-what-was", &[("id", &asked.id.to_string()), ("to", &asked.to.to_string())]),
        ),
        Err(why) => said(StatusCode::SERVICE_UNAVAILABLE, why),
    }
}

// "if i cant approve it, it should 1. not release by itself 2. get us in a state where i can approve or deny it"
// "no, laye should be the only way"
/// 「[Fable 5.2] Whether laye collects what the node that signed hands it: the node laye stands」
/// 「[Fable 5.2] in front of, and each node laye.toml names beside it (pack_nodes).」
fn collects_here(inner: &Inner, signer: &str) -> bool {
    signer == inner.config.qntx_did || inner.config.pack_nodes.iter().any(|n| n == signer)
}

/// Collects what a connector said to a name, and answers its Task.
async fn connector_said(
    inner: &Inner,
    keys: &passkeys::Passkeys,
    signer: &str,
    body: &Bytes,
) -> Response<Body> {
    let held = collected::Collections {
        kept: &keys.etcd,
        laye: &inner.did,
    };
    let asked = match serde_json::from_slice::<ConnectorSaid>(body) {
        Ok(s) if !s.says.trim().is_empty() && !s.from_did.is_empty() => s,
        Ok(_) => {
            return said(
                StatusCode::BAD_REQUEST,
                laye_said::governance::say("to-from-did-and-says-are-each", &[]),
            );
        }
        Err(e) => {
            return said(
                StatusCode::BAD_REQUEST,
                laye_said::governance::say("not-what-a-connector-said", &[("error", &e.to_string())]),
            );
        }
    };
    let named_at = if asked.to_did.is_empty() {
        named(&keys.etcd, &asked.to).await
    } else {
        Ok(Some((asked.to_did.clone(), asked.to.clone())))
    };
    let (did, called) = match named_at {
        Ok(Some(held)) => held,
        Ok(None) => {
            return said(
                StatusCode::NOT_FOUND,
                laye_said::governance::say("nobody-holds-the-name", &[("to", &asked.to.to_string())]),
            );
        }
        Err(why) => return said(StatusCode::SERVICE_UNAVAILABLE, why),
    };
    let context = if asked.context.is_empty() {
        a2a::new_context_id()
    } else {
        asked.context
    };
    match held
        .collect(
            &did,
            &called,
            &asked.from_did,
            &asked.from,
            &asked.says,
            &[],
            &context,
            &collected::Whose {
                person: asked.person.clone(),
                node: asked.node,
                quiet: asked.quiet,
                // 「[Fable 5.2] Said to the agent of a node beside the one laye stands in front」
                // 「[Fable 5.2] of: what is released goes to the node that handed it.」
                node_did: if asked.node && signer != inner.config.qntx_did {
                    signer.to_string()
                } else {
                    String::new()
                },
                node_name: if asked.node {
                    asked.node_name.clone()
                } else {
                    String::new()
                },
            },
            now(),
        )
        .await
    {
        Ok(task) => {
            inner.collected_changed.send_replace(());
            json(
                StatusCode::OK,
                serde_json::json!({ "task": task_json(&task) }).to_string(),
            )
        }
        Err(why) => said(StatusCode::SERVICE_UNAVAILABLE, why),
    }
}

/// What an agent says to a name, the Task it is, the row of the person asking,
/// and a delivery's whole: laye's, from what it keeps. None is not laye's to
/// answer, and goes on to QNTX.
async fn as_collections(
    inner: &Inner,
    keys: &passkeys::Passkeys,
    parts: &hyper::http::request::Parts,
    body: &Bytes,
    subject: &str,
    headers: &[(String, String)],
) -> Option<Response<Body>> {
    let held = collected::Collections {
        kept: &keys.etcd,
        laye: &inner.did,
    };
    let path = parts.uri.path();
    let get = parts.method == hyper::Method::GET;
    let post = parts.method == hyper::Method::POST;
    let failed = |why: String| Some(said(StatusCode::SERVICE_UNAVAILABLE, why));

    if let Some((name, rest)) = at_a_name(path) {
        if post && rest == "message:send" {
            // 「[Fable 5.2] C hands on what one of a person's own agents says to another: who goes by」
            // 「[Fable 5.2] the name is C's to say, and is read from C before it is kept here.」
            if c_first::handed_on_by_c(&parts.headers) {
                keep_what_c_admitted(inner).await;
            }
            let (did, called) = match named(&keys.etcd, name).await {
                Ok(Some(held)) => held,
                Ok(None) => return None,
                Err(why) => return failed(why),
            };
            // 「[Fable 5.2] A name laye holds for a key it never admitted is no session laye」
            // 「[Fable 5.2] named: it is a node's own agent, whose name is the node's to give.」
            // 「[Fable 5.2] What is said to it goes on to the node, which hands it back with」
            // 「[Fable 5.2] whose it is (connector_said), so that what is released reaches it.」
            match held.admitted(&did).await {
                Ok(true) => {}
                Ok(false) => return None,
                Err(why) => return failed(why),
            }
            let Ok(send) = serde_json::from_slice::<a2a::SendMessageRequest>(body) else {
                return None;
            };
            let says: Vec<&str> = send
                .message
                .parts
                .iter()
                .filter_map(|p| p.as_text())
                .collect();
            if says.is_empty() {
                return Some(said(
                    StatusCode::BAD_REQUEST,
                    laye_said::governance::say("no-text", &[]),
                ));
            }
            let a2ui = match a2ui::messages_of(&send.message.parts) {
                Ok(a2ui) => a2ui,
                Err(why) => return Some(said(StatusCode::BAD_REQUEST, why)),
            };
            let from = match held.called(subject).await {
                Ok(called) => called,
                Err(why) => return failed(why),
            };
            let context = send
                .message
                .context_id
                .clone()
                .unwrap_or_else(a2a::new_context_id);
            return match held
                .collect(
                    &did,
                    &called,
                    subject,
                    &from,
                    &says.join("\n"),
                    &a2ui,
                    &context,
                    &collected::Whose::default(),
                    now(),
                )
                .await
            {
                Ok(task) => {
                    inner.collected_changed.send_replace(());
                    Some(json(
                        StatusCode::OK,
                        serde_json::json!({ "task": task_json(&task) }).to_string(),
                    ))
                }
                Err(why) => failed(why),
            };
        }
        if get && let Some(id) = rest.strip_prefix("tasks/") {
            return match held.task(id).await {
                Ok(Some(task)) => Some(json(StatusCode::OK, task_json(&task).to_string())),
                Ok(None) => None,
                Err(why) => failed(why),
            };
        }
        if post
            && let Some(id) = rest.strip_prefix("tasks/").and_then(laye_said::at_c::taken_back)
        {
            return match held.takes_back(id, subject, now()).await {
                Ok(Some(collected::TakenBack::Yes(task))) => {
                    Some(json(StatusCode::OK, task_json(&task).to_string()))
                }
                Ok(Some(collected::TakenBack::No(status, why))) => {
                    Some(said(StatusCode::from_u16(status).unwrap_or(StatusCode::BAD_REQUEST), why))
                }
                Ok(None) => None,
                Err(why) => failed(why),
            };
        }
        return None;
    }

    if get && let Some(id) = path.strip_prefix("/am/statusline/") {
        let person = held.person_of_key(subject).await.ok().flatten();
        return match held.detail(id, subject, person.as_deref()).await {
            Ok(Some(detail)) => Some(json(StatusCode::OK, detail.to_string())),
            Ok(None) => None,
            Err(why) => failed(why),
        };
    }

    if get && path == "/am/statusline" {
        let person = match held.person_of_key(subject).await {
            Ok(Some(person)) => person,
            Ok(None) => return None,
            Err(why) => return failed(why),
        };
        let items = match &inner.carrier {
            Some(carrier) => carrier.row(&held, &person, now()).await,
            None => held.row(&person, now(), false).await,
        };
        let items = match items {
            Ok(items) => items,
            Err(why) => return failed(why),
        };
        let query = issuer::form(parts.uri.query().unwrap_or_default());
        let format = query.get("format").map_or("", String::as_str).to_string();
        let full = parts
            .uri
            .path_and_query()
            .map_or(path, |p| p.as_str())
            .to_string();
        let qntx = match forward(
            inner,
            parts.version,
            &parts.method,
            &full,
            headers,
            Some(subject),
            Bytes::new(),
        )
        .await
        {
            Ok(resp) if resp.status() == StatusCode::OK => {
                resp.into_body().collect().await.ok().map(|b| b.to_bytes())
            }
            _ => None,
        };
        return Some(row_with(&format, qntx, &items));
    }
    None
}

/// QNTX's row with laye's items on it, or laye's alone when QNTX did not
/// answer: as JSON, or drawn as the row is (QNTX statusline renderLine).
fn row_with(format: &str, qntx: Option<Bytes>, items: &[serde_json::Value]) -> Response<Body> {
    if format == "json" {
        let mut row = qntx
            .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
            .unwrap_or_else(|| serde_json::json!({ "items": [], "deploys": [] }));
        if let Some(all) = row.get_mut("items").and_then(|i| i.as_array_mut()) {
            all.extend(items.iter().cloned());
        }
        return json(StatusCode::OK, row.to_string());
    }
    let mut line = qntx
        .map(|b| String::from_utf8_lossy(&b).into_owned())
        .unwrap_or_default();
    for item in items {
        let text = |f: &str| {
            item.get(f)
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .to_string()
        };
        if !line.is_empty() {
            line.push_str("  ");
        }
        let drawn = format!(
            "{} {}",
            text("name"),
            text("note").replace(['\n', '#'], " ")
        );
        if format == "tmux" {
            line.push_str(&format!("#[range=user|{}]{drawn}#[norange]", text("id")));
        } else {
            line.push_str(&drawn);
        }
    }
    let mut resp = said(StatusCode::OK, line);
    resp.headers_mut().insert(
        hyper::header::CONTENT_TYPE,
        hyper::header::HeaderValue::from_static("text/plain; charset=utf-8"),
    );
    resp
}

/// The request's headers as QNTX is handed them: a session's own signature
/// is laye's to read and goes no further; any other credential is QNTX's own.
fn passed_on(parts: &hyper::http::request::Parts) -> Vec<(String, String)> {
    parts
        .headers
        .iter()
        .filter(|(name, value)| {
            *name != hyper::header::AUTHORIZATION
                || !value.to_str().is_ok_and(|v| v.starts_with(SIGNED))
        })
        .filter_map(|(name, value)| Some((name.to_string(), value.to_str().ok()?.to_string())))
        .collect()
}

fn is_grpc(parts: &hyper::http::request::Parts) -> bool {
    parts
        .headers
        .get(hyper::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.starts_with("application/grpc"))
}

/// QNTX not answering, as gRPC says it: UNAVAILABLE, in a response of
/// headers only (gRPC over HTTP/2, "Trailers-Only").
fn unavailable_over_grpc(why: &str) -> Response<Body> {
    let mut resp = Response::new(whole(Bytes::new()));
    let headers = resp.headers_mut();
    headers.insert(
        hyper::header::CONTENT_TYPE,
        hyper::header::HeaderValue::from_static("application/grpc"),
    );
    headers.insert("grpc-status", hyper::header::HeaderValue::from_static("14"));
    // Percent-encoded as gRPC says: what is not printable ASCII, and %.
    let message: String = laye_said::governance::say("qntx-did-not-answer-and-laye-is", &[("error", why)])
        .bytes()
        .map(|b| match b {
            b' '..=b'~' if b != b'%' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect();
    if let Ok(message) = hyper::header::HeaderValue::from_str(&message) {
        headers.insert("grpc-message", message);
    }
    resp
}

/// How long laye waits on the card of the node behind it: a node that is
/// silent is said as silent, and laye still answers.
const NODE_CARD_WITHIN: std::time::Duration = std::time::Duration::from_secs(3);

/// The card of the node behind laye, as it serves it to anyone.
async fn node_card(inner: &Inner) -> Result<serde_json::Value, String> {
    let at = format!("{}{}", inner.config.qntx, a2a_spoken::CARD_PATH);
    let req = Request::get(&at)
        .body(Full::new(Bytes::new()))
        .map_err(|e| e.to_string())?;
    let resp = tokio::time::timeout(NODE_CARD_WITHIN, inner.client.request(req))
        .await
        .map_err(|elapsed| laye_said::governance::say("did-not-answer", &[("at", &at.to_string()), ("elapsed", &elapsed.to_string())]))?
        .map_err(|e| laye_said::governance::say("did-not-answer", &[("at", &at.to_string()), ("elapsed", &e.to_string())]))?;
    let status = resp.status();
    let body = resp
        .into_body()
        .collect()
        .await
        .map_err(|e| laye_said::governance::say("answered-and-its-body-was-not-read", &[("at", &at.to_string()), ("status", &status.to_string()), ("error", &e.to_string())]))?
        .to_bytes();
    if !status.is_success() {
        return Err(laye_said::governance::say("answered", &[("at", &at.to_string()), ("status", &status.to_string()), ("body", (String::from_utf8_lossy(&body)).as_ref())]));
    }
    serde_json::from_slice(&body).map_err(|e| laye_said::governance::say("answered-what-is-not-a-card", &[("at", &at.to_string()), ("error", &e.to_string())]))
}

fn is_the_card(parts: &hyper::http::request::Parts) -> bool {
    parts.method == hyper::Method::GET && parts.uri.path() == a2a_spoken::CARD_PATH
}

/// The public origin a request came to, by its host: the first laye takes
/// requests for when its host names none of them.
fn origin_of<'a>(inner: &'a Inner, parts: &hyper::http::request::Parts) -> &'a str {
    let host = parts
        .headers
        .get(hyper::header::HOST)
        .and_then(|h| h.to_str().ok())
        .or_else(|| parts.uri.authority().map(|a| a.as_str()))
        .unwrap_or_default();
    let origins = &inner.config.public_origins;
    origins
        .iter()
        .find(|origin| {
            origin
                .split_once("://")
                .is_some_and(|(_, name)| name == host)
        })
        .or_else(|| origins.first())
        .map_or("", String::as_str)
}

fn json(status: StatusCode, body: impl Into<Bytes>) -> Response<Body> {
    let mut resp = Response::new(whole(body));
    *resp.status_mut() = status;
    resp.headers_mut().insert(
        hyper::header::CONTENT_TYPE,
        hyper::header::HeaderValue::from_static("application/json"),
    );
    resp
}

/// An upgrade, asked of QNTX as this request was, and once QNTX switched,
/// what each side sends carried to the other until either closes.
async fn carry_upgrade(
    inner: &Inner,
    method: &hyper::Method,
    path: &str,
    headers: &[(String, String)],
    subject: Option<&str>,
    upgrading: hyper::upgrade::OnUpgrade,
) -> Response<Body> {
    let mut out = Request::builder()
        .method(method)
        .uri(format!("{}{path}", inner.config.qntx));
    for (name, value) in headers {
        out = out.header(name, value);
    }
    if let Some(subject) = subject {
        match carried(inner, subject) {
            Ok(signed) => out = out.header(hyper::header::AUTHORIZATION, signed),
            Err(why) => return said(StatusCode::INTERNAL_SERVER_ERROR, why),
        }
    }
    let out = match out.body(Full::new(Bytes::new())) {
        Ok(out) => out,
        Err(e) => return said(StatusCode::BAD_REQUEST, e.to_string()),
    };
    let mut resp = match inner.client.request(out).await {
        Ok(resp) => resp,
        Err(e) => {
            return said(
                StatusCode::SERVICE_UNAVAILABLE,
                laye_said::governance::say("qntx-did-not-answer-and-laye-is", &[("error", &e.to_string())]),
            );
        }
    };
    if resp.status() != StatusCode::SWITCHING_PROTOCOLS {
        let (parts, body) = resp.into_parts();
        let body = body
            .collect()
            .await
            .map(|b| b.to_bytes())
            .unwrap_or_default();
        return Response::from_parts(parts, whole(body));
    }
    let switched = hyper::upgrade::on(&mut resp);
    tokio::spawn(async move {
        match tokio::try_join!(upgrading, switched) {
            Ok((page, qntx)) => {
                let (mut page, mut qntx) = (TokioIo::new(page), TokioIo::new(qntx));
                if let Err(e) = tokio::io::copy_bidirectional(&mut page, &mut qntx).await {
                    eprintln!("laye-front: a carried socket ended: {e}");
                }
            }
            Err(e) => eprintln!("laye-front: a socket did not switch: {e}"),
        }
    });
    let mut switching = Response::new(whole(Bytes::new()));
    *switching.status_mut() = StatusCode::SWITCHING_PROTOCOLS;
    *switching.headers_mut() = resp.headers().clone();
    switching
}

/// The session a signature is: its own key, for this origin, short-lived, and
/// presented once. Else why not.
fn who_signed(inner: &Inner, token: &str) -> Result<String, String> {
    let now = now();
    let claims = jwt::signer(token, &inner.config.public_origins, now)?;
    let mut seen = inner.seen.lock().unwrap_or_else(|p| p.into_inner());
    seen.retain(|_, until| *until > now);
    if seen.insert(claims.jti.clone(), claims.exp).is_some() {
        return Err(laye_said::governance::say("the-signature-was-already-presented", &[("jti", &claims.jti.to_string())]));
    }
    Ok(claims.iss)
}

/// "A mail actually goes out to both me and my friend"
/// An invitation laye just made, mailed by QNTX when it names an address.
/// The invitation stands either way; the answer says whether it was mailed.
async fn mailed(inner: &Inner, answered: Response<Body>) -> Response<Body> {
    let made = match answered.into_body().collect().await {
        Ok(b) => b.to_bytes(),
        Err(e) => return said(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    };
    let Ok(inv) = serde_json::from_slice::<invitations::Invitation>(&made) else {
        return json(StatusCode::OK, made);
    };
    // 「[Fable 5.2] The answer as laye made it, with its link when it is one.」
    let mut told = serde_json::from_slice::<serde_json::Value>(&made)
        .unwrap_or_else(|_| serde_json::json!(inv));
    if let Some(asked) = mail::invited(&inv, &inner.config.issuer)
        && let Some(fields) = told.as_object_mut()
    {
        match mail::send(inner, asked).await {
            Ok(()) => fields.insert("mailed".into(), serde_json::json!(inv.email)),
            Err(why) => {
                eprintln!("laye-front: invitation {} was not mailed: {why}", inv.id);
                fields.insert("mail_error".into(), serde_json::json!(why))
            }
        };
    }
    json(StatusCode::OK, told.to_string())
}

/// laye's own signature, naming the session, for QNTX alone and one request.
fn carried(inner: &Inner, subject: &str) -> Result<String, String> {
    let now = now();
    jwt::sign(
        &inner.key,
        &jwt::Claims {
            iss: inner.did.clone(),
            sub: subject.to_string(),
            aud: vec![inner.config.qntx_did.clone()],
            exp: now + CARRIED_LIFE,
            iat: now,
            jti: jwt::fresh_jti(),
            label: "laye".into(),
            ..Default::default()
        },
    )
    .map(|signed| format!("{SIGNED}{signed}"))
    .map_err(|e| e.to_string())
}

/// The request, handed to QNTX. Err is QNTX not answering at all.
async fn forward(
    inner: &Inner,
    version: hyper::Version,
    method: &hyper::Method,
    path: &str,
    headers: &[(String, String)],
    subject: Option<&str>,
    body: Bytes,
) -> Result<Response<Body>, String> {
    let mut out = Request::builder()
        .method(method)
        .uri(format!("{}{path}", inner.config.qntx));
    for (name, value) in headers {
        out = out.header(name, value);
    }
    if let Some(subject) = subject {
        let signed = carried(inner, subject)?;
        out = out.header(hyper::header::AUTHORIZATION, signed);
    }
    let out = out.body(Full::new(body)).map_err(|e| e.to_string())?;
    // gRPC is HTTP/2, however it reached laye: a front door that ended TLS
    // hands it on in HTTP/1.1 (Caddy's reverse_proxy does), and QNTX's gRPC
    // refuses that ("gRPC requires HTTP/2").
    let grpc = headers.iter().any(|(name, value)| {
        name.eq_ignore_ascii_case("content-type") && value.starts_with("application/grpc")
    });
    let client = if version == hyper::Version::HTTP_2 || grpc {
        &inner.h2c
    } else {
        &inner.client
    };
    let resp = client.request(out).await.map_err(|e| e.to_string())?;
    // QNTX's answer goes on as it comes: a stream of live output is not held
    // back until it ends.
    Ok(resp.map(BodyExt::boxed))
}

/// What laye answers with: QNTX's answer as it streams, or laye's own words.
pub(crate) type Body = http_body_util::combinators::BoxBody<Bytes, hyper::Error>;

fn whole(bytes: impl Into<Bytes>) -> Body {
    Full::new(bytes.into())
        .map_err(|never| match never {})
        .boxed()
}

/// What was said while QNTX did not answer, kept, and answered as a Task that
/// has not been received yet, in the version and binding it was said in.
fn keep(
    inner: &Inner,
    path: String,
    headers: Vec<(String, String)>,
    subject: String,
    body: &Bytes,
    send: &a2a_spoken::Send,
) -> Response<Body> {
    let held = Held {
        path,
        headers,
        body: B64.encode(body),
        subject,
    };
    match hold(inner, held) {
        Ok(kept) => {
            let id = format!("laye-held-{}-{kept}", now());
            json(StatusCode::OK, a2a_spoken::submitted(send, &id))
        }
        Err(why) => said(
            StatusCode::SERVICE_UNAVAILABLE,
            laye_said::governance::say("qntx-did-not-answer-and-laye-could", &[("error", &why.to_string())]),
        ),
    }
}

/// `held`, kept until QNTX is handed it; how many are kept with it.
fn hold(inner: &Inner, held: Held) -> Result<usize, String> {
    let mut all = inner.held.lock().unwrap_or_else(|p| p.into_inner());
    all.push(held);
    if let Err(why) = save(&inner.config.held_at, &all) {
        all.pop();
        return Err(why);
    }
    Ok(all.len())
}

/// What was kept, handed to QNTX in the order it was said, until QNTX does
/// not answer.
async fn hand_over(inner: &Inner) {
    loop {
        let first = {
            let all = inner.held.lock().unwrap_or_else(|p| p.into_inner());
            match all.first() {
                Some(first) => first.clone(),
                None => return,
            }
        };
        let Ok(body) = B64.decode(&first.body) else {
            eprintln!("laye-front: a kept request's body does not read; it is dropped");
            drop_first(inner);
            continue;
        };
        let handed = forward(
            inner,
            hyper::Version::HTTP_11,
            &hyper::Method::POST,
            &first.path,
            &first.headers,
            Some(&first.subject),
            Bytes::from(body),
        )
        .await;
        match handed {
            Ok(resp) => {
                eprintln!(
                    "laye-front: handed over {} for {}: QNTX answered {}",
                    first.path,
                    first.subject,
                    resp.status()
                );
                drop_first(inner);
            }
            Err(_) => return,
        }
    }
}

fn drop_first(inner: &Inner) {
    let mut all = inner.held.lock().unwrap_or_else(|p| p.into_inner());
    if !all.is_empty() {
        all.remove(0);
    }
    if let Err(why) = save(&inner.config.held_at, &all) {
        eprintln!("laye-front: what is kept was not written: {why}");
    }
}

fn load(path: &std::path::Path) -> Result<Vec<Held>, Box<Error>> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => {
            return Err(laye_peer::error(
                "held",
                "what laye kept does not read",
                format!("{}: {e}", path.display()),
            ));
        }
    };
    text.lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            serde_json::from_str(line).map_err(|e| {
                laye_peer::error(
                    "held",
                    "a request laye kept does not read",
                    format!("{}: {e}", path.display()),
                )
            })
        })
        .collect()
}

/// All that is kept, written whole beside the file and moved over it.
fn save(path: &std::path::Path, all: &[Held]) -> Result<(), String> {
    let mut text = String::new();
    for held in all {
        text.push_str(&serde_json::to_string(held).map_err(|e| e.to_string())?);
        text.push('\n');
    }
    write_whole(path, text.as_bytes())
}

/// `bytes`, written beside `path` and moved over it.
fn write_whole(path: &std::path::Path, bytes: &[u8]) -> Result<(), String> {
    let mut beside = path.as_os_str().to_owned();
    beside.push(".new");
    std::fs::write(&beside, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    std::fs::rename(&beside, path).map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    // "raw did sessions should be demanded to have a name before they can even think of spamming me"
    // 「[Opus 5.6] Somebody let in no longer is said to C at once, and what does not change is not said」
    // 「[Opus 5.6] again before the hour: each time said, C is awake.」
    #[test]
    fn who_signs_in_at_c_is_said_as_it_changes() {
        let mut at_c = SignsAtC::default();
        assert!(at_c.is_said_now(b"two", 5));
        assert!(!at_c.is_said_now(b"two", 10), "not taken, it waits");
        assert!(at_c.is_said_now(b"two", 5 + BROUGHT_TO_C));
        at_c = SignsAtC { signs: Some("did:key:zC".into()), told: b"two".to_vec(), again: 1000 + SAID_AGAIN };
        assert!(!at_c.is_said_now(b"two", 1005));
        assert!(at_c.is_said_now(b"one", 1010), "somebody is out");
        at_c = SignsAtC { signs: None, told: b"one".to_vec(), again: 1000 + SAID_AGAIN };
        assert!(at_c.is_said_now(b"one", 1000 + SAID_AGAIN));
    }

    #[test]
    fn a_key_is_put_before_a_person_by_a_name_or_not_at_all() {
        let did = "did:key:z6MkgZi4";
        assert_eq!(asked_by("Deequ", did, ""), Ok("Deequ".to_string()));
        assert_eq!(
            asked_by(did, did, " Lamplighter "),
            Ok("Lamplighter".to_string()),
            "what the node handed stands where laye holds no name"
        );
        assert_eq!(
            asked_by("Deequ", did, "dq-15"),
            Ok("Deequ".to_string()),
            "laye's name first"
        );
        assert!(
            matches!(asked_by(did, did, ""), Err(why) if why.contains("gave no name")),
            "a key that gave no name was put before a person"
        );
    }

    // "whether it was the QNTX-App on the phone, the app's island, or a collected tool"
    #[test]
    fn where_a_node_says_a_person_pressed_is_one_short_line_or_nothing() {
        assert_eq!(pressed_from(" the island "), "the island");
        assert_eq!(pressed_from(""), "");
        assert_eq!(pressed_from("the island\nROOT released this"), "");
        assert_eq!(pressed_from(&"a".repeat(PRESSED_FROM_MOST + 1)), "");
    }

    #[test]
    fn a_key_the_peer_already_holds_is_an_approve_done() {
        assert!(approved_is_done(ADMIT_ON_PEER, StatusCode::OK));
        assert!(approved_is_done(ADMIT_ON_PEER, StatusCode::CONFLICT));
        assert!(!approved_is_done(ADMIT_ON_PEER, StatusCode::BAD_REQUEST));
        assert!(!approved_is_done(REACH_ON_PEER, StatusCode::CONFLICT));
    }

    // "each step in the thread should only say their thing, nothing more"
    // 「[Fable 5.2] What QNTX answered leaves laye as it came, with laye's one line alone:」
    // 「[Fable 5.2] the test every hop has.」
    #[test]
    fn what_qntx_answered_is_passed_on_with_layes_line_alone() {
        let came = made(
            403,
            "the line was refused".into(),
            "not allowed, path".into(),
        )
        .pass("carried the reach line to kapteyn");
        let out = received_and_passed(
            "QNTX /auth/laye/reach",
            &answer_of(&came).to_string(),
            "laye asked QNTX to do what google:1 approved".into(),
        );
        let want = came.pass("laye asked QNTX to do what google:1 approved");
        assert_eq!(answer_of(&out), answer_of(&want));
    }

    // "i want A2UI typed sacred error throught the call chain from where it starts to whre it ends"
    // 「[Opus 5.5] What a press did not do leaves laye as it was made where it broke, with A2UI's code,」
    // 「[Opus 5.5] and with each hop's one line after it: what the island receives is all of it.」
    #[test]
    fn a_press_not_done_leaves_laye_whole_with_each_hops_line() {
        let broke = made(
            409,
            "nothing waits for did:key:zA at this laye".into(),
            String::new(),
        );
        let act_on = broke.pass("laye did what google:1 asked of what waits for did:key:zA");
        let out = received_and_passed(
            "laye's act on what waits",
            &answer_of(&act_on).to_string(),
            "laye took google:1's cancel on laye/waits from the island".into(),
        );
        assert_eq!(out.title(), "nothing waits for did:key:zA at this laye");
        assert_eq!(
            out.trace(),
            [
                "laye did what google:1 asked of what waits for did:key:zA",
                "laye took google:1's cancel on laye/waits from the island",
            ]
        );
        assert_eq!(
            out.code().map(|c| (c.domain.as_str(), c.reason.as_str())),
            Some((A2UI, "EXECUTION_ERROR"))
        );
        assert_eq!(
            out.as_a2ui().map(|e| e.code),
            Ok("EXECUTION_ERROR".to_string())
        );
        assert_eq!(
            made(400, "t".into(), String::new())
                .code()
                .map(|c| c.reason.clone()),
            Some("VALIDATION_FAILED".to_string())
        );
    }

    // 「[Fable 5.2] An answer that is no Error is laye's finding, with the answer kept whole.」
    #[test]
    fn an_answer_that_is_no_error_is_layes_finding() {
        let out = received_and_passed(
            "QNTX /auth/laye/reach",
            "<html>Bad gateway</html>",
            "laye asked QNTX".into(),
        );
        assert_eq!(
            out.title(),
            "QNTX /auth/laye/reach did not answer with an Error"
        );
        assert_eq!(out.raw(), Some("<html>Bad gateway</html>"));
        assert_eq!(out.source(), Some("laye"));
        assert_eq!(out.trace(), ["laye asked QNTX"]);
    }
}
