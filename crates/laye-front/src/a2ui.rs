//! 「[Opus 5.6] The A2UI an agent says beside its words, read off a2a-lf's parts as laye-said reads A2A's JSON.」

use laye_said::{Result, broke};
use a2a::Part;
use serde_json::Value;

#[cfg(test)]
use laye_said::a2ui::MIME;

pub fn messages_of(parts: &[Part]) -> Result<Vec<Value>> {
    let parts = parts
        .iter()
        .map(serde_json::to_value)
        .collect::<core::result::Result<Vec<_>, serde_json::Error>>()
        .map_err(|e| broke(format!("what was said does not write as A2A's JSON: {e}")))?;
    laye_said::a2ui::messages_of(&parts)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use serde_json::json;

    fn parts(v: Value) -> Vec<Part> {
        serde_json::from_value(v).unwrap()
    }

    #[test]
    fn what_says_no_a2ui_has_none() {
        assert_eq!(
            messages_of(&parts(
                json!([{ "text": "the tide is in" }, { "data": [1] }])
            ))
            .unwrap(),
            Vec::<Value>::new()
        );
    }

    #[test]
    fn a2ui_is_its_messages_in_the_order_said_by_either_name_of_its_type() {
        let one = json!({ "version": "1.0", "deleteSurface": { "surfaceId": "a" } });
        let two = json!({ "version": "1.0", "deleteSurface": { "surfaceId": "b" } });
        let said = parts(json!([
            { "text": "x" },
            { "data": [one], "metadata": { "mimeType": MIME } },
            { "data": [two], "mediaType": MIME },
        ]));
        assert_eq!(messages_of(&said).unwrap(), vec![one, two]);
    }

    #[test]
    fn a2ui_that_is_no_list_of_messages_says_which_part() {
        let said =
            parts(json!([{ "text": "x" }, { "data": { "version": "1.0" }, "mediaType": MIME }]));
        assert_eq!(
            messages_of(&said).unwrap_err().title(),
            "A2UI data is a list of A2UI messages, and part 1's is not"
        );
        let said = parts(json!([{ "data": [{ "version": "1.0" }, "x"], "mediaType": MIME }]));
        assert_eq!(
            messages_of(&said).unwrap_err().title(),
            "A2UI data is a list of A2UI messages, and part 0's message 1 is no object"
        );
    }
}
