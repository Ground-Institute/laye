//! "laye should get it's own island as well"
//! "laye owning collections, with the island in laye."
//!
//! What waits at laye for a person's agents stands on the island of laye's own
//! app, on their phone: started by laye through Apple with the app closed,
//! moved as what waits changes, and ended when nothing waits. A press on it
//! is the person's act on the collection, at laye.
//!
//! The app hands laye the tokens Apple gives it: the phone's, to start one by,
//! and each activity's own, to move and end it.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::apns::{Apns, Said};
use crate::collected::{Collected, Collections, STANDS_ANSWERED, Turning};
use crate::etcd::{Etcd, Op, Stays};
use laye_said::A_DAY;
use laye_said::people;

/// The tokens a person's phones start Live Activities by: `/island/phones/<person>/<token>`.
pub const PHONES: &str = "/island/phones/";
/// Each activity that stands, by its own token: `/island/stands/<token>`.
pub const STANDS: &str = "/island/stands/";
/// The time a collection was last started for on a phone: `/island/started/<phone>/<did>`.
pub const STARTED: &str = "/island/started/";
/// 「[Opus 5.6] Each activity a press took off its phone, by its own token: `/island/over/<token>`, and when.」
/// 「[Opus 5.6] It outlives what stands: the app may hand the token once more as it is pressed.」
pub const OVER: &str = "/island/over/";
/// 「[Opus 5.6] How long a token that is over is kept: Apple lets no activity stand longer.」
const OVER_FOR: u64 = 8 * 3600;

/// The one Live Activity type of laye's app.
pub const TYPE: &str = "WaitsAttributes";

/// Where a press on the island acts, under /api/ as every island's press asks
/// (lib.rs, /api/laye/collected/<act>).
pub const ACT: &str = "/api/laye/collected/";

/// 「[Opus 5.5] What `waits` names a person's one activity by: everything that waits on them.」
pub const ON: &str = "laye/waits-on/";

/// 「[Opus 5.5] The `waits` of the one activity of `person`.」
pub fn waits_on(person: &str) -> String {
    format!("{ON}{person}")
}

/// One activity that stands on a phone, as laye last said it.
#[derive(Serialize, Deserialize, Default)]
pub struct Stands {
    pub person: String,
    pub waits: String,
    /// The phone it stands on, by the token it starts them by.
    #[serde(default)]
    pub phone: String,
    /// What it shows, marked, as laye last said it.
    #[serde(default)]
    pub shows: String,
    /// 「[Opus 5.5] When the app handed it, in seconds since 1970.」
    #[serde(default)]
    pub since: u64,
}

/// "Apple is saying max 8 hours per activity, we dont care, we keep it going
/// 「[Opus 5.5] by cancelling beofre it ends and starting again."」
///
/// 「[Opus 5.5] How long one activity stands before laye starts the next for the same」
/// 「[Opus 5.5] person on the same phone, short of Apple's eight hours. The one before」
/// 「[Opus 5.5] ends once the next stands, so what waits is there the whole time.」
pub const RENEW: u64 = 7 * 3600;

/// 「[Opus 5.5] Whether an activity that stood since `since` is to be followed by the next.」
pub fn renewed(since: u64, now: u64) -> bool {
    now.saturating_sub(since) >= RENEW
}

/// 「[Opus 5.5] How long laye waits for the app to hand back the token of an activity it」
/// 「[Opus 5.5] started, before it takes it that none stands and starts one again. On q, on」
/// 「[Opus 5.5] 2026-11-30, a start the app never answered held off every start for 5.8」
/// 「[Opus 5.5] hours while four things waited on the person and nothing stood.」
pub const ANSWERED: u64 = 3600;

/// 「[Opus 5.5] Whether a start made at `at` went unanswered for so long that it is made again.」
pub fn unanswered(at: u64, now: u64) -> bool {
    now.saturating_sub(at) >= ANSWERED
}

/// 「[Opus 5.6] An activity a press took off its phone, as laye keeps it.」
#[derive(Serialize, Deserialize, Default)]
pub struct Over {
    pub phone: String,
    pub at: u64,
}

/// 「[Opus 5.6] Whether what laye started at `at` on `phone` may still come to stand, so none is started」
/// 「[Opus 5.6] beside it: not where the person has pressed one off that phone since.」
pub fn awaited(at: u64, phone: &str, over: &BTreeMap<String, Over>, now: u64) -> bool {
    !unanswered(at, now) && !over.values().any(|o| o.phone == phone && o.at > at)
}

/// 「[Opus 5.6] Keeps that `person` pressed their activity off the phone. laye said the option that takes」
/// 「[Opus 5.6] it off, and did the press: it waits for nobody to say so. On q, 2026-12-25, a cancel at」
/// 「[Opus 5.6] 12:45:40 took it off, and laye moved it at 12:45:55 and 13:26:10 where nothing stood.」
pub async fn pressed_off(
    held: &Collections<'_, Etcd>,
    person: &str,
    now: u64,
) -> Result<(), String> {
    let waits = waits_on(person);
    let mut ops = Vec::new();
    for (key, kv) in held.kept.under(STANDS).await? {
        let stands: Stands = serde_json::from_slice(&kv.value)
            .map_err(|e| format!("{STANDS} holds what does not read: {e}"))?;
        if stands.waits != waits {
            continue;
        }
        let token = key.strip_prefix(STANDS).unwrap_or_default();
        let over = Over {
            phone: stands.phone,
            at: now,
        };
        ops.push(Op::Put(
            format!("{OVER}{token}"),
            serde_json::to_vec(&over).map_err(|e| e.to_string())?,
            Stays::For(OVER_FOR),
        ));
    }
    if ops.is_empty() {
        return Ok(());
    }
    held.kept.txn(&[], ops).await.map(|_| ())
}

/// What the app hands laye: a phone's token, or an activity's own with what it is of.
#[derive(Deserialize)]
pub struct Handed {
    pub token: String,
    #[serde(default)]
    pub waits: String,
    #[serde(default)]
    pub phone: String,
    #[serde(default)]
    pub gone: bool,
}

/// Whether a token is one as the app reads it off the system, in hex.
pub fn a_token(said: &str) -> bool {
    (32..=512).contains(&said.len())
        && said
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

/// Keeps what the app handed for `person`.
pub async fn keep(
    held: &Collections<'_, Etcd>,
    person: &str,
    handed: &Handed,
    now: u64,
) -> Result<(), String> {
    let token = handed.token.trim().to_ascii_lowercase();
    if !a_token(&token) {
        return Err("token is a token Apple gave, in hex".into());
    }
    let op = if handed.waits.is_empty() {
        let key = format!("{PHONES}{person}/{token}");
        if handed.gone {
            Op::Delete(key)
        } else {
            // 「[Opus 5.6] Until the app or Apple says the phone is gone.」
            Op::Put(key, b"{}".to_vec(), Stays::UntilTakenOut)
        }
    } else {
        let key = format!("{STANDS}{token}");
        if handed.gone {
            Op::Delete(key)
        } else {
            // "and it used to be the case" / "and now its not"
            //
            // 「[Fable 5.2] The app hands the token of an activity that stands each time it is」
            // 「[Fable 5.2] started again (ios-common WaitsTokens.begin). It stands since it was」
            // 「[Fable 5.2] first handed, not since then: on q, 2026-12-06, the one started at」
            // 「[Fable 5.2] 11:13 was handed again at 12:45, its seven hours were counted from」
            // 「[Fable 5.2] there, and Apple ended it at 19:13 with no next one standing.」
            let before = match held.kept.get(&key).await? {
                Some(kv) => serde_json::from_slice::<Stands>(&kv.value)
                    .ok()
                    .filter(|s| s.waits == handed.waits && s.since > 0),
                None => None,
            };
            let (shows, since) = before.map_or((String::new(), now), |s| (s.shows, s.since));
            let stands = Stands {
                person: person.into(),
                waits: handed.waits.clone(),
                phone: handed.phone.trim().to_ascii_lowercase(),
                shows,
                since,
            };
            Op::Put(
                key,
                serde_json::to_vec(&stands).map_err(|e| e.to_string())?,
                Stays::For(A_DAY),
            )
        }
    };
    held.kept.txn(&[], vec![op]).await.map(|_| ())
}

/// 「[Opus 5.5] What was said, as one line: its words, cut at `at_most` characters.」
// "anything affecting any session of mine, needs to be observable, denyable, delyablae, releasable"
// "Make sure that nothing you create is a black box."
//
// 「[Fable 5.2] What laye keeps of a person's phones, said to that person beside what waits」
// 「[Fable 5.2] on them: each phone laye starts their activity on, each activity laye takes」
// 「[Fable 5.2] to stand and since when, and each start laye made. On q, 2026-12-06, no start」
// 「[Fable 5.2] came when one was due and nothing said why: only laye reads these keys.」
// 「[Fable 5.2] A token reaches a phone, so each is said by its first eight only.」
pub async fn kept_for(
    held: &Collections<'_, Etcd>,
    person: &str,
) -> Result<serde_json::Value, String> {
    let short = |token: &str| token.chars().take(8).collect::<String>();
    let phones: Vec<String> = held
        .kept
        .under(&format!("{PHONES}{person}/"))
        .await?
        .into_iter()
        .map(|(key, _)| short(key.rsplit('/').next().unwrap_or_default()))
        .collect();
    let waits = waits_on(person);
    let stands: Vec<serde_json::Value> = held
        .kept
        .under(STANDS)
        .await?
        .into_iter()
        .filter_map(|(key, kv)| {
            let s: Stands = serde_json::from_slice(&kv.value).ok()?;
            (s.waits == waits).then(|| {
                serde_json::json!({
                    "activity": short(key.strip_prefix(STANDS).unwrap_or_default()),
                    "phone": short(&s.phone),
                    "since": s.since,
                    "renewed": s.since + RENEW,
                    "shows": s.shows,
                })
            })
        })
        .collect();
    let ours = format!("/{person}");
    let started: Vec<serde_json::Value> = held
        .kept
        .under(STARTED)
        .await?
        .into_iter()
        .filter_map(|(key, kv)| {
            let phone = key.strip_prefix(STARTED)?.strip_suffix(&ours)?;
            let at = String::from_utf8_lossy(&kv.value).parse::<u64>().ok()?;
            Some(serde_json::json!({ "phone": short(phone), "at": at }))
        })
        .collect();
    Ok(serde_json::json!({ "phones": phones, "stands": stands, "started": started }))
}

pub(crate) fn line(said: &str, at_most: usize) -> String {
    let said: String = said.split_whitespace().collect::<Vec<_>>().join(" ");
    let cut: String = said.chars().take(at_most).collect();
    if cut.chars().count() < said.chars().count() {
        format!("{cut}…")
    } else {
        cut
    }
}

/// 「[Opus 5.5] What goes out next of what waits on a person: the one due first. One that」
/// 「[Opus 5.5] is due at no time goes after every one that is.」
pub fn lead<'a>(waiting: &[&'a Collected]) -> Option<&'a Collected> {
    waiting
        .iter()
        .copied()
        .filter(|c| !c.waiting.is_empty())
        .min_by_key(|c| match c.goes_at() {
            0 => u64::MAX,
            due => due,
        })
}

