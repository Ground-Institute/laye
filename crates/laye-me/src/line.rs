//! 「[Opus 5.6] A line, `aud` is `cmd` of `sub` by `iss`, and a line taken back, as UCAN has them」
//! 「[Opus 5.6] (https://github.com/ucan-wg/delegation, https://github.com/ucan-wg/revocation).」

// "but we interop with UCAN with our DSL"
// "can't we have it work in a way that we dont need to build the same parser twice?"
//
// 「[Opus 5.6] What is signed is one way of writing what is said, but for its nonce. So the browser that signs it」
// 「[Opus 5.6] and the laye it is brought to both write it here, and it is held against what came: nothing reads it.」

use std::fmt;

use sha2::{Digest, Sha256};

use crate::didkey;

/// 「[Opus 5.6] The envelope: a list of two, of which the first is 64 bytes of signature.」
const SIGNATURE_FOLLOWS: [u8; 3] = [0x82, 0x58, 0x40];
const SIGNATURE: usize = 64;
/// 「[Opus 5.6] The varsig header: ed25519 over DAG-CBOR.」
const ED25519_DAG_CBOR: [u8; 8] = [0x34, 0x01, 0xed, 0x01, 0xed, 0x01, 0x13, 0x71];
/// 「[Opus 5.6] As go-ucan, which QNTX reads them with, has them at v1.2.1.」
const DELEGATION: &str = "ucan/dlg@1.0.0-rc.1";
const INVOCATION: &str = "ucan/inv@1.0.0-rc.1";
pub const NONCE: usize = 12;

const NULL: u8 = 0xf6;
const EMPTY_LIST: u8 = 0x80;

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum NotSaid {
    #[error("it says something else")]
    Another,
    #[error("{0}")]
    NotSigned(String),
}

/// 「[Opus 5.6] `aud` is `cmd` of `sub` by `iss`.」
#[derive(Clone, Copy)]
pub struct Line<'a> {
    pub aud: &'a str,
    pub cmd: &'a str,
    pub sub: &'a str,
    pub iss: &'a str,
}

impl Line<'_> {
    pub fn to_sign(&self, nonce: &[u8; NONCE]) -> Vec<u8> {
        let mut out = envelope(DELEGATION, 7);
        text(&mut out, "aud");
        text(&mut out, self.aud);
        text(&mut out, "cmd");
        text(&mut out, self.cmd);
        text(&mut out, "exp");
        out.push(NULL);
        text(&mut out, "iss");
        text(&mut out, self.iss);
        text(&mut out, "pol");
        out.push(EMPTY_LIST);
        text(&mut out, "sub");
        text(&mut out, self.sub);
        text(&mut out, "nonce");
        bytes(&mut out, nonce);
        out
    }
}

/// 「[Opus 5.6] `line` is taken back by `iss`, who gave it. The spec writes it with an empty nonce, which go-ucan」
/// 「[Opus 5.6] refuses, so it has one.」
#[derive(Clone, Copy)]
pub struct TakenBack<'a> {
    pub line: &'a Id,
    pub iss: &'a str,
}

impl TakenBack<'_> {
    pub fn to_sign(&self, nonce: &[u8; NONCE]) -> Vec<u8> {
        let mut out = envelope(INVOCATION, 7);
        text(&mut out, "cmd");
        text(&mut out, "/ucan/revoke");
        text(&mut out, "exp");
        out.push(NULL);
        text(&mut out, "iss");
        text(&mut out, self.iss);
        text(&mut out, "prf");
        out.push(EMPTY_LIST);
        text(&mut out, "sub");
        text(&mut out, self.iss);
        text(&mut out, "args");
        out.push(0xa1);
        text(&mut out, "revoke");
        // 「[Opus 5.6] A link in DAG-CBOR: tag 42, and a zero before the CID.」
        out.extend_from_slice(&[0xd8, 0x2a]);
        bytes(&mut out, &[&[0][..], &self.line.bytes()].concat());
        text(&mut out, "nonce");
        bytes(&mut out, nonce);
        out
    }
}

/// 「[Opus 5.6] What was signed, with its signature: the line as it travels.」
pub fn sealed(signature: &[u8; SIGNATURE], signed: &[u8]) -> Vec<u8> {
    [&SIGNATURE_FOLLOWS, &signature[..], signed].concat()
}

/// 「[Opus 5.6] Nothing where `sealed` is what `says` writes, signed by `by`. Else why not.」
pub fn is_said(sealed: &[u8], by: &str, says: impl Fn(&[u8; NONCE]) -> Vec<u8>) -> Result<(), NotSaid> {
    let (signature, signed) = sealed
        .strip_prefix(&SIGNATURE_FOLLOWS)
        .and_then(|rest| rest.split_at_checked(SIGNATURE))
        .ok_or(NotSaid::Another)?;
    let nonce = signed.last_chunk::<NONCE>().ok_or(NotSaid::Another)?;
    if signed != says(nonce) {
        return Err(NotSaid::Another);
    }
    let key = didkey::decode(by).map_err(|e| NotSaid::NotSigned(e.to_string()))?;
    let key = libp2p_identity::ed25519::PublicKey::try_from_bytes(&key).map_err(|e| NotSaid::NotSigned(e.to_string()))?;
    if !key.verify(signed, signature) {
        return Err(NotSaid::NotSigned("the signature does not verify".into()));
    }
    Ok(())
}

