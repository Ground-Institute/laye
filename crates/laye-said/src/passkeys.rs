//! 「[Opus 5.6] Signing in with a passkey, the same at the laye on q and at C.」

// "the idea is, i have my own laye the C one in Cloudflare and AWS could technically go down and i am fine for laye's A2a"
// "and users and login"
//
// A passkey is made for one relying party, laye's. The binding that admitted the person is kept
// beside it, so a sign-in re-verifies it: its signature, its signer still trusted, the account
// still a root or still let in.

use std::collections::BTreeMap;

use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64URL;
use laye_me::{Keypair, SignedBinding};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};

use crate::{Op, Stays, Store, jwt};

/// Where a passkey is kept, by its credential id in base64url: `/passkeys/<id>`.
pub const PASSKEYS: &str = "/passkeys/";
/// How long a ceremony may take, as QNTX allows one (ceremonyTimeout).
pub const CEREMONY_LIFE: u64 = 300;
/// How long a person's session lasts.
pub const SESSION_LIFE: u64 = 3600;
/// How often a sign-in's record is written again when another laye wrote between.
const TRIES: usize = 5;

/// COSE algorithms laye takes: EdDSA and ES256.
pub const EDDSA: i64 = -8;
pub const ES256: i64 = -7;

/// The flags an authenticator sets (WebAuthn §6.1).
const USER_PRESENT: u8 = 0x01;
const USER_VERIFIED: u8 = 0x04;
pub const ATTESTED: u8 = 0x40;

/// laye's relying party, and the origins that may ask for its passkeys.
#[derive(Clone, Debug, Deserialize)]
pub struct PasskeysAt {
    /// The relying party every passkey is made for: laye.ground.institute.
    pub rp_id: String,
    /// The origins a ceremony may come from: https://laye.ground.institute,
    /// https://l.sbvh.nl. Those beside the relying party's own are named in
    /// its /.well-known/webauthn.
    pub origins: Vec<String>,
}

/// One passkey, as laye keeps it.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Passkey {
    /// Who it speaks for: the root identity or the invited account.
    pub person: String,
    /// ROOT or USER, as QNTX's levels are.
    pub level: String,
    /// What reached the person, re-verified at each sign-in. None for a root
    /// that is a did:key, whose signature was the whole proof.
    #[serde(default)]
    pub binding: Option<SignedBinding>,
    /// The COSE algorithm the key signs with.
    pub alg: i64,
    /// The public key, base64: 32 bytes for EdDSA, 65 (SEC1) for ES256.
    pub public_key: String,
    pub sign_count: u32,
    /// The keys each device derives from the passkey (the PRF), the enrolling
    /// one first.
    pub owners: Vec<String>,
    pub rp_id: String,
    /// The laye that made it.
    pub by: String,
    pub at: u64,
}

/// What laye answers: a status and its body, and a session to set.
pub struct Answer {
    pub status: u16,
    pub body: serde_json::Value,
    pub session: Option<String>,
}

pub fn refused(status: u16, why: impl Into<String>) -> Answer {
    Answer {
        status,
        body: json!({ "error": why.into() }),
        session: None,
    }
}

/// A response's base64url field, decoded.
pub fn field(v: &serde_json::Value, path: &[&str]) -> Result<Vec<u8>, String> {
    let mut at = v;
    for name in path {
        at = at
            .get(name)
            .ok_or_else(|| format!("the response carries no {}", path.join(".")))?;
    }
    let text = at
        .as_str()
        .ok_or_else(|| format!("{} is not a string", path.join(".")))?;
    B64URL
        .decode(text.trim_end_matches('='))
        .map_err(|e| format!("{} is not base64url: {e}", path.join(".")))
}

/// What a ceremony's client data says, held to what laye asked: the kind, a
/// challenge laye issued, an origin laye takes, not framed by another.
pub struct ClientData {
    pub challenge: String,
    hash: [u8; 32],
}