/// "One activity, for you, holding everything that waits on you."
/// "and it should be A2UI native as well"
/// "its more important to me that laye actually gets it"
///
/// 「[Opus 5.5] What a person's one activity shows, as the A2UI v1.0 surface the island draws」
/// 「[Opus 5.5] (teranos/ios-common island/shared/Shown.swift), in @teranos/elements' catalog: a Pill」
/// 「[Opus 5.5] saying what goes out next, holding a Roll with an Approval for each collection that」
/// 「[Opus 5.5] waits, in the order they go out. Each Approval's options act on its collection, as A2UI's」
/// 「[Opus 5.5] action to /api/phones/action (`act_of`). The Live Activity's state is these messages.」
pub fn shown(waiting: &[&Collected]) -> Option<serde_json::Value> {
    let lead = lead(waiting);
    let mut after: Vec<&Collected> = waiting
        .iter()
        .copied()
        .filter(|c| !c.waiting.is_empty() && lead.is_some_and(|lead| c.named() != lead.named()))
        .collect();
    after.sort_by_key(|c| match c.goes_at() {
        0 => u64::MAX,
        due => due,
    });
    // 「[Fable 5.2] After what waits for a press: each release whose turn runs or ended, oldest first.」
    let mut turns: Vec<(&Collected, &Turning)> = waiting
        .iter()
        .flat_map(|c| c.turning.iter().map(move |t| (*c, t)))
        .collect();
    turns.sort_by_key(|(_, t)| crate::collected::secs(&t.since));
    // "i think ios-common island needs another configuration which is slots 2+3+4 combined, for display of just text"
    // "topleft should say laye though"
    if let Some(lead) = lead
        && let Some((said, asked)) = lead
            .waiting
            .iter()
            .find_map(|s| s.asked.as_ref().map(|a| (s, a)))
    {
        let all = waiting.iter().filter(|c| !c.waiting.is_empty()).count() + turns.len();
        return Some(question(lead, said, asked, all.saturating_sub(1)));
    }
    let title = match (lead, turns.first()) {
        (Some(lead), _) => line(&lead.waiting.first()?.says, 160),
        // "and i see the first sentence of the last message of an agent in the live activity as the last thing"
        //
        // 「[Fable 5.2] The sentence alone: who answered is on the line under it, and run 49109916348 drew」
        // 「[Fable 5.2] the sentence cut off behind the agent's name.」
        (None, Some((_, t))) if !t.ended.is_empty() && t.state == "TASK_STATE_COMPLETED" => {
            line(&first_sentence(&t.answered), 160)
        }
        (None, Some((c, t))) => line(&turn_title(c, t), 160),
        (None, None) => return None,
    };
    let due = match (lead, turns.first()) {
        (Some(lead), _) if lead.waiting.iter().all(|s| s.approval()) => 0,
        (Some(lead), _) => lead.goes_at(),
        // 「[Fable 5.2] An answer that leads counts down to when it goes by itself.」
        (None, Some((_, t))) if !t.ended.is_empty() => {
            crate::collected::secs(&t.ended) + STANDS_ANSWERED
        }
        _ => 0,
    };
    // 「[Opus 5.5] As many as fit in what Apple lets a Live Activity hold, and how many more.」
    let waits: Vec<&Collected> = lead.into_iter().chain(after).collect();
    let all = waits.len() + turns.len();
    let more = all.saturating_sub(ROLLED);
    let rolled = all.min(ROLLED);
    let mut components = vec![
        serde_json::json!({ "id": "root", "component": "Pill", "title": { "@path": "/title" }, "child": "roll" }),
        serde_json::json!({
            "id": "roll", "component": "Roll",
            "children": (0..rolled).map(|at| format!("c{at}")).collect::<Vec<_>>(),
        }),
    ];
    let items = waits
        .iter()
        .map(|c| (*c, None))
        .chain(turns.iter().map(|(c, t)| (*c, Some(*t))))
        .take(rolled);
    for (at, (c, turning)) in items.enumerate() {
        let id = format!("c{at}");
        let more = if at + 1 == rolled { more } else { 0 };
        components.push(match turning {
            None => approval(&id, c, more),
            Some(t) => turn(&id, c, t, more),
        });
    }
    let mut state = surface(&title, due, components);
    // "i see the island as a way to open the App and decide in the App via its own element"
    // 「[Opus 5.5] A question that stands opens the App at itself (ios-common WaitsAttributes, link): there」
    // 「[Opus 5.5] every option is drawn with its words, and the person's own words have a field.」
    if let Some((c, said)) = waits.iter().take(rolled).find_map(|c| {
        c.waiting
            .iter()
            .find(|s| s.asked.is_some())
            .map(|s| (*c, s))
    }) && let Some(fields) = state.as_object_mut()
    {
        fields.insert("link".into(), asked_link(&c.did, &said.id).into());
    }
    Some(state)
}

/// 「[Opus 5.5] Where in the App the question `id` of `did` opens: laye://asked/<did>/<id>.」
pub fn asked_link(did: &str, id: &str) -> String {
    format!("asked/{did}/{id}")
}

/// 「[Opus 5.5] The name of the App's press on a question (asked_surface), as `decided` is the island's.」
pub const ANSWERED_EVENT: &str = "answered";

// "well, a quizz or a multiple choice could be. A"
// "and A combines with 1,2,3,4 / depending n which choice / A1, A2, A3, A4 / or Ae , which is entry by user"
/// 「[Opus 5.5] The provenance line as it stands while the person answers: the session's line before the turn it」
/// 「[Opus 5.5] asks in, each question answered so far as pdk draws it (`A` and the number of each option taken, or」
/// 「[Opus 5.5] `e` for their own words), and `A` for the turn of the question being answered, apart.」
pub fn provenance(asked: &crate::collected::Asked) -> (String, String) {
    let answered: String = asked
        .questions
        .iter()
        .zip(&asked.answers)
        .map(|(q, said)| {
            let number = |words: &str| {
                q.options
                    .iter()
                    .position(|o| o.label == words)
                    .map(|at| (at + 1).to_string())
            };
            let chose = number(said)
                .or_else(|| {
                    q.multi_select
                        .then(|| said.split(", ").map(number).collect::<Option<String>>())
                        .flatten()
                })
                .unwrap_or_else(|| "e".into());
            format!("A{chose}")
        })
        .collect();
    (format!("{}{answered}", asked.line), "A".into())
}

// "but it would work in the App, which is where i want it to be"
// "the provenance line being accurate in it is important to me."
/// 「[Opus 5.5] The question `c` holds, as the App draws it: A2UI's basic catalog, drawn by」
/// 「[Opus 5.5] the App itself (app/web/asked.ts), as the artifact the person agreed draws it (laye App: a」
/// 「[Opus 5.5] question waits): what was said in the session before it asked, its provenance line, who asks and」
/// 「[Opus 5.5] which of how many, the question, its options each with their words, more than one to choose where」
/// 「[Opus 5.5] the question takes more, a field for the person's own words, send and deny.」
/// 「[Opus 5.5] None where `c` holds no question.」
pub fn asked_surface(c: &Collected) -> Option<serde_json::Value> {
    let said = c.waiting.iter().find(|s| s.asked.is_some())?;
    let asked = said.asked.as_ref()?;
    let q = asked.question()?;
    let to = goes_to(c);
    let (at, of) = (asked.answers.len() + 1, asked.questions.len());
    let context = |option: &str| {
        serde_json::json!({
            "to": c.did, "collection": c.id, "id": said.id, "option": option,
            "picked": { "@path": "/picked" }, "own": { "@path": "/own" },
        })
    };
    let options: Vec<serde_json::Value> = q
        .options
        .iter()
        .map(|o| {
            let label = if o.description.trim().is_empty() {
                o.label.clone()
            } else {
                format!("{} — {}", o.label, o.description)
            };
            serde_json::json!({ "label": label, "value": o.label })
        })
        .collect();
    let (was, now) = provenance(asked);
    let mut root = vec!["line", "asking"];
    let mut components = vec![];
    if !asked.said.is_empty() {
        root.insert(0, "transcript");
        let mut lines = vec![];
        for (at, spoken) in asked.said.iter().enumerate() {
            let (who, says) = (format!("who{at}"), format!("says{at}"));
            // 「[Opus 5.5] The agent is said by the name its session holds at laye, as the person knows it.」
            let by = if spoken.who == "agent" {
                to.as_str()
            } else {
                spoken.who.as_str()
            };
            components.push(serde_json::json!({ "id": who, "component": "Text", "variant": "caption", "text": by }));
            components
                .push(serde_json::json!({ "id": says, "component": "Text", "text": spoken.says }));
            lines.push(who);
            lines.push(says);
        }
        components.push(
            serde_json::json!({ "id": "transcript", "component": "Column", "children": lines }),
        );
    }
    components.extend([
        serde_json::json!({ "id": "root", "component": "Column", "children": root }),
        serde_json::json!({ "id": "asking", "component": "Column", "children": ["head", "question", "options", "own", "presses"] }),
        serde_json::json!({ "id": "line", "component": "Row", "justify": "end", "children": ["line-was", "line-now"] }),
        serde_json::json!({ "id": "line-was", "component": "Text", "variant": "caption", "text": was }),
        serde_json::json!({ "id": "line-now", "component": "Text", "text": now }),
        serde_json::json!({ "id": "head", "component": "Text", "variant": "caption", "text": format!("{to} · {at}/{of}") }),
        serde_json::json!({ "id": "question", "component": "Text", "text": q.question }),
        serde_json::json!({ "id": "options", "component": "ChoicePicker",
          "variant": if q.multi_select { "multipleSelection" } else { "mutuallyExclusive" },
          "options": options, "value": { "@path": "/picked" } }),
        serde_json::json!({ "id": "own", "component": "TextField", "label": "your own words", "placeholder": "your own words", "value": { "@path": "/own" } }),
        serde_json::json!({ "id": "presses", "component": "Row", "children": ["send", "deny"] }),
        serde_json::json!({ "id": "send", "component": "Button", "child": "send-says",
          "action": { "event": { "name": ANSWERED_EVENT, "context": context(ANSWER) } } }),
        serde_json::json!({ "id": "send-says", "component": "Text", "text": "send" }),
        serde_json::json!({ "id": "deny", "component": "Button", "child": "deny-says",
          "action": { "event": { "name": ANSWERED_EVENT, "context": context(DENY) } } }),
        serde_json::json!({ "id": "deny-says", "component": "Text", "text": DENY }),
    ]);
    Some(serde_json::json!({ "a2ui": [{
        "version": "1.0",
        "createSurface": {
            "surfaceId": format!("laye/asked/{}", said.id),
            "catalogId": "https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json",
            "dataModel": { "picked": [], "own": "" },
            "components": components,
        },
    }] }))
}

