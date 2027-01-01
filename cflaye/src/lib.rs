// "I want a new node, on cloudflare, called C"

// "relaye is dead. Make laye-net able to accept connections"

// 「[Opus 5.5] C is one laye peer in one Durable Object, Peer. Every WebSocket C
// takes is handed to that peer's laye-net, which takes it as a connection.」

use std::cell::{Cell, RefCell};
use std::collections::{HashSet, VecDeque};
use std::rc::Rc;
use std::time::Duration;

use base64::Engine;
use laye_net::{Accepting, Net, NetEvent, Topic};
use laye_said::broke;
use worker::{
    DurableObject, Env, Request, Response, Result, State, WebSocketPair, durable_object,
};

mod kept;
mod node;
mod phone;
mod said;
mod told;

/// 「[Opus 5.5] The header C answers with when a request at laye's name is not C's to」
/// 「[Opus 5.5] answer: src/sentry.js hands it on, as it came, to the laye behind C.」
const HANDS_ON: &str = "x-c-hands-on";

/// 「[Fable 5.2] Set by src/sentry.js on what the laye behind C did not take: C keeps it.」
const ALONE: &str = "x-c-alone";

/// 「[Fable 5.2] On C's answer to a send it kept: why it was C's to keep (src/said.rs between).」
const KEPT_WHY: &str = "x-c-kept-why";

// "yeah, but the idea is, i have my own laye the C one in Cloudflare and AWS could technically go down and i am fine for laye's A2a"
/// 「[Opus 5.6] Set in a deployment's wrangler.jsonc where it is a person's own laye: what one of their agents」
/// 「[Opus 5.6] says to another is kept here, and is asked of no laye behind it.」
const KEEPS_OWN: &str = "KEEPS_OWN";

/// 「[Opus 5.6] The person's zone: what is due in their night goes in their morning (laye-said, wakes_at).」
const NIGHT_ZONE: &str = "NIGHT_ZONE";

/// 「[Opus 5.6] How long what an agent says waits, in seconds, where the person sets it. Unset, it is laye's own.」
const WAIT_SECONDS: &str = "WAIT_SECONDS";

// "and users and login"
/// 「[Opus 5.6] Set where people sign in at this laye too: the relying party their passkeys are made for, and」
/// 「[Opus 5.6] the origins that ask for one, as laye.toml names them. Unset, the laye behind it signs them in.」
const PASSKEYS_OF: &str = "PASSKEYS_OF";
const PASSKEYS_AT: &str = "PASSKEYS_AT";
// "I should be running on my laye, me being myself as my own operator with my own agents."
/// 「[Opus 5.6] The name a person's own laye signs its operator in at by itself, with a passkey made for it.」
const OWN_NAME: &str = "OWN_NAME";
/// 「[Opus 5.6] Who operates it, as another laye shows them.」
const OPERATOR: &str = "OPERATOR";
/// 「[Opus 5.6] The other names it goes by (src/front.ts itsName).」
const ALSO_NAMED: &str = "ALSO_NAMED";

/// 「[Opus 5.6] Where a press was made, as the laye that holds the phone says it: the island.」
const PRESSED_ON: &str = "x-laye-pressed-on";

const IDENTIFY: &str = "/laye/1.0.0";

// "but these are' layes' what  if laye adds another one"
/// 「[Opus 5.5] What at laye's name is C's, as laye names it once (laye-said at_c), for the」
/// 「[Opus 5.5] Worker's door (src/sentry.js). worker-build hands JavaScript classes, so a class.」
#[wasm_bindgen::prelude::wasm_bindgen]
pub struct AtC;

#[wasm_bindgen::prelude::wasm_bindgen]
impl AtC {
    pub fn at_c(method: &str, path: &str) -> bool {
        laye_said::at_c::at_c(method, path)
    }

    // "c should not care about a bad sender"
    /// 「[Opus 5.5] Who signed an ask, if its signature verifies as C's Durable Object verifies it,」
    /// 「[Opus 5.5] so the Worker keeps C's answer by who asked (src/front.js whoAsks).」
    pub fn signer(authorization: &str, laye: &str, too: &str) -> Option<String> {
        let token = authorization.strip_prefix("Signed ")?.trim();
        let now = seconds();
        laye_said::theirs(laye_said::jwt::signer(token, &signed_at(laye, too), now)).map(|claims| claims.iss)
    }

    // "c should not care about a bad sender"
    /// 「[Opus 5.6] Why an answer to a sign-in is none C or the laye behind it began, by its challenge」
    /// 「[Opus 5.6] alone: refused here, C is not woken for it.」
    pub fn no_sign_in(body: &str, origin: &str, of: &str, at: &str, own_name: &str, c_key: &str, behind: &str) -> Option<String> {
        let now = seconds();
        let own = match own_of(c_key) {
            Ok(own) => own,
            Err(why) => return Some(laye_said::Words::of(500, why).says),
        };
        let (at, by) = asked_at(origin, of, at, own_name, &own.did, behind);
        not_theirs(laye_said::passkeys::is_to_one_begun(body.as_bytes(), &at, &by, now))
    }

    /// 「[Opus 5.6] A journey from mycelia's door, begun: the cookie that carries it. None for a door laye sends」
    /// 「[Opus 5.6] nobody back to.」
    pub fn journey(door: &str, own_name: &str, c_key: &str) -> Option<String> {
        let own = laye_said::told(own_of(c_key))?;
        let now = seconds();
        let ticket = laye_said::theirs(laye_said::door::open(&own.keypair, &doors_of(own_name), door, now))?;
        Some(laye_said::door::cookie(Some(&ticket)))
    }

    /// 「[Opus 5.6] Why a request on the way to being signed in is nobody's, by what it carries alone: a session」
    /// 「[Opus 5.6] or a journey no laye taken here signed. C is not woken for it.」
    pub fn nobodys(path: &str, cookies: &str, ticket: &str, own_name: &str, c_key: &str, behind: &str) -> Option<String> {
        let now = seconds();
        let own = match own_of(c_key) {
            Ok(own) => own,
            Err(why) => return Some(laye_said::Words::of(500, why).says),
        };
        let taken = layes(&own.did, behind);
        if path == "/laye/door/home/result" {
            let to = doors_of(own_name);
            return not_theirs(laye_said::door::opened(ticket, &laye_said::door::Doors { to: &to, begun_by: &taken }, now));
        }
        not_theirs(said::who_in_cookies(cookies, &taken, now))
    }

