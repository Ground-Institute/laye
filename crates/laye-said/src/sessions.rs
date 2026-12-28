//! 「[Opus 5.5] A person's session, as laye issues it: their passkey session, or the one」
//! 「[Opus 5.5] mycelia's door collected for them. Read the same at laye and at C, which」
//! 「[Opus 5.5] takes the sessions the laye that signed the person in issued.」

// "ok, i agree with the plan"

use crate::jwt;

/// 「[Opus 5.5] Whom a person's passkey session is for: laye, and no node.」
pub const SESSION_AUD: &str = "laye person";
/// 「[Opus 5.5] Whom a session mycelia's door collected is for.」
pub const DOOR_AUD: &str = "laye-door";
/// 「[Opus 5.5] A person's level that sees and acts on what waits for every agent.」
pub const ROOT: &str = "ROOT";

// "laye decides who a person is, by one id"
/// 「[Opus 5.5] Who a session is: the id of their User, the route they came in by, their」
/// 「[Opus 5.5] level, and until when. A session issued before it named an id, or of somebody」
/// 「[Opus 5.5] laye keeps no User for, is their route in both.」
#[derive(Clone, Debug, PartialEq)]
pub struct Who {
    pub person: String,
    pub route: String,
    pub level: String,
    pub until: u64,
    /// 「[Opus 5.6] The key that signed in, empty where the session does not say one, and when it was issued.」
    pub key: String,
    pub at: u64,
}

/// 「[Opus 5.5] Who a passkey session is, when `laye` issued it and it still lasts.」
pub fn who(token: &str, laye: &str, now: u64) -> Result<Who, String> {
    person_of(token, laye, now)?;
    read_who(token)
}

/// 「[Opus 5.5] Who a door's session is, when `laye` issued it and it still lasts.」
pub fn door_who(token: &str, laye: &str, now: u64) -> Result<Who, String> {
    door_person_of(token, laye, now)?;
    read_who(token)
}

// "a user is allowed to log out a session from there"
/// 「[Opus 5.6] The id of a session a key signed in for: the key, and what makes the session one of its own.」
pub fn named_by(key: &str, fresh: &str) -> String {
    if key.is_empty() { fresh.to_string() } else { format!("{key}/{fresh}") }
}

/// 「[Opus 5.6] The key a session's id names, empty where it names none.」
fn by_key(jti: &str) -> &str {
    jti.split_once('/').map_or("", |(key, _)| key)
}

fn read_who(token: &str) -> Result<Who, String> {
    let claims = jwt::read(token).map_err(|e| crate::governance::say("the-session-does-not-verify", &[("error", &e.to_string())]))?;
    let route = if claims.route.is_empty() {
        claims.sub.clone()
    } else {
        claims.route
    };
    Ok(Who {
        person: claims.sub,
        route,
        level: claims.label,
        until: claims.exp,
        key: by_key(&claims.jti).to_string(),
        at: claims.iat,
    })
}

/// 「[Opus 5.5] The person a passkey session is, when `laye` issued it and it still lasts:」
/// 「[Opus 5.5] who, their level, and until when.」
pub fn person_of(token: &str, laye: &str, now: u64) -> Result<(String, String, u64), String> {
    let claims = jwt::read(token).map_err(|e| crate::governance::say("the-session-does-not-verify", &[("error", &e.to_string())]))?;
    if claims.iss != laye {
        return Err(crate::governance::say("the-session-is-s-and-this-laye", &[("iss", &claims.iss.to_string()), ("laye", laye)]));
    }
    if !claims.aud.iter().any(|a| a == SESSION_AUD) {
        return Err(crate::governance::say("the-token-is-no-persons-session", &[]));
    }
    if claims.exp <= now {
        return Err(crate::governance::say("the-session-is-over", &[]));
    }
    Ok((claims.sub, claims.label, claims.exp))
}

/// 「[Opus 5.5] The person a door's session is, at `laye`, and their level.」
pub fn door_person_of(token: &str, laye: &str, now: u64) -> Result<(String, String), String> {
    let claims =
        jwt::read(token).map_err(|e| crate::governance::say("the-doors-session-does-not-verify", &[("error", &e.to_string())]))?;
    if claims.iss != laye {
        return Err(crate::governance::say("the-doors-session-is-s-and-this", &[("iss", &claims.iss.to_string()), ("laye", laye)]));
    }
    if !claims.aud.iter().any(|a| a == DOOR_AUD) {
        return Err(crate::governance::say("the-token-is-no-doors-session", &[]));
    }
    if claims.exp <= now {
        return Err(crate::governance::say("the-doors-session-is-over", &[]));
    }
    Ok((claims.sub, claims.label))
}

/// 「[Opus 5.5] The person a bearer is, and their level: the session mycelia's door」
/// 「[Opus 5.5] collected, or the passkey session laye's app holds.」
pub fn bearer_of(token: &str, laye: &str, now: u64) -> Result<(String, String), String> {
    door_person_of(token, laye, now).or_else(|door| {
        person_of(token, laye, now)
            .map(|(person, level, _)| (person, level))
            .map_err(|session| format!("{door}; {session}"))
    })
}