/// 「[Fable 5.2] The first sentence of what an agent answered: its first line, to where a sentence ends.」
pub(crate) fn first_sentence(answered: &str) -> String {
    let first = answered.trim().lines().next().unwrap_or_default();
    [". ", "! ", "? "]
        .iter()
        .filter_map(|end| first.split_once(end).map(|(sentence, _)| (sentence, end)))
        .min_by_key(|(sentence, _)| sentence.len())
        .map_or_else(
            || first.to_string(),
            |(sentence, end)| format!("{sentence}{}", end.trim()),
        )
}

/// 「[Fable 5.2] A release in one line: while its turn runs, what was released; once it ended, the」
/// 「[Fable 5.2] first sentence of what the agent answered.」
fn turn_title(c: &Collected, t: &Turning) -> String {
    let to = goes_to(c);
    if t.ended.is_empty() {
        format!("{to}: {}", t.says)
    } else if t.state == "TASK_STATE_COMPLETED" {
        format!("{to}: {}", first_sentence(&t.answered))
    } else {
        format!("{to}: its turn failed")
    }
}

// "the turn that follows from releasing, the live activity needs to remain on screen until that turn has actually ended, that is the true end, not me releasing but the full end of it"
// "and i see the first sentence of the last message of an agent in the live activity as the last thing"
// "and that is the thing to dismiss or be dismissed automatically after 25 minutes"
fn turn(id: &str, c: &Collected, t: &Turning, more: usize) -> serde_json::Value {
    let to = goes_to(c);
    let at = |stamped: &str| stamped.get(11..16).unwrap_or_default().to_string();
    let mut lines = if t.ended.is_empty() {
        vec![format!(
            "released to {to} · its turn runs since {} UTC",
            at(&t.since)
        )]
    } else {
        let goes = crate::collected::stamp(crate::collected::secs(&t.ended) + STANDS_ANSWERED);
        let mut lines = vec![format!(
            "{to} answered {} UTC · goes by itself {} UTC",
            at(&t.ended),
            at(&goes)
        )];
        if t.state != "TASK_STATE_COMPLETED" && !t.answered.is_empty() {
            lines.push(line(&first_sentence(&t.answered), 90));
        }
        lines
    };
    // "im seeing the room wake one"
    // "and i cant get rid of it"
    let options = serde_json::json!([
        { "label": DISMISS, "means": "yes", "steps": [{ "says": "dismissed" }] },
    ]);
    if more > 0 {
        lines.push(format!("and {more} more waiting"));
    }
    serde_json::json!({
        "id": id, "component": "Approval", "title": line(&turn_title(c, t), 90), "says": lines.join("\n"),
        "options": options,
        "value": { "@path": format!("/{id}") },
        "action": { "event": { "name": "decided", "context": {
            "to": c.did, "collection": c.id, "stands": { "@path": format!("/{id}") },
        } } },
    })
}

/// 「[Opus 5.5] How many collections the Roll holds: Apple lets a Live Activity's state be 4 KB.」
pub const ROLLED: usize = 4;

/// 「[Opus 5.5] The catalog the island and the web draw a surface of what waits in.」
pub const CATALOG: &str = "https://github.com/teranos/elements/blob/main/catalog/v1/catalog.json";

/// 「[Opus 5.5] The Live Activity's state: one createSurface holding everything, as each push says all of it.」
fn surface(title: &str, due: u64, components: Vec<serde_json::Value>) -> serde_json::Value {
    serde_json::json!({ "a2ui": [{
        "version": "1.0",
        "createSurface": {
            "surfaceId": "laye/waits", "catalogId": CATALOG,
            "metadata": { "due": due },
            "dataModel": { "title": title },
            "components": components,
        },
    }] })
}

/// 「[Opus 5.5] What an activity shows as it ends: what became of it, and nothing to press.」
pub fn ended(says: &str) -> serde_json::Value {
    surface(
        says,
        0,
        vec![
            serde_json::json!({ "id": "root", "component": "Pill", "title": { "@path": "/title" }, "child": "roll" }),
            serde_json::json!({ "id": "roll", "component": "Roll", "children": [] }),
        ],
    )
}

/// 「[Fable 5.2] Who a collection goes to: the agent's name, and the node that runs it where the node said its name.」
fn goes_to(c: &Collected) -> String {
    if c.node_name.is_empty() {
        c.to.clone()
    } else {
        format!("{} on {}", c.to, c.node_name)
    }
}

/// 「[Fable 5.2] Who said it, by name. A key is never shown: where laye holds no name for who said it,」
/// 「[Fable 5.2] the line says so.」
fn said_by(c: &Collected) -> String {
    let from = c
        .waiting
        .first()
        .map_or(c.from.as_str(), |s| s.from.as_str());
    if from.is_empty() || from.starts_with("did:") {
        "a sender with no name".to_string()
    } else {
        from.to_string()
    }
}

// "even if we dedicate just one line to it, we would have all of this."
/// 「[Fable 5.2] One line of a collection: who it goes to, which node that agent is on, who said it, and」
/// 「[Fable 5.2] when it goes out by itself.」
fn whose_line(c: &Collected) -> String {
    let by_itself = match (c.due.get(11..16), c.waiting.iter().all(|s| s.approval())) {
        (Some(at), false) if !c.missed().is_empty() => {
            format!("overdue since {} {at} UTC", c.due.get(5..10).unwrap_or_default())
        }
        (Some(at), false) => format!("by itself {at} UTC"),
        _ => "not by itself".to_string(),
    };
    format!("to {} · from {} · {by_itself}", goes_to(c), said_by(c))
}

/// 「[Opus 5.5] One collection as an Approval: what it says first as its title, the rest a line each, and」
/// 「[Opus 5.5] its options.」
fn approval(id: &str, c: &Collected, more: usize) -> serde_json::Value {
    // 「[Opus 5.5] A question after the one that leads is its words, a line on the island.」
    if let Some(asked) = c.waiting.iter().find_map(|s| s.asked.as_ref()) {
        let words = asked
            .question()
            .map(|q| q.question.as_str())
            .unwrap_or_default();
        return serde_json::json!({ "id": id, "component": "Approval", "title": line(words, 90), "options": [] });
    }
    let mut said = c.waiting.iter().map(|s| line(&s.says, 90));
    // 「[Fable 5.2] The island draws one after the lead as its title alone: the title says who it goes to.」
    let title = line(
        &format!("{}: {}", goes_to(c), said.next().unwrap_or_default()),
        90,
    );
    let rest: Vec<String> = said.collect();
    let rest: Vec<String> = if rest.len() <= 3 {
        rest
    } else {
        let n = rest.len() - 2;
        rest.into_iter()
            .take(2)
            .chain(std::iter::once(format!("and {n} more")))
            .collect()
    };
    let mut lines: Vec<String> = std::iter::once(whose_line(c)).chain(rest).collect();
    if more > 0 {
        lines.push(format!("and {more} more waiting"));
    }
    // "I dont want to see fake data"
    // "i dont want to see one single edge case that i will not walk"
    // "i want to see that i confirmed releasing something"
    //
    // 「[Fable 5.2] The island says an option's first step once its press is done (ios-common, Shown.swift).」
    let to = goes_to(c);
    let done = |says: String| serde_json::json!([{ "says": says }]);
    // "the turn that follows from releasing, the live activity needs to remain on screen until that turn has actually ended, that is the true end, not me releasing but the full end of it"
    //
    // 「[Fable 5.2] A release settles as "stands": the island leaves its activity standing after the」
    // 「[Fable 5.2] press (ios-common, WaitsPress.swift), and laye says what stands next.」
    let stands = |says: String| serde_json::json!([{ "says": says, "settles": "stands" }]);
    let options = if c.waiting.iter().all(|s| s.approval()) {
        serde_json::json!([
            { "label": APPROVE, "means": "yes", "steps": stands(format!("approved for {to}")) },
            { "label": DENY, "means": "no", "steps": done(format!("denied for {to}")) },
        ])
    } else {
        serde_json::json!([
            { "label": SEND_NOW, "means": "yes", "steps": stands(format!("released to {to}")) },
            { "label": DELAY, "mark": "later", "steps": done(format!("put later for {to}")) },
            { "label": CANCEL, "means": "no", "steps": done(format!("cancelled, nothing goes to {to}")) },
        ])
    };
    serde_json::json!({
        "id": id, "component": "Approval", "title": title, "says": lines.join("\n"),
        "options": options,
        "value": { "@path": format!("/{id}") },
        "action": { "event": { "name": "decided", "context": {
            "to": c.did, "collection": c.id, "stands": { "@path": format!("/{id}") },
        } } },
    })
}

