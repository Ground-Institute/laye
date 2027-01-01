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

use laye_said::{Refusable, Result, broke};
use sacred_error::Error;
use laye_me::SignedBinding;
use serde::{Deserialize, Serialize};

use crate::etcd::{Etcd, Op, Stays};

/// 「[Fable 5.2] Where a User is kept, by its id: `/users/<id>`.」
pub const USERS: &str = "/users/";
/// 「[Fable 5.2] The id of the User a route reaches: `/routes/<route>`. A route is a did:key」
/// 「[Fable 5.2] or an account as its provider names it.」
pub use laye_said::people::ROUTES;

/// 「[Fable 5.2] What made a key, as QNTX names it (access.OriginBrowser, OriginDevice): the」
/// 「[Fable 5.2] key a browser's laye holds, or the key a passkey derives on one device.」
pub const BROWSER: &str = "BROWSER";
pub const DEVICE: &str = "DEVICE";

/// 「[Fable 5.2] The id of the User that goes by a name, by its letters in lower case:」
/// 「[Fable 5.2] `/users/named/<name>`. A name is one User's, in any case of its letters.」
pub const NAMED: &str = "/users/named/";

/// 「[Fable 5.2] How often a User is written again when another laye wrote between.」
const TRIES: usize = 5;

/// 「[Fable 5.2] How long a User's name may be, as a session's may (names::MAX_NAME).」
const MAX_NAME: usize = 64;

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

    /// 「[Opus 5.5] Every route that reaches this User: its accounts, then its keys.」
    pub fn routes(&self) -> Vec<String> {
        self.accounts
            .iter()
            .map(|a| a.canonical_id.clone())
            .chain(self.keys.iter().map(|k| k.did.clone()))
            .collect()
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

async fn id_at(etcd: &Etcd, route: &str) -> Result<Option<(String, i64)>> {
    let at = format!("{ROUTES}{route}");
    match etcd.get(&at).await? {
        Some(kv) => String::from_utf8(kv.value)
            .map(|id| Some((id, kv.mod_revision)))
            .map_err(|e| broke(format!("what is kept at {at} is no id: {e}"))),
        None => Ok(None),
    }
}

/// 「[Fable 5.2] The User a route reaches, when laye keeps one.」
pub async fn reached(etcd: &Etcd, route: &str) -> Result<Option<User>> {
    let Some((id, _)) = id_at(etcd, route).await? else {
        return Ok(None);
    };
    let at = format!("{USERS}{id}");
    match etcd.get(&at).await? {
        Some(kv) => serde_json::from_slice(&kv.value)
            .map(Some)
            .map_err(|e| broke(format!("the User kept at {at} does not read: {e}"))),
        None => Err(broke(format!(
            "{ROUTES}{route} names {id}, and no User is kept at {at}"
        ))),
    }
}

/// 「[Fable 5.2] Why this is no name a User goes by; None when it is one. A name is what a」
/// 「[Fable 5.2] pbt names a person by, `person sbvh`: letters and digits, with a dash, a dot」
/// 「[Fable 5.2] or an underscore between them, and no more than 64 of them.」
pub fn no_name(name: &str) -> Option<String> {
    if name.is_empty() {
        return Some("a name is at least one letter".into());
    }
    if name.len() > MAX_NAME {
        return Some(format!("the name is longer than {MAX_NAME} characters"));
    }
    let inner = |c: char| c == '-' || c == '.' || c == '_';
    if !name.chars().all(|c| c.is_ascii_alphanumeric() || inner(c)) {
        return Some(
            "a name is letters and digits, with a dash, a dot or an underscore between them".into(),
        );
    }
    let ends = |c: Option<char>| c.is_some_and(|c| c.is_ascii_alphanumeric());
    if !ends(name.chars().next()) || !ends(name.chars().last()) {
        return Some("a name begins and ends with a letter or a digit".into());
    }
    None
}

// "it means  person would have to be unique in laye as well"
//
/// 「[Fable 5.2] The person a route reaches says the name they go by. It is said once: the」
/// 「[Fable 5.2] same name again is a yes, another is refused. A name another User goes by,」
/// 「[Fable 5.2] in any case of its letters, is refused. Who says it is whoever signed in」
/// 「[Fable 5.2] with their passkey, so nobody names another.」
pub async fn named(etcd: &Etcd, route: &str, name: &str) -> Refusable<User> {
    let name = name.trim();
    if let Some(why) = no_name(name) {
        return Err((400, broke(why)));
    }
    let unavailable = |why: Error| (503, why);
    for _ in 0..TRIES {
        let Some((id, _)) = id_at(etcd, route).await.map_err(unavailable)? else {
            return Err((
                404,
                broke("laye keeps no User for you yet: sign in with your passkey once, and say it then"),
            ));
        };
        let at = format!("{USERS}{id}");
        let Some(kv) = etcd.get(&at).await.map_err(unavailable)? else {
            return Err((
                500,
                broke(format!("{ROUTES}{route} names {id}, and no User is kept at {at}")),
            ));
        };
        let mut user: User = laye_said::kept_as(&at, &kv.value).map_err(|why| (500, why))?;
        if user.name == name {
            return Ok(user);
        }
        if !user.name.is_empty() {
            return Err((
                409,
                broke(format!("you go by {} at laye, and a name is said once", user.name)),
            ));
        }
        let taken = format!("{NAMED}{}", name.to_ascii_lowercase());
        let holder = etcd.get(&taken).await.map_err(unavailable)?;
        if let Some(held) = &holder
            && held.value != user.id.as_bytes()
        {
            return Err((409, broke(format!("{name} is taken: another person goes by it"))));
        }
        user.name = name.to_string();
        let record = serde_json::to_vec(&user).map_err(|e| (500, broke(format!("the User {name} was not written: {e}"))))?;
        let guards = [
            (at.as_str(), kv.mod_revision),
            (
                taken.as_str(),
                holder.as_ref().map_or(0, |held| held.mod_revision),
            ),
        ];
        let ops = vec![
            Op::Put(at.clone(), record, Stays::UntilTakenOut),
            Op::Put(taken.clone(), user.id.clone().into_bytes(), Stays::UntilTakenOut),
        ];
        if etcd.txn(&guards, ops).await.map_err(unavailable)? {
            return Ok(user);
        }
        // 「[Fable 5.2] Another laye wrote between the reading and the writing.」
    }
    Err((
        503,
        broke(format!("{name} was asked for by others as often as this asked, {TRIES} times; say it again")),
    ))
}

// "that laye itself laye ground institue itself has its own pbt governing itself, and you can see it on github, and that is what verified means"
//
/// 「[Fable 5.2] Every route of the User that goes by a name, exactly as it is written: the」
/// 「[Fable 5.2] keys they hold and their accounts. Empty when no User goes by it, which is a」
/// 「[Fable 5.2] pbt naming a person laye keeps no User for.」
pub async fn routes_of(etcd: &Etcd, name: &str) -> Result<Vec<String>> {
    let at = format!("{NAMED}{}", name.to_ascii_lowercase());
    let Some(named) = etcd.get(&at).await? else {
        return Ok(Vec::new());
    };
    let id = String::from_utf8(named.value)
        .map_err(|e| broke(format!("what is kept at {at} is no id: {e}")))?;
    let kept_at = format!("{USERS}{id}");
    let Some(kv) = etcd.get(&kept_at).await? else {
        return Err(broke(format!("{at} names {id}, and no User is kept at {kept_at}")));
    };
    let user: User = serde_json::from_slice(&kv.value)
        .map_err(|e| broke(format!("the User kept at {kept_at} does not read: {e}")))?;
    if user.name != name {
        return Ok(Vec::new());
    }
    Ok(user
        .keys
        .iter()
        .map(|k| k.did.clone())
        .chain(user.accounts.iter().map(|a| a.canonical_id.clone()))
        .collect())
}

// "and in the future, when you try to login with a root_identity atproto, you get access to the user it belongs to, root in our case"
//
/// 「[Fable 5.2] Every route a laye's settings list as root is written onto the User that」
/// 「[Fable 5.2] goes by the name ground says administers it. There is one ROOT User, and」
/// 「[Fable 5.2] listing several routes is how that one is reached from more than one place」
/// 「[Fable 5.2] (QNTX ADR-030): so a route the list names is that User's, whether or not they」
/// 「[Fable 5.2] ever signed in by it. Without this, a laye that stops listing roots would」
/// 「[Fable 5.2] drop each way in its person had not used yet. A listed route that reaches」
/// 「[Fable 5.2] another User is said and left. Nothing is written while no User goes by the name.」
pub async fn hold_listed(etcd: &Etcd, name: &str, listed: &[String]) -> Result<()> {
    for _ in 0..TRIES {
        let named_at = format!("{NAMED}{}", name.to_ascii_lowercase());
        let Some(named) = etcd.get(&named_at).await? else {
            return Ok(());
        };
        let id = String::from_utf8(named.value)
            .map_err(|e| broke(format!("what is kept at {named_at} is no id: {e}")))?;
        let at = format!("{USERS}{id}");
        let Some(kv) = etcd.get(&at).await? else {
            return Err(broke(format!(
                "{named_at} names {id}, and no User is kept at {at}"
            )));
        };
        let mut user: User = serde_json::from_slice(&kv.value)
            .map_err(|e| broke(format!("the User kept at {at} does not read: {e}")))?;
        if user.name != name {
            return Ok(());
        }
        let mut guards: Vec<(String, i64)> = vec![(at.clone(), kv.mod_revision)];
        let mut ops = Vec::new();
        let mut another: Option<Error> = None;
        for route in listed {
            match id_at(etcd, route).await? {
                Some((theirs, _)) if theirs == user.id => {}
                Some((theirs, _)) => {
                    another = Some(broke(format!(
                        "{route} is listed as a root and reaches the User {theirs}, not {name}'s"
                    )));
                    continue;
                }
                None => {
                    guards.push((format!("{ROUTES}{route}"), 0));
                    ops.push(Op::Put(
                        format!("{ROUTES}{route}"),
                        user.id.clone().into_bytes(),
                        Stays::UntilTakenOut,
                    ));
                }
            }
            user.hold(route, BROWSER, None);
        }
        if ops.is_empty() {
            return another.map_or(Ok(()), Err);
        }
        let record = serde_json::to_vec(&user).map_err(|e| broke(e.to_string()))?;
        ops.push(Op::Put(at, record, Stays::UntilTakenOut));
        let held: Vec<(&str, i64)> = guards.iter().map(|(k, r)| (k.as_str(), *r)).collect();
        if etcd.txn(&held, ops).await? {
            return another.map_or(Ok(()), Err);
        }
        // 「[Fable 5.2] Another laye wrote between the reading and the writing.」
    }
    Err(broke(format!(
        "the User {name} is kept changing under laye as often as the listed routes were written, {TRIES} times"
    )))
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
) -> Result<User> {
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
                    return Err(broke(format!("a route names {id}, and no User is kept at {at}")));
                };
                let user: User = serde_json::from_slice(&kv.value)
                    .map_err(|e| broke(format!("the User kept at {at} does not read: {e}")))?;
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
                Stays::UntilTakenOut,
            ));
        }
        for device in proven.devices {
            match id_at(etcd, device).await? {
                Some((theirs, _)) if theirs == user.id => {}
                Some((theirs, _)) => {
                    return Err(broke(format!(
                        "the device key {device} reaches the User {theirs}, and {} proved it for {}",
                        proven.route, user.id
                    )));
                }
                None => {
                    unchanged.push((format!("{ROUTES}{device}"), 0));
                    ops.push(Op::Put(
                        format!("{ROUTES}{device}"),
                        user.id.clone().into_bytes(),
                        Stays::UntilTakenOut,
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
        let record = serde_json::to_vec(&user).map_err(|e| broke(e.to_string()))?;
        ops.push(Op::Put(at, record, Stays::UntilTakenOut));
        let guards: Vec<(&str, i64)> = unchanged.iter().map(|(k, r)| (k.as_str(), *r)).collect();
        if etcd.txn(&guards, ops).await? {
            return Ok(user);
        }
        // 「[Fable 5.2] Another laye wrote between the reading and the writing.」
    }
    Err(broke(format!(
        "the User {} reaches kept changing under laye as often as it was written, {TRIES} times",
        proven.route
    )))
}

#[cfg(test)]
mod tests {
    use super::{BROWSER, DEVICE, Key, User, no_name};

    #[test]
    fn a_name_is_what_a_pbt_names_a_person_by() {
        for name in ["sbvh", "SBVH", "tim", "tim-de-facile", "a.b_c", "t1m", "x"] {
            assert_eq!(no_name(name), None, "{name}");
        }
        let long = "a".repeat(65);
        for name in [
            "",
            "tim de facile",
            "-tim",
            "tim-",
            "tim/x",
            "tim\nx",
            "t\u{e9}",
            long.as_str(),
        ] {
            assert!(no_name(name).is_some(), "{name:?} is a name");
        }
    }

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
