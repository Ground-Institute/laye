//! 「[Opus 5.6] An agent's first line: who lets it in is read of it, by itself. Every chain of lines that is of」
//! 「[Opus 5.6] it begins with this one, and it is a UCAN delegation (https://github.com/ucan-wg/delegation).」

// "but we interop with UCAN with our DSL"
//
// 「[Opus 5.6] There is one such line for an agent and who lets it in, but for its nonce. So it is written here」
// 「[Opus 5.6] and held against what came, and a line that says anything else is not it.」

use crate::{Result, broke};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;

use crate::governance::say;

/// 「[Opus 5.6] The envelope: a list of two, of which the first is 64 bytes of signature.」
const SIGNATURE_FOLLOWS: [u8; 3] = [0x82, 0x58, 0x40];
const SIGNATURE: usize = 64;
/// 「[Opus 5.6] The varsig header: ed25519 over DAG-CBOR.」
const ED25519_DAG_CBOR: [u8; 8] = [0x34, 0x01, 0xed, 0x01, 0xed, 0x01, 0x13, 0x71];
/// 「[Opus 5.6] As go-ucan, which QNTX reads it with, has it at v1.2.1.」
const DELEGATION: &str = "ucan/dlg@1.0.0-rc.1";
const NONCE: usize = 12;

/// 「[Opus 5.6] Nothing where `ucan` is `person` is read of `agent` by `agent`, signed by `agent`. Else why not.」
pub fn check(ucan: &str, person: &str, agent: &str) -> Result<()> {
    let bytes = STANDARD
        .decode(ucan)
        .map_err(|e| broke(say("the-ucan-is-not-base64", &[("error", &e.to_string())])))?;
    let another = || broke(say("the-ucan-is-another-line", &[("person", person), ("agent", agent)]));
    let (signature, signed) = bytes
        .strip_prefix(&SIGNATURE_FOLLOWS)
        .and_then(|rest| rest.split_at_checked(SIGNATURE))
        .ok_or_else(another)?;
    let nonce = signed.last_chunk::<NONCE>().ok_or_else(another)?;
    if signed != to_sign(person, agent, nonce) {
        return Err(another());
    }
    let not_its = |error: String| broke(say("the-ucan-is-not-signed-by", &[("agent", agent), ("error", &error)]));
    let key = laye_me::didkey::decode(agent).map_err(|e| not_its(e.to_string()))?;
    let key = libp2p_identity::ed25519::PublicKey::try_from_bytes(&key).map_err(|e| not_its(e.to_string()))?;
    if !key.verify(signed, signature) {
        return Err(not_its("the signature does not verify".into()));
    }
    Ok(())
}

/// 「[Opus 5.6] What the agent signs, in DAG-CBOR: a map's keys by their length, then by their letters.」
fn to_sign(person: &str, agent: &str, nonce: &[u8; NONCE]) -> Vec<u8> {
    let mut out = vec![0xa2];
    text(&mut out, "h");
    bytes(&mut out, &ED25519_DAG_CBOR);
    text(&mut out, DELEGATION);
    out.push(0xa7);
    text(&mut out, "aud");
    text(&mut out, person);
    text(&mut out, "cmd");
    text(&mut out, "/read");
    text(&mut out, "exp");
    out.push(0xf6);
    text(&mut out, "iss");
    text(&mut out, agent);
    text(&mut out, "pol");
    out.push(0x80);
    text(&mut out, "sub");
    text(&mut out, agent);
    text(&mut out, "nonce");
    bytes(&mut out, nonce);
    out
}

fn text(out: &mut Vec<u8>, said: &str) {
    head(out, 0x60, said.len());
    out.extend_from_slice(said.as_bytes());
}

fn bytes(out: &mut Vec<u8>, held: &[u8]) {
    head(out, 0x40, held.len());
    out.extend_from_slice(held);
}

/// 「[Opus 5.6] What follows, and how long it is: nothing here is longer than the did:key of an ed25519 key.」
fn head(out: &mut Vec<u8>, major: u8, len: usize) {
    match len.to_le_bytes() {
        [short @ 0..24, 0, ..] => out.push(major | short),
        [long, 0, ..] => out.extend_from_slice(&[major | 24, long]),
        // 「[Opus 5.6] No such did:key: what is written is then no line that anybody signed.」
        _ => out.push(0xff),
    }
}