// "the next time i will be randomly facing a multiple choice question in a terminal screen in tmux on my laptop, while i am somewhere else"
// "it arrives to me on my phone / via laye / as a live activity / and i answer from my phone"
// "it's useless, there is no need for a button to open if tapping the activity itself would open the laye App page"
// "ok, this one is _locked in_ as another possible configuration of the island."
/// 「[Opus 5.5] A session's question as it stands on the island, as https://claude.ai/artifact/99JgqcjhWHfVd7CfVnH8t2」
/// 「[Opus 5.5] draws it: the question, just text; laye in 1b; when it was asked and how many more wait in 1c.」
/// 「[Opus 5.5] Nothing to press: a tap opens the App at it (asked_link), where it is answered.」
fn question(
    c: &Collected,
    said: &crate::collected::Said,
    asked: &crate::collected::Asked,
    more: usize,
) -> serde_json::Value {
    let words = asked
        .question()
        .map(|q| q.question.as_str())
        .unwrap_or_default();
    // "Amsterdam time yes, where the phone is"
    // 「[Opus 5.5] When it was asked is drawn where the phone is: {at}, of the moment said in at.」
    let at = crate::collected::secs(&said.at);
    let mut side: Vec<String> = (at > 0)
        .then(|| "asked {at}".to_string())
        .into_iter()
        .collect();
    if more > 0 {
        side.push(format!("{more} more waiting"));
    }
    // "i have it, but it's missing the approve or deny buttons in the 4 slots"
    // "the cller decides what does go into those 4 buttons"
    //
    // 「[Fable 5.2] The question's own answers, where one is chosen and they fit the 4: as the notification service's」
    // 「[Fable 5.2] island has them (rns.rs). A press is that answer. Where they do not fit it stays its words alone.」
    let own = asked
        .question()
        .filter(|q| !q.multi_select && q.options.len() <= OPTIONS_AT_MOST);
    // 「[Fable 5.2] A press settles as "stands", as a release does: the activity is laye's to feed what is next or to end.」
    let options: Vec<serde_json::Value> = own
        .map(|q| {
            q.options
                .iter()
                .map(|o| {
                    let says = format!("answered {}", o.label);
                    serde_json::json!({ "label": o.label, "steps": [{ "says": says, "settles": "stands" }] })
                })
                .collect()
        })
        .unwrap_or_default();
    let mut c0 = serde_json::json!({ "id": "c0", "component": "Approval", "title": words, "options": options });
    if own.is_some()
        && let Some(fields) = c0.as_object_mut()
    {
        fields.insert("value".into(), serde_json::json!({ "@path": "/c0" }));
        fields.insert(
            "action".into(),
            serde_json::json!({ "event": { "name": "decided", "context": {
                "to": c.did, "collection": c.id, "asked": said.id, "stands": { "@path": "/c0" },
            } } }),
        );
    }
    let mut state = surface(
        words,
        0,
        vec![
            serde_json::json!({ "id": "root", "component": "Pill", "title": { "@path": "/title" }, "child": "roll" }),
            serde_json::json!({ "id": "roll", "component": "Roll", "children": ["c0"] }),
            c0,
        ],
    );
    if let Some(fields) = state.as_object_mut() {
        fields.insert("link".into(), asked_link(&c.did, &said.id).into());
        fields.insert("head".into(), serde_json::json!(["laye"]));
        fields.insert("side".into(), side.into());
        if at > 0 {
            fields.insert("at".into(), at.into());
        }
    }
    state
}

/// 「[Opus 5.5] The options laye says, and the act each is on the collection (lib.rs, act_on).」
/// 「[Opus 5.6] The island's slot 4 is 4a, 4b, 4c and 4d.」
pub const OPTIONS_AT_MOST: usize = 4;
pub const CHOOSE: &str = "this one";
/// 「[Opus 5.5] The App's send on a question: what was picked, or the person's own words.」
pub const ANSWER: &str = "answer";
pub const NEXT: &str = "next";
pub const SEND_NOW: &str = "send now";
pub const DELAY: &str = "delay";
pub const CANCEL: &str = "cancel";
pub const APPROVE: &str = "approve";
pub const DENY: &str = "deny";
pub const DISMISS: &str = "dismiss";

/// 「[Opus 5.5] The act an option laye said is, or none for one it did not say.」
pub fn act_of(option: &str) -> Option<&'static str> {
    match option {
        SEND_NOW | APPROVE => Some("release"),
        DELAY => Some("later"),
        CANCEL | DENY => Some("cancel"),
        DISMISS => Some("dismiss"),
        CHOOSE => Some("choose"),
        NEXT => Some("next"),
        _ => None,
    }
}

/// 「[Opus 5.6] Whether a press that is `act` takes the activity off the phone: every option that does not」
/// 「[Opus 5.6] settle as "stands" does (ios-common, Shown.swift).」
pub fn leaves(act: &str) -> bool {
    matches!(act, "later" | "cancel" | "dismiss")
}

/// 「[Opus 5.5] What a press sent, read: the surface it was on, the act its option is, and what」
/// 「[Opus 5.5] act_on is asked, {"to", "collection"}. Why it is none, with the surface where it names one.」
pub fn action(body: &[u8]) -> Result<(String, &'static str, serde_json::Value), (String, String)> {
    let said: serde_json::Value = serde_json::from_slice(body).map_err(|e| {
        (
            String::new(),
            format!("a press is A2UI's action message: {e}"),
        )
    })?;
    let text = |at: &str| said.pointer(at).and_then(|v| v.as_str());
    let surface = text("/action/surfaceId").unwrap_or_default().to_string();
    if text("/version") != Some("1.0") || !said.get("action").is_some_and(|a| a.is_object()) {
        return Err((surface, "a press is A2UI 1.0's action message".into()));
    }
    // 「[Opus 5.5] A press in the App on a question (asked_surface): what was picked or typed is the answer.」
    if text("/action/name") == Some(ANSWERED_EVENT) {
        return answered_in_app(&said, surface);
    }
    let option = text("/action/context/stands/option").unwrap_or_default();
    // 「[Fable 5.2] A press on a question the island drew with its own answers: what was pressed is the answer,」
    // 「[Fable 5.2] and laye takes only one the question offers (collected, chosen).」
    let answers = text("/action/context/asked").is_some();
    let act = if answers {
        "choose"
    } else if let Some(act) = act_of(option) {
        act
    } else {
        return Err((surface, format!("{option:?} is no option laye said")));
    };
    let (Some(to), Some(collection)) = (
        text("/action/context/to"),
        text("/action/context/collection"),
    ) else {
        return Err((
            surface,
            "a press names the collection it acts on: to and collection".into(),
        ));
    };
    // 「[Opus 5.5] A press on a question carries the option it was drawn with: only that is chosen.」
    let mut asked = serde_json::json!({ "to": to, "collection": collection });
    if act == "choose"
        && let Some(choice) = if answers {
            Some(option).filter(|pressed| !pressed.is_empty())
        } else {
            text("/action/context/choice")
        }
        && let Some(fields) = asked.as_object_mut()
    {
        fields.insert("says".into(), choice.into());
    }
    Ok((surface, act, asked))
}

/// 「[Opus 5.5] The App's press on a question, read: deny is cancel; send is the person's own words where」
/// 「[Opus 5.5] they wrote any (edit), else what they picked (choose), the options said with ", " between.」
fn answered_in_app(
    said: &serde_json::Value,
    surface: String,
) -> Result<(String, &'static str, serde_json::Value), (String, String)> {
    let context = said
        .pointer("/action/context")
        .unwrap_or(&serde_json::Value::Null);
    let field = |name: &str| context.get(name);
    let (Some(to), Some(collection), Some(id)) = (
        field("to").and_then(|v| v.as_str()),
        field("collection").and_then(|v| v.as_str()),
        field("id").and_then(|v| v.as_str()),
    ) else {
        return Err((
            surface,
            "a press on a question names it: to, collection and id".into(),
        ));
    };
    let mut asked = serde_json::json!({ "to": to, "collection": collection, "id": id });
    let act = match field("option").and_then(|v| v.as_str()).unwrap_or_default() {
        DENY => "cancel",
        ANSWER => {
            let own = field("own")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .trim();
            let picked: Vec<&str> = field("picked")
                .and_then(|v| v.as_array())
                .map(|p| p.iter().filter_map(|v| v.as_str()).collect())
                .unwrap_or_default();
            if !own.is_empty() {
                if let Some(fields) = asked.as_object_mut() {
                    fields.insert("says".into(), own.into());
                }
                "edit"
            } else if !picked.is_empty() {
                if let Some(fields) = asked.as_object_mut() {
                    fields.insert("says".into(), picked.join(", ").into());
                }
                "choose"
            } else {
                return Err((
                    surface,
                    "nothing was picked and nothing written: pick an option, or write your own"
                        .into(),
                ));
            }
        }
        other => {
            return Err((
                surface,
                format!("{other:?} is no press on a question laye said"),
            ));
        }
    };
    Ok((surface, act, asked))
}

/// "yes, i want the live activity, its the point, an agent could know this"
///
/// 「[Opus 5.5] What laye keeps of a person's activity in etcd is what it needs to move」
/// 「[Opus 5.5] and end it, and it goes when the activity ends. What laye did to the」
/// 「[Opus 5.5] activity is told to the node Provenance runs on, a row for each say it」
/// 「[Opus 5.5] shows, its Task the subject and who said it beside, so an agent that」
/// 「[Opus 5.5] asks after its says finds them.」
pub const TOLD: &str = "laye:island";

/// 「[Opus 5.5] The rows of `event` ("start", "update" or "end") done to the activity of」
/// 「[Opus 5.5] `person` at `now`, showing `waiting`: one a say, by its Task, with who」
/// 「[Opus 5.5] said it to whom and whether it goes out next. An activity that ends」
/// 「[Opus 5.5] shows nothing: its one row is named by whose it was.」
pub fn told(event: &str, person: &str, waiting: &[&Collected], now: u64) -> Vec<serde_json::Value> {
    let at = crate::collected::stamp(now);
    let row = |subject: &str, from: &str, to: &str, next: bool| {
        serde_json::json!({
            "subjects": [subject],
            "predicates": [TOLD],
            "contexts": [waits_on(person)],
            "source": "laye",
            "attributes": {
                "event": event,
                "person": person,
                "from": from,
                "to": to,
                "next": next,
                "at": at,
            },
        })
    };
    let next = lead(waiting).map(Collected::named);
    let rows: Vec<serde_json::Value> = waiting
        .iter()
        .flat_map(|c| {
            let is_next = next.as_deref() == Some(c.named().as_str());
            c.waiting
                .iter()
                .filter(|s| !s.task.is_empty())
                .map(move |s| row(&s.task, &s.from, &c.to, is_next))
        })
        .collect();
    if rows.is_empty() {
        return vec![row(&waits_on(person), "", "", false)];
    }
    rows
}

/// 「[Opus 5.5] Held while what waits is made what stands (show).」
static SHOWING: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// A mark of what one shows, so it is said again only when it changed.
pub fn mark(shown: &serde_json::Value) -> String {
    let sum = Sha256::digest(shown.to_string().as_bytes());
    sum.iter().take(8).map(|b| format!("{b:02x}")).collect()
}

/// Makes what stands on each phone what waits at laye now: started where it
/// does not stand, moved where it changed, ended where nothing waits.
/// Every failure is said.
/// "they are all me."
///
/// Whose phones what waits stands on: every root's, as a ROOT sees whatever
/// waits (lib.rs, theirs), and the person it waits on.
pub fn people_shown(roots: &[String], person: Option<String>) -> Vec<String> {
    let mut people = roots.to_vec();
    if let Some(person) = person
        && !people.contains(&person)
    {
        people.push(person);
    }
    people
}

/// 「[Fable 5.2] A person by their one id, the routes that reached them, and what waits on them.」
pub type WaitsOn<'c> = (String, Vec<String>, Vec<&'c Collected>);

