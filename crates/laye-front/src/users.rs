//! 「[Fable 5.2] The User, held by laye: one record per human, with the keys and accounts」
//! 「[Fable 5.2] that reach them, kept in etcd beside the passkeys.」

// "laye owns identity, laye owns login, laye owns A2A"
// "is it simply something that needs to kind of like, move from QNTX to laye ?"
// "because this is a very normal thing."
// "laye needs to keep being there when qntx is down"
//
// 「[Fable 5.2] A person at laye was one string: the root identity or the invited account」
// 「[Fable 5.2] that admitted them. Two routes of one human were two persons. A User is the」
// 「[Fable 5.2] human: each route names the User it reaches, and the User holds every route.」
// 「[Fable 5.2] As QNTX's record is (internal/access/users.go): keys, and accounts each with」
// 「[Fable 5.2] the signed binding that proved it. What a person is on a node stays the node's.」
//
// 「[Fable 5.2] laye writes a User and nothing reads one yet: who is root, whom a passkey」
// 「[Fable 5.2] speaks for and what a session says go by the string, as they did.」

use laye_me::SignedBinding;
use serde::{Deserialize, Serialize};

use crate::etcd::{Etcd, Op};

/// 「[Fable 5.2] Where a User is kept, by its id: `/users/<id>`.」
pub const USERS: &str = "/users/";
/// 「[Fable 5.2] The id of the User a route reaches: `/routes/<route>`. A route is a did:key」
/// 「[Fable 5.2] or an account as its provider names it.」
pub const ROUTES: &str = "/routes/";

/// 「[Fable 5.2] What made a key, as QNTX names it (access.OriginBrowser, OriginDevice): the」
/// 「[Fable 5.2] key a browser's laye holds, or the key a passkey derives on one device.」
pub const BROWSER: &str = "BROWSER";
pub const DEVICE: &str = "DEVICE";

/// 「[Fable 5.2] How often a User is written again when another laye wrote between.」
const TRIES: usize = 5;

/// 「[Fable 5.2] One did:key a User holds. None of them is the User.」
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Key {
    pub did: String,
    pub origin: String,
}

/// 「[Fable 5.2] One account a User holds, as its provider names it, with the binding that」
/// 「[Fable 5.2] last proved it: kept as presented, so its signer can be asked about again.」
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Account {
    pub provider: String,
    pub canonical_id: String,
    #[serde(default)]
    pub handle: String,
    #[serde(default)]
    pub binding: Option<SignedBinding>,
}

/// 「[Fable 5.2] A human being, as laye keeps them.」
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct User {
    pub id: String,
    /// 「[Fable 5.2] What the person calls themselves. Empty is a person who has not said.」
    #[serde(default)]
    pub name: String,
    pub keys: Vec<Key>,
    pub accounts: Vec<Account>,
    /// 「[Fable 5.2] The laye that made the record.」
    pub by: String,
    pub at: u64,
}

impl User {
    /// 「[Fable 5.2] Whether a route reaches this User: a key it holds, or an account.」
    pub fn reached_by(&self, route: &str) -> bool {
        self.keys.iter().any(|k| k.did == route)
            || self.accounts.iter().any(|a| a.canonical_id == route)
    }

    /// 「[Fable 5.2] The route written onto the User as the key or the account it is, the」
    /// 「[Fable 5.2] newest binding over the last. Whether anything changed.」
    fn hold(&mut self, route: &str, origin: &str, binding: Option<&SignedBinding>) -> bool {
        if is_key(route) {
            if self.keys.iter().any(|k| k.did == route) {
                return false;
            }
            self.keys.push(Key {
                did: route.into(),
                origin: origin.into(),
            });
            return true;
        }
        let handle = binding
            .and_then(|b| b.claim.handle.clone())
            .unwrap_or_default();
        let provider = binding
            .map(|b| b.claim.provider.clone())
            .unwrap_or_default();
        match self.accounts.iter_mut().find(|a| a.canonical_id == route) {
            Some(held) => {
                let Some(binding) = binding else {
                    return false;
                };
                let same = held
                    .binding
                    .as_ref()
                    .is_some_and(|b| b.signature == binding.signature);
                if same {
                    return false;
                }
                held.binding = Some(binding.clone());
                held.provider = provider;
                held.handle = handle;
                true
            }
            None => {
                self.accounts.push(Account {
                    provider,
                    canonical_id: route.into(),
                    handle,
                    binding: binding.cloned(),
                });
                true
            }
        }
    }
}

/// 「[Fable 5.2] Whether a route is a key: a did:key, whose signature is the whole proof.」
fn is_key(route: &str) -> bool {
    route.starts_with("did:key:")
}

/// 「[Fable 5.2] What a sign-in or an enrolment proved of one person.」
pub struct Proven<'a> {
    /// 「[Fable 5.2] The route that admitted them: the person, as laye keys them today.」
    pub route: &'a str,
    /// 「[Fable 5.2] The binding that reached the route, when it is an account.」
    pub binding: Option<&'a SignedBinding>,
    /// 「[Fable 5.2] The keys their passkey derived, one on each device it stands on.」
    pub devices: &'a [String],
    /// 「[Fable 5.2] The other routes that reach the same human: every root identity, for a」
    /// 「[Fable 5.2] root. There is one ROOT User, and listing several is how that one is」
    /// 「[Fable 5.2] reached from more than one place (QNTX ADR-030).」
    pub same_as: &'a [String],
}

async fn id_at(etcd: &Etcd, route: &str) -> Result<Option<(String, i64)>, String> {
    let at = format!("{ROUTES}{route}");
    match etcd.get(&at).await? {
        Some(kv) => String::from_utf8(kv.value)
            .map(|id| Some((id, kv.mod_revision)))
            .map_err(|e| format!("what is kept at {at} is no id: {e}")),
        None => Ok(None),
    }
}

