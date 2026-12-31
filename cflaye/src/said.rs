// "ok, but i wanted laye to own A2A, in a proper way."
// "so comms stay online, even when working on a QNTX heavily"
// "ok, i accept this"
// "fully"

//! 「[Opus 5.5] What a session says to a name at laye, kept by C (laye PLAN P2P2A2A_006):」
//! 「[Opus 5.5] A2A's send, a Task asked after, and the receiver saying it received it, as」
//! 「[Opus 5.5] laye-front answers them, with laye-said's collections in C's Durable Object.」
//! 「[Opus 5.5] What C does not hold, a name it does not keep, or a request no session」
//! 「[Opus 5.5] signed, goes on as it came to the laye behind C.」

use std::sync::OnceLock;

use laye_said::collected::{Collections, TakenBack, Whose};
use laye_said::fine::Fine;
use laye_said::names::Names;
use laye_said::passkeys::{self, PasskeysAt};
use laye_said::sessions::Who;
use laye_said::{Op, Stays, Store, jwt};
use sacred_error::{Code, Error, Origin, Severity, What};
use serde_json::{Value, json};

// "how are we treating error's ? is any of it in line with the recent sacred-error work ?"
/// 「[Opus 5.5] C, as the layer that makes Errors: what breaks at C is said by C, as laye's own」
/// 「[Opus 5.5] are said by laye (laye-front's made).」
static HERE: OnceLock<(&'static str, Origin)> = OnceLock::new();

// "C will still be my C,"
// "the one of Brandon."
// "but LGI would be getting its own CFLaye"
/// 「[Opus 5.6] Each deployment says its own name (wrangler.jsonc NAME), and its Errors carry it: one」
/// 「[Opus 5.6] isolate is one deployment, so the first name said is the only one.」
pub fn named_as(name: &str) {
    HERE.get_or_init(|| {
        let name: &'static str = Box::leak(name.to_string().into_boxed_str());
        (name, Origin::new(name, clock))
    });
}

/// 「[Opus 5.6] Before it is named, it is laye, and it can still be named.」
static UNNAMED: (&str, Origin) = ("laye", Origin::new("laye", clock));

fn here() -> &'static (&'static str, Origin) {
    HERE.get().unwrap_or(&UNNAMED)
}

fn clock() -> String {
    js_sys::Date::new_0().to_iso_string().into()
}

/// 「[Opus 5.5] Every Error C makes carries A2UI's code, as laye's do.」
const A2UI: &str = sacred_error::A2UI_DOMAIN;

/// 「[Opus 5.5] What C keeps refused to be read or written: C's own fault, at no caller's.」
pub const NOT_KEPT: &str = "what this laye keeps could not be read or written";

/// 「[Opus 5.5] An Error C makes where C is where it broke: what was not done, and what was said of」
/// 「[Opus 5.5] it. Under 500 it is how it was asked; from 500 it is C's own.」
#[track_caller]
pub fn made(status: u16, title: impl Into<String>, why: impl Into<String>) -> Error {
    let severity = if status >= 500 {
        Severity::Error
    } else {
        Severity::Warn
    };
    let (name, origin) = here();
    let mut what = What::new(severity, *name, title, why);
    // 「[Opus 5.5] What was asked wrongly is A2UI's validation failure; anything else is an act not done.」
    let reason = if status == 400 {
        "VALIDATION_FAILED"
    } else {
        "EXECUTION_ERROR"
    };
    what.code = Some(Code::new(A2UI, reason));
    origin.make(what)
}

/// 「[Opus 5.5] What laye-said answered with words: done, or C's Error of what was not.」
fn said(status: u16, words: String, not_done: &str) -> Answer {
    if status == 200 {
        Answer::Said(200, words)
    } else {
        Answer::failed(status, made(status, not_done, words))
    }
}

/// 「[Opus 5.5] What C makes of a request at laye's name.」
#[derive(Debug)]
pub enum Answer {
    /// 「[Opus 5.5] C's own answer: its status and its body.」
    Said(u16, String),
    /// 「[Opus 5.5] What C did not do: its status and the Error, answered whole.」
    Failed(u16, Box<Error>),
    /// 「[Opus 5.5] Not C's to answer: it goes on as it came.」
    HandOn,
    // "I'd keep LGI for what happens between people, and let your cluster recognise you by itself."
    // "so LGI doesnt own my own users, those stay mine."
    /// 「[Fable 5.2] Said by one of a person's agents to another of theirs: their own laye's to keep,」
    /// 「[Fable 5.2] and C's only where that laye does not take it (src/front.js own).」
    Own,
}

impl Answer {
    fn failed(status: u16, error: Error) -> Self {
        Self::Failed(status, Box::new(error))
    }
}

// "Bare error violated error axiom"
/// 「[Opus 5.6] Why what is not this laye's to answer has no answer, where no laye stands behind it.」
pub fn nobody_has(asked: &Asked<'_>) -> String {
    match asked {
        Asked::Send { name } | Asked::SendAlone { name } => {
            format!("nobody goes by the name {} at this laye", name.replace("%20", " "))
        }
        Asked::Task { id } | Asked::TakeBack { id } => format!("nothing was said at this laye as the Task {id}"),
        Asked::Received { id } => format!("nothing on the row at this laye is {id}"),
        Asked::Row => "this laye knows no person the asking key is of".into(),
        Asked::Collected | Asked::Watch => "no person's session came with this".into(),
        Asked::Act { .. } => "what was pressed no longer waits at this laye, or came with no person's session".into(),
        Asked::SignIn(_) => "nobody signs in at this laye here".into(),
        Asked::Person { .. } => "nobody signed this question, or this laye keeps none".into(),
        Asked::OfReading(_) => "who reads an agent is said at its person's own laye, by that laye's own name".into(),
        Asked::Admit | Asked::Name | Asked::Import | Asked::Export | Asked::LetIn => "nobody signed this".into(),
    }
}

/// 「[Opus 5.6] What is asked on the way to being signed in, by the passkey and back through mycelia's door.」
#[derive(Clone, Copy, PartialEq)]
pub enum SignIn {
    /// 「[Opus 5.6] `POST /laye/passkey/signin/begin`」
    Begin,
    /// 「[Opus 5.6] `POST /laye/passkey/signin/finish`: their passkey answered.」
    Finish,
    /// 「[Opus 5.6] `GET /laye/passkey/me`: who their session is.」
    Me,
    /// 「[Opus 5.6] `GET /laye/door/home`: mycelia sent them here.」
    Home,
    /// 「[Opus 5.6] `POST /laye/door/send`: signed in, they go back to it.」
    Send,
    /// 「[Opus 5.6] `GET /laye/door/home/result`: mycelia collects its session.」
    Result,
    /// 「[Opus 5.6] `POST /laye/passkey/enrol/begin`, at C's own name: its operator is there, shown by another laye.」
    Own,
    /// 「[Opus 5.6] `POST /laye/passkey/enrol/finish`: the passkey as made for C's own name.」
    Made,
}

/// 「[Opus 5.6] What a person says of who reads their agents, at their own laye (laye-said fine.rs).」
#[derive(Clone, Copy, PartialEq)]
pub enum OfReading {
    /// 「[Opus 5.6] `GET /laye/fine`: their agents, who reads each, and who could.」
    Shown,
    /// 「[Opus 5.6] `POST /laye/fine`」
    Fine,
    /// 「[Opus 5.6] `POST /laye/fine/back`: it is taken back.」
    TakenBack,
}

