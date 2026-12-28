//! 「[Opus 5.6] A person at their own account: who laye has them as, where they are signed in, a session logged out, and the」
//! 「[Opus 5.6] account deleted.」

// "I would also be able to see from here which are my identities."
// "You would think that a user is allowed to log out a session from there"
// "once all sessions but the active session isn’t active anymore, that’s when a grayed out button “delete account” would be be clickable"
// "something to be said about like the root account should it be deletable. I don't think so."
//
// 「[Opus 5.6] A session is a key: the app's, or the one a browser's laye holds. laye keeps one row for each that signed in, and」
// 「[Opus 5.6] says of a key logged out when that was. What the key was given before then is not taken after it, and the key comes」
// 「[Opus 5.6] back in by an account proven again since. The node keeps sessions of its own, which laye does not reach.」

use std::collections::{BTreeSet, HashMap};
use std::sync::RwLock;

use laye_said::sessions::Who;
use serde::{Deserialize, Serialize};

use crate::etcd::{Etcd, Op, Stays};
use crate::{connectors, devices, door, island, issuer, passkeys, users};

/// 「[Opus 5.6] A key that signed in: `/users/in/<did>`.」
const IN: &str = "/users/in/";
/// 「[Opus 5.6] When a key was logged out, or the account of a route was deleted: `/users/out/<did or route>`. It stays: the key still」
/// 「[Opus 5.6] holds what let it in, and nothing else says it may not come back with it.」
const OUT: &str = "/users/out/";
/// 「[Opus 5.6] How long a key that signed in is kept from the last time it did. One that comes back after that is kept anew.」
const IN_LIFE: u64 = 30 * 24 * 3600;
/// 「[Opus 5.6] As many as etcd writes at once (its --max-txn-ops), and some left.」
const AT_ONCE: usize = 100;

pub const YOU: &str = "/laye/you";
pub const LOG_OUT: &str = "/laye/you/out";
pub const DELETE: &str = "/laye/you/delete";

