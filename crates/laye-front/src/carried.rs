// "Just use NATS"

//! 「[Fable 5.2] What a person releases to an agent is put on NATS under that agent's own key,」
//! 「[Fable 5.2] where it waits on each of the person's machines until the agent has it. From」
//! 「[Fable 5.2] 2026-12-08 to 2026-12-17 what was released reached no window on l, and nothing」
//! 「[Fable 5.2] said so: it was looked up by name on the machine it came to.」

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use async_nats::jetstream::context::ConsumerInfoErrorKind;
use async_nats::jetstream::stream::RawMessageErrorKind;
use async_nats::jetstream::{self, stream};
use laye_me::Keypair;
use laye_said::Store;
use laye_said::collected::{Collections, NEWS, News, ON_THE_ROW};
use laye_said::governance::say;
use serde::Deserialize;
use serde_json::Value;

use crate::handed::{Away, Handing, Not, Refusals};

/// 「[Fable 5.2] Where everything said to an agent is kept, and what each is said under.」
pub const STREAM: &str = "SAID";
const SAID_TO: &str = "said.";

/// 「[Fable 5.2] Where this laye's NATS is, as it reaches it: nats://127.0.0.1:4222.」
#[derive(Clone, Debug, Deserialize)]
pub struct NatsAt {
    pub at: String,
    /// 「[Fable 5.2] How many of the person's machines each thing said stands on.」
    pub replicas: usize,
}

/// 「[Fable 5.2] What is said to the agent `did` is said under its key: `said.z6Mk…`.」
pub fn said_to(did: &str) -> Option<String> {
    key_of(did).map(|key| format!("{SAID_TO}{key}"))
}

/// 「[Opus 5.6] The key alone; none when `did` names no single one.」
pub(crate) fn key_of(did: &str) -> Option<&str> {
    did.strip_prefix("did:key:")
        .filter(|key| !key.is_empty() && key.bytes().all(|b| b.is_ascii_alphanumeric()))
}

/// 「[Fable 5.2] laye's own key, as NATS writes an ed25519 key: base32 of its kind, the key and」
/// 「[Fable 5.2] its crc16. No password is kept for NATS.」
pub fn as_nats_writes_it(public: &[u8; 32]) -> String {
    const OF_A_USER: u8 = 20 << 3;
    let mut raw = vec![OF_A_USER];
    raw.extend_from_slice(public);
    let crc = raw.iter().fold(0u16, |crc, b| {
        (0..8).fold(crc ^ (u16::from(*b) << 8), |crc, _| {
            if crc & 0x8000 == 0 {
                crc << 1
            } else {
                (crc << 1) ^ 0x1021
            }
        })
    });
    raw.extend_from_slice(&crc.to_le_bytes());
    let mut out = String::new();
    let (mut held, mut bits) = (0u32, 0u32);
    for b in raw {
        held = (held << 8) | u32::from(b);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(letter(held >> bits));
        }
        held &= (1 << bits) - 1;
    }
    if bits > 0 {
        out.push(letter(held << (5 - bits)));
    }
    out
}

fn letter(five: u32) -> char {
    let five = u8::try_from(five & 31).unwrap_or_default();
    char::from(if five < 26 { b'A' + five } else { b'2' + five - 26 })
}

/// 「[Fable 5.2] One thing said, on NATS: the key it is said under, and where it stands there.」
#[derive(Clone, Debug)]
struct Put {
    key: String,
    at: u64,
    /// 「[Fable 5.2] It left NATS with no session saying it has it, and that was said once.」
    left: bool,
}