// "laye decides who a person is, by one id"
// 「[Opus 5.5] Everything that waits on each person, by their one id, and the routes that」
// 「[Opus 5.5] reached it: a phone kept before phones were kept by the one id is under one.」
//
/// 「[Fable 5.2] Beside it, each thing etcd did not answer.」
pub async fn waits_on_whom<'c>(
    held: &Collections<'_, Etcd>,
    all: &'c [Collected],
    roots: &[String],
) -> (Vec<WaitsOn<'c>>, Vec<String>) {
    let mut failed = Vec::new();
    let mut on: Vec<WaitsOn<'c>> = Vec::new();
    // "regardless of policy, we are being terribly inefficient"
    // 「[Fable 5.2] Within one showing an agent's person and a route's human are each asked of etcd」
    // 「[Fable 5.2] once: asked for every thing that waits, the same few routes were 77 of the 179」
    // 「[Fable 5.2] reads laye-front made of q's etcd in 40 s with nobody at work (2026-12-24). What」
    // 「[Fable 5.2] etcd did not answer is not remembered, and is asked again.」
    let mut persons: BTreeMap<&str, String> = BTreeMap::new();
    let mut humans: BTreeMap<String, String> = BTreeMap::new();
    for c in all
        .iter()
        .filter(|c| !c.waiting.is_empty() || !c.turning.is_empty())
    {
        let person = match persons.get(c.did.as_str()) {
            Some(person) => Some(person.clone()),
            None => {
                let person = held.person_of_agent(&c.did).await.ok();
                if let Some(person) = &person {
                    persons.insert(c.did.as_str(), person.clone());
                }
                person
            }
        };
        for route in people_shown(roots, person) {
            let person = match humans.get(&route) {
                Some(id) => id.clone(),
                None => match people::human(held.kept, &route).await {
                    Ok(id) => {
                        humans.insert(route.clone(), id.clone());
                        id
                    }
                    Err(why) => {
                        failed.push(why);
                        route.clone()
                    }
                },
            };
            match on.iter_mut().find(|(p, _, _)| *p == person) {
                Some((_, routes, waiting)) => {
                    if !routes.contains(&route) {
                        routes.push(route);
                    }
                    if !waiting.iter().any(|w| std::ptr::eq(*w, c)) {
                        waiting.push(c);
                    }
                }
                None => on.push((person, vec![route], vec![c])),
            }
        }
    }
    (on, failed)
}

/// `roots` are laye's root identities: a ROOT sees whatever waits, in ag as
/// here (lib.rs, theirs), so what waits stands on every root's phone too.
///
/// 「[Opus 5.5] Beside every failure, the row of each thing done to an activity (told).」
pub async fn show(
    held: &Collections<'_, Etcd>,
    apns: &Apns,
    roots: &[String],
    through_rns: bool,
    now: u64,
) -> (Vec<String>, Vec<serde_json::Value>) {
    // 「[Opus 5.5] One showing at a time: a question is shown as it is asked and pressed, beside」
    // 「[Opus 5.5] the tick, and two at once would each start what the other did not see started.」
    let _one = SHOWING.lock().await;
    let mut failed = Vec::new();
    let mut done = Vec::new();
    let mut all = match held.all().await {
        Ok(all) => all,
        Err(why) => return (vec![why], done),
    };
    // "and that is the thing to dismiss or be dismissed automatically after 25 minutes"
    for c in &mut all {
        c.without_gone(now);
    }
    // "Agent to agent messages get their own contract in remote notification service."
    if through_rns {
        crate::speaks::without_what_agents_say(held, &mut all, now).await;
    }
    let stands: Vec<(String, Stands)> = match held.kept.under(STANDS).await {
        Ok(kvs) => kvs
            .into_iter()
            .filter_map(|(key, kv)| {
                let token = key.strip_prefix(STANDS)?.to_string();
                Some((token, serde_json::from_slice(&kv.value).ok()?))
            })
            .collect(),
        Err(why) => return (vec![why], done),
    };

    let mut over: BTreeMap<String, Over> = BTreeMap::new();
    match held.kept.under(OVER).await {
        Ok(kvs) => {
            for (key, kv) in kvs {
                let token = key.strip_prefix(OVER).unwrap_or_default().to_string();
                match serde_json::from_slice::<Over>(&kv.value) {
                    Ok(o) if now.saturating_sub(o.at) < OVER_FOR => {
                        over.insert(token, o);
                    }
                    Ok(_) => {
                        if let Err(why) = held.kept.txn(&[], vec![Op::Delete(key)]).await {
                            failed.push(why);
                        }
                    }
                    Err(e) => failed.push(format!("{key} does not read: {e}")),
                }
            }
        }
        Err(why) => return (vec![why], done),
    }

    let (on, mut not_asked) = waits_on_whom(held, &all, roots).await;
    failed.append(&mut not_asked);

    // 「[Opus 5.5] Started on each of a person's phones where something waits on them and」
    // 「[Opus 5.5] their one activity does not stand.」
    for (person, routes, waiting) in &on {
        let Some(state) = shown(waiting) else {
            continue;
        };
        let mut phones = Vec::new();
        for under in std::iter::once(person).chain(routes.iter().filter(|r| *r != person)) {
            match held.kept.under(&format!("{PHONES}{under}/")).await {
                Ok(kvs) => {
                    for (key, kv) in kvs {
                        let token = key.rsplit('/').next().unwrap_or_default();
                        let seen = phones
                            .iter()
                            .any(|(k, _): &(String, _)| k.rsplit('/').next() == Some(token));
                        if !seen {
                            phones.push((key, kv));
                        }
                    }
                }
                Err(why) => failed.push(why),
            }
        }
        let waits = waits_on(person);
        for (key, _) in phones {
            let Some(phone) = key.rsplit('/').next().map(str::to_string) else {
                continue;
            };
            if stands.iter().any(|(token, s)| {
                s.waits == waits
                    && s.phone == phone
                    && !over.contains_key(token)
                    && !renewed(s.since, now)
            }) {
                continue;
            }
            // 「[Opus 5.5] Started once, until the app hands back the activity's own token,」
            // 「[Opus 5.5] or until that start went unanswered for ANSWERED.」
            let started = format!("{STARTED}{phone}/{person}");
            if let Ok(Some(kv)) = held.kept.get(&started).await
                && let Ok(at) = String::from_utf8_lossy(&kv.value).parse::<u64>()
                && awaited(at, &phone, &over, now)
            {
                continue;
            }
            // 「[Opus 5.5] The alert says what goes out next, and what the first collection says after it.」
            let created = state.pointer("/a2ui/0/createSurface");
            let text = |field: &str| {
                let at = match field {
                    "title" => "/dataModel/title",
                    _ => "/components/2/says",
                };
                created
                    .and_then(|c| c.pointer(at))
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_string()
            };
            let said = Said {
                token: phone.clone(),
                event: "start",
                state: state.clone(),
                attributes: Some((
                    TYPE,
                    serde_json::json!({ "waits": waits, "kind": "collected", "title": "" }),
                )),
                alert: Some((text("title"), text("says"))),
                stale: 0,
                dismissal: 0,
            };
            match apns.say(&said).await {
                Ok(_) => {
                    if let Err(why) = held
                        .kept
                        .txn(&[], vec![Op::Put(started, now.to_string().into_bytes(), Stays::For(ANSWERED))])
                        .await
                    {
                        failed.push(why);
                    }
                    eprintln!("laye-front: what waits on {person} stands on a phone of theirs");
                    done.extend(told("start", person, waiting, now));
                }
                Err(Ok(refused)) if refused.gone() => {
                    if let Err(why) = held.kept.txn(&[], vec![Op::Delete(key)]).await {
                        failed.push(why);
                    }
                }
                Err(Ok(refused)) => {
                    failed.push(format!("starting what waits on {person}: {refused}"))
                }
                Err(Err(why)) => failed.push(format!("starting what waits on {person}: {why}")),
            }
        }
    }

    // 「[Opus 5.5] Moved where it changed, ended where nothing waits on its person. One」
    // 「[Opus 5.5] that stands for a single collection, as laye started them before, ends.」
    let all_stands: Vec<(String, u64, String)> = stands
        .iter()
        .map(|(_, s)| (s.waits.clone(), s.since, s.phone.clone()))
        .collect();
    for (token, mut stands) in stands {
        // 「[Opus 5.5] The next one stands on the same phone: this one is followed, and ends now.」
        let followed = renewed(stands.since, now)
            && all_stands.iter().any(|(waits, since, phone)| {
                *waits == stands.waits && *phone == stands.phone && *since > stands.since
            });
        // 「[Opus 5.6] Pressed off: it ends wherever it still stands, and is moved no more.」
        let off = over.contains_key(&token);
        let now_shown = (!followed && !off)
            .then_some(())
            .and_then(|()| stands.waits.strip_prefix(ON))
            .and_then(|person| {
                on.iter()
                    .find(|(p, routes, _)| p == person || routes.iter().any(|r| r == person))
                    .and_then(|(_, _, waiting)| shown(waiting))
            });
        let (event, state, stale, dismissal) = match now_shown {
            Some(state) => {
                if mark(&state) == stands.shows {
                    continue;
                }
                ("update", state, 0, 0)
            }
            None => (
                "end",
                ended("nothing waits"),
                0,
                if followed || off { now } else { now + 60 },
            ),
        };
        let said = Said {
            token: token.clone(),
            event,
            state: state.clone(),
            attributes: None,
            alert: None,
            stale,
            dismissal,
        };
        let key = format!("{STANDS}{token}");
        let person = stands
            .waits
            .strip_prefix(ON)
            .unwrap_or(&stands.waits)
            .to_string();
        match apns.say(&said).await {
            Ok(_) if event == "end" => {
                done.extend(told("end", &person, &[], now));
                if let Err(why) = held.kept.txn(&[], vec![Op::Delete(key)]).await {
                    failed.push(why);
                }
            }
            Ok(_) => {
                eprintln!("laye-front: what waits on {person} moved on a phone of theirs");
                let waiting: &[&Collected] = on
                    .iter()
                    .find(|(p, routes, _)| *p == person || routes.contains(&person))
                    .map_or(&[], |(_, _, waiting)| waiting.as_slice());
                done.extend(told("update", &person, waiting, now));
                stands.shows = mark(&state);
                match serde_json::to_vec(&stands) {
                    Ok(v) => {
                        if let Err(why) = held.kept.txn(&[], vec![Op::Put(key, v, Stays::For(A_DAY))]).await {
                            failed.push(why);
                        }
                    }
                    Err(e) => failed.push(e.to_string()),
                }
            }
            Err(Ok(refused)) if refused.gone() => {
                if let Err(why) = held.kept.txn(&[], vec![Op::Delete(key)]).await {
                    failed.push(why);
                }
            }
            Err(Ok(refused)) => {
                failed.push(format!("saying {event} to {}: {refused}", stands.waits))
            }
            Err(Err(why)) => failed.push(format!("saying {event} to {}: {why}", stands.waits)),
        }
    }
    (failed, done)
}

