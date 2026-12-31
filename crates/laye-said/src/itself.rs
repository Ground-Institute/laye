//! 「[Opus 5.6] What laye says of itself, to anyone who asks: its key at did.json.」

use serde_json::{Value, json};

/// 「[Opus 5.6] Where a key's document is served.」
pub const PATH: &str = "/.well-known/did.json";

/// 「[Opus 5.6] laye's DID document: its key, and nothing else.」
pub fn document(did: &str) -> Value {
    let key = format!("{did}#{}", did.trim_start_matches("did:key:"));
    json!({
        "@context": "https://www.w3.org/ns/did/v1",
        "id": did,
        "verificationMethod": [{
            "id": key,
            "type": "Ed25519VerificationKey2020",
            "controller": did,
            "publicKeyMultibase": did.trim_start_matches("did:key:"),
        }],
        "authentication": [key],
    })
}
