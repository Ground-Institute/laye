//! 「[Opus 5.5] Whether two of laye's names for a person are one human.」

// "its the move of User from QNTX to laye bro, so laye truly owns identity"
// "they are all me."
//
// 「[Opus 5.5] A person is kept by the route they came in by. The User laye keeps holds every」
// 「[Opus 5.5] route of one human (/routes/<route>), so two routes of one User are one person.」
// 「[Opus 5.5] What was kept by a route stays as it was kept, and is read as its human's.」

use crate::{Result, broke};
use std::collections::BTreeMap;

use crate::Store;

/// 「[Opus 5.5] The id of the User a route reaches: `/routes/<route>`.」
pub const ROUTES: &str = "/routes/";

/// 「[Opus 5.5] The id of the human a person is: their User's, or what they are named by where」
/// 「[Opus 5.5] laye keeps no User for them, which an id of a User is too.」
pub async fn human<K: Store>(kept: &K, person: &str) -> Result<String> {
    if person.is_empty() {
        return Ok(String::new());
    }
    let at = format!("{ROUTES}{person}");
    match kept.get(&at).await? {
        Some(kv) => match String::from_utf8(kv.value) {
            Ok(id) if !id.is_empty() => Ok(id),
            Ok(_) => Err(broke(format!("what is kept at {at} is no id: it is empty"))),
            Err(e) => Err(broke(format!("what is kept at {at} is no id: {e}"))),
        },
        None => Ok(person.to_string()),
    }
}

/// 「[Opus 5.5] Whether a and b are one human. Nobody is nobody's.」
pub async fn same<K: Store>(kept: &K, a: &str, b: &str) -> Result<bool> {
    Humans::of(kept).same(a, b).await
}

/// 「[Opus 5.6] The human each person asked about is, each read from the store once: for whoever asks it」
/// 「[Opus 5.6] of many things at a time, and is done with it then.」
pub struct Humans<'k, K> {
    kept: &'k K,
    read: BTreeMap<String, String>,
}

impl<'k, K: Store> Humans<'k, K> {
    pub fn of(kept: &'k K) -> Self {
        Self { kept, read: BTreeMap::new() }
    }

    /// 「[Opus 5.6] As same, above.」
    pub async fn same(&mut self, a: &str, b: &str) -> Result<bool> {
        if a.is_empty() || b.is_empty() {
            return Ok(false);
        }
        if a == b {
            return Ok(true);
        }
        for person in [a, b] {
            if !self.read.contains_key(person) {
                let is = human(self.kept, person).await?;
                self.read.insert(person.to_string(), is);
            }
        }
        Ok(self.read.get(a) == self.read.get(b))
    }
}
