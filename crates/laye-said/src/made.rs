//! 「[Opus 5.6] A passkey as a browser made it, read and checked: the same at the laye on q and at C.」

// "I should be running on my laye, me being myself as my own operator with my own agents."
// "C being the laye i depend on"

use sacred_error::Error;
use crate::{Refusable, Result, broke};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64URL;
use ciborium::Value;
use serde_json::json;
use sha2::{Digest, Sha256};

use crate::passkeys::{ATTESTED, CEREMONY_LIFE, EDDSA, ES256, PasskeysAt, auth_data, client_data, field, for_us, owner_of};

/// 「[Opus 5.6] What a passkey just made is, and the challenge it was made on, which the asker still has to」
/// 「[Opus 5.6] find to be its own.」
pub struct Made {
    /// 「[Opus 5.6] The credential id, base64url.」
    pub id: String,
    pub alg: i64,
    pub public_key: Vec<u8>,
    pub sign_count: u32,
    /// 「[Opus 5.6] The key the device derived from it.」
    pub owner: String,
    pub challenge: String,
}

/// 「[Opus 5.6] What the browser is asked, to make one for `person`: called `account` and `called` on the」
/// 「[Opus 5.6] device's own sheet.」
pub fn asked(at: &PasskeysAt, person: &str, account: &str, called: &str, challenge: &str) -> serde_json::Value {
    json!({ "publicKey": {
        "rp": { "id": at.rp_id, "name": "laye" },
        "user": { "id": B64URL.encode(Sha256::digest(person.as_bytes())), "name": account, "displayName": called },
        "challenge": challenge,
        "pubKeyCredParams": [
            { "type": "public-key", "alg": EDDSA },
            { "type": "public-key", "alg": ES256 },
        ],
        "timeout": CEREMONY_LIFE * 1000,
        "attestation": "none",
        // 「[Opus 5.6] As QNTX asks (server/auth/handlers.go): Firefox 156 below macOS 26.4 sends an enrolment」
        // 「[Opus 5.6] that does not ask for the platform to its security-key stack.」
        "authenticatorSelection": {
            "authenticatorAttachment": "platform",
            "residentKey": "discouraged",
            "userVerification": "required",
        },
    }})
}

/// 「[Opus 5.6] The passkey a browser answered with, for this relying party.」
pub fn read(body: &serde_json::Value, at: &PasskeysAt) -> Refusable<Made> {
    let bad = |why: Error| (400, why);
    let not = |why: String| bad(broke(why));
    let raw_client = field(body, &["response", "clientDataJSON"]).map_err(bad)?;
    let client = client_data(&raw_client, "webauthn.create", &at.origins).map_err(bad)?;
    let raw_attested = field(body, &["response", "attestationObject"]).map_err(bad)?;
    let attested: Value = ciborium::from_reader(raw_attested.as_slice())
        .map_err(|e| not(format!("the attestation is not CBOR: {e}")))?;
    let Value::Map(attested) = attested else {
        return Err(not("the attestation is not a map".into()));
    };
    let named = |name: &str| {
        attested.iter().find_map(|(k, v)| match k {
            Value::Text(k) if k == name => Some(v.clone()),
            _ => None,
        })
    };
    // 「[Opus 5.6] laye asked for none, and a browser asked for none sends none: laye」
    // 「[Opus 5.6] trusts no maker's statement about an authenticator.」
    if !matches!(named("fmt"), Some(Value::Text(f)) if f == "none") {
        return Err(not(
            "laye asks for no attestation, and this carries one".into()
        ));
    }
    let Some(Value::Bytes(raw_auth)) = named("authData") else {
        return Err(not("the attestation carries no authenticator data".into()));
    };
    let auth = auth_data(&raw_auth).map_err(bad)?;
    for_us(at, &auth).map_err(bad)?;
    if auth.flags & ATTESTED == 0 {
        return Err(not("the authenticator data carries no credential".into()));
    }
    // 「[Opus 5.6] The aaguid (16 bytes), then the credential id's length (2).」
    let len = match auth.rest.get(16..18) {
        Some([hi, lo]) => usize::from(u16::from_be_bytes([*hi, *lo])),
        _ => return Err(not("the credential has no length".into())),
    };
    let id = auth
        .rest
        .get(18..18 + len)
        .ok_or_else(|| not("the credential id is cut short".into()))?;
    let cose = auth.rest.get(18 + len..).unwrap_or_default();
    let (alg, public_key) = cose_key(cose).map_err(bad)?;
    let raw_id = field(body, &["rawId"]).map_err(bad)?;
    if raw_id != id {
        return Err(not("the credential id answered is not the one made".into()));
    }
    // 「[Opus 5.6] A device that derives no key from the passkey is refused, as QNTX」
    // 「[Opus 5.6] refuses it (QNTX-Web passkey.ts):」
    // "the passkey would belong to nobody"
    let owner = owner_of(body, &client.challenge)
        .map_err(bad)?
        .ok_or_else(|| {
            not(
                "this authenticator derived no key, so the passkey would belong to nobody"
                    .into(),
            )
        })?;
    Ok(Made { id: B64URL.encode(id), alg, public_key, sign_count: auth.sign_count, owner, challenge: client.challenge })
}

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

fn bytes_at(map: &[(Value, Value)], key: i128) -> Result<Vec<u8>> {
    match get(map, key) {
        Some(Value::Bytes(b)) => Ok(b.clone()),
        _ => Err(broke(format!("the public key has no bytes at {key}"))),
    }
}

/// 「[Opus 5.6] A COSE key (RFC 9053) as laye keeps it: its algorithm and its bytes.」
fn cose_key(raw: &[u8]) -> Result<(i64, Vec<u8>)> {
    let key: Value =
        ciborium::from_reader(raw).map_err(|e| broke(format!("the public key is not CBOR: {e}")))?;
    let Value::Map(map) = key else {
        return Err(broke("the public key is not a COSE map"));
    };
    let alg = get(&map, 3)
        .and_then(int_of)
        .ok_or_else(|| broke("the public key names no algorithm"))?;
    let alg = i64::try_from(alg).map_err(|e| broke(format!("the algorithm {alg} is none laye knows: {e}")))?;
    let kty = get(&map, 1).and_then(int_of);
    let crv = get(&map, -1).and_then(int_of);
    match (alg, kty, crv) {
        (EDDSA, Some(1), Some(6)) => {
            let x = bytes_at(&map, -2)?;
            if x.len() != 32 {
                return Err(broke("an Ed25519 key is 32 bytes"));
            }
            Ok((EDDSA, x))
        }
        (ES256, Some(2), Some(1)) => {
            let (x, y) = (bytes_at(&map, -2)?, bytes_at(&map, -3)?);
            if x.len() != 32 || y.len() != 32 {
                return Err(broke("a P-256 coordinate is 32 bytes"));
            }
            let mut sec1 = vec![0x04];
            sec1.extend(x);
            sec1.extend(y);
            p256::ecdsa::VerifyingKey::from_sec1_bytes(&sec1)
                .map_err(|e| broke(format!("the P-256 key is not on the curve: {e}")))?;
            Ok((ES256, sec1))
        }
        _ => Err(broke(format!(
            "laye takes EdDSA on Ed25519 and ES256 on P-256, and this is {alg} (kty {kty:?}, crv {crv:?})"
        ))),
    }
}
