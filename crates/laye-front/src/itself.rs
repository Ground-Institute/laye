//! What laye says of itself, to anyone who asks: its key at did.json, and on
//! its card, that it is laye, where it was reached, and the node it stands in
//! front of.

// "The Node should state their own name right?"
// "so, in a sense, both laye and qntx need to have this, essentially"
// "I recommend the agent card over did.json."
// "yes"

use serde_json::{Value, json};

/// Where a key's document is served.
pub const PATH: &str = "/.well-known/did.json";

/// The extension on laye's card that names the node behind it.
pub const IN_FRONT_OF_URI: &str =
    "https://github.com/Ground-Institute/laye/blob/main/crates/laye-front/src/itself.rs";

/// The extension on QNTX's card that carries the node's key and origin
/// (QNTX server/a2a_card.go nodeExtensionURI).
const QNTX_NODE_URI: &str =
    "https://github.com/teranos/QNTX/blob/main/docs/adr/ADR-039-sigils.md#the-node-extension-v1";

/// laye's DID document: its key, and nothing else.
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

/// The node laye stands in front of: its key, as laye was given it, and its
/// name and origin as the node's own card says them. What the node did not
/// say is said as why.
pub fn in_front_of(node_did: &str, card: Result<Value, String>) -> Value {
    let card = match card {
        Err(why) => return json!({ "id": node_did, "unanswered": why }),
        Ok(card) => card,
    };
    let said = card
        .pointer("/capabilities/extensions")
        .and_then(Value::as_array)
        .and_then(|all| {
            all.iter()
                .find(|e| e.get("uri").and_then(Value::as_str) == Some(QNTX_NODE_URI))
        })
        .and_then(|e| e.get("params"))
        .cloned()
        .unwrap_or_default();
    let said_id = said.get("did").and_then(Value::as_str).unwrap_or_default();
    if said_id != node_did {
        return json!({
            "id": node_did,
            "unanswered": format!("the card of the node behind laye names the key {said_id:?}, not {node_did}"),
        });
    }
    let mut node = serde_json::Map::new();
    node.insert("id".into(), Value::from(node_did));
    if let Some(name) = card.get("name") {
        node.insert("name".into(), name.clone());
    }
    if let Some(origin) = said.get("origin") {
        node.insert("origin".into(), origin.clone());
    }
    Value::Object(node)
}

#[cfg(test)]
#[allow(clippy::indexing_slicing)]
mod tests {
    use super::*;

    const LAYE: &str = "did:key:z6MkLaye";
    const L: &str = "did:key:z6MkfvbCFgdjRCDcz4Urph5uTLjfThZUUxkQ4ekRhmSscSu2";

    fn card_of(did: &str) -> Value {
        json!({
            "name": "l",
            "capabilities": {"extensions": [{
                "uri": QNTX_NODE_URI,
                "params": {"did": did, "origin": "http://l.localhost:8780"},
            }]},
        })
    }

    #[test]
    fn did_json_is_laye_s_key_alone() {
        let doc = document(LAYE);
        assert_eq!(doc["id"], LAYE);
        assert!(doc.get("name").is_none());
        assert!(doc.get("in_front_of").is_none());
    }

    #[test]
    fn the_node_behind_laye_is_named_as_its_card_says() {
        assert_eq!(
            in_front_of(L, Ok(card_of(L))),
            json!({"id": L, "name": "l", "origin": "http://l.localhost:8780"})
        );
    }

    #[test]
    fn a_node_that_did_not_answer_is_said_with_why() {
        assert_eq!(
            in_front_of(L, Err("connection refused".into())),
            json!({"id": L, "unanswered": "connection refused"})
        );
    }

    #[test]
    fn a_card_naming_another_key_names_no_node() {
        let named = in_front_of(L, Ok(card_of("did:key:z6MkOther")));
        assert_eq!(named["id"], L);
        assert!(named.get("name").is_none(), "a name said by another key");
    }
}
