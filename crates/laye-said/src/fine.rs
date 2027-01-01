//! 「[Opus 5.6] A person says it is fine that somebody reads an agent of theirs, and takes it back.」

// "the story of Bob being OK with Alice looking at the transcripts of its named Agent: Robert"
//
// 「[Opus 5.6] One grant, and one that can be revoked: QUOTES.md, Q_028 to Q_034.」
//
// 「[Opus 5.6] Bob signs it with the key his passkey gives him here, and laye never signs for him. That is another」
// 「[Opus 5.6] key than his machine's, which let Robert in, so Robert signs its first line for each of the two: a」
// 「[Opus 5.6] chain of lines begins with whom it is of, and QNTX reads it as it stands (ats/ucan).」
//
// 「[Opus 5.6] Alice too has more keys than one, and she reads by any: one press is a line for each.」

use std::collections::{BTreeMap, BTreeSet};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use laye_me::line::{Id, Line, NotSaid, TakenBack, is_said};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::governance::say;
use crate::passkeys::{Answer, PASSKEYS, Passkey, refused};
use crate::people::Humans;
use crate::{Op, Refusable, Result, Stays, Store, asked_wrong, devices, first};
use sacred_error::Error;

/// 「[Opus 5.6] Each line that is of an agent, but the one kept with its admission: `/lines/<did>/<its id>`.」
const LINES: &str = "/lines/";

#[derive(Serialize, Deserialize)]
struct Kept {
    aud: String,
    iss: String,
    /// 「[Opus 5.6] The line itself, in base64, as QNTX takes it.」
    ucan: String,
    at: u64,
    /// 「[Opus 5.6] Who was meant, as they were shown when it was said. An agent's own line has none.」
    #[serde(default, skip_serializing_if = "Option::is_none")]
    to: Option<To>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    back: Option<Back>,
}

#[derive(Clone, Serialize, Deserialize)]
struct To {
    person: String,
    name: String,
}

#[derive(Serialize, Deserialize)]
struct Back {
    ucan: String,
    at: u64,
}

/// 「[Opus 5.6] A person's own laye, where they say it.」
pub struct Fine<'a, K> {
    pub kept: &'a K,
    /// 「[Opus 5.6] The name this laye made its operator's passkey for (own.rs).」
    pub name: &'a str,
    pub operator: &'a str,
    /// 「[Opus 5.6] The keys that let agents in here (names.rs).」
    pub admitters: &'a [String],
}

/// 「[Opus 5.6] Somebody a person can say it is fine to.」
struct Somebody {
    name: String,
    /// 「[Opus 5.6] What they proved is theirs. A name is anybody's to take.」
    account: String,
    keys: BTreeSet<String>,
}

/// 「[Opus 5.6] First lines that are what they have to be, and not kept yet.」
pub struct Firsts(Vec<(String, Kept)>);

fn unread(why: Error) -> (u16, Error) {
    (503, why)
}

