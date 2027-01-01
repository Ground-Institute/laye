//! 「[Opus 5.6] What a laye began and a person is to finish: it says itself until when, signed by the laye」
//! 「[Opus 5.6] that began it.」

// "c should not care about a bad sender"
//
// 「[Opus 5.6] Nothing is kept of it, so C may sleep before the person answers, and an answer to what nobody」
// 「[Opus 5.6] began is refused without what is kept being asked.」

use crate::{Result, broke};
use sacred_error::Error;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64URL;
use laye_me::Keypair;

const NONCE: usize = 16;
const UNTIL: usize = 8;

#[derive(Debug, PartialEq)]
pub struct Begun {
    /// 「[Opus 5.6] What tells this one from every other.」
    pub nonce: String,
    pub until: u64,
}

fn signed_over(what: &str, said: &[u8]) -> Vec<u8> {
    [what.as_bytes(), b"\n", said].concat()
}

/// 「[Opus 5.6] Begins `what`, for `life` seconds: what the person carries to its end.」
pub fn begin(key: &Keypair, what: &str, life: u64, now: u64) -> Result<String> {
    let mut said = rand::random::<[u8; NONCE]>().to_vec();
    said.extend((now + life).to_be_bytes());
    let signature = key
        .sign(&signed_over(what, &said))
        .map_err(|e| broke(format!("{what} was not signed: {e}")))?;
    said.extend(signature);
    Ok(B64URL.encode(said))
}

/// 「[Opus 5.6] Why what was carried is not begun here, before anybody is told.」
#[derive(Debug)]
pub enum Not {
    Ours(String),
    Over,
}

pub type Looked<T> = core::result::Result<T, Not>;

impl Not {
    #[track_caller]
    pub fn of(self, what: &str) -> Error {
        match self {
            Self::Ours(why) => broke(format!("laye began no such {what}: {why}")),
            Self::Over => broke(format!("this {what} is over: begin it again")),
        }
    }
}

/// 「[Opus 5.6] What was begun as `what`, when a laye of `begun_by` began it and it is not over.」
pub fn read(carried: &str, what: &str, begun_by: &[String], now: u64) -> Result<Begun> {
    looked(carried, what, begun_by, now).map_err(|not| not.of(what))
}

pub fn looked(carried: &str, what: &str, begun_by: &[String], now: u64) -> Looked<Begun> {
    let short = || Not::Ours("it is cut short".into());
    let raw = B64URL.decode(carried).map_err(|e| Not::Ours(e.to_string()))?;
    let (said, signature) = raw.split_at_checked(NONCE + UNTIL).ok_or_else(short)?;
    let over = signed_over(what, said);
    let mut by_one = false;
    for did in begun_by {
        let key = laye_me::didkey::decode(did).map_err(|e| e.to_string());
        match key.and_then(|key| libp2p_identity::ed25519::PublicKey::try_from_bytes(&key).map_err(|e| e.to_string())) {
            Ok(public) => by_one |= public.verify(&over, signature),
            // 「[Opus 5.6] One named wrongly in the settings signs nothing, and keeps nobody else from signing in.」
            Err(e) => crate::lasting::lasts(broke(format!("{did}, whose sign-ins are taken here, is no key: {e}")), now),
        }
    }
    if !by_one {
        return Err(Not::Ours("no laye taken here signed it".into()));
    }
    let (nonce, until) = said.split_first_chunk::<NONCE>().ok_or_else(short)?;
    let until = u64::from_be_bytes(*until.first_chunk().ok_or_else(short)?);
    if until <= now {
        return Err(Not::Over);
    }
    Ok(Begun { nonce: B64URL.encode(nonce), until })
}

#[cfg(test)]
#[allow(clippy::panic)]
mod tests {
    #[test]
    fn one_named_wrongly_in_the_settings_keeps_nobody_from_signing_in() {
        let key = laye_me::fresh();
        let did = laye_me::didkey::encode(&key.public().try_into_ed25519().unwrap_or_else(|why| panic!("{why:?}")).to_bytes());
        let carried = super::begin(&key, "a sign-in", 60, 100).unwrap_or_else(|why| panic!("{why:?}"));
        let by = ["did:key:not-a-key".to_string(), did];
        assert!(super::read(&carried, "a sign-in", &by, 120).err().is_none());
        assert!(super::read(&carried, "a sign-in", &by[..1], 120).err().is_some());
    }
}
