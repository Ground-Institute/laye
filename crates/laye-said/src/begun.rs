//! 「[Opus 5.6] What a laye began and a person is to finish: it says itself until when, signed by the laye」
//! 「[Opus 5.6] that began it.」

// "c should not care about a bad sender"
//
// 「[Opus 5.6] Nothing is kept of it, so C may sleep before the person answers, and an answer to what nobody」
// 「[Opus 5.6] began is refused without what is kept being asked.」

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
pub fn begin(key: &Keypair, what: &str, life: u64, now: u64) -> Result<String, String> {
    let mut said = rand::random::<[u8; NONCE]>().to_vec();
    said.extend((now + life).to_be_bytes());
    let signature = key
        .sign(&signed_over(what, &said))
        .map_err(|e| format!("{what} was not signed: {e}"))?;
    said.extend(signature);
    Ok(B64URL.encode(said))
}

/// 「[Opus 5.6] What was begun as `what`, when a laye of `begun_by` began it and it is not over.」
pub fn read(carried: &str, what: &str, begun_by: &[String], now: u64) -> Result<Begun, String> {
    let not_ours = || format!("laye began no such {what}");
    let raw = B64URL.decode(carried).map_err(|_| not_ours())?;
    let (said, signature) = raw.split_at_checked(NONCE + UNTIL).ok_or_else(not_ours)?;
    let over = signed_over(what, said);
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
        return Err(format!("this {what} is over: begin it again"));
    }
    Ok(Begun { nonce: B64URL.encode(nonce), until })
}