impl<K: Store> Fine<'_, K> {
    async fn passkeys(&self) -> Result<Vec<Passkey>> {
        let kept = self.kept.under(PASSKEYS).await?;
        kept.iter().map(|(key, kv)| reads(key, &kv.value)).collect()
    }

    /// 「[Opus 5.6] The keys the operator says it with.」
    async fn signs(&self) -> Result<Vec<String>> {
        let own = self.passkeys().await?.into_iter().filter(|one| one.rp_id == self.name);
        Ok(own.flat_map(|one| one.owners).collect())
    }

    /// 「[Opus 5.6] The keys an agent that `machine` lets in signs its first line for, besides the machine's own.」
    /// 「[Opus 5.6] None where the machine is not the operator's: its agents are not theirs to say anything of.」
    async fn also_read_by(&self, machine: &str) -> Result<Vec<String>> {
        let theirs = self.admitters.iter().any(|one| one == machine)
            || match devices::whose(self.kept, machine).await? {
                Some(yes) => crate::people::same(self.kept, &yes.person, self.operator).await?,
                None => false,
            };
        if theirs { self.signs().await } else { Ok(Vec::new()) }
    }

    /// 「[Opus 5.6] Those of them that `agent`, let in by `machine`, has signed none for yet.」
    pub async fn lacks(&self, machine: &str, agent: &str) -> Result<Vec<String>> {
        let mut also = self.also_read_by(machine).await?;
        if !also.is_empty() {
            let had = self.lines_of(agent).await?;
            also.retain(|key| !had.iter().any(|(_, line, _)| line.iss == agent && line.aud == *key));
        }
        Ok(also)
    }

    /// 「[Opus 5.6] The first lines `agent` signed for those keys, held to be that. `keep` keeps them.」
    pub async fn firsts(&self, machine: &str, agent: &str, ucans: &[String], now: u64) -> Refusable<Firsts> {
        let mut firsts = Firsts(Vec::new());
        if ucans.is_empty() {
            return Ok(firsts);
        }
        let readers = self.also_read_by(machine).await.map_err(unread)?;
        for ucan in ucans {
            let sealed = decoded(ucan)?;
            let readers = readers.iter().map(String::as_str);
            let Some(aud) = one_said(readers, |reader| (agent, first::says(&sealed, reader, agent)))? else {
                return Err((400, asked_wrong(say("the-ucan-is-of-no-key-here", &[("agent", agent)]))));
            };
            let at = format!("{LINES}{agent}/{}", Id::of(&sealed));
            let line = Kept { aud: aud.into(), iss: agent.into(), ucan: ucan.clone(), at: now, to: None, back: None };
            firsts.0.push((at, line));
        }
        Ok(firsts)
    }

    /// 「[Opus 5.6] One for each key: what an agent signed before stands.」
    pub async fn keep(&self, agent: &str, firsts: Firsts) -> Result<()> {
        if firsts.0.is_empty() {
            return Ok(());
        }
        let had = self.lines_of(agent).await?;
        for (at, line) in firsts.0 {
            if !had.iter().any(|(_, one, _)| one.iss == agent && one.aud == line.aud) {
                self.kept.txn(&[(&at, 0)], vec![put(&at, &line)?]).await?;
            }
        }
        Ok(())
    }

    async fn lines_of(&self, agent: &str) -> Result<Vec<(String, Kept, i64)>> {
        let kept = self.kept.under(&format!("{LINES}{agent}/")).await?;
        kept.into_iter().map(|(key, kv)| Ok((key.clone(), reads(&key, &kv.value)?, kv.mod_revision))).collect()
    }

    /// 「[Opus 5.6] Everybody laye knows but the operator, each with every key it knows them by: what their」
    /// 「[Opus 5.6] passkeys give them, and those they said yes to.」
    async fn others(&self) -> Result<BTreeMap<String, Somebody>> {
        let mut humans = Humans::of(self.kept);
        let mut others: BTreeMap<String, Somebody> = BTreeMap::new();
        for passkey in self.passkeys().await? {
            if humans.same(&passkey.person, self.operator).await? {
                continue;
            }
            let id = crate::people::human(self.kept, &passkey.person).await?;
            let shown = passkey.shown.unwrap_or_default();
            let account = if shown.account.is_empty() { passkey.person } else { shown.account };
            let name = [shown.goes_by, shown.name].into_iter().find(|name| !name.is_empty());
            let one = others.entry(id).or_insert_with(|| Somebody {
                name: name.unwrap_or_else(|| account.clone()),
                account,
                keys: BTreeSet::new(),
            });
            one.keys.extend(passkey.owners);
        }
        for (key, kv) in self.kept.under(devices::KEYS).await? {
            let yes: devices::Yes = reads(&key, &kv.value)?;
            for (id, one) in &mut others {
                if humans.same(id, &yes.person).await? {
                    one.keys.extend(key.strip_prefix(devices::KEYS).map(str::to_string));
                }
            }
        }
        others.retain(|_, one| !one.keys.is_empty());
        Ok(others)
    }

    /// 「[Opus 5.6] The operator's agents, the last one first, who reads each, and who else could. An agent is」
    /// 「[Opus 5.6] here by its own line for the operator's key: of another, what they say would hold nowhere.」
    pub async fn shown(&self) -> Answer {
        match self.all().await {
            Ok(body) => Answer { status: 200, body, session: None },
            Err(why) => refused(503, why),
        }
    }

    async fn all(&self) -> Result<serde_json::Value> {
        let signs = self.signs().await?;
        let mut of: BTreeMap<String, Vec<(String, Kept)>> = BTreeMap::new();
        for (key, kv) in self.kept.under(LINES).await? {
            let line: Kept = reads(&key, &kv.value)?;
            if let Some((agent, id)) = key.strip_prefix(LINES).and_then(|rest| rest.split_once('/')) {
                of.entry(agent.into()).or_default().push((id.into(), line));
            }
        }
        let names = self.names().await?;
        let mut agents = Vec::new();
        for (agent, lines) in of {
            let firsts = || lines.iter().map(|(_, line)| line).filter(|line| line.iss == agent && signs.contains(&line.aud));
            let Some(at) = firsts().map(|line| line.at).min() else {
                continue;
            };
            let mut read_by: BTreeMap<&str, (&To, Vec<serde_json::Value>)> = BTreeMap::new();
            for (id, line) in &lines {
                if let (Some(to), None) = (&line.to, &line.back) {
                    let said = json!({ "id": id, "iss": line.iss, "ucan": line.ucan, "at": line.at });
                    read_by.entry(&to.person).or_insert_with(|| (to, Vec::new())).1.push(said);
                }
            }
            let read_by: Vec<_> = read_by
                .into_values()
                .map(|(to, lines)| json!({ "person": to.person, "name": to.name, "lines": lines }))
                .collect();
            let by: Vec<_> = firsts().map(|line| &line.aud).collect();
            let name = names.get(&agent);
            agents.push((at, json!({ "did": agent, "name": name, "at": at, "by": by, "read_by": read_by })));
        }
        agents.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
        let agents: Vec<_> = agents.into_iter().map(|(_, agent)| agent).collect();
        let others: Vec<_> = self
            .others()
            .await?
            .into_iter()
            .map(|(person, one)| json!({ "person": person, "name": one.name, "account": one.account, "keys": one.keys }))
            .collect();
        Ok(json!({ "agents": agents, "people": others }))
    }

    /// 「[Opus 5.6] What each agent goes by, read once for all of them.」
    async fn names(&self) -> Result<BTreeMap<String, String>> {
        #[derive(Deserialize)]
        struct Held {
            name: String,
            did: String,
        }
        let kept = self.kept.under(crate::names::NAMES).await?;
        kept.iter().map(|(key, kv)| reads::<Held>(key, &kv.value).map(|held| (held.did, held.name))).collect()
    }

    /// 「[Opus 5.6] Fine: `person` reads `agent`, as the operator signed it for each of their keys.」
    pub async fn says(&self, body: &[u8], now: u64) -> Answer {
        match self.said(body, now).await {
            Ok(()) => self.shown().await,
            Err((status, why)) => refused(status, why),
        }
    }

    async fn said(&self, body: &[u8], now: u64) -> Refusable<()> {
        #[derive(Deserialize)]
        struct Said {
            agent: String,
            person: String,
            lines: Vec<Signed>,
        }
        #[derive(Deserialize)]
        struct Signed {
            aud: String,
            ucan: String,
        }
        let said: Said = asked(body)?;
        if said.lines.is_empty() {
            return Err((400, asked_wrong(say("nothing-was-signed", &[]))));
        }
        let others = self.others().await.map_err(unread)?;
        let Some(somebody) = others.get(&said.person) else {
            return Err((404, asked_wrong(say("nobody-here-is", &[("person", &said.person)]))));
        };
        let signs = self.signs().await.map_err(unread)?;
        let had = self.lines_of(&said.agent).await.map_err(unread)?;
        let by: Vec<&str> = had
            .iter()
            .map(|(_, line, _)| line)
            .filter(|line| line.iss == said.agent && signs.contains(&line.aud))
            .map(|line| line.aud.as_str())
            .collect();
        if by.is_empty() {
            return Err((409, asked_wrong(say("an-agent-signed-no-line-for-you", &[("agent", &said.agent)]))));
        }
        let to = To { person: said.person.clone(), name: somebody.name.clone() };
        let mut new = BTreeMap::new();
        for one in &said.lines {
            if !somebody.keys.contains(&one.aud) {
                return Err((400, asked_wrong(say("is-no-key-of", &[("key", &one.aud), ("name", &to.name)]))));
            }
            let sealed = decoded(&one.ucan)?;
            let Some(iss) = one_said(by.iter().copied(), |iss| {
                let line = Line { aud: &one.aud, cmd: "/read", sub: &said.agent, iss };
                (iss, is_said(&sealed, iss, |nonce| line.to_sign(nonce)))
            })? else {
                return Err((400, asked_wrong(say("the-line-is-not-that-one", &[("name", &to.name), ("agent", &said.agent)]))));
            };
            let at = format!("{LINES}{}/{}", said.agent, Id::of(&sealed));
            // 「[Opus 5.6] A line is known by its bytes: brought twice it is the same one, and one taken back stays so.」
            if had.iter().any(|(key, ..)| *key == at) {
                continue;
            }
            let (aud, iss, ucan) = (one.aud.clone(), iss.to_string(), one.ucan.clone());
            new.insert(at, Kept { aud, iss, ucan, at: now, to: Some(to.clone()), back: None });
        }
        let ops = new.iter().map(|(at, line)| put(at, line)).collect::<Result<Vec<_>>>().map_err(|why| (500, why))?;
        self.written(new.keys().map(|at| (at.as_str(), 0)).collect(), ops).await
    }

    /// 「[Opus 5.6] Taken back: each line of it, by the key that gave it.」
    pub async fn takes_back(&self, body: &[u8], now: u64) -> Answer {
        match self.taken_back(body, now).await {
            Ok(()) => self.shown().await,
            Err((status, why)) => refused(status, why),
        }
    }

    async fn taken_back(&self, body: &[u8], now: u64) -> Refusable<()> {
        #[derive(Deserialize)]
        struct Said {
            agent: String,
            lines: Vec<Signed>,
        }
        #[derive(Deserialize)]
        struct Signed {
            id: String,
            ucan: String,
        }
        let said: Said = asked(body)?;
        if said.lines.is_empty() {
            return Err((400, asked_wrong(say("nothing-was-signed", &[]))));
        }
        let had = self.lines_of(&said.agent).await.map_err(unread)?;
        let mut new = BTreeMap::new();
        for one in &said.lines {
            let at = format!("{LINES}{}/{}", said.agent, one.id);
            let Some((key, line, revision)) = had.iter().find(|(key, line, _)| *key == at && line.to.is_some()) else {
                return Err((404, asked_wrong(say("no-such-line-was-given", &[("id", &one.id), ("agent", &said.agent)]))));
            };
            if line.back.is_some() {
                continue;
            }
            let id = Id::of(&decoded(&line.ucan)?);
            let back = TakenBack { line: &id, iss: &line.iss };
            is_said(&decoded(&one.ucan)?, &line.iss, |nonce| back.to_sign(nonce)).map_err(|not| match not {
                // 「[Opus 5.6] Another device may give another key, and QNTX has it taken back by who gave it alone.」
                NotSaid::Another => (400, asked_wrong(say("it-is-not-its-taking-back", &[("id", &one.id), ("by", &line.iss)]))),
                NotSaid::NotSigned(error) => (400, asked_wrong(say("the-ucan-is-not-signed-by", &[("agent", &line.iss), ("error", &error)]))),
            })?;
            let (aud, iss, ucan, to) = (line.aud.clone(), line.iss.clone(), line.ucan.clone(), line.to.clone());
            let back = Some(Back { ucan: one.ucan.clone(), at: now });
            new.insert(key.as_str(), (*revision, Kept { aud, iss, ucan, at: line.at, to, back }));
        }
        let ops = new.iter().map(|(at, (_, line))| put(at, line)).collect::<Result<Vec<_>>>().map_err(|why| (500, why))?;
        self.written(new.iter().map(|(at, (revision, _))| (*at, *revision)).collect(), ops).await
    }

    async fn written(&self, unchanged: Vec<(&str, i64)>, ops: Vec<Op>) -> Refusable<()> {
        if ops.is_empty() || self.kept.txn(&unchanged, ops).await.map_err(unread)? {
            return Ok(());
        }
        Err((409, asked_wrong(say("it-changed-meanwhile", &[]))))
    }
}

