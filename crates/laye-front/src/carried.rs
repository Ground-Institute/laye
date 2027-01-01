// "Just use NATS"

// "is the issue we were using NATS as a database in a sense?"

//! 「[Opus 5.6] What a person releases to an agent stands in etcd until the agent has it, and is asked over」
//! 「[Opus 5.6] NATS under that agent's own key (handed.rs). NATS keeps nothing of it.」
//!
//! 「[Fable 5.2] From 2026-12-08 to 2026-12-17 what was released reached no window on l, and nothing」
//! 「[Fable 5.2] said so: it was looked up by name on the machine it came to.」

use laye_said::{Result, broke};
use sacred_error::Error;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, PoisonError};

use laye_me::Keypair;
use laye_said::Store;
use laye_said::collected::{Collections, NEWS, News};
use laye_said::governance::say;
use laye_said::lasting::{Lasting, known_by, words};
use serde::Deserialize;
use serde_json::Value;

use crate::handed::{Away, Handing, Not, Refusals};

/// 「[Fable 5.2] Where this laye's NATS is, as it reaches it: nats://127.0.0.1:4222.」
#[derive(Clone, Debug, Deserialize)]
pub struct NatsAt {
    pub at: String,
}

/// 「[Opus 5.6] The key of the agent `did` alone; none when `did` names no single one.」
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
    "ABCDEFGHIJKLMNOPQRSTUVWXYZ234567".chars().nth((five & 31) as usize).unwrap_or('A')
}

/// 「[Fable 5.2] laye's link to its NATS.」
pub struct Carrier {
    client: async_nats::Client,
    handing: Handing,
    /// 「[Opus 5.6] Why each is not with its session, and when laye first found that.」
    found: Mutex<HashMap<String, (Not, u64)>>,
    /// 「[Opus 5.6] Why each that is with its session could not be marked so, at the last pass.」
    unmarked: Mutex<HashMap<String, String>>,
    /// 「[Opus 5.6] What was reported, and when it was last so.」
    reported: Lasting,
}

impl Carrier {
    pub(crate) fn reached(&self) -> &laye_said::reached::Reached {
        &self.handing.reached
    }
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
            .push(broke(says.clone()));
    }
    let mut last = last.lock().unwrap_or_else(PoisonError::into_inner);
    if *last != says {
        println!("laye-front: NATS: {says}");
        *last = says;
    }
}

impl Carrier {
    /// 「[Fable 5.2] NATS is dialed beside what laye answers, again until it answers.」
    pub async fn new(at: &NatsAt, key: &Keypair) -> Result<Self> {
        let public = key
            .public()
            .try_into_ed25519()
            .map_err(|e| broke(format!("laye's key is not an ed25519 key: {e}")))?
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
        .map_err(|e| broke(format!("{} is nowhere to reach NATS at: {e}", at.at)))?;
        let handing = Handing::new(client.clone(), refusals, away).await?;
        Ok(Self {
            handing,
            client,
            found: Mutex::new(HashMap::new()),
            unmarked: Mutex::new(HashMap::new()),
            reported: Lasting::new(),
        })
    }

    pub fn client(&self) -> &async_nats::Client {
        &self.client
    }

    /// 「[Opus 5.6] Each release on the person's row is asked for, whichever laye let it go. Why any was not.」
    pub async fn carry<S: Store>(&self, kept: &S, now: u64) -> Vec<Error> {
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
                Err(e) => failed.push(broke(format!("{key} does not read: {e}"))),
            }
        }
        failed.extend(self.handing.ask(&news, &stands, now).await);
        failed
    }

    /// 「[Opus 5.6] The releases whose session's mycelia answered that they landed.」
    pub fn landed(&self) -> Vec<String> {
        self.handing.landed()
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
            log(why.title());
            passed.failed.push(why);
        }
        let mut unmarked = HashMap::new();
        passed.failed.extend(marks(held, &self.landed(), &mut unmarked, &log).await);
        *self.unmarked.lock().unwrap_or_else(PoisonError::into_inner) = unmarked;
        let two: Vec<Error> = self.on_two_machines().into_iter().map(broke).collect();
        for what in &two {
            log(what.title());
        }
        // 「[Opus 5.6] What is not with its session a minute after its release says why, on its person's」
        // 「[Opus 5.6] row and to who said it.」
        for news in self.handing.asked_since(now()) {
            if let Err(e) = held.not_so(&news, now()).await {
                let why = e.pass(format!("{} for {} was asked for again, and that is not kept", news.id, news.to));
                log(&words(&why));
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
                    let why = e.pass(format!("{} for {} is not handed on: {why}; that is not kept", news.id, news.to));
                    log(&words(&why));
                    passed.failed.push(why);
                }
            }
        }
        passed.anew = self.anew(passed.failed.iter().chain(&two), now());
        passed
    }

    /// 「[Opus 5.6] Which of `failed` were not so already, each told. What was is the one told before.」
    fn anew<'a>(&self, failed: impl Iterator<Item = &'a Error>, now: u64) -> Vec<Error> {
        let anew = failed.filter(|why| self.reported.so(known_by(why), (*why).clone(), now)).cloned().collect();
        self.reported.looked(now);
        anew
    }

    /// 「[Opus 5.6] The person's row, with what this laye alone knows of an item on it.」
    pub async fn row<S: Store>(&self, held: &Collections<'_, S>, person: &str, now: u64) -> Result<Vec<Value>> {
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
    pub async fn deliver_due<S: Store>(&self, held: &Collections<'_, S>, now: u64) -> Vec<Error> {
        let has = |id: &str| self.handing.has(id);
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

    /// 「[Opus 5.6] Each release that is not with its session, and why (handed.rs).」
    pub fn not(&self, now: u64) -> Vec<(News, Not)> {
        self.handing.not(now)
    }
}

/// 「[Opus 5.6] What came of one pass: of how many it was said anew why they are not with their session,」
/// 「[Opus 5.6] and what laye could not do or read.」
#[derive(Debug, Default)]
pub struct Passed {
    pub wrote: usize,
    pub failed: Vec<Error>,
    /// 「[Opus 5.6] What of it is reported: each once, and not at each pass while it lasts.」
    pub anew: Vec<Error>,
}

/// 「[Opus 5.6] Each of `ids` is with its session: off the row, and said to who sent it. Why any is not」
/// 「[Opus 5.6] marked so, and in `unmarked` which.」
async fn marks<S: Store>(
    held: &Collections<'_, S>,
    ids: &[String],
    unmarked: &mut HashMap<String, String>,
    log: &(impl Fn(&str) + Send + Sync),
) -> Vec<Error> {
    let mut failed = Vec::new();
    for id in ids {
        match held.received(id).await {
            Ok(true) => log(&format!("{id} is with its session")),
            Ok(false) => {}
            Err(why) => {
                unmarked.insert(id.clone(), format!("{} ({})", why.title(), why.id()));
                let why = why.pass(format!("{id} is received, and is not marked so"));
                log(&words(&why));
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
}
