//! Who gets in: laye's own root identities, from laye.toml.

// "AND LAYE OWNS IDENTITY"
// "the root identities administer the laye or mycelia network, however we want to call it"

use laye_said::{Result, broke, theirs};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64URL;
use laye_me::SignedBinding;
use serde::Deserialize;

use crate::roots::Roots;

/// What a browser sends to log in with laye: its did:key, its signature over
/// the challenge, and the bindings it holds.
#[derive(Debug, Deserialize)]
pub struct Login {
    pub did: String,
    pub signature: String,
    pub challenge: String,
    #[serde(default)]
    pub bindings: Vec<SignedBinding>,
    // "invitation link with max x who can claim"
    /// 「[Fable 5.2] The code of the invitation link this browser was opened by, when it was.」
    #[serde(default)]
    pub invite: Option<String>,
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// The bindings a login proves: its signature over the challenge is its key's,
/// and each binding is about that key and made by a signer laye trusts.
pub fn vouched<'a>(login: &'a Login, signers: &[String]) -> Result<Vec<&'a SignedBinding>> {
    let key = laye_me::didkey::decode(&login.did)
        .map_err(|e| broke(laye_said::governance::say("is-not-a-did-key", &[("did", &login.did.to_string()), ("error", &e.to_string())])))?;
    let public = libp2p_identity::ed25519::PublicKey::try_from_bytes(&key)
        .map_err(|e| broke(laye_said::governance::say("is-not-an-ed25519-key", &[("did", &login.did.to_string()), ("error", &e.to_string())])))?;
    let signature = B64URL
        .decode(&login.signature)
        .map_err(|e| broke(laye_said::governance::say("the-signature-is-not-base64url", &[("error", &e.to_string())])))?;
    if !public.verify(login.challenge.as_bytes(), &signature) {
        return Err(broke(laye_said::governance::say("the-signature-is-not-s-over-the", &[("did", &login.did.to_string())])));
    }
    Ok(login
        .bindings
        .iter()
        .filter(|b| {
            b.claim.peer_pubkey == key
                && signers.contains(&hex(&b.signer_pubkey))
                && theirs(b.verify().map_err(|e| broke(format!("a binding does not hold: {e}")))).is_some()
        })
        .collect())
}

/// The root identity a login reaches: the key itself, or an account a trusted
/// signer bound to it. Else why not.
pub fn admitted_as(login: &Login, roots: &Roots, signers: &[String]) -> Result<String> {
    let vouched = vouched(login, signers)?;
    root_of(login, &vouched, roots)
        .ok_or_else(|| broke(laye_said::governance::say("nothing-presented-is-one-of-layes-root", &[])))
}

/// 「[Opus 5.6] The root a login that holds reaches. None is another's login, and no failure.」
pub(crate) fn root_of(login: &Login, vouched: &[&SignedBinding], roots: &Roots) -> Option<String> {
    if roots.holds(&login.did) {
        return Some(login.did.clone());
    }
    vouched
        .iter()
        .find(|b| roots.holds(&b.claim.canonical_id))
        .map(|b| b.claim.canonical_id.clone())
}