fn reads<T: for<'de> Deserialize<'de>>(key: &str, value: &[u8]) -> Result<T> {
    crate::kept_as(key, value)
}

fn put(at: &str, line: &Kept) -> Result<Op> {
    Ok(Op::Put(at.into(), crate::written(at, line)?, Stays::UntilTakenOut))
}

/// 「[Opus 5.6] Which of `these` a line says, where `says` gives who is to have signed it and whether it is that one.」
/// 「[Opus 5.6] One that says it, and is not signed by them, is refused with why.」
fn one_said<'a>(
    these: impl Iterator<Item = &'a str>,
    says: impl Fn(&'a str) -> (&'a str, core::result::Result<(), NotSaid>),
) -> Refusable<Option<&'a str>> {
    for one in these {
        match says(one) {
            (_, Ok(())) => return Ok(Some(one)),
            (_, Err(NotSaid::Another)) => {}
            (by, Err(NotSaid::NotSigned(error))) => {
                return Err((400, asked_wrong(say("the-ucan-is-not-signed-by", &[("agent", by), ("error", &error)]))));
            }
        }
    }
    Ok(None)
}

fn asked<T: for<'de> Deserialize<'de>>(body: &[u8]) -> Refusable<T> {
    serde_json::from_slice(body).map_err(|e| (400, asked_wrong(say("what-was-signed-does-not-read", &[("error", &e.to_string())]))))
}

