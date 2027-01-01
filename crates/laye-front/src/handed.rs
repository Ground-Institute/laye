// "is the issue we were using NATS as a database in a sense?"

//! 「[Opus 5.6] What a person released is asked of whoever listens under its agent's key: is it with」
//! 「[Opus 5.6] you? etcd keeps the release until one says so (laye-said, collected.rs), and NATS only」
//! 「[Opus 5.6] carries the asking and the answer. The receipt is mycelia's own word (carried.d), said」
//! 「[Opus 5.6] once the message stands where its session reads it.」
//!
//! 「[Opus 5.6] Nothing here waits: each pass asks for all of them at once and reads what has come」
//! 「[Opus 5.6] since, so a machine that went dark holds up nobody, nor does a press.」

use laye_said::reached::Reached;
use laye_said::{Result, broke, whole};
use sacred_error::Error;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use async_nats::connection::State;
use async_nats::{Message, StatusCode, Subscriber};
use futures::{FutureExt, StreamExt};
use laye_said::collected::News;
use laye_said::governance::say;
use serde::Deserialize;

/// 「[Opus 5.6] Not under `said.`: the stream answers whatever is asked there with its own」
/// 「[Opus 5.6] `{"stream":"SAID","seq":1}`, also when nobody listens (nats-server 2.14.6).」
const HANDED_TO: &str = "handed.";

/// 「[Opus 5.6] Seconds without a word until laye says there is none. mycelia puts down what came once」
/// 「[Opus 5.6] a pass, and a pass is 5 s and what it had to do (mycelia.d, PASS).」
const NO_WORD: u64 = 15;

/// 「[Opus 5.6] Not asked in its last minute on the row: what a session took then could be said to」
/// 「[Opus 5.6] wait for its person again before laye reads that it was taken.」
const LAST: u64 = 60;

/// 「[Opus 5.6] What is handed to the agent `did` is asked under its key: `handed.z6Mk…`.」
pub fn handed_to(did: &str) -> Option<String> {
    crate::carried::key_of(did).map(|key| format!("{HANDED_TO}{key}"))
}

/// 「[Opus 5.6] Why it is not with its session. Each is another thing, and is said as itself.」
#[derive(Clone, Debug, PartialEq)]
pub enum Not {
    /// 「[Opus 5.6] NATS refused it: nobody listens under the agent's key.」
    Refused,
    /// 「[Opus 5.6] Somebody listens there, and said nothing.」
    NoAnswer,
    /// 「[Opus 5.6] It was answered, and not that it landed: what was said.」
    AnsweredNo(String),
    /// 「[Opus 5.6] laye did not ask: why.」
    NotAsked(Error),
}

impl Not {
    pub fn says(&self, agent: &str) -> String {
        match self {
            Self::Refused => say("handed-refused", &[("agent", agent)]),
            Self::NoAnswer => say("handed-no-answer", &[("agent", agent)]),
            Self::AnsweredNo(why) => {
                say("handed-answered-no", &[("agent", agent), ("why", why)])
            }
            Self::NotAsked(why) => {
                // "so it could be an id we later look up in QNTX Errors and sentry."
                let why = format!("{} ({})", why.title(), why.id());
                say("handed-not-asked", &[("agent", agent), ("why", &why)])
            }
        }
    }

    /// 「[Opus 5.6] laye did not ask, `why`. Where `was` says the same it is that Error still.」
    fn not_asked(was: Option<Self>, why: Error) -> Self {
        match was {
            Some(Self::NotAsked(was)) if was.title() == why.title() => {
                why.repeats(was.id());
                Self::NotAsked(was)
            }
            _ => {
                why.tell();
                Self::NotAsked(why)
            }
        }
    }
}

/// 「[Opus 5.6] What mycelia answers.」
#[derive(Deserialize)]
struct Answer {
    #[serde(default)]
    id: String,
    #[serde(default)]
    landed: bool,
    #[serde(default)]
    why: String,
    /// 「[Opus 5.6] The key of the machine that answers.」
    #[serde(default)]
    by: String,
}

