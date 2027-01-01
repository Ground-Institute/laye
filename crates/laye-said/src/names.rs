//! Who is admitted, and the name each session holds: laye's, kept in etcd, so
//! every laye sharing that etcd gives one name to one session.

// "I WANT A SESSION TO BE ABLE TO GIVE ITSELF AN AVAILABLE NAME, AMONGST ALL PARTICIPANTS IN THE CLUSTER"
// "SO, ONE ALDER"
// "ONE SLATE"
// "AND LAYE OWNS IDENTITY"
// "I'd put names under /names/ there from the start,"
//
// A session's key is admitted by a key laye's settings name, and then the
// session names itself by its own key. A name is one session's at a time, in
// any case of its letters; a session that takes another name lets go of the
// one it held. QNTX is told of each, as it was told before laye answered them.

use crate::{Refusable, Result, broke};
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::governance::say;
use crate::{Op, Stays, Store};

/// Where a session's admission is kept: `/admitted/<did>`.
const ADMITTED: &str = "/admitted/";
/// Where a name is kept, by its letters in lower case: `/names/<name>`.
pub(crate) const NAMES: &str = "/names/";
/// Where the name a session holds is found from its DID: `/named/<did>`.
const NAMED: &str = "/named/";

/// How often a name is asked for again when another laye wrote between.
const TRIES: usize = 5;

/// As QNTX holds a name to: `auth.MaxName`.
const MAX_NAME: usize = 64;
/// As QNTX holds it: root is nobody's name (`access.RootName`).
const ROOT_NAME: &str = "root";
/// Who gives a session its name, as QNTX takes it (`nameGivers`).
const GIVERS: [&str; 3] = ["user", "itself", "harness"];

pub struct Names<K: Store> {
    /// 「[Opus 5.5] Where admissions and names are kept: etcd for laye-front, C's Durable」
    /// 「[Opus 5.5] Object for C.」
    pub kept: K,
    /// The keys whose signature admits a session's key: the key the person
    /// said yes to, ~/.qntx/key, on each machine.
    pub admitters: Vec<String>,
}

#[derive(Serialize, Deserialize)]
struct Admitted {
    label: String,
    by: String,
    at: u64,
    // "Every person participant,"
    // "has their own network/cluster of named agents"
    // "kept by the same laye, (like `lgi`)"
    /// 「[Opus 5.6] The line the agent signed for who let it in: they are read of it, by itself. Whoever else reads」
    /// 「[Opus 5.6] the agent rests on it (first.rs). In base64, as QNTX takes it.」
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ucan: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct Held {
    name: String,
    did: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    given: Option<String>,
    at: u64,
}

/// 「[Opus 5.6] What laye answers: its words, or the status it is refused with and the Error of why.」
pub type Answer = Refusable<String>;

impl<K: Store> Names<K> {
    /// `signer` admits `did`, called `label`. 200 admitted now; 409 already.
    /// 「[Opus 5.6] `ucan` is the line `did` signed for it, and empty where it sent none.」
    pub async fn admit(&self, signer: &str, did: &str, label: &str, ucan: &str, now: u64) -> Answer {
        // A key laye's settings name, or a key a person said yes to at laye.
        let said_yes_to = match crate::devices::whose(&self.kept, signer).await {
            Ok(yes) => yes.is_some(),
            Err(e) => return Err((503, e)),
        };
        if !said_yes_to && !self.admitters.iter().any(|a| a == signer) {
            return Err((403, broke(crate::governance::say("is-not-a-key-laye-takes-to", &[("signer", signer)]))));
        }
        if let Err(e) = laye_me::didkey::decode(did) {
            return Err((400, broke(crate::governance::say("did-is-no-did-key", &[("error", &e.to_string())]))));
        }
        if did == signer {
            return Err((400, broke(crate::governance::say("a-key-does-not-admit-itself", &[]))));
        }
        let label = label.trim();
        if label.is_empty() {
            return Err((400, broke(crate::governance::say("label-is-what-the-session-is-called", &[]))));
        }
        let ucan = match ucan {
            "" => None,
            ucan => match crate::first::check(ucan, signer, did) {
                Ok(()) => Some(ucan.to_string()),
                Err(why) => return Err((400, why)),
            },
        };
        let key = format!("{ADMITTED}{did}");
        let record = match serde_json::to_vec(&Admitted {
            label: label.into(),
            by: signer.into(),
            at: now,
            ucan: ucan.clone(),
        }) {
            Ok(record) => record,
            Err(e) => return Err((500, broke(e.to_string()))),
        };
        // Written only where nothing is kept yet: the first admission stands.
        match self
            .kept
            .txn(&[(&key, 0)], vec![Op::Put(key.clone(), record, Stays::UntilTakenOut)])
            .await
        {
            Ok(true) => Ok(json!({ "did": did, "admitted_by": signer }).to_string()),
            Ok(false) => match self.keep_line(&key, ucan).await {
                Ok(_) => Err((409, broke(crate::governance::say("is-already-held", &[("did", did)])))),
                Err(e) => Err((503, e)),
            },
            Err(e) => Err((503, e)),
        }
    }