/// 「[Opus 5.6] Where a key signed in: laye's app, or its page in a browser.」
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum At {
    Device,
    Browser,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct In {
    /// 「[Opus 5.6] The route it came in by.」
    person: String,
    #[serde(rename = "type")]
    at: At,
    /// 「[Opus 5.6] The account the binding named, as its provider does.」
    #[serde(default)]
    provider: String,
    #[serde(default)]
    handle: String,
    first: u64,
    last: u64,
}

/// 「[Opus 5.6] What was logged out and when, as laye last read it, so every request is held against it.」
#[derive(Debug, Default)]
pub struct Out(RwLock<HashMap<String, u64>>);

impl Out {
    fn at(&self, what: &str) -> Option<u64> {
        self.0.read().unwrap_or_else(|p| p.into_inner()).get(what).copied()
    }

    /// 「[Opus 5.6] Whether the key or the route was logged out since something was issued to them.」
    pub fn since(&self, key: &str, route: &str, issued: u64) -> bool {
        [key, route].iter().any(|what| self.at(what).is_some_and(|out| out >= issued))
    }

    /// 「[Opus 5.6] A key that was logged out is let in by an account proven after that, and by nothing it held before.」
    pub fn lets_in(&self, login: &door::Login, signers: &[String]) -> Result<(), String> {
        let Some(out) = self.at(&login.did) else {
            return Ok(());
        };
        if door::vouched(login, signers)?.iter().any(|b| b.claim.issued_at > out) {
            return Ok(());
        }
        Err(laye_said::governance::say("was-logged-out-sign-in-again", &[("did", &login.did)]))
    }

    /// 「[Opus 5.6] Read again. Several layes on one etcd each hold what the others logged out.」
    pub async fn read(&self, etcd: &Etcd) -> Result<(), String> {
        let mut read = HashMap::new();
        for (at, kv) in etcd.under(OUT).await? {
            let when = String::from_utf8_lossy(&kv.value)
                .parse()
                .map_err(|e| format!("what is kept at {at} is no time: {e}"))?;
            if let Some(what) = at.strip_prefix(OUT) {
                read.insert(what.to_string(), when);
            }
        }
        let mut held = self.0.write().unwrap_or_else(|p| p.into_inner());
        // 「[Opus 5.6] What this laye logged out while it read stays.」
        for (what, when) in held.drain() {
            read.entry(what).and_modify(|r| *r = when.max(*r)).or_insert(when);
        }
        *held = read;
        Ok(())
    }

    fn put(&self, what: &str, when: u64) {
        self.0.write().unwrap_or_else(|p| p.into_inner()).insert(what.to_string(), when);
    }
}

type Said = (u16, serde_json::Value);

fn refused(status: u16, why: impl Into<String>) -> Said {
    (status, serde_json::json!({ "error": why.into() }))
}

fn say(name: &str) -> String {
    laye_said::governance::say(name, &[])
}

/// 「[Opus 5.6] Keeps that a key signed in, by the login that proved it. One the app signed in stays the app's.」
pub async fn came_in(laye: &issuer::Laye<'_>, etcd: &Etcd, body: &[u8], at: At) {
    let Ok(login) = serde_json::from_slice::<door::Login>(body) else {
        return;
    };
    let Ok((person, _)) = laye.who_logs_in(&login) else {
        return;
    };
    let key = format!("{IN}{}", login.did);
    let before = match etcd.get(&key).await {
        Ok(kv) => kv.and_then(|kv| serde_json::from_slice::<In>(&kv.value).ok()),
        Err(why) => {
            eprintln!("laye-front: whether {} signed in before was not read: {why}", login.did);
            None
        }
    };
    let claim = login.bindings.iter().map(|b| &b.claim).find(|c| c.canonical_id == person);
    let row = In {
        at: before.as_ref().map_or(at, |b| if b.at == At::Device { b.at } else { at }),
        provider: claim.map(|c| c.provider.clone()).unwrap_or_default(),
        handle: claim.and_then(|c| c.handle.clone()).unwrap_or_default(),
        first: before.map_or(laye.now, |b| b.first),
        last: laye.now,
        person,
    };
    let kept = match serde_json::to_vec(&row) {
        Ok(value) => etcd.txn(&[], vec![Op::Put(key, value, Stays::For(IN_LIFE))]).await,
        Err(e) => Err(e.to_string()),
    };
    if let Err(why) = kept {
        eprintln!("laye-front: that {} signed in was not kept: {why}", login.did);
    }
}

/// 「[Opus 5.6] The human a session is: every route of theirs, their User where laye keeps one, and each key signed in.」
struct Human {
    routes: BTreeSet<String>,
    user: Option<users::User>,
    ins: Vec<(String, In)>,
}

async fn human(etcd: &Etcd, who: &Who) -> Result<Human, String> {
    let user = users::reached(etcd, &who.route).await?;
    let mut routes: BTreeSet<String> = user.iter().flat_map(users::User::routes).collect();
    routes.insert(who.route.clone());
    let mut ins: Vec<(String, In)> = etcd
        .under(IN)
        .await?
        .into_iter()
        .filter_map(|(at, kv)| {
            let row: In = serde_json::from_slice(&kv.value).ok()?;
            routes.contains(&row.person).then_some(())?;
            Some((at.strip_prefix(IN)?.to_string(), row))
        })
        .collect();
    // 「[Opus 5.6] The active one first, then the one used last.」
    ins.sort_by(|(a, x), (b, y)| (*b == who.key).cmp(&(*a == who.key)).then(y.last.cmp(&x.last)).then(a.cmp(b)));
    Ok(Human { routes, user, ins })
}

fn is_root(laye: &issuer::Laye<'_>, who: &Who, human: &Human) -> bool {
    who.level == issuer::ROOT || human.routes.iter().any(|r| laye.roots.holds(r))
}

/// 「[Opus 5.6] What the person is told of themselves.」
pub async fn told(laye: &issuer::Laye<'_>, etcd: &Etcd, who: &Who) -> Said {
    match telling(laye, etcd, who).await {
        Ok(told) => (200, told),
        Err(why) => refused(503, why),
    }
}

async fn telling(laye: &issuer::Laye<'_>, etcd: &Etcd, who: &Who) -> Result<serde_json::Value, String> {
    let human = human(etcd, who).await?;
    let root = is_root(laye, who, &human);
    let mut name = human.user.as_ref().map(|u| u.name.clone()).unwrap_or_default();
    let mut picture = String::new();
    // 「[Opus 5.6] Each account once: what the User holds, and what a key signed in by.」
    let mut accounts: Vec<(String, String, String)> = Vec::new();
    let held = human.user.iter().flat_map(|u| &u.accounts).map(|a| (&a.canonical_id, &a.provider, &a.handle));
    let came = human.ins.iter().map(|(_, row)| (&row.person, &row.provider, &row.handle));
    for (id, provider, handle) in held.chain(came).filter(|(id, ..)| !id.starts_with("did:key:")) {
        match accounts.iter_mut().find(|(known, ..)| known == id) {
            Some((_, p, h)) => {
                if p.is_empty() { p.clone_from(provider) }
                if h.is_empty() { h.clone_from(handle) }
            }
            None => accounts.push((id.clone(), provider.clone(), handle.clone())),
        }
    }
    let mut identities = Vec::new();
    for (id, provider, handle) in accounts {
        let shown = passkeys::shown_of(etcd, &id).await?.unwrap_or_default();
        if name.is_empty() { name.clone_from(&shown.name) }
        if picture.is_empty() { picture.clone_from(&shown.picture) }
        let account = [handle, shown.account, id].into_iter().find(|s| !s.is_empty()).unwrap_or_default();
        identities.push(serde_json::json!({ "provider": provider, "account": account }));
    }
    let connector = if root {
        let routes: Vec<String> = human.routes.iter().cloned().collect();
        serde_json::json!(connectors::roots_is_signed_in(etcd, laye.did, &routes, laye.now).await?)
    } else {
        serde_json::Value::Null
    };
    let sessions: Vec<serde_json::Value> = human
        .ins
        .iter()
        .map(|(key, row)| serde_json::json!({ "key": key, "type": row.at, "active": *key == who.key, "first": row.first, "last": row.last }))
        .collect();
    Ok(serde_json::json!({
        "name": name, "picture": picture, "level": who.level,
        "identities": identities, "sessions": sessions, "connector": connector,
        "deletable": !root,
    }))
}

/// 「[Opus 5.6] A session of the person's own, logged out: the one they ask in too.」
pub async fn log_out(laye: &issuer::Laye<'_>, etcd: &Etcd, who: &Who, body: &[u8]) -> Said {
    #[derive(Deserialize)]
    struct Asked {
        key: String,
    }
    let Ok(asked) = serde_json::from_slice::<Asked>(body) else {
        return refused(400, say("a-log-out-is-key"));
    };
    let human = match human(etcd, who).await {
        Ok(human) => human,
        Err(why) => return refused(503, why),
    };
    if asked.key.is_empty() || (asked.key != who.key && !human.ins.iter().any(|(key, _)| *key == asked.key)) {
        return refused(404, say("that-is-no-session-of-yours"));
    }
    let ops = vec![
        Op::Put(format!("{OUT}{}", asked.key), laye.now.to_string().into_bytes(), Stays::UntilTakenOut),
        Op::Delete(format!("{IN}{}", asked.key)),
    ];
    match etcd.txn(&[], ops).await {
        Ok(_) => {
            laye.out.put(&asked.key, laye.now);
            (200, serde_json::json!({ "out": asked.key }))
        }
        Err(why) => refused(503, why),
    }
}

/// 「[Opus 5.6] The account, deleted: the User and every route of theirs, their name, their picture, their passkeys, their phones,」
/// 「[Opus 5.6] the keys they said yes to, their connectors' sign-ins, and their invitation. Root's is not. Asked again after it」
/// 「[Opus 5.6] failed halfway, it does what is left: the session it is asked in ends last.」
pub async fn delete(laye: &issuer::Laye<'_>, etcd: &Etcd, who: &Who) -> Said {
    let human = match human(etcd, who).await {
        Ok(human) => human,
        Err(why) => return refused(503, why),
    };
    if is_root(laye, who, &human) {
        return refused(403, say("root-is-not-deleted"));
    }
    if human.ins.iter().any(|(key, _)| *key != who.key) {
        return refused(409, say("log-out-every-other-session-first"));
    }
    match gone(laye, etcd, who, &human).await {
        Ok(()) => {
            eprintln!("laye-front: {} deleted their account", who.person);
            (200, serde_json::json!({ "deleted": true }))
        }
        Err(why) => refused(503, why),
    }
}

async fn gone(laye: &issuer::Laye<'_>, etcd: &Etcd, who: &Who, human: &Human) -> Result<(), String> {
    let routes: Vec<String> = human.routes.iter().cloned().collect();
    laye.invitations.left(&routes, laye.now)?;

    let mut kept = connectors::kept_of(etcd, &routes).await?;
    let ids: BTreeSet<&str> = human.user.iter().map(|u| u.id.as_str()).chain([who.person.as_str()]).chain(routes.iter().map(String::as_str)).collect();
    for (at, kv) in etcd.under(passkeys::PASSKEYS).await? {
        if serde_json::from_slice::<passkeys::Passkey>(&kv.value).is_ok_and(|p| ids.contains(p.person.as_str())) {
            kept.push(at);
        }
    }
    for (at, kv) in etcd.under(devices::KEYS).await? {
        if serde_json::from_slice::<devices::Yes>(&kv.value).is_ok_and(|yes| ids.contains(yes.person.as_str())) {
            kept.push(at);
        }
    }
    for id in &ids {
        kept.push(format!("{}{id}", passkeys::PEOPLE));
        kept.extend(etcd.under(&format!("{}{id}/", island::PHONES)).await?.into_iter().map(|(at, _)| at));
    }
    kept.extend(human.ins.iter().map(|(key, _)| format!("{IN}{key}")));
    kept.extend(routes.iter().map(|r| format!("{}{r}", users::ROUTES)));
    if let Some(user) = &human.user {
        if !user.name.is_empty() {
            kept.push(format!("{}{}", users::NAMED, user.name.to_ascii_lowercase()));
        }
        kept.push(format!("{}{}", users::USERS, user.id));
    }
    let outs: BTreeSet<String> = routes.iter().cloned().chain(human.ins.iter().map(|(key, _)| key.clone())).chain([who.key.clone()]).filter(|s| !s.is_empty()).collect();
    // 「[Opus 5.6] Each key once: etcd refuses a transaction that names one twice.」
    let mut named = BTreeSet::new();
    kept.retain(|at| named.insert(at.clone()));
    let ops: Vec<Op> = kept
        .into_iter()
        .map(Op::Delete)
        .chain(outs.iter().map(|o| Op::Put(format!("{OUT}{o}"), laye.now.to_string().into_bytes(), Stays::UntilTakenOut)))
        .collect();
    // 「[Opus 5.6] The routes and the User go last, so what is left after a failure is still found by them.」
    let mut ops = ops.into_iter();
    loop {
        let some: Vec<Op> = ops.by_ref().take(AT_ONCE).collect();
        if some.is_empty() {
            break;
        }
        etcd.txn(&[], some).await?;
    }
    for out in outs {
        laye.out.put(&out, laye.now);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::Out;

    #[test]
    fn what_was_issued_before_a_log_out_is_out_and_what_came_after_is_not() {
        let out = Out::default();
        out.put("did:key:a", 100);
        assert!(out.since("did:key:a", "google:1", 99));
        assert!(out.since("did:key:a", "google:1", 100));
        assert!(!out.since("did:key:a", "google:1", 101));
        assert!(!out.since("did:key:b", "google:1", 1));
        assert!(!out.since("", "", 1));
    }
}