pub fn client_data(raw: &[u8], kind: &str, origins: &[String]) -> Result<ClientData, String> {
    #[derive(Deserialize)]
    struct Said {
        #[serde(rename = "type")]
        kind: String,
        challenge: String,
        origin: String,
        #[serde(default, rename = "crossOrigin")]
        cross_origin: bool,
    }
    let said: Said =
        serde_json::from_slice(raw).map_err(|e| format!("the client data does not read: {e}"))?;
    if said.kind != kind {
        return Err(format!("the client data is a {}, not a {kind}", said.kind));
    }
    if !origins.contains(&said.origin) {
        return Err(format!(
            "{} is not an origin laye's passkeys answer at",
            said.origin
        ));
    }
    if said.cross_origin {
        return Err("the passkey answered inside a frame of another origin".into());
    }
    Ok(ClientData {
        challenge: said.challenge,
        hash: Sha256::digest(raw).into(),
    })
}

/// The authenticator data's head: the relying party it is for, its flags,
/// its counter.
pub struct AuthData<'a> {
    rp_id_hash: &'a [u8],
    pub flags: u8,
    pub sign_count: u32,
    pub rest: &'a [u8],
}

pub fn auth_data(raw: &[u8]) -> Result<AuthData<'_>, String> {
    if raw.len() < 37 {
        return Err("the authenticator data is shorter than 37 bytes".into());
    }
    let (rp_id_hash, rest) = raw.split_at(32);
    let flags = rest.first().copied().unwrap_or_default();
    let count: [u8; 4] = rest
        .get(1..5)
        .and_then(|c| c.try_into().ok())
        .ok_or("the authenticator data has no counter")?;
    Ok(AuthData {
        rp_id_hash,
        flags,
        sign_count: u32::from_be_bytes(count),
        rest: rest.get(5..).unwrap_or_default(),
    })
}

/// Whether `signature` is the key's over `message`.
fn verifies(alg: i64, key: &[u8], message: &[u8], signature: &[u8]) -> bool {
    match alg {
        EDDSA => libp2p_identity::ed25519::PublicKey::try_from_bytes(key)
            .is_ok_and(|k| k.verify(message, signature)),
        ES256 => {
            use p256::ecdsa::signature::Verifier;
            let (Ok(k), Ok(s)) = (
                p256::ecdsa::VerifyingKey::from_sec1_bytes(key),
                p256::ecdsa::Signature::from_der(signature),
            ) else {
                return false;
            };
            k.verify(message, &s).is_ok()
        }
        _ => false,
    }
}

/// The key a device derived from the passkey, proven by its signature over
/// the challenge as laye sent it (QNTX `verifiedOwnerDID`). None when the
/// browser offered none.
pub fn owner_of(body: &serde_json::Value, challenge: &str) -> Result<Option<String>, String> {
    let Some(did) = body
        .get("user_did")
        .and_then(|d| d.as_str())
        .filter(|d| !d.is_empty())
    else {
        return Ok(None);
    };
    let signature = field(body, &["user_did_signature"])?;
    let key = laye_me::didkey::decode(did).map_err(|e| format!("{did} is not a did:key: {e}"))?;
    let public = libp2p_identity::ed25519::PublicKey::try_from_bytes(&key)
        .map_err(|e| format!("{did} is not an ed25519 key: {e}"))?;
    if !public.verify(challenge.as_bytes(), &signature) {
        return Err(format!("the signature is not {did}'s over the challenge"));
    }
    Ok(Some(did.to_string()))
}

/// 「[Opus 5.6] Whether an authenticator answered for laye's relying party, and verified the person.」
pub fn for_us(at: &PasskeysAt, auth: &AuthData<'_>) -> Result<(), String> {
    let ours: [u8; 32] = Sha256::digest(at.rp_id.as_bytes()).into();
    if auth.rp_id_hash != ours {
        return Err(format!("the passkey is not {}'s", at.rp_id));
    }
    if auth.flags & USER_PRESENT == 0 || auth.flags & USER_VERIFIED == 0 {
        return Err("the authenticator did not verify the person".into());
    }
    Ok(())
}