/// 「[Fable 5.2] laye's link to its NATS.」
pub struct Carrier {
    client: async_nats::Client,
    js: jetstream::Context,
    replicas: usize,
    /// 「[Fable 5.2] The news this laye put there, each with where in NATS it stands. NATS keeps」
    /// 「[Fable 5.2] one of each id, so a laye that starts again, or another of the person's, puts」
    /// 「[Fable 5.2] nothing there twice, and is told where the first stands.」
    put: Mutex<HashMap<String, Put>>,
    handing: Handing,
    /// 「[Opus 5.6] What the stream said of each at the last look, beside what was answered. A look replaces」
    /// 「[Opus 5.6] it whole once it is done: a press looks while laye's own pass does.」
    stream_says: Mutex<StreamSays>,
    /// 「[Opus 5.6] The id of each release that etcd held when it was last read, also once its day is over.」
    stands: Mutex<HashSet<String>>,
    /// 「[Opus 5.6] Why this laye could not put each on the stream, where another can have put it.」
    unput: Mutex<HashMap<String, String>>,
    /// 「[Opus 5.6] Why each is not with its session, and when laye first found that.」
    found: Mutex<HashMap<String, (Not, u64)>>,
    /// 「[Opus 5.6] Why each that is with its session could not be marked so, at the last pass.」
    unmarked: Mutex<HashMap<String, String>>,
    /// 「[Opus 5.6] What was reported, and when it was last so.」
    reported: Mutex<HashMap<String, u64>>,
}

/// 「[Opus 5.6] Seconds after which what was reported is over: the same after that is reported again.」
const OVER_AFTER: u64 = 600;

/// 「[Opus 5.6] Of some it is read there that their session has them. Of others that could not be read, and」
/// 「[Opus 5.6] a session can have those too: from a mycelia that only pulls nothing else is heard.」
#[derive(Default)]
struct StreamSays {
    received: HashSet<String>,
    unread: HashMap<String, String>,
}

/// 「[Opus 5.6] What NATS says beside what is asked of it. The library gives it here or to nobody: until」
/// 「[Opus 5.6] 2026-12-25 it was given to nobody. The same said over and over is logged once.」
fn hears_of_nats(event: &async_nats::Event, refusals: &Refusals, away: &Away, last: &Mutex<String>) {
    let says = event.to_string();
    match event {
        async_nats::Event::Connected => *away.lock().unwrap_or_else(PoisonError::into_inner) = None,
        async_nats::Event::ClientError(why) => {
            *away.lock().unwrap_or_else(PoisonError::into_inner) = Some(why.to_string());
        }
        _ => {}
    }
    if let async_nats::Event::ServerError(_) = event {
        refusals
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(says.clone());
    }
    let mut last = last.lock().unwrap_or_else(PoisonError::into_inner);
    if *last != says {
        eprintln!("laye-front: NATS: {says}");
        *last = says;
    }
}

impl Carrier {
    /// 「[Fable 5.2] NATS is dialed beside what laye answers, again until it answers.」
    pub async fn new(at: &NatsAt, key: &Keypair) -> Result<Self, String> {
        let public = key
            .public()
            .try_into_ed25519()
            .map_err(|e| format!("laye's key is not an ed25519 key: {e}"))?
            .to_bytes();
        let named = as_nats_writes_it(&public);
        let key = key.clone();
        let (refusals, away) = (Refusals::default(), Away::default());
        let (told, gone, last) = (refusals.clone(), away.clone(), Arc::new(Mutex::new(String::new())));
        let client = async_nats::ConnectOptions::with_auth_callback(move |nonce| {
            let (key, named) = (key.clone(), named.clone());
            async move {
                let mut auth = async_nats::Auth::new();
                auth.nkey = Some(named);
                auth.signature = Some(key.sign(&nonce).map_err(async_nats::AuthError::new)?);
                Ok(auth)
            }
        })
        .name("laye")
        .event_callback(move |event| {
            hears_of_nats(&event, &told, &gone, &last);
            async {}
        })
        .retry_on_initial_connect()
        .connect(&at.at)
        .await
        .map_err(|e| format!("{} is nowhere to reach NATS at: {e}", at.at))?;
        let mut js = jetstream::new(client.clone());
        js.set_timeout(Duration::from_secs(5));
        let handing = Handing::new(client.clone(), refusals, away).await?;
        Ok(Self {
            handing,
            client,
            js,
            replicas: at.replicas,
            put: Mutex::new(HashMap::new()),
            stream_says: Mutex::new(StreamSays::default()),
            stands: Mutex::new(HashSet::new()),
            unput: Mutex::new(HashMap::new()),
            found: Mutex::new(HashMap::new()),
            unmarked: Mutex::new(HashMap::new()),
            reported: Mutex::new(HashMap::new()),
        })
    }