    /// 「[Opus 5.6] The line kept with an admission that has none, and whether it was. The rest of the admission」
    /// 「[Opus 5.6] stays as it is, and so does a line that is there.」
    async fn keep_line(&self, at: &str, ucan: Option<String>) -> Result<bool> {
        if ucan.is_none() {
            return Ok(false);
        }
        for _ in 0..TRIES {
            let Some(kv) = self.kept.get(at).await? else {
                return Ok(false);
            };
            let mut admitted: Admitted = serde_json::from_slice(&kv.value)
                .map_err(|e| broke(say("what-is-kept-at-does-not-read", &[("at", at), ("error", &e.to_string())])))?;
            if admitted.ucan.is_some() {
                return Ok(false);
            }
            admitted.ucan.clone_from(&ucan);
            let record = serde_json::to_vec(&admitted).map_err(|e| broke(e.to_string()))?;
            let put = vec![Op::Put(at.into(), record, Stays::UntilTakenOut)];
            if self.kept.txn(&[(at, kv.mod_revision)], put).await? {
                return Ok(true);
            }
        }
        Err(broke(say("the-line-was-not-kept", &[("at", at), ("times", &TRIES.to_string())])))
    }

    /// The session `did` takes `name`. 200 with the name and the DID; 403 when
    /// another session holds it.
    pub async fn name(&self, did: &str, name: &str, given: Option<&str>, now: u64) -> Answer {
        let name = name.trim();
        if let Some(why) = no_name(name) {
            return Err((400, broke(why)));
        }
        if let Some(given) = given.filter(|g| !g.is_empty())
            && !GIVERS.contains(&given)
        {
            return Err((400, broke(crate::governance::say("is-not-who-gives-a-name", &[("given", &format!("{:?}", given)), ("givers", &(GIVERS.join(", ")).to_string())]))));
        }
        match self.kept.get(&format!("{ADMITTED}{did}")).await {
            Ok(Some(_)) => {}
            Ok(None) => {
                return Err((401, broke(say("name-not-admitted", &[("did", did)]))));
            }
            Err(e) => return Err((503, e)),
        }
        let at = format!("{NAMES}{}", name.to_ascii_lowercase());
        let mine = format!("{NAMED}{did}");
        for _ in 0..TRIES {
            let held = match self.kept.get(&at).await {
                Ok(held) => held,
                Err(e) => return Err((503, e)),
            };
            let holder = match held
                .as_ref()
                .map(|kv| serde_json::from_slice::<Held>(&kv.value))
                .transpose()
            {
                Ok(holder) => holder,
                Err(e) => return Err((500, broke(crate::governance::say("what-is-kept-at-does-not-read", &[("at", &at.to_string()), ("error", &e.to_string())])))),
            };
            if let Some(holder) = &holder {
                if holder.did != did {
                    return Err((403, broke(say("name-taken", &[("name", &format!("{name:?}"))]))));
                }
                if holder.name == name {
                    return Ok(named(name, did));
                }
            }
            let left = match self.kept.get(&mine).await {
                Ok(left) => left,
                Err(e) => return Err((503, e)),
            };
            let record = match serde_json::to_vec(&Held {
                name: name.into(),
                did: did.into(),
                given: given.filter(|g| !g.is_empty()).map(str::to_string),
                at: now,
            }) {
                Ok(record) => record,
                Err(e) => return Err((500, broke(e.to_string()))),
            };
            let mut ops = vec![
                Op::Put(at.clone(), record, Stays::UntilTakenOut),
                Op::Put(mine.clone(), at.clone().into_bytes(), Stays::UntilTakenOut),
            ];
            let mut unchanged = vec![
                (at.as_str(), held.as_ref().map_or(0, |kv| kv.mod_revision)),
                (mine.as_str(), left.as_ref().map_or(0, |kv| kv.mod_revision)),
            ];
            // The name it held is let go of, while it is still this session's.
            let was = left
                .as_ref()
                .map(|kv| String::from_utf8_lossy(&kv.value).into_owned())
                .filter(|was| *was != at);
            let was_held = match &was {
                Some(was) => match self.kept.get(was).await {
                    Ok(kv) => kv,
                    Err(e) => return Err((503, e)),
                },
                None => None,
            };
            if let (Some(was), Some(kv)) = (&was, &was_held)
                && crate::told(crate::kept_as::<Held>(was, &kv.value)).is_some_and(|h| h.did == did)
            {
                ops.push(Op::Delete(was.clone()));
                unchanged.push((was.as_str(), kv.mod_revision));
            }
            match self.kept.txn(&unchanged, ops).await {
                Ok(true) => return Ok(named(name, did)),
                // Another laye wrote between the reading and the writing.
                Ok(false) => continue,
                Err(e) => return Err((503, e)),
            }
        }
        Err((503, broke(say(
                "name-asked-for",
                &[
                    ("name", &format!("{name:?}")),
                    ("times", &TRIES.to_string()),
                ],
            ))))
    }