/// 「[Opus 5.6] That a sign-in was answered, until it is over anyway: `/signed-in/<its nonce>`.」
pub const ANSWERED: &str = "/signed-in/";

const NONCE: usize = 16;
const UNTIL: usize = 8;

// "c should not care about a bad sender"
/// 「[Opus 5.6] A sign-in a laye began: its challenge says itself until when, signed by the laye that began」
/// 「[Opus 5.6] it. Nothing is kept of it, so C may sleep before the person answers, and an answer to a」
/// 「[Opus 5.6] sign-in nobody began is refused without what is kept being asked.」
#[derive(Debug, PartialEq)]
pub struct Begun {
    /// 「[Opus 5.6] Where it is kept that it was answered.」
    pub answered: String,
    pub until: u64,
}

fn signed_over(rp_id: &str, said: &[u8]) -> Vec<u8> {
    [b"laye sign-in for ".as_slice(), rp_id.as_bytes(), b"\n", said].concat()
}

fn challenge(key: &Keypair, rp_id: &str, now: u64) -> Result<String, String> {
    let mut said = rand::random::<[u8; NONCE]>().to_vec();
    said.extend((now + CEREMONY_LIFE).to_be_bytes());
    let signature = key
        .sign(&signed_over(rp_id, &said))
        .map_err(|e| format!("the sign-in was not signed: {e}"))?;
    said.extend(signature);
    Ok(B64URL.encode(said))
}

impl Begun {
    /// 「[Opus 5.6] The sign-in this challenge is, when a laye of `begun_by` began it for `rp_id` and it is not over.」
    pub fn read(challenge: &str, rp_id: &str, begun_by: &[String], now: u64) -> Result<Begun, String> {
        let not_ours = || "laye began no such sign-in".to_string();
        let raw = B64URL.decode(challenge).map_err(|_| not_ours())?;
        let (said, signature) = raw.split_at_checked(NONCE + UNTIL).ok_or_else(not_ours)?;
        let over = signed_over(rp_id, said);
        let by_one = begun_by.iter().any(|did| {
            laye_me::didkey::decode(did)
                .ok()
                .and_then(|key| libp2p_identity::ed25519::PublicKey::try_from_bytes(&key).ok())
                .is_some_and(|public| public.verify(&over, signature))
        });
        if !by_one {
            return Err(not_ours());
        }
        let (nonce, until) = said.split_at_checked(NONCE).ok_or_else(not_ours)?;
        let until = u64::from_be_bytes(until.try_into().map_err(|_| not_ours())?);
        if until <= now {
            return Err("this sign-in is over: begin it again".into());
        }
        Ok(Begun {
            answered: format!("{ANSWERED}{}", B64URL.encode(nonce)),
            until,
        })
    }
}

/// 「[Opus 5.6] Whether an answer is to a sign-in a laye of `begun_by` began, by its challenge alone: asked」
/// 「[Opus 5.6] before anything that is kept is.」
pub fn is_to_one_begun(body: &[u8], at: &PasskeysAt, begun_by: &[String], now: u64) -> Result<(), String> {
    let body: serde_json::Value =
        serde_json::from_slice(body).map_err(|e| format!("the response does not read: {e}"))?;
    let raw = field(&body, &["response", "clientDataJSON"])?;
    let client = client_data(&raw, "webauthn.get", &at.origins)?;
    Begun::read(&client.challenge, &at.rp_id, begun_by, now).map(|_| ())
}

/// A sign-in: the passkeys this browser made here, or, where it holds
/// none, every passkey laye keeps. Each is named with the transports a
/// platform passkey answers on: Firefox 156 below macOS 26.4 sends a
/// sign-in whose allow list names neither internal nor hybrid to its
/// security-key stack (QNTX credentials.go).
pub async fn begin<K: Store>(kept: &K, at: &PasskeysAt, key: &Keypair, body: &[u8], now: u64) -> Answer {
    let named = named_in(body);
    let ids = if named.is_empty() {
        match kept.under(PASSKEYS).await {
            Ok(all) => all
                .into_iter()
                .filter_map(|(key, _)| key.strip_prefix(PASSKEYS).map(str::to_string))
                .collect(),
            Err(why) => return refused(503, why),
        }
    } else {
        named
    };
    begin_for(&ids, at, key, now)
}

