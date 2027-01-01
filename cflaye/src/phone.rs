// "it arrives to me on my phone / via laye / as a live activity / and i answer from my phone"
// "yes, because I should be running on my laye, me being myself as my own operator with my own agents."

//! 「[Opus 5.6] A session's question on its person's phone, kept there by this laye itself (laye-rns), over fetch and」
//! 「[Opus 5.6] out of its Durable Object.」
//!
//! 「[Opus 5.6] What was pressed is asked after as the session asks what became of its question, so a question nobody」
//! 「[Opus 5.6] waits on wakes nothing. An alarm takes the step that was missed.」

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use laye_rns::speaks::{Pressed, SPEAKS, Speaks};
use laye_rns::{HELD, ON_THE_PHONE, Phone, Service, Then, under};
use laye_said::Store;
use laye_said::collected::Collections;
use sacred_error::Error;
use worker::{AbortSignal, Env, Fetch, Headers, Method, Request, RequestInit, State, console_error};

use crate::kept::{InStorage, Kept};

/// 「[Opus 5.6] Where Remote Notification Service answers, as an origin, and the person's phone by its name there.」
/// 「[Opus 5.6] Unset, this laye puts nothing on a phone.」
pub const RNS: &str = "RNS";
pub const RNS_PHONE: &str = "RNS_PHONE";

/// 「[Opus 5.6] How long a question on the phone stands with nobody asking after it, before it is looked at anyway.」
const NOBODY_ASKS_FOR: Duration = Duration::from_secs(15 * 60);

/// 「[Opus 5.6] A step takes no longer than the service holds one call. One that never came back is not waited for.」
const A_STEP_AT_MOST: f64 = 60_000.0;

pub enum Stand {
    /// 「[Opus 5.6] A step of it is being taken since, in ms. again: it changed meanwhile.」
    Busy { since: f64, again: bool },
    /// 「[Opus 5.6] It is looked at again at, in ms. listens: only what was pressed is asked, which is answered at once.」
    Until { at: f64, listens: bool },
}

pub type Stands = Rc<RefCell<HashMap<String, Stand>>>;

/// 「[Opus 5.6] This laye, as it asks the service.」
#[derive(Clone)]
pub struct Asks {
    state: Rc<State>,
    stands: Stands,
    did: Rc<str>,
    key: Rc<laye_me::Keypair>,
    origin: Rc<str>,
    phone: Rc<str>,
    person: Rc<str>,
    /// 「[Fable 5.2] This laye's own address, where the service tells it of a press. Empty where it has no name of its own.」
    at: Rc<str>,
}

impl Service for Asks {
    fn origin(&self) -> &str {
        &self.origin
    }

    fn phone(&self) -> &str {
        &self.phone
    }

    fn person(&self) -> String {
        self.person.to_string()
    }

    async fn post(&self, path: &str, body: Vec<u8>) -> Result<(u16, Vec<u8>), String> {
        let now = self.now();
        let signed = laye_said::jwt::sign(
            &self.key,
            &laye_said::jwt::Claims {
                iss: self.did.to_string(),
                sub: self.did.to_string(),
                aud: vec![self.origin.to_string()],
                exp: now + 60,
                iat: now,
                jti: laye_said::jwt::fresh_jti(),
                label: "laye".into(),
                ..Default::default()
            },
        )
        .map_err(|e| format!("this laye's signature was not made: {e}"))?;
        let not = |e: worker::Error| e.to_string();
        let headers = Headers::new();
        headers.set("Content-Type", "application/proto").map_err(not)?;
        headers.set("Connect-Protocol-Version", "1").map_err(not)?;
        headers.set("Authorization", &format!("Signed {signed}")).map_err(not)?;
        let mut init = RequestInit::new();
        init.with_method(Method::Post)
            .with_headers(headers)
            .with_body(Some(js_sys::Uint8Array::from(body.as_slice()).into()));
        let asked = Request::new_with_init(&format!("{}{path}", self.origin), &init).map_err(not)?;
        let held = u32::try_from(HELD.as_millis()).unwrap_or(u32::MAX);
        let signal = AbortSignal::from(web_sys::AbortSignal::timeout_with_u32(held));
        let mut answered = Fetch::Request(asked).send_with_signal(&signal).await.map_err(not)?;
        let body = answered.bytes().await.map_err(not)?;
        Ok((answered.status_code(), body))
    }

