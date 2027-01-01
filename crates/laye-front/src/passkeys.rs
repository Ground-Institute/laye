//! A person's passkeys, held by laye: made on what admitted them, kept in etcd
//! with it, and a sign-in on one asks that again without QNTX.

// "AND LAYE OWNS IDENTITY"
// "QNTX can be the thing that holds stuff durably"
// "why would it not be able to be many ?"
//
// A passkey is made for one relying party, laye's: the origins that ask for it
// are many, each named in /.well-known/webauthn. The binding that admitted the
// person is kept beside the passkey, so a sign-in re-verifies it here: its
// signature, its signer still trusted, the account still a root or still let
// in. A person's session is laye's signature, made by a passkey and nothing
// else: no key opens one (ADR-060).

use laye_said::{Refusable, Result, broke};
use std::collections::HashMap;
use std::sync::Mutex;

use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64URL;
use laye_me::{Keypair, SignedBinding};
use serde_json::json;

use crate::etcd::{Etcd, Op, Stays};
pub use laye_said::passkeys::{
    Answer, PASSKEYS, Passkey, PasskeysAt, SESSION_COOKIE, SESSION_LIFE, Shown, refused, session_of,
};
use laye_said::passkeys::{
    CEREMONY_LIFE, session_for,
};

/// What a person is shown as: `/people/<person>`.
pub const PEOPLE: &str = "/people/";
/// 「[Opus 5.5] How long the session laye's app is given for its key lasts: the phone's.」
/// "My phone?"
/// "Like a week"
pub const APP_SESSION_LIFE: u64 = 7 * 24 * 3600;
enum Asked {
    /// A passkey made for this person.
    Enrol {
        person: String,
        level: &'static str,
        binding: Option<Box<SignedBinding>>,
        shown: Option<Box<Shown>>,
    },
}

struct Ceremony {
    asked: Asked,
    until: u64,
}

pub struct Passkeys {
    pub etcd: Etcd,
    pub at: PasskeysAt,
    ceremonies: Mutex<HashMap<String, Ceremony>>,
}