#[cfg(test)]
#[allow(clippy::indexing_slicing, clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::collected::Said as Spoken;

    fn waiting(id: &str, due: &str, says: &[&str]) -> Collected {
        Collected {
            id: id.into(),
            to: "Cumulus".into(),
            did: "did:key:zCumulus".into(),
            due: due.into(),
            waiting: says
                .iter()
                .map(|says| Spoken {
                    from: "Fuck".into(),
                    says: (*says).into(),
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        }
    }

    /// 「[Opus 5.5] The createSurface the state holds.」
    fn created(state: &serde_json::Value) -> &serde_json::Value {
        &state["a2ui"][0]["createSurface"]
    }

    pub(super) fn component<'a>(state: &'a serde_json::Value, id: &str) -> &'a serde_json::Value {
        created(state)["components"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["id"] == id)
            .unwrap()
    }

    fn labels(approval: &serde_json::Value) -> Vec<&str> {
        approval["options"]
            .as_array()
            .unwrap()
            .iter()
            .map(|o| o["label"].as_str().unwrap())
            .collect()
    }

    // "One activity, for you, holding everything that waits on you."
    // "and it should be A2UI native as well"
    #[test]
    fn everything_that_waits_on_a_person_is_one_surface() {
        let later = waiting("b", "2026-11-28T10:00:00Z", &["goes out later"]);
        let next = waiting("a", "2026-11-28T09:00:00Z", &["goes out next"]);
        let state = shown(&[&later, &next]).unwrap();
        assert_eq!(state["a2ui"][0]["version"], "1.0");
        assert_eq!(created(&state)["catalogId"], CATALOG);
        assert_eq!(created(&state)["dataModel"]["title"], "goes out next");
        assert_eq!(component(&state, "root")["component"], "Pill");
        assert_eq!(
            component(&state, "roll")["children"],
            serde_json::json!(["c0", "c1"])
        );
        assert_eq!(component(&state, "c0")["title"], "Cumulus: goes out next");
        assert_eq!(component(&state, "c1")["title"], "Cumulus: goes out later");
        assert_eq!(
            created(&state)["metadata"]["due"],
            secs_of("2026-11-28T09:00:00Z") as u64
        );
    }

    #[test]
    fn what_leads_is_what_is_said_and_who_is_one_line_under_it() {
        let one = waiting("a", "2026-11-28T09:00:00Z", &["Fuck here, about laye"]);
        let state = shown(&[&one]).unwrap();
        assert_eq!(
            created(&state)["dataModel"]["title"],
            "Fuck here, about laye"
        );
        assert_eq!(
            component(&state, "c0")["says"],
            "to Cumulus · from Fuck · by itself 09:00 UTC"
        );
    }

    #[test]
    fn each_collections_options_act_on_it() {
        let later = waiting("b", "2026-11-28T10:00:00Z", &["later"]);
        let next = waiting("a", "2026-11-28T09:00:00Z", &["next"]);
        let state = shown(&[&later, &next]).unwrap();
        let first = component(&state, "c0");
        assert_eq!(labels(first), [SEND_NOW, DELAY, CANCEL]);
        assert_eq!(first["options"][1]["mark"], "later");
        let context = &first["action"]["event"]["context"];
        assert_eq!(context["to"], "did:key:zCumulus");
        assert_eq!(context["collection"], "a");
        assert_eq!(context["stands"]["@path"], "/c0");
        assert_eq!(first["value"]["@path"], "/c0");
        assert_eq!(
            component(&state, "c1")["action"]["event"]["context"]["collection"],
            "b"
        );
    }

    // 「[Opus 5.5] A press is A2UI's action as the island makes it: the option it stands at is the act.」
    // 「[Opus 5.6] The phone takes the activity off for every option that does not settle as "stands", and laye」
    // 「[Opus 5.6] keeps it as off for the same ones: the two are one list.」
    #[test]
    fn laye_keeps_as_off_the_phone_what_the_phone_takes_off() {
        let said = waiting("a", "", &["next"]);
        let state = shown(&[&said]).unwrap();
        let mut options = component(&state, "c0")["options"]
            .as_array()
            .unwrap()
            .clone();
        let ended = Turning {
            ended: "2026-12-13T10:00:00Z".into(),
            ..Default::default()
        };
        let answered = turn("a", &said, &ended, 0);
        options.extend(answered["options"].as_array().unwrap().clone());
        assert_eq!(options.len(), 4);
        for option in &options {
            let label = option["label"].as_str().unwrap();
            let stands = option["steps"][0]["settles"] == "stands";
            assert_eq!(leaves(act_of(label).unwrap()), !stands, "{label}");
        }
    }

    #[test]
    fn a_press_on_a_phone_lets_the_next_activity_start_there() {
        let none = BTreeMap::new();
        assert!(awaited(100, "aa", &none, 200), "a start is awaited");
        let off = |phone: &str, at: u64| {
            BTreeMap::from([(
                "token".to_string(),
                Over {
                    phone: phone.into(),
                    at,
                },
            )])
        };
        assert!(!awaited(100, "aa", &off("aa", 150), 200), "pressed off since");
        assert!(awaited(160, "aa", &off("aa", 150), 200), "started after the press");
        assert!(awaited(100, "aa", &off("bb", 150), 200), "another phone's press");
    }

    #[test]
    fn a_press_is_read_as_the_act_its_option_is() {
        let pressed = |option: &str| {
            serde_json::json!({ "version": "1.0", "action": {
                "name": "decided", "surfaceId": "laye/waits", "sourceComponentId": "c0",
                "timestamp": "2026-11-28T09:00:00Z",
                "context": { "to": "did:key:zCumulus", "collection": "a", "stands": { "option": option, "says": option } },
            } })
            .to_string()
        };
        for (option, act) in [
            (SEND_NOW, "release"),
            (DELAY, "later"),
            (CANCEL, "cancel"),
            (APPROVE, "release"),
            (DENY, "cancel"),
        ] {
            let (surface, read, asked) = action(pressed(option).as_bytes()).unwrap();
            assert_eq!(surface, "laye/waits");
            assert_eq!(read, act, "{option}");
            assert_eq!(
                asked,
                serde_json::json!({ "to": "did:key:zCumulus", "collection": "a" })
            );
        }
        let (surface, why) = action(pressed("merge").as_bytes()).unwrap_err();
        assert_eq!(surface, "laye/waits");
        assert_eq!(why, "\"merge\" is no option laye said");
        assert!(action(b"{}").is_err());
    }

    fn secs_of(at: &str) -> f64 {
        crate::collected::secs(at) as f64
    }

    #[test]
    fn what_is_due_at_no_time_goes_after_what_is() {
        let never = waiting("b", "", &["quiet"]);
        let due = waiting("a", "2026-11-28T09:00:00Z", &["due"]);
        assert_eq!(lead(&[&never, &due]).unwrap().id, "a");
    }

    #[test]
    fn nothing_waiting_shows_nothing() {
        assert!(shown(&[]).is_none());
        assert!(shown(&[&waiting("a", "", &[])]).is_none());
    }

    #[test]
    fn what_a_refusal_lacked_is_approved_or_denied_on_the_island() {
        let mut c = waiting("a", "", &["reach"]);
        c.waiting[0].reach = Some(crate::collected::Reach {
            peer: "did:key:zK".into(),
            path: "lines:scene".into(),
            to: "TOKEN".into(),
        });
        let state = shown(&[&c]).unwrap();
        assert_eq!(labels(component(&state, "c0")), [APPROVE, DENY]);
        assert_eq!(created(&state)["metadata"]["due"], 0);
    }

    // "CAN WE PLEASE STOP EXPECTING AN AGENT TO REQUEST IT OWN PERMISSIONS AND ALSO BE PERFECT?"
    #[test]
    fn a_key_to_admit_is_approved_or_denied_on_the_island() {
        let mut c = waiting("a", "", &["admit"]);
        c.waiting[0].admit = Some(crate::collected::Admit {
            peer: "did:key:zK".into(),
            did: "did:key:zRamen".into(),
            label: "ramen".into(),
        });
        let state = shown(&[&c]).unwrap();
        assert_eq!(labels(component(&state, "c0")), [APPROVE, DENY]);
    }

    // 「[Opus 5.5] Apple lets a Live Activity's state be 4 KB: the most that is said fits.」
    #[test]
    fn the_most_that_is_said_fits_in_a_live_activity() {
        let long = "x".repeat(400);
        let many: Vec<Collected> = (0..9)
            .map(|at| {
                waiting(
                    &format!("{at:016x}"),
                    "2026-11-28T09:00:00Z",
                    &[&long, &long, &long, &long, &long, &long],
                )
            })
            .collect();
        let state = shown(&many.iter().collect::<Vec<_>>()).unwrap();
        assert!(
            state.to_string().len() < 4096,
            "{} bytes",
            state.to_string().len()
        );
        assert_eq!(
            component(&state, "roll")["children"]
                .as_array()
                .unwrap()
                .len(),
            ROLLED
        );
    }

    // "they are all me."
    #[test]
    fn what_waits_stands_on_every_roots_phone_and_its_persons() {
        let roots = vec!["github:1739143".to_string(), "google:1101".to_string()];
        assert_eq!(people_shown(&roots, Some("github:1739143".into())), roots);
        assert_eq!(
            people_shown(&roots, Some("a person a root invited".into())),
            ["github:1739143", "google:1101", "a person a root invited"]
        );
        assert_eq!(people_shown(&roots, None), roots);
    }

    #[test]
    fn past_three_lines_after_it_is_said_as_how_many_more() {
        let c = waiting("a", "2026-11-28T09:00:00Z", &["0", "1", "2", "3", "4", "5"]);
        let state = shown(&[&c]).unwrap();
        assert_eq!(component(&state, "c0")["title"], "Cumulus: 0");
        assert_eq!(
            component(&state, "c0")["says"],
            "to Cumulus · from Fuck · by itself 09:00 UTC\n1\n2\nand 3 more"
        );
        let four = waiting("a", "2026-11-28T09:00:00Z", &["0", "1", "2", "3"]);
        assert_eq!(
            component(&shown(&[&four]).unwrap(), "c0")["says"],
            "to Cumulus · from Fuck · by itself 09:00 UTC\n1\n2\n3"
        );
    }

    // "even if we dedicate just one line to it, we would have all of this."
    #[test]
    fn each_one_says_who_it_goes_to_on_which_node_from_whom_and_when() {
        let mut c = waiting("a", "2026-12-13T13:14:44Z", &["which machine are you on?"]);
        c.to = "Node Agent".into();
        c.node = true;
        c.node_name = "t.sbvh.nl".into();
        c.waiting[0].from = "did:key:z6MkjobfWJaAgN15skqAe74aCfFRo8xSFEAgoUjQPfH6vVUA".into();
        let state = shown(&[&c]).unwrap();
        assert_eq!(
            component(&state, "c0")["title"],
            "Node Agent on t.sbvh.nl: which machine are you on?"
        );
        assert_eq!(
            component(&state, "c0")["says"],
            "to Node Agent on t.sbvh.nl · from a sender with no name · by itself 13:14 UTC"
        );
        let mut quiet = waiting("b", "", &["merged"]);
        quiet.to = "Lamplighter".into();
        assert_eq!(
            component(&shown(&[&quiet]).unwrap(), "c0")["says"],
            "to Lamplighter · from Fuck · not by itself"
        );
    }

    #[test]
    fn what_changed_is_marked_otherwise() {
        let one = waiting("a", "", &["0"]);
        let two = waiting("a", "", &["0", "1"]);
        assert_ne!(
            mark(&shown(&[&one]).unwrap()),
            mark(&shown(&[&two]).unwrap())
        );
        assert_eq!(
            mark(&shown(&[&two]).unwrap()),
            mark(&shown(&[&two]).unwrap())
        );
    }

    // "if a collection is pending wake for multiple days, i expect the activity to be there the whole fucking time."
    #[test]
    fn the_next_activity_is_started_before_apples_eight_hours() {
        assert!(!renewed(1_000, 1_000 + RENEW - 1));
        assert!(renewed(1_000, 1_000 + RENEW));
        const { assert!(RENEW < 8 * 3600) };
    }

    // 「[Opus 5.5] A start the app never answered holds off the next for ANSWERED, not for」
    // 「[Opus 5.5] RENEW: on q it held off every start for 5.8 hours while nothing stood.」
    #[test]
    fn a_start_never_answered_is_made_again_within_the_hour() {
        let started = 1_796_006_518;
        assert!(!unanswered(started, started + ANSWERED - 1));
        assert!(unanswered(started, started + ANSWERED));
        assert!(unanswered(started, 1_796_027_405), "5.8 hours, as on q");
        const { assert!(ANSWERED < RENEW) };
    }

    // "yes, i want the live activity, its the point, an agent could know this"
    #[test]
    fn what_is_done_to_an_activity_is_told_of_each_say_it_shows() {
        let mut later = waiting("b", "2026-11-28T10:00:00Z", &["goes out later"]);
        later.waiting[0].task = "task-later".into();
        let mut next = waiting("a", "2026-11-28T09:00:00Z", &["goes out next", "with it"]);
        next.waiting[0].task = "task-next".into();
        next.waiting[1].task = "task-with".into();
        let rows = told("start", "github:1739143", &[&later, &next], 1_795_892_093);
        let of = |task: &str| {
            rows.iter()
                .find(|r| r["subjects"][0] == task)
                .unwrap()
                .clone()
        };
        assert_eq!(rows.len(), 3);
        let one = of("task-later");
        assert_eq!(one["predicates"][0], TOLD);
        assert_eq!(one["contexts"][0], "laye/waits-on/github:1739143");
        assert_eq!(one["attributes"]["event"], "start");
        assert_eq!(one["attributes"]["person"], "github:1739143");
        assert_eq!(one["attributes"]["from"], "Fuck");
        assert_eq!(one["attributes"]["to"], "Cumulus");
        assert_eq!(one["attributes"]["next"], false);
        assert_eq!(one["attributes"]["at"], "2026-11-28T18:54:53Z");
        assert_eq!(of("task-next")["attributes"]["next"], true);
        assert_eq!(of("task-with")["attributes"]["next"], true);
    }

    #[test]
    fn an_activity_that_ends_is_told_by_whose_it_was() {
        let rows = told("end", "github:1739143", &[], 1_795_892_093);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0]["subjects"][0], "laye/waits-on/github:1739143");
        assert_eq!(rows[0]["attributes"]["event"], "end");
    }

    #[test]
    fn a_persons_activity_is_named_by_them() {
        assert_eq!(waits_on("github:1739143"), "laye/waits-on/github:1739143");
    }

    #[test]
    fn a_token_is_apples_in_hex() {
        assert!(a_token(&"ab".repeat(32)));
        assert!(!a_token("short"));
        assert!(!a_token(&"AB".repeat(32)));
        assert!(!a_token(&format!("{}/../x", "ab".repeat(32))));
    }
}