    fn now(&self) -> u64 {
        (js_sys::Date::now() / 1000.0) as u64
    }

    // "stop writing loglines for banale things"
    fn says(&self, _: &str) {}

    fn reported(&self, failure: &Error) {
        match serde_json::to_string(failure) {
            Ok(whole) => console_error!("{whole}"),
            Err(why) => console_error!("{}: {} (the Error did not write: {why})", failure.title(), failure.why()),
        }
    }

    async fn changed(&self) {
        let kept = self.kept();
        crate::tell_watchers(&self.state, &Collections { kept: &kept, laye: &self.did }).await;
    }
}

impl Asks {
    /// 「[Opus 5.6] None where no service is named to this laye.」
    pub fn of(state: &Rc<State>, env: &Env, stands: &Stands, own: crate::Own) -> Option<Self> {
        let said = |name: &str| env.var(name).ok().map(|v| v.to_string()).filter(|v| !v.is_empty());
        Some(Self {
            state: state.clone(),
            stands: stands.clone(),
            did: own.did.into(),
            key: Rc::new(own.keypair),
            origin: said(RNS)?.into(),
            phone: said(RNS_PHONE)?.into(),
            person: said(crate::OPERATOR).unwrap_or_default().into(),
            at: said(crate::OWN_NAME).map(|name| format!("https://{name}")).unwrap_or_default().into(),
        })
    }

    fn kept(&self) -> Kept<InStorage> {
        Kept(InStorage(self.state.storage()))
    }

    fn row(&self, id: &str) -> String {
        format!("{}{id}", under(&self.did))
    }

    /// 「[Opus 5.6] One step of the question kept at `key`. None where one is being taken already, which looks again.」
    async fn step(&self, key: &str) -> Option<Then> {
        let now = js_sys::Date::now();
        {
            let mut stands = self.stands.borrow_mut();
            if let Some(Stand::Busy { since, again }) = stands.get_mut(key)
                && now - *since < A_STEP_AT_MOST
            {
                *again = true;
                return None;
            }
            stands.insert(key.into(), Stand::Busy { since: now, again: false });
        }
        let kept = self.kept();
        let then = Phone { kept: &kept, laye: &self.did, service: self }.step(key).await;
        let now = js_sys::Date::now();
        let mut stands = self.stands.borrow_mut();
        let was = stands.remove(key);
        let after = |wait: Duration, listens| Stand::Until { at: now + wait.as_millis() as f64, listens };
        match then {
            Then::Over => {}
            _ if matches!(was, Some(Stand::Busy { again: true, .. })) => return Some(Then::AtOnce),
            Then::AtOnce => {}
            Then::Listen(wait) => drop(stands.insert(key.into(), after(wait, true))),
            Then::After(wait) => drop(stands.insert(key.into(), after(wait, false))),
        }
        Some(then)
    }

    /// 「[Opus 5.6] Its steps, until it waits for something: then this laye wakes for it, if nobody asks before.」
    async fn stands(self, key: String) {
        let wakes_in = loop {
            match self.step(&key).await {
                None | Some(Then::Over) => return,
                Some(Then::AtOnce) => {}
                Some(Then::Listen(_)) => break NOBODY_ASKS_FOR,
                Some(Then::After(wait)) => break wait,
            }
        };
        let at = js_sys::Date::now() as u64 + wakes_in.as_millis() as u64;
        if let Err(why) = InStorage(self.state.storage()).wakes_by(at).await {
            console_error!("this laye was not asked to wake for {key}: {why}");
        }
    }

    /// 「[Opus 5.6] Beside whoever asked: nobody waits for the service.」
    fn beside(&self, key: String) {
        self.state.wait_until(self.clone().stands(key));
    }

