//! 「[Opus 5.5] What is said to a name at laye, and whose key speaks for whom: kept in」
//! 「[Opus 5.5] whatever store holds it. laye-front keeps it in the etcd q, k and l share;」
//! 「[Opus 5.5] C keeps it in its Durable Object, so what is said stays when they are down.」

// "so comms stay online, even when working on a QNTX heavily"
// "can't we have it work in a way that we dont need to build the same parser twice?"

pub mod a2ui;
pub mod at_c;
pub mod begun;
pub mod collected;
pub mod devices;
pub mod door;
pub mod fine;
pub mod first;
pub mod governance;
#[cfg(test)]
mod held_in_tests;
pub mod itself;
pub mod jwt;
pub mod lasting;
pub mod made;
pub mod names;
pub mod node;
pub mod own;
pub mod passkeys;
pub mod people;
pub mod reached;
pub mod sessions;
pub mod wire;

// "and what get's sent to sentry or anything else , is the user experience of an error,"
// "something that makes it easy for us to see and fix, because the experience being bad is immediatly clear and why"
/// 「[Fable 5.2] laye, as the layer that makes and receives Errors.」
/// 「[Opus 5.6] Before it is named it is laye, and can still be named.」
static HERE: std::sync::OnceLock<(&'static str, sacred_error::Origin)> = std::sync::OnceLock::new();
static UNNAMED: (&str, sacred_error::Origin) = ("laye", sacred_error::Origin::new("laye", clock));

pub fn here() -> &'static sacred_error::Origin {
    &HERE.get().unwrap_or(&UNNAMED).1
}

/// 「[Opus 5.6] The name this laye's Errors are of.」
pub fn itself_named() -> &'static str {
    HERE.get().unwrap_or(&UNNAMED).0
}

// "C will still be my C,"
// "the one of Brandon."
// "but LGI would be getting its own CFLaye"
/// 「[Opus 5.6] Each deployment of a CFLaye says its own name (wrangler.jsonc NAME), and its Errors carry it:」
/// 「[Opus 5.6] one isolate is one deployment, so the first name said is the only one.」
pub fn named_as(name: &str) {
    HERE.get_or_init(|| {
        let name: &'static str = Box::leak(name.to_string().into_boxed_str());
        (name, sacred_error::Origin::new(name, clock))
    });
}

// "i want A2UI typed sacred error throught the call chain from where it starts to whre it ends"
/// 「[Opus 5.5] Whose word an Error's code is: every Error laye makes carries A2UI's code, so each can」
/// 「[Opus 5.5] be said as A2UI's error wherever it ends.」
pub const A2UI: &str = "a2ui.org";

// "Failures in laye mostly travel as plain text with no Error to trace"
// "but they should be typed"
/// 「[Opus 5.6] What can fail in laye fails with an Error, and with nothing else.」
pub type Result<T> = core::result::Result<T, sacred_error::Error>;

/// 「[Opus 5.6] The same, where who asked is answered over HTTP: the status it is refused with, and the Error.」
pub type Refusable<T> = core::result::Result<T, (u16, sacred_error::Error)>;

/// 「[Opus 5.6] The Error of what broke here: `what` was not done, at the line that calls this.」
#[track_caller]
pub fn broke(what: impl Into<String>) -> sacred_error::Error {
    let mut it = sacred_error::What::new(sacred_error::Severity::Error, itself_named(), what, "");
    it.code = Some(sacred_error::Code::new(A2UI, "EXECUTION_ERROR"));
    here().make(it)
}

// "C should not care about bad senders"
/// 「[Opus 5.6] The Error of how it was asked: nothing broke here, and who asked is who can mend it.」
#[track_caller]
pub fn asked_wrong(what: impl Into<String>) -> sacred_error::Error {
    let mut it = sacred_error::What::new(sacred_error::Severity::Warn, itself_named(), what, "");
    it.code = Some(sacred_error::Code::new(A2UI, "VALIDATION_FAILED"));
    here().make(it)
}

/// 「[Opus 5.6] What is gone on without when it fails: why it failed is told as it happens, under its id.」
pub fn told<T>(done: Result<T>) -> Option<T> {
    match done {
        Ok(done) => Some(done),
        Err(why) => {
            why.tell();
            None
        }
    }
}

// "like, duh, those will occur, many many many times over, and C should not care about bad senders, "
// "period."
// "it could be an id we later look up in QNTX Errors and sentry."
/// 「[Opus 5.6] An Error as it is put in front of who asked: in its words, and under its id where laye is what」
/// 「[Opus 5.6] broke, which is told. How it was asked is who asked's to mend, and is said to them alone.」
pub struct Words {
    pub says: String,
    pub id: Option<String>,
}

impl Words {
    pub fn of(status: u16, why: sacred_error::Error) -> Self {
        let says = if why.why().is_empty() { why.title().to_string() } else { format!("{}: {}", why.title(), why.why()) };
        Self::so(status, says, why)
    }

    /// 「[Opus 5.6] In laye's own words for it, `says`, under the id of `why`.」
    pub fn so(status: u16, says: String, why: sacred_error::Error) -> Self {
        if status < 500 {
            why.answered();
            return Self { says, id: None };
        }
        let id = Some(why.id().to_string());
        why.tell();
        Self { says, id }
    }

    /// 「[Opus 5.6] As JSON says it: `error`, and `error_id` where there is one.」
    pub fn json(&self) -> serde_json::Value {
        match &self.id {
            Some(id) => serde_json::json!({ "error": self.says, "error_id": id }),
            None => serde_json::json!({ "error": self.says }),
        }
    }
}

