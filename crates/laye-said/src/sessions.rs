//! A person's session, as laye issues it: their passkey session, or the one
//! mycelia's door collected for them. Read the same at laye and at C, which
//! takes the sessions the laye that signed the person in issued.

// "ok, i agree with the plan"

use crate::jwt;

/// Whom a person's passkey session is for: laye, and no node.
pub const SESSION_AUD: &str = "laye person";
/// Whom a session mycelia's door collected is for.
pub const DOOR_AUD: &str = "laye-door";
/// A person's level that sees and acts on what waits for every agent.
pub const ROOT: &str = "ROOT";

/// The person a passkey session is, when `laye` issued it and it still lasts:
/// who, their level, and until when.
pub fn person_of(token: &str, laye: &str, now: u64) -> Result<(String, String, u64), String> {
    let claims = jwt::read(token).map_err(|e| format!("the session does not verify: {e}"))?;
    if claims.iss != laye {
        return Err(format!(
            "the session is {}'s, and this laye is {laye}",
            claims.iss
        ));
    }
    if !claims.aud.iter().any(|a| a == SESSION_AUD) {
        return Err("the token is no person's session".into());
    }
    if claims.exp <= now {
        return Err("the session is over".into());
    }
    Ok((claims.sub, claims.label, claims.exp))
}

/// The person a door's session is, at `laye`, and their level.
pub fn door_person_of(token: &str, laye: &str, now: u64) -> Result<(String, String), String> {
    let claims =
        jwt::read(token).map_err(|e| format!("the door's session does not verify: {e}"))?;
    if claims.iss != laye {
        return Err(format!(
            "the door's session is {}'s, and this laye is {laye}",
            claims.iss
        ));
    }
    if !claims.aud.iter().any(|a| a == DOOR_AUD) {
        return Err("the token is no door's session".into());
    }
    if claims.exp <= now {
        return Err("the door's session is over".into());
    }
    Ok((claims.sub, claims.label))
}

/// The person a bearer is, and their level: the session mycelia's door
/// collected, or the passkey session laye's app holds.
pub fn bearer_of(token: &str, laye: &str, now: u64) -> Result<(String, String), String> {
    door_person_of(token, laye, now).or_else(|door| {
        person_of(token, laye, now)
            .map(|(person, level, _)| (person, level))
            .map_err(|session| format!("{door}; {session}"))
    })
}