    /// 「[Opus 5.6] A sign-in begun for the passkeys the browser says are its own. None when it names none:」
    /// 「[Opus 5.6] then C says which there are.」
    pub fn begun(body: &str, origin: &str, of: &str, at: &str, own_name: &str, c_key: &str) -> Option<String> {
        let ids = laye_said::passkeys::named_in(body.as_bytes());
        if ids.is_empty() {
            return None;
        }
        let own = laye_said::told(own_of(c_key))?;
        let now = seconds();
        let begun = laye_said::passkeys::begin_for(&ids, &asked_at(origin, of, at, own_name, &own.did, "").0, &own.keypair, now);
        (begun.status == 200).then(|| begun.body.to_string())
    }

    /// 「[Opus 5.6] The Worker is another isolate than its Durable Object may be, and makes Errors too.」
    pub fn named_as(name: String) {
        laye_said::named_as(&name);
    }

    // "make it structurally impossible, to drop this shit."
    /// 「[Opus 5.6] Each Error let go of here since this was last asked, whole (src/told.rs).」
    pub fn let_go() -> Vec<String> {
        told::let_go()
    }

    /// 「[Opus 5.6] `takes` is called where there are some and no request ends to take them.」
    pub fn taken_by(takes: js_sys::Function) {
        told::taken_by(takes);
    }
}

fn seconds() -> u64 {
    (js_sys::Date::now() / 1000.0) as u64
}

/// 「[Opus 5.6] Why what somebody sent is not taken, in words for them alone.」
fn not_theirs<T>(read: laye_said::Result<T>) -> Option<String> {
    read.err().map(|why| laye_said::Words::of(401, why).says)
}

/// 「[Opus 5.6] What the deployment says of itself as `name`. Unset, as most are somewhere, is none.」
fn var(env: &Env, name: &str) -> Option<String> {
    let said = js_sys::Reflect::get(env, &name.into());
    let said = laye_said::told(said.map_err(|why| broke(format!("{name} was not read: {why:?}"))))?;
    said.as_string().filter(|said| !said.is_empty())
}

fn listed(these: &str) -> Vec<String> {
    these.split(',').map(str::trim).filter(|one| !one.is_empty()).map(str::to_string).collect()
}

fn passkeys_at(of: &str, at: &str) -> laye_said::passkeys::PasskeysAt {
    laye_said::passkeys::PasskeysAt { rp_id: of.to_string(), origins: listed(at) }
}

/// 「[Opus 5.6] Where a person signs in, by the origin that asks, and whose sign-ins are taken there: at this」
/// 「[Opus 5.6] laye's own name its own passkeys and nobody else's word, else those of the laye it is asked through.」
fn asked_at(origin: &str, of: &str, at: &str, own_name: &str, own: &str, behind: &str) -> (laye_said::passkeys::PasskeysAt, Vec<String>) {
    // 「[Opus 5.6] By its name alone: the origin whole is under the passkey's signature, and read there.」
    let from = laye_said::theirs(worker::Url::parse(origin).map_err(|e| broke(format!("{origin:?} is no origin: {e}"))));
    let from = from.and_then(|url| url.host_str().map(str::to_string));
    if !own_name.is_empty() && from.as_deref() == Some(own_name) {
        return (passkeys_at(own_name, &format!("https://{own_name}")), vec![own.to_string()]);
    }
    (passkeys_at(of, at), layes(own, behind))
}

/// 「[Opus 5.6] The doors a person is sent back to: mycelia's, and this laye's own.」
fn doors_of(own_name: &str) -> Vec<String> {
    let own = (!own_name.is_empty()).then(|| laye_said::own::door_of(own_name));
    laye_said::door::mycelias().into_iter().chain(own).collect()
}

/// 「[Opus 5.6] Whose sessions and sign-ins are taken here: C's own, and those of the laye behind it.」
fn layes(own: &str, behind: &str) -> Vec<String> {
    std::iter::once(own.to_string()).chain(listed(behind)).collect()
}

/// 「[Opus 5.5] Where a signature is taken for: laye's name, and each a laye in front of a node」
/// 「[Opus 5.5] asks C first by (SIGNED_AT_TOO), signed for it.」
fn signed_at(laye: &str, too: &str) -> Vec<String> {
    std::iter::once(laye)
        .chain(too.split(','))
        .map(str::trim)
        .filter(|o| !o.is_empty())
        .map(|o| format!("https://{o}"))
        .collect()
}

// 「[Opus 5.5] The Worker in front of Peer is src/sentry.js, so Sentry wraps a
// plain handler.」

#[durable_object]
pub struct Peer {
    state: Rc<State>,
    env: Env,
    held: Rc<RefCell<Option<Held>>>,
    /// 「[Opus 5.6] When each question on the phone is looked at next (src/phone.rs).」
    stands: phone::Stands,
    /// 「[Opus 5.6] Whether what this laye asks answers (src/told.rs).」
    standings: told::Standings,
}

/// 「[Opus 5.6] The peer, held only while somebody is connected to it: its timers and its connections keep」
/// 「[Opus 5.6] the Durable Object awake. What is asked of names and of what waits needs none of it.」
struct Held {
    accepting: Accepting,
    recent: Recent,
    /// 「[Opus 5.6] When a WebSocket was last handed in, in ms.」
    handed: Rc<Cell<f64>>,
}

/// 「[Opus 5.6] Who this laye is, by C_KEY: known without the peer.」
struct Own {
    keypair: laye_me::Keypair,
    peer: String,
    /// 「[Opus 5.5] C's did:key: what C collects is kept under it.」
    did: String,
}

/// 「[Opus 5.6] How long the peer stays with nobody connected: a dialer has this long to be let in.」
const NOBODY_FOR: f64 = 60_000.0;

fn is_let_go(connected: usize, last: f64, now: f64) -> bool {
    connected == 0 && now - last >= NOBODY_FOR
}

/// 「[Opus 5.6] The last laye events C said, newest last: what /health shows of the peer.」
type Recent = Rc<RefCell<VecDeque<String>>>;
const RECENT: usize = 50;

fn keep(recent: &Recent, line: String) {
    let mut held = recent.borrow_mut();
    if held.len() == RECENT {
        held.pop_front();
    }
    held.push_back(line);
}