/// 「[Opus 5.6] The word one answer on `id` is; none when it landed.」
fn word_of(id: &str, message: &Message) -> Option<Not> {
    if message.status == Some(StatusCode::NO_RESPONDERS) {
        return Some(Not::Refused);
    }
    match serde_json::from_slice::<Answer>(&message.payload) {
        Ok(answer) if answer.landed && answer.id == id => None,
        Ok(answer) if !answer.landed && !answer.why.is_empty() => {
            Some(Not::AnsweredNo(answer.why))
        }
        // 「[Opus 5.6] Anything else is no receipt, and is said as it came.」
        Ok(_) => Some(Not::AnsweredNo(as_it_came(&message.payload))),
        Err(e) if e.is_eof() && message.payload.is_empty() => Some(Not::AnsweredNo("the answer is empty".into())),
        Err(e) => Some(Not::AnsweredNo(format!("{} ({e})", as_it_came(&message.payload)))),
    }
}

fn as_it_came(payload: &[u8]) -> String {
    match std::str::from_utf8(payload) {
        Ok(says) => says.into(),
        Err(e) => format!("{} ({e})", payload.escape_ascii()),
    }
}

/// 「[Opus 5.6] One release, as this laye asked for it.」
struct Asked {
    news: News,
    /// 「[Opus 5.6] When it was first asked since the last word on it.」
    since: Option<u64>,
    word: Option<Not>,
    /// 「[Opus 5.6] The word is that laye did not send it, which ends as it is sent. What NATS refused is not」
    /// 「[Opus 5.6] so: that comes after the sending, and is known to have ended by what comes next.」
    unsent: bool,
    /// 「[Opus 5.6] It was sent since, and nothing was heard of it yet.」
    sent_since: bool,
    /// 「[Opus 5.6] Held until etcd has it too: the session that has it can be gone at the next ask.」
    landed: bool,
}

impl Asked {
    fn silent(&self, now: u64) -> bool {
        self.since.is_some_and(|since| now >= since + NO_WORD)
    }
}

/// 「[Opus 5.6] A release laye let go of: whose it is, and until when an answer on it can still come.」
struct Gone {
    to: String,
    did: String,
    until: u64,
}

/// 「[Opus 5.6] What NATS said it does not let laye do, in its words, since it was last read. NATS says that」
/// 「[Opus 5.6] beside what was asked and not as the answer to it (carried.rs, Carrier::new).」
pub type Refusals = Arc<Mutex<Vec<Error>>>;

/// 「[Opus 5.6] Why laye is not on NATS, in the words the library has for it: `NATS is disconnected` says」
/// 「[Opus 5.6] that, and not why. None while it is.」
pub type Away = Arc<Mutex<Option<String>>>;

/// 「[Opus 5.6] Every ask names a reply subject of this laye's that ends in the release's id, so an」
/// 「[Opus 5.6] answer that comes late is still the answer. No two asks name the same: a machine that may」
/// 「[Opus 5.6] only answer is let to do so once on each (nats-server 2.14.6, client.go, responseAllowed).」
pub struct Handing {
    client: async_nats::Client,
    inbox: String,
    asks: AtomicU64,
    answers: Mutex<Subscriber>,
    asked: Mutex<HashMap<String, Asked>>,
    gone: Mutex<HashMap<String, Gone>>,
    refusals: Refusals,
    away: Away,
    /// 「[Opus 5.6] Why NATS does not let laye hear what is answered.」
    deaf: Mutex<Option<Error>>,
    /// "connectivity is state btw."
    pub(crate) reached: Reached,
    /// 「[Opus 5.6] Which machines answered for each session's key, and what is to be said of that.」
    machines: Mutex<Machines>,
}

/// 「[Opus 5.6] The machines of each key, and what is to be said of them.」
type Machines = (HashMap<String, BTreeSet<String>>, Vec<String>);