// "I dont want to see fake data"
// "i dont want to see one single edge case that i will not walk"
// "i want to see that i confirmed releasing something"
//
// 「[Fable 5.2] What laye says to the island in each case a person meets, written by the code that says it」
// 「[Fable 5.2] (island-cases.json beside this crate). The island's own check draws that file, so the picture」
// 「[Fable 5.2] a person judges is of what laye sends. The test fails when the file and the code differ;」
// 「[Fable 5.2] LAYE_WRITE_ISLAND_CASES=1 writes it anew.」
#[cfg(test)]
#[allow(clippy::indexing_slicing, clippy::unwrap_used)]
mod cases {
    use super::tests::component;
    use super::*;
    use crate::collected::Said as Spoken;

    fn waits(id: &str, to: &str, node: &str, from: &str, due: &str, says: &str) -> Collected {
        Collected {
            id: id.into(),
            to: to.into(),
            did: format!("did:key:z{to}"),
            due: due.into(),
            node: !node.is_empty(),
            node_name: node.into(),
            waiting: vec![Spoken {
                from: from.into(),
                says: says.into(),
                ..Default::default()
            }],
            ..Default::default()
        }
    }

    fn said() -> serde_json::Value {
        let first = waits(
            "a",
            "Lamplighter",
            "q.sbvh.nl",
            "Nodefault",
            "2026-12-13T12:07:34Z",
            "Say in one sentence which machine you run on and what the hostname command prints.",
        );
        let second = waits(
            "b",
            "Node Agent",
            "t.localhost",
            "Nodefault",
            "2026-12-13T13:14:44Z",
            "In one sentence: which machine are you on, and what is your working directory?",
        );
        // 「[Fable 5.2] One message, walked from waiting to gone; then two waiting. The answer is the one T's」
        // 「[Fable 5.2] Node Agent gave on 2026-12-13. The event is the one laye sends Apple with the state.」
        let turns = |ended: &str| {
            let mut turn = Turning {
                tasks: vec!["t".into()],
                says: second.waiting.first().unwrap().says.clone(),
                since: "2026-12-13T09:56:10Z".into(),
                ..Turning::default()
            };
            if !ended.is_empty() {
                turn.ended = ended.into();
                turn.state = "TASK_STATE_COMPLETED".into();
                turn.answered = "I'm on the machine `t` (x86_64 Linux, kernel 6.18.66), and my working directory is `/var/lib/qntx/.qntx/agents/root/work`.".into();
            }
            let mut c = second.clone();
            c.waiting.clear();
            c.turning = vec![turn];
            c
        };
        let (runs, answered) = (turns(""), turns("2026-12-13T09:56:23Z"));
        let at = crate::collected::secs;
        serde_json::json!([
            // 「[Fable 5.2] `at` is the moment each case is seen at, so whoever draws it draws the time left」
            // 「[Fable 5.2] as it was then: 07:14:44 is when T's say was collected, 09:56:10 when it was released,」
            // 「[Fable 5.2] 09:56:23 when its turn ended.」
            { "case": "a message waits", "event": "start", "at": at("2026-12-13T07:14:44Z"), "state": shown(&[&second]).unwrap() },
            { "case": "it was released: its turn runs", "event": "update", "at": at("2026-12-13T09:56:10Z"), "state": shown(&[&runs]).unwrap() },
            { "case": "its turn ended: what the agent answered", "event": "update", "at": at("2026-12-13T09:56:23Z"), "state": shown(&[&answered]).unwrap() },
            { "case": "the answer was dismissed, or 25 minutes passed", "event": "end", "at": at("2026-12-13T10:21:23Z"), "state": ended("nothing waits") },
            { "case": "two messages wait", "event": "start", "at": at("2026-12-13T07:14:44Z"), "state": shown(&[&first, &second]).unwrap() },
            // "it's useless, there is no need for a button to open if tapping the activity itself would open the laye App page"
            { "case": "a session asks a question", "event": "start", "at": at("2026-12-14T11:18:00Z"), "state": shown(&[&asking(&[])]).unwrap() },
        ])
    }

    // "the turn that follows from releasing, the live activity needs to remain on screen until that turn has actually ended, that is the true end, not me releasing but the full end of it"
    #[test]
    fn what_was_released_stands_while_its_turn_runs() {
        let mut c = waits(
            "a",
            "Node Agent",
            "t.localhost",
            "Nodefault",
            "",
            "which machine?",
        );
        c.waiting.clear();
        assert!(shown(&[&c]).is_none());
        c.turning = vec![Turning {
            tasks: vec!["t".into()],
            says: "which machine?".into(),
            since: "2026-12-13T09:56:10Z".into(),
            ..Turning::default()
        }];
        let state = shown(&[&c]).unwrap();
        let one = component(&state, "c0");
        assert_eq!(one["title"], "Node Agent on t.localhost: which machine?");
        assert_eq!(
            one["says"],
            "released to Node Agent on t.localhost · its turn runs since 09:56 UTC"
        );
        // "im seeing the room wake one"
        // "and i cant get rid of it"
        assert_eq!(one["options"][0]["label"], DISMISS);
    }