/// 「[Opus 5.6] Who a laye is, by its key: the same in the Worker and in its Durable Object.」
fn own_of(c_key: &str) -> laye_said::Result<Own> {
    let key = base64::engine::general_purpose::STANDARD
        .decode(c_key.trim())
        .map_err(|e| broke(format!("C_KEY is not base64: {e}")))?;
    let keypair = laye_me::load(&key).map_err(|e| broke(format!("C_KEY is not a laye key: {e}")))?;
    let did = keypair
        .public()
        .try_into_ed25519()
        .map(|public| laye_me::didkey::encode(&public.to_bytes()))
        .map_err(|e| broke(format!("C_KEY is not an ed25519 key: {e}")))?;
    Ok(Own {
        peer: keypair.public().to_peer_id().to_string(),
        keypair,
        did,
    })
}

impl Peer {
    fn own(&self) -> laye_said::Result<Own> {
        let none = || broke("C_KEY is not set");
        own_of(&var(&self.env, "C_KEY").ok_or_else(none)?).map_err(|why| why.pass("this laye has no key of its own"))
    }

    fn kept(&self) -> kept::Kept<kept::InStorage> {
        kept::Kept(kept::InStorage(self.state.storage()))
    }

    /// 「[Opus 5.6] What the deployment says of itself as `name`, and nothing where it does not.」
    fn var(&self, name: &str) -> String {
        var(&self.env, name).unwrap_or_default()
    }

    /// 「[Opus 5.6] The peer, started when somebody dials and nobody was connected.」
    fn started(&self) -> laye_said::Result<()> {
        if self.held.borrow().is_some() {
            return Ok(());
        }
        let keypair = self.own()?.keypair;
        let listen = self.var("LISTEN");
        let topics = self
            .var("TOPICS")
            .split(',')
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .map(|t| Topic(t.to_string()))
            .collect();
        let (net, drive, accepting) =
            laye_net::new_accepting(keypair, IDENTIFY.into(), listen, topics)
                .map_err(|e| broke(format!("the peer did not start: {e}")))?;
        wasm_bindgen_futures::spawn_local(drive);
        let recent: Recent = Rc::new(RefCell::new(VecDeque::new()));
        let handed = Rc::new(Cell::new(js_sys::Date::now()));
        *self.held.borrow_mut() = Some(Held {
            accepting,
            recent: recent.clone(),
            handed: handed.clone(),
        });
        let held = self.held.clone();
        wasm_bindgen_futures::spawn_local(async move {
            let net = said(net, recent, handed).await;
            // 「[Opus 5.6] The swarm ends when Net is dropped. Both go at once: a dialer finds a peer or starts one.」
            held.borrow_mut().take();
            drop(net);
        });
        Ok(())
    }
}

impl Peer {
    // "so comms stay online, even when working on a QNTX heavily"
    /// 「[Opus 5.5] What a session says at laye's name, answered by C from what it keeps,」
    /// 「[Opus 5.5] or handed on to the laye behind C.」
    async fn said(&self, req: &mut Request, asked: said::Asked<'_>) -> Result<Response> {
        let own = match self.own() {
            Ok(own) => own,
            Err(why) => return failure(500, why),
        };
        if let said::Asked::SignIn(asked) = asked {
            return self.signing_in(req, &own, asked).await;
        }
        if let said::Asked::OfReading(asked) = asked {
            return self.saying_fine(req, &own, asked).await;
        }
        let did = own.did;
        let kept = self.kept();
        let too = self.var("SIGNED_AT_TOO");
        let origins = signed_at(&self.var("LAYE"), &too);
        let now = seconds();
        let authorization = req.headers().get("Authorization")?;
        // "ok, i agree with the plan"
        // 「[Opus 5.5] A person's own: their session, as the laye that signed them in issued」
        // 「[Opus 5.5] it (SESSIONS_FROM), and what C keeps of what waits on them.」
        if said::of_a_person(&asked) {
            let Some(bearer) = authorization
                .as_deref()
                .and_then(|a| a.strip_prefix("Bearer "))
            else {
                return handed_on("1");
            };
            let from = layes(&did, &self.var("SESSIONS_FROM"));
            let who = match said::who_bears_of(bearer.trim(), &from, now) {
                Ok(who) => who,
                Err(why) => return failure(401, why.pass("the session was not taken")),
            };
            let held = laye_said::collected::Collections {
                kept: &kept,
                laye: &did,
            };
            if matches!(asked, said::Asked::Watch) {
                return self.watching(&held, &who.person, &who.level).await;
            }
            let body = req.bytes().await?;
            let changes = matches!(asked, said::Asked::Act { .. });
            let on_the_island = req.headers().get(PRESSED_ON)?.as_deref() == Some("the island");
            let asked = match asked {
                said::Asked::Act { named, .. } if on_the_island => said::Asked::Act { named, from: "the island" },
                asked => asked,
            };
            let answer = said::person_answer(&held, asked, &who, &body, now).await;
            if changes && matches!(answer, said::Answer::Said(200, _)) {
                self.changed(&held, now).await;
            }
            return answered(answer);
        }
        let signed =
            match said::signer(&kept, authorization.as_deref(), &origins, now).await {
                Ok(Some(signed)) => signed,
                // 「[Opus 5.5] No session signed it: the laye behind C reads it.」
                Ok(None) => return handed_on("1"),
                Err(refused) => return answered(refused),
            };
        let own = self.keeps_own();
        let alone = own || req.headers().has(ALONE)?;
        let method = req.method().to_string();
        let body = req.bytes().await?;
        let held = laye_said::collected::Collections {
            kept: &kept,
            laye: &did,
        };
        // "ok, i agree with the plan"
        // 「[Opus 5.5] The keys whose signature admits a session's key.」
        let admitters = listed(&self.var("ADMITTERS"));
        let names = laye_said::names::Names {
            kept: &kept,
            admitters,
        };
        let changes = matches!(
            asked,
            said::Asked::Send { .. }
                | said::Asked::SendAlone { .. }
                | said::Asked::Received { .. }
                | said::Asked::TakeBack { .. }
                | said::Asked::Import
        );
        // "i want things that are overdue like that to still end up in ag for me to release when i start that session again"
        // 「[Fable 5.2] C has no clock of its own. As a machine reads its row, what nobody took waits」
        // 「[Fable 5.2] again, and whoever watches is handed it.」
        if matches!(asked, said::Asked::Row) {
            let (again, not) = held.waits_again(now).await;
            for why in not {
                let what = why.title().to_string();
                told::once(&kept, &what, why.pass("what nobody took does not wait again"), now).await;
            }
            if again > 0 {
                self.tell_watchers(&held).await;
            }
        }
        let asked = match asked {
            said::Asked::Send { name } if alone => said::Asked::SendAlone { name },
            asked => asked,
        };
        let only_reads = matches!(asked, said::Asked::Person { .. }) && method == "GET";
        let sent_to = match asked {
            said::Asked::Send { name } | said::Asked::SendAlone { name } => Some(name),
            _ => None,
        };
        let answer = if matches!(asked, said::Asked::LetIn) {
            let own_name = var(&self.env, OWN_NAME);
            let signs_people_in = listed(&self.var("SESSIONS_FROM"));
            said::let_in(&kept, &signed.subject, &signs_people_in, &did, own_name.as_deref(), &body).await
        } else if let said::Asked::Person { rest } = asked {
            self.person(&held, &signed.subject, &method, rest, &body, now).await
        } else if let Some((name, operator)) = self.operated() {
            let fine = laye_said::fine::Fine { kept: &kept, name: &name, operator: &operator, admitters: &names.admitters };
            said::answer_at_ones_own(&held, &names, &fine, asked, &signed.subject, &body, now).await
        } else {
            said::answer(&held, &names, asked, &signed.subject, &body, now).await
        };
        // "the receiver should be able to deal with not nice callers"
        // 「[Opus 5.5] Only what C answers is taken, before the answer leaves: no other request is」
        // 「[Opus 5.5] let in while C's storage is asked (kept.rs). What C hands on is presented」
        // 「[Opus 5.5] behind C, and C writes nothing of it.」
        // 「[Opus 5.5] What C did not do is not taken either: it is asked again as it was.」
        // 「[Opus 5.6] What became of a question is asked every 3 seconds, and only read: no row is written for it.」
        if matches!(answer, said::Answer::Said(..))
            && !only_reads
            && let Err(refused) = said::took(&kept, &signed, now).await
        {
            return answered(refused);
        }
        if changes && matches!(answer, said::Answer::Said(200, _)) {
            self.changed(&held, now).await;
        }
        let why = match (sent_to, &answer) {
            (Some(_), said::Answer::Said(200, _)) if own => {
                Some("it is the laye of the person whose agent said it".to_string())
            }
            (Some(_), said::Answer::Said(200, _)) if alone => {
                Some("their own laye did not take it".to_string())
            }
            (Some(name), said::Answer::Said(200, _)) => {
                match said::kept_because(&held, name, &signed.subject).await {
                    Ok(why) => why.map(str::to_string),
                    Err(unread) => Some(format!("why was not read: {}", laye_said::Words::of(500, unread).says)),
                }
            }
            _ => None,
        };
        let mut resp = answered(answer)?;
        if let Some(why) = why {
            resp.headers_mut().set(KEPT_WHY, &why)?;
        }
        Ok(resp)
    }