impl Handing {
    pub async fn new(client: async_nats::Client, refusals: Refusals, away: Away) -> Result<Self> {
        let inbox = client.new_inbox();
        let answers = client
            .subscribe(format!("{inbox}.*.*"))
            .await
            .map_err(|e| broke(format!("laye does not listen for what is answered: {e}")))?;
        Ok(Self {
            client,
            inbox,
            asks: AtomicU64::new(0),
            answers: Mutex::new(answers),
            asked: Mutex::new(HashMap::new()),
            gone: Mutex::new(HashMap::new()),
            refusals,
            away,
            deaf: Mutex::new(None),
            reached: Reached::new("NATS"),
            machines: Mutex::new((HashMap::new(), Vec::new())),
        })
    }

    /// 「[Opus 5.6] Reads what was answered since it was last read. False when laye hears no answers any」
    /// 「[Opus 5.6] more, which is not that there is none.」
    fn hear(&self) -> bool {
        let mut answers = self.answers.lock().unwrap_or_else(PoisonError::into_inner);
        let mut asked = self.asked.lock().unwrap_or_else(PoisonError::into_inner);
        self.refused(&mut asked);
        // 「[Opus 5.6] Outside tokio's budget: after 128 in one poll it says "later" of a channel that holds」
        // 「[Opus 5.6] more, which reads here as "no more".」
        while let Some(next) = tokio::task::unconstrained(answers.next()).now_or_never() {
            let Some(message) = next else {
                return false;
            };
            let Some((_, id)) = message.subject.rsplit_once('.') else {
                continue;
            };
            // 「[Opus 5.6] No news any more: it was received, or its person took it back. Which machine」
            // 「[Opus 5.6] answers is still heard.」
            let Some(one) = asked.get_mut(id) else {
                let gone = self.gone.lock().unwrap_or_else(PoisonError::into_inner);
                if let Some(one) = gone.get(id) {
                    self.answered_by(&one.to, &one.did, &message);
                }
                continue;
            };
            self.answered_by(&one.news.to, &one.news.did, &message);
            one.since = None;
            one.unsent = false;
            one.sent_since = false;
            one.word = word_of(id, &message);
            one.landed |= one.word.is_none();
        }
        true
    }

    /// 「[Opus 5.6] What NATS refused is why laye did not ask, for each release that was asked there, or for」
    /// 「[Opus 5.6] all where it is the hearing.」
    fn refused(&self, asked: &mut HashMap<String, Asked>) {
        let said = std::mem::take(&mut *self.refusals.lock().unwrap_or_else(PoisonError::into_inner));
        for why in said {
            if why.title().contains(&self.inbox) {
                *self.deaf.lock().unwrap_or_else(PoisonError::into_inner) = Some(why);
                continue;
            }
            for one in asked.values_mut() {
                if handed_to(&one.news.did).is_some_and(|under| why.title().contains(&format!("\"{under}\""))) {
                    one.since = None;
                    one.unsent = false;
                    one.sent_since = false;
                    one.word = Some(Not::not_asked(one.word.take(), why.clone()));
                }
            }
        }
    }

    /// 「[Opus 5.6] Each machine makes the keys of its sessions itself, so two that answer for one key are a」
    /// 「[Opus 5.6] copy or a fault. The first that says it landed counts, and this is said once.」
    fn answered_by(&self, to: &str, did: &str, message: &Message) {
        // 「[Opus 5.6] What does not read is said of the release itself (word_of).」
        let Some(Answer { by, .. }) = laye_said::theirs(laye_said::kept_as("an answer", &message.payload)) else {
            return;
        };
        if by.is_empty() {
            return;
        }
        let mut machines = self.machines.lock().unwrap_or_else(PoisonError::into_inner);
        let (seen, to_say) = &mut *machines;
        let of_it = seen.entry(did.to_string()).or_default();
        if of_it.insert(by) && of_it.len() > 1 {
            let all: Vec<&str> = of_it.iter().map(String::as_str).collect();
            to_say.push(format!(
                "the key of {to} ({did}) is on more than one machine, and each answers for it: {}",
                all.join(", ")
            ));
        }
    }