/// 「[Opus 5.6] The passkeys this browser says it made. Named, a sign-in begins without what is kept being」
/// 「[Opus 5.6] read, so C sleeps on.」
pub fn named_in(body: &[u8]) -> Vec<String> {
    #[derive(Deserialize, Default)]
    struct Named {
        #[serde(default)]
        ids: Vec<String>,
    }
    serde_json::from_slice::<Named>(body).unwrap_or_default().ids
}

/// 「[Opus 5.6] A sign-in begun for these passkeys.」
pub fn begin_for(ids: &[String], at: &PasskeysAt, key: &Keypair, now: u64) -> Answer {
    let allowed: Vec<serde_json::Value> = ids
        .iter()
        .filter(|id| B64URL.decode(id.as_bytes()).is_ok())
        .map(|id| json!({ "type": "public-key", "id": id, "transports": ["internal", "hybrid"] }))
        .collect();
    let challenge = match challenge(key, &at.rp_id, now) {
        Ok(challenge) => challenge,
        Err(why) => return refused(500, why),
    };
    Answer {
        status: 200,
        body: json!({ "publicKey": {
            "challenge": challenge,
            "rpId": at.rp_id,
            "timeout": CEREMONY_LIFE * 1000,
            "userVerification": "required",
            "allowCredentials": allowed,
        }}),
        session: None,
    }
}

/// The passkey answered, checked against what laye keeps of it, and what
/// admitted its person asked again: the passkey as kept, else why not.
/// 「[Opus 5.6] `begun_by` are the layes whose sign-ins are taken here: begun at one, it may end at the」
/// 「[Opus 5.6] other, so a laye that goes down halfway stops nobody.」
pub async fn finish<K: Store>(
    store: &K,
    at: &PasskeysAt,
    begun_by: &[String],
    body: &[u8],
    still: impl Fn(&Passkey) -> Result<(), String>,
    now: u64,
) -> Result<Passkey, (u16, String)> {
    let relying = at;
    let body: serde_json::Value = serde_json::from_slice(body)
        .map_err(|e| (400, format!("the response does not read: {e}")))?;
    let body = &body;
    let bad = |why: String| (400, why);
    let raw_client = field(body, &["response", "clientDataJSON"]).map_err(bad)?;
    let client = client_data(&raw_client, "webauthn.get", &relying.origins).map_err(bad)?;
    let begun = Begun::read(&client.challenge, &relying.rp_id, begun_by, now).map_err(|why| (401, why))?;
    let raw_auth = field(body, &["response", "authenticatorData"]).map_err(bad)?;
    let auth = auth_data(&raw_auth).map_err(bad)?;
    for_us(relying, &auth).map_err(bad)?;
    let signature = field(body, &["response", "signature"]).map_err(bad)?;
    let at = format!(
        "{PASSKEYS}{}",
        B64URL.encode(field(body, &["rawId"]).map_err(bad)?)
    );
    let owner = owner_of(body, &client.challenge).map_err(bad)?;
    let mut signed = raw_auth.clone();
    signed.extend_from_slice(&client.hash);
    for _ in 0..TRIES {
        if store.get(&begun.answered).await.map_err(|why| (503, why))?.is_some() {
            return Err((401, "this sign-in was answered already".into()));
        }
        let Some(held) = store.get(&at).await.map_err(|why| (503, why))? else {
            return Err((401, "laye keeps no such passkey".into()));
        };
        let mut kept: Passkey = serde_json::from_slice(&held.value)
            .map_err(|e| (500, format!("the passkey kept at {at} does not read: {e}")))?;
        let public_key = B64
            .decode(&kept.public_key)
            .map_err(|e| (500, format!("the key kept at {at} is not base64: {e}")))?;
        if !verifies(kept.alg, &public_key, &signed, &signature) {
            return Err((401, "the signature is not this passkey's".into()));
        }
        // §7.2 step 22: a counter that did not advance is a sign it was copied.
        if (auth.sign_count != 0 || kept.sign_count != 0) && auth.sign_count <= kept.sign_count
        {
            return Err((
                401,
                "this passkey's counter did not advance, a sign it was copied".into(),
            ));
        }
        still(&kept).map_err(|why| (403, why))?;
        kept.sign_count = auth.sign_count;
        // The same passkey on one more device is recorded, not refused.
        if let Some(owner) = &owner
            && !kept.owners.contains(owner)
        {
            kept.owners.push(owner.clone());
        }
        let value = serde_json::to_vec(&kept).map_err(|e| (500, e.to_string()))?;
        // 「[Opus 5.6] The passkey and that it answered are written at once: of two that present one」
        // 「[Opus 5.6] answer, one signs in.」
        match store
            .txn(
                &[(&at, held.mod_revision), (&begun.answered, 0)],
                vec![
                    Op::Put(at.clone(), value, Stays::UntilTakenOut),
                    Op::Put(begun.answered.clone(), Vec::new(), Stays::until(begun.until + 1, now)),
                ],
            )
            .await
        {
            Ok(true) => return Ok(kept),
            Ok(false) => continue,
            Err(why) => return Err((503, why)),
        }
    }
    Err((503, format!("{at} kept changing under laye")))
}