    pub fn jetstream(&self) -> &jetstream::Context {
        &self.js
    }

    async fn stream(&self) -> Result<(), String> {
        let stands_for = Duration::from_secs(ON_THE_ROW);
        self.js
            .create_or_update_stream(stream::Config {
                name: STREAM.into(),
                subjects: vec![format!("{SAID_TO}*")],
                retention: stream::RetentionPolicy::WorkQueue,
                storage: stream::StorageType::File,
                num_replicas: self.replicas,
                max_age: stands_for,
                duplicate_window: stands_for,
                ..stream::Config::default()
            })
            .await
            .map(|_| ())
            .map_err(|e| format!("NATS does not keep what is said: {e}"))
    }

    /// 「[Fable 5.2] Each release on the person's row that NATS has not been handed is handed it,」
    /// 「[Fable 5.2] whichever laye let it go: any of them can carry it. Why each was not.」
    ///
    /// 「[Opus 5.6] It is asked for as well (handed.rs), and goes on the stream whatever is answered: a」
    /// 「[Opus 5.6] mycelia that is older than the asking takes it from the stream alone, at the second it」
    /// 「[Opus 5.6] did before. Put there only once it was refused, it could stand there longer than on the」
    /// 「[Opus 5.6] row, and come to a session after its person was asked about it again.」
    pub async fn carry<S: Store>(&self, kept: &S, now: u64) -> Vec<String> {
        let all = match kept.under(NEWS).await {
            Ok(all) => all,
            Err(why) => return vec![why],
        };
        let (mut news, mut failed) = (Vec::<News>::new(), Vec::new());
        let mut stands = HashSet::new();
        for (key, kv) in &all {
            match serde_json::from_slice::<News>(&kv.value) {
                Ok(n) => {
                    stands.insert(n.id.clone());
                    if !n.node && n.until > now {
                        news.push(n);
                    }
                }
                // 「[Opus 5.6] It is there and is handed to nobody: said, not taken for no release.」
                Err(e) => failed.push(format!("{key} does not read: {e}")),
            }
        }
        failed.extend(self.handing.ask(&news, &stands, now).await);
        *self.stands.lock().unwrap_or_else(PoisonError::into_inner) = stands;
        {
            let mut put = self.put.lock().unwrap_or_else(PoisonError::into_inner);
            put.retain(|id, _| news.iter().any(|n| n.id == *id));
            news.retain(|n| !put.contains_key(&n.id));
        }
        let mut unput = HashMap::new();
        let unkept = self.put_all(news, &mut unput).await;
        failed.extend(unkept.into_iter().map(|why| format!("what was released is not on NATS yet: {why}")));
        *self.unput.lock().unwrap_or_else(PoisonError::into_inner) = unput;
        failed
    }

    /// 「[Opus 5.6] Why any was not put on the stream, and in `unput` which.」
    async fn put_all(&self, news: Vec<News>, unput: &mut HashMap<String, String>) -> Vec<String> {
        let mut failed = Vec::new();
        if news.is_empty() {
            return failed;
        }
        if let Err(why) = self.stream().await {
            let why = format!("{why} ({})", self.client.connection_state());
            unput.extend(news.into_iter().map(|one| (one.id, why.clone())));
            failed.push(why);
            return failed;
        }
        for one in news {
            let Some(under) = said_to(&one.did) else {
                failed.push(format!("{}: {} is no key to say it under", one.to, one.did));
                continue;
            };
            let mut headers = async_nats::HeaderMap::new();
            headers.insert("Nats-Msg-Id", one.id.as_str());
            let body = one.detail().to_string();
            let kept = match self.js.publish_with_headers(under, headers, body.into()).await {
                Ok(taken) => taken.await.map(|ack| ack.sequence).map_err(|e| e.to_string()),
                Err(e) => Err(e.to_string()),
            };
            match kept {
                Ok(at) => {
                    eprintln!("laye-front: {} for {} is on NATS", one.id, one.to);
                    let key = one.did.trim_start_matches("did:key:").to_string();
                    self.put
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .insert(one.id, Put { key, at, left: false });
                }
                Err(why) => {
                    failed.push(format!("{} for {}: {why}", one.id, one.to));
                    unput.insert(one.id, why);
                }
            }
        }
        failed
    }