fn decoded(ucan: &str) -> Refusable<Vec<u8>> {
    STANDARD.decode(ucan).map_err(|e| (400, asked_wrong(say("the-ucan-is-not-base64", &[("error", &e.to_string())]))))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]
mod tests {
    use laye_me::Keypair;
    use laye_me::line::{NONCE, sealed};
    use serde_json::Value;

    use super::*;
    use crate::held_in_tests::{Held, did, done};
    use crate::passkeys::Shown;

    const NAME: &str = "c.example";
    const BOB: &str = "github:1";
    const ALICE: &str = "github:2";

    fn signed(key: &Keypair, says: impl Fn(&[u8; NONCE]) -> Vec<u8>) -> String {
        let nonce: [u8; NONCE] = rand::random();
        let said = says(&nonce);
        STANDARD.encode(sealed(&key.sign(&said).unwrap().try_into().unwrap(), &said))
    }

    fn line(key: &Keypair, aud: &str, sub: &str) -> String {
        let iss = did(key);
        signed(key, |nonce| Line { aud, cmd: "/read", sub, iss: &iss }.to_sign(nonce))
    }

    fn back(key: &Keypair, ucan: &str) -> String {
        let (iss, id) = (did(key), Id::of(&STANDARD.decode(ucan).unwrap()));
        signed(key, |nonce| TakenBack { line: &id, iss: &iss }.to_sign(nonce))
    }