    // "and users and login"
    /// 「[Opus 5.6] A person signs in at C with their passkey: begun, or answered. Where C signs nobody in, it」
    /// 「[Opus 5.6] is the laye behind it that does.」
    async fn signing_in(&self, req: &mut Request, own: &Own, asked: said::SignIn) -> Result<Response> {
        let (Some(of), Some(at)) = (var(&self.env, PASSKEYS_OF), var(&self.env, PASSKEYS_AT)) else {
            return handed_on("1");
        };
        let own_name = self.var(OWN_NAME);
        let origin = req.headers().get("Origin")?.unwrap_or_default();
        let behind = self.var("SESSIONS_FROM");
        let (at, by) = asked_at(&origin, &of, &at, &own_name, &own.did, &behind);
        let kept = self.kept();
        let now = seconds();
        let body = req.bytes().await?;
        let taken = layes(&own.did, &behind);
        let to = doors_of(&own_name);
        let doors = laye_said::door::Doors { to: &to, begun_by: &taken };
        let cookies = req.headers().get("Cookie")?.unwrap_or_default();
        let who = || said::who_in_cookies(&cookies, &taken, now);
        let url = req.url()?;
        let named = |name: &str| {
            url.query_pairs().find(|(key, _)| key == name).map(|(_, value)| value.into_owned()).unwrap_or_default()
        };
        let mut set_door = None;
        let operator = self.var(OPERATOR);
        let its = laye_said::own::Own { at: &at, operator: &operator, laye: &own.did, key: &own.keypair };
        let answer = match asked {
            // 「[Opus 5.6] A passkey is made here for this laye's own name alone, and asked for from there.」
            said::SignIn::Own | said::SignIn::Made if own_name.is_empty() || at.rp_id != own_name => {
                laye_said::passkeys::refused(404, broke(format!("no passkey is made here for {origin:?}")))
            }
            said::SignIn::Own => {
                let ticket: serde_json::Value = laye_said::theirs(laye_said::kept_as("what was sent", &body)).unwrap_or_default();
                its.begin(&kept, ticket["home"].as_str().unwrap_or_default(), now).await
            }
            said::SignIn::Made => match its.finish(&kept, &body, now).await {
                Ok(passkey) => said::session_as(&kept, &passkey, &own.did, &own.keypair, now, "enrolled").await,
                Err((status, why)) => laye_said::passkeys::refused(status, why),
            },
            said::SignIn::Begin => laye_said::passkeys::begin(&kept, &at, &own.keypair, &body, now).await,
            said::SignIn::Finish => {
                said::signed_in(&kept, &at, &by, &own.did, &own.keypair, &body, now).await
            }
            said::SignIn::Me => match who() {
                Ok(who) => said::me(&kept, &who).await,
                Err(why) => laye_said::passkeys::refused(401, why),
            },
            // 「[Opus 5.6] The Worker sends them on (src/sentry.ts signingIn): it needs nothing that is kept.」
            said::SignIn::Home => return handed_on("1"),
            said::SignIn::Send => match who() {
                Ok(who) => {
                    let ticket = laye_said::passkeys::in_cookies(&cookies, laye_said::door::COOKIE).unwrap_or_default();
                    let sent = laye_said::door::send(&kept, ticket, &doors, &who, &own.did, &own.keypair, now).await;
                    set_door = Some(laye_said::door::cookie(None));
                    match sent {
                        Ok(to) => laye_said::passkeys::Answer { status: 200, body: serde_json::json!({ "to": to }), session: None },
                        Err((status, why)) => laye_said::passkeys::refused(status, why),
                    }
                }
                Err(why) => laye_said::passkeys::refused(401, why),
            },
            said::SignIn::Result => {
                said::collected_by_door(&kept, &named("home"), &named("door"), &doors, now).await
            }
        };
        let mut resp = Response::from_json(&answer.body)?.with_status(answer.status);
        if let Some(cookie) = set_door {
            resp.headers_mut().append("Set-Cookie", &cookie)?;
        }
        if let Some(session) = answer.session {
            resp.headers_mut().append("Set-Cookie", &laye_said::passkeys::cookie(Some(&session)))?;
        }
        Ok(resp)
    }