    /// 「[Opus 5.6] The releases whose session's mycelia answered that they landed. Read at once, and before」
    /// 「[Opus 5.6] the stream is asked of any.」
    pub fn landed(&self) -> Vec<String> {
        self.handing.landed()
    }

    /// 「[Fable 5.2] The news its agent's session has: NATS keeps it no longer, and the session,」
    /// 「[Fable 5.2] which asks NATS under its own key (mycelia, carry.c), said it has everything up」
    /// 「[Fable 5.2] to it. Mycelia says so only once it stands where the session reads. Until 2026-12-18」
    /// 「[Fable 5.2] laye heard that only from the row, so what came over NATS waited again as not taken.」
    /// 「[Fable 5.2] With them, why NATS could not be asked about any.」
    ///
    /// 「[Opus 5.6] And the news whose session's mycelia answered that it landed (handed.rs).」
    pub async fn received(&self) -> (Vec<String>, Vec<String>) {
        // 「[Opus 5.6] What the stream said once stays so while the release stands, also once its day is over: the」
        // 「[Opus 5.6] next look can fail, and etcd can have it not yet.」
        let known = |says: &StreamSays| {
            let stands = self.stands.lock().unwrap_or_else(PoisonError::into_inner);
            says.received.iter().filter(|id| stands.contains(*id)).cloned().collect::<HashSet<_>>()
        };
        let before = known(&self.stream_says.lock().unwrap_or_else(PoisonError::into_inner));
        let mut says = StreamSays {
            received: before,
            ..StreamSays::default()
        };
        let received = self.stream_received(&mut says).await;
        let mut last = self.stream_says.lock().unwrap_or_else(PoisonError::into_inner);
        says.received.extend(known(&last));
        *last = says;
        received
    }

    async fn stream_received(&self, says: &mut StreamSays) -> (Vec<String>, Vec<String>) {
        let put: Vec<(String, Put)> = self
            .put
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .map(|(id, put)| (id.clone(), put.clone()))
            .collect();
        let (mut received, mut failed) = (self.handing.landed(), Vec::new());
        received.extend(says.received.iter().filter(|id| !received.contains(id)).cloned().collect::<Vec<_>>());
        if put.is_empty() {
            return (received, failed);
        }
        let stream = match self.js.get_stream(STREAM).await {
            Ok(stream) => stream,
            Err(e) => {
                let why = format!("NATS does not say what it keeps: {e}");
                says.unread.extend(put.into_iter().map(|(id, _)| (id, why.clone())));
                return (received, vec![why]);
            }
        };
        for (id, put) in put {
            if received.contains(&id) {
                continue;
            }
            match stream.get_raw_message(put.at).await {
                Ok(_) => continue,
                Err(e) if e.kind() == RawMessageErrorKind::NoMessageFound => {}
                Err(e) => {
                    failed.push(format!("{id}: {e}"));
                    says.unread.insert(id, e.to_string());
                    continue;
                }
            }
            let why = match stream.consumer_info(&put.key).await {
                Ok(asks) if asks.ack_floor.stream_sequence >= put.at => {
                    says.received.insert(id.clone());
                    received.push(id);
                    continue;
                }
                Ok(asks) => format!(
                    "{id} left NATS at {}, and its session said it has up to {}",
                    put.at, asks.ack_floor.stream_sequence
                ),
                Err(e) if e.kind() == ConsumerInfoErrorKind::NotFound => {
                    format!("{id} left NATS, and nothing asks under its key: {e}")
                }
                Err(e) => format!("{id} left NATS, which does not say what its session has: {e}"),
            };
            says.unread.insert(id.clone(), why.clone());
            if !put.left {
                failed.push(why);
                if let Some(put) = self
                    .put
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .get_mut(&id)
                {
                    put.left = true;
                }
            }
        }
        (received, failed)
    }