/// 「[Opus 5.6] Who signs in here is who these passkeys are of, and nobody else: each by its credential id.」
/// 「[Opus 5.6] The laye that lets people in says them whole, so whoever it lets in no longer is out here」
/// 「[Opus 5.6] too. What a passkey counted here, and on which devices it answered, stays. How many came and」
/// 「[Opus 5.6] how many went.」
pub async fn only_these<K: Store>(kept: &K, these: &BTreeMap<String, Passkey>) -> Result<(usize, usize), String> {
    // 「[Opus 5.6] A laye that read none of its own does not say that nobody is let in.」
    if these.is_empty() {
        return Err("no passkey was said, and who signs in here stays as it was".into());
    }
    for _ in 0..TRIES {
        let held = kept.under(PASSKEYS).await?;
        let mut unchanged: Vec<(&str, i64)> = held.iter().map(|(key, kv)| (key.as_str(), kv.mod_revision)).collect();
        let mut ops = Vec::new();
        let (mut came, mut went) = (0, 0);
        for (key, _) in &held {
            if !these.contains_key(key.strip_prefix(PASSKEYS).unwrap_or(key)) {
                ops.push(Op::Delete(key.clone()));
                went += 1;
            }
        }
        let said: Vec<(String, &Passkey)> = these.iter().map(|(id, passkey)| (format!("{PASSKEYS}{id}"), passkey)).collect();
        for (key, passkey) in &said {
            let mut now = (*passkey).clone();
            let before = held.iter().find(|(held, _)| held == key);
            if let Some((_, kv)) = before {
                let was: Passkey = serde_json::from_slice(&kv.value).map_err(|e| format!("{key} does not read: {e}"))?;
                now.sign_count = now.sign_count.max(was.sign_count);
                for owner in was.owners {
                    if !now.owners.contains(&owner) {
                        now.owners.push(owner);
                    }
                }
            } else {
                unchanged.push((key, 0));
                came += 1;
            }
            let value = serde_json::to_vec(&now).map_err(|e| e.to_string())?;
            if before.is_none_or(|(_, kv)| kv.value != value) {
                ops.push(Op::Put(key.clone(), value, Stays::UntilTakenOut));
            }
        }
        if ops.is_empty() || kept.txn(&unchanged, ops).await? {
            return Ok((came, went));
        }
    }
    Err("who signs in here kept changing".into())
}