/// 「[Opus 5.5] What a request asks of C, by its method and path.」
pub enum Asked<'a> {
    /// 「[Opus 5.6] By the person in their own session, and signed besides (src/lib.rs saying_fine).」
    OfReading(OfReading),
    /// 「[Opus 5.5] `POST /a2a/<Name>/message:send`」
    Send { name: &'a str },
    /// 「[Fable 5.2] The same, once the laye behind C did not take it: C keeps it, whoever it is between.」
    SendAlone { name: &'a str },
    /// 「[Opus 5.5] `GET /a2a/<Name>/tasks/<id>`」
    Task { id: &'a str },
    /// 「[Opus 5.6] `POST /a2a/<Name>/tasks/<id>:cancel`: the agent that said it takes it back.」
    TakeBack { id: &'a str },
    /// 「[Opus 5.5] `GET /am/statusline/<id>`: the receiver taking what was said to it.」
    Received { id: &'a str },
    // "ok, i agree with the plan"
    /// 「[Opus 5.5] `POST /auth/admit`: a key laye takes admits a session's key.」
    Admit,
    /// 「[Opus 5.5] `POST /i/name`: a session takes a name, by its own key.」
    Name,
    /// 「[Opus 5.5] `POST /laye/kept/import`: admissions and names kept elsewhere, brought」
    /// 「[Opus 5.5] to C once by a key that admits, each where C keeps none yet.」
    Import,
    // "the problem is simple comprehension, i dont have it the way its given to me"
    /// 「[Opus 5.5] `POST /laye/kept/export`: who C admitted and the names it holds, handed to」
    /// 「[Opus 5.5] a key that admits, so the laye behind C knows an agent by its name too.」
    Export,
    // "and users and login"
    /// 「[Opus 5.6] `POST /laye/kept/let-in`: whose passkeys sign in here, whole, as the laye that lets」
    /// 「[Opus 5.6] people in says them.」
    LetIn,
    /// 「[Opus 5.6] A person signs in, by no session and no signature yet (src/lib.rs signing_in).」
    SignIn(SignIn),
    // "it arrives to me on my phone / via laye / as a live activity / and i answer from my phone"
    /// 「[Opus 5.6] `/laye/asked` and what is under it: a session asks its person (laye-rns asked.rs).」
    Person { rest: &'a str },
    /// 「[Opus 5.5] `GET /laye/collected`: what waits for the agents a person sees.」
    Collected,
    /// 「[Opus 5.5] `POST /laye/collected/act`, or `/laye/collected/<act>` as ag presses it:」
    /// 「[Opus 5.5] a person's press on what waits for one agent.」
    ///
    /// "and if it was via a live-activity or via ag"
    /// 「[Fable 5.2] `from` is where the press was made, as C took it in: laye's page at」
    /// 「[Fable 5.2] `/laye/collected/act`, ag at `/laye/collected/<act>` (mycelia.d,」
    /// 「[Fable 5.2] layePressUrlInto). Under `/api/` C is not told, and it is empty.」
    Act { named: Option<&'a str>, from: &'a str },
    /// 「[Opus 5.5] `GET /laye/collected/watch`, a WebSocket: what waits on a person, handed」
    /// 「[Opus 5.5] to them whole each time it changes at C.」
    Watch,
    /// 「[Opus 5.5] `GET /am/statusline`, as JSON: what C has left on the row of the person」
    /// 「[Opus 5.5] the asking key speaks for, which is where a release reaches a session.」
    Row,
}

/// 「[Opus 5.5] What may be brought to C by Import: who is admitted, who holds which name,」
/// 「[Opus 5.5] whose key is whose, and who a person is shown as, as laye-said keeps them.」
// "laye decides who a person is, by one id"
/// 「[Opus 5.5] And which of laye's Users each route reaches, so one human is one person here.」
const IMPORTED: [&str; 6] = [
    "/admitted/",
    "/names/",
    "/named/",
    "/keys/",
    "/people/",
    laye_said::people::ROUTES,
];

/// 「[Opus 5.5] What C hands by Export: who it admitted and the names it holds.」
const EXPORTED: [&str; 3] = ["/admitted/", "/names/", "/named/"];

/// 「[Opus 5.5] What a person does with what waits for an agent.」
const ACTS: [&str; 6] = ["release", "into", "hold", "later", "cancel", "edit"];

/// 「[Opus 5.5] Whether C answers this request itself; None goes on.」
pub fn asked<'a>(method: &str, path: &'a str) -> Option<Asked<'a>> {
    if method == "POST" && path == "/auth/admit" {
        return Some(Asked::Admit);
    }
    if method == "POST" && path == "/i/name" {
        return Some(Asked::Name);
    }
    if method == "POST" && path == "/laye/kept/import" {
        return Some(Asked::Import);
    }
    if method == "POST" && path == "/laye/kept/export" {
        return Some(Asked::Export);
    }
    if method == "POST" && path == "/laye/kept/let-in" {
        return Some(Asked::LetIn);
    }
    let signs_in = match (method, path) {
        ("POST", "/laye/passkey/signin/begin") => Some(SignIn::Begin),
        ("POST", "/laye/passkey/signin/finish") => Some(SignIn::Finish),
        ("GET", "/laye/passkey/me") => Some(SignIn::Me),
        ("GET", "/laye/door/home") => Some(SignIn::Home),
        ("POST", "/laye/door/send") => Some(SignIn::Send),
        ("GET", "/laye/door/home/result") => Some(SignIn::Result),
        ("POST", "/laye/passkey/enrol/begin") => Some(SignIn::Own),
        ("POST", "/laye/passkey/enrol/finish") => Some(SignIn::Made),
        _ => None,
    };
    if let Some(asked) = signs_in {
        return Some(Asked::SignIn(asked));
    }
    match (method, path) {
        ("GET", "/laye/fine") => return Some(Asked::OfReading(OfReading::Shown)),
        ("POST", "/laye/fine") => return Some(Asked::OfReading(OfReading::Fine)),
        ("POST", "/laye/fine/back") => return Some(Asked::OfReading(OfReading::TakenBack)),
        _ => {}
    }
    if path.starts_with(laye_rns::ASKED_PATH)
        && laye_said::at_c::at_c(method, path)
        && let Some(rest) = path.strip_prefix(laye_rns::ASKED_PATH)
    {
        return Some(Asked::Person { rest });
    }
    if method == "GET" && path == "/laye/collected" {
        return Some(Asked::Collected);
    }
    if method == "GET" && path == "/laye/collected/watch" {
        return Some(Asked::Watch);
    }
    if method == "GET" && path == "/am/statusline" {
        return Some(Asked::Row);
    }
    if method == "POST" {
        let act = path
            .strip_prefix("/api")
            .unwrap_or(path)
            .strip_prefix("/laye/collected/");
        if act == Some("act") {
            return Some(Asked::Act { named: None, from: "laye's page" });
        }
        if let Some(act) = act.filter(|act| ACTS.contains(act)) {
            let from = if path.starts_with("/api") { "" } else { "ag" };
            return Some(Asked::Act { named: Some(act), from });
        }
    }
    if let Some(rest) = path.strip_prefix("/a2a/") {
        let (name, rest) = rest.split_once('/')?;
        if name.is_empty() || name.contains('.') {
            return None;
        }
        if method == "POST" && rest == "message:send" {
            return Some(Asked::Send { name });
        }
        if method == "GET"
            && let Some(id) = rest.strip_prefix("tasks/")
            && !id.is_empty()
        {
            return Some(Asked::Task { id });
        }
        if method == "POST"
            && let Some(id) = rest.strip_prefix("tasks/").and_then(laye_said::at_c::taken_back)
        {
            return Some(Asked::TakeBack { id });
        }
        return None;
    }
    if method == "GET"
        && let Some(id) = path.strip_prefix("/am/statusline/")
        && !id.is_empty()
        && !id.contains('/')
    {
        return Some(Asked::Received { id });
    }
    None
}

/// 「[Opus 5.5] Where C keeps the jti of each signature it took, until it ends.」
const SEEN: &str = "/seen/";
/// 「[Opus 5.6] Seconds past its end that a signature is still known as presented: clocks differ.」
const SEEN_PAST: u64 = 300;

// "almost c down"
/// 「[Opus 5.6] When a signature C kept is over, by its value: those kept before 2026-12-26 say it nowhere」
/// 「[Opus 5.6] else. None for any other row.」
pub fn seen_until(key: &str, value: &[u8]) -> Option<u64> {
    key.strip_prefix(SEEN)?;
    let until: u64 = std::str::from_utf8(value).ok()?.parse().ok()?;
    Some(until.saturating_add(SEEN_PAST))
}

// "the receiver should be able to deal with not nice callers"
/// 「[Opus 5.5] A request's signature, read and not yet taken: who signed it, and where C keeps」
/// 「[Opus 5.5] that it was presented.」
pub struct Signed {
    pub subject: String,
    key: String,
    until: u64,
    at: i64,
}

/// 「[Opus 5.5] The session a request's signature is: its own key, for laye's origin,」
/// 「[Opus 5.5] short-lived, and not presented before. Else why not. Nothing is written: a」
/// 「[Opus 5.5] request C hands on is answered, and taken, behind C.」
pub async fn signer<S: Store>(
    kept: &S,
    authorization: Option<&str>,
    origins: &[String],
    now: u64,
) -> Result<Option<Signed>, Answer> {
    let Some(token) = authorization.and_then(|a| a.strip_prefix("Signed ")) else {
        return Ok(None);
    };
    let claims = jwt::signer(token.trim(), origins, now)
        .map_err(|why| Answer::failed(401, made(401, "the signature was not taken", why)))?;
    let key = format!("{SEEN}{}", claims.jti);
    let before = kept
        .get(&key)
        .await
        .map_err(|why| Answer::failed(503, made(503, NOT_KEPT, why)))?;
    let ended = |until: &[u8]| {
        std::str::from_utf8(until)
            .ok()
            .and_then(|u| u.parse::<u64>().ok())
            .is_some_and(|u| u <= now)
    };
    if before.as_ref().is_some_and(|kv| !ended(&kv.value)) {
        return Err(presented(&claims.jti));
    }
    Ok(Some(Signed {
        subject: claims.iss,
        key,
        until: claims.exp,
        at: before.map_or(0, |kv| kv.mod_revision),
    }))
}

/// 「[Opus 5.5] The signature of a request C answered, taken: presented once at C.」
pub async fn took<S: Store>(kept: &S, signed: &Signed, now: u64) -> Result<(), Answer> {
    let put = Op::Put(signed.key.clone(), signed.until.to_string().into_bytes(), Stays::until(signed.until + SEEN_PAST, now));
    match kept.txn(&[(&signed.key, signed.at)], vec![put]).await {
        Ok(true) => Ok(()),
        Ok(false) => Err(presented(signed.key.trim_start_matches(SEEN))),
        Err(why) => Err(Answer::failed(503, made(503, NOT_KEPT, why))),
    }
}

#[track_caller]
fn presented(jti: &str) -> Answer {
    Answer::failed(
        401,
        made(401, format!("the signature {jti} was already presented"), ""),
    )
}

/// 「[Opus 5.5] The agent holding a name: its DID and the name as it holds it.」
async fn named<S: Store>(kept: &S, name: &str) -> Result<Option<(String, String)>, String> {
    let name = name.replace("%20", " ");
    let Some(kv) = kept
        .get(&format!("/names/{}", name.to_ascii_lowercase()))
        .await?
    else {
        return Ok(None);
    };
    let held: Value = serde_json::from_slice(&kv.value)
        .map_err(|e| format!("the name {name} does not read: {e}"))?;
    Ok(held.get("did").and_then(Value::as_str).map(|did| {
        let called = held
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or(&name)
            .to_string();
        (did.to_string(), called)
    }))
}

/// 「[Opus 5.5] A context for what is said without one: a UUID, as A2A writes one.」
fn new_context() -> String {
    let hex = jwt::fresh_jti();
    let part = |from: usize, to: usize| hex.get(from..to).unwrap_or_default().to_string();
    format!(
        "{}-{}-{}-{}-{}",
        part(0, 8),
        part(8, 12),
        part(12, 16),
        part(16, 20),
        part(20, 32)
    )
}

/// 「[Opus 5.5] One field of a form a request carries: `did=...&label=...`, decoded.」
fn field(form: &str, name: &str) -> String {
    fields(form, name).next().unwrap_or_default()
}

/// 「[Opus 5.6] Each of a field a form carries more than once.」
fn fields<'f>(form: &'f str, name: &'f str) -> impl Iterator<Item = String> + 'f {
    form.split('&')
        .filter_map(|pair| pair.split_once('='))
        .filter(move |(key, _)| *key == name)
        .map(|(_, value)| decoded(value))
}

/// 「[Opus 5.5] A form's value as it was meant: `+` a space, `%XX` its byte.」
fn decoded(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while let Some(&b) = bytes.get(at) {
        match b {
            b'+' => out.push(b' '),
            b'%' => {
                let hex = bytes
                    .get(at + 1..at + 3)
                    .and_then(|h| std::str::from_utf8(h).ok())
                    .and_then(|h| u8::from_str_radix(h, 16).ok());
                if let Some(byte) = hex {
                    out.push(byte);
                    at += 2;
                } else {
                    out.push(b'%');
                }
            }
            other => out.push(other),
        }
        at += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// 「[Opus 5.5] Whether what is asked is a person's, in their session, and not a key's.」
pub fn of_a_person(asked: &Asked<'_>) -> bool {
    matches!(asked, Asked::Collected | Asked::Act { .. } | Asked::Watch)
}

// "so LGI doesnt own my own users, those stay mine."
/// 「[Opus 5.6] Who signs in here, whole, as a laye whose sessions are taken here says it, and nobody else.」
/// 「[Opus 5.6] A key that admits agents does not: an agent holds it, and would sign itself in as its person.」
pub async fn let_in<S: Store>(kept: &S, subject: &str, signs_people_in: &[String], laye: &str, own: Option<&str>, body: &[u8]) -> Answer {
    let not = |status: u16, title: String, why: String| Answer::failed(status, made(status, title, why));
    if !signs_people_in.iter().any(|one| one == subject) {
        return not(403, format!("{subject} signs nobody in, and does not say who signs in here"), String::new());
    }
    let these: std::collections::BTreeMap<String, passkeys::Passkey> = match serde_json::from_slice(body) {
        Ok(these) => these,
        Err(why) => return not(400, "who signs in here is {\"<credential id>\": <passkey>, ...}".into(), why.to_string()),
    };
    match passkeys::only_these(kept, own, &these).await {
        Ok((came, went)) => {
            Answer::Said(200, json!({ "came": came, "went": went, "signs_in": these.len(), "signs": laye }).to_string())
        }
        Err(why) => not(if these.is_empty() { 400 } else { 503 }, "who signs in here was not changed".into(), why),
    }
}

/// 「[Opus 5.6] A passkey answered at C: whose session it is, by the one id laye knows them by, and that」
/// 「[Opus 5.6] session. Who is let in is who the laye that lets people in said (LetIn).」
pub async fn signed_in<S: Store>(
    kept: &S,
    at: &PasskeysAt,
    begun_by: &[String],
    laye: &str,
    key: &laye_me::Keypair,
    body: &[u8],
    now: u64,
) -> passkeys::Answer {
    let passkey = match passkeys::finish(kept, at, begun_by, body, |_| Ok(()), now).await {
        Ok(passkey) => passkey,
        Err((status, why)) => return passkeys::refused(status, why),
    };
    session_as(kept, &passkey, laye, key, now, "asserted").await
}

/// 「[Opus 5.6] The session a passkey gets at C: who it is of, by the one id laye knows them by.」
pub async fn session_as<S: Store>(kept: &S, passkey: &passkeys::Passkey, laye: &str, key: &laye_me::Keypair, now: u64, how: &str) -> passkeys::Answer {
    let id = match laye_said::people::human(kept, &passkey.person).await {
        Ok(id) => id,
        Err(why) => return passkeys::refused(503, why),
    };
    let mut answer = passkeys::session_for(passkey, laye, key, now, how);
    if answer.session.is_none() {
        return answer;
    }
    match passkeys::session_of(&id, &passkey.person, &passkey.level, laye, key, now, passkeys::SESSION_LIFE) {
        Ok(session) => answer.session = Some(session),
        Err(why) => return passkeys::refused(500, format!("the session was not signed: {why}")),
    }
    if let Some(said) = answer.body.as_object_mut() {
        said.insert("user".into(), if id == passkey.person { serde_json::Value::Null } else { json!(id) });
    }
    answer
}

/// 「[Opus 5.6] Who the session in a request's cookies is, when one of these layes issued it.」
pub fn who_in_cookies(cookies: &str, layes: &[String], now: u64) -> Result<Who, String> {
    let session = passkeys::in_cookies(cookies, passkeys::SESSION_COOKIE)
        .ok_or_else(|| laye_said::governance::say("no-persons-session-is-presented", &[]))?;
    laye_said::sessions::of_any(layes, |laye| laye_said::sessions::who(session, laye, now))
}

/// 「[Opus 5.6] Who a session is, as the page that signed them in shows them.」
pub async fn me<S: Store>(kept: &S, who: &Who) -> passkeys::Answer {
    let shown = match passkeys::shown_by_passkey(kept, &who.route).await {
        Ok(shown) => shown,
        Err(why) => return passkeys::refused(503, why),
    };
    let user = (who.person != who.route).then_some(&who.person);
    passkeys::Answer {
        status: 200,
        body: json!({
            "person": who.route, "user": user, "goes_by": shown.goes_by, "level": who.level, "until": who.until,
            "name": shown.name, "picture": shown.picture, "account": shown.account,
        }),
        session: None,
    }
}

/// 「[Opus 5.6] The session mycelia's door collects, and who it admits, as the laye on q answers it.」
pub async fn collected_by_door<S: Store>(kept: &S, ticket: &str, door: &str, doors: &laye_said::door::Doors<'_>, now: u64) -> passkeys::Answer {
    let got = match laye_said::door::collect(kept, ticket, door, doors, now).await {
        Ok(got) => got,
        Err((status, why)) => return passkeys::refused(status, why),
    };
    // 「[Opus 5.6] The ticket is spent: what they are shown as not read is no reason to keep the session from it.」
    let shown = passkeys::shown_by_passkey(kept, &got.person).await.unwrap_or_else(|why| {
        worker::console_error!("{} is not shown to mycelia's door: {why}", got.person);
        passkeys::Shown::default()
    });
    passkeys::Answer {
        status: 200,
        body: json!({
            "admitted_as": got.person, "name": shown.name, "picture": shown.picture,
            "until": got.until, "session": got.token,
        }),
        session: None,
    }
}

/// 「[Opus 5.6] Who a bearer is, when one of these layes issued it: C itself, or the laye behind it.」
pub fn who_bears_of(token: &str, layes: &[String], now: u64) -> Result<Who, String> {
    laye_said::sessions::of_any(layes, |laye| who_bears(token, laye, now))
}

// "laye decides who a person is, by one id"
/// 「[Opus 5.5] Who a bearer is: the session mycelia's door collected, or the one laye's app」
/// 「[Opus 5.5] holds. Their id, and the route they came in by.」
pub fn who_bears(token: &str, laye: &str, now: u64) -> Result<Who, String> {
    laye_said::sessions::door_who(token, laye, now).or_else(|door| {
        laye_said::sessions::who(token, laye, now).map_err(|session| format!("{door}; {session}"))
    })
}

/// 「[Opus 5.5] C's answer to what a person asked in their session, or that it goes on:」
/// 「[Opus 5.5] what C keeps of what waits on them, and their press on what C keeps. What」
/// 「[Opus 5.5] C keeps nothing of for that agent is the laye behind C's to act on.」
pub async fn person_answer<S: Store>(
    held: &Collections<'_, S>,
    asked: Asked<'_>,
    who: &Who,
    body: &[u8],
    now: u64,
) -> Answer {
    // 「[Opus 5.5] Whose it is goes by their id. What is said of them names the route they」
    // 「[Opus 5.5] came in by, as laye says it.」
    let (person, level, by) = (
        who.person.as_str(),
        who.level.as_str(),
        who.route.as_str(),
    );
    let failed = |why: String| Answer::failed(503, made(503, NOT_KEPT, why));
    match asked {
        Asked::Collected => match held.shown_to(person, level).await {
            Ok(seen) => Answer::Said(200, json!({ "collected": seen }).to_string()),
            Err(why) => failed(why),
        },
        Asked::Act { named, from } => {
            let (did, collection, act) = match laye_said::collected::press(named, body) {
                Ok(pressed) => pressed,
                Err((status, why)) => {
                    return Answer::failed(status, made(status, "what was pressed was not done", why));
                }
            };
            let kept = match held
                .kept
                .under(&format!("{}{}/{did}", laye_said::collected::COLLECTED, held.laye))
                .await
            {
                Ok(kept) => kept,
                Err(why) => return failed(why),
            };
            if kept.is_empty() {
                return Answer::HandOn;
            }
            // "why cant i deny it"
            // 「[Opus 5.5] A collection C does not hold is the laye behind C's, even where C holds」
            // 「[Opus 5.5] others for the same key: that laye puts a key to admit before its ROOT.」
            if let Some(id) = collection.as_deref()
                && !kept.iter().any(|(key, _)| key.rsplit('/').next() == Some(id))
            {
                return Answer::HandOn;
            }
            if !held.theirs(&did, person, level).await {
                return Answer::failed(
                    403,
                    made(403, format!("what waits for {did} is not {by}'s to act on"), ""),
                );
            }
            // "in truth there is always the Agent name,  and yes indeed that me a person, and in this case ROOT <-- so listen to it"
            let let_go =
                laye_said::collected::By::pressed(by, level == laye_said::sessions::ROOT, from);
            match held.act(&did, collection.as_deref(), &act, let_go, now).await {
                Ok(mut after) if after.len() == 1 => {
                    Answer::Said(200, json!(after.remove(0)).to_string())
                }
                Ok(after) => Answer::Said(200, json!({ "collected": after }).to_string()),
                Err(failure) => Answer::failed(409, failure.pass("this laye answered the press")),
            }
        }
        _ => Answer::HandOn,
    }
}

// "nothing you create is a black box"
/// 「[Fable 5.2] Why what `from` says to `to` is C's to keep, as their own laye told C of them」
/// 「[Fable 5.2] (/keys/); None when both are one person's.」
pub async fn between<S: Store>(
    held: &Collections<'_, S>,
    from: &str,
    to: &str,
) -> Result<Option<&'static str>, String> {
    let Some(from) = held.person_of_key(from).await? else {
        return Ok(Some("this laye knows no person the sender's key is of"));
    };
    let Some(to) = held.person_of_key(to).await? else {
        return Ok(Some("this laye knows no person the receiver's key is of"));
    };
    Ok((!laye_said::people::same(held.kept, &from, &to).await?)
        .then_some("the sender and the receiver are two people's"))
}

// "yeah, but the idea is, i have my own laye the C one in Cloudflare and AWS could technically go down and i am fine for laye's A2a"
/// 「[Opus 5.6] What of one person's own agents is due goes by itself, and what of it goes next, and when.」
/// 「[Opus 5.6] What is said between two people goes only as a person lets it go. Why any did not go is said.」
pub async fn deliver_own_due<S: Store>(held: &Collections<'_, S>, now: u64) -> Due {
    let mut due = Due::default();
    let all = match held.all().await {
        Ok(all) => all,
        Err(why) => {
            due.not.push(why);
            due.next = Some(now + TRIED_AGAIN);
            return due;
        }
    };
    for one in all {
        let Some(goes) = one.next_goes().filter(|goes| now <= goes + LATE_AT_MOST) else {
            continue;
        };
        let next = match between(held, &one.from_did, &one.did).await {
            Ok(Some(_)) => continue,
            Ok(None) if now < goes => goes,
            Ok(None) => match held.deliver_if_due(&one, now).await {
                Ok(gone) => {
                    due.gone += usize::from(gone);
                    continue;
                }
                Err(why) => {
                    due.not.push(why);
                    now + TRIED_AGAIN
                }
            },
            Err(why) => {
                due.not.push(why);
                now + TRIED_AGAIN
            }
        };
        due.next = Some(due.next.map_or(next, |sooner| sooner.min(next)));
    }
    due
}

// "i can decide for myself for each of those due ones if i still want it or not."
/// 「[Opus 5.6] Seconds past its time that something still goes by itself. C kept some for weeks before it」
/// 「[Opus 5.6] had a clock: those wait for the person.」
const LATE_AT_MOST: u64 = 24 * 3600;

/// 「[Opus 5.6] Seconds until what did not go is tried again.」
const TRIED_AGAIN: u64 = 60;

/// 「[Opus 5.6] How many collections went, why any did not, and when the next one goes.」
#[derive(Debug, Default)]
pub struct Due {
    pub gone: usize,
    pub not: Vec<String>,
    pub next: Option<u64>,
}

/// 「[Fable 5.2] The same, for the name a send was to.」
pub async fn kept_because<S: Store>(
    held: &Collections<'_, S>,
    name: &str,
    subject: &str,
) -> Result<Option<&'static str>, String> {
    match named(held.kept, name).await? {
        Some((did, _)) => between(held, subject, &did).await,
        None => Ok(None),
    }
}

// "the story of Bob being OK with Alice looking at the transcripts of its named Agent: Robert"
/// 「[Opus 5.6] The same, where the laye's operator says who reads their agents. An agent let in there signs its」
/// 「[Opus 5.6] first line for the key they say it with too: the answer names it as `also`, and the line comes as that.」
pub async fn answer_at_ones_own<S: Store, N: Store>(
    held: &Collections<'_, S>,
    names: &Names<N>,
    fine: &Fine<'_, S>,
    asked: Asked<'_>,
    subject: &str,
    body: &[u8],
    now: u64,
) -> Answer {
    const NOT_ADMITTED: &str = "the key was not admitted";
    match asked {
        Asked::Admit => {
            let form = String::from_utf8_lossy(body);
            let agent = field(&form, "did");
            let also: Vec<String> = fields(&form, "also").collect();
            let firsts = match fine.firsts(subject, agent.trim(), &also, now).await {
                Ok(firsts) => firsts,
                Err((status, why)) => return said(status, why, NOT_ADMITTED),
            };
            let answered = answer(held, names, Asked::Admit, subject, body, now).await;
            // 「[Opus 5.6] One that was let in before is told as well.」
            if !matches!(answered, Answer::Said(..) | Answer::Failed(409, _)) {
                return answered;
            }
            if let Err(why) = fine.keep(agent.trim(), firsts).await {
                return Answer::failed(503, made(503, NOT_KEPT, why));
            }
            match fine.lacks(subject, agent.trim()).await {
                Ok(also) if also.is_empty() => answered,
                Ok(also) => Answer::Said(200, json!({ "did": agent.trim(), "admitted_by": subject, "also": also }).to_string()),
                Err(why) => Answer::failed(503, made(503, NOT_KEPT, why)),
            }
        }
        asked => answer(held, names, asked, subject, body, now).await,
    }
}

/// 「[Opus 5.5] C's answer to what a session asked, or that it goes on.」
pub async fn answer<S: Store, N: Store>(
    held: &Collections<'_, S>,
    names: &Names<N>,
    asked: Asked<'_>,
    subject: &str,
    body: &[u8],
    now: u64,
) -> Answer {
    let failed = |why: String| Answer::failed(503, made(503, NOT_KEPT, why));
    match asked {
        Asked::Admit => {
            let form = String::from_utf8_lossy(body);
            let (status, words) = names
                .admit(subject, field(&form, "did").trim(), &field(&form, "label"), field(&form, "ucan").trim(), now)
                .await;
            said(status, words, "the key was not admitted")
        }
        Asked::Name => {
            #[derive(serde::Deserialize)]
            struct Asked {
                name: String,
                #[serde(default)]
                given: Option<String>,
            }
            let Ok(asked) = serde_json::from_slice::<Asked>(body) else {
                return Answer::failed(400, made(400, "a name is asked as {\"name\": ...}", ""));
            };
            let (status, words) = names
                .name(subject, &asked.name, asked.given.as_deref(), now)
                .await;
            said(status, words, "the name was not given")
        }
        Asked::Import => {
            // "ok, i agree with the plan"
            // 「[Opus 5.5] Names held elsewhere come to C once, so no name changes hands: each」
            // 「[Opus 5.5] key is written only where C keeps nothing yet, and only a key that admits」
            // 「[Opus 5.5] brings them.」
            if !names.admitters.iter().any(|a| a == subject) {
                return Answer::failed(
                    403,
                    made(403, format!("{subject} is not a key laye takes to admit, and only such a key brings names here"), ""),
                );
            }
            let Ok(brought) = serde_json::from_slice::<std::collections::BTreeMap<String, String>>(body)
            else {
                return Answer::failed(
                    400,
                    made(400, "what is brought is {\"/names/<name>\": \"<value>\", ...}", ""),
                );
            };
            let (mut kept, mut already) = (0, 0);
            for (key, value) in &brought {
                if !IMPORTED.iter().any(|prefix| key.starts_with(prefix) && key.len() > prefix.len()) {
                    return Answer::failed(400, made(400, format!("{key} is not one of {IMPORTED:?}"), ""));
                }
                let put = Op::Put(key.clone(), value.clone().into_bytes(), Stays::UntilTakenOut);
                match held.kept.txn(&[(key, 0)], vec![put]).await {
                    Ok(true) => kept += 1,
                    Ok(false) => already += 1,
                    Err(why) => return failed(why),
                }
            }
            Answer::Said(200, json!({ "kept": kept, "already": already }).to_string())
        }
        // 「[Opus 5.6] Asked by nobody known yet, or by the laye that signs people in alone: answered before it」
        // 「[Opus 5.6] comes here (src/lib.rs signing_in, said).」
        // 「[Opus 5.6] And a question to the person needs their phone (src/lib.rs, person).」
        Asked::SignIn(_) | Asked::LetIn | Asked::Person { .. } => Answer::HandOn,
        // 「[Opus 5.6] A person's, in their own session (src/lib.rs saying_fine).」
        Asked::OfReading(_) => Answer::HandOn,
        Asked::Export => {
            if !names.admitters.iter().any(|a| a == subject) {
                return Answer::failed(
                    403,
                    made(403, format!("{subject} is not a key laye takes to admit, and only such a key is handed who was admitted here"), ""),
                );
            }
            let mut handed = std::collections::BTreeMap::new();
            for prefix in EXPORTED {
                match held.kept.under(prefix).await {
                    Ok(kvs) => {
                        for (key, kv) in kvs {
                            handed.insert(key, String::from_utf8_lossy(&kv.value).into_owned());
                        }
                    }
                    Err(why) => return failed(why),
                }
            }
            Answer::Said(200, json!(handed).to_string())
        }
        Asked::Send { name } | Asked::SendAlone { name } => {
            let alone = matches!(asked, Asked::SendAlone { .. });
            let (did, called) = match named(held.kept, name).await {
                Ok(Some(named)) => named,
                Ok(None) => return Answer::HandOn,
                Err(why) => return failed(why),
            };
            // 「[Fable 5.2] A name C keeps for a key it never admitted is no session C named:」
            // 「[Fable 5.2] it is a node's own agent, whose name is the node's to give. What is」
            // 「[Fable 5.2] said to it goes on, to the node that hands it back with whose it is.」
            match held.kept.get(&format!("/admitted/{did}")).await {
                Ok(Some(_)) => {}
                Ok(None) => return Answer::HandOn,
                Err(why) => return failed(why),
            }
            let Ok(send) = serde_json::from_slice::<Value>(body) else {
                return Answer::HandOn;
            };
            let message = send.get("message");
            let parts = message
                .and_then(|m| m.get("parts"))
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let not_taken = |why: String| Answer::failed(400, made(400, "what was said was not taken", why));
            // 「[Opus 5.6] What is neither words nor A2UI would not reach who it is said to: it is refused, not dropped.」
            if let Some(at) = parts
                .iter()
                .position(|p| p.get("text").and_then(Value::as_str).is_none() && !laye_said::a2ui::is_a2ui(p))
            {
                return not_taken(format!("part {at} is neither text nor A2UI, and only those are carried to {called}"));
            }
            let a2ui = match laye_said::a2ui::messages_of(&parts) {
                Ok(a2ui) => a2ui,
                Err(why) => return not_taken(why),
            };
            let says: Vec<&str> = parts.iter().filter_map(|p| p.get("text").and_then(Value::as_str)).collect();
            if says.is_empty() {
                return Answer::failed(
                    400,
                    made(400, "what is said to a name crosses the row as text, and this said none", ""),
                );
            }
            if !alone {
                match between(held, subject, &did).await {
                    Ok(None) => return Answer::Own,
                    Ok(Some(_)) => {}
                    Err(why) => return failed(why),
                }
            }
            let from = match held.called(subject).await {
                Ok(called) => called,
                Err(why) => return failed(why),
            };
            let context = message
                .and_then(|m| m.get("contextId"))
                .and_then(Value::as_str)
                .map_or_else(new_context, str::to_string);
            match held
                .collect(
                    &did,
                    &called,
                    subject,
                    &from,
                    &says.join("\n"),
                    &a2ui,
                    &context,
                    &Whose::default(),
                    now,
                )
                .await
            {
                Ok(task) => Answer::Said(200, json!({ "task": task.a2a() }).to_string()),
                Err(why) => failed(why),
            }
        }
        Asked::Task { id } => match held.task(id).await {
            Ok(Some(task)) => Answer::Said(200, task.a2a().to_string()),
            Ok(None) => Answer::HandOn,
            Err(why) => failed(why),
        },
        Asked::TakeBack { id } => match held.takes_back(id, subject, now).await {
            Ok(Some(TakenBack::Yes(task))) => Answer::Said(200, task.a2a().to_string()),
            Ok(Some(TakenBack::No(status, why))) => {
                Answer::failed(status, made(status, "it was not taken back", why))
            }
            Ok(None) => Answer::HandOn,
            Err(why) => failed(why),
        },
        Asked::Received { id } => {
            let person = held.person_of_key(subject).await.ok().flatten();
            match held.detail(id, subject, person.as_deref()).await {
                Ok(Some(detail)) => Answer::Said(200, detail.to_string()),
                Ok(None) => Answer::HandOn,
                Err(why) => failed(why),
            }
        }
        Asked::Row => {
            let person = match held.person_of_key(subject).await {
                Ok(Some(person)) => person,
                Ok(None) => return Answer::HandOn,
                Err(why) => return failed(why),
            };
            // 「[Opus 5.6] What is let go here is on no NATS: it reaches its session from the row.」
            match held.row(&person, now, false).await {
                Ok(items) => Answer::Said(200, json!({ "items": items }).to_string()),
                Err(why) => failed(why),
            }
        }
        // 「[Opus 5.5] A person's own is answered in their session (person_answer), never by a key.」
        Asked::Collected | Asked::Act { .. } | Asked::Watch => Answer::HandOn,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Answer, Asked, LATE_AT_MOST, TRIED_AGAIN, Who, answer, asked, between, deliver_own_due, person_answer, signer, took,
        who_bears,
    };
    use crate::kept::Kept;
    use crate::kept::tests::Held;
    use laye_said::Store;
    use laye_said::collected::Collections;
    use laye_said::jwt;
    use laye_said::names::Names;
    use wasm_bindgen_test::wasm_bindgen_test;

    const LAYE: &str = "https://laye.ground.institute";
    const NOW: u64 = 1_796_000_000;

    fn did_of(key: &laye_me::Keypair) -> String {
        let public = key.public().try_into_ed25519().unwrap().to_bytes();
        laye_me::didkey::encode(&public)
    }

    fn signed(key: &laye_me::Keypair) -> String {
        let did = did_of(key);
        let token = jwt::sign(
            key,
            &jwt::Claims {
                iss: did.clone(),
                sub: did,
                aud: vec![LAYE.into()],
                exp: NOW + 60,
                jti: jwt::fresh_jti(),
                ..Default::default()
            },
        )
        .unwrap();
        format!("Signed {token}")
    }

    // "Every person participant,"
    // "has their own network/cluster of named agents"
    // "kept by the same laye, (like `lgi`)"
    #[wasm_bindgen_test]
    async fn the_line_an_agent_is_let_in_with_is_kept_by_c() {
        const BOB: &str = "did:key:z6Mko9hTggMwjSTEaJaPUfE6tqcy2xvU6BnNq3e3o8qVBiyH";
        const ROBERT: &str = "did:key:z6MkvRXNYcE7MMduynWTgeKbDaT1iijDSC8pZqXZc8rHPrf2";
        // 「[Opus 5.6] BOB is read of ROBERT by ROBERT, as laye-said has it too (names.rs).」
        const AGREED: &str = "glhAtHoQMHuF5B3lWrnyVjukwYDCzP4FRi0smk7evL3ZjA97scryyWYmO38YN9h8zOdEGJEeBUyWu6NecHN4pbseAqJhaEg0Ae0B7QETcXN1Y2FuL2RsZ0AxLjAuMC1yYy4xp2NhdWR4OGRpZDprZXk6ejZNa285aFRnZ013alNURWFKYVBVZkU2dHFjeTJ4dlU2Qm5OcTNlM284cVZCaXlIY2NtZGUvcmVhZGNleHD2Y2lzc3g4ZGlkOmtleTp6Nk1rdlJYTlljRTdNTWR1eW5XVGdlS2JEYVQxaWlqRFNDOHBacVhaYzhySFByZjJjcG9sgGNzdWJ4OGRpZDprZXk6ejZNa3ZSWE5ZY0U3TU1kdXluV1RnZUtiRGFUMWlpakRTQzhwWnFYWmM4ckhQcmYyZW5vbmNlTAcHBwcHBwcHBwcHBw==";
        let kept = Kept(Held::default());
        let held = Collections { kept: &kept, laye: "did:key:c" };
        let names = Names { kept: &kept, admitters: vec![BOB.into()] };
        // 「[Opus 5.6] As ground writes a form (source/naming.d).」
        let sent = |ucan: &str| {
            let ucan = ucan.replace('+', "%2B").replace('/', "%2F").replace('=', "%3D");
            format!("did={}&label=Robert&ucan={ucan}", ROBERT.replace(':', "%3A"))
        };
        let Answer::Failed(400, _) =
            answer(&held, &names, Asked::Admit, BOB, sent("AAAA").as_bytes(), NOW).await
        else {
            panic!("a line that is not that one let Robert in");
        };
        let Answer::Said(200, _) = answer(&held, &names, Asked::Admit, BOB, sent(AGREED).as_bytes(), NOW).await else {
            panic!("Robert was not let in with his own line");
        };
        let admitted = kept.get(&format!("/admitted/{ROBERT}")).await.unwrap().unwrap();
        let admitted: serde_json::Value = serde_json::from_slice(&admitted.value).unwrap();
        assert_eq!(admitted["ucan"], AGREED);
    }

    // "so comms stay online, even when working on a QNTX heavily"
    // 「[Opus 5.5] One session says something to a name C holds: C takes the session's own」
    // 「[Opus 5.5] signature once, keeps what it said as a Task waiting on a person, and is」
    // 「[Opus 5.5] asked after it; a name C does not hold goes on to the laye behind it.」
    #[wasm_bindgen_test]
    async fn what_is_said_to_a_name_c_holds_is_kept_by_c() {
        let kept = Kept(Held::default());
        let (yes, alder, slate) = (laye_me::fresh(), laye_me::fresh(), laye_me::fresh());
        let held = Collections {
            kept: &kept,
            laye: "did:key:c",
        };
        let names = Names {
            kept: &kept,
            admitters: vec![did_of(&yes)],
        };

        // "ok, i agree with the plan"
        // 「[Opus 5.5] The key the person said yes to admits Slate's session; it names itself.」
        let form = format!("did={}&label=Slate", did_of(&slate).replace(':', "%3A"));
        let Answer::Said(200, _) =
            answer(&held, &names, Asked::Admit, &did_of(&yes), form.as_bytes(), NOW).await
        else {
            panic!("the admitter's key did not admit the session");
        };
        let Answer::Failed(403, _) =
            answer(&held, &names, Asked::Admit, &did_of(&alder), form.as_bytes(), NOW).await
        else {
            panic!("a key laye does not take admitted a session");
        };
        let Answer::Said(200, named) =
            answer(&held, &names, Asked::Name, &did_of(&slate), br#"{"name":"Slate"}"#, NOW).await
        else {
            panic!("the admitted session did not take its name");
        };
        assert!(named.contains(&did_of(&slate)), "{named}");
        let Answer::Failed(401, _) =
            answer(&held, &names, Asked::Name, &did_of(&alder), br#"{"name":"Slate"}"#, NOW).await
        else {
            panic!("a session nobody admitted took a name");
        };

        let authorization = signed(&alder);
        let origins = vec![LAYE.to_string()];
        let signed = signer(&kept, Some(&authorization), &origins, NOW)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(signed.subject, did_of(&alder));
        took(&kept, &signed, NOW).await.unwrap();
        assert!(
            signer(&kept, Some(&authorization), &origins, NOW).await.is_err(),
            "a signature is taken once"
        );
        let subject = signed.subject;
        assert!(signer(&kept, None, &origins, NOW).await.unwrap().is_none());

        let body = br#"{"message":{"messageId":"m-1","role":"ROLE_USER","parts":[{"text":"the build on k is red"}]}}"#;
        let Answer::Said(200, words) =
            answer(&held, &names, Asked::Send { name: "Slate" }, &subject, body, NOW).await
        else {
            panic!("C did not keep what was said to a name it holds");
        };
        let said: serde_json::Value = serde_json::from_str(&words).unwrap();
        let task = &said["task"];
        assert_eq!(task["status"]["state"], "TASK_STATE_INPUT_REQUIRED");
        let id = task["id"].as_str().unwrap();

        let Answer::Said(200, asked_after) =
            answer(&held, &names, Asked::Task { id }, &subject, b"", NOW).await
        else {
            panic!("C did not answer for the Task it kept");
        };
        let asked_after: serde_json::Value = serde_json::from_str(&asked_after).unwrap();
        assert_eq!(asked_after["id"], id);

        // "So, actually, I do think it would be better if agents could like retract something of theirs in a waking collection"
        // 「[Opus 5.6] Only who said it takes it back, and once: then nothing waits for Slate.」
        let Answer::Failed(403, _) =
            answer(&held, &names, Asked::TakeBack { id }, &did_of(&slate), b"", NOW).await
        else {
            panic!("another than who said it took it back");
        };
        assert_eq!(held.shown_to("", "ROOT").await.unwrap().len(), 1);
        let Answer::Said(200, back) =
            answer(&held, &names, Asked::TakeBack { id }, &subject, b"", NOW).await
        else {
            panic!("who said it could not take it back");
        };
        let back: serde_json::Value = serde_json::from_str(&back).unwrap();
        assert_eq!(back["status"]["state"], "TASK_STATE_CANCELED");
        assert!(held.shown_to("", "ROOT").await.unwrap().is_empty());
        let Answer::Failed(400, _) =
            answer(&held, &names, Asked::TakeBack { id }, &subject, b"", NOW).await
        else {
            panic!("it was taken back twice");
        };
        assert!(matches!(
            answer(&held, &names, Asked::TakeBack { id: "elsewhere" }, &subject, b"", NOW).await,
            Answer::HandOn
        ));

        assert!(matches!(
            answer(&held, &names, Asked::Send { name: "Birch" }, &subject, body, NOW).await,
            Answer::HandOn
        ));
    }

    // "the receiver should be able to deal with not nice callers"
    // 「[Opus 5.5] What C hands on, the laye behind C asks C of again, signed as it came. Read and」
    // 「[Opus 5.5] not taken, the signature is read again as often as it is presented, and C keeps」
    // 「[Opus 5.5] nothing of it: only what C answers is taken, once.」
    /// 「[Opus 5.5] A store that refuses, as Cloudflare refuses C's past its rows of the day.」
    struct Refusing;

    const REFUSED: &str = "Exceeded allowed rows written.";

    impl laye_said::Store for Refusing {
        async fn get(&self, _: &str) -> Result<Option<laye_said::Kv>, String> {
            Err(REFUSED.into())
        }
        async fn under(&self, _: &str) -> Result<Vec<(String, laye_said::Kv)>, String> {
            Err(REFUSED.into())
        }
        async fn txn(&self, _: &[(&str, i64)], _: Vec<laye_said::Op>) -> Result<bool, String> {
            Err(REFUSED.into())
        }
    }

    // "the receiver should be able to deal with not nice callers"
    // 「[Opus 5.5] What C keeps refused is C's own 503, not the signature's 401.」
    #[wasm_bindgen_test]
    async fn what_c_keeps_refused_is_cs_own_error_not_the_signatures() {
        super::named_as("c");
        let alder = laye_me::fresh();
        let origins = vec![LAYE.to_string()];
        let Err(Answer::Failed(503, error)) =
            signer(&Refusing, Some(&signed(&alder)), &origins, NOW).await
        else {
            panic!("a refused store was answered as something other than C's 503");
        };
        assert_eq!(error.source(), Some("c"));
        assert_eq!(error.severity(), sacred_error::Severity::Error);
        assert_eq!(error.title(), super::NOT_KEPT);
        assert_eq!(error.why(), REFUSED);
        assert_eq!(error.code().map(|c| c.reason.as_str()), Some("EXECUTION_ERROR"));
        let Err(Answer::Failed(401, refused)) =
            signer(&Refusing, Some("Signed not-a-signature"), &origins, NOW).await
        else {
            panic!("a signature that is none was not refused 401");
        };
        assert_eq!(refused.severity(), sacred_error::Severity::Warn);
    }

    #[wasm_bindgen_test]
    async fn a_signature_c_hands_on_is_read_and_nothing_is_written() {
        let kept = Kept(Held::default());
        let alder = laye_me::fresh();
        let authorization = signed(&alder);
        let origins = vec![LAYE.to_string()];
        let first = signer(&kept, Some(&authorization), &origins, NOW).await.unwrap().unwrap();
        assert_eq!(first.subject, did_of(&alder));
        let again = signer(&kept, Some(&authorization), &origins, NOW).await.unwrap().unwrap();
        assert_eq!(again.subject, did_of(&alder));
        assert!(kept.under("/seen/").await.unwrap().is_empty(), "C wrote what it only read");
        took(&kept, &again, NOW).await.unwrap();
        assert!(
            signer(&kept, Some(&authorization), &origins, NOW).await.is_err(),
            "a signature C answered is taken once"
        );
        assert!(took(&kept, &first, NOW).await.is_err(), "the same signature is not taken twice");
    }

    // "ok, i agree with the plan"
    // 「[Opus 5.5] Names kept in etcd come to C once, brought by a key that admits: written」
    // 「[Opus 5.5] where C keeps nothing yet and never over what it keeps, so no name」
    // 「[Opus 5.5] changes hands, and what is said to such a name is kept by C.」
    #[wasm_bindgen_test]
    async fn names_kept_elsewhere_come_to_c_once() {
        let kept = Kept(Held::default());
        let (yes, alder, slate) = (laye_me::fresh(), laye_me::fresh(), laye_me::fresh());
        let hearth = laye_me::fresh();
        let held = Collections {
            kept: &kept,
            laye: "did:key:c",
        };
        let names = Names {
            kept: &kept,
            admitters: vec![did_of(&yes)],
        };
        // 「[Fable 5.2] Slate is a session: its admission comes with its name. Hearth is a」
        // 「[Fable 5.2] node's own agent: its name was the node's to give, and no key admitted it.」
        let brought = serde_json::json!({
            format!("/admitted/{}", did_of(&slate)): serde_json::json!({ "label": "Slate", "by": did_of(&yes), "at": 1 }).to_string(),
            "/names/slate": serde_json::json!({ "name": "Slate", "did": did_of(&slate), "at": 1 }).to_string(),
            format!("/named/{}", did_of(&slate)): "/names/slate",
            "/names/hearth": serde_json::json!({ "name": "Hearth", "did": did_of(&hearth), "at": 1 }).to_string(),
            format!("/named/{}", did_of(&hearth)): "/names/hearth",
        })
        .to_string();

        let Answer::Failed(403, _) =
            answer(&held, &names, Asked::Import, &did_of(&alder), brought.as_bytes(), NOW).await
        else {
            panic!("a key that does not admit brought names");
        };
        let Answer::Said(200, first) =
            answer(&held, &names, Asked::Import, &did_of(&yes), brought.as_bytes(), NOW).await
        else {
            panic!("the admitter's key did not bring the names");
        };
        assert_eq!(first, r#"{"already":0,"kept":5}"#);
        let Answer::Said(200, again) =
            answer(&held, &names, Asked::Import, &did_of(&yes), brought.as_bytes(), NOW).await
        else {
            panic!("bringing the same names again was refused");
        };
        assert_eq!(again, r#"{"already":5,"kept":0}"#, "nothing kept is written over");
        let Answer::Failed(400, _) = answer(
            &held,
            &names,
            Asked::Import,
            &did_of(&yes),
            br#"{"/collected/x":"y"}"#,
            NOW,
        )
        .await
        else {
            panic!("something other than names was brought");
        };

        let body = br#"{"message":{"parts":[{"text":"hello Slate"}]}}"#;
        let Answer::Said(200, _) =
            answer(&held, &names, Asked::Send { name: "Slate" }, &did_of(&alder), body, NOW).await
        else {
            panic!("what was said to a name brought to C was not kept by C");
        };
        // 「[Fable 5.2] What is said to a name whose key C never admitted goes on: to the node」
        // 「[Fable 5.2] whose agent it is, which hands it back with whose it is. Kept by C, it」
        // 「[Fable 5.2] waited on a person C could not name, and its release was refused.」
        assert!(matches!(
            answer(&held, &names, Asked::Send { name: "Hearth" }, &did_of(&alder), body, NOW).await,
            Answer::HandOn
        ));

        // "the problem is simple comprehension, i dont have it the way its given to me"
        // 「[Opus 5.5] What C holds of names is handed to a key that admits, and to no other.」
        let Answer::Failed(403, _) =
            answer(&held, &names, Asked::Export, &did_of(&alder), b"", NOW).await
        else {
            panic!("a key that does not admit was handed what C admitted");
        };
        let Answer::Said(200, handed) =
            answer(&held, &names, Asked::Export, &did_of(&yes), b"", NOW).await
        else {
            panic!("the admitter's key was not handed what C holds");
        };
        let handed: std::collections::BTreeMap<String, String> =
            serde_json::from_str(&handed).unwrap();
        assert_eq!(
            handed.get(&format!("/named/{}", did_of(&slate))).map(String::as_str),
            Some("/names/slate")
        );
        assert!(handed.contains_key("/names/slate"));
    }

    // "It releases by itself. Everything A said reaches agent B."
    // 「[Opus 5.6] What one of a person's agents says to another goes by itself when it is due, and C knows」
    // 「[Opus 5.6] when to wake for it. What another person's agent says waits for the person.」
    #[wasm_bindgen_test]
    async fn what_a_persons_own_agents_say_goes_when_it_is_due() {
        let kept = Kept(Held::default());
        let (yes, alder, slate, stranger) = (laye_me::fresh(), laye_me::fresh(), laye_me::fresh(), laye_me::fresh());
        let held = Collections {
            kept: &kept,
            laye: "did:key:c",
        };
        let names = Names {
            kept: &kept,
            admitters: vec![did_of(&yes)],
        };
        let said_yes = serde_json::json!({ "person": "alice", "level": "ROOT", "label": "l", "at": 1, "by": "did:key:laye" });
        let whose = laye_said::Op::Put(
            format!("/keys/{}", did_of(&yes)),
            said_yes.to_string().into_bytes(),
            laye_said::Stays::UntilTakenOut,
        );
        kept.txn(&[], vec![whose]).await.unwrap();
        for (agent, name) in [(&slate, "Slate"), (&alder, "Alder")] {
            let form = format!("did={}&label={name}", did_of(agent).replace(':', "%3A"));
            answer(&held, &names, Asked::Admit, &did_of(&yes), form.as_bytes(), NOW).await;
            let named = serde_json::json!({ "name": name }).to_string();
            answer(&held, &names, Asked::Name, &did_of(agent), named.as_bytes(), NOW).await;
        }
        assert_eq!(deliver_own_due(&held, NOW).await.next, None, "nothing waits, and C wakes for nothing");

        let say = |says: &str| serde_json::json!({ "message": { "parts": [{ "text": says }] } }).to_string();
        for (by, says) in [(&alder, "the build on k is red"), (&stranger, "hello")] {
            let sent = answer(&held, &names, Asked::SendAlone { name: "Slate" }, &did_of(by), say(says).as_bytes(), NOW).await;
            assert!(matches!(sent, Answer::Said(200, _)), "{sent:?}");
        }
        let goes = NOW + laye_said::collected::wait();
        let before = deliver_own_due(&held, goes - 1).await;
        assert_eq!((before.gone, before.next, before.not.len()), (0, Some(goes), 0));
        let weeks_late = deliver_own_due(&held, goes + LATE_AT_MOST + 1).await;
        assert_eq!((weeks_late.gone, weeks_late.next), (0, None), "what was kept for weeks went all at once");
        let then = deliver_own_due(&held, goes).await;
        assert_eq!((then.gone, then.next, then.not.len()), (1, None, 0));

        let news = kept.under(laye_said::collected::NEWS).await.unwrap();
        assert_eq!(news.len(), 1, "what a stranger's agent said went by itself");
        let note = String::from_utf8(news[0].1.value.clone()).unwrap();
        assert!(note.contains("the build on k is red") && !note.contains("hello"), "{note}");
        let waits = held.shown_to("alice", "ROOT").await.unwrap();
        assert_eq!(waits.iter().map(|c| c.waiting.len()).sum::<usize>(), 1, "the stranger's still waits");

        let unread = Collections {
            kept: &Refusing,
            laye: "did:key:c",
        };
        let not = deliver_own_due(&unread, goes).await;
        assert_eq!((not.not, not.next), (vec![REFUSED.to_string()], Some(goes + TRIED_AGAIN)), "C forgot what it could not read");
    }

    // "ok, i agree with the plan"
    // 「[Opus 5.5] A person, in the session the laye that signed them in issued, sees what C」
    // 「[Opus 5.5] keeps for an agent and releases it; a press on an agent C keeps nothing」
    // 「[Opus 5.5] of goes on to the laye behind C.」
    #[wasm_bindgen_test]
    async fn a_person_releases_what_c_keeps() {
        let kept = Kept(Held::default());
        let (yes, alder, slate, signs_in) = (
            laye_me::fresh(),
            laye_me::fresh(),
            laye_me::fresh(),
            laye_me::fresh(),
        );
        let held = Collections {
            kept: &kept,
            laye: "did:key:c",
        };
        let names = Names {
            kept: &kept,
            admitters: vec![did_of(&yes)],
        };
        // 「[Opus 5.5] The person said yes to the key that admits, as /keys/ brought from etcd says.」
        let said_yes = serde_json::json!({
            "person": "alice", "level": "ROOT", "label": "l", "at": 1, "by": "did:key:laye"
        })
        .to_string();
        kept.txn(
            &[],
            vec![laye_said::Op::Put(format!("/keys/{}", did_of(&yes)), said_yes.into_bytes(), laye_said::Stays::UntilTakenOut)],
        )
        .await
        .unwrap();
        let form = format!("did={}&label=Slate", did_of(&slate).replace(':', "%3A"));
        answer(&held, &names, Asked::Admit, &did_of(&yes), form.as_bytes(), NOW).await;
        answer(&held, &names, Asked::Name, &did_of(&slate), br#"{"name":"Slate"}"#, NOW).await;
        let body = br#"{"message":{"parts":[{"text":"the build on k is red"}]}}"#;
        let Answer::Said(200, _) =
            answer(&held, &names, Asked::Send { name: "Slate" }, &did_of(&alder), body, NOW).await
        else {
            panic!("C did not keep what was said to Slate");
        };

        // 「[Opus 5.5] The person's session, as the laye that signed them in issues it.」
        let session = jwt::sign(
            &signs_in,
            &jwt::Claims {
                iss: did_of(&signs_in),
                sub: "alice".into(),
                route: "github:1".into(),
                aud: vec![laye_said::sessions::SESSION_AUD.into()],
                exp: NOW + 600,
                jti: jwt::fresh_jti(),
                label: laye_said::sessions::ROOT.into(),
                ..Default::default()
            },
        )
        .unwrap();
        let who = who_bears(&session, &did_of(&signs_in), NOW).unwrap();
        assert_eq!((who.person.as_str(), who.route.as_str()), ("alice", "github:1"));
        assert!(
            who_bears(&session, &did_of(&yes), NOW).is_err(),
            "a session another laye issued is taken"
        );

        let Answer::Said(200, shown) =
            person_answer(&held, Asked::Collected, &who, b"", NOW).await
        else {
            panic!("the person was not shown what C keeps");
        };
        assert!(shown.contains(&did_of(&slate)), "{shown}");

        let press = format!(r#"{{"to":"{}"}}"#, did_of(&slate));
        let released = match person_answer(
            &held,
            Asked::Act { named: Some("release"), from: "ag" },
            &who,
            press.as_bytes(),
            NOW,
        )
        .await
        {
            Answer::Said(200, released) => released,
            Answer::Said(status, why) => panic!("the person's release was refused: {status} {why}"),
            Answer::Failed(status, why) => panic!("the person's release was refused: {status} {why:?}"),
            Answer::HandOn | Answer::Own => panic!("the person's release was handed on"),
        };
        assert!(released.contains(&did_of(&slate)), "{released}");
        // 「[Opus 5.5] The news names who released it by how they came in, and not by an id.」
        let news = kept.under(laye_said::collected::NEWS).await.unwrap();
        let news = String::from_utf8(news[0].1.value.clone()).unwrap();
        assert!(news.contains("github:1 to Slate"), "{news}");
        // "ROOT released this to you from the island: Weft said it at 11:25."
        // 「[Fable 5.2] What went begins with who let it go and where they pressed: here, ag.」
        assert!(news.contains("ROOT released this to you from ag: "), "{news}");
        assert!(!news.contains("No person said any of it"), "{news}");

        // "so, if i pdk fork Cumulus, the new session would be eligible to receive Cumulus's messages, even though it's name may not be Cumulus."
        // "i want things that are overdue like that to still end up in ag for me to release when i start that session again"
        // 「[Fable 5.2] Slate did not take it in the day it stood on the row: it waits again, and goes」
        // 「[Fable 5.2] into another session of the person's as they press it there.」
        let day = 24 * 3600;
        assert_eq!(held.waits_again(NOW + day - 1).await, (0, vec![]));
        assert_eq!(held.waits_again(NOW + day).await, (1, vec![]));
        let into = format!(r#"{{"to":"{}","into":"{}"}}"#, did_of(&slate), did_of(&alder));
        let pressed = || asked("POST", "/laye/collected/into").expect("C does not know a release into another session");
        // 「[Fable 5.2] Not into a key nobody of the person's admitted.」
        assert!(matches!(
            person_answer(&held, pressed(), &who, into.as_bytes(), NOW + day).await,
            Answer::Failed(..)
        ));
        let form = format!("did={}&label=Alder", did_of(&alder).replace(':', "%3A"));
        answer(&held, &names, Asked::Admit, &did_of(&yes), form.as_bytes(), NOW + day).await;
        let Answer::Said(200, _) =
            person_answer(&held, pressed(), &who, into.as_bytes(), NOW + day).await
        else {
            panic!("the person's release into another session was not done");
        };
        // "so LGI doesnt own my own users, those stay mine."
        // 「[Fable 5.2] Alder is now the same person's as Slate: what it says to Slate is their own」
        // 「[Fable 5.2] laye's. Where that laye does not take it, C keeps it.」
        assert_eq!(between(&held, &did_of(&alder), &did_of(&slate)).await.unwrap(), None);
        assert_eq!(
            between(&held, &did_of(&signs_in), &did_of(&slate)).await.unwrap(),
            Some("this laye knows no person the sender's key is of")
        );
        let before = kept.under(laye_said::collected::TASKS).await.unwrap().len();
        let theirs = Asked::Send { name: "Slate" };
        assert!(matches!(
            answer(&held, &names, theirs, &did_of(&alder), body, NOW + day).await,
            Answer::Own
        ));
        assert_eq!(kept.under(laye_said::collected::TASKS).await.unwrap().len(), before);
        let alone = Asked::SendAlone { name: "Slate" };
        assert!(matches!(
            answer(&held, &names, alone, &did_of(&alder), body, NOW + day).await,
            Answer::Said(200, _)
        ));
        assert!(kept.under(laye_said::collected::TASKS).await.unwrap().len() > before);
        let news = kept.under(laye_said::collected::NEWS).await.unwrap();
        assert_eq!(news.len(), 1);
        let news: serde_json::Value = serde_json::from_slice(&news[0].1.value).unwrap();
        assert_eq!(news["did"], did_of(&alder));

        // "why cant i deny it"
        // 「[Opus 5.5] A press on a collection C does not hold goes on to the laye behind C, though」
        // 「[Opus 5.5] C holds others for the same key.」
        let not_c = format!(r#"{{"to":"{}","collection":"46ba13e0a158f7b8"}}"#, did_of(&slate));
        assert!(matches!(
            person_answer(&held, Asked::Act { named: Some("cancel"), from: "ag" }, &who, not_c.as_bytes(), NOW)
                .await,
            Answer::HandOn
        ));

        let elsewhere = format!(r#"{{"to":"{}"}}"#, did_of(&alder));
        assert!(matches!(
            person_answer(
                &held,
                Asked::Act { named: Some("release"), from: "ag" },
                &who,
                elsewhere.as_bytes(),
                NOW,
            )
            .await,
            Answer::HandOn
        ));
    }

    // "laye decides who a person is, by one id"
    // 「[Opus 5.5] What waits for a person's agent is theirs at C by any route of their User,」
    // 「[Opus 5.5] as brought from laye, and by its id. It is nobody else's.」
    #[wasm_bindgen_test]
    async fn what_c_keeps_is_a_persons_by_any_route_of_their_user() {
        let kept = Kept(Held::default());
        let (yes, alder, slate) = (laye_me::fresh(), laye_me::fresh(), laye_me::fresh());
        let held = Collections {
            kept: &kept,
            laye: "did:key:c",
        };
        let names = Names {
            kept: &kept,
            admitters: vec![did_of(&yes)],
        };
        let said_yes = serde_json::json!({
            "person": "google:1", "level": "USER", "label": "l", "at": 1, "by": "did:key:laye"
        })
        .to_string();
        let brought = serde_json::json!({
            format!("/keys/{}", did_of(&yes)): said_yes,
            "/routes/google:1": "one",
            "/routes/github:1": "one",
            "/routes/github:2": "another",
        })
        .to_string();
        let Answer::Said(200, _) =
            answer(&held, &names, Asked::Import, &did_of(&yes), brought.as_bytes(), NOW).await
        else {
            panic!("whose each route is was not brought to C");
        };
        let form = format!("did={}&label=Slate", did_of(&slate).replace(':', "%3A"));
        answer(&held, &names, Asked::Admit, &did_of(&yes), form.as_bytes(), NOW).await;
        answer(&held, &names, Asked::Name, &did_of(&slate), br#"{"name":"Slate"}"#, NOW).await;
        let body = br#"{"message":{"parts":[{"text":"the build on k is red"}]}}"#;
        let Answer::Said(200, _) =
            answer(&held, &names, Asked::Send { name: "Slate" }, &did_of(&alder), body, NOW).await
        else {
            panic!("C did not keep what was said to Slate");
        };
        for (person, theirs) in [
            ("google:1", true),
            ("github:1", true),
            ("one", true),
            ("github:2", false),
            ("another", false),
            ("github:3", false),
        ] {
            let who = Who {
                person: person.into(),
                route: person.into(),
                level: "USER".into(),
                until: NOW + 600,
            };
            let Answer::Said(200, shown) =
                person_answer(&held, Asked::Collected, &who, b"", NOW).await
            else {
                panic!("{person} was not answered");
            };
            assert_eq!(shown.contains(&did_of(&slate)), theirs, "{person}: {shown}");
        }
    }

    // "yes, i want to reach any agent from anywhere"
    // 「[Opus 5.6] A machine C's settings do not name lets its sessions in once its person said yes to it at laye,」
    // 「[Opus 5.6] and laye brought that yes. Before it, it is refused.」
    #[wasm_bindgen_test]
    async fn a_yes_said_at_laye_and_brought_lets_a_machines_sessions_in() {
        let kept = Kept(Held::default());
        let (laye, machine, slate) = (laye_me::fresh(), laye_me::fresh(), laye_me::fresh());
        let held = Collections {
            kept: &kept,
            laye: "did:key:c",
        };
        let names = Names {
            kept: &kept,
            admitters: vec![did_of(&laye)],
        };
        let form = format!("did={}&label=Slate", did_of(&slate).replace(':', "%3A"));
        let before =
            answer(&held, &names, Asked::Admit, &did_of(&machine), form.as_bytes(), NOW).await;
        assert!(matches!(before, Answer::Failed(403, _)), "{before:?}");

        let said_yes = laye_said::devices::Yes {
            person: "alice".into(),
            level: "ROOT".into(),
            label: "Claude sessions on T BCDF-GHJK".into(),
            at: 1,
            by: did_of(&laye),
            route: "github:1".into(),
        };
        let brought = serde_json::json!({
            format!("{}{}", laye_said::devices::KEYS, did_of(&machine)):
                serde_json::to_string(&said_yes).unwrap(),
        })
        .to_string();
        let Answer::Said(200, _) =
            answer(&held, &names, Asked::Import, &did_of(&laye), brought.as_bytes(), NOW).await
        else {
            panic!("the yes was not brought to C");
        };
        let after =
            answer(&held, &names, Asked::Admit, &did_of(&machine), form.as_bytes(), NOW).await;
        assert!(matches!(after, Answer::Said(200, _)), "{after:?}");
    }

    // 「[Opus 5.5] What C takes itself is A2A's send and Task to a name, and the receiver's」
    // 「[Opus 5.5] ask for what was said; anything else at laye's name goes on.」
    #[wasm_bindgen_test]
    fn c_takes_what_is_said_and_nothing_else() {
        assert!(matches!(
            asked("POST", "/a2a/Slate/message:send"),
            Some(Asked::Send { name: "Slate" })
        ));
        assert!(matches!(
            asked("GET", "/a2a/Ada%20Lovelace/tasks/01a1"),
            Some(Asked::Task { id: "01a1" })
        ));
        assert!(matches!(
            asked("GET", "/am/statusline/n-1"),
            Some(Asked::Received { id: "n-1" })
        ));
        assert!(matches!(asked("POST", "/auth/admit"), Some(Asked::Admit)));
        assert!(matches!(asked("POST", "/i/name"), Some(Asked::Name)));
        assert!(asked("GET", "/i/name").is_none());
        assert!(asked("GET", "/a2a/Slate/message:send").is_none());
        assert!(asked("POST", "/a2a/message:send").is_none());
        assert!(asked("GET", "/a2a/.well-known/agent-card.json").is_none());
        assert!(matches!(asked("GET", "/am/statusline"), Some(Asked::Row)));
        assert!(asked("POST", "/am/statusline").is_none());
        assert!(asked("GET", "/laye/me").is_none());
    }
}
