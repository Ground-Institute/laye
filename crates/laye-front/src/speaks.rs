// "Two agents of the same person: agent A and agent B."
// "The live activity starts on the phone. It says A wants to speak to B, and the message."
// "If the live activity is not on the phone, it comes up again."
// "It cannot be delayed here. It releases itself in 8 hours anyway."
// "The live activity notifies a second time."
// "It releases by itself. Everything A said reaches agent B."

//! 「[Opus 5.6] An agent that wants to speak to another of the same person, on their phone through Remote」
//! 「[Opus 5.6] Notification Service's A2A2HService. When it stands there, what is pressed on it does, and when it」
//! 「[Opus 5.6] goes, is decided here.」

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;
use std::time::Duration;

use laye_said::governance::say;
use sacred_error::Error;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::asks_the_phone::Rns;
use crate::collected::{Act, By, Collected, Collections, Said, secs};
use crate::etcd::{Etcd, Op, Stays};
use crate::kept_at_c::{self, THE_ISLAND};
use crate::rns::{gone, reason, reported, structed, v1, word};
use crate::{Inner, island, made, now};

const A2A2H_SERVICE: &str = "/rns.v1.A2A2HService/";

/// 「[Opus 5.6] `/island/speaks/<laye>/<agent>`: what of the agent stands on the phone.」
pub const SPEAKS: &str = "/island/speaks/";

const BEFORE_IT_GOES: u64 = 15 * 60;

const ON_THE_PHONE_AT_MOST: u64 = 5 * 60 * 60;

const LISTENS_EVERY: Duration = Duration::from_secs(2);
const LISTENS_LATER_EVERY: Duration = Duration::from_secs(10);
const JUST_ALERTED: u64 = 10 * 60;
const LOOKS_AT_LEAST_EVERY: Duration = Duration::from_secs(60);

/// 「[Opus 5.6] Before the id of a collection C keeps: this laye may keep one of the same two agents.」
const AT_C: &str = "c/";

const SEND_NOW: &str = "send now";
const DELAY: &str = "delay";
const CANCEL: &str = "cancel";
const DELAYS: [(&str, u64); 4] = [
    ("30m", 30 * 60),
    ("2h", 2 * 60 * 60),
    ("8h", 8 * 60 * 60),
    ("1d", 24 * 60 * 60),
];