/// 「[Opus 5.6] The answer to a passkey that was taken, and its session.」
pub fn session_for(kept: &Passkey, laye: &str, key: &Keypair, now: u64, how: &str) -> Answer {
    match session(kept, laye, key, now) {
        Ok(token) => Answer {
            status: 200,
            body: json!({
                "person": kept.person,
                "level": kept.level,
                "passkey": how,
                "until": now + SESSION_LIFE,
            }),
            session: Some(token),
        },
        Err(why) => refused(500, format!("the session was not signed: {why}")),
    }
}

/// A person's session: laye's signature naming them, for laye, short-lived.
fn session(kept: &Passkey, laye: &str, key: &Keypair, now: u64) -> Result<String, String> {
    session_of(
        &kept.person,
        &kept.person,
        &kept.level,
        laye,
        key,
        now,
        SESSION_LIFE,
    )
}

/// The cookie a person's session is carried in.
pub const SESSION_COOKIE: &str = "laye_person";

/// 「[Opus 5.6] The cookie that carries a session, or, with none, the one that takes it away.」
pub fn cookie(session: Option<&str>) -> String {
    let (session, lasts) = session.map_or(("", 0), |session| (session, SESSION_LIFE));
    format!("{SESSION_COOKIE}={session}; Path=/; HttpOnly; Secure; SameSite=Strict; Max-Age={lasts}")
}

/// A session for person at level: what a passkey's yes gets, and what laye's
/// app gets for its key and the account it is bound to (lib.rs, APP_SESSION).
/// 「[Opus 5.5] `person` is the id of their User, and `route` is what they came in by.」
pub fn session_of(
    person: &str,
    route: &str,
    level: &str,
    laye: &str,
    key: &Keypair,
    now: u64,
    life: u64,
) -> Result<String, String> {
    jwt::sign(
        key,
        &jwt::Claims {
            iss: laye.to_string(),
            sub: person.to_string(),
            aud: vec![crate::sessions::SESSION_AUD.into()],
            exp: now + life,
            iat: now,
            jti: jwt::fresh_jti(),
            label: level.to_string(),
            route: route.to_string(),
        },
    )
    .map_err(|e| e.to_string())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]
mod tests {
    use std::cell::RefCell;

    use super::*;
    use crate::Kv;

    const RP: &str = "laye.ground.institute";
    const AT: &str = "https://laye.ground.institute";
    const NOW: u64 = 1_798_480_000;

    #[derive(Default)]
    struct Held(RefCell<(i64, BTreeMap<String, (Vec<u8>, i64)>)>);

    impl Store for Held {
        async fn get(&self, key: &str) -> Result<Option<Kv>, String> {
            Ok(self.0.borrow().1.get(key).map(|(value, at)| Kv { value: value.clone(), mod_revision: *at }))
        }
        async fn under(&self, prefix: &str) -> Result<Vec<(String, Kv)>, String> {
            let held = self.0.borrow();
            let under = held.1.iter().filter(|(key, _)| key.starts_with(prefix));
            Ok(under.map(|(key, (value, at))| (key.clone(), Kv { value: value.clone(), mod_revision: *at })).collect())
        }
        async fn txn(&self, unchanged: &[(&str, i64)], ops: Vec<Op>) -> Result<bool, String> {
            let mut held = self.0.borrow_mut();
            if unchanged.iter().any(|(key, at)| held.1.get(*key).map_or(0, |(_, is)| *is) != *at) {
                return Ok(false);
            }
            held.0 += 1;
            let revision = held.0;
            for op in ops {
                match op {
                    Op::Put(key, value, _) => held.1.insert(key, (value, revision)),
                    Op::Delete(key) => held.1.remove(&key),
                };
            }
            Ok(true)
        }
    }

    /// 「[Opus 5.6] The store above never waits: what asks it is done the first time it is polled.」
    fn done<T>(asked: impl Future<Output = T>) -> T {
        let mut asked = std::pin::pin!(asked);
        match asked.as_mut().poll(&mut std::task::Context::from_waker(std::task::Waker::noop())) {
            std::task::Poll::Ready(is) => is,
            std::task::Poll::Pending => panic!("the store waited"),
        }
    }