    /// 「[Opus 5.6] What was found of keys that more than one machine answers for, since it was last read.」
    pub fn on_two_machines(&self) -> Vec<String> {
        let mut machines = self.machines.lock().unwrap_or_else(PoisonError::into_inner);
        std::mem::take(&mut machines.1)
    }

    /// 「[Opus 5.6] Listens again where that ended, or where NATS did not let it. Why it cannot: a NATS that」
    /// 「[Opus 5.6] refused is asked again and taken at its word until the next pass.」
    async fn listening(&self) -> Result<()> {
        let hears = self.hear();
        let deaf = self
            .deaf
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        if hears && deaf.is_none() {
            return Ok(());
        }
        let anew = self
            .client
            .subscribe(format!("{}.*.*", self.inbox))
            .await
            .map_err(|e| broke(format!("laye does not listen for what is answered: {e}")))?;
        *self.answers.lock().unwrap_or_else(PoisonError::into_inner) = anew;
        deaf.map_or(Ok(()), Err)
    }

    /// 「[Opus 5.6] Asks for each release that has not landed. `news` is all that is on the row now, and」
    /// 「[Opus 5.6] `stands` the id of each that etcd holds, also once its day is over: what is answered then can」
    /// 「[Opus 5.6] be that it landed before, and one that landed is held until etcd has that. Why any could not be」
    /// 「[Opus 5.6] asked.」
    pub async fn ask(&self, news: &[News], stands: &HashSet<String>, now: u64) -> Vec<Error> {
        let unheard = self.listening().await.err();
        let state = self.client.connection_state();
        let away = if state == State::Connected {
            self.reached.answered(now);
            None
        } else {
            Some(self.is_away(&state, now))
        };
        let mut asks = Vec::new();
        let mut failed: Vec<Error> = unheard.iter().cloned().collect();
        {
            let mut asked = self.asked.lock().unwrap_or_else(PoisonError::into_inner);
            let mut gone = self.gone.lock().unwrap_or_else(PoisonError::into_inner);
            gone.retain(|_, one| one.until > now);
            asked.retain(|id, one| {
                let stays = stands.contains(id);
                if !stays {
                    gone.insert(
                        id.clone(),
                        Gone {
                            to: one.news.to.clone(),
                            did: one.news.did.clone(),
                            until: one.news.until,
                        },
                    );
                }
                stays
            });
            drop(gone);
            for n in news {
                let one = asked.entry(n.id.clone()).or_insert_with(|| Asked {
                    news: n.clone(),
                    since: None,
                    word: None,
                    unsent: false,
                    sent_since: false,
                    landed: false,
                });
                one.news = n.clone();
                if one.landed || n.until <= now + LAST {
                    continue;
                }
                let Some(under) = handed_to(&n.did) else {
                    one.word = Some(Not::not_asked(one.word.take(), broke(format!("{} is no key to ask under", n.did))));
                    one.unsent = true;
                    continue;
                };
                // 「[Opus 5.6] The library keeps what is published while NATS is away, and would ask it」
                // 「[Opus 5.6] all at once when NATS is back.」
                let cannot = unheard.clone().or_else(|| away.clone());
                if let Some(why) = cannot {
                    one.since = None;
                    one.word = Some(Not::not_asked(one.word.take(), why));
                    one.unsent = true;
                    continue;
                }
                one.since.get_or_insert(now);
                asks.push((n.id.clone(), under, n.detail().to_string()));
            }
        }
        for (id, under, says) in asks {
            let ask = self.asks.fetch_add(1, Ordering::Relaxed);
            let reply = format!("{}.{ask}.{id}", self.inbox);
            let sent = self.client.publish_with_reply(under, reply, says.into()).await;
            let mut asked = self.asked.lock().unwrap_or_else(PoisonError::into_inner);
            let one = asked.get_mut(&id);
            match sent {
                Ok(()) => {
                    if let Some(one) = one.filter(|one| one.unsent) {
                        one.word = None;
                        one.unsent = false;
                        one.sent_since = true;
                    }
                }
                Err(e) => {
                    let why = broke(format!("{id} was not asked for: {}", whole(&e)));
                    if let Some(one) = one {
                        one.since = None;
                        one.word = Some(Not::not_asked(one.word.take(), why.clone()));
                        one.unsent = true;
                    }
                    failed.push(why);
                }
            }
        }
        failed
    }