/// 「[Opus 5.6] Of the 4096 bytes Apple takes.」
const MESSAGE_AT_MOST: usize = 2000;
const ALERT_AT_MOST: usize = 160;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct OnThePhone {
    agent: String,
    start: String,
    alerted: u64,
    collection: String,
    shows: String,
    /// 「[Opus 5.6] The messages the person was alerted of.」
    seen: BTreeSet<String>,
    /// 「[Opus 5.6] By collection, the time of going that was alerted 15 minutes before.」
    warned: BTreeMap<String, u64>,
    put_off: BTreeMap<String, PutOff>,
    /// 「[Opus 5.6] The number of the last press done.」
    pressed: i64,
    refused: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct PutOff {
    until: u64,
    messages: BTreeSet<String>,
}

/// 「[Opus 5.6] What one agent said to one other, and waits.」
#[derive(Clone, Debug, Default, PartialEq)]
struct Waits {
    collection: String,
    to: String,
    to_did: String,
    messages: Vec<(String, String)>,
    /// 「[Opus 5.6] 0 where it does not go by itself.」
    goes: u64,
    held_until: u64,
}

#[derive(Clone, Debug, PartialEq)]
enum Does {
    Alert(Waits),
    Feed(Waits),
    End,
    Rest,
    Forget,
}

fn is_said(s: &Said) -> bool {
    !s.quiet && !s.approval() && s.missed.is_empty()
}

impl Waits {
    fn of(c: &Collected) -> Option<Self> {
        let messages: Vec<(String, String)> = c
            .waiting
            .iter()
            .filter(|s| is_said(s))
            .map(|s| (s.id.clone(), s.says.trim().to_string()))
            .collect();
        (!messages.is_empty()).then(|| Self {
            collection: c.id.clone(),
            to: c.to.clone(),
            to_did: c.did.clone(),
            messages,
            goes: c.goes_at(),
            held_until: secs(&c.held_until),
        })
    }

    fn ids(&self) -> BTreeSet<String> {
        self.messages.iter().map(|(id, _)| id.clone()).collect()
    }

    fn goes_soon(&self, now: u64) -> bool {
        self.goes > now && self.goes <= now + BEFORE_IT_GOES
    }

    fn may_be_delayed(&self, now: u64) -> bool {
        self.goes <= now + BEFORE_IT_GOES
    }

    /// 「[Opus 5.6] The newest, and before it every one that still fits.」
    fn says(&self) -> String {
        let mut says = String::new();
        for (_, message) in self.messages.iter().rev() {
            if says.is_empty() {
                says = fits(message, MESSAGE_AT_MOST);
            } else if message.len() + says.len() + 2 <= MESSAGE_AT_MOST {
                says = format!("{message}\n\n{says}");
            } else {
                break;
            }
        }
        says
    }

    fn newest(&self) -> &str {
        self.messages.last().map_or("", |(_, says)| says)
    }
}

fn fits(message: &str, at_most: usize) -> String {
    if message.len() <= at_most {
        return message.to_string();
    }
    let mut cut = String::new();
    for c in message.chars() {
        if cut.len() + c.len_utf8() > at_most {
            break;
        }
        cut.push(c);
    }
    format!("{cut}…")
}

impl OnThePhone {
    fn stands(&self, now: u64) -> bool {
        !self.start.is_empty() && now < self.alerted + ON_THE_PHONE_AT_MOST
    }

    /// 「[Opus 5.6] What went is no longer remembered: come back, it is alerted again.」
    fn remembers(&mut self, waits: &[Waits], now: u64) {
        let ids: BTreeSet<String> = waits.iter().flat_map(Waits::ids).collect();
        self.seen.retain(|id| ids.contains(id));
        let still = |collection: &String| waits.iter().any(|w| w.collection == *collection);
        self.warned.retain(|collection, _| still(collection));
        self.put_off.retain(|collection, _| still(collection));
        for w in waits {
            if w.held_until <= now + BEFORE_IT_GOES {
                self.put_off.remove(&w.collection);
            } else if self
                .put_off
                .get(&w.collection)
                .is_none_or(|p| p.until != w.held_until)
            {
                self.put_off.insert(
                    w.collection.clone(),
                    PutOff {
                        until: w.held_until,
                        messages: w.ids(),
                    },
                );
            }
        }
    }

    fn is_put_off(&self, w: &Waits) -> bool {
        self.put_off
            .get(&w.collection)
            .is_some_and(|p| w.ids().is_subset(&p.messages))
    }

    fn alerted_of(&mut self, w: &Waits, start: String, now: u64) {
        self.start = start;
        self.alerted = now;
        self.collection.clone_from(&w.collection);
        self.shows = shown(&self.agent, w, now).to_string();
        self.seen.extend(w.ids());
        if w.goes_soon(now) {
            self.warned.insert(w.collection.clone(), w.goes);
        }
    }
}

fn next(row: &OnThePhone, waits: &[Waits], now: u64) -> Does {
    let on_show: Vec<&Waits> = waits.iter().filter(|w| !row.is_put_off(w)).collect();
    if let Some(w) = on_show
        .iter()
        .filter(|w| w.goes_soon(now) && row.warned.get(&w.collection) != Some(&w.goes))
        .min_by_key(|w| w.goes)
    {
        return Does::Alert((*w).clone());
    }
    if let Some(w) = on_show.iter().find(|w| !w.ids().is_subset(&row.seen)) {
        return Does::Alert((*w).clone());
    }
    if !row.stands(now) {
        return if waits.is_empty() {
            Does::Forget
        } else {
            Does::Rest
        };
    }
    if let Some(w) = on_show.iter().find(|w| w.collection == row.collection) {
        return if shown(&row.agent, w, now).to_string() == row.shows {
            Does::Rest
        } else {
            Does::Feed((*w).clone())
        };
    }
    on_show
        .iter()
        .min_by_key(|w| if w.goes == 0 { u64::MAX } else { w.goes })
        .map_or(Does::End, |w| Does::Alert((*w).clone()))
}

fn rests(rows: &[OnThePhone], waits: &[Waits], now: u64) -> Duration {
    let mut rests = LOOKS_AT_LEAST_EVERY;
    for w in waits.iter().filter(|w| w.goes > now + BEFORE_IT_GOES) {
        rests = rests.min(Duration::from_secs(w.goes - BEFORE_IT_GOES - now));
    }
    for row in rows.iter().filter(|row| row.stands(now)) {
        rests = rests.min(if now < row.alerted + JUST_ALERTED {
            LISTENS_EVERY
        } else {
            LISTENS_LATER_EVERY
        });
    }
    rests
}

fn shown(agent: &str, w: &Waits, now: u64) -> Value {
    let mut options = vec![json!({ "label": SEND_NOW, "means": "yes" })];
    if w.may_be_delayed(now) {
        let times: Vec<Value> = DELAYS
            .iter()
            .map(|(label, _)| json!({ "label": label }))
            .collect();
        options.push(json!({ "label": DELAY, "mark": "later", "options": times }));
    }
    options.push(json!({ "label": CANCEL, "means": "no" }));
    let last = w.messages.last().map_or("", |(id, _)| id);
    json!({
        "version": "1.0",
        "createSurface": {
            "surfaceId": format!("a2a2h/{agent}"),
            "catalogId": crate::rns::CATALOG,
            "components": [
                { "id": "root", "component": "Pill", "child": "waits", "title": { "@path": "/title" } },
                {
                    "id": "waits",
                    "component": "Approval",
                    "checks": [],
                    "value": { "@path": "/stands" },
                    "title": { "@path": "/title" },
                    "says": "",
                    "options": options,
                    "action": { "event": { "name": "decided", "context": {
                        "stands": { "@path": "/stands" },
                        "to": w.to_did,
                        "collection": w.collection,
                        "last": last,
                    } } },
                },
            ],
            "dataModel": { "title": w.says() },
            "metadata": { "due": w.goes },
        },
    })
}

/// 「[Opus 5.6] A press: on what, up to which message, and what was pressed.」
#[derive(Debug, PartialEq)]
struct Press {
    to: String,
    collection: String,
    last: String,
    option: String,
}

fn press_of(action: &Value, option: &str) -> Option<Press> {
    let context = action.pointer("/action/context")?;
    let field = |name: &str| context.get(name)?.as_str().map(str::to_string);
    Some(Press {
        to: field("to")?,
        collection: field("collection")?,
        last: field("last")?,
        option: option.to_string(),
    })
}

/// 「[Opus 5.6] A message that came after what was pressed on is not part of the press.」
fn acts(press: &Press, waits: &[Waits], now: u64) -> Vec<Act> {
    let Some(w) = waits.iter().find(|w| w.collection == press.collection) else {
        return Vec::new();
    };
    let Some(at) = w.messages.iter().position(|(id, _)| *id == press.last) else {
        return Vec::new();
    };
    let ids: Vec<String> = w
        .messages
        .iter()
        .take(at + 1)
        .map(|(id, _)| id.clone())
        .collect();
    match press.option.as_str() {
        SEND_NOW => vec![Act::Release {
            ids,
            says: None,
            into: None,
        }],
        CANCEL => ids
            .into_iter()
            .map(|id| Act::Cancel { id: Some(id) })
            .collect(),
        // 「[Opus 5.6] The time picked is how long until it comes back. Then its 15 minutes, and it goes.」
        time => DELAYS
            .iter()
            .find(|(label, _)| *label == time)
            .map(|(_, wait)| Act::Hold {
                until: now + wait + BEFORE_IT_GOES,
            })
            .into_iter()
            .collect(),
    }
}

/// 「[Opus 5.6] By agent, whose it is. None is an agent no person here said yes to.」
type Persons = HashMap<String, Option<String>>;

/// 「[Opus 5.6] Everything that waits on an agent's word to another is looked at in one go: as it comes, as it is」
/// 「[Opus 5.6] about to go, and for a press while it stands on the phone.」
pub(crate) async fn keeps_the_phone(inner: Arc<Inner>) {
    let (Some(rns), Some(keys)) = (&inner.rns, &inner.passkeys) else {
        return;
    };
    let etcd = &keys.etcd;
    let held = Collections {
        kept: etcd,
        laye: &inner.did,
    };
    let mut changed = inner.collected_changed.subscribe();
    let mut persons = Persons::new();
    if inner.c.is_some() {
        inner.kept_at_c.is_heard().await;
    }
    loop {
        changed.mark_unchanged();
        let rests = match looks(&inner, rns, etcd, &held, &mut persons).await {
            Ok(rests) => rests,
            Err(why) => {
                reported(&made(
                    503,
                    "what agents want to say to each other was not brought to the phone".into(),
                    why,
                ));
                LOOKS_AT_LEAST_EVERY
            }
        };
        if tokio::time::timeout(rests, changed.changed()).await.is_ok() {
            persons.clear();
        }
    }
}

async fn looks(
    inner: &Inner,
    rns: &Rns,
    etcd: &Etcd,
    held: &Collections<'_, Etcd>,
    persons: &mut Persons,
) -> Result<Duration, String> {
    let under = format!("{SPEAKS}{}/", inner.did);
    let mut rows: BTreeMap<String, OnThePhone> = BTreeMap::new();
    for (key, kv) in etcd.under(&under).await? {
        let row: OnThePhone =
            serde_json::from_slice(&kv.value).map_err(|e| format!("{key}: {e}"))?;
        rows.insert(row.agent.clone(), row);
    }
    let mut speaking: BTreeMap<String, Vec<Waits>> = BTreeMap::new();
    let mut all = held.all().await?;
    all.extend(inner.kept_at_c.all().into_iter().map(|c| Collected {
        id: format!("{AT_C}{}", c.id),
        ..c
    }));
    for c in all {
        if let Some(w) = Waits::of(&c)
            && of_one_person(held, &c, persons).await
        {
            speaking.entry(c.from.clone()).or_default().push(w);
        }
    }
    let agents: BTreeSet<String> = rows.keys().chain(speaking.keys()).cloned().collect();
    let mut after = Vec::new();
    for agent in agents {
        let mut row = rows.remove(&agent).unwrap_or_else(|| OnThePhone {
            agent: agent.clone(),
            pressed: i64::try_from(now())
                .unwrap_or(i64::MAX)
                .saturating_mul(1000),
            ..OnThePhone::default()
        });
        let was = row.clone();
        let waits = speaking.get(&agent).map_or(&[][..], Vec::as_slice);
        let key = format!("{under}{agent}");
        if row.stands(now()) && pressed(inner, rns, etcd, held, &mut row, waits).await {
            keep(etcd, &key, &row).await?;
            return Ok(Duration::ZERO);
        }
        row.remembers(waits, now());
        let does = next(&row, waits, now());
        brought(inner, rns, &mut row, does).await;
        if next(&row, waits, now()) == Does::Forget {
            etcd.txn(&[], vec![Op::Delete(key)]).await?;
            continue;
        }
        if row != was {
            keep(etcd, &key, &row).await?;
        }
        after.push(row);
    }
    let waits: Vec<Waits> = speaking.into_values().flatten().collect();
    Ok(rests(&after, &waits, now()))
}

async fn keep(etcd: &Etcd, key: &str, row: &OnThePhone) -> Result<(), String> {
    let value = serde_json::to_vec(row).map_err(|e| e.to_string())?;
    let stays = Stays::For(7 * laye_said::A_DAY);
    etcd.txn(&[], vec![Op::Put(key.into(), value, stays)])
        .await?;
    Ok(())
}

async fn of_one_person(held: &Collections<'_, Etcd>, c: &Collected, persons: &mut Persons) -> bool {
    let mut first = false;
    for did in [&c.from_did, &c.did] {
        if !persons.contains_key(did) {
            first = true;
            let person = held.person_of_agent(did).await;
            if let Err(why) = &person {
                eprintln!("laye-front: whose {did} is, for what it says to be on a phone: {why}");
            }
            persons.insert(did.clone(), person.ok());
        }
    }
    let whose = |did: &String| persons.get(did).and_then(Option::as_ref);
    let named = !c.from.is_empty() && !c.from.starts_with("did:");
    let one = named && whose(&c.from_did).is_some() && whose(&c.from_did) == whose(&c.did);
    if first && !one {
        eprintln!(
            "laye-front: what {:?} ({}) says to {} is not put on a phone by itself: {:?} and {:?}",
            c.from,
            c.from_did,
            c.to,
            whose(&c.from_did),
            whose(&c.did)
        );
    }
    one
}

/// 「[Opus 5.6] For laye's own island, which would show them a second time.」
pub(crate) async fn without_what_agents_say(held: &Collections<'_, Etcd>, all: &mut [Collected]) {
    let mut persons = Persons::new();
    for c in all {
        if c.waiting.iter().any(is_said) && of_one_person(held, c, &mut persons).await {
            c.waiting.retain(|s| !is_said(s));
        }
    }
}

async fn brought(inner: &Inner, rns: &Rns, row: &mut OnThePhone, does: Does) {
    let agent = row.agent.clone();
    let did = match &does {
        Does::Rest | Does::Forget => return,
        Does::Alert(w) => rns.speaks(inner, &agent, w).await.map(|start| {
            row.alerted_of(w, start, now());
            format!("alerted that it wants to speak to {}", w.to)
        }),
        Does::Feed(w) => rns.fed(inner, &agent, w).await.map(|()| {
            row.shows = shown(&agent, w, now()).to_string();
            format!("was fed what it wants to say to {}", w.to)
        }),
        Does::End => rns.off(inner, &agent).await.map(|()| {
            row.start.clear();
            "has nothing left to say, and is off the phone".into()
        }),
    };
    match did {
        Ok(what) => {
            eprintln!("laye-front: {agent} on the phone: {what}");
            row.refused.clear();
        }
        Err(refused) => {
            if gone(&refused) {
                row.start.clear();
                return;
            }
            // 「[Opus 5.6] Apple took it, and the phone did not say it has it: alerting again would be a second alert.」
            if let (Does::Alert(w), "REASON_PHONE_SILENT") = (&does, reason(&refused)) {
                row.alerted_of(w, "not said by the phone".into(), now());
            }
            if reason(&refused) != row.refused {
                reported(&refused);
                row.refused = reason(&refused).into();
            }
        }
    }
}

/// 「[Opus 5.6] Whether anything was pressed, and done.」
async fn pressed(
    inner: &Inner,
    rns: &Rns,
    etcd: &Etcd,
    held: &Collections<'_, Etcd>,
    row: &mut OnThePhone,
    waits: &[Waits],
) -> bool {
    let presses = match rns.presses(inner, &row.agent, row.pressed).await {
        Ok(presses) => presses,
        Err(refused) => {
            if gone(&refused) {
                row.start.clear();
            } else if reason(&refused) != row.refused {
                reported(&refused);
                row.refused = reason(&refused).into();
            }
            return false;
        }
    };
    let any = !presses.is_empty();
    let route = inner.roots.all().into_iter().next().unwrap_or_default();
    for one in presses {
        row.pressed = one.number;
        // 「[Opus 5.6] The island draws what was pressed until it is fed: it is fed again where it still waits.」
        row.shows.clear();
        let action = one
            .action
            .as_ref()
            .map(crate::rns::json_of_struct)
            .unwrap_or_default();
        let Some(press) = press_of(&action, &one.option) else {
            reported(&made(
                502,
                format!(
                    "a press on what {} wants to say was not understood",
                    row.agent
                ),
                action.to_string(),
            ));
            continue;
        };
        let does = acts(&press, waits, now());
        if does.is_empty() {
            eprintln!(
                "laye-front: {} was pressed on what {} wanted to say, and it waits no more",
                press.option, row.agent
            );
        }
        for act in does {
            let done = if let Some(collection) = press.collection.strip_prefix(AT_C) {
                kept_at_c::act(inner, &press.to, collection, &act).await
            } else {
                let by = By::pressed(&route, true, THE_ISLAND);
                held.act(&press.to, Some(&press.collection), &act, by, now())
                    .await
                    .map(|_| ())
            };
            match done {
                Ok(()) => eprintln!(
                    "laye-front: {} was pressed on what {} wants to say, and is done",
                    press.option, row.agent
                ),
                Err(failure) => reported(&failure.pass(format!(
                    "{:?}, pressed on the island, was not done to what {} wants to say",
                    press.option, row.agent
                ))),
            }
        }
    }
    if any {
        crate::carry(inner, etcd).await;
        crate::shown_now(inner, held).await;
    }
    any
}

impl Rns {
    async fn speaks(&self, inner: &Inner, agent: &str, w: &Waits) -> Result<String, Error> {
        let asked = speaking(&self.phone, agent, w, now());
        let said: v1::A2a2hServiceStartResponse = self
            .call_of(
                inner,
                A2A2H_SERVICE,
                "Start",
                &asked,
                &format!(
                    "that {agent} wants to speak to {} was not put on the phone",
                    w.to
                ),
            )
            .await?;
        Ok(said.start)
    }

    async fn fed(&self, inner: &Inner, agent: &str, w: &Waits) -> Result<(), Error> {
        let asked = v1::A2a2hServiceFeedRequest {
            activity: agent.into(),
            a2ui: vec![structed(&shown(agent, w, now()))],
            title: String::new(),
            body: String::new(),
        };
        let _: v1::A2a2hServiceFeedResponse = self
            .call_of(
                inner,
                A2A2H_SERVICE,
                "Feed",
                &asked,
                &format!(
                    "what {agent} wants to say to {} was not brought up to date",
                    w.to
                ),
            )
            .await?;
        Ok(())
    }

    async fn presses(
        &self,
        inner: &Inner,
        agent: &str,
        after: i64,
    ) -> Result<Vec<v1::Pressed>, Error> {
        let asked = v1::A2a2hServiceAnswerRequest {
            activity: agent.into(),
            after,
        };
        let said: v1::A2a2hServiceAnswerResponse = self
            .call_of(
                inner,
                A2A2H_SERVICE,
                "Answer",
                &asked,
                &format!("what was pressed on what {agent} wants to say was not read"),
            )
            .await?;
        Ok(said.presses)
    }

    async fn off(&self, inner: &Inner, agent: &str) -> Result<(), Error> {
        let asked = v1::A2a2hServiceEndRequest {
            activity: agent.into(),
        };
        let _: v1::A2a2hServiceEndResponse = self
            .call_of(
                inner,
                A2A2H_SERVICE,
                "End",
                &asked,
                &format!("what {agent} wanted to say was not taken off the phone"),
            )
            .await?;
        Ok(())
    }
}

fn speaking(phone: &str, agent: &str, w: &Waits, now: u64) -> v1::A2a2hServiceStartRequest {
    let alert = if w.goes_soon(now) {
        "speaks-soon"
    } else {
        "wants-to-speak"
    };
    v1::A2a2hServiceStartRequest {
        activity: agent.into(),
        to: w.to.clone(),
        phone: phone.into(),
        word: word(agent),
        title: say(alert, &[("agent", agent), ("to", &w.to)]),
        body: island::line(w.newest(), ALERT_AT_MOST),
        a2ui: vec![structed(&shown(agent, w, now))],
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]
mod tests {
    use super::*;

    const NOW: u64 = 1_798_380_000;
    const EIGHT_HOURS: u64 = 8 * 60 * 60;

    fn waits(ids: &[&str], goes: u64) -> Waits {
        Waits {
            collection: "c1".into(),
            to: "Keeper".into(),
            to_did: "did:key:z6MkKeeper".into(),
            messages: ids
                .iter()
                .map(|&id| (id.into(), format!("message {id}")))
                .collect(),
            goes,
            held_until: 0,
        }
    }

    fn row() -> OnThePhone {
        OnThePhone {
            agent: "Weft".into(),
            ..OnThePhone::default()
        }
    }

    fn labels(shown: &Value) -> Vec<&str> {
        shown["createSurface"]["components"][1]["options"]
            .as_array()
            .unwrap()
            .iter()
            .map(|o| o["label"].as_str().unwrap())
            .collect()
    }

    fn alerted(row: &mut OnThePhone, w: &Waits, now: u64) {
        row.remembers(std::slice::from_ref(w), now);
        assert_eq!(
            next(row, std::slice::from_ref(w), now),
            Does::Alert(w.clone())
        );
        row.alerted_of(w, "s".into(), now);
        assert_eq!(next(row, std::slice::from_ref(w), now), Does::Rest);
    }

    #[test]
    fn a_message_alerts_and_cannot_be_delayed_the_first_time() {
        let w = waits(&["1"], NOW + EIGHT_HOURS);
        alerted(&mut row(), &w, NOW);
        assert_eq!(labels(&shown("Weft", &w, NOW)), [SEND_NOW, CANCEL]);
        let asked = speaking("iphone", "Weft", &w, NOW);
        assert_eq!(
            (asked.activity.as_str(), asked.to.as_str()),
            ("Weft", "Keeper")
        );
        assert_eq!(asked.title, "Weft wants to speak to Keeper");
        assert_eq!(asked.body, "message 1");
    }

    #[test]
    fn another_message_comes_up_again() {
        let mut row = row();
        alerted(&mut row, &waits(&["1"], NOW + EIGHT_HOURS), NOW);
        let both = waits(&["1", "2"], NOW + EIGHT_HOURS);
        alerted(&mut row, &both, NOW + 60);
        assert_eq!(both.says(), "message 1\n\nmessage 2");
    }

    #[test]
    fn fifteen_minutes_before_it_goes_it_alerts_once_more_and_may_be_delayed() {
        let (mut row, w) = (row(), waits(&["1"], NOW + EIGHT_HOURS));
        alerted(&mut row, &w, NOW);
        let before = w.goes - BEFORE_IT_GOES;
        assert_eq!(next(&row, std::slice::from_ref(&w), before - 1), Does::Rest);
        alerted(&mut row, &w, before);
        assert_eq!(
            labels(&shown("Weft", &w, before)),
            [SEND_NOW, DELAY, CANCEL]
        );
        assert_eq!(
            next(&row, std::slice::from_ref(&w), before + 60),
            Does::Rest
        );
    }

    #[test]
    fn a_delayed_message_is_off_the_phone_until_its_time_and_then_has_its_fifteen_minutes() {
        let (mut row, mut w) = (row(), waits(&["1"], NOW + 600));
        alerted(&mut row, &w, NOW);
        let press = Press {
            to: w.to_did.clone(),
            collection: "c1".into(),
            last: "1".into(),
            option: "2h".into(),
        };
        let acted = acts(&press, std::slice::from_ref(&w), NOW);
        let [Act::Hold { until }] = acted.as_slice() else {
            panic!("2h is not a hold");
        };
        let back = NOW + 2 * 60 * 60;
        assert_eq!(*until, back + BEFORE_IT_GOES);
        (w.held_until, w.goes) = (*until, *until);
        row.remembers(std::slice::from_ref(&w), NOW);
        assert_eq!(next(&row, std::slice::from_ref(&w), NOW), Does::End);
        row.start.clear();
        row.remembers(std::slice::from_ref(&w), back - 1);
        assert_eq!(next(&row, std::slice::from_ref(&w), back - 1), Does::Rest);
        alerted(&mut row, &w, back);
        assert_eq!(labels(&shown("Weft", &w, back)), [SEND_NOW, DELAY, CANCEL]);
    }

    #[test]
    fn a_new_message_brings_a_delayed_one_back() {
        let (mut row, mut w) = (row(), waits(&["1"], NOW + 7200));
        w.held_until = NOW + 7200;
        row.remembers(std::slice::from_ref(&w), NOW);
        assert_eq!(next(&row, std::slice::from_ref(&w), NOW), Does::Rest);
        w.messages.push(("2".into(), "message 2".into()));
        alerted(&mut row, &w, NOW + 60);
        row.remembers(std::slice::from_ref(&w), NOW + 120);
        assert_eq!(next(&row, std::slice::from_ref(&w), NOW + 120), Does::Rest);
    }

    #[test]
    fn a_press_is_of_the_messages_it_was_pressed_on() {
        let w = waits(&["1", "2", "3"], NOW + EIGHT_HOURS);
        let surface = shown("Weft", &waits(&["1", "2"], NOW + EIGHT_HOURS), NOW);
        let context = &surface["createSurface"]["components"][1]["action"]["event"]["context"];
        let press = press_of(&json!({ "action": { "context": context } }), SEND_NOW).unwrap();
        let acted = acts(&press, std::slice::from_ref(&w), NOW);
        let [Act::Release { ids, .. }] = acted.as_slice() else {
            panic!("send now is not a release");
        };
        assert_eq!(ids, &["1", "2"]);
        assert!(acts(&press, &[], NOW).is_empty(), "it went already");
    }

    #[test]
    fn with_nothing_left_it_goes_off_the_phone_and_what_waits_beside_it_comes() {
        let (mut row, w) = (row(), waits(&["1"], NOW + EIGHT_HOURS));
        alerted(&mut row, &w, NOW);
        row.remembers(&[], NOW);
        assert_eq!(next(&row, &[], NOW), Does::End);
        let mut other = waits(&["9"], NOW + EIGHT_HOURS);
        other.collection = "c2".into();
        row.seen.insert("9".into());
        assert_eq!(
            next(&row, std::slice::from_ref(&other), NOW),
            Does::Alert(other)
        );
        row.start.clear();
        assert_eq!(next(&row, &[], NOW), Does::Forget);
    }

    #[test]
    fn a_long_message_stays_within_what_apple_takes() {
        let mut w = waits(&["1", "2"], NOW + EIGHT_HOURS);
        w.messages[1].1 = "é".repeat(3000);
        let says = w.says();
        assert!(
            says.len() <= MESSAGE_AT_MOST + 3 && says.ends_with('…'),
            "{}",
            says.len()
        );
        let asked = speaking("iphone", "Weft", &w, NOW);
        assert!(shown("Weft", &w, NOW).to_string().len() + asked.body.len() < 3600);
    }
}