    fn at() -> PasskeysAt {
        PasskeysAt { rp_id: RP.into(), origins: vec![AT.into()] }
    }

    fn did(key: &Keypair) -> String {
        laye_me::didkey::encode(&key.public().try_into_ed25519().unwrap().to_bytes())
    }

    fn holding(passkey: &Keypair) -> Held {
        let held = Held::default();
        let kept = Passkey {
            person: "github:1".into(),
            level: "ROOT".into(),
            binding: None,
            alg: EDDSA,
            public_key: B64.encode(passkey.public().try_into_ed25519().unwrap().to_bytes()),
            sign_count: 0,
            owners: Vec::new(),
            rp_id: RP.into(),
            by: String::new(),
            at: NOW,
        };
        let put = Op::Put(format!("{PASSKEYS}{}", B64URL.encode("one")), serde_json::to_vec(&kept).unwrap(), Stays::UntilTakenOut);
        assert!(done(held.txn(&[], vec![put])).unwrap());
        held
    }

    fn begun(held: &Held, by: &Keypair) -> String {
        let answer = done(begin(held, &at(), by, b"{}", NOW));
        assert_eq!(answer.body["publicKey"]["allowCredentials"][0]["id"], B64URL.encode("one"));
        answer.body["publicKey"]["challenge"].as_str().unwrap().to_string()
    }

    /// 「[Opus 5.6] What a device that counts nothing answers, as a synced passkey does.」
    fn answers(passkey: &Keypair, challenge: &str) -> Vec<u8> {
        let mut auth = Sha256::digest(RP.as_bytes()).to_vec();
        auth.push(USER_PRESENT | USER_VERIFIED);
        auth.extend(0u32.to_be_bytes());
        let client = json!({ "type": "webauthn.get", "challenge": challenge, "origin": AT }).to_string();
        let mut signed = auth.clone();
        signed.extend(Sha256::digest(client.as_bytes()));
        json!({ "rawId": B64URL.encode("one"), "response": {
            "clientDataJSON": B64URL.encode(client),
            "authenticatorData": B64URL.encode(auth),
            "signature": B64URL.encode(passkey.sign(&signed).unwrap()),
        }})
        .to_string()
        .into_bytes()
    }

    fn finished(held: &Held, by: &[&Keypair], body: &[u8], now: u64) -> Result<String, (u16, String)> {
        let by: Vec<String> = by.iter().map(|key| did(key)).collect();
        done(finish(held, &at(), &by, body, |_| Ok(()), now)).map(|kept| kept.person)
    }

    #[test]
    fn a_sign_in_begun_at_one_laye_ends_at_the_other() {
        let (c, q, passkey) = (laye_me::fresh(), laye_me::fresh(), laye_me::fresh());
        let (at_c, at_q) = (holding(&passkey), holding(&passkey));
        let body = answers(&passkey, &begun(&at_c, &c));
        assert_eq!(finished(&at_q, &[&q, &c], &body, NOW + 1).unwrap(), "github:1");
    }

    // 「[Opus 5.6] The passkey counts nothing, so its counter says nothing of a second time.」
    #[test]
    fn an_answer_signs_in_once() {
        let (c, passkey) = (laye_me::fresh(), laye_me::fresh());
        let held = holding(&passkey);
        let body = answers(&passkey, &begun(&held, &c));
        finished(&held, &[&c], &body, NOW + 1).unwrap();
        let again = finished(&held, &[&c], &body, NOW + 2).unwrap_err();
        assert_eq!((again.0, again.1.contains("already")), (401, true), "{again:?}");
    }

