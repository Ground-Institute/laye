//! 「[Opus 5.5] A person's session, as laye issues it: their passkey session, or the one」
//! 「[Opus 5.5] mycelia's door collected for them. Read the same at laye and at C, which」
//! 「[Opus 5.5] takes the sessions the laye that signed the person in issued.」

// "ok, i agree with the plan"

use crate::{Result, broke};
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
}

/// 「[Opus 5.5] Who a passkey session is, when `laye` issued it and it still lasts.」
pub fn who(token: &str, laye: &str, now: u64) -> Result<Who> {
    person_of(token, laye, now)?;
    read_who(token)
}

/// 「[Opus 5.5] Who a door's session is, when `laye` issued it and it still lasts.」
pub fn door_who(token: &str, laye: &str, now: u64) -> Result<Who> {
    door_person_of(token, laye, now)?;
    read_who(token)
}

/// 「[Opus 5.6] Who a session is, when one of these layes issued it: the session says which, and it is read for」
/// 「[Opus 5.6] that one. One that none of them issued is read for the first, the laye that was asked.」
pub fn of_any(layes: &[String], token: &str, read: impl FnOnce(&str) -> Result<Who>) -> Result<Who> {
    let first = layes.first().ok_or_else(|| broke("no laye's sessions are taken here"))?;
    let issued = claims_of(token)?.iss;
    read(layes.iter().find(|laye| **laye == issued).unwrap_or(first))
}

/// 「[Opus 5.6] Who a bearer is: the session says which of the two it is, a door's or a passkey's.」
pub fn bears(token: &str, laye: &str, now: u64) -> Result<Who> {
    if claims_of(token)?.aud.iter().any(|aud| aud == DOOR_AUD) {
        door_who(token, laye, now)
    } else {
        who(token, laye, now)
    }
}

fn claims_of(token: &str) -> Result<jwt::Claims> {
    jwt::read(token).map_err(|e| crate::asked_wrong(crate::governance::say("the-session-does-not-verify", &[("error", &e.to_string())])))
}

fn read_who(token: &str) -> Result<Who> {
    let claims = claims_of(token)?;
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
    })
}

/// 「[Opus 5.5] The person a passkey session is, when `laye` issued it and it still lasts:」
/// 「[Opus 5.5] who, their level, and until when.」
pub fn person_of(token: &str, laye: &str, now: u64) -> Result<(String, String, u64)> {
    let claims = claims_of(token)?;
    if claims.iss != laye {
        return Err(broke(crate::governance::say("the-session-is-s-and-this-laye", &[("iss", &claims.iss.to_string()), ("laye", laye)])));
    }
    if !claims.aud.iter().any(|a| a == SESSION_AUD) {
        return Err(broke(crate::governance::say("the-token-is-no-persons-session", &[])));
    }
    if claims.exp <= now {
        return Err(broke(crate::governance::say("the-session-is-over", &[])));
    }
    Ok((claims.sub, claims.label, claims.exp))
}

/// 「[Opus 5.5] The person a door's session is, at `laye`, and their level.」
pub fn door_person_of(token: &str, laye: &str, now: u64) -> Result<(String, String)> {
    let claims =
        jwt::read(token).map_err(|e| crate::asked_wrong(crate::governance::say("the-doors-session-does-not-verify", &[("error", &e.to_string())])))?;
    if claims.iss != laye {
        return Err(broke(crate::governance::say("the-doors-session-is-s-and-this", &[("iss", &claims.iss.to_string()), ("laye", laye)])));
    }
    if !claims.aud.iter().any(|a| a == DOOR_AUD) {
        return Err(broke(crate::governance::say("the-token-is-no-doors-session", &[])));
    }
    if claims.exp <= now {
        return Err(broke(crate::governance::say("the-doors-session-is-over", &[])));
    }
    Ok((claims.sub, claims.label))
}

#[cfg(test)]
mod tests {
    use super::*;

    // "the idea is, i have my own laye the C one in Cloudflare and AWS could technically go down and i am fine for laye's A2a"
    #[test]
    fn a_session_is_taken_from_each_laye_named_and_no_other() {
        let (q, c, other) = (laye_me::fresh(), laye_me::fresh(), laye_me::fresh());
        let did = |key: &laye_me::Keypair| laye_me::didkey::encode(&key.public().try_into_ed25519().unwrap().to_bytes());
        let session = |key: &laye_me::Keypair| {
            crate::passkeys::session_of("sbvh", "github:1", ROOT, &did(key), key, 100, 60).unwrap()
        };
        let taken = [did(&q), did(&c)];
        for key in [&q, &c] {
            let who_is = of_any(&taken, &session(key), |laye| who(&session(key), laye, 110)).unwrap();
            assert_eq!((who_is.person.as_str(), who_is.route.as_str()), ("sbvh", "github:1"));
        }
        assert!(of_any(&taken, &session(&other), |laye| who(&session(&other), laye, 110)).is_err());
        assert!(of_any(&taken, &session(&c), |laye| who(&session(&c), laye, 161)).is_err(), "it is over");
        assert!(of_any(&[], &session(&q), |laye| who(&session(&q), laye, 110)).is_err());
    }
}
