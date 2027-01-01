//! 「[Opus 5.6] The passkey a person's own laye makes for its own name, so its operator signs in there with no」
//! 「[Opus 5.6] other laye asked.」

// "I should be running on my laye, me being myself as my own operator with my own agents."
// "C being the laye i depend on"
//
// 「[Opus 5.6] Until it is made nobody can say here who they are, so another laye this one knows shows them:」
// 「[Opus 5.6] they sign in there and come back to this laye's own door with a ticket, as to mycelia's (door.rs).」
// 「[Opus 5.6] That is asked once. The passkey made, no other laye shows anyone here again.」

use crate::{Refusable, broke};
use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use laye_me::Keypair;
use serde_json::json;

use crate::door::{self, Doors};
use crate::passkeys::{ANSWERED, Answer, CEREMONY_LIFE, PASSKEYS, Passkey, PasskeysAt, refused, shown_by_passkey};
use crate::{Op, Stays, Store, begun, made, people, sessions};

/// 「[Opus 5.6] That this laye made its own passkey: `/own-passkey/<its name>`, the credential id.」
pub const OWN: &str = "/own-passkey/";

/// 「[Opus 5.6] A person's own laye: its name as a relying party, who operates it, and its key.」
pub struct Own<'a> {
    pub at: &'a PasskeysAt,
    pub operator: &'a str,
    pub laye: &'a str,
    pub key: &'a Keypair,
}

/// 「[Opus 5.6] This laye's own door, where another laye sends its operator back to.」
pub fn door_of(name: &str) -> String {
    format!("https://{name}/door")
}

