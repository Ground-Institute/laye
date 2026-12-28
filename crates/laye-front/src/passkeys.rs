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

use std::collections::HashMap;
use std::sync::Mutex;

use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64URL;
use ciborium::Value;
use laye_me::{Keypair, SignedBinding};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};

use crate::etcd::{Etcd, Op, Stays};
pub use laye_said::passkeys::{
    Answer, PASSKEYS, Passkey, PasskeysAt, SESSION_COOKIE, SESSION_LIFE, session_of,
};
use laye_said::passkeys::{
    ATTESTED, CEREMONY_LIFE, EDDSA, ES256, auth_data, client_data, field, for_us, owner_of,
    refused, session_for,
};

/// What a person is shown as: `/people/<person>`.
pub const PEOPLE: &str = "/people/";
/// 「[Opus 5.5] How long the session laye's app is given for its key lasts: the phone's.」
/// "My phone?"
/// "Like a week"
pub const APP_SESSION_LIFE: u64 = 7 * 24 * 3600;
/// What a person is shown as, as the provider showed them when they proved
/// their account (QNTX `/auth/binding/result`): their name, their picture,
/// and the account it came from.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Shown {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub picture: String,
    #[serde(default)]
    pub account: String,
}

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

fn int_of(v: &Value) -> Option<i128> {
    match v {
        Value::Integer(i) => Some(i128::from(*i)),
        _ => None,
    }
}

fn get(map: &[(Value, Value)], key: i128) -> Option<&Value> {
    map.iter()
        .find(|(k, _)| int_of(k) == Some(key))
        .map(|(_, v)| v)
}

fn bytes_at(map: &[(Value, Value)], key: i128) -> Result<Vec<u8>, String> {
    match get(map, key) {
        Some(Value::Bytes(b)) => Ok(b.clone()),
        _ => Err(format!("the public key has no bytes at {key}")),
    }
}