    // "yes, i want to reach any agent from anywhere"
    // "this is the new reality / make the rest adjust to it"
    /// 「[Fable 5.2] What C admitted and the names it holds, kept here as C holds them: who is」
    /// 「[Fable 5.2] admitted, where none is kept yet; and for each session the name it goes by at」
    /// 「[Fable 5.2] C, letting go of the one it went by before. Until 2026-12-18 a name was kept」
    /// 「[Fable 5.2] only where none was, so what was said to a name that had changed hands went」
    /// 「[Fable 5.2] to whoever held it first. A name given here after C's stays as it is.」
    /// 「[Fable 5.2] Answers how many keys were kept, and how many stood already.」
    pub async fn as_c_holds(
        &self,
        handed: &BTreeMap<String, String>,
    ) -> Result<(usize, usize)> {
        let mut here = BTreeMap::new();
        for prefix in [ADMITTED, NAMES, NAMED] {
            here.extend(self.kept.under(prefix).await?);
        }
        let reads = |key: &str, value: &[u8]| {
            serde_json::from_slice::<Held>(value)
                .map_err(|e| broke(crate::governance::say("what-is-kept-at-does-not-read", &[("at", key), ("error", &e.to_string())])))
        };
        let (mut kept, mut already) = (0, 0);
        for (key, value) in handed.iter().filter(|(key, _)| key.starts_with(ADMITTED)) {
            if let Some(kv) = here.get(key) {
                let ucan = |value: &[u8]| {
                    serde_json::from_slice::<Admitted>(value)
                        .map(|admitted| admitted.ucan)
                        .map_err(|e| broke(say("what-is-kept-at-does-not-read", &[("at", key), ("error", &e.to_string())])))
                };
                // 「[Opus 5.6] The line C has of it is kept with it here, where it has none yet.」
                let theirs = ucan(value.as_bytes())?;
                let kept_now = theirs.is_some() && ucan(&kv.value)?.is_none() && self.keep_line(key, theirs).await?;
                match kept_now {
                    true => kept += 1,
                    false => already += 1,
                }
                continue;
            }
            let put = vec![Op::Put(key.clone(), value.clone().into_bytes(), Stays::UntilTakenOut)];
            match self.kept.txn(&[(key, 0)], put).await? {
                true => kept += 1,
                false => already += 1,
            }
        }
        for (mine, at) in handed.iter().filter(|(key, _)| key.starts_with(NAMED)) {
            let did = mine.trim_start_matches(NAMED);
            let Some(record) = handed.get(at) else {
                continue;
            };
            let theirs = reads(at, record.as_bytes())?;
            if theirs.did != did {
                continue;
            }
            let was = here
                .get(mine)
                .map(|kv| String::from_utf8_lossy(&kv.value).into_owned());
            let held = here.get(at);
            let holder = held.map(|kv| reads(at, &kv.value)).transpose()?;
            if was.as_ref() == Some(at)
                && holder.as_ref().is_some_and(|h| h.did == did && h.name == theirs.name)
            {
                already += 2;
                continue;
            }
            let before = was.as_ref().filter(|was| *was != at);
            let before = before.and_then(|was| Some((was, here.get(was)?)));
            let before = match before {
                Some((was, kv)) => Some((was, kv, reads(was, &kv.value)?)).filter(|b| b.2.did == did),
                None => None,
            };
            // 「[Fable 5.2] Given here since C gave its own: this one is the later word.」
            if holder.as_ref().is_some_and(|h| h.at > theirs.at)
                || before.as_ref().is_some_and(|b| b.2.at > theirs.at)
            {
                already += 2;
                continue;
            }
            let mut unchanged = vec![
                (at.as_str(), held.map_or(0, |kv| kv.mod_revision)),
                (mine.as_str(), here.get(mine).map_or(0, |kv| kv.mod_revision)),
            ];
            let mut ops = vec![
                Op::Put(at.clone(), record.clone().into_bytes(), Stays::UntilTakenOut),
                Op::Put(mine.clone(), at.clone().into_bytes(), Stays::UntilTakenOut),
            ];
            if let Some((was, kv, _)) = &before {
                // 「[Fable 5.2] Unless C gave that name to another session, whose own turn writes it.」
                if !handed.contains_key(*was) {
                    unchanged.push((was.as_str(), kv.mod_revision));
                    ops.push(Op::Delete((*was).clone()));
                }
            }
            // 「[Fable 5.2] Moved between the reading and the writing: the next taking sees it.」
            if self.kept.txn(&unchanged, ops).await? {
                kept += 2;
            }
        }
        Ok((kept, already))
    }
}

/// What QNTX answers a name with (`protocol.Named`).
fn named(name: &str, did: &str) -> String {
    json!({ "name": name, "did": did }).to_string()
}

/// Why this is no name, as QNTX says it (`noName`); None when it is one.
pub fn no_name(name: &str) -> Option<String> {
    if name.is_empty() || name.chars().any(char::is_control) {
        return Some(say("name-one-line", &[]));
    }
    if name.len() > MAX_NAME {
        return Some(say("name-too-long", &[("most", &MAX_NAME.to_string())]));
    }
    if name.eq_ignore_ascii_case(ROOT_NAME) {
        return Some(say("name-not-available", &[("name", ROOT_NAME)]));
    }
    // "i want to ban numbers in names"
    // "a name is an Uppercase character followed by normal lowercase characters"
    // "and a name can be two names after each other as well"
    // "or three"
    // "so no special chars in names as well"
    // "a Name needs to be able to be phonetically spoken"
    // "Names need to be compatible with STT/TTS"
    let words: Vec<&str> = name.split(' ').collect();
    if words.len() > 3 {
        return Some(say("name-words", &[]));
    }
    for word in words {
        if !can_be_said(word) {
            return Some(say("name-word", &[("word", &format!("{word:?}"))]));
        }
    }
    None
}

/// A capital letter and then lowercase letters, a to z, one of them a vowel.
fn can_be_said(word: &str) -> bool {
    let mut letters = word.chars();
    let Some(first) = letters.next() else {
        return false;
    };
    if word.len() < 2 || !first.is_ascii_uppercase() {
        return false;
    }
    let mut voiced = "AEIOUY".contains(first);
    for letter in letters {
        if !letter.is_ascii_lowercase() {
            return false;
        }
        voiced = voiced || "aeiouy".contains(letter);
    }
    voiced
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::{ADMITTED, Admitted, Names, no_name};
    use crate::Store;
    use crate::held_in_tests::{Held, done};

    const BOB: &str = "did:key:z6Mko9hTggMwjSTEaJaPUfE6tqcy2xvU6BnNq3e3o8qVBiyH";
    const ROBERT: &str = "did:key:z6MkvRXNYcE7MMduynWTgeKbDaT1iijDSC8pZqXZc8rHPrf2";
    /// 「[Opus 5.6] BOB is read of ROBERT by ROBERT, as QNTX has it too (ats/ucan/testdata/1-bob-by-robert.cbor).」
    const AGREED: &str = "glhAtHoQMHuF5B3lWrnyVjukwYDCzP4FRi0smk7evL3ZjA97scryyWYmO38YN9h8zOdEGJEeBUyWu6NecHN4pbseAqJhaEg0Ae0B7QETcXN1Y2FuL2RsZ0AxLjAuMC1yYy4xp2NhdWR4OGRpZDprZXk6ejZNa285aFRnZ013alNURWFKYVBVZkU2dHFjeTJ4dlU2Qm5OcTNlM284cVZCaXlIY2NtZGUvcmVhZGNleHD2Y2lzc3g4ZGlkOmtleTp6Nk1rdlJYTlljRTdNTWR1eW5XVGdlS2JEYVQxaWlqRFNDOHBacVhaYzhySFByZjJjcG9sgGNzdWJ4OGRpZDprZXk6ejZNa3ZSWE5ZY0U3TU1kdXluV1RnZUtiRGFUMWlpakRTQzhwWnFYWmM4ckhQcmYyZW5vbmNlTAcHBwcHBwcHBwcHBw==";

    fn bobs() -> Names<Held> {
        Names { kept: Held::default(), admitters: vec![BOB.into()] }
    }

    fn kept_of_robert(names: &Names<Held>) -> Option<Admitted> {
        done(names.kept.get(&format!("{ADMITTED}{ROBERT}")))
            .unwrap()
            .map(|kv| serde_json::from_slice(&kv.value).unwrap())
    }

    // "has their own network/cluster of named agents"
    // "kept by the same laye"
    #[test]
    fn what_robert_signs_is_kept_with_his_admission() {
        let names = bobs();
        done(names.admit(BOB, ROBERT, "Robert", AGREED, 1)).unwrap();
        assert_eq!(kept_of_robert(&names).unwrap().ucan.as_deref(), Some(AGREED));
    }

    #[test]
    fn an_agent_let_in_before_has_its_line_kept_when_it_is_asked_for_again() {
        let names = bobs();
        done(names.admit(BOB, ROBERT, "Robert", "", 1)).unwrap();
        assert_eq!(kept_of_robert(&names).unwrap().ucan, None);
        assert_eq!(done(names.admit(BOB, ROBERT, "Another", AGREED, 2)).unwrap_err().0, 409);
        let kept = kept_of_robert(&names).unwrap();
        assert_eq!(kept.ucan.as_deref(), Some(AGREED));
        assert_eq!((kept.label.as_str(), kept.at), ("Robert", 1), "the first admission stands");
    }

    #[test]
    fn a_line_that_is_not_that_one_lets_nobody_in() {
        use base64::Engine;
        use base64::engine::general_purpose::STANDARD;
        let agreed = STANDARD.decode(AGREED).unwrap();
        let changed = |at: usize| {
            let mut bytes = agreed.clone();
            bytes[at] ^= 1;
            STANDARD.encode(bytes)
        };
        let longer = STANDARD.encode([agreed.as_slice(), &[0]].concat());
        for (said, what) in [
            ("no base64 !".to_string(), "it is no base64"),
            (changed(3), "the signature is another"),
            (changed(agreed.len() - 1), "the nonce was changed after it was signed"),
            (changed(0xa9), "it gives something else than read"),
            (longer, "something follows it"),
            (STANDARD.encode(&agreed[..40]), "it is cut short"),
        ] {
            let names = bobs();
            let (status, why) = done(names.admit(BOB, ROBERT, "Robert", &said, 1)).unwrap_err();
            assert_eq!(status, 400, "{what}: {why}");
            assert!(!why.title().is_empty(), "{what}: and it is not said why");
            assert!(kept_of_robert(&names).is_none(), "{what}: and Robert was let in");
        }
        // 「[Opus 5.6] Signed for Bob, it lets nobody else read Robert.」
        let alice = "did:key:z6Mkon3Necd6NkkyfoGoHxid2znGc59LU3K7mubaRcFbLfLX";
        let names = Names { kept: Held::default(), admitters: vec![alice.into()] };
        assert_eq!(done(names.admit(alice, ROBERT, "Robert", AGREED, 1)).unwrap_err().0, 400);
    }

    #[test]
    fn a_line_c_keeps_is_kept_here_too() {
        let (here, at_c) = (bobs(), bobs());
        done(here.admit(BOB, ROBERT, "Robert", "", 1)).unwrap();
        done(at_c.admit(BOB, ROBERT, "Robert", AGREED, 2)).unwrap();
        let handed = done(at_c.kept.under(ADMITTED)).unwrap().into_iter()
            .map(|(key, kv)| (key, String::from_utf8(kv.value).unwrap()))
            .collect();
        done(here.as_c_holds(&handed)).unwrap();
        let kept = kept_of_robert(&here).unwrap();
        assert_eq!((kept.ucan.as_deref(), kept.at), (Some(AGREED), 1));
    }

    #[test]
    fn a_name_is_what_qntx_holds_a_name_to() {
        for name in ["Alder", "Slate", "Mary Ann", "Ya Ya Ya", "Ab"] {
            assert_eq!(no_name(name), None, "{name}");
        }
        for name in [
            "",
            "alder",
            "Alder2",
            "AL",
            "Brr",
            "Al-der",
            "A b",
            "Root",
            "ROOT",
            "One Two Three Four",
            "Al\nder",
        ] {
            assert!(no_name(name).is_some(), "{name:?} is a name");
        }
    }
}