/// 「[Opus 5.6] `why` is answered whole to who asked, with `status`: from 500 it is laye's own, and told too.」
pub fn in_front(status: u16, why: &sacred_error::Error) {
    if status < 500 {
        why.clone().answered();
    } else {
        why.tell();
    }
}

/// 「[Opus 5.6] An Error read from where laye kept it after it was told: it is not told again.」
pub fn was_told(why: &sacred_error::Error) {
    why.clone().answered();
}

/// 「[Opus 5.6] What a library says went wrong, and each thing it says that came of.」
pub fn whole(why: &(dyn std::error::Error + 'static)) -> String {
    let mut says = why.to_string();
    let mut under = why.source();
    while let Some(why) = under {
        let more = why.to_string();
        if !says.contains(&more) {
            says = format!("{says}: {more}");
        }
        under = why.source();
    }
    says
}

/// "a bad sender should not be able to echaust the free tier,"
/// 「[Opus 5.6] What somebody handed laye, read, and none where it does not read: that is how they said it,」
/// 「[Opus 5.6] and no failure of laye's. What laye made or keeps itself is `told`.」
pub fn theirs<T>(read: Result<T>) -> Option<T> {
    match read {
        Ok(read) => Some(read),
        Err(why) => {
            why.answered();
            None
        }
    }
}

/// 「[Opus 5.6] A path as an Error may name it: what in it is a word of a route, and nothing somebody put there. A」
/// 「[Opus 5.6] path carries what opens something, as the word a press is told under.」
pub fn route_of(path: &str) -> String {
    let word = |part: &str| part.len() <= 20 && part.bytes().all(|b| b.is_ascii_lowercase() || b == b'-');
    let parts: Vec<&str> = path.split('/').map(|part| if word(part) { part } else { "…" }).collect();
    parts.join("/")
}

/// 「[Opus 5.6] `what`, as it is kept.」
#[track_caller]
pub fn written(what: &str, it: &impl serde::Serialize) -> Result<Vec<u8>> {
    serde_json::to_vec(it).map_err(|e| broke(format!("{what} was not written: {e}")))
}

/// 「[Opus 5.6] What is kept at `at`, read.」
#[track_caller]
pub fn kept_as<T: serde::de::DeserializeOwned>(at: &str, kept: &[u8]) -> Result<T> {
    match serde_json::from_slice(kept) {
        Ok(read) => Ok(read),
        Err(e) => Err(broke(governance::say("what-is-kept-at-does-not-read", &[("at", at), ("error", &e.to_string())]))),
    }
}

/// 「[Opus 5.6] What is kept at `at` under `name`, where it says so.」
#[track_caller]
pub fn named_in(at: &str, kept: &[u8], name: &str) -> Result<Option<String>> {
    let kept: serde_json::Value = kept_as(at, kept)?;
    Ok(kept.get(name).and_then(serde_json::Value::as_str).filter(|said| !said.trim().is_empty()).map(str::to_string))
}

/// 「[Opus 5.6] An Error on its way out as `what` a person asked for and did not get: the same Error, its id」
/// 「[Opus 5.6] and where it broke kept, and one line more.」
#[track_caller]
pub fn stopped(why: sacred_error::Error, what: impl Into<String>) -> sacred_error::Error {
    why.pass(what)
}

fn clock() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

/// 「[Opus 5.5] A key's value, and the revision it was last written at.」
pub struct Kv {
    pub value: Vec<u8>,
    pub mod_revision: i64,
}

// "if we want to keep things longer that is an intentional act, not something the system should decide to just linger on."
// "since when do we think it's okay to just trust callers with this?"
// "we need to fix it on all caller"
/// 「[Opus 5.6] How long a row stays. etcd has no setting for it and keeps what nobody gave an end, so」
/// 「[Opus 5.6] nothing is written here without one of these said.」
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stays {
    /// 「[Opus 5.6] This many seconds from the write. Written again, it starts over.」
    For(u64),
    /// 「[Opus 5.6] Until something takes it out: said on purpose, where it is written.」
    UntilTakenOut,
}

impl Stays {
    /// 「[Opus 5.6] Until `then`, in seconds since 1970, as seen at `now`: a second at the least.」
    pub fn until(then: u64, now: u64) -> Stays {
        Stays::For(then.saturating_sub(now).max(1))
    }
}

/// 「[Opus 5.6] A day.」
pub const A_DAY: u64 = 24 * 3600;
/// 「[Opus 5.6] A week.」
pub const A_WEEK: u64 = 7 * A_DAY;

/// 「[Opus 5.5] One thing a transaction does when every comparison holds.」
pub enum Op {
    Put(String, Vec<u8>, Stays),
    Delete(String),
}

/// 「[Opus 5.5] Where what is said is kept: keys and their values, each at the revision it」
/// 「[Opus 5.5] was last written at, as etcd keeps them.」
#[allow(async_fn_in_trait)]
pub trait Store {
    /// 「[Opus 5.5] One key's value; None when nothing is kept under it.」
    async fn get(&self, key: &str) -> Result<Option<Kv>>;
    /// 「[Opus 5.5] Every key under prefix, with its value.」
    async fn under(&self, prefix: &str) -> Result<Vec<(String, Kv)>>;
    /// 「[Opus 5.5] Does ops when each key in unchanged is still at the revision named (0」
    /// 「[Opus 5.5] for a key not kept); false when one moved, and then nothing was done.」
    async fn txn(&self, unchanged: &[(&str, i64)], ops: Vec<Op>) -> Result<bool>;
}