    /// 「[Opus 5.6] The question `id` was asked, answered in its terminal, or refused after its answer.」
    pub fn changed_at(&self, id: &str) {
        self.beside(self.row(id));
        self.beside(self.row(&format!("{id}-became")));
    }

    /// 「[Opus 5.6] The session asks what became of its question: what was pressed is read before it is answered.」
    pub async fn asked_after(&self, id: &str) {
        let key = self.row(id);
        let now = js_sys::Date::now();
        let listens = match self.stands.borrow().get(&key) {
            Some(Stand::Busy { .. }) => return,
            Some(Stand::Until { at, .. }) if now < *at => return,
            Some(Stand::Until { listens, .. }) => *listens,
            None => false,
        };
        if !listens || self.step(&key).await == Some(Then::AtOnce) {
            self.beside(key);
        }
    }

    /// 「[Opus 5.6] This laye woke: each question whose time it is.」
    pub async fn wakes(&self) -> Result<(), String> {
        let now = js_sys::Date::now();
        for (key, _) in self.kept().under(ON_THE_PHONE).await? {
            let waits = matches!(
                self.stands.borrow().get(&key),
                Some(Stand::Until { at, listens: false }) if now + 1000.0 < *at
            );
            if !waits {
                self.beside(key);
            }
        }
        Ok(())
    }

    // "laye should be your own, C."
    // "it is this thing i need to go through about how most of what I have built is with this awful polling cancer built into everything."
    /// 「[Fable 5.2] What this laye's agents want to say to each other is brought to their person's phone by this laye:」
    /// 「[Fable 5.2] as what waits changed, and as its time came. One look at a time; what changed meanwhile is looked at」
    /// 「[Fable 5.2] after it. Then this laye sleeps, until something changes, its time comes, or the service tells of a press.」
    pub async fn speaks(&self) {
        {
            let now = js_sys::Date::now();
            let mut stands = self.stands.borrow_mut();
            if let Some(Stand::Busy { since, again }) = stands.get_mut(SPEAKS)
                && now - *since < A_STEP_AT_MOST
            {
                *again = true;
                return;
            }
            stands.insert(SPEAKS.into(), Stand::Busy { since: now, again: false });
        }
        loop {
            match self.looks().await {
                Ok(Some(at)) => {
                    if let Err(why) = InStorage(self.state.storage()).wakes_by(at.saturating_mul(1000)).await {
                        self.reported(&crate::said::made(500, "this laye was not asked to wake for what its agents want to say", why));
                    }
                }
                Ok(None) => {}
                Err(why) => {
                    self.reported(&crate::said::made(503, "what agents want to say to each other was not brought to the phone", why));
                }
            }
            let mut stands = self.stands.borrow_mut();
            if !matches!(stands.get(SPEAKS), Some(Stand::Busy { again: true, .. })) {
                stands.remove(SPEAKS);
                return;
            }
            stands.insert(SPEAKS.into(), Stand::Busy { since: js_sys::Date::now(), again: false });
        }
    }

    async fn looks(&self) -> Result<Option<u64>, String> {
        if self.at.is_empty() {
            return Err(format!("this laye has no name of its own ({}) for the service to tell it of a press at", crate::OWN_NAME));
        }
        let kept = self.kept();
        Speaks { kept: &kept, laye: &self.did, service: self, at: &self.at }.looks().await
    }

    /// 「[Fable 5.2] Beside whoever changed what waits: nobody waits for the service.」
    pub fn speaks_beside(&self) {
        let this = self.clone();
        self.state.wait_until(async move { this.speaks().await });
    }

    /// 「[Fable 5.2] The service told of a press, by the word this laye gave it (laye-rns speaks.rs).」
    pub async fn pressed(&self, word: &str, agent: &str) -> Result<Pressed, (u16, Box<Error>)> {
        let kept = self.kept();
        Speaks { kept: &kept, laye: &self.did, service: self, at: &self.at }.pressed(word, agent).await
    }

    pub fn phone<'a>(&'a self, kept: &'a Kept<InStorage>) -> Phone<'a, Kept<InStorage>, Self> {
        Phone { kept, laye: &self.did, service: self }
    }
}