    /// 「[Opus 5.6] Bob's machine lets Robert in, and Bob's passkey for C gives him another key. Alice is somebody」
    /// 「[Opus 5.6] another laye lets in: with a passkey, and a machine she said yes to.」
    struct Story {
        kept: Held,
        admitters: Vec<String>,
        machine: Keypair,
        bob: Keypair,
        robert: Keypair,
        alice: Keypair,
        hers: Keypair,
    }

    fn story() -> Story {
        let machine = laye_me::fresh();
        let story = Story {
            kept: Held::default(),
            admitters: vec![did(&machine)],
            machine,
            bob: laye_me::fresh(),
            robert: laye_me::fresh(),
            alice: laye_me::fresh(),
            hers: laye_me::fresh(),
        };
        let passkey = |person: &str, name: &str, rp_id: &str, owner: &Keypair| Passkey {
            person: person.into(),
            level: "USER".into(),
            binding: None,
            alg: -8,
            public_key: String::new(),
            sign_count: 0,
            owners: vec![did(owner)],
            rp_id: rp_id.into(),
            by: String::new(),
            at: 1,
            shown: Some(Shown { name: name.into(), account: format!("{name}-proved"), ..Shown::default() }),
        };
        let yes = json!({ "person": ALICE, "level": "USER", "label": "hers", "at": 1, "by": "laye" });
        let rows = [
            (format!("{PASSKEYS}bobs"), json!(passkey(BOB, "Bob", NAME, &story.bob))),
            (format!("{PASSKEYS}bobs-elsewhere"), json!(passkey(BOB, "Bob", "laye.example", &laye_me::fresh()))),
            (format!("{PASSKEYS}alices"), json!(passkey(ALICE, "Alice", "laye.example", &story.alice))),
            (format!("{}{}", devices::KEYS, did(&story.hers)), yes),
        ];
        for (key, value) in rows {
            let put = Op::Put(key, value.to_string().into_bytes(), Stays::UntilTakenOut);
            assert!(done(story.kept.txn(&[], vec![put])).unwrap());
        }
        story
    }