    // "and i see the first sentence of the last message of an agent in the live activity as the last thing"
    // "and that is the thing to dismiss or be dismissed automatically after 25 minutes"
    #[test]
    fn a_turn_that_ended_stands_as_the_agents_first_sentence_to_dismiss_for_25_minutes() {
        let mut c = waits(
            "a",
            "Node Agent",
            "t.localhost",
            "Nodefault",
            "",
            "which machine?",
        );
        c.waiting.clear();
        c.turning = vec![Turning {
            tasks: vec!["t".into()],
            says: "which machine?".into(),
            since: "2026-12-13T09:56:10Z".into(),
            ended: "2026-12-13T09:56:23Z".into(),
            state: "TASK_STATE_COMPLETED".into(),
            answered: "I am on t. My working directory is /var/lib/qntx.\nMore.".into(),
        }];
        let state = shown(&[&c]).unwrap();
        let one = component(&state, "c0");
        assert_eq!(one["title"], "Node Agent on t.localhost: I am on t.");
        assert_eq!(
            state["a2ui"][0]["createSurface"]["dataModel"]["title"],
            "I am on t."
        );
        assert_eq!(
            one["says"],
            "Node Agent on t.localhost answered 09:56 UTC · goes by itself 10:21 UTC"
        );
        assert_eq!(one["options"][0]["label"], DISMISS);
        assert_eq!(act_of(DISMISS), Some("dismiss"));
        let ended = crate::collected::secs("2026-12-13T09:56:23Z");
        let mut at_24 = c.clone();
        at_24.without_gone(ended + 24 * 60);
        assert_eq!(at_24.turning.len(), 1);
        let mut at_25 = c.clone();
        at_25.without_gone(ended + 25 * 60);
        assert!(at_25.turning.is_empty());
        assert!(shown(&[&at_25]).is_none());
    }

    #[test]
    fn once_pressed_each_option_says_what_became_of_it() {
        let one = waits(
            "a",
            "Lamplighter",
            "q.sbvh.nl",
            "Nodefault",
            "2026-12-13T12:07:34Z",
            "hello",
        );
        let state = shown(&[&one]).unwrap();
        let said: Vec<String> = state["a2ui"][0]["createSurface"]["components"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|c| c["component"] == "Approval")
            .flat_map(|c| c["options"].as_array().unwrap().clone())
            .map(|o| o["steps"][0]["says"].as_str().unwrap().to_string())
            .collect();
        assert_eq!(
            said,
            [
                "released to Lamplighter on q.sbvh.nl",
                "put later for Lamplighter on q.sbvh.nl",
                "cancelled, nothing goes to Lamplighter on q.sbvh.nl"
            ]
        );
    }

    #[test]
    fn the_cases_the_island_draws_are_what_this_code_says() {
        let now = format!("{}\n", serde_json::to_string_pretty(&said()).unwrap());
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/island-cases.json");
        if std::env::var("LAYE_WRITE_ISLAND_CASES").is_ok() {
            std::fs::write(path, &now).unwrap();
        }
        let kept = std::fs::read_to_string(path).unwrap_or_default();
        assert!(
            kept == now,
            "island-cases.json is not what island.rs says now: LAYE_WRITE_ISLAND_CASES=1 writes it"
        );
    }

    /// 「[Opus 5.5] A session that asks two questions, of which `answers` are answered, as the TEST QUIZ was.」
    fn asking(answers: &[&str]) -> Collected {
        let q = |question: &str, labels: &[&str], multi_select: bool| crate::collected::Question {
            question: question.into(),
            options: labels
                .iter()
                .map(|l| crate::collected::Choice {
                    label: (*l).into(),
                    description: format!("test option {l}"),
                })
                .collect(),
            multi_select,
            ..Default::default()
        };
        let asked = crate::collected::Asked {
            questions: vec![
                q("TEST QUIZ: which test colour?", &["red", "blue"], false),
                q(
                    "TEST QUIZ: which test shapes?",
                    &["circle", "square", "triangle"],
                    true,
                ),
            ],
            answers: answers.iter().map(|a| (*a).into()).collect(),
            line: "--?".into(),
            said: vec![
                crate::collected::Spoken {
                    who: "you".into(),
                    says: "This is a TEST QUIZ, harmless.".into(),
                },
                crate::collected::Spoken {
                    who: "agent".into(),
                    says: "You answered blue.".into(),
                },
            ],
            ..Default::default()
        };
        Collected {
            id: "c".into(),
            to: "Fia".into(),
            did: "did:key:zFia".into(),
            waiting: vec![Spoken {
                from: "Fia".into(),
                says: "TEST QUIZ: which test colour?".into(),
                id: "q".into(),
                asked: Some(asked),
                ..Default::default()
            }],
            ..Default::default()
        }
    }

    // "it's useless, there is no need for a button to open if tapping the activity itself would open the laye App page"
    // "ok, this one is _locked in_ as another possible configuration of the island."
    // "i have it, but it's missing the approve or deny buttons in the 4 slots"
    // 「[Fable 5.2] A question of which one answer is chosen has its own answers on the island, and a press is that」
    // 「[Fable 5.2] answer.」
    #[test]
    fn a_question_on_the_island_has_its_own_answers_where_they_fit() {
        let c = asking(&[]);
        let state = shown(&[&c]).unwrap();
        let q = component(&state, "c0");
        assert_eq!(
            q["options"],
            serde_json::json!([
                { "label": "red", "steps": [{ "says": "answered red", "settles": "stands" }] },
                { "label": "blue", "steps": [{ "says": "answered blue", "settles": "stands" }] },
            ])
        );
        assert_eq!(
            q["action"]["event"]["context"],
            serde_json::json!({ "to": "did:key:zFia", "collection": "c", "asked": "q", "stands": { "@path": "/c0" } })
        );
        let press = serde_json::json!({ "version": "1.0", "action": { "name": "decided", "surfaceId": "island",
            "context": { "to": "did:key:zFia", "collection": "c", "asked": "q", "stands": { "option": "blue" } } } });
        let (_, act, asked) = action(press.to_string().as_bytes()).unwrap();
        assert_eq!(
            (act, asked),
            ("choose", serde_json::json!({ "to": "did:key:zFia", "collection": "c", "says": "blue" }))
        );
    }

    // "ok, this one is _locked in_ as another possible configuration of the island."
    // 「[Fable 5.2] Where more than one may be chosen the question is its words alone, and a tap opens the App at it.」
    #[test]
    fn a_question_of_more_than_one_answer_is_just_its_words_on_the_island() {
        let c = asking(&["blue"]);
        let state = shown(&[&c]).unwrap();
        let q = component(&state, "c0");
        assert_eq!(q["title"], "TEST QUIZ: which test shapes?");
        assert!(q["options"].as_array().unwrap().is_empty());
        assert!(q.get("action").is_none());
        assert_eq!(state["link"], "asked/did:key:zFia/q");
    }

    // 「[Opus 5.5] On the island a question is its words, laye in 1b, when it was asked and how many more」
    // 「[Opus 5.5] wait in 1c, and a tap opens the App at it.」
    #[test]
    fn a_question_on_the_island_is_just_its_words_and_a_tap_opens_the_app_at_it() {
        let mut c = asking(&[]);
        c.waiting[0].at = "2026-12-17T16:02:09Z".into();
        let other = Collected {
            id: "o".into(),
            to: "Alder".into(),
            waiting: vec![Spoken {
                says: "goes out".into(),
                ..Default::default()
            }],
            ..Default::default()
        };
        let state = shown(&[&c, &other]).unwrap();
        let q = component(&state, "c0");
        assert_eq!(
            state["a2ui"][0]["createSurface"]["dataModel"]["title"],
            "TEST QUIZ: which test colour?"
        );
        assert_eq!(q["title"], "TEST QUIZ: which test colour?");
        assert!(q.get("says").is_none());
        assert_eq!(
            component(&state, "roll")["children"],
            serde_json::json!(["c0"])
        );
        assert_eq!(state["head"], serde_json::json!(["laye"]));
        assert_eq!(
            state["side"],
            serde_json::json!(["asked {at}", "1 more waiting"])
        );
        assert_eq!(state["at"], 1797523329);
        assert_eq!(state["link"], "asked/did:key:zFia/q");
    }

    // 「[Opus 5.5] What the App is said for the question, kept at app/ci/asked.json, which the screens check draws」
    // 「[Opus 5.5] with the App's own asked.ts (app/ci/asked.html), so the picture is of what laye sends. The test fails」
    // 「[Opus 5.5] when the file and the code differ; LAYE_WRITE_ISLAND_CASES=1 writes it anew.」
    #[test]
    fn the_question_the_app_draws_is_what_this_code_says() {
        let now = format!(
            "{}\n",
            serde_json::to_string_pretty(&asked_surface(&asking(&[])).unwrap()).unwrap()
        );
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../app/ci/asked.json");
        if std::env::var("LAYE_WRITE_ISLAND_CASES").is_ok() {
            std::fs::write(path, &now).unwrap();
        }
        let kept = std::fs::read_to_string(path).unwrap_or_default();
        assert!(
            kept == now,
            "app/ci/asked.json is not what island.rs says now: LAYE_WRITE_ISLAND_CASES=1 writes it"
        );
    }

    // "the provenance line being accurate in it is important to me."
    // 「[Opus 5.5] The App draws what the artifact the person agreed draws: what was said, the provenance line with the」
    // 「[Opus 5.5] question's own A apart, who asks and which of how many, the question, its options, their own words,」
    // 「[Opus 5.5] send and deny.」
    #[test]
    fn the_app_draws_what_was_said_the_line_and_the_question_as_the_artifact_does() {
        let state = asked_surface(&asking(&[])).unwrap();
        let root: Vec<&str> = component(&state, "root")["children"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c.as_str().unwrap())
            .collect();
        assert_eq!(root, ["transcript", "line", "asking"]);
        assert_eq!(
            component(&state, "asking")["children"],
            serde_json::json!(["head", "question", "options", "own", "presses"])
        );
        assert_eq!(component(&state, "who0")["text"], "you");
        assert_eq!(component(&state, "who1")["text"], "Fia");
        assert_eq!(component(&state, "says1")["text"], "You answered blue.");
        assert_eq!(component(&state, "line-was")["text"], "--?");
        assert_eq!(component(&state, "line-now")["text"], "A");
        assert_eq!(component(&state, "head")["text"], "Fia · 1/2");
        assert_eq!(component(&state, "options")["variant"], "mutuallyExclusive");
    }

    // "and A combines with 1,2,3,4 / depending n which choice / A1, A2, A3, A4 / or Ae , which is entry by user"
    #[test]
    fn each_question_answered_stands_on_the_line_as_pdk_draws_it() {
        let blue = asking(&["blue"]);
        let state = asked_surface(&blue).unwrap();
        assert_eq!(component(&state, "line-was")["text"], "--?A2");
        assert_eq!(component(&state, "head")["text"], "Fia · 2/2");
        assert_eq!(component(&state, "options")["variant"], "multipleSelection");
        let asked = |c: &Collected| c.waiting[0].asked.clone().unwrap();
        assert_eq!(
            provenance(&asked(&asking(&["blue", "circle, triangle"]))).0,
            "--?A2A13"
        );
        assert_eq!(provenance(&asked(&asking(&["my own words"]))).0, "--?Ae");
    }
}