/// 「[Opus 5.6] What a line is known by: its CID, of its bytes as they travel.」
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Id([u8; 32]);

impl Id {
    pub fn of(sealed: &[u8]) -> Self {
        Self(Sha256::digest(sealed).into())
    }

    /// 「[Opus 5.6] CID version 1, DAG-CBOR, sha2-256 of 32 bytes.」
    fn bytes(&self) -> Vec<u8> {
        [&[0x01, 0x71, 0x12, 0x20][..], &self.0].concat()
    }
}

/// 「[Opus 5.6] As CIDs are written: a `b`, and base32 in lower case with no padding.」
impl fmt::Display for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        use fmt::Write;
        let letter = |five: u32| match u8::try_from(five & 31).unwrap_or_default() {
            n @ 0..26 => char::from(b'a' + n),
            n => char::from(b'2' + n - 26),
        };
        f.write_char('b')?;
        let (mut held, mut bits) = (0u32, 0);
        for byte in self.bytes() {
            held = (held << 8) | u32::from(byte);
            bits += 8;
            while bits >= 5 {
                bits -= 5;
                f.write_char(letter(held >> bits))?;
            }
            held &= (1 << bits) - 1;
        }
        if bits > 0 {
            f.write_char(letter(held << (5 - bits)))?;
        }
        Ok(())
    }
}

/// 「[Opus 5.6] What is signed, up to what it says, in DAG-CBOR: a map's keys by their length, then by their」
/// 「[Opus 5.6] letters.」
fn envelope(kind: &str, says: u8) -> Vec<u8> {
    let mut out = vec![0xa2];
    text(&mut out, "h");
    bytes(&mut out, &ED25519_DAG_CBOR);
    text(&mut out, kind);
    out.push(0xa0 | says);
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
    match u8::try_from(len) {
        Ok(short @ 0..24) => out.push(major | short),
        Ok(long) => out.extend_from_slice(&[major | 24, long]),
        // 「[Opus 5.6] No such did:key: what is written is then no line that anybody signed.」
        Err(_) => out.push(0xff),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // 「[Opus 5.6] Written by go-ucan, as QNTX has it (ats/ucan), with these keys and this nonce. QNTX holds the」
    // 「[Opus 5.6] first of them to be so where ROBERT's own line names the passkey's key, and the second to end it.」
    const FINE: &[u8] = include_bytes!("../testdata/alice-by-the-passkey.cbor");
    const BACK: &[u8] = include_bytes!("../testdata/taken-back.cbor");
    const AT: [u8; NONCE] = [7; NONCE];

    fn key(seed: u8) -> (libp2p_identity::ed25519::Keypair, String) {
        let secret = libp2p_identity::ed25519::SecretKey::try_from_bytes([seed; 32]).unwrap();
        let key = libp2p_identity::ed25519::Keypair::from(secret);
        let did = didkey::encode(&key.public().to_bytes());
        (key, did)
    }

    fn signed(key: &libp2p_identity::ed25519::Keypair, said: &[u8]) -> Vec<u8> {
        sealed(&key.sign(said).try_into().unwrap(), said)
    }

    #[test]
    fn a_line_and_its_taking_back_are_the_bytes_go_ucan_writes() {
        let ((_, robert), (passkey, bob), (_, alice)) = (key(3), key(4), key(5));
        let fine = Line { aud: &alice, cmd: "/read", sub: &robert, iss: &bob };
        assert_eq!(signed(&passkey, &fine.to_sign(&AT)), FINE);
        let id = Id::of(FINE);
        assert_eq!(id.to_string(), "bafyreif5nysr4nfkvqzefpmv2enrhrpde3drogpksb7e2mry4mdkf2to64");
        assert_eq!(signed(&passkey, &TakenBack { line: &id, iss: &bob }.to_sign(&AT)), BACK);
    }

    #[test]
    fn a_line_is_what_it_says_and_whose_it_says() {
        let ((other, robert), (_, bob), (_, alice)) = (key(3), key(4), key(5));
        let fine = Line { aud: &alice, cmd: "/read", sub: &robert, iss: &bob };
        assert_eq!(is_said(FINE, &bob, |nonce| fine.to_sign(nonce)), Ok(()));
        for else_ in [
            Line { aud: &bob, ..fine },
            Line { cmd: "/speak", ..fine },
            Line { sub: &alice, ..fine },
            Line { iss: &robert, ..fine },
        ] {
            assert_eq!(is_said(FINE, &bob, |nonce| else_.to_sign(nonce)), Err(NotSaid::Another));
        }
        assert_eq!(is_said(BACK, &bob, |nonce| fine.to_sign(nonce)), Err(NotSaid::Another));
        assert_eq!(is_said(&[], &bob, |nonce| fine.to_sign(nonce)), Err(NotSaid::Another));
        let by_another = signed(&other, &fine.to_sign(&AT));
        assert!(matches!(is_said(&by_another, &bob, |nonce| fine.to_sign(nonce)), Err(NotSaid::NotSigned(_))));
    }
}