    /// 「[Opus 5.6] The name a person's own laye signs its operator in at, and who that is. None where it is nobody's own.」
    fn operated(&self) -> Option<(String, String)> {
        let said = |name: &str| Some(self.var(name)).filter(|said| !said.is_empty());
        Some((said(OWN_NAME)?, said(OPERATOR)?))
    }

    // "the story of Bob being OK with Alice looking at the transcripts of its named Agent: Robert"
    /// 「[Opus 5.6] The operator says who reads their agents, signed in here with this laye's own passkey. What they say」
    /// 「[Opus 5.6] is signed by the key that passkey gives, which this laye does not have.」
    async fn saying_fine(&self, req: &mut Request, own: &Own, asked: said::OfReading) -> Result<Response> {
        let Some((name, operator)) = self.operated() else {
            return handed_on("1");
        };
        if req.url()?.host_str() != Some(name.as_str()) {
            return handed_on("1");
        }
        let now = (js_sys::Date::now() / 1000.0) as u64;
        let cookies = req.headers().get("Cookie")?.unwrap_or_default();
        let who = match said::who_in_cookies(&cookies, std::slice::from_ref(&own.did), now) {
            Ok(who) => who,
            Err(why) => return failure(401, why.pass("the session was not taken")),
        };
        let kept = self.kept();
        match laye_said::people::same(&kept, &who.route, &operator).await {
            Ok(true) => {}
            Ok(false) => return failure(403, said::made(403, format!("{} does not operate {name}", who.route), "")),
            Err(why) => return failure(503, why.pass("whether they operate this laye was not read")),
        }
        let body = req.bytes().await?;
        // 「[Opus 5.6] What is said here is of agents this laye let in, whichever key did.」
        let fine = laye_said::fine::Fine { kept: &kept, name: &name, operator: &operator, admitters: &[] };
        let answer = match asked {
            said::OfReading::Shown => fine.shown().await,
            said::OfReading::Fine => fine.says(&body, now).await,
            said::OfReading::TakenBack => fine.takes_back(&body, now).await,
        };
        Ok(Response::from_json(&answer.body)?.with_status(answer.status))
    }

    // "so comms stay online, even when working on a QNTX heavily"
    /// 「[Opus 5.5] A person watching what waits on them: a WebSocket C keeps while C」
    /// 「[Opus 5.5] sleeps, tagged with who they are, handed what waits on them now.」
    async fn watching(&self, held: &Held_<'_>, person: &str, level: &str) -> Result<Response> {
        let pair = WebSocketPair::new()?;
        self.state
            .accept_websocket_with_tags(&pair.server, &[WATCH, person]);
        pair.server.serialize_attachment(Watcher {
            person: person.to_string(),
            level: level.to_string(),
        })?;
        pair.server.send_with_str(waits_on(held, person, level).await)?;
        Response::from_websocket(pair.client)
    }

    /// 「[Opus 5.6] What the person's own node hands this laye (src/node.rs).」
    async fn handed(&self, req: &mut Request, hands: laye_said::node::Hands<'_>) -> Result<Response> {
        let own = match self.own() {
            Ok(own) => own,
            Err(why) => return failure(500, why),
        };
        let kept = self.kept();
        let now = seconds();
        let authorization = req.headers().get("Authorization")?;
        let signed = match said::signer(&kept, authorization.as_deref(), &node::own_names(&self.env), now).await {
            Ok(Some(signed)) => signed,
            Ok(None) => return failure(401, said::made(401, "nothing was taken", "a node signs what it hands this laye")),
            Err(refused) => return answered(refused),
        };
        let body = req.bytes().await?;
        let held = laye_said::collected::Collections {
            kept: &kept,
            laye: &own.did,
        };
        let operator = self.var(OPERATOR);
        let answer = node::answer(&held, &node::Nodes::of(&self.env), &signed.subject, &operator, hands, &body, now).await;
        if matches!(answer, said::Answer::Said(..)) {
            if let Err(refused) = said::took(&kept, &signed, now).await {
                return answered(refused);
            }
            if !matches!(hands, laye_said::node::Hands::Task | laye_said::node::Hands::For(None)) {
                self.changed(&held, now).await;
            }
        }
        answered(answer)
    }

    fn keeps_own(&self) -> bool {
        self.var(KEEPS_OWN) == "yes"
    }

    /// 「[Opus 5.6] What waits changed: each who watches is handed it, and C wakes when the next of it is due.」
    async fn changed(&self, held: &Held_<'_>, now: u64) {
        self.tell_watchers(held).await;
        if self.keeps_own() {
            laye_said::told(self.deliver_due(held, now).await.map_err(|why| why.pass("what is due does not go by itself")));
        }
    }

    // "It releases by itself. Everything A said reaches agent B."
    /// 「[Opus 5.6] What is due goes, and C asks to be woken for the next. It sleeps until then.」
    async fn deliver_due(&self, held: &Held_<'_>, now: u64) -> laye_said::Result<()> {
        let due = said::deliver_own_due(held, now).await;
        for (what, why) in due.not {
            told::once(held.kept, &what, why.pass("what was collected and due was not delivered"), now).await;
        }
        if due.gone > 0 {
            self.tell_watchers(held).await;
        }
        let back = node::hand_back(held.kept, &node::Nodes::of(&self.env), &self.standings, &self.own()?, now).await;
        let again = !back.is_empty();
        for (what, why) in back {
            told::once(held.kept, &what, why, now).await;
        }
        if again {
            kept::InStorage(self.state.storage())
                .wakes_by((now + said::TRIED_AGAIN).saturating_mul(1000))
                .await?;
        }
        match due.next {
            Some(at) => kept::InStorage(self.state.storage()).wakes_by(at.saturating_mul(1000)).await,
            None => Ok(()),
        }
    }

    // "laye should be your own, C."
    /// 「[Fable 5.2] What waits changed: each who watches is handed it, and this laye brings its person's phone up to」
    /// 「[Fable 5.2] date itself (src/phone.rs speaks).」
    async fn tell_watchers(&self, held: &Held_<'_>) {
        tell_watchers(&self.state, held).await;
        match self.own() {
            Ok(own) => {
                if let Some(asks) = phone::Asks::of(&self.state, &self.env, &self.stands, &self.standings, own) {
                    asks.speaks_beside();
                }
            }
            Err(why) => why.pass("nothing of what waits is brought to a phone").tell(),
        }
    }