    /// 「[Opus 5.6] One pass, as laye-front does it every five seconds and at each press: asks, reads what」
    /// 「[Opus 5.6] was received, and says of the rest why it is not with its session. `log` is told each」
    /// 「[Opus 5.6] thing as it happens.」
    pub async fn pass<S: Store>(
        &self,
        held: &Collections<'_, S>,
        now: impl Fn() -> u64 + Send + Sync,
        log: impl Fn(&str) + Send + Sync,
    ) -> Passed {
        let mut passed = Passed::default();
        for why in self.carry(held.kept, now()).await {
            log(&why);
            passed.failed.push(why);
        }
        // 「[Opus 5.6] What was answered goes to etcd first: reading the stream can take many seconds.」
        let landed = self.landed();
        let mut unmarked = HashMap::new();
        passed.failed.extend(marks(held, &landed, &mut unmarked, &log).await);
        let (received, unsaid) = self.received().await;
        for why in unsaid {
            let why = format!("NATS does not say it was received: {why}");
            log(&why);
            passed.failed.push(why);
        }
        let since: Vec<String> = received.into_iter().filter(|id| !landed.contains(id)).collect();
        passed.failed.extend(marks(held, &since, &mut unmarked, &log).await);
        *self.unmarked.lock().unwrap_or_else(PoisonError::into_inner) = unmarked;
        let two = self.on_two_machines();
        for what in &two {
            log(what);
        }
        // 「[Opus 5.6] What is not with its session a minute after its release says why, on its person's」
        // 「[Opus 5.6] row and to who said it.」
        for news in self.handing.asked_since(now()) {
            if let Err(e) = held.not_so(&news, now()).await {
                let why = format!("{} for {} was asked for again, and that is not kept: {e}", news.id, news.to);
                log(&why);
                passed.failed.push(why);
            }
        }
        for (news, not, since) in self.found(now()) {
            let why = not.says(&news.to);
            match held.not_yet(&news, &why, since, now()).await {
                Ok(true) => {
                    log(&format!("{} for {} is not handed on: {why}", news.id, news.to));
                    passed.wrote += 1;
                }
                Ok(false) => {}
                Err(e) => {
                    let why = format!("{} for {} is not handed on: {why}; that is not kept: {e}", news.id, news.to);
                    log(&why);
                    passed.failed.push(why);
                }
            }
        }
        passed.anew = self.anew(passed.failed.iter().chain(&two), now());
        passed
    }

    /// 「[Opus 5.6] Which of `failed` were not so already.」
    fn anew<'a>(&self, failed: impl Iterator<Item = &'a String>, now: u64) -> Vec<String> {
        let mut reported = self.reported.lock().unwrap_or_else(PoisonError::into_inner);
        let anew = failed
            .filter(|why| reported.insert((*why).clone(), now).is_none())
            .cloned()
            .collect();
        reported.retain(|_, last| now < *last + OVER_AFTER);
        anew
    }

    /// 「[Opus 5.6] The person's row, with what this laye alone knows of an item on it.」
    pub async fn row<S: Store>(&self, held: &Collections<'_, S>, person: &str, now: u64) -> Result<Vec<Value>, String> {
        let mut items = held.row(person, now, true).await?;
        let unmarked = self.unmarked.lock().unwrap_or_else(PoisonError::into_inner);
        for item in items.iter_mut().filter_map(Value::as_object_mut) {
            let id = item.get("id").and_then(Value::as_str);
            if let Some(why) = id.and_then(|id| unmarked.get(id)) {
                let says = say("received-not-kept", &[("why", why)]);
                item.insert("not_yet".into(), says.into());
            }
        }
        Ok(items)
    }

    /// 「[Opus 5.6] What is due is delivered, and what its agent did not take in its day waits for its person」
    /// 「[Opus 5.6] again, as laye-front does it every minute. Not what laye knows is with its session: the next」
    /// 「[Opus 5.6] pass marks that.」
    pub async fn deliver_due<S: Store>(&self, held: &Collections<'_, S>, now: u64) -> Vec<String> {
        let has = |id: &str| {
            let says = self.stream_says.lock().unwrap_or_else(PoisonError::into_inner);
            says.received.contains(id) || self.handing.has(id)
        };
        held.deliver_due_but(now, &has).await
    }

    /// 「[Opus 5.6] The same with when laye first found it so: what is said a minute later was so before.」
    fn found(&self, now: u64) -> Vec<(News, Not, u64)> {
        let not = self.not(now);
        let mut found = self.found.lock().unwrap_or_else(PoisonError::into_inner);
        found.retain(|id, _| not.iter().any(|(news, _)| news.id == *id));
        not.into_iter()
            .map(|(news, not)| {
                let first = found.entry(news.id.clone()).or_insert_with(|| (not.clone(), now));
                if first.0 != not {
                    *first = (not.clone(), now);
                }
                (news, not, first.1)
            })
            .collect()
    }

    pub fn on_two_machines(&self) -> Vec<String> {
        self.handing.on_two_machines()
    }

    /// 「[Opus 5.6] Each release that is not with its session, and why (handed.rs). Nothing of one that the」
    /// 「[Opus 5.6] stream says was received, whether or not etcd has that yet. And where the stream could not」
    /// 「[Opus 5.6] be read, that nobody answers does not say that no session has it: both are said.」
    pub fn not(&self, now: u64) -> Vec<(News, Not)> {
        let not = self.handing.not(now);
        let says = self.stream_says.lock().unwrap_or_else(PoisonError::into_inner);
        let unput = self.unput.lock().unwrap_or_else(PoisonError::into_inner);
        not.into_iter()
            .filter(|(news, _)| !says.received.contains(&news.id))
            .map(|(news, not)| {
                if !matches!(not, Not::Refused | Not::NoAnswer) {
                    return (news, not);
                }
                let not = match (says.unread.get(&news.id), unput.get(&news.id)) {
                    (Some(why), _) => Not::NotRead(why.clone(), Box::new(not)),
                    (None, Some(why)) => Not::NotPut(why.clone(), Box::new(not)),
                    (None, None) => not,
                };
                (news, not)
            })
            .collect()
    }
}