impl Own<'_> {
    fn what(&self, person: &str) -> String {
        format!("passkey at {} for {person}", self.at.rp_id)
    }

    fn mark(&self) -> String {
        format!("{OWN}{}", self.at.rp_id)
    }

    async fn is_the_operator<K: Store>(&self, kept: &K, person: &str) -> Refusable<()> {
        if people::same(kept, self.operator, person).await.map_err(|why| (503, why))? {
            return Ok(());
        }
        Err((403, broke(format!("{person} does not operate {}", self.at.rp_id))))
    }

    /// 「[Opus 5.6] The operator came back with `ticket`: what their browser is asked, to make the passkey.」
    pub async fn begin<K: Store>(&self, kept: &K, ticket: &str, now: u64) -> Answer {
        self.begun(kept, ticket, now).await.unwrap_or_else(|(status, why)| refused(status, why))
    }

    async fn begun<K: Store>(&self, kept: &K, ticket: &str, now: u64) -> Refusable<Answer> {
        if kept.get(&self.mark()).await.map_err(|why| (503, why))?.is_some() {
            return Err((409, broke(format!("{} has its passkey: sign in with that", self.at.rp_id))));
        }
        let (to, by) = ([door_of(&self.at.rp_id)], [self.laye.to_string()]);
        let doors = Doors { to: &to, begun_by: &by };
        let [own] = &to;
        let shown_in = door::collect(kept, ticket, own, &doors, now).await?;
        let who = sessions::door_who(&shown_in.token, self.laye, now).map_err(|why| (401, why))?;
        self.is_the_operator(kept, &who.route).await?;
        let shown = shown_by_passkey(kept, &who.route).await.map_err(|why| (503, why))?;
        let or = |said: &str, else_: &str| if said.is_empty() { else_.to_string() } else { said.to_string() };
        let account = or(&shown.account, &who.route);
        let challenge = begun::begin(self.key, &self.what(&who.route), CEREMONY_LIFE, now).map_err(|why| (500, why))?;
        let mut body = made::asked(self.at, &who.route, &account, &or(&shown.name, &account), &challenge);
        if let Some(said) = body.as_object_mut() {
            said.insert("person".into(), json!(who.route));
        }
        Ok(Answer { status: 200, body, session: None })
    }

    /// 「[Opus 5.6] The passkey as made, kept: once, for who it was begun for.」
    pub async fn finish<K: Store>(&self, kept: &K, body: &[u8], now: u64) -> Refusable<Passkey> {
        let body: serde_json::Value =
            serde_json::from_slice(body).map_err(|e| (400, broke(format!("the response does not read: {e}"))))?;
        let person = body.get("person").and_then(|p| p.as_str()).unwrap_or_default();
        let made = made::read(&body, self.at)?;
        let by = [self.laye.to_string()];
        let begun = begun::read(&made.challenge, &self.what(person), &by, now).map_err(|why| (401, why))?;
        self.is_the_operator(kept, person).await?;
        let passkey = Passkey {
            person: person.to_string(),
            level: "ROOT".into(),
            binding: None,
            alg: made.alg,
            public_key: B64.encode(&made.public_key),
            sign_count: made.sign_count,
            owners: vec![made.owner],
            rp_id: self.at.rp_id.clone(),
            by: self.laye.to_string(),
            at: now,
            shown: Some(shown_by_passkey(kept, person).await.map_err(|why| (503, why))?),
        };
        let value = serde_json::to_vec(&passkey).map_err(|e| (500, broke(e.to_string())))?;
        let (at, mark, answered) = (format!("{PASSKEYS}{}", made.id), self.mark(), format!("{ANSWERED}{}", begun.nonce));
        let ops = vec![
            Op::Put(at.clone(), value, Stays::UntilTakenOut),
            Op::Put(mark.clone(), made.id.into_bytes(), Stays::UntilTakenOut),
            Op::Put(answered.clone(), Vec::new(), Stays::until(begun.until + 1, now)),
        ];
        match kept.txn(&[(&at, 0), (&mark, 0), (&answered, 0)], ops).await {
            Ok(true) => Ok(passkey),
            Ok(false) => Err((409, broke(format!("{} has its passkey: sign in with that", self.at.rp_id)))),
            Err(why) => Err((503, why)),
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]
mod tests {
    use std::collections::BTreeMap;

    use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64URL;
    use ciborium::Value;
    use sha2::{Digest, Sha256};

    use super::*;
    use crate::held_in_tests::{Held, did, done};
    use crate::passkeys::{EDDSA, only_these, session_for};
    use crate::sessions::Who;

    const NAME: &str = "c.example";
    const NOW: u64 = 1_798_480_000;

    fn at() -> PasskeysAt {
        PasskeysAt { rp_id: NAME.into(), origins: vec![format!("https://{NAME}")] }
    }

    /// 「[Opus 5.6] Who signed in at this laye by a passkey, as its session says it.」
    fn who(c: &Keypair, route: &str) -> Who {
        let passkey = Passkey {
            person: route.into(),
            level: "ROOT".into(),
            binding: None,
            alg: EDDSA,
            public_key: String::new(),
            sign_count: 0,
            owners: vec![],
            rp_id: "laye.example".into(),
            by: did(c),
            at: NOW,
            shown: None,
        };
        let session = session_for(&passkey, &did(c), c, NOW, "asserted").session.unwrap();
        sessions::who(&session, &did(c), NOW).unwrap()
    }

    /// 「[Opus 5.6] The ticket another laye sends `person` back with.」
    fn shown(held: &Held, c: &Keypair, person: &str) -> String {
        let (to, by) = ([door_of(NAME)], [did(c)]);
        let ticket = door::open(c, &to, &to[0], NOW).unwrap();
        done(door::send(held, &ticket, &Doors { to: &to, begun_by: &by }, &who(c, person), &did(c), c, NOW)).unwrap();
        ticket
    }

    /// 「[Opus 5.6] What a browser answers when it made one (WebAuthn §6.5), the key the device derived signing too.」
    fn made(person: &str, challenge: &str, name: &str) -> Vec<u8> {
        let (passkey, owner) = (laye_me::fresh(), laye_me::fresh());
        let public = passkey.public().try_into_ed25519().unwrap().to_bytes();
        let n = |n: i64| Value::Integer(n.into());
        let cose = Value::Map(vec![(n(1), n(1)), (n(3), n(EDDSA)), (n(-1), n(6)), (n(-2), Value::Bytes(public.to_vec()))]);
        let mut auth = Sha256::digest(name.as_bytes()).to_vec();
        auth.push(0x45);
        auth.extend([0; 4 + 16]);
        auth.extend(3u16.to_be_bytes());
        auth.extend(b"new");
        ciborium::into_writer(&cose, &mut auth).unwrap();
        let mut attested = Vec::new();
        let text = |t: &str| Value::Text(t.into());
        ciborium::into_writer(
            &Value::Map(vec![(text("fmt"), text("none")), (text("attStmt"), Value::Map(vec![])), (text("authData"), Value::Bytes(auth))]),
            &mut attested,
        )
        .unwrap();
        let client = json!({ "type": "webauthn.create", "challenge": challenge, "origin": format!("https://{name}") }).to_string();
        json!({ "person": person, "rawId": B64URL.encode("new"), "user_did": did(&owner),
            "user_did_signature": B64URL.encode(owner.sign(challenge.as_bytes()).unwrap()),
            "response": { "clientDataJSON": B64URL.encode(client), "attestationObject": B64URL.encode(attested) } })
        .to_string()
        .into_bytes()
    }

    #[test]
    fn the_operator_makes_one_passkey_here_and_no_other_laye_says_anything_of_it() {
        let (c, held) = (laye_me::fresh(), Held::default());
        let (laye, at) = (did(&c), at());
        let own = Own { at: &at, operator: "github:1", laye: &laye, key: &c };

        let theirs = done(own.begin(&held, &shown(&held, &c, "github:2"), NOW + 1));
        assert_eq!(theirs.status, 403, "someone the other laye lets in as well");
        assert_eq!(done(own.begin(&held, "made up", NOW + 1)).status, 404);

        let ticket = shown(&held, &c, "github:1");
        let asked = done(own.begin(&held, &ticket, NOW + 1));
        assert_eq!((asked.status, asked.body["publicKey"]["rp"]["id"].as_str()), (200, Some(NAME)));
        assert_eq!(done(own.begin(&held, &ticket, NOW + 1)).status, 404, "a ticket shows them once");
        let challenge = asked.body["publicKey"]["challenge"].as_str().unwrap();

        assert_eq!(done(own.finish(&held, &made("github:2", challenge, NAME), NOW + 2)).unwrap_err().0, 401);
        assert_eq!(done(own.finish(&held, &made("github:1", challenge, "elsewhere.example"), NOW + 2)).unwrap_err().0, 400);
        let kept = done(own.finish(&held, &made("github:1", challenge, NAME), NOW + 2)).unwrap();
        assert_eq!((kept.person.as_str(), kept.rp_id.as_str(), kept.by == laye), ("github:1", NAME, true));

        assert_eq!(done(own.finish(&held, &made("github:1", challenge, NAME), NOW + 3)).unwrap_err().0, 409);
        assert_eq!(done(own.begin(&held, &shown(&held, &c, "github:1"), NOW + 3)).status, 409, "it is shown nobody again");

        let mut said = Passkey { rp_id: "laye.example".into(), ..kept };
        done(only_these(&held, Some(NAME), &BTreeMap::from([("other".into(), said.clone())]))).unwrap();
        assert_eq!(done(held.under(PASSKEYS)).unwrap().len(), 2, "what another laye says takes this one's away");
        said.rp_id = NAME.into();
        assert!(done(only_these(&held, Some(NAME), &BTreeMap::from([("other".into(), said)]))).is_err());
    }
}
