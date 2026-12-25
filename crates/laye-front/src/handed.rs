// "is the issue we were using NATS as a database in a sense?"

//! 「[Opus 5.6] What a person released is asked of whoever listens under its agent's key: is it with」
//! 「[Opus 5.6] you? etcd keeps the release until one says so (laye-said, collected.rs), and NATS only」
//! 「[Opus 5.6] carries the asking and the answer. The receipt is mycelia's own word (carried.d), said」
//! 「[Opus 5.6] once the message stands where its session reads it.」
//!
//! 「[Opus 5.6] Nothing here waits: each pass asks for all of them at once and reads what has come」
//! 「[Opus 5.6] since, so a machine that went dark holds up nobody, nor does a press.」

use std::collections::{BTreeSet, HashMap};
use std::sync::{Mutex, PoisonError};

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
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Not {
    /// 「[Opus 5.6] NATS refused it: nobody listens under the agent's key.」
    Refused,
    /// 「[Opus 5.6] Somebody listens there, and said nothing.」
    NoAnswer,
    /// 「[Opus 5.6] It was answered, and not that it landed: what was said.」
    AnsweredNo(String),
    /// 「[Opus 5.6] laye did not ask: why.」
    NotAsked(String),
}

impl Not {
    pub fn says(&self, agent: &str) -> String {
        match self {
            Self::Refused => say("handed-refused", &[("agent", agent)]),
            Self::NoAnswer => say("handed-no-answer", &[("agent", agent)]),
            Self::AnsweredNo(why) => {
                say("handed-answered-no", &[("agent", agent), ("why", why)])
            }
            Self::NotAsked(why) => say("handed-not-asked", &[("agent", agent), ("why", why)]),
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
        _ => Some(Not::AnsweredNo(
            String::from_utf8_lossy(&message.payload).into_owned(),
        )),
    }
}

/// 「[Opus 5.6] One release, as this laye asked for it.」
struct Asked {
    news: News,
    /// 「[Opus 5.6] When it was first asked since the last word on it.」
    since: Option<u64>,
    word: Option<Not>,
    /// 「[Opus 5.6] Held until etcd has it too: the session that has it can be gone at the next ask.」
    landed: bool,
}

/// 「[Opus 5.6] Every ask names a reply subject of this laye's that ends in the release's id, so an」
/// 「[Opus 5.6] answer that comes late is still the answer.」
pub struct Handing {
    client: async_nats::Client,
    inbox: String,
    answers: Mutex<Subscriber>,
    asked: Mutex<HashMap<String, Asked>>,
    /// 「[Opus 5.6] Which machines answered for each session's key, and what is to be said of that.」
    machines: Mutex<(HashMap<String, BTreeSet<String>>, Vec<String>)>,
}

impl Handing {
    pub async fn new(client: async_nats::Client) -> Result<Self, String> {
        let inbox = client.new_inbox();
        let answers = client
            .subscribe(format!("{inbox}.*"))
            .await
            .map_err(|e| format!("laye does not listen for what is answered: {e}"))?;
        Ok(Self {
            client,
            inbox,
            answers: Mutex::new(answers),
            asked: Mutex::new(HashMap::new()),
            machines: Mutex::new((HashMap::new(), Vec::new())),
        })
    }

    /// 「[Opus 5.6] Reads what was answered since it was last read. False when laye hears no answers any」
    /// 「[Opus 5.6] more, which is not that there is none.」
    fn hear(&self) -> bool {
        let mut answers = self.answers.lock().unwrap_or_else(PoisonError::into_inner);
        let mut asked = self.asked.lock().unwrap_or_else(PoisonError::into_inner);
        while let Some(next) = answers.next().now_or_never() {
            let Some(message) = next else {
                return false;
            };
            let Some((_, id)) = message.subject.rsplit_once('.') else {
                continue;
            };
            // 「[Opus 5.6] No news any more: another laye heard it, or its person took it back.」
            let Some(one) = asked.get_mut(id) else {
                continue;
            };
            self.answered_by(&one.news, &message);
            one.since = None;
            one.word = word_of(id, &message);
            one.landed |= one.word.is_none();
        }
        true
    }