    #[test]
    fn a_sign_in_nobody_began_or_that_is_over_is_refused_by_its_challenge_alone() {
        let (c, stranger, passkey) = (laye_me::fresh(), laye_me::fresh(), laye_me::fresh());
        let held = holding(&passkey);
        let by = [did(&c)];
        let theirs = answers(&passkey, &begun(&held, &stranger));
        let made_up = answers(&passkey, &B64URL.encode([7u8; 32]));
        let ours = answers(&passkey, &begun(&held, &c));
        assert!(is_to_one_begun(&ours, &at(), &by, NOW + 1).is_ok());
        assert!(is_to_one_begun(&theirs, &at(), &by, NOW + 1).is_err());
        assert!(is_to_one_begun(&made_up, &at(), &by, NOW + 1).is_err());
        let over = NOW + CEREMONY_LIFE;
        assert!(is_to_one_begun(&ours, &at(), &by, over).unwrap_err().contains("over"));
        assert_eq!(finished(&held, &[&c], &ours, over).unwrap_err().0, 401);
        assert_eq!(finished(&held, &[&c], &theirs, NOW + 1).unwrap_err().0, 401);
    }

    // 「[Opus 5.6] Who was let in, and is not anymore, is not signed in at C either.」
    #[test]
    fn who_is_not_said_is_out_and_what_was_counted_stays() {
        let (c, passkey) = (laye_me::fresh(), laye_me::fresh());
        let held = holding(&passkey);
        let id = B64URL.encode("one");
        let mut kept: Passkey = serde_json::from_slice(&done(held.get(&format!("{PASSKEYS}{id}"))).unwrap().unwrap().value).unwrap();
        let said = kept.clone();
        kept.sign_count = 7;
        kept.owners.push("did:key:z6MkPhone".into());
        let put = Op::Put(format!("{PASSKEYS}{id}"), serde_json::to_vec(&kept).unwrap(), Stays::UntilTakenOut);
        assert!(done(held.txn(&[], vec![put])).unwrap());

        let both = BTreeMap::from([(id.clone(), said.clone()), ("two".into(), said.clone())]);
        assert_eq!(done(only_these(&held, &both)).unwrap(), (1, 0));
        let now: Passkey = serde_json::from_slice(&done(held.get(&format!("{PASSKEYS}{id}"))).unwrap().unwrap().value).unwrap();
        assert_eq!((now.sign_count, now.owners.len()), (7, 1));
        let before = held.0.borrow().0;
        assert_eq!(done(only_these(&held, &both)).unwrap(), (0, 0));
        assert_eq!(held.0.borrow().0, before, "the same said again was written again");

        let body = answers(&passkey, &begun(&held, &c));
        assert_eq!(done(only_these(&held, &BTreeMap::from([("two".into(), said)]))).unwrap(), (0, 1));
        assert_eq!(finished(&held, &[&c], &body, NOW + 1).unwrap_err().0, 401);
        assert!(done(only_these(&held, &BTreeMap::new())).is_err(), "nobody said is nobody let in");
        assert_eq!(done(held.under(PASSKEYS)).unwrap().len(), 1);
    }

    // 「[Opus 5.6] Its end is under the signature: said longer, it is nobody's.」
    #[test]
    fn a_sign_in_is_not_made_to_last_longer() {
        let c = laye_me::fresh();
        let mut raw = B64URL.decode(challenge(&c, RP, NOW).unwrap()).unwrap();
        raw[NONCE + UNTIL - 1] ^= 0x80;
        assert!(Begun::read(&B64URL.encode(raw), RP, &[did(&c)], NOW).is_err());
    }

    #[test]
    fn who_is_no_longer_let_in_is_refused_and_their_passkey_stays_as_it_was() {
        let (c, passkey) = (laye_me::fresh(), laye_me::fresh());
        let held = holding(&passkey);
        let body = answers(&passkey, &begun(&held, &c));
        let refused = done(finish(&held, &at(), &[did(&c)], &body, |_| Err("no longer a root".into()), NOW + 1));
        assert_eq!(refused.unwrap_err().0, 403);
        assert_eq!(finished(&held, &[&c], &body, NOW + 1).unwrap(), "github:1", "a refusal used the answer up");
    }
}