/// 「[Fable 5.2] The User a route reaches, when laye keeps one.」
pub async fn reached(etcd: &Etcd, route: &str) -> Result<Option<User>, String> {
    let Some((id, _)) = id_at(etcd, route).await? else {
        return Ok(None);
    };
    let at = format!("{USERS}{id}");
    match etcd.get(&at).await? {
        Some(kv) => serde_json::from_slice(&kv.value)
            .map(Some)
            .map_err(|e| format!("the User kept at {at} does not read: {e}")),
        None => Err(format!(
            "{ROUTES}{route} names {id}, and no User is kept at {at}"
        )),
    }
}

fn fresh_id() -> String {
    (0..16)
        .map(|_| format!("{:02x}", rand::random::<u8>()))
        .collect()
}

/// 「[Fable 5.2] The User what was proven reaches, kept: the one the route already names,」
/// 「[Fable 5.2] else the one another route of the same human names, else a new one. The route」
/// 「[Fable 5.2] and the device keys are written onto it, each naming it. Written only where」
/// 「[Fable 5.2] nothing changed underneath, so two layes proving two routes of one human at」
/// 「[Fable 5.2] once make one User.」
pub async fn joined(
    etcd: &Etcd,
    laye: &str,
    proven: &Proven<'_>,
    now: u64,
) -> Result<User, String> {
    for _ in 0..TRIES {
        // 「[Fable 5.2] Each key written, and the revision it was read at.」
        let mut unchanged: Vec<(String, i64)> = Vec::new();
        let mine = id_at(etcd, proven.route).await?;
        let mut id = mine.as_ref().map(|(id, _)| id.clone());
        if id.is_none() {
            for other in proven.same_as.iter().filter(|r| r.as_str() != proven.route) {
                match id_at(etcd, other).await? {
                    Some((theirs, _)) => {
                        id = Some(theirs);
                        break;
                    }
                    // 「[Fable 5.2] A new User is made only while none of them names one.」
                    None => unchanged.push((format!("{ROUTES}{other}"), 0)),
                }
            }
        }
        let (mut user, revision) = match &id {
            Some(id) => {
                let at = format!("{USERS}{id}");
                let Some(kv) = etcd.get(&at).await? else {
                    return Err(format!("a route names {id}, and no User is kept at {at}"));
                };
                let user: User = serde_json::from_slice(&kv.value)
                    .map_err(|e| format!("the User kept at {at} does not read: {e}"))?;
                (user, kv.mod_revision)
            }
            None => (
                User {
                    id: fresh_id(),
                    name: String::new(),
                    keys: Vec::new(),
                    accounts: Vec::new(),
                    by: laye.into(),
                    at: now,
                },
                0,
            ),
        };
        if id.is_some() {
            // 「[Fable 5.2] Joined to a User that stands: the routes not found do not guard it.」
            unchanged.clear();
        }
        let mut changed = user.hold(proven.route, BROWSER, proven.binding);
        let mut ops = Vec::new();
        if mine.is_none() {
            unchanged.push((format!("{ROUTES}{}", proven.route), 0));
            ops.push(Op::Put(
                format!("{ROUTES}{}", proven.route),
                user.id.clone().into_bytes(),
            ));
        }
        for device in proven.devices {
            match id_at(etcd, device).await? {
                Some((theirs, _)) if theirs == user.id => {}
                Some((theirs, _)) => {
                    return Err(format!(
                        "the device key {device} reaches the User {theirs}, and {} proved it for {}",
                        proven.route, user.id
                    ));
                }
                None => {
                    unchanged.push((format!("{ROUTES}{device}"), 0));
                    ops.push(Op::Put(
                        format!("{ROUTES}{device}"),
                        user.id.clone().into_bytes(),
                    ));
                }
            }
            changed |= user.hold(device, DEVICE, None);
        }
        if !changed && ops.is_empty() {
            return Ok(user);
        }
        let at = format!("{USERS}{}", user.id);
        unchanged.push((at.clone(), revision));
        let record = serde_json::to_vec(&user).map_err(|e| e.to_string())?;
        ops.push(Op::Put(at, record));
        let guards: Vec<(&str, i64)> = unchanged.iter().map(|(k, r)| (k.as_str(), *r)).collect();
        if etcd.txn(&guards, ops).await? {
            return Ok(user);
        }
        // 「[Fable 5.2] Another laye wrote between the reading and the writing.」
    }
    Err(format!(
        "the User {} reaches kept changing under laye as often as it was written, {TRIES} times",
        proven.route
    ))
}

#[cfg(test)]
mod tests {
    use super::{BROWSER, DEVICE, Key, User};

    fn nobody() -> User {
        User {
            id: "a".into(),
            name: String::new(),
            keys: Vec::new(),
            accounts: Vec::new(),
            by: "did:key:laye".into(),
            at: 1,
        }
    }

    #[test]
    fn a_route_is_held_once_as_the_key_or_the_account_it_is() {
        let mut user = nobody();
        assert!(user.hold("did:key:z6MkBrowser", BROWSER, None));
        assert!(!user.hold("did:key:z6MkBrowser", DEVICE, None));
        assert_eq!(
            user.keys,
            [Key {
                did: "did:key:z6MkBrowser".into(),
                origin: BROWSER.into()
            }]
        );
        assert!(user.hold("github:1", BROWSER, None));
        assert!(!user.hold("github:1", BROWSER, None));
        assert_eq!(user.accounts.len(), 1);
        assert!(user.reached_by("github:1"));
        assert!(user.reached_by("did:key:z6MkBrowser"));
        assert!(!user.reached_by("github:2"));
    }
}