    // "we will never everpay a cent to cloudfront as along as we can do something on our side"
    /// 「[Fable 5.2] The service tells this laye that something was pressed on what one of its agents wants to say. This」
    /// 「[Fable 5.2] laye reads the press from the service and does it. What failed is answered, so the phone that pressed」
    /// 「[Fable 5.2] is told why by the service.」
    async fn told_of_a_press(&self, req: &mut Request, word: &str) -> Result<Response> {
        #[derive(serde::Deserialize)]
        struct Told {
            activity: String,
        }
        let own = match self.own() {
            Ok(own) => own,
            Err(why) => return failure(500, why),
        };
        let did = own.did.clone();
        let Some(asks) = phone::Asks::of(&self.state, &self.env, &self.stands, &self.standings, own) else {
            return failure(404, said::made(404, "this laye puts nothing on a phone", "no service is named to it"));
        };
        let told: Told = match req.json().await {
            Ok(told) => told,
            Err(why) => return failure(400, said::made(400, "what the service told of a press did not read", why.to_string())),
        };
        let pressed = match asks.pressed(word, &told.activity).await {
            Ok(pressed) => pressed,
            Err((status, refused)) => return failure(status, refused),
        };
        if pressed.changed {
            let kept = self.kept();
            let held = laye_said::collected::Collections { kept: &kept, laye: &did };
            self.changed(&held, seconds()).await;
        } else {
            asks.speaks_beside();
        }
        match pressed.failed {
            Some(failed) => failure(500, failed),
            None => Response::ok("done"),
        }
    }

    // "it arrives to me on my phone / via laye / as a live activity / and i answer from my phone"
    /// 「[Opus 5.6] A session asks its person, or what became of it (laye-rns asked.rs). What it asked at the laye」
    /// 「[Opus 5.6] behind this one, or as a key this one never admitted, is that one's to answer.」
    async fn person(&self, held: &Held_<'_>, subject: &str, method: &str, rest: &str, body: &[u8], now: u64) -> said::Answer {
        let asks = match self.own() {
            Ok(own) => phone::Asks::of(&self.state, &self.env, &self.stands, &self.standings, own),
            Err(why) => return said::Answer::failed(500, why),
        };
        let has_behind = self.has_behind();
        if asks.is_none() && has_behind {
            return said::Answer::HandOn;
        }
        let mut under = rest.trim_start_matches('/').split('/');
        let id = under.next().unwrap_or_default();
        if let Some(asks) = &asks
            && method == "GET"
        {
            asks.asked_after(id).await;
        }
        let phone = asks.as_ref().map(|asks| asks.phone(held.kept));
        let became = laye_rns::answered(held, phone.as_ref(), subject, method, rest, body, now).await;
        if became.changed.is_some() {
            self.tell_watchers(held).await;
        }
        match became.answer {
            Ok(answer) => {
                if became.changed.is_some()
                    && let Some(asks) = &asks
                {
                    asks.changed_at(answer["id"].as_str().unwrap_or(id));
                }
                said::Answer::Said(200, answer.to_string())
            }
            Err((status @ (403 | 404), why)) if has_behind => {
                laye_said::in_front(status, &why);
                said::Answer::HandOn
            }
            Err((status, why)) => said::Answer::failed(status, why.pass("this laye did not take the question")),
        }
    }

    fn has_behind(&self) -> bool {
        var(&self.env, "LAYE").is_some()
    }
}

/// 「[Opus 5.5] Each person watching is handed what waits on them, whole, as it is now.」
async fn tell_watchers(state: &State, held: &Held_<'_>) {
    for ws in state.get_websockets_with_tag(WATCH) {
        let who = ws.deserialize_attachment::<Watcher>().map_err(|e| broke(format!("whose a watch is was not read: {e}")));
        let Some(who) = laye_said::told(who).flatten() else { continue };
        let said = waits_on(held, &who.person, &who.level).await;
        if let Err(e) = ws.send_with_str(said) {
            broke(format!("what waits on {} was not handed to its watch: {e}", who.person)).tell();
        }
    }
}

/// 「[Opus 5.6] What waits on a person as their watch is handed it, or why it was not read.」
async fn waits_on(held: &Held_<'_>, person: &str, level: &str) -> String {
    match held.shown_to(person, level).await {
        Ok(seen) => serde_json::json!({ "collected": seen }),
        Err(why) => laye_said::Words::of(503, why.pass(format!("what waits on {person} was not read"))).json(),
    }
    .to_string()
}

/// 「[Opus 5.5] What C keeps of what is said, as Peer::said holds it.」
type Held_<'a> = laye_said::collected::Collections<'a, kept::Kept<kept::InStorage>>;

/// 「[Opus 5.5] The tag every watch of what waits carries, beside the person it is for.」
const WATCH: &str = "watch";

/// 「[Opus 5.5] Who a watch is for, kept with it while C sleeps.」
#[derive(serde::Serialize, serde::Deserialize)]
struct Watcher {
    person: String,
    level: String,
}

/// 「[Opus 5.5] C's answer as a response; one that is not C's goes on.」
fn answered(answer: said::Answer) -> Result<Response> {
    match answer {
        said::Answer::Said(status, words) => {
            let mut resp = Response::ok(words)?.with_status(status);
            resp.headers_mut().set("Content-Type", "application/json")?;
            Ok(resp)
        }
        said::Answer::Failed(status, error) => failure(status, *error),
        said::Answer::HandOn => handed_on("1"),
        said::Answer::Own => handed_on("own"),
    }
}

// "Errors are sacred. Never collapsed, dropped, swallowed or suppressed."
/// 「[Opus 5.5] What C did not do, answered with the Error whole. What is C's own, from 500, is told.」
fn failure(status: u16, error: sacred_error::Error) -> Result<Response> {
    laye_said::in_front(status, &error);
    Ok(Response::from_json(&error)?.with_status(status))
}

/// 「[Opus 5.5] C does not answer this: src/sentry.js hands it on as it came.」
fn handed_on(whose: &str) -> Result<Response> {
    let mut resp = Response::error("not this laye's to answer", 404)?;
    resp.headers_mut().set(HANDS_ON, whose)?;
    Ok(resp)
}

/// 「[Opus 5.6] What that C did not do what it woke for is told as (src/told.rs once).」
const WOKE: &str = "woke";