/// 「[Opus 5.6] What came of one pass: of how many it was said anew why they are not with their session,」
/// 「[Opus 5.6] and what laye could not do or read.」
#[derive(Debug, Default)]
pub struct Passed {
    pub wrote: usize,
    pub failed: Vec<String>,
    /// 「[Opus 5.6] What of it is reported: each once, and not at each pass while it lasts.」
    pub anew: Vec<String>,
}

/// 「[Opus 5.6] Each of `ids` is with its session: off the row, and said to who sent it. Why any is not」
/// 「[Opus 5.6] marked so, and in `unmarked` which.」
async fn marks<S: Store>(
    held: &Collections<'_, S>,
    ids: &[String],
    unmarked: &mut HashMap<String, String>,
    log: &(impl Fn(&str) + Send + Sync),
) -> Vec<String> {
    let mut failed = Vec::new();
    for id in ids {
        match held.received(id).await {
            Ok(true) => log(&format!("{id} is with its session")),
            Ok(false) => {}
            Err(why) => {
                unmarked.insert(id.clone(), why.clone());
                let why = format!("{id} is received, and is not marked so: {why}");
                log(&why);
                failed.push(why);
            }
        }
    }
    failed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_is_written_as_nats_writes_it() {
        // 「[Fable 5.2] RFC 8032's first test key.」
        let public: [u8; 32] = [
            0xd7, 0x5a, 0x98, 0x01, 0x82, 0xb1, 0x0a, 0xb7, 0xd5, 0x4b, 0xfe, 0xd3, 0xc9, 0x64,
            0x07, 0x3a, 0x0e, 0xe1, 0x72, 0xf3, 0xda, 0xa6, 0x23, 0x25, 0xaf, 0x02, 0x1a, 0x68,
            0xf7, 0x07, 0x51, 0x1a,
        ];
        assert_eq!(as_nats_writes_it(&public), "UDLVVGABQKYQVN6VJP7NHSLEA45A5YLS6PNKMIZFV4BBU2HXA5IRUVAL");
    }

    #[test]
    fn what_is_said_is_said_under_the_agents_key() {
        assert_eq!(said_to("did:key:z6MkA").as_deref(), Some("said.z6MkA"));
        assert_eq!(said_to("did:key:z6.*"), None, "a key names one agent");
        assert_eq!(said_to("Maria"), None, "a name is not a key");
    }
}
