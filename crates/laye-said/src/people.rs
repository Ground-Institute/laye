//! 「[Opus 5.5] Whether two of laye's names for a person are one human.」

// "its the move of User from QNTX to laye bro, so laye truly owns identity"
// "they are all me."
//
// 「[Opus 5.5] A person is kept by the route they came in by. The User laye keeps holds every」
// 「[Opus 5.5] route of one human (/routes/<route>), so two routes of one User are one person.」
// 「[Opus 5.5] What was kept by a route stays as it was kept, and is read as its human's.」

use crate::Store;

/// 「[Opus 5.5] The id of the User a route reaches: `/routes/<route>`.」
pub const ROUTES: &str = "/routes/";

/// 「[Opus 5.5] The id of the human a person is: their User's, or what they are named by where」
/// 「[Opus 5.5] laye keeps no User for them, which an id of a User is too.」
pub async fn human<K: Store>(kept: &K, person: &str) -> Result<String, String> {
    if person.is_empty() {
        return Ok(String::new());
    }
    let at = format!("{ROUTES}{person}");
    match kept.get(&at).await? {
        Some(kv) => String::from_utf8(kv.value)
            .ok()
            .filter(|id| !id.is_empty())
            .ok_or_else(|| format!("what is kept at {at} is no id")),
        None => Ok(person.to_string()),
    }
}

/// 「[Opus 5.5] Whether a and b are one human. Nobody is nobody's.」
pub async fn same<K: Store>(kept: &K, a: &str, b: &str) -> Result<bool, String> {
    if a.is_empty() || b.is_empty() {
        return Ok(false);
    }
    if a == b {
        return Ok(true);
    }
    Ok(human(kept, a).await? == human(kept, b).await?)
}