// "a bad sender should not be able to echaust the free tier,"
/// 「[Opus 5.6] What went wrong between C and who dials it, by its kind: one Error an hour for each, and each」
/// 「[Opus 5.6] event itself in /health. There are as many kinds as laye-net names, whoever dials.」
#[derive(Default)]
struct Wrong(std::collections::BTreeMap<String, (u64, String)>);

impl Wrong {
    fn tell(&mut self, kind: &str, line: &str, hour: u64) {
        let why = said::made(500, format!("the peer: {kind}"), line);
        match self.0.get(kind) {
            Some((at, id)) if *at == hour => why.repeats(id),
            _ => {
                self.0.insert(kind.to_string(), (hour, why.id().to_string()));
                why.tell();
            }
        }
    }
}

/// 「[Opus 5.6] The name laye-net has for what an event is, and for which failure where it is one.」
fn kind_of(event: &serde_json::Value) -> String {
    let named = |it: &serde_json::Value| match it {
        serde_json::Value::String(name) => Some(name.clone()),
        serde_json::Value::Object(of) => of
            .get("type")
            .or_else(|| of.get("kind"))
            .and_then(serde_json::Value::as_str)
            .map(str::to_string)
            .or_else(|| of.keys().next().cloned()),
        _ => None,
    };
    let Some(name) = named(event) else { return "an event without a name".into() };
    match event.get(&name).and_then(named) {
        Some(under) => format!("{name} {under}"),
        None => name,
    }
}

/// 「[Opus 5.5] Every laye event, kept for /health.」
/// 「[Opus 5.6] It ends, and hands Net back, when nobody has been connected for NOBODY_FOR.」
async fn said(net: Net, recent: Recent, handed: Rc<Cell<f64>>) -> Net {
    let mut connected = HashSet::new();
    let mut wrong = Wrong::default();
    loop {
        let hour = (js_sys::Date::now() / 3_600_000.0) as u64;
        for event in net.poll_events() {
            match &event {
                NetEvent::PeerUp { peer, .. } => {
                    connected.insert(peer.0.clone());
                }
                NetEvent::PeerDown { peer, .. } => {
                    connected.remove(&peer.0);
                    handed.set(js_sys::Date::now());
                }
                _ => {}
            }
            match serde_json::to_value(&event) {
                Ok(said) => {
                    let line = said.to_string();
                    if matches!(event, NetEvent::Error(_) | NetEvent::Unreachable { .. }) {
                        wrong.tell(&kind_of(&said), &line, hour);
                    }
                    keep(&recent, line);
                }
                Err(e) => wrong.tell("a laye event did not serialize", &e.to_string(), hour),
            }
        }
        told::handed_over();
        if is_let_go(connected.len(), handed.get(), js_sys::Date::now()) {
            return net;
        }
        futures_timer::Delay::new(Duration::from_millis(200)).await;
    }
}

impl DurableObject for Peer {
    fn new(state: State, env: Env) -> Self {
        if let Some(name) = var(&env, "NAME") {
            laye_said::named_as(&name);
        }
        // 「[Opus 5.6] One isolate is one deployment, so the zone it holds already is this one.」
        if let Some(zone) = var(&env, NIGHT_ZONE) {
            match zone.parse() {
                Ok(zone) => {
                    laye_said::collected::keep_night(zone);
                }
                Err(why) => broke(format!("{NIGHT_ZONE} is no zone, and nothing waits for the morning: {why}")).tell(),
            }
        }
        if let Some(wait) = var(&env, WAIT_SECONDS) {
            match wait.parse() {
                Ok(seconds) => {
                    laye_said::collected::keep_wait(seconds);
                }
                Err(why) => broke(format!("{WAIT_SECONDS} is no number of seconds, and laye's own stands: {why}")).tell(),
            }
        }
        let state = Rc::new(state);
        Self {
            standings: told::Standings::of(&state),
            state,
            env,
            held: Rc::new(RefCell::new(None)),
            stands: phone::Stands::default(),
        }
    }

    // "if we want to keep things longer that is an intentional act, not something the system should decide to just linger on."
    /// 「[Opus 5.6] C wakes to take out what is over. What it could not is said, and Cloudflare asks again.」
    async fn alarm(&self) -> Result<Response> {
        let woke = self.wakes().await;
        match woke {
            Ok(pass) => {
                told::over(&self.kept(), WOKE).await;
                Response::ok(format!("{} read, {} taken out", pass.read, pass.out))
            }
            Err(why) => {
                let why = why.pass("this laye woke, and did not do all it woke for");
                told::once(&self.kept(), WOKE, why.clone(), seconds()).await;
                failure(500, why)
            }
        }
    }

    async fn fetch(&self, mut req: Request) -> Result<Response> {
        let path = req.path();
        match self.answers(&mut req).await {
            Ok(answered) => Ok(answered),
            Err(e) => failure(500, broke(format!("this laye did not answer {}: {e}", laye_said::route_of(&path)))),
        }
    }
}

impl Peer {
    async fn wakes(&self) -> laye_said::Result<kept::Pass> {
        if self.keeps_own() {
            let did = self.own()?.did;
            let kept = self.kept();
            let held = laye_said::collected::Collections {
                kept: &kept,
                laye: &did,
            };
            let now = seconds();
            self.deliver_due(&held, now).await?;
        }
        if let Some(asks) = phone::Asks::of(&self.state, &self.env, &self.stands, &self.standings, self.own()?) {
            asks.wakes().await.map_err(|why| why.pass("the questions on the phone were not read"))?;
            // 「[Fable 5.2] Its time came: what is about to go is alerted once more, and what was answered goes.」
            asks.speaks().await;
        }
        let pass = kept::InStorage(self.state.storage()).take_out_over().await;
        pass.map_err(|why| why.pass("what is over was not all taken out"))
    }

