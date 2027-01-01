//! 「[Opus 5.6] The door mycelia holds the person's session through, as QNTX's way home」
//! 「[Opus 5.6] from a door (server/auth/homeward.go), at laye.」

// "it needs to move to laye anyways"
// "ag's presses go to laye, through a laye door for mycelia."
// "kept. kept bro, i want to put my finger on, and then not have to thing about it anymore"
//
// 「[Opus 5.5] mycelia sends the person to /laye/door/home, the passkey is done」
// 「[Opus 5.5] on laye's page, and laye sends the browser back to mycelia's door」
// 「[Opus 5.5] with a ticket, which buys the door's session once. That session is」
// 「[Opus 5.5] the person's for what is collected alone: /laye/collected and what」
// 「[Opus 5.5] is done with it. A passkey session it is not, so it says yes to no」
// 「[Opus 5.5] key and reaches nothing else at laye.」
//
// "and users and login"
// 「[Opus 5.6] The same at the laye on q and at C. A journey is open by its ticket alone (begun.rs); what is kept」
// 「[Opus 5.6] is the session held for the door, until it is collected or the ticket is over.」

use crate::{Refusable, Result, broke};
use laye_me::Keypair;
use serde::{Deserialize, Serialize};

use crate::begun::{self, Begun};
use crate::sessions::{DOOR_AUD, Who};
use crate::{Op, Stays, Store, jwt};

/// 「[Opus 5.6] The doors laye sends a person back to: mycelia's, as QNTX's am.toml names」
/// 「[Opus 5.6] it in `auth.rp_origins`.」
pub const DOORS: [&str; 1] = ["mycelia://door"];

// "kept. kept bro, i want to put my finger on, and then not have to thing about it anymore"
// "the frontend needs to be separated from the api, or server"
/// 「[Fable 5.2] Where the passkey is done: the door's page at laye's name, which is not laye-front's」
/// 「[Fable 5.2] (Ground-Institute/laye.ground.institute, invitation/door.html).」
pub const PAGE: &str = "/door";

/// 「[Opus 5.6] The cookie holding a journey's ticket while the passkey is done.」
pub const COOKIE: &str = "laye_door";

/// 「[Opus 5.6] How long a door's session lasts: as long as the node's door session」
/// 「[Opus 5.6] (`session_expiry_hours = 168` in q's and l's am.toml).」
pub const LIFE: u64 = 168 * 3600;

/// 「[Opus 5.6] How long a journey waits for the passkey and for its door: ten minutes, as QNTX's homewardTTL.」
pub const JOURNEY: u64 = 600;

/// 「[Opus 5.6] The session held for a door: `/door/<its ticket's nonce>`. Collected, it is held empty until」
/// 「[Opus 5.6] the ticket is over, so the ticket is spent once.」
pub const HELD: &str = "/door/";

/// 「[Opus 5.6] What a door collects: the session, whose it is, and until when.」
#[derive(Debug, Serialize, Deserialize)]
pub struct Collected {
    pub token: String,
    /// 「[Opus 5.5] The route they came in by, which the door shows them as admitted by.」
    pub person: String,
    pub until: u64,
}

// "I should be running on my laye, me being myself as my own operator with my own agents."
/// 「[Opus 5.6] Where a laye sends a person back to, and whose journeys it takes: mycelia's door, and at a」
/// 「[Opus 5.6] person's own laye that laye's own door, for who is shown to it by another (own.rs).」
pub struct Doors<'a> {
    pub to: &'a [String],
    pub begun_by: &'a [String],
}

/// 「[Opus 5.6] mycelia's alone.」
pub fn mycelias() -> Vec<String> {
    DOORS.map(str::to_string).to_vec()
}

fn journey(door: &str) -> String {
    format!("journey from {door}")
}

/// 「[Opus 5.6] The cookie that carries a ticket, or, with none, the one that takes it away.」
pub fn cookie(ticket: Option<&str>) -> String {
    let (ticket, lasts) = ticket.map_or(("", 0), |ticket| (ticket, JOURNEY));
    format!("{COOKIE}={ticket}; Path=/laye; HttpOnly; Secure; SameSite=Lax; Max-Age={lasts}")
}

/// 「[Opus 5.6] A journey home from `door`: the ticket the browser carries.」
pub fn open(key: &Keypair, to: &[String], door: &str, now: u64) -> Result<String> {
    if !to.iter().any(|one| one == door) {
        return Err(broke(format!("laye sends nobody back to {door:?}")));
    }
    begun::begin(key, &journey(door), JOURNEY, now)
}

/// 「[Opus 5.6] The door a ticket is for, and what was begun: asked before anything that is kept is.」
pub fn opened<'a>(ticket: &str, doors: &Doors<'a>, now: u64) -> Result<(&'a str, Begun)> {
    let mut whys = Vec::new();
    for door in doors.to {
        match begun::looked(ticket, &journey(door), doors.begun_by, now) {
            Ok(begun) => return Ok((door, begun)),
            Err(begun::Not::Over) => return Err(begun::Not::Over.of(&journey(door))),
            Err(begun::Not::Ours(why)) => whys.push(format!("{door}: {why}")),
        }
    }
    Err(broke(format!("no journey from a door is open for this browser: {}", whys.join("; "))))
}