    /// 「[Opus 5.6] Each machine makes the keys of its sessions itself, so two that answer for one key are a」
    /// 「[Opus 5.6] copy or a fault. The first that says it landed counts, and this is said once.」
    fn answered_by(&self, news: &News, message: &Message) {
        let Ok(Answer { by, .. }) = serde_json::from_slice(&message.payload) else {
            return;
        };
        if by.is_empty() {
            return;
        }
        let mut machines = self.machines.lock().unwrap_or_else(PoisonError::into_inner);
        let (seen, to_say) = &mut *machines;
        let of_it = seen.entry(news.did.clone()).or_default();
        if of_it.insert(by) && of_it.len() > 1 {
            let all: Vec<&str> = of_it.iter().map(String::as_str).collect();
            to_say.push(format!(
                "the key of {} ({}) is on more than one machine, and each answers for it: {}",
                news.to,
                news.did,
                all.join(", ")
            ));
        }
    }

    /// 「[Opus 5.6] What was found of keys that more than one machine answers for, since it was last read.」
    pub fn on_two_machines(&self) -> Vec<String> {
        let mut machines = self.machines.lock().unwrap_or_else(PoisonError::into_inner);
        std::mem::take(&mut machines.1)
    }

    /// 「[Opus 5.6] Listens again where that ended. Why it cannot.」
    async fn listening(&self) -> Result<(), String> {
        if self.hear() {
            return Ok(());
        }
        let anew = self
            .client
            .subscribe(format!("{}.*", self.inbox))
            .await
            .map_err(|e| format!("laye does not listen for what is answered: {e}"))?;
        *self.answers.lock().unwrap_or_else(PoisonError::into_inner) = anew;
        Ok(())
    }

    /// 「[Opus 5.6] Asks for each release that has not landed. `news` is all that stands in etcd now.」
    /// 「[Opus 5.6] Why any could not be asked.」
    pub async fn ask(&self, news: &[News], now: u64) -> Vec<String> {
        let unheard = self.listening().await.err();
        let state = self.client.connection_state();
        let mut asks = Vec::new();
        let mut failed: Vec<String> = unheard.iter().cloned().collect();
        {
            let mut asked = self.asked.lock().unwrap_or_else(PoisonError::into_inner);
            asked.retain(|id, _| news.iter().any(|n| n.id == *id));
            for n in news {
                let one = asked.entry(n.id.clone()).or_insert_with(|| Asked {
                    news: n.clone(),
                    since: None,
                    word: None,
                    landed: false,
                });
                one.news = n.clone();
                if one.landed || n.until <= now + LAST {
                    continue;
                }
                let Some(under) = handed_to(&n.did) else {
                    one.word = Some(Not::NotAsked(format!("{} is no key to ask under", n.did)));
                    continue;
                };
                // 「[Opus 5.6] The library keeps what is published while NATS is away, and would ask it」
                // 「[Opus 5.6] all at once when NATS is back.」
                let cannot = unheard
                    .clone()
                    .or_else(|| (state != State::Connected).then(|| format!("NATS is {state}")));
                if let Some(why) = cannot {
                    one.since = None;
                    one.word = Some(Not::NotAsked(why));
                    continue;
                }
                one.since.get_or_insert(now);
                asks.push((n.id.clone(), under, n.detail().to_string()));
            }
        }
        for (id, under, says) in asks {
            let reply = format!("{}.{id}", self.inbox);
            if let Err(e) = self
                .client
                .publish_with_reply(under, reply, says.into())
                .await
            {
                if let Some(one) = self
                    .asked
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .get_mut(&id)
                {
                    one.since = None;
                    one.word = Some(Not::NotAsked(e.to_string()));
                }
                failed.push(format!("{id}: {e}"));
            }
        }
        failed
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

    /// 「[Opus 5.6] Each release that is not with its session, and why.」
    pub fn not(&self, now: u64) -> Vec<(News, Not)> {
        self.asked
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .values()
            .filter(|one| !one.landed)
            .filter_map(|one| {
                let silent = one.since.is_some_and(|since| now >= since + NO_WORD);
                let word = if silent {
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
            "landed",
            "",
        ] {
            assert_eq!(
                word_of("l1", &message(None, none)),
                Some(Not::AnsweredNo(none.into())),
                "{none}"
            );
        }
    }

    #[test]
    fn it_is_not_asked_where_the_stream_answers() {
        let under = handed_to("did:key:z6MkA").unwrap_or_default();
        assert_eq!(under, "handed.z6MkA");
        assert_eq!(handed_to("Maria"), None, "a name is not a key");
    }
}