    impl Story {
        fn fine(&self) -> Fine<'_, Held> {
            Fine { kept: &self.kept, name: NAME, operator: BOB, admitters: &self.admitters }
        }

        fn robert_signs(&self) {
            let (fine, robert) = (self.fine(), did(&self.robert));
            let for_bob = done(fine.lacks(&did(&self.machine), &robert)).unwrap();
            assert_eq!(for_bob, [did(&self.bob)], "the key of his passkey here, and none he has elsewhere");
            let ucans: Vec<_> = for_bob.iter().map(|bob| line(&self.robert, bob, &robert)).collect();
            let firsts = done(fine.firsts(&did(&self.machine), &robert, &ucans, 1)).map_err(|(_, why)| why).unwrap();
            done(fine.keep(&robert, firsts)).unwrap();
            assert!(done(fine.lacks(&did(&self.machine), &robert)).unwrap().is_empty(), "and it is not asked again");
        }

        fn says(&self, signer: &Keypair, auds: &[&Keypair]) -> Answer {
            let robert = did(&self.robert);
            let lines: Vec<_> = auds.iter().map(|aud| json!({ "aud": did(aud), "ucan": line(signer, &did(aud), &robert) })).collect();
            done(self.fine().says(json!({ "agent": robert, "person": ALICE, "lines": lines }).to_string().as_bytes(), 2))
        }