/// What the first half proved: who, at which level, by which binding.
pub type FirstHalf = (String, &'static str, Option<SignedBinding>);

impl Passkeys {
    pub fn new(etcd: Etcd, at: PasskeysAt) -> Self {
        Passkeys {
            etcd,
            at,
            ceremonies: Mutex::new(HashMap::new()),
        }
    }

    /// The relying party's /.well-known/webauthn: every origin that may ask
    /// for its passkeys.
    pub fn related(&self) -> serde_json::Value {
        json!({ "origins": self.at.origins })
    }

    fn begin(&self, asked: Asked, now: u64) -> String {
        let challenge = B64URL.encode(rand::random::<[u8; 32]>());
        let mut held = self.ceremonies.lock().unwrap_or_else(|p| p.into_inner());
        held.retain(|_, c| c.until > now);
        held.insert(
            challenge.clone(),
            Ceremony {
                asked,
                until: now + CEREMONY_LIFE,
            },
        );
        challenge
    }

    /// The ceremony a challenge began, once.
    fn finish(&self, challenge: &str, now: u64) -> Option<Asked> {
        self.ceremonies
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(challenge)
            .filter(|c| c.until > now)
            .map(|c| c.asked)
    }

    /// A passkey made for who the first half proved: what the browser is asked.
    pub fn enrol_begin(&self, first: FirstHalf, shown: Option<Shown>, now: u64) -> Answer {
        let (person, level, binding) = first;
        // What the device's passkey sheet calls it: the account and the name,
        // as the person knows them, not the identity laye keys them by.
        let account = shown
            .as_ref()
            .map(|s| s.account.clone())
            .filter(|a| !a.is_empty())
            .unwrap_or_else(|| person.clone());
        let called = shown
            .as_ref()
            .map(|s| s.name.clone())
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| account.clone());
        let challenge = self.begin(
            Asked::Enrol {
                person: person.clone(),
                level,
                binding: binding.map(Box::new),
                shown: shown.map(Box::new),
            },
            now,
        );
        Answer {
            status: 200,
            body: laye_said::made::asked(&self.at, &person, &account, &called, &challenge),
            session: None,
        }
    }

    /// The passkey made, checked, and kept in etcd for the person the
    /// 「[Fable 5.2] ceremony began for. Answered with their session, and the passkey as」
    /// 「[Fable 5.2] kept.」
    pub async fn enrol_finish(
        &self,
        body: &[u8],
        laye: &str,
        key: &Keypair,
        now: u64,
    ) -> (Answer, Option<Passkey>) {
        let body: serde_json::Value = match serde_json::from_slice(body) {
            Ok(b) => b,
            Err(e) => {
                return (
                    refused(400, broke(format!("the response does not read: {e}"))),
                    None,
                );
            }
        };
        match self.made(&body, laye, now).await {
            Ok(kept) => (session_for(&kept, laye, key, now, "enrolled"), Some(kept)),
            Err((status, why)) => (refused(status, why), None),
        }
    }

    async fn made(
        &self,
        body: &serde_json::Value,
        laye: &str,
        now: u64,
    ) -> Refusable<Passkey> {
        let made = laye_said::made::read(body, &self.at)?;
        let Some(Asked::Enrol {
            person,
            level,
            binding,
            shown,
        }) = self.finish(&made.challenge, now)
        else {
            return Err((401, broke("laye began no such enrolment, or it is over")));
        };
        let kept = Passkey {
            person,
            level: level.to_string(),
            binding: binding.map(|b| *b),
            alg: made.alg,
            public_key: B64.encode(&made.public_key),
            sign_count: made.sign_count,
            owners: vec![made.owner],
            rp_id: self.at.rp_id.clone(),
            by: laye.to_string(),
            at: now,
            shown: None,
        };
        let at = format!("{PASSKEYS}{}", made.id);
        let value = serde_json::to_vec(&kept).map_err(|e| (500, broke(format!("the passkey was not written: {e}"))))?;
        let mut ops = vec![Op::Put(at.clone(), value, Stays::UntilTakenOut)];
        if let Some(shown) = shown {
            let shown = serde_json::to_vec(&*shown).map_err(|e| (500, broke(format!("the passkey was not written: {e}"))))?;
            ops.push(Op::Put(format!("{PEOPLE}{}", kept.person), shown, Stays::UntilTakenOut));
        }
        match self.etcd.txn(&[(&at, 0)], ops).await {
            Ok(true) => Ok(kept),
            Ok(false) => Err((409, broke("laye already keeps this passkey"))),
            Err(why) => Err((503, why)),
        }
    }

    /// 「[Opus 5.6] A sign-in, begun and answered as at C (laye-said passkeys.rs).」
    pub async fn sign_in_begin(&self, body: &[u8], key: &Keypair, now: u64) -> Answer {
        laye_said::passkeys::begin(&self.etcd, &self.at, key, body, now).await
    }

    /// 「[Opus 5.6] Whose passkeys still sign in here, by credential id, as C is told them: without what」
    /// 「[Opus 5.6] admitted them, which is asked here and nowhere else.」
    pub async fn let_in(
        &self,
        still: impl Fn(&Passkey) -> Result<()>,
    ) -> Result<std::collections::BTreeMap<String, Passkey>> {
        let mut these = std::collections::BTreeMap::new();
        for (key, kv) in self.etcd.under(PASSKEYS).await? {
            let mut kept: Passkey = serde_json::from_slice(&kv.value).map_err(|e| broke(format!("{key} does not read: {e}")))?;
            // 「[Opus 5.6] Who is no longer let in is that, and no failure.」
            if laye_said::theirs(still(&kept)).is_some() {
                kept.binding = None;
                these.insert(key.strip_prefix(PASSKEYS).unwrap_or(&key).to_string(), kept);
            }
        }
        Ok(these)
    }

    /// 「[Opus 5.6] The passkey answered, and what admitted its person asked again. Answered with their」
    /// 「[Fable 5.2] session, and the passkey as kept.」
    pub async fn sign_in_finish(
        &self,
        body: &[u8],
        still: impl Fn(&Passkey) -> Result<()>,
        begun_by: &[String],
        laye: &str,
        key: &Keypair,
        now: u64,
    ) -> (Answer, Option<Passkey>) {
        match laye_said::passkeys::finish(&self.etcd, &self.at, begun_by, body, still, now).await {
            Ok(kept) => (session_for(&kept, laye, key, now, "asserted"), Some(kept)),
            Err((status, why)) => (refused(status, why), None),
        }
    }
}

/// What a person is shown as, when laye was told.
pub async fn shown_of(etcd: &Etcd, person: &str) -> Result<Option<Shown>> {
    match etcd.get(&format!("{PEOPLE}{person}")).await? {
        Some(kv) => serde_json::from_slice(&kv.value)
            .map(Some)
            .map_err(|e| broke(format!("{PEOPLE}{person} does not read: {e}"))),
        None => Ok(None),
    }
}

/// The person a session is, when it is this laye's and still lasts: who,
/// their level, and until when.
pub fn person_of(token: &str, laye: &str, now: u64) -> Result<(String, String, u64)> {
    laye_said::sessions::person_of(token, laye, now)
}
