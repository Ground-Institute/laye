//! What laye says of itself, to anyone who asks, beside its key: that it is
//! laye, the origin it was reached at, and the node it stands in front of.

// "The Node should state their own name right?"
// "so, in a sense, both laye and qntx need to have this, essentially"
// 「[Opus 5.5] QNTX says the same of itself at the same path, its name and its origin beside its key (QNTX #1886).」

use serde_json::{Value, json};

/// Where a key's document is served.
pub const PATH: &str = "/.well-known/did.json";

/// laye's document, as served from `origin`: laye's `did`, and the node with
/// the key `node_did` that laye stands in front of, with what that node
/// answered of itself.
pub fn document(did: &str, origin: &str, node_did: &str, answered: Result<Value, String>) -> Value {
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
        "name": "laye",
        "origin": origin,
        "in_front_of": in_front_of(node_did, answered),
    })
}

/// The node laye stands in front of: its key, as laye was given it, and its
/// name and origin as the node says them. What the node did not say is said
/// as why.
fn in_front_of(node_did: &str, answered: Result<Value, String>) -> Value {
    let said = match answered {
        Err(why) => return json!({ "id": node_did, "unanswered": why }),
        Ok(said) => said,
    };
    let said_id = said.get("id").and_then(Value::as_str).unwrap_or_default();
    if said_id != node_did {
        return json!({
            "id": node_did,
            "unanswered": format!("the node behind laye answered with the key {said_id:?}, not {node_did}"),
        });
    }
    let mut node = serde_json::Map::new();
    node.insert("id".into(), Value::from(node_did));
    for field in ["name", "origin"] {
        if let Some(v) = said.get(field) {
            node.insert(field.into(), v.clone());
        }
    }
    Value::Object(node)
}

#[cfg(test)]
#[allow(clippy::indexing_slicing)]
mod tests {
    use super::*;

    const LAYE: &str = "did:key:z6MkLaye";
    const L: &str = "did:key:z6MkfvbCFgdjRCDcz4Urph5uTLjfThZUUxkQ4ekRhmSscSu2";

    #[test]
    fn laye_says_it_is_laye_and_names_the_node_behind_it() {
        let l = json!({"id": L, "name": "l", "origin": "http://l.localhost:8780"});
        let doc = document(LAYE, "https://l.sbvh.nl", L, Ok(l));
        assert_eq!(doc["id"], LAYE);
        assert_eq!(doc["name"], "laye");
        assert_eq!(
            doc["origin"], "https://l.sbvh.nl",
            "the origin laye was reached at"
        );
        assert_eq!(
            doc["in_front_of"],
            json!({"id": L, "name": "l", "origin": "http://l.localhost:8780"})
        );
    }

    #[test]
    fn a_node_that_did_not_answer_is_said_with_why() {
        let doc = document(
            LAYE,
            "https://l.sbvh.nl",
            L,
            Err("connection refused".into()),
        );
        assert_eq!(
            doc["in_front_of"],
            json!({"id": L, "unanswered": "connection refused"})
        );
    }

    #[test]
    fn a_node_answering_with_another_key_is_not_named() {
        let other = json!({"id": "did:key:z6MkOther", "name": "k"});
        let doc = document(LAYE, "https://l.sbvh.nl", L, Ok(other));
        assert_eq!(doc["in_front_of"]["id"], L);
        assert!(
            doc["in_front_of"].get("name").is_none(),
            "a name said by another key"
        );
    }
}