        fn takes_back(&self, signer: &Keypair, given: &Value) -> Answer {
            let lines: Vec<_> = given.as_array().unwrap().iter()
                .map(|one| json!({ "id": one["id"], "ucan": back(signer, one["ucan"].as_str().unwrap()) }))
                .collect();
            done(self.fine().takes_back(json!({ "agent": did(&self.robert), "lines": lines }).to_string().as_bytes(), 3))
        }
    }

    // "the story of Bob being OK with Alice looking at the transcripts of its named Agent: Robert"
    #[test]
    fn bob_says_fine_and_takes_it_back() {
        let story = story();
        story.robert_signs();
        let before = done(story.fine().shown()).body;
        assert_eq!((before["people"][0]["name"].as_str(), before["people"][0]["keys"].as_array().unwrap().len()), (Some("Alice"), 2));
        assert_eq!(before["people"].as_array().unwrap().len(), 1, "Bob is not asked whether he reads his own");
        assert_eq!(before["people"][0]["account"], "Alice-proved", "and Bob sees which Alice it is");
        assert_eq!(before["agents"][0]["read_by"], json!([]));

        let said = story.says(&story.bob, &[&story.alice, &story.hers]);
        assert_eq!(said.status, 200, "{}", said.body);
        let read_by = &said.body["agents"][0]["read_by"];
        assert_eq!((read_by.as_array().unwrap().len(), read_by[0]["name"].as_str()), (1, Some("Alice")), "one grant");
        assert_eq!(read_by[0]["lines"].as_array().unwrap().len(), 2, "by either of her keys");

        let after = story.takes_back(&story.bob, &read_by[0]["lines"]);
        assert_eq!((after.status, &after.body["agents"][0]["read_by"]), (200, &json!([])), "{}", after.body);
        let again = story.says(&story.bob, &[&story.alice]);
        assert_eq!(again.body["agents"][0]["read_by"][0]["lines"].as_array().unwrap().len(), 1, "and it can be fine again");
    }

    #[test]
    fn a_line_taken_back_and_brought_again_stays_taken_back() {
        let story = story();
        story.robert_signs();
        let (robert, alice) = (did(&story.robert), did(&story.alice));
        let body = json!({ "agent": robert, "person": ALICE, "lines": [{ "aud": alice, "ucan": line(&story.bob, &alice, &robert) }] }).to_string();
        let said = done(story.fine().says(body.as_bytes(), 2)).body;
        assert_eq!(story.takes_back(&story.bob, &said["agents"][0]["read_by"][0]["lines"]).status, 200);
        let replayed = done(story.fine().says(body.as_bytes(), 4));
        assert_eq!((replayed.status, &replayed.body["agents"][0]["read_by"]), (200, &json!([])));
    }

    #[test]
    fn nobody_else_says_it_or_takes_it_back() {
        let story = story();
        assert_eq!(story.says(&story.bob, &[&story.alice]).status, 409, "Robert signed nothing for Bob's passkey");
        story.robert_signs();
        for (signer, who) in [(&story.machine, "his machine"), (&story.alice, "Alice"), (&story.robert, "Robert")] {
            assert_eq!(story.says(signer, &[&story.alice]).status, 400, "{who} says it for Bob");
        }
        assert_eq!(story.says(&story.bob, &[&laye_me::fresh()]).status, 400, "a key that is not hers");
        assert_eq!(done(story.fine().says(br#"{"agent":"x","person":"github:9","lines":[{"aud":"a","ucan":"b"}]}"#, 2)).status, 404);
        assert_eq!(done(story.fine().shown()).body["agents"][0]["read_by"], json!([]));

        let said = story.says(&story.bob, &[&story.alice]).body;
        let given = &said["agents"][0]["read_by"][0]["lines"];
        for signer in [&story.machine, &story.alice, &story.robert] {
            assert_eq!(story.takes_back(signer, given).status, 400);
        }
        assert_ne!(done(story.fine().shown()).body["agents"][0]["read_by"], json!([]), "it still stands");
    }

    #[test]
    fn an_agent_of_another_is_not_bobs_to_say_anything_of() {
        let story = story();
        let (fine, robert) = (story.fine(), did(&story.robert));
        assert_eq!(done(fine.lacks(&did(&story.hers), &robert)).unwrap(), Vec::<String>::new());
        let ucan = line(&story.robert, &did(&story.bob), &robert);
        let refused = done(fine.firsts(&did(&story.hers), &robert, &[ucan], 1));
        assert_eq!(refused.err().map(|(status, _)| status), Some(400));
        let another = line(&story.robert, &did(&story.alice), &robert);
        assert!(done(fine.firsts(&did(&story.machine), &robert, &[another], 1)).is_err(), "for Alice, by Robert alone");
        assert_eq!(done(fine.shown()).body["agents"], json!([]));
    }

    #[test]
    fn a_line_somebody_else_signed_says_so() {
        let story = story();
        story.robert_signs();
        let (robert, bob, alice) = (did(&story.robert), did(&story.bob), did(&story.alice));
        let as_robert = signed(&story.alice, |nonce| Line { aud: &bob, cmd: "/read", sub: &robert, iss: &robert }.to_sign(nonce));
        let (status, why) = done(story.fine().firsts(&did(&story.machine), &robert, &[as_robert], 2)).err().unwrap();
        assert_eq!((status, why.to_string().contains("does not verify")), (400, true), "{why}");
        let as_bob = signed(&story.alice, |nonce| Line { aud: &alice, cmd: "/read", sub: &robert, iss: &bob }.to_sign(nonce));
        let asks = json!({ "agent": robert, "person": ALICE, "lines": [{ "aud": alice, "ucan": as_bob }] }).to_string();
        let refused = done(story.fine().says(asks.as_bytes(), 2));
        assert_eq!((refused.status, refused.body.to_string().contains("does not verify")), (400, true), "{}", refused.body);
    }

    #[test]
    fn robert_signs_once_for_each_key() {
        let story = story();
        story.robert_signs();
        let (fine, robert, machine) = (story.fine(), did(&story.robert), did(&story.machine));
        let again = line(&story.robert, &did(&story.bob), &robert);
        let firsts = done(fine.firsts(&machine, &robert, &[again], 2)).map_err(|(_, why)| why).unwrap();
        done(fine.keep(&robert, firsts)).unwrap();
        assert_eq!(done(fine.lines_of(&robert)).unwrap().len(), 1);
    }
}