    fn is_away(&self, state: &State, now: u64) -> Error {
        let says = match &*self.away.lock().unwrap_or_else(PoisonError::into_inner) {
            Some(why) => format!("NATS is {state}: {why}"),
            None => format!("NATS is {state}"),
        };
        self.reached.silent(now, broke(says))
    }

    /// 「[Opus 5.6] The releases of which laye said that it could not ask, and that it asked for since. One that」
    /// 「[Opus 5.6] had no answer for so long is not among them: that is known of it, and said (not).」
    pub fn asked_since(&self, now: u64) -> Vec<News> {
        self.asked
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .values()
            .filter(|one| one.sent_since && one.word.is_none() && !one.landed && !one.silent(now))
            .map(|one| one.news.clone())
            .collect()
    }

    /// 「[Opus 5.6] The releases that landed, and that etcd still held when it was last read.」
    pub fn landed(&self) -> Vec<String> {
        self.hear();
        self.asked
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .filter(|(_, one)| one.landed)
            .map(|(id, _)| id.clone())
            .collect()
    }

    /// 「[Opus 5.6] Whether `id` landed, as far as was answered by now.」
    pub fn has(&self, id: &str) -> bool {
        self.hear();
        let asked = self.asked.lock().unwrap_or_else(PoisonError::into_inner);
        asked.get(id).is_some_and(|one| one.landed)
    }

    /// 「[Opus 5.6] Each release that is not with its session, and why. What was answered is read first. Nothing」
    /// 「[Opus 5.6] of one whose day is over: it waits for its person again.」
    pub fn not(&self, now: u64) -> Vec<(News, Not)> {
        self.hear();
        self.asked
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .values()
            .filter(|one| !one.landed && one.news.until > now)
            .filter_map(|one| {
                let word = if one.silent(now) {
                    Some(Not::NoAnswer)
                } else {
                    one.word.clone()
                };
                Some((one.news.clone(), word?))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message(status: Option<StatusCode>, says: &str) -> Message {
        Message {
            subject: "_INBOX.a.l1".into(),
            reply: None,
            payload: says.to_string().into(),
            headers: None,
            status,
            description: None,
            length: 0,
        }
    }

    #[test]
    fn only_a_word_that_it_landed_is_a_receipt() {
        assert_eq!(word_of("l1", &message(None, r#"{"id":"l1","landed":true}"#)), None);
        assert_eq!(
            word_of("l1", &message(Some(StatusCode::NO_RESPONDERS), "")),
            Some(Not::Refused)
        );
        assert_eq!(
            word_of("l1", &message(None, r#"{"id":"l1","landed":false,"why":"no store"}"#)),
            Some(Not::AnsweredNo("no store".into()))
        );
        for none in [
            r#"{"stream":"SAID","seq":1}"#,
            r#"{"id":"l2","landed":true}"#,
            r#"{"landed":true}"#,
        ] {
            assert_eq!(
                word_of("l1", &message(None, none)),
                Some(Not::AnsweredNo(none.into())),
                "{none}"
            );
        }
        let Some(Not::AnsweredNo(says)) = word_of("l1", &message(None, "landed")) else {
            unreachable!("a bare word is no receipt");
        };
        assert!(says.starts_with("landed (expected"), "{says}");
        assert_eq!(
            word_of("l1", &message(None, "")),
            Some(Not::AnsweredNo("the answer is empty".into()))
        );
    }

    #[test]
    fn it_is_not_asked_where_the_stream_answers() {
        let under = handed_to("did:key:z6MkA").unwrap_or_default();
        assert_eq!(under, "handed.z6MkA");
        assert_eq!(handed_to("did:key:z6.*"), None, "a key names one agent");
        assert_eq!(handed_to("Maria"), None, "a name is not a key");
    }
}