    async fn answers(&self, req: &mut Request) -> Result<Response> {
        let method = req.method().to_string();
        let path = req.path();
        if method == "POST"
            && let Some(word) = path.strip_prefix(laye_rns::speaks::TOLD)
        {
            return self.told_of_a_press(req, word).await;
        }
        if let Some(asked) = said::asked(&method, &path) {
            let nobody_has = said::nobody_has(&asked);
            let answered = self.said(req, asked).await?;
            if self.has_behind() || !answered.headers().has(HANDS_ON)? {
                return Ok(answered);
            }
            // "Bare error violated error axiom"
            // 「[Opus 5.6] Nothing is behind it to hand on to: why is said, and still that it is not this laye's, for」
            // 「[Opus 5.6] the CFLaye that asks one after another (src/front.ts inTurn).」
            let mut resp = failure(404, said::made(404, "this laye has no answer", nobody_has))?;
            resp.headers_mut().set(HANDS_ON, "1")?;
            return Ok(resp);
        }
        if self.keeps_own()
            && let Some(hands) = laye_said::node::hands(&method, &path)
        {
            return self.handed(req, hands).await;
        }
        // "The Node should state their own name right?"
        // 「[Opus 5.6] A node takes back only what the laye it hands to signed, by the key that laye says here.」
        if self.keeps_own() && method == "GET" && path == laye_said::itself::PATH {
            return match self.own() {
                Ok(own) => Response::from_json(&laye_said::itself::document(&own.did)),
                Err(why) => failure(500, why),
            };
        }
        // "connectivity is state btw."
        // 「[Opus 5.6] Told by src/sentry.ts reached alone, which lets no such request in from outside.」
        if path == "/of-itself/reached" {
            #[derive(serde::Deserialize)]
            struct Asked {
                what: String,
                why: Option<String>,
            }
            let asked: Asked = req.json().await?;
            let done = asked.why.map_or(Ok(()), |why| Err(broke(why)));
            let id = self.standings.heard(&asked.what, seconds(), done).await.err().map(|why| why.id().to_string());
            return Response::from_json(&serde_json::json!({ "id": id }));
        }
        if req.path() == "/peer" {
            let peer = match self.own() {
                Ok(own) => own.peer,
                Err(why) => return failure(500, why),
            };
            let dial = format!("{}/p2p/{peer}", self.var("LISTEN"));
            // "nothing you create is a black box"
            // 「[Opus 5.6] How far C is in taking out what is over (src/kept.rs Pass), or why that was not read.」
            let over = match kept::InStorage(self.state.storage()).pass().await {
                Ok(pass) => serde_json::json!({ "read": pass.read, "out": pass.out, "whole": pass.is_whole() }),
                Err(why) => laye_said::Words::of(500, why).json(),
            };
            // "connectivity is state btw."
            let asks = match self.standings.each().await {
                Ok(each) => serde_json::json!(each),
                Err(why) => laye_said::Words::of(500, why).json(),
            };
            let held = self.held.borrow();
            let recent = held.as_ref().map(|held| held.recent.borrow().clone()).unwrap_or_default();
            // 「[Opus 5.6] awake: whether the peer is held, which keeps the Durable Object awake with it.」
            return Response::from_json(
                &serde_json::json!({ "peer": peer, "dial": dial, "awake": held.is_some(), "over": over, "asks": asks, "recent": recent }),
            );
        }
        if req.headers().get("Upgrade")?.as_deref() != Some("websocket") {
            return failure(426, said::made(426, "a peer dials here with a WebSocket", ""));
        }
        if let Err(why) = self.started() {
            return failure(500, why.pass("the peer did not start"));
        }
        let pair = WebSocketPair::new()?;
        let socket: &web_sys::WebSocket = pair.server.as_ref();
        // 「[Opus 5.6] Handed in first, so laye-net listens before the first byte can come.」
        let taken = self
            .held
            .borrow()
            .as_ref()
            .ok_or_else(|| broke("the peer is gone"))
            .and_then(|held| {
                held.handed.set(js_sys::Date::now());
                held.accepting.accept(socket.clone()).map_err(|e| broke(format!("the WebSocket was not handed to the peer: {e}")))
            });
        if let Err(why) = taken {
            return failure(503, why);
        }
        pair.server.accept()?;
        if let Some(held) = self.held.borrow().as_ref() {
            keep(&held.recent, "a WebSocket was handed to the peer".into());
        }
        Response::from_websocket(pair.client)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wasm_bindgen_test::wasm_bindgen_test;

    // "a bad sender should not be able to echaust the free tier,"
    #[wasm_bindgen_test]
    fn what_a_dialer_does_wrong_over_and_over_is_one_error_an_hour() {
        told::let_go();
        let mut wrong = Wrong::default();
        for n in 0..1000 {
            wrong.tell("Error NotConnected", &format!("dialer {n}"), 7);
        }
        assert_eq!(told::let_go().len(), 1);
        wrong.tell("Error NotConnected", "another hour", 8);
        wrong.tell("Unreachable", "another kind", 8);
        assert_eq!(told::let_go().len(), 2);
    }

    #[wasm_bindgen_test]
    fn the_peer_is_let_go_only_when_nobody_was_connected_for_a_while() {
        assert!(!is_let_go(1, 0.0, NOBODY_FOR * 100.0), "somebody is connected");
        assert!(!is_let_go(0, 1000.0, 999.0 + NOBODY_FOR), "a dialer is still being let in");
        assert!(is_let_go(0, 1000.0, 1000.0 + NOBODY_FOR));
    }

    // "but these are' layes' what  if laye adds another one"
    #[wasm_bindgen_test]
    fn the_door_is_what_laye_names() {
        assert!(AtC::at_c("POST", "/a2a/Slate/message:send"));
        assert!(AtC::at_c("POST", "/laye/kept/import"));
        assert!(!AtC::at_c("GET", "/laye/me"));
    }

    // "c should not care about a bad sender"
    #[wasm_bindgen_test]
    fn the_worker_keeps_by_who_signed_as_the_durable_object_reads_it() {
        let key = laye_me::fresh();
        let did = laye_me::didkey::encode(&key.public().try_into_ed25519().expect("ed25519").to_bytes());
        let now = seconds();
        let sign = |aud: &str| {
            laye_said::jwt::sign(
                &key,
                &laye_said::jwt::Claims {
                    iss: did.clone(),
                    sub: did.clone(),
                    aud: vec![aud.into()],
                    exp: now + 30,
                    jti: laye_said::jwt::fresh_jti(),
                    ..Default::default()
                },
            )
            .map(|t| format!("Signed {t}"))
        };
        let at_c = sign("https://c.example").expect("signed");
        assert_eq!(AtC::signer(&at_c, "laye.ground.institute", "q.example,c.example"), Some(did.clone()));
        let elsewhere = sign("https://elsewhere.example").expect("signed");
        assert_eq!(AtC::signer(&elsewhere, "laye.ground.institute", "c.example"), None);
        assert_eq!(AtC::signer("Bearer x", "laye.ground.institute", "c.example"), None);
        assert_eq!(
            signed_at("", "c.example"),
            ["https://c.example"],
            "in front of no laye, it is signed for by its own name alone"
        );
        assert_eq!(
            signed_at("laye.ground.institute", " q.example, ,c.example"),
            ["https://laye.ground.institute", "https://q.example", "https://c.example"]
        );
    }
}