/// A COSE key (RFC 9053) as laye keeps it: its algorithm and its bytes.
fn cose_key(raw: &[u8]) -> Result<(i64, Vec<u8>), String> {
    let key: Value =
        ciborium::from_reader(raw).map_err(|e| format!("the public key is not CBOR: {e}"))?;
    let Value::Map(map) = key else {
        return Err("the public key is not a COSE map".into());
    };
    let alg = get(&map, 3)
        .and_then(int_of)
        .and_then(|a| i64::try_from(a).ok())
        .ok_or("the public key names no algorithm")?;
    let kty = get(&map, 1).and_then(int_of);
    let crv = get(&map, -1).and_then(int_of);
    match (alg, kty, crv) {
        (EDDSA, Some(1), Some(6)) => {
            let x = bytes_at(&map, -2)?;
            if x.len() != 32 {
                return Err("an Ed25519 key is 32 bytes".into());
            }
            Ok((EDDSA, x))
        }
        (ES256, Some(2), Some(1)) => {
            let (x, y) = (bytes_at(&map, -2)?, bytes_at(&map, -3)?);
            if x.len() != 32 || y.len() != 32 {
                return Err("a P-256 coordinate is 32 bytes".into());
            }
            let mut sec1 = vec![0x04];
            sec1.extend(x);
            sec1.extend(y);
            p256::ecdsa::VerifyingKey::from_sec1_bytes(&sec1)
                .map_err(|e| format!("the P-256 key is not on the curve: {e}"))?;
            Ok((ES256, sec1))
        }
        _ => Err(format!(
            "laye takes EdDSA on Ed25519 and ES256 on P-256, and this is {alg} (kty {kty:?}, crv {crv:?})"
        )),
    }
}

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
        let handle = B64URL.encode(Sha256::digest(person.as_bytes()));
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
            body: json!({ "publicKey": {
                "rp": { "id": self.at.rp_id, "name": "laye" },
                "user": { "id": handle, "name": account, "displayName": called },
                "challenge": challenge,
                "pubKeyCredParams": [
                    { "type": "public-key", "alg": EDDSA },
                    { "type": "public-key", "alg": ES256 },
                ],
                "timeout": CEREMONY_LIFE * 1000,
                "attestation": "none",
                // As QNTX asks (server/auth/handlers.go): Firefox 156 below
                // macOS 26.4 sends an enrolment that does not ask for the
                // platform to its security-key stack.
                "authenticatorSelection": {
                    "authenticatorAttachment": "platform",
                    "residentKey": "discouraged",
                    "userVerification": "required",
                },
            }}),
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
                    refused(400, format!("the response does not read: {e}")),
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
    ) -> Result<Passkey, (u16, String)> {
        let bad = |why: String| (400, why);
        let raw_client = field(body, &["response", "clientDataJSON"]).map_err(bad)?;
        let client = client_data(&raw_client, "webauthn.create", &self.at.origins).map_err(bad)?;
        let Some(Asked::Enrol {
            person,
            level,
            binding,
            shown,
        }) = self.finish(&client.challenge, now)
        else {
            return Err((401, "laye began no such enrolment, or it is over".into()));
        };
        let raw_attested = field(body, &["response", "attestationObject"]).map_err(bad)?;
        let attested: Value = ciborium::from_reader(raw_attested.as_slice())
            .map_err(|e| bad(format!("the attestation is not CBOR: {e}")))?;
        let Value::Map(attested) = attested else {
            return Err(bad("the attestation is not a map".into()));
        };
        let named = |name: &str| {
            attested.iter().find_map(|(k, v)| match k {
                Value::Text(k) if k == name => Some(v.clone()),
                _ => None,
            })
        };
        // laye asked for none, and a browser asked for none sends none: laye
        // trusts no maker's statement about an authenticator.
        if !matches!(named("fmt"), Some(Value::Text(f)) if f == "none") {
            return Err(bad(
                "laye asks for no attestation, and this carries one".into()
            ));
        }
        let Some(Value::Bytes(raw_auth)) = named("authData") else {
            return Err(bad("the attestation carries no authenticator data".into()));
        };
        let auth = auth_data(&raw_auth).map_err(bad)?;
        for_us(&self.at, &auth).map_err(bad)?;
        if auth.flags & ATTESTED == 0 {
            return Err(bad("the authenticator data carries no credential".into()));
        }
        // The aaguid (16 bytes), then the credential id's length (2).
        let len = match auth.rest.get(16..18) {
            Some([hi, lo]) => usize::from(u16::from_be_bytes([*hi, *lo])),
            _ => return Err(bad("the credential has no length".into())),
        };
        let id = auth
            .rest
            .get(18..18 + len)
            .ok_or_else(|| bad("the credential id is cut short".into()))?;
        let cose = auth.rest.get(18 + len..).unwrap_or_default();
        let (alg, public_key) = cose_key(cose).map_err(bad)?;
        let raw_id = field(body, &["rawId"]).map_err(bad)?;
        if raw_id != id {
            return Err(bad("the credential id answered is not the one made".into()));
        }
        // A device that derives no key from the passkey is refused, as QNTX
        // refuses it (QNTX-Web passkey.ts):
        // "the passkey would belong to nobody"
        let owner = owner_of(body, &client.challenge)
            .map_err(bad)?
            .ok_or_else(|| {
                bad(
                    "this authenticator derived no key, so the passkey would belong to nobody"
                        .into(),
                )
            })?;
        let kept = Passkey {
            person,
            level: level.to_string(),
            binding: binding.map(|b| *b),
            alg,
            public_key: B64.encode(public_key),
            sign_count: auth.sign_count,
            owners: vec![owner],
            rp_id: self.at.rp_id.clone(),
            by: laye.to_string(),
            at: now,
        };
        let at = format!("{PASSKEYS}{}", B64URL.encode(id));
        let value = serde_json::to_vec(&kept).map_err(|e| (500, e.to_string()))?;
        let mut ops = vec![Op::Put(at.clone(), value, Stays::UntilTakenOut)];
        if let Some(shown) = shown {
            let shown = serde_json::to_vec(&*shown).map_err(|e| (500, e.to_string()))?;
            ops.push(Op::Put(format!("{PEOPLE}{}", kept.person), shown, Stays::UntilTakenOut));
        }
        match self.etcd.txn(&[(&at, 0)], ops).await {
            Ok(true) => Ok(kept),
            Ok(false) => Err((409, "laye already keeps this passkey".into())),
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
        still: impl Fn(&Passkey) -> Result<(), String>,
    ) -> Result<std::collections::BTreeMap<String, Passkey>, String> {
        let mut these = std::collections::BTreeMap::new();
        for (key, kv) in self.etcd.under(PASSKEYS).await? {
            let mut kept: Passkey = serde_json::from_slice(&kv.value).map_err(|e| format!("{key} does not read: {e}"))?;
            if still(&kept).is_ok() {
                kept.binding = None;
                these.insert(key.strip_prefix(PASSKEYS).unwrap_or(&key).to_string(), kept);
            }
        }
        Ok(these)
    }

    /// The passkey answered, and what admitted its person asked again. Answered with their
    /// 「[Fable 5.2] session, and the passkey as kept.」
    pub async fn sign_in_finish(
        &self,
        body: &[u8],
        still: impl Fn(&Passkey) -> Result<(), String>,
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
pub async fn shown_of(etcd: &Etcd, person: &str) -> Result<Option<Shown>, String> {
    match etcd.get(&format!("{PEOPLE}{person}")).await? {
        Some(kv) => serde_json::from_slice(&kv.value)
            .map(Some)
            .map_err(|e| format!("{PEOPLE}{person} does not read: {e}")),
        None => Ok(None),
    }
}

/// The person a session is, when it is this laye's and still lasts: who,
/// their level, and until when.
pub fn person_of(token: &str, laye: &str, now: u64) -> Result<(String, String, u64), String> {
    laye_said::sessions::person_of(token, laye, now)
}