/// 「[Opus 5.6] The person signed in on the journey `ticket`: a session for its door is」
/// 「[Opus 5.6] held, and where the browser goes back to is answered.」
pub async fn send<K: Store>(
    kept: &K,
    ticket: &str,
    doors: &Doors<'_>,
    who: &Who,
    laye: &str,
    key: &Keypair,
    now: u64,
) -> Refusable<String> {
    let (door, begun) = opened(ticket, doors, now).map_err(|why| (404, why))?;
    let until = now + LIFE;
    let token = jwt::sign(
        key,
        &jwt::Claims {
            iss: laye.to_string(),
            sub: who.person.clone(),
            aud: vec![DOOR_AUD.into()],
            exp: until,
            iat: now,
            jti: jwt::fresh_jti(),
            label: who.level.clone(),
            route: who.route.clone(),
        },
    )
    .map_err(|e| (500, broke(format!("the door's session was not signed: {e}"))))?;
    let held = serde_json::to_vec(&Collected { token, person: who.route.clone(), until })
        .map_err(|e| (500, broke(e.to_string())))?;
    let at = format!("{HELD}{}", begun.nonce);
    let put = Op::Put(at.clone(), held, Stays::until(begun.until, now));
    match kept.txn(&[(&at, 0)], vec![put]).await {
        Ok(true) => Ok(format!("{door}?home={ticket}")),
        Ok(false) => Err((404, broke("this browser was sent back to its door already"))),
        Err(why) => Err((503, why)),
    }
}

/// 「[Opus 5.6] The door collecting its session, once: only the door the journey began at.」
pub async fn collect<K: Store>(
    kept: &K,
    ticket: &str,
    door: &str,
    doors: &Doors<'_>,
    now: u64,
) -> Refusable<Collected> {
    let (its, begun) = opened(ticket, doors, now).map_err(|why| (404, why))?;
    if its != door {
        return Err((401, broke(format!("this ticket's session is not {door:?}'s"))));
    }
    let none = || (404, broke("no session is held for this ticket"));
    let at = format!("{HELD}{}", begun.nonce);
    let held = kept.get(&at).await.map_err(|why| (503, why))?.ok_or_else(none)?;
    if held.value.is_empty() {
        return Err(none());
    }
    let got: Collected =
        serde_json::from_slice(&held.value).map_err(|e| (500, broke(format!("{at} does not read: {e}"))))?;
    let spent = Op::Put(at.clone(), Vec::new(), Stays::until(begun.until, now));
    match kept.txn(&[(&at, held.mod_revision)], vec![spent]).await {
        Ok(true) => Ok(got),
        Ok(false) => Err(none()),
        Err(why) => Err((503, why)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::held_in_tests::{Held, did, done};
    use crate::sessions;

    const DOOR: &str = "mycelia://door";
    const NOW: u64 = 1_798_480_000;

    fn signed_in() -> Who {
        Who { person: "sbvh".into(), route: "github:1".into(), level: "ROOT".into(), until: 0 }
    }

    #[test]
    fn a_door_collects_the_session_once_and_it_opens_what_is_collected_alone() {
        let (key, held) = (laye_me::fresh(), Held::default());
        let (laye, by, to) = (did(&key), [did(&key)], mycelias());
        let doors = Doors { to: &to, begun_by: &by };
        let ticket = open(&key, &mycelias(), DOOR, NOW).unwrap();
        let none = done(collect(&held, &ticket, DOOR, &doors, NOW)).unwrap_err();
        assert_eq!(none.0, 404, "nobody signed in yet");
        let to = done(send(&held, &ticket, &doors, &signed_in(), &laye, &key, NOW + 60)).unwrap();
        assert_eq!(to, format!("{DOOR}?home={ticket}"));

        assert_eq!(done(collect(&held, &ticket, "mycelia://other", &doors, NOW + 61)).unwrap_err().0, 401);
        let got = done(collect(&held, &ticket, DOOR, &doors, NOW + 70)).unwrap();
        assert_eq!((got.person.as_str(), got.until), ("github:1", NOW + 60 + LIFE));
        assert_eq!(sessions::door_who(&got.token, &laye, NOW + 60 + LIFE - 1).unwrap().person, "sbvh");
        assert!(sessions::door_who(&got.token, &laye, NOW + 60 + LIFE).is_err(), "a door's session ends");
        assert!(sessions::who(&got.token, &laye, NOW + 70).is_err(), "a door's session is no passkey session");

        assert!(done(collect(&held, &ticket, DOOR, &doors, NOW + 71)).is_err(), "a ticket is spent once");
        assert!(done(send(&held, &ticket, &doors, &signed_in(), &laye, &key, NOW + 72)).is_err(), "and sent once");
    }

    #[test]
    fn laye_sends_nobody_to_a_door_it_does_not_know_nor_late() {
        let (key, other, held) = (laye_me::fresh(), laye_me::fresh(), Held::default());
        let (laye, by, to) = (did(&key), [did(&key)], mycelias());
        let doors = Doors { to: &to, begun_by: &by };
        assert!(open(&key, &mycelias(), "https://elsewhere.example", NOW).is_err());
        let ticket = open(&key, &mycelias(), DOOR, NOW).unwrap();
        let late = done(send(&held, &ticket, &doors, &signed_in(), &laye, &key, NOW + JOURNEY));
        assert_eq!(late.unwrap_err().0, 404, "a journey waits ten minutes");
        done(send(&held, &ticket, &doors, &signed_in(), &laye, &key, NOW + 10)).unwrap();
        assert!(done(collect(&held, &ticket, DOOR, &doors, NOW + JOURNEY)).is_err(), "and so does what is held");

        let made_up = open(&other, &mycelias(), DOOR, NOW).unwrap();
        assert_eq!(done(send(&held, &made_up, &doors, &signed_in(), &laye, &key, NOW)).unwrap_err().0, 404);
        assert!(opened("", &doors, NOW).is_err());
        let sign_in = begun::begin(&key, "sign-in for laye.ground.institute", JOURNEY, NOW).unwrap();
        assert!(opened(&sign_in, &doors, NOW).is_err(), "a sign-in is no journey");
    }
}
