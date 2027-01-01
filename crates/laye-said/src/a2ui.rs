//! 「[Opus 5.6] The A2UI an agent says beside its words, as laye keeps it.」

// "Getting A2UI pieces to show up in another session from this one"
// "i expect my own workflow to not change"
//
// 「[Opus 5.6] A2UI over A2A, the v1.0 extension specification at the commit laye pins」
// 「[Opus 5.6] (parity/a2ui_v1.0_36725ee/SOURCE): a DataPart whose metadata mimeType is」
// 「[Opus 5.6] application/a2ui+json carries A2UI messages, and of its data:」
// "It MUST be an array of messages."
// 「[Opus 5.6] a2a-lf's Part has A2A's own mediaType beside metadata, which the A2UI SDK」
// 「[Opus 5.6] sets to the same (python/a2ui_a2a/src/a2ui/a2a/_compat.py make_data_part).」

use crate::{Result, broke};
use serde_json::Value;

/// 「[Opus 5.6] The MIME type of a part that carries A2UI v1.0 messages.」
pub const MIME: &str = "application/a2ui+json";

/// 「[Opus 5.6] Whether a part, as A2A writes one in JSON, says it carries A2UI.」
pub fn is_a2ui(part: &Value) -> bool {
    let of = |v: Option<&Value>| v.and_then(Value::as_str) == Some(MIME);
    of(part.get("mediaType")) || of(part.get("metadata").and_then(|m| m.get("mimeType")))
}

/// 「[Opus 5.6] Every A2UI message among `parts`, in the order said; or why what a part」
/// 「[Opus 5.6] says is A2UI is no list of A2UI messages, by the part's place among them.」
pub fn messages_of(parts: &[Value]) -> Result<Vec<Value>> {
    let mut messages = Vec::new();
    for (at, part) in parts.iter().enumerate() {
        if !is_a2ui(part) {
            continue;
        }
        let Some(said) = part.get("data").and_then(Value::as_array) else {
            return Err(broke(format!(
                "A2UI data is a list of A2UI messages, and part {at}'s is not"
            )));
        };
        if let Some(i) = said.iter().position(|m| !m.is_object()) {
            return Err(broke(format!(
                "A2UI data is a list of A2UI messages, and part {at}'s message {i} is no object"
            )));
        }
        messages.extend(said.iter().cloned());
    }
    Ok(messages)
}
