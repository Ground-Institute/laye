//! What an agent says to an agent, collected by laye: kept in etcd as what
//! that one agent said to that other, delivered together when it is due or
//! when a person releases it, and received when that agent asks for it.

// "i want laye to also be tht A2A layer collections get placed into and be added or removed from and be released."
// "Agents cant wake Agents willy nilly"
// "the messages collect"
// "and as a human i can dial it"
// "and as a human i can observe it"
//
// "i expect in my mentalmodel to have multiple pending individual collections"
// "i want QNTX to do what laye says"
//
// A collection is its own: what one agent said to one other, under an id, at
// /collected/<laye's DID>/<the agent it waits for>/<its id>, with its own time.
// Each is in the shape `collected list` answers, so mycelia, `ground
// collected` and ag read it as they read a node's. A delivery is
// news on the row of the person the agent's key speaks for; it is received
// when the agent itself asks for the whole of it. Only a person's passkey
// session holds, releases, passes on, cancels or edits.

use std::collections::BTreeMap;

use chrono::{DateTime, SecondsFormat, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::governance::{say, together};
use crate::{A_DAY, A_WEEK, Op, Stays, Store};
use crate::{devices, people};
use sacred_error::Error;

/// Where what waits for each agent is kept: `/collected/<laye DID>/<agent DID>`.
pub const COLLECTED: &str = "/collected/";
/// What waits on a person's row: `/news/<id>`.
pub const NEWS: &str = "/news/";
/// The Tasks laye answered with: `/tasks/<id>`.
pub const TASKS: &str = "/tasks/";
/// 「[Opus 5.5] Who a person is shown as: `/people/<person>`, as laye-front's passkeys keeps it.」
const PEOPLE: &str = "/people/";
// "It cannot be delayed here. It releases itself in 8 hours anyway."
/// 「[Opus 5.6] How long what an agent says waits, where laye's settings do not say (`wait_hours`).」
pub const WAIT: u64 = 8 * 3600;
/// How long a delivery stands on the row for its agent to take.
pub const ON_THE_ROW: u64 = 24 * 3600;
/// How often a write is tried again when another laye wrote between.
const TRIES: usize = 5;
/// The row's symbol for what went well (QNTX statusline SymbolWell).
const WELL: &str = "+";

/// One thing an agent said, as `collected list` says it.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Said {
    pub from: String,
    pub says: String,
    pub at: String,
    pub task: String,
    pub id: String,
    pub edited: bool,
    pub from_did: String,
    /// What the agent said, where laye took something out of it before it was
    /// kept (wire.rs): what is delivered is `says`, and this is the record.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub as_said: String,
    /// A reach line the agent asks the person to write on a node. Approved,
    /// laye has the node's primary write it as the person (lib.rs, reach_approved).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reach: Option<Reach>,
    /// A key the node holds nothing for, to admit. Approved, laye has the
    /// node's primary admit it as the person (lib.rs, reach_approved).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub admit: Option<Admit>,
    /// What wakes nobody: it makes nothing due, and goes with the next
    /// delivery (QNTX collectedSaid.Quiet, a delivery of GitHub's).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub quiet: bool,
    /// The A2UI messages said beside `says`, as they were said (a2ui.rs).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub a2ui: Vec<Value>,
    // "it arrives to me on my phone / via laye / as a live activity / and i answer from my phone"
    /// 「[Opus 5.5] The questions a session asks its person, as Claude Code's AskUserQuestion」
    /// 「[Opus 5.5] holds them. The person's answer is the tool's answer (ASKED).」
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asked: Option<Asked>,
    // "i want things that are overdue like that to still end up in ag for me to release when i start that session again, i can decide for myself for each of those due ones if i still want it or not."
    /// 「[Fable 5.2] When it was let go and its agent did not take it: it waits again, and goes」
    /// 「[Fable 5.2] only as a person lets it go, or at the time they hold it to.」
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub missed: String,
}

impl Said {
    /// Whether this waits on the person's approve or deny, the thing itself.
    pub fn approval(&self) -> bool {
        self.reach.is_some() || self.admit.is_some() || self.asked.is_some()
    }
}

// "the next time i will be randomly facing a multiple choice question in a terminal screen in tmux on my laptop, while i am somewhere else"
/// 「[Opus 5.5] One of AskUserQuestion's questions, as Claude Code hands it to a hook.」
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Question {
    pub question: String,
    #[serde(default)]
    pub header: String,
    pub options: Vec<Choice>,
    #[serde(default, rename = "multiSelect")]
    pub multi_select: bool,
}

/// 「[Opus 5.5] One option of a question.」
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Choice {
    pub label: String,
    #[serde(default)]
    pub description: String,
}

/// 「[Opus 5.5] What a session asks, and how far its person is in answering: an answer for each」
/// 「[Opus 5.5] question answered, in order, and the option of the next one shown now.」
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Asked {
    pub questions: Vec<Question>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub answers: Vec<String>,
    #[serde(default)]
    pub shown: usize,
    // "the provenance line being accurate in it is important to me."
    /// 「[Opus 5.5] The session's provenance line before the turn it asks in, as `pdk lines --method signals` draws」
    /// 「[Opus 5.5] it (sbvh-nl/QNTX-Provenance crates/pdk).」
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub line: String,
    /// 「[Opus 5.5] What was said in the session before it asked, the last of it, in order.」
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub said: Vec<Spoken>,
}

/// 「[Opus 5.5] One thing said in a session: who said it (the person, or the session by its name) and what.」
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Spoken {
    pub who: String,
    pub says: String,
}

impl Asked {
    /// 「[Opus 5.5] The question being answered.」
    pub fn question(&self) -> Option<&Question> {
        self.questions.get(self.answers.len())
    }

    /// 「[Opus 5.5] The option of it shown now.」
    pub fn choice(&self) -> Option<&Choice> {
        self.question()?.options.get(self.shown)
    }

    /// 「[Opus 5.5] What a person chose for the question being answered, read: one of its options, or」
    /// 「[Opus 5.5] where it takes more than one, its options said with ", " between, as AskUserQuestion's」
    /// 「[Opus 5.5] answers say them. Or why it is not what the question offers.」
    pub fn chosen(&self, says: &str) -> Result<String, String> {
        let q = self.question().ok_or(crate::governance::say("every-question-is-answered-already", &[]))?;
        let picked: Vec<&str> = if q.multi_select {
            says.split(", ").map(str::trim).filter(|s| !s.is_empty()).collect()
        } else {
            vec![says.trim()]
        };
        match picked.iter().find(|p| !q.options.iter().any(|o| o.label == **p)) {
            Some(p) => Err(crate::governance::say("offers-no", &[("question", &format!("{:?}", q.question)), ("p", &format!("{:?}", p))])),
            None if picked.is_empty() => Err(crate::governance::say("nothing-is-chosen-for", &[("question", &format!("{:?}", q.question))])),
            None => Ok(picked.join(", ")),
        }
    }

    /// 「[Opus 5.5] Questions to ask: one to four, each with one option or more, as AskUserQuestion」
    /// 「[Opus 5.5] holds them; or why these are not.」
    pub fn of(questions: Vec<Question>) -> Result<Self, String> {
        if questions.is_empty() || questions.len() > 4 {
            return Err(say(
                "questions",
                &[("questions", &questions.len().to_string())],
            ));
        }
        if let Some(q) = questions
            .iter()
            .find(|q| q.question.trim().is_empty() || q.options.is_empty())
        {
            return Err(crate::governance::say("each-question-says-itself-and-has-options", &[("question", &format!("{:?}", q.question))]));
        }
        Ok(Self {
            questions,
            ..Self::default()
        })
    }

    /// 「[Opus 5.5] Each question by its words, and the answer given to it: AskUserQuestion's `answers`.」
    pub fn answered(&self) -> serde_json::Map<String, Value> {
        self.questions
            .iter()
            .zip(&self.answers)
            .map(|(q, a)| (q.question.clone(), Value::String(a.clone())))
            .collect()
    }
}

/// 「[Opus 5.5] Where what became of a question is kept for the session that asked it:」
/// 「[Opus 5.5] `/asked/<id>`, the id of the say that asked it.」
pub const ASKED: &str = "/asked/";

/// 「[Opus 5.6] Who answered, where a question was answered where its session waits.」
pub const ITS_TERMINAL: &str = "its terminal";

/// 「[Opus 5.5] What became of a question: answered or denied, by whom, and the answers.」
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Answered {
    /// 「[Opus 5.5] The session that asked, by its key.」
    pub did: String,
    /// 「[Opus 5.5] answered, or denied.」
    pub state: String,
    #[serde(default)]
    pub answers: serde_json::Map<String, Value>,
    pub by: String,
    pub at: String,
}

/// "SESSION CANT REACH, IT NEEDS REACH LINE(S), IT GETS IN FRONT OF MY VIA AG OR LIVE ACTIVITY AS SOMETHING TO APPROVE,"
///
/// The reach a refused request lacked, on the node that refused it:
/// `REACH is '<path>' of <to>`, made from the refusal.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Reach {
    /// The node that refused, by its did:key.
    pub peer: String,
    pub path: String,
    pub to: String,
}

impl Reach {
    /// The line, as it reads.
    pub fn line(&self) -> String {
        say("reach", &[("path", &self.path), ("agent", &self.to)])
    }
}

/// "CAN WE PLEASE STOP EXPECTING AN AGENT TO REQUEST IT OWN PERMISSIONS AND ALSO BE PERFECT?"
/// "yeah, it jus tfeels like this should happen for sure"
///
/// A key that signed as itself for a node that holds nothing for it.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Admit {
    /// The node that holds nothing for it, by its did:key.
    pub peer: String,
    /// The key, by its did:key.
    pub did: String,
    /// What it calls itself.
    pub label: String,
}

impl Admit {
    /// 「[Opus 5.5] What the key is admitted as on the node: what it calls itself, or,」
    /// 「[Opus 5.5] where it said nothing, its did:key. A node admits no key without a」
    /// 「[Opus 5.5] name (QNTX server/auth/laye_admit.go), and an approve of one that said」
    /// 「[Opus 5.5] nothing was refused (q, 2026-11-28 09:03:34, 400 "person, peer, did」
    /// 「[Opus 5.5] and label are each named").」
    pub fn named(&self) -> &str {
        if self.label.trim().is_empty() {
            &self.did
        } else {
            &self.label
        }
    }

    // "like, approve what ?"
    // "and want to act as you is vague and unclear"
    /// 「[Opus 5.5] What approving it gives, said plainly: the key is held at the level of」
    /// 「[Opus 5.5] the person who approved it, ROOT (QNTX server/auth/admit.go). The key」
    /// 「[Opus 5.5] comes last, for whoever wants it.」
    pub fn line(&self) -> String {
        say("admit", &[("who", &self.who()), ("did", &self.did)])
    }

    /// 「[Opus 5.5] The line, on `node`: what approving it lets it do there.」
    pub fn asks_on(&self, node: &str) -> String {
        say(
            "admit-on",
            &[("who", &self.who()), ("node", node), ("did", &self.did)],
        )
    }

    fn who(&self) -> String {
        if self.label.trim().is_empty() {
            say("no-name", &[])
        } else {
            self.label.trim().into()
        }
    }
}

/// What a node asks its person to approve.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    Reach(Reach),
    Admit(Admit),
}

impl Ask {
    /// What it reads as.
    pub fn line(&self) -> String {
        match self {
            Ask::Reach(r) => r.line(),
            Ask::Admit(a) => a.line(),
        }
    }

    /// 「[Opus 5.5] What names the collection this ask begins: the node that asks it and」
    /// 「[Opus 5.5] what it asks, the same for the same ask.」
    pub fn id(&self) -> String {
        let sum = Sha256::digest(format!("{}\n{}", self.peer(), self.line()).as_bytes());
        sum.iter().take(8).map(|b| format!("{b:02x}")).collect()
    }

    /// The node that asks it.
    fn peer(&self) -> &str {
        match self {
            Ask::Reach(r) => &r.peer,
            Ask::Admit(a) => &a.peer,
        }
    }

    /// Whether said is this very ask, waiting.
    fn waits_in(&self, said: &Said) -> bool {
        match self {
            Ask::Reach(r) => said.reach.as_ref() == Some(r),
            Ask::Admit(a) => said.admit.as_ref() == Some(a),
        }
    }
}

/// What waits for one agent, as `collected list` says it.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Collected {
    /// What names it among what waits for the same agent.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub id: String,
    /// Who said what it holds.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub from: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub from_did: String,
    pub to: String,
    pub did: String,
    pub model: String,
    pub waits: String,
    pub due: String,
    pub held_until: String,
    pub delivered: String,
    pub waiting: Vec<Said>,
    pub failing_since: String,
    pub tries: i32,
    pub failure: String,
    /// Whose it is, where a refusal named them: an asker laye never admitted
    /// still waits on the person it stands for.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub person: String,
    /// What waits for an agent the node itself runs, its Node Agent: what is
    /// released goes to the node, which runs it as the agent's turn.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub node: bool,
    // "no, laye should be the only way"
    /// 「[Fable 5.2] The node that runs the agent, by its did:key, where it is not the one」
    /// 「[Fable 5.2] laye stands in front of: what is released goes to that node.」
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub node_did: String,
    /// 「[Fable 5.2] The name the node that runs the agent says of itself, as it handed this.」
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub node_name: String,
    /// 「[Opus 5.6] The person's own node handed it here (Whose.handed): due, it goes by itself.」
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub handed: bool,
    /// 「[Fable 5.2] What was released from it and has not been dismissed: each turn that runs, and」
    /// 「[Fable 5.2] each that ended with what the agent answered.」
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub turning: Vec<Turning>,
}

/// Whose a collected thing is, past who it is for: the person who sees it,
/// whether the node runs the agent, and whether it wakes it.
#[derive(Clone, Debug, Default)]
pub struct Whose {
    pub person: String,
    pub node: bool,
    pub quiet: bool,
    /// 「[Fable 5.2] The node that runs the agent, where it is not the one laye stands in front of.」
    pub node_did: String,
    /// 「[Fable 5.2] The name that node says of itself.」
    pub node_name: String,
    // "Sender without name isn't really true, it's the person that installed the connector,"
    /// 「[Opus 5.6] A node of the person laye is handed it: its key is no session's, and it is still theirs.」
    pub handed: bool,
}

// "the turn that follows from releasing, the live activity needs to remain on screen until that turn has actually ended, that is the true end, not me releasing but the full end of it"
// "and i see the first sentence of the last message of an agent in the live activity as the last thing"
// "and that is the thing to dismiss or be dismissed automatically after 25 minutes"
//
/// 「[Fable 5.2] A release and the turn it became, kept with the collection it was released from.」
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Turning {
    /// 「[Fable 5.2] The Tasks of the says that were released together.」
    pub tasks: Vec<String>,
    /// 「[Fable 5.2] What was released, the first of it.」
    pub says: String,
    /// 「[Fable 5.2] When it was released.」
    pub since: String,
    /// 「[Fable 5.2] When the turn ended; empty while it runs.」
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub ended: String,
    /// 「[Fable 5.2] TASK_STATE_*, as the node said the turn ended.」
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub state: String,
    /// 「[Fable 5.2] What the agent answered, its beginning.」
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub answered: String,
}

// "and that is the thing to dismiss or be dismissed automatically after 25 minutes"
pub const STANDS_ANSWERED: u64 = 25 * 60;

/// 「[Opus 5.6] How long a turn is taken to run without its node saying that it ended.」
pub const RUNS: u64 = A_DAY;

/// 「[Fable 5.2] How much of an answer is kept with the collection: the island shows its first sentence.」
const ANSWER_KEPT: usize = 600;

impl Collected {
    /// 「[Fable 5.2] Without the turns that ended longer ago than STANDS_ANSWERED.」
    ///
    /// "from 13 December, which has hung for 12 days."
    /// 「[Opus 5.6] Nor one that was let go longer ago than RUNS and never said to have ended: the node」
    /// 「[Opus 5.6] that ran it ended first.」
    pub fn without_gone(&mut self, now: u64) {
        self.turning.retain(|t| {
            if t.ended.is_empty() {
                secs(&t.since) + RUNS > now
            } else {
                secs(&t.ended) + STANDS_ANSWERED > now
            }
        });
    }

    // "i want things that are overdue like that to still end up in ag for me to release when i start that session again"
    /// 「[Opus 5.6] What waits on a person stays until they let it go. With nothing waiting the row says」
    /// 「[Opus 5.6] when its agent was last delivered to, and what turn runs: a day of that is enough. A」
    /// 「[Opus 5.6] time a person held it to is theirs, and the row outlasts it by that day.」
    pub fn stays(&self, now: u64) -> Stays {
        if self.waiting.is_empty() {
            Stays::until(secs(&self.held_until).max(now) + A_DAY, now)
        } else {
            Stays::UntilTakenOut
        }
    }
}

/// A Task laye answered with, and where it is.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Tasked {
    pub id: String,
    pub context: String,
    /// TASK_STATE_*, as 1.0 says it.
    pub state: String,
    /// Why it is where it is.
    pub says: String,
    pub to: String,
    pub did: String,
}

impl Tasked {
    /// 「[Opus 5.6] As long as what it is of waits on a person; past that, a week to be asked after.」
    pub fn stays(&self) -> Stays {
        if self.state == "TASK_STATE_INPUT_REQUIRED" {
            Stays::UntilTakenOut
        } else {
            Stays::For(A_WEEK)
        }
    }

    /// 「[Opus 5.5] The Task, in A2A 1.0's ProtoJSON, as laye answers with it.」
    pub fn a2a(&self) -> Value {
        json!({
            "id": self.id,
            "contextId": self.context,
            "status": {
                "state": self.state,
                "message": {
                    "messageId": format!("{}-said", self.id),
                    "contextId": self.context,
                    "taskId": self.id,
                    "role": "ROLE_AGENT",
                    "parts": [{ "text": self.says }],
                },
            },
        })
    }
}

/// A delivery, on a person's row until its agent takes it.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct News {
    pub id: String,
    /// The person whose row it is on.
    #[serde(rename = "for")]
    pub for_person: String,
    pub name: String,
    pub note: String,
    pub to: String,
    pub did: String,
    pub from: String,
    /// The Tasks of what it delivers, completed when it is received.
    pub tasks: Vec<String>,
    pub until: u64,
    /// For the node's own agent: laye hands it to the node (lib.rs, hand_to_node).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub node: bool,
    /// 「[Fable 5.2] The node it is handed to, where it is not the one laye stands in front of.」
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub node_did: String,
    /// 「[Fable 5.2] What was said, as it waited: it waits again as this when its agent does not take it.」
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub said: Vec<Said>,
    /// 「[Fable 5.2] The laye that let it go, by its DID: several keep their news in one etcd, and it」
    /// 「[Fable 5.2] waits again where it waited.」
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub laye: String,
    /// 「[Opus 5.6] Why each laye that asks for it has not handed it on, by that laye's DID. Each writes」
    /// 「[Opus 5.6] its own: two that reach different machines would write over each other at every pass.」
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub not_yet: BTreeMap<String, NotYet>,
}

/// 「[Opus 5.6] Why it is not with its agent, as one laye found, and since when.」
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NotYet {
    pub why: String,
    pub since: String,
    /// 「[Opus 5.6] When that laye last stood by it: one that stopped takes nothing back itself.」
    #[serde(default)]
    pub stood: u64,
}

impl NotYet {
    fn stands(&self, now: u64) -> bool {
        now < self.stood + STANDS_FOR
    }
}

/// 「[Opus 5.6] Seconds after its release until what is not with its agent says so.」
pub const SAID_AFTER: u64 = 60;

/// 「[Opus 5.6] Seconds after which a laye that still finds the same writes so again, and those after which」
/// 「[Opus 5.6] what a laye found is not said any more. etcd holds no word of which layes run.」
const STANDS_BY: u64 = 600;
const STANDS_FOR: u64 = 2 * STANDS_BY + 60;

impl News {
    /// 「[Opus 5.6] Past its time it waits again (waits_again), so it outlasts that by a week: a laye」
    /// 「[Opus 5.6] that is down that long loses nothing of it.」
    fn stays(&self, now: u64) -> Stays {
        Stays::until(self.until + A_WEEK, now)
    }

    /// 「[Opus 5.6] Why it is not with its agent, each reason once, with the first it was found.」
    pub fn not_with_its_agent(&self, now: u64) -> Option<String> {
        let mut since: BTreeMap<&str, &str> = BTreeMap::new();
        for one in self.not_yet.values().filter(|one| one.stands(now)) {
            let first = since.entry(&one.why).or_insert(&one.since);
            *first = (*first).min(&one.since);
        }
        let says: Vec<String> = since
            .into_iter()
            .map(|(why, since)| say("not-handed-since", &[("why", why), ("since", since)]))
            .collect();
        (!says.is_empty()).then(|| says.join("; "))
    }

    /// 「[Fable 5.2] The delivery as whoever takes it reads it: the same on the row and on NATS.」
    pub fn detail(&self) -> Value {
        json!({
            "id": self.id, "name": self.name, "note": self.note, "symbol": WELL,
            "until": stamp(self.until), "healthy": true,
            "to": self.to, "did": self.did, "from": self.from, "task": self.id,
        })
    }
}

pub fn stamp(at: u64) -> String {
    if at == 0 {
        return String::new();
    }
    i64::try_from(at)
        .ok()
        .and_then(|s| DateTime::<Utc>::from_timestamp(s, 0))
        .map(|t| t.to_rfc3339_opts(SecondsFormat::Secs, true))
        .unwrap_or_default()
}

// "a user setting in my mind"
static WAITS: std::sync::OnceLock<u64> = std::sync::OnceLock::new();

/// 「[Opus 5.6] Holds the wait of laye's settings, once, as laye starts. False when one is held already.」
pub fn keep_wait(secs: u64) -> bool {
    WAITS.set(secs).is_ok()
}

pub fn wait() -> u64 {
    WAITS.get().copied().unwrap_or(WAIT)
}

/// 「[Opus 5.5] The person's zone, from laye's settings (`night_zone`): their night is」
/// 「[Opus 5.5] theirs. Without one, nothing wakes later for the night.」
static NIGHT: std::sync::OnceLock<chrono_tz::Tz> = std::sync::OnceLock::new();

/// 「[Opus 5.5] Holds the person's zone, once, as laye starts. False when one is held already.」
pub fn keep_night(zone: chrono_tz::Tz) -> bool {
    NIGHT.set(zone).is_ok()
}

/// "you could say like, timer still goes until like 00:00"
/// "otherwise we roll over onto 08:00"
///
/// 「[Opus 5.5] When something due at `due` wakes for a person in `zone`: as it is until」
/// 「[Opus 5.5] midnight, and at their 08:00 when it falls between 00:00 and 08:00.」
pub fn wakes_at(due: u64, zone: chrono_tz::Tz) -> u64 {
    use chrono::{TimeZone, Timelike};
    let Some(utc) = i64::try_from(due)
        .ok()
        .and_then(|s| DateTime::<Utc>::from_timestamp(s, 0))
    else {
        return due;
    };
    let local = utc.with_timezone(&zone);
    if local.hour() >= 8 {
        return due;
    }
    let Some(eight) = local.date_naive().and_hms_opt(8, 0, 0) else {
        return due;
    };
    zone.from_local_datetime(&eight)
        .earliest()
        .and_then(|t| u64::try_from(t.timestamp()).ok())
        .unwrap_or(due)
}

pub fn secs(stamped: &str) -> u64 {
    DateTime::parse_from_rfc3339(stamped)
        .ok()
        .and_then(|t| u64::try_from(t.timestamp()).ok())
        .unwrap_or(0)
}

// "make it so the system cannot lie"
// "each step in the thread should only say their thing, nothing more"
/// 「[Opus 5.5] What a person's act on what waits did not do, made here where it broke, through laye's」
/// 「[Opus 5.5] origin (lib.rs, HERE), with A2UI's code so it can be said as A2UI's error. What the act」
/// 「[Opus 5.5] asked of etcd failing is laye's own finding: laye's etcd client answers with words.」
#[track_caller]
fn not_done(title: impl Into<String>, why: impl Into<String>) -> Error {
    let mut what = sacred_error::What::new(sacred_error::Severity::Warn, "collected", title, why);
    what.code = Some(sacred_error::Code::new(crate::A2UI, "EXECUTION_ERROR"));
    crate::HERE.make(what)
}

#[track_caller]
fn not_read(did: &str, why: String) -> Error {
    let mut what = sacred_error::What::new(
        sacred_error::Severity::Error,
        "collected",
        format!("what waits for {did} was not read"),
        why,
    );
    what.code = Some(sacred_error::Code::new(crate::A2UI, "EXECUTION_ERROR"));
    crate::HERE.make(what)
}

#[track_caller]
fn not_written(to: &str, why: String) -> Error {
    let mut what = sacred_error::What::new(
        sacred_error::Severity::Error,
        "collected",
        format!("what waits for {to} was not changed"),
        why,
    );
    what.code = Some(sacred_error::Code::new(crate::A2UI, "EXECUTION_ERROR"));
    crate::HERE.make(what)
}

fn fresh_id() -> String {
    (0..8)
        .map(|_| format!("{:02x}", rand::random::<u8>()))
        .collect()
}

/// A Task's id, as a2a-go mints one: a UUID.
fn task_id() -> String {
    let bytes: [u8; 16] = rand::random();
    let mut id = String::with_capacity(36);
    for (at, byte) in bytes.iter().enumerate() {
        if matches!(at, 4 | 6 | 8 | 10) {
            id.push('-');
        }
        id.push_str(&format!("{byte:02x}"));
    }
    id
}

impl Collected {
    /// What names it among everything laye collected: the agent it waits for,
    /// and its id. One kept before a collection had an id is its agent's.
    pub fn named(&self) -> String {
        if self.id.is_empty() {
            self.did.clone()
        } else {
            format!("{}/{}", self.did, self.id)
        }
    }

    /// When what waits is delivered if nobody holds or releases it, as QNTX's
    /// `due`: the wait after the first of it, no sooner than the wait after the
    /// last delivery, and no sooner than a person held it to.
    fn due_at(&self) -> u64 {
        self.due_in(NIGHT.get().copied())
    }

    /// 「[Opus 5.5] The same, for the person's zone, when laye holds one.」
    fn due_in(&self, night: Option<chrono_tz::Tz>) -> u64 {
        // What wakes nobody makes nothing due.
        // 「[Fable 5.2] Nor does what its agent did not take.」
        let Some(first) = self
            .waiting
            .iter()
            .find(|s| !s.quiet && s.missed.is_empty())
        else {
            return 0;
        };
        let mut due = secs(&first.at) + wait();
        let delivered = secs(&self.delivered);
        if delivered > 0 {
            due = due.max(delivered + wait());
        }
        // 「[Opus 5.5] A wake in the person's night rolls over to their morning; a time the」
        // 「[Opus 5.5] person held it to is theirs, and is not moved.」
        if let Some(zone) = night {
            due = wakes_at(due, zone);
        }
        due.max(secs(&self.held_until))
    }

    fn settle(&mut self) {
        self.waits = format!("{}h{}m0s", wait() / 3600, wait() % 3600 / 60);
        self.due = match self.due_at() {
            0 => self.missed().to_string(),
            due => stamp(due),
        };
    }

    /// 「[Fable 5.2] Since when what waits is overdue: when the first of it was not taken. Empty」
    /// 「[Fable 5.2] while something of it still goes by itself.」
    pub fn missed(&self) -> &str {
        if self.due_at() > 0 {
            return "";
        }
        self.waiting
            .iter()
            .map(|s| s.missed.as_str())
            .filter(|m| !m.is_empty())
            .min()
            .unwrap_or_default()
    }

    /// 「[Fable 5.2] When it goes by itself, and 0 for what does not.」
    pub fn goes_at(&self) -> u64 {
        if self.missed().is_empty() {
            secs(&self.due)
        } else {
            0
        }
    }

    /// 「[Opus 5.6] What goes once it is due, by id. An approval waits on the person's」
    /// 「[Opus 5.6] answer, and is never released for being due: what goes is the rest.」
    fn go_by_themselves(&self) -> Vec<String> {
        self.waiting
            .iter()
            .filter(|s| !s.approval() && s.missed.is_empty())
            .map(|s| s.id.clone())
            .collect()
    }

    /// 「[Opus 5.6] When something of it goes by itself. None where nothing of it does.」
    pub fn next_goes(&self) -> Option<u64> {
        let due = self.due_at();
        (due > 0 && !self.go_by_themselves().is_empty()).then_some(due)
    }
}

// "in truth there is always the Agent name,  and yes indeed that me a person, and in this case ROOT <-- so listen to it"
// "and if it was via a live-activity or via ag"
/// 「[Opus 5.5, Fable 5.2] Who let what waits go: a person, by the route they came in by, whether」
/// 「[Opus 5.5, Fable 5.2] they are root and where they pressed; or laye, as it was due.」
#[derive(Clone, Copy, Debug)]
pub struct By<'a> {
    pub route: &'a str,
    pub root: bool,
    /// 「[Opus 5.5, Fable 5.2] Where the press was made, as laye took it in. Empty where laye was」
    /// 「[Opus 5.5, Fable 5.2] not told: then nothing is said of it.」
    pub from: &'a str,
    due: bool,
}

/// 「[Opus 5.5, Fable 5.2] What laye is said as when it delivers what was due.」
const AS_IT_WAS_DUE: &str = "laye, as it was due";

impl By<'_> {
    /// 「[Opus 5.5, Fable 5.2] laye, delivering what was due: no person let it go.」
    pub fn due() -> By<'static> {
        By {
            route: AS_IT_WAS_DUE,
            root: false,
            from: "",
            due: true,
        }
    }
}

impl<'a> By<'a> {
    /// 「[Opus 5.5, Fable 5.2] A person who pressed: by their route, whether they are root, and」
    /// 「[Opus 5.5, Fable 5.2] where laye took the press in.」
    pub fn pressed(route: &'a str, root: bool, from: &'a str) -> Self {
        By {
            route,
            root,
            from,
            due: false,
        }
    }
}

impl<'a> From<&'a str> for By<'a> {
    /// 「[Opus 5.5, Fable 5.2] A person by their route alone: not root, and pressed laye was not told where.」
    fn from(route: &'a str) -> Self {
        By {
            route,
            root: false,
            from: "",
            due: false,
        }
    }
}

// "ROOT released this to you from the island: Weft said it at 11:25."
// "and if it was said the previous day or its a very old collect, it may be stated in it as well."
/// 「[Opus 5.5, Fable 5.2] When one thing was said, as the first line says it: the time, and the day」
/// 「[Opus 5.5, Fable 5.2] too when it is not the day it goes on. As it was stamped, where that reads」
/// 「[Opus 5.5, Fable 5.2] as no time.」
fn said_at(at: &str, now: u64) -> String {
    let (when, today) = (stamp(secs(at)), stamp(now));
    match (when.get(..10), when.get(11..16)) {
        (Some(day), Some(time)) if today.get(..10) == Some(day) => format!("at {time}"),
        (Some(day), Some(time)) => crate::governance::say("on-at", &[("day", day), ("time", time)]),
        _ => format!("at {at}"),
    }
}

// "and i still beliee that all of this can be said in one short sentence"
/// 「[Opus 5.5, Fable 5.2] Who let it go, where from, who said it and when: the one sentence what」
/// 「[Opus 5.5, Fable 5.2] goes begins with.」
fn let_go(waiting: &[Said], by: &By, now: u64) -> String {
    let mut line = if by.due {
        say("released-by-itself", &[])
    } else {
        let who = if by.root {
            crate::sessions::ROOT
        } else {
            by.route
        };
        let from = if by.from.is_empty() {
            String::new()
        } else {
            say("released-from", &[("from", by.from)])
        };
        together(" ", &[&say("released-by", &[("by", who)]), &from])
    };
    let mut names: Vec<&str> = Vec::new();
    for one in waiting {
        if !names.contains(&one.from.as_str()) {
            names.push(&one.from);
        }
    }
    let Some(first) = waiting.first() else {
        line.push('.');
        return line;
    };
    let when = said_at(&first.at, now);
    let who = match names.split_last() {
        Some((last, rest)) if !rest.is_empty() => crate::governance::say("and", &[("rest", &(rest.join(", ")).to_string()), ("last", last.as_ref())]),
        _ => first.from.clone(),
    };
    let said = if waiting.len() == 1 {
        "said-once"
    } else {
        "said-more-than-once"
    };
    together(
        ": ",
        &[&line, &say(said, &[("who", &who), ("when", &when)])],
    )
}

/// 「[Opus 5.5, Fable 5.2] Everything that goes, as the one thing said to the agent (QNTX `asOneThing`).」
fn as_one_thing(waiting: &[Said], by: &By, now: u64) -> String {
    let mut said = let_go(waiting, by, now);
    if waiting.iter().any(|s| s.edited) {
        said = together(" ", &[&said, &say("a-person-changed-some", &[])]);
    }
    said.push('\n');
    for one in waiting {
        let changed = if one.edited {
            format!(", {}", say("changed-by-a-person", &[]))
        } else {
            String::new()
        };
        said.push_str(&format!(
            "\n{}, {}{changed}:\n{}\n",
            one.from, one.at, one.says
        ));
    }
    said
}

/// Why what was said is not said to the agent now (QNTX `collectedSays`).
fn collected_says(called: &str, due: u64) -> String {
    say(
        "collected-not-said-now",
        &[("agent", called), ("due", &stamp(due))],
    )
}

pub struct Collections<'a, K: Store> {
    pub kept: &'a K,
    /// This laye's did:key: what it collects is under it.
    pub laye: &'a str,
}

/// What a person does to what waits for an agent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Act {
    /// Delivered now: the ids among it, or all; as the person wrote it, or as
    /// laye puts it together.
    Release {
        ids: Vec<String>,
        says: Option<String>,
        // "so, if i pdk fork Cumulus, the new session would be eligible to receive Cumulus's messages, even though it's name may not be Cumulus."
        /// 「[Fable 5.2] The agent it is delivered to in place of the one it waits for, by its」
        /// 「[Fable 5.2] did:key: a fork of it, of the same person.」
        into: Option<String>,
    },
    /// Nothing delivered before this moment.
    Hold { until: u64 },
    /// Passed to the next delivery: one more wait past when it was due.
    Later,
    /// Never delivered: one thing by its id, or all of it.
    Cancel { id: Option<String> },
    /// 「[Fable 5.2] The turns that ended, with what was answered, are seen: they go.」
    Dismiss,
    /// What one thing says, from now on.
    Edit { id: String, says: String },
    // "i expect to see your message in my live activity, and i can release it, edit it, deny it"
    /// 「[Opus 5.5] The option shown of the question being answered is the answer; where a label is」
    /// 「[Opus 5.5] named, only while it is the one shown.」
    Choose { label: Option<String> },
    /// 「[Opus 5.5] The next option of the question being answered is shown.」
    Next,
}

// "So, actually, I do think it would be better if agents could like retract something of theirs in a waking collection"
/// 「[Opus 5.6] What became of an agent's taking back what it said.」
pub enum TakenBack {
    /// 「[Opus 5.6] It waits no more: the Task as it is now.」
    Yes(Tasked),
    /// 「[Opus 5.6] The status it is refused with, and why.」
    No(u16, String),
}

/// One collection as laye keeps it: itself, where, and as it was when read.
struct Kept {
    c: Collected,
    key: String,
    revision: i64,
}

/// Whether an act that names no collection is this one's: one thing by its
/// id is where that thing waits, and anything else is every collection that
/// holds something.
fn touches(c: &Collected, act: &Act) -> bool {
    match act {
        Act::Edit { id, .. } | Act::Cancel { id: Some(id) } => {
            c.waiting.iter().any(|s| s.id == *id)
        }
        Act::Release { ids, .. } if !ids.is_empty() => {
            c.waiting.iter().any(|s| ids.contains(&s.id))
        }
        Act::Release { .. } | Act::Cancel { id: None } | Act::Hold { .. } | Act::Later => {
            !c.waiting.is_empty()
        }
        Act::Dismiss => !c.turning.is_empty(),
        Act::Choose { .. } | Act::Next => c.waiting.iter().any(|s| s.asked.is_some()),
    }
}

/// 「[Opus 5.5] Whether an act on a collection that holds a question is an act on that question:」
/// 「[Opus 5.5] a release chooses what is shown, an edit answers in the person's own words, and a」
/// 「[Opus 5.5] cancel denies it.」
fn answers_it(act: &Act) -> bool {
    matches!(
        act,
        Act::Choose { .. } | Act::Next | Act::Release { .. } | Act::Edit { .. } | Act::Cancel { .. }
    )
}

impl<K: Store> Collections<'_, K> {
    /// Where everything that waits for `did` was kept as one, before a
    /// collection was its own.
    fn as_one(&self, did: &str) -> String {
        format!("{COLLECTED}{}/{did}", self.laye)
    }

    fn key(&self, did: &str, id: &str) -> String {
        format!("{}/{id}", self.as_one(did))
    }

    /// What was kept as one for `did`, everything said to it together, taken
    /// apart into what each agent said: each its own from here on, with the
    /// time the whole had. Nothing that waited is lost, and it is done once.
    async fn apart(&self, did: &str) -> Result<(), String> {
        let one = self.as_one(did);
        let Some(kv) = self.kept.get(&one).await? else {
            return Ok(());
        };
        let whole: Collected = serde_json::from_slice(&kv.value)
            .map_err(|e| crate::governance::say("what-waits-for-does-not-read", &[("did", did), ("error", &e.to_string())]))?;
        let mut parts: Vec<Collected> = Vec::new();
        for said in &whole.waiting {
            match parts.iter_mut().find(|p| p.from_did == said.from_did) {
                Some(part) => part.waiting.push(said.clone()),
                None => parts.push(Collected {
                    id: fresh_id(),
                    from: said.from.clone(),
                    from_did: said.from_did.clone(),
                    waiting: vec![said.clone()],
                    ..whole.clone()
                }),
            }
        }
        // With nothing waiting it still says when the agent was last
        // delivered to, and what it was held to.
        if parts.is_empty() {
            parts.push(Collected {
                id: fresh_id(),
                ..whole.clone()
            });
        }
        let mut ops = vec![Op::Delete(one.clone())];
        for part in &mut parts {
            part.settle();
            // 「[Opus 5.6] Counted from its last delivery, which was before now: it never goes too soon.」
            let stays = part.stays(secs(&part.delivered));
            ops.push(Op::Put(self.key(did, &part.id), to_json(part)?, stays));
        }
        // Taken apart by another laye in between: it is apart either way.
        self.kept.txn(&[(&one, kv.mod_revision)], ops).await?;
        Ok(())
    }

    /// Every collection that waits for `did`.
    async fn of(&self, did: &str) -> Result<Vec<Kept>, String> {
        self.apart(did).await?;
        self.kept
            .under(&format!("{}/", self.as_one(did)))
            .await?
            .into_iter()
            .map(|(key, kv)| {
                serde_json::from_slice(&kv.value)
                    .map(|c| Kept {
                        c,
                        key: key.clone(),
                        revision: kv.mod_revision,
                    })
                    .map_err(|e| crate::governance::say("does-not-read", &[("key", &key.to_string()), ("error", &e.to_string())]))
            })
            .collect()
    }

    /// The collection `from_did` says into for `did`, or a new one: and when
    /// the agent was last delivered to, whichever collection it was from.
    async fn said_into(
        &self,
        did: &str,
        from_did: &str,
        from: &str,
    ) -> Result<(Collected, String, i64), String> {
        let kept = self.of(did).await?;
        let delivered = kept.iter().map(|k| secs(&k.c.delivered)).max().unwrap_or(0);
        Ok(match kept.into_iter().find(|k| k.c.from_did == from_did) {
            Some(k) => (k.c, k.key, k.revision),
            None => {
                let id = fresh_id();
                let key = self.key(did, &id);
                (
                    Collected {
                        id,
                        from: from.into(),
                        from_did: from_did.into(),
                        delivered: stamp(delivered),
                        ..Collected::default()
                    },
                    key,
                    0,
                )
            }
        })
    }

    /// The Task kept under id, when it is laye's.
    pub async fn task(&self, id: &str) -> Result<Option<Tasked>, String> {
        match self.kept.get(&format!("{TASKS}{id}")).await? {
            Some(kv) => serde_json::from_slice(&kv.value)
                .map(Some)
                .map_err(|e| crate::governance::say("task-does-not-read", &[("id", id), ("error", &e.to_string())])),
            None => Ok(None),
        }
    }

    /// 「[Opus 5.6] The Task `id`, taken back by the agent that said it, as long as it waits. What was let」
    /// 「[Opus 5.6] go is with the agent it was said to, and stays there. None is no Task of laye's.」
    pub async fn takes_back(
        &self,
        id: &str,
        from_did: &str,
        now: u64,
    ) -> Result<Option<TakenBack>, String> {
        for _ in 0..TRIES {
            let Some(tasked) = self.task(id).await? else {
                return Ok(None);
            };
            let is_it = |s: &Said| s.task == id;
            // 「[Opus 5.6] Let go into a fork that did not take it, it waits for the fork, not for whom the Task names.」
            let waits_for = self
                .all()
                .await?
                .into_iter()
                .find(|c| c.waiting.iter().any(is_it))
                .map(|c| c.did);
            let Some(did) = waits_for else {
                let says = self.task(id).await?.map_or(tasked.says, |t| t.says);
                return Ok(Some(TakenBack::No(
                    400,
                    crate::governance::say("it-waits-no-more-to-take-back", &[("says", &says)]),
                )));
            };
            // 「[Opus 5.6] Let go as this was read: it is read again.」
            let Some(Kept {
                c: mut held,
                key,
                revision,
            }) = self
                .of(&did)
                .await?
                .into_iter()
                .find(|k| k.c.waiting.iter().any(is_it))
            else {
                continue;
            };
            let Some(one) = held.waiting.iter().find(|s| is_it(s)).cloned() else {
                continue;
            };
            if one.from_did != from_did {
                return Ok(Some(TakenBack::No(
                    403,
                    crate::governance::say("only-who-said-it-takes-it-back", &[("from", &one.from)]),
                )));
            }
            held.waiting.retain(|s| !is_it(s));
            held.settle();
            let back = Tasked {
                state: "TASK_STATE_CANCELED".into(),
                says: say("taken-back", &[("from", &one.from)]),
                ..tasked
            };
            let ops = vec![
                Op::Put(key.clone(), to_json(&held)?, held.stays(now)),
                Op::Put(format!("{TASKS}{id}"), to_json(&back)?, back.stays()),
            ];
            if self.kept.txn(&[(&key, revision)], ops).await? {
                return Ok(Some(TakenBack::Yes(back)));
            }
        }
        Err(crate::governance::say(
            "tried-times-and-another-write-came-between",
            &[("tries", &TRIES.to_string())],
        ))
    }

    /// What `from` said to the agent `did`, called `called`, collected for it
    /// with what else `from` said to it, and the A2UI it said beside it. The
    /// Task it is, and when it is due.
    #[allow(clippy::too_many_arguments)]
    pub async fn collect(
        &self,
        did: &str,
        called: &str,
        from_did: &str,
        from: &str,
        says: &str,
        a2ui: &[Value],
        context: &str,
        whose: &Whose,
        now: u64,
    ) -> Result<Tasked, String> {
        // 「[Fable 5.2] An agent is one node's: what waits for it at another node's hand is」
        // 「[Fable 5.2] not added to, so what is released never goes to a node that does not run it.」
        if whose.node {
            for kept in self.of(did).await? {
                if kept.c.node && kept.c.node_did != whose.node_did {
                    return Err(crate::governance::say("is-the-agent-of-another-node-than", &[("called", called)]));
                }
            }
        }
        let task = task_id();
        let as_itself = crate::wire::as_itself(says);
        let as_said = if as_itself == says {
            String::new()
        } else {
            says.to_string()
        };
        for _ in 0..TRIES {
            let (mut held, key, revision) = self.said_into(did, from_did, from).await?;
            held.to = called.into();
            held.did = did.into();
            held.from = from.into();
            held.waiting.push(Said {
                from: from.into(),
                says: as_itself.clone(),
                at: stamp(now),
                task: task.clone(),
                id: fresh_id(),
                edited: false,
                from_did: from_did.into(),
                as_said: as_said.clone(),
                reach: None,
                admit: None,
                quiet: whose.quiet,
                a2ui: a2ui.to_vec(),
                asked: None,
                missed: String::new(),
            });
            if !whose.person.is_empty() {
                held.person = whose.person.clone();
            }
            held.handed |= whose.handed;
            held.node |= whose.node;
            if whose.node {
                held.node_did = whose.node_did.clone();
                held.node_name = whose.node_name.clone();
            }
            held.settle();
            let tasked = Tasked {
                id: task.clone(),
                context: context.into(),
                state: "TASK_STATE_INPUT_REQUIRED".into(),
                says: collected_says(called, held.due_at()),
                to: called.into(),
                did: did.into(),
            };
            let ops = vec![
                Op::Put(key.clone(), to_json(&held)?, held.stays(now)),
                Op::Put(format!("{TASKS}{task}"), to_json(&tasked)?, tasked.stays()),
            ];
            if self.kept.txn(&[(&key, revision)], ops).await? {
                return Ok(tasked);
            }
        }
        Err(crate::governance::say("what-waits-for-kept-changing-under-laye", &[("called", called)]))
    }

    /// Puts what a node asks its person to approve into their pack, in the
    /// collection of what that node asks the asker: once while the same ask
    /// waits there. Whether it was put.
    #[allow(clippy::too_many_arguments)]
    pub async fn lacked(
        &self,
        ask: &Ask,
        node: &str,
        asker_did: &str,
        asker: &str,
        person: &str,
        now: u64,
    ) -> Result<bool, String> {
        for _ in 0..TRIES {
            if self
                .of(asker_did)
                .await?
                .iter()
                .any(|k| k.c.waiting.iter().any(|s| ask.waits_in(s)))
            {
                return Ok(false);
            }
            let (mut held, mut key, revision) = self.said_into(asker_did, ask.peer(), node).await?;
            // 「[Opus 5.5] A collection the ask begins is named by the ask, not by chance:」
            // 「[Opus 5.5] refusals of the same ask at once all begin the same one, one of」
            // 「[Opus 5.5] them puts it, and the others find it waiting.」
            if revision == 0 {
                held.id = ask.id();
                key = self.key(asker_did, &held.id);
            }
            // 「[Opus 5.5] Whether it waits is read again from what the write is guarded」
            // 「[Opus 5.5] by: another may have put it since the look above.」
            if held.waiting.iter().any(|s| ask.waits_in(s)) {
                return Ok(false);
            }
            held.to = asker.into();
            held.did = asker_did.into();
            held.from = node.into();
            held.person = person.into();
            held.waiting.push(Said {
                from: node.into(),
                // 「[Opus 5.5] The node first, by name: a line cut short still says where it is from.」
                says: match ask {
                    Ask::Admit(a) => a.asks_on(node),
                    Ask::Reach(_) => format!("{node}: {asker} asks {}", ask.line()),
                },
                at: stamp(now),
                task: String::new(),
                id: fresh_id(),
                edited: false,
                from_did: ask.peer().into(),
                as_said: String::new(),
                reach: match ask {
                    Ask::Reach(r) => Some(r.clone()),
                    Ask::Admit(_) => None,
                },
                admit: match ask {
                    Ask::Admit(a) => Some(a.clone()),
                    Ask::Reach(_) => None,
                },
                quiet: false,
                a2ui: Vec::new(),
                asked: None,
                missed: String::new(),
            });
            held.settle();
            if self
                .kept
                .txn(
                    &[(&key, revision)],
                    vec![Op::Put(key.clone(), to_json(&held)?, held.stays(now))],
                )
                .await?
            {
                return Ok(true);
            }
        }
        Err(crate::governance::say("what-waits-for-kept-changing-under-laye", &[("called", asker)]))
    }

    /// Everything laye collected.
    pub async fn all(&self) -> Result<Vec<Collected>, String> {
        let prefix = format!("{COLLECTED}{}/", self.laye);
        self.kept
            .under(&prefix)
            .await?
            .into_iter()
            .map(|(key, kv)| {
                serde_json::from_slice(&kv.value).map_err(|e| crate::governance::say("does-not-read", &[("key", &key.to_string()), ("error", &e.to_string())]))
            })
            .collect()
    }

    /// A person acts on what waits for `did`: on the collection named, or,
    /// with none named, on each the act is of (touches), as whoever knows
    /// only the agent asks it. Each as it is afterwards.
    pub async fn act(
        &self,
        did: &str,
        collection: Option<&str>,
        act: &Act,
        by: impl Into<By<'_>>,
        now: u64,
    ) -> Result<Vec<Collected>, Error> {
        let by = by.into();
        let kept = self.of(did).await.map_err(|why| not_read(did, why))?;
        if kept.is_empty() {
            return Err(not_done(
                crate::governance::say("nothing-waits-for-at-this-laye", &[("did", did)]),
                "",
            ));
        }
        let mut ids: Vec<String> = kept
            .iter()
            .filter(|k| match collection {
                Some(id) => k.c.id == id,
                None => touches(&k.c, act),
            })
            .map(|k| k.c.id.clone())
            .collect();
        // A hold on an agent nothing waits for is kept where it was last
        // delivered to from.
        if ids.is_empty() && collection.is_none() && matches!(act, Act::Hold { .. } | Act::Later) {
            ids = kept.iter().map(|k| k.c.id.clone()).collect();
        }
        if ids.is_empty() {
            return Err(not_done(
                match collection {
                    Some(id) => crate::governance::say("no-collection-that-waits-for-is", &[("did", did), ("id", id)]),
                    None => crate::governance::say("nothing-that-waits-for-is-that", &[("did", did)]),
                },
                "",
            ));
        }
        let mut after = Vec::new();
        for id in ids {
            after.push(self.act_on_one(did, &id, act, &by, now).await?);
        }
        Ok(after)
    }

    /// The act, on one collection. What it is afterwards.
    async fn act_on_one(
        &self,
        did: &str,
        id: &str,
        act: &Act,
        by: &By<'_>,
        now: u64,
    ) -> Result<Collected, Error> {
        let person = by.route;
        for _ in 0..TRIES {
            let mut others = self.of(did).await.map_err(|why| not_read(did, why))?;
            let Some(at) = others.iter().position(|k| k.c.id == id) else {
                return Err(not_done(
                    crate::governance::say("no-collection-that-waits-for-is", &[("did", did), ("id", id)]),
                    "",
                ));
            };
            let Kept {
                c: mut held,
                key,
                revision,
            } = others.swap_remove(at);
            let mut ops = Vec::new();
            let mut unchanged: Vec<(String, i64)> = vec![(key.clone(), revision)];
            let asked_at = held.waiting.iter().position(|s| s.asked.is_some());
            match act {
                _ if asked_at.is_some() && answers_it(act) => {
                    ops.extend(
                        self.answer(&mut held, asked_at.unwrap_or_default(), act, by, now)
                            .await?,
                    );
                }
                Act::Choose { .. } | Act::Next => {
                    return Err(not_done(
                        crate::governance::say("nothing-that-waits-for-asks-a-question", &[("to", &held.to.to_string())]),
                        "",
                    ));
                }
                // 「[Fable 5.2] Held to a time, what its agent did not take goes by itself again, then.」
                Act::Hold { .. } | Act::Later => {
                    held.held_until = stamp(match act {
                        Act::Hold { until } => *until,
                        _ => held.due_at().max(now) + wait(),
                    });
                    for one in &mut held.waiting {
                        one.missed.clear();
                    }
                }
                Act::Dismiss => {
                    if held.turning.is_empty() {
                        return Err(not_done(
                            crate::governance::say("no-turn-of-has-ended-to-dismiss", &[("to", &held.to.to_string())]),
                            "",
                        ));
                    }
                    // "im seeing the room wake one"
                    // "and i cant get rid of it"
                    //
                    // 「[Opus 5.6] A node that ends while the turn runs never says how it ended, so a turn」
                    // 「[Opus 5.6] that runs is dismissed as well: after those that ended, which are seen first.」
                    if held.turning.iter().any(|t| !t.ended.is_empty()) {
                        held.turning.retain(|t| t.ended.is_empty());
                    } else {
                        held.turning.clear();
                    }
                }
                Act::Edit { id, says } => {
                    let one = held
                        .waiting
                        .iter_mut()
                        .find(|s| s.id == *id)
                        .ok_or_else(|| {
                            not_done(crate::governance::say("nothing-that-waits-for-is", &[("to", &held.to.to_string()), ("id", &id.to_string())]), "")
                        })?;
                    one.says = says.clone();
                    one.edited = true;
                }
                Act::Cancel { id } => {
                    let gone: Vec<Said> = match id {
                        Some(id) => held
                            .waiting
                            .iter()
                            .filter(|s| s.id == *id)
                            .cloned()
                            .collect(),
                        None => held.waiting.clone(),
                    };
                    if gone.is_empty() {
                        return Err(not_done(
                            crate::governance::say("nothing-that-waits-for-is-that", &[("did", &held.to.to_string())]),
                            "",
                        ));
                    }
                    held.waiting.retain(|s| !gone.contains(s));
                    for one in gone.iter().filter(|s| !s.task.is_empty()) {
                        ops.push(
                            self.task_now(
                                one,
                                &held,
                                "TASK_STATE_CANCELED",
                                &say("cancelled", &[("by", person)]),
                            )
                            .await
                            .map_err(|why| not_written(&held.to, why))?,
                        );
                    }
                }
                Act::Release { ids, says, into } => {
                    let going: Vec<Said> = held
                        .waiting
                        .iter()
                        .filter(|s| ids.is_empty() || ids.contains(&s.id))
                        .cloned()
                        .collect();
                    if going.is_empty() {
                        return Err(not_done(
                            crate::governance::say("nothing-that-waits-for-is-among-those", &[("to", &held.to.to_string())]),
                            "",
                        ));
                    }
                    if let Some(into) = into.as_deref().filter(|into| *into != did) {
                        ops.extend(
                            self.delivered_into(&mut held, into, &going, says.as_deref(), by, now)
                                .await?,
                        );
                    } else {
                        ops.extend(
                            self.delivered(&mut held, &going, says.as_deref(), by, now)
                                .await
                                .map_err(|why| not_written(&held.to, why))?,
                        );
                        // "Agents cant wake Agents willy nilly"
                        // 「[Fable 5.2] The agent was delivered to: nothing else that waits for」
                        // 「[Fable 5.2] it is due sooner than the wait after this.」
                        for mut other in others {
                            other.c.delivered = stamp(now);
                            other.c.settle();
                            ops.push(Op::Put(
                                other.key.clone(),
                                to_json(&other.c).map_err(|why| not_written(&other.c.to, why))?,
                                other.c.stays(now),
                            ));
                            unchanged.push((other.key, other.revision));
                        }
                    }
                }
            }
            held.settle();
            ops.push(Op::Put(
                key.clone(),
                to_json(&held).map_err(|why| not_written(&held.to, why))?,
                held.stays(now),
            ));
            let unchanged: Vec<(&str, i64)> =
                unchanged.iter().map(|(k, r)| (k.as_str(), *r)).collect();
            if self
                .kept
                .txn(&unchanged, ops)
                .await
                .map_err(|why| not_written(&held.to, why))?
            {
                return Ok(held);
            }
        }
        Err(not_done(
            crate::governance::say("what-waits-for-kept-changing-under-laye", &[("called", did)]),
            crate::governance::say("tried-times-and-another-write-came-between", &[("tries", &TRIES.to_string())]),
        ))
    }

    /// 「[Opus 5.5] A person's act on the question held at `at`: the next option shown, an answer, or」
    /// 「[Opus 5.5] the question denied. Once every question is answered, or it is denied, it is no」
    /// 「[Opus 5.5] longer held, and what became of it is kept where the session asks (ASKED).」
    async fn answer(
        &self,
        held: &mut Collected,
        at: usize,
        act: &Act,
        by: &By<'_>,
        now: u64,
    ) -> Result<Vec<Op>, Error> {
        let to = held.to.clone();
        let none = || not_done(crate::governance::say("nothing-that-waits-for-asks-a-question", &[("to", &to.to_string())]), "");
        let one = held.waiting.get_mut(at).ok_or_else(none)?;
        let id = one.id.clone();
        let asked = one.asked.as_mut().ok_or_else(none)?;
        let shown = asked.choice().map(|c| c.label.clone()).unwrap_or_default();
        let denied = match act {
            Act::Next => {
                let options = asked.question().map_or(0, |q| q.options.len());
                if options > 0 {
                    asked.shown = (asked.shown + 1) % options;
                }
                return Ok(Vec::new());
            }
            // 「[Opus 5.5] What was chosen is answered, as it was drawn where it was pressed: on the」
            // 「[Opus 5.5] island the option it showed, in the App any of the options.」
            Act::Choose { label: Some(label) } => {
                let chosen = asked.chosen(label).map_err(|why| not_done(why, ""))?;
                asked.answers.push(chosen);
                false
            }
            Act::Choose { label: None } | Act::Release { .. } => {
                asked.answers.push(shown);
                false
            }
            Act::Edit { id: edited, .. } if *edited != id => {
                return Err(not_done(
                    crate::governance::say("nothing-that-waits-for-is", &[("to", &to.to_string()), ("id", &edited.to_string())]),
                    "",
                ));
            }
            Act::Edit { says, .. } => {
                asked.answers.push(says.trim().to_string());
                one.edited = true;
                false
            }
            _ => true,
        };
        asked.shown = 0;
        if !denied && let Some(next) = asked.question() {
            one.says = next.question.clone();
            return Ok(Vec::new());
        }
        let who = if by.root {
            crate::sessions::ROOT.to_string()
        } else {
            by.route.to_string()
        };
        let answered = Answered {
            did: held.did.clone(),
            state: if denied { "denied" } else { "answered" }.into(),
            answers: if denied {
                serde_json::Map::new()
            } else {
                asked.answered()
            },
            by: who.clone(),
            at: stamp(now),
        };
        held.waiting.remove(at);
        Ok(vec![Op::Put(
            format!("{ASKED}{id}"),
            to_json(&answered).map_err(|why| not_written(&to, why))?,
            Stays::For(A_WEEK),
        )])
    }

    // "it arrives to me on my phone / via laye / as a live activity / and i answer from my phone"
    /// 「[Opus 5.5] A session asks its person: the questions wait for them in a collection of」
    /// 「[Opus 5.5] their own, never released by itself. The id the session asks after them by.」
    pub async fn ask(
        &self,
        did: &str,
        called: &str,
        person: &str,
        asked: Asked,
        now: u64,
    ) -> Result<String, String> {
        let said = fresh_id();
        let mut held = Collected {
            id: fresh_id(),
            from: called.into(),
            from_did: did.into(),
            to: called.into(),
            did: did.into(),
            person: person.into(),
            waiting: vec![Said {
                from: called.into(),
                says: asked
                    .question()
                    .map(|q| q.question.clone())
                    .unwrap_or_default(),
                at: stamp(now),
                id: said.clone(),
                from_did: did.into(),
                asked: Some(asked),
                ..Said::default()
            }],
            ..Collected::default()
        };
        held.settle();
        let key = self.key(did, &held.id);
        if self
            .kept
            .txn(&[(&key, 0)], vec![Op::Put(key.clone(), to_json(&held)?, held.stays(now))])
            .await?
        {
            return Ok(said);
        }
        Err(crate::governance::say("was-kept-already", &[("key", &key.to_string())]))
    }

    /// 「[Opus 5.5] What became of the question `id` that `did` asked: what is kept of it once」
    /// 「[Opus 5.5] answered or denied, else how far its person is in answering it. None is no」
    /// 「[Opus 5.5] question `did` asked.」
    pub async fn asked_now(&self, did: &str, id: &str) -> Result<Option<Value>, String> {
        if let Some(kv) = self.kept.get(&format!("{ASKED}{id}")).await? {
            let answered: Answered = serde_json::from_slice(&kv.value)
                .map_err(|e| crate::governance::say("does-not-read-2", &[("asked", ASKED), ("id", id), ("error", &e.to_string())]))?;
            return Ok((answered.did == did).then(|| json!(answered)));
        }
        for k in self.of(did).await? {
            let Some(asked) = k
                .c
                .waiting
                .iter()
                .find(|s| s.id == id)
                .and_then(|s| s.asked.as_ref())
            else {
                continue;
            };
            return Ok(Some(json!({
                "state": "waiting",
                "answered": asked.answers.len(),
                "of": asked.questions.len(),
                "shown": asked.choice().map(|c| c.label.clone()).unwrap_or_default(),
            })));
        }
        Ok(None)
    }

    /// 「[Opus 5.6] What the person answered the question `id` of `did` with, one after another where it was more.」
    /// 「[Opus 5.6] None where they gave no answer, or its terminal did.」
    pub async fn answer_of(&self, did: &str, id: &str) -> Result<Option<String>, String> {
        let Some(kv) = self.kept.get(&format!("{ASKED}{id}")).await? else {
            return Ok(None);
        };
        let answered: Answered = serde_json::from_slice(&kv.value)
            .map_err(|e| crate::governance::say("does-not-read-2", &[("asked", ASKED), ("id", id), ("error", &e.to_string())]))?;
        if answered.did != did || answered.state != "answered" || answered.by == ITS_TERMINAL {
            return Ok(None);
        }
        let given: Vec<&str> = answered.answers.values().filter_map(Value::as_str).collect();
        Ok(Some(given.join(", ")))
    }

    /// 「[Opus 5.5] The collection that holds the question `id` `did` asks, while it waits.」
    pub async fn asking(&self, did: &str, id: &str) -> Result<Option<Collected>, String> {
        Ok(self
            .of(did)
            .await?
            .into_iter()
            .map(|k| k.c)
            .find(|c| c.waiting.iter().any(|s| s.id == id && s.asked.is_some())))
    }

    // "why is it possible for the quiz to wait for me for longer than 5h? think about that"
    /// 「[Opus 5.5] The question `id` was answered where the session waits, its terminal, before its」
    /// 「[Opus 5.5] person answered it here: it no longer waits on them, and what became of it is kept as」
    /// 「[Opus 5.5] any answer is. Whether `did` asked it still.」
    pub async fn asked_here(
        &self,
        did: &str,
        id: &str,
        answers: serde_json::Map<String, Value>,
        now: u64,
    ) -> Result<bool, String> {
        for _ in 0..TRIES {
            let Some(mut k) = self
                .of(did)
                .await?
                .into_iter()
                .find(|k| k.c.waiting.iter().any(|s| s.id == id && s.asked.is_some()))
            else {
                return Ok(false);
            };
            k.c.waiting.retain(|s| s.id != id);
            let answered = Answered {
                did: did.into(),
                state: if answers.is_empty() { "denied" } else { "answered" }.into(),
                answers: answers.clone(),
                by: ITS_TERMINAL.into(),
                at: stamp(now),
            };
            let mut ops = vec![Op::Put(format!("{ASKED}{id}"), to_json(&answered)?, Stays::For(A_WEEK))];
            ops.push(if k.c.waiting.is_empty() && k.c.turning.is_empty() {
                Op::Delete(k.key.clone())
            } else {
                Op::Put(k.key.clone(), to_json(&k.c)?, k.c.stays(now))
            });
            if self.kept.txn(&[(&k.key, k.revision)], ops).await? {
                return Ok(true);
            }
        }
        Err(crate::governance::say("what-asks-kept-changing-under-laye", &[("did", did)]))
    }

    /// What going takes out of held, delivered: news on the row of the person
    /// the agent speaks for, and each Task it was said as working until the
    /// agent takes it.
    async fn delivered(
        &self,
        held: &mut Collected,
        going: &[Said],
        says: Option<&str>,
        by: &By<'_>,
        now: u64,
    ) -> Result<Vec<Op>, String> {
        // The node's own agent is the person's the node named; any other is
        // the person its key speaks for.
        let person = if held.node && !held.person.is_empty() {
            held.person.clone()
        } else {
            self.person_of_agent(&held.did).await?
        };
        // A tmux range carries an item's id on the row, and holds 15 bytes
        // (QNTX statusline rangeLimit): longer, it comes back naming nothing.
        let id = format!("l{}", fresh_id().get(..14).unwrap_or_default());
        let news = News {
            id: id.clone(),
            for_person: person,
            name: format!("{} to {}", by.route, held.to),
            note: says.map_or_else(|| as_one_thing(going, by, now), str::to_string),
            to: held.to.clone(),
            did: held.did.clone(),
            from: by.route.into(),
            tasks: going
                .iter()
                .map(|s| s.task.clone())
                .filter(|t| !t.is_empty())
                .collect(),
            until: now + ON_THE_ROW,
            node: held.node,
            node_did: held.node_did.clone(),
            said: match (says, going) {
                // 「[Fable 5.2] As its person last wrote it.」
                (Some(says), [one]) => vec![Said {
                    says: says.into(),
                    edited: true,
                    ..one.clone()
                }],
                _ => going.to_vec(),
            },
            laye: self.laye.into(),
            not_yet: BTreeMap::new(),
        };
        // 「[Fable 5.2] Only where a node runs the turn and says how it ended (turned): anything else」
        // 「[Fable 5.2] would stand as running with nobody to say it ended.」
        if held.node && !news.tasks.is_empty() {
            held.turning.push(Turning {
                tasks: news.tasks.clone(),
                says: going.first().map(|s| s.says.clone()).unwrap_or_default(),
                since: stamp(now),
                ..Turning::default()
            });
        }
        let mut ops = vec![Op::Put(
            format!("{NEWS}{id}"),
            to_json(&news)?,
            news.stays(now),
        )];
        // 「[Opus 5.6] What a node asks has no Task. Two of them wrote the same key in one」
        // 「[Opus 5.6] transaction, which etcd refuses.」
        for one in going.iter().filter(|s| !s.task.is_empty()) {
            ops.push(
                self.task_now(
                    one,
                    held,
                    "TASK_STATE_WORKING",
                    &say("delivered", &[("agent", &held.to)]),
                )
                .await?,
            );
        }
        held.waiting.retain(|s| !going.contains(s));
        held.delivered = stamp(now);
        held.held_until = String::new();
        held.failing_since = String::new();
        held.tries = 0;
        held.failure = String::new();
        Ok(ops)
    }

    // "so, if i pdk fork Cumulus, the new session would be eligible to receive Cumulus's messages, even though it's name may not be Cumulus."
    /// 「[Fable 5.2] What waits for one agent, delivered to another of the same person. The one it」
    /// 「[Fable 5.2] was said to is not delivered to: when it last was, and what else waits, stands.」
    /// 「[Fable 5.2] laye does not know a fork from another agent of the person's: which it is, the」
    /// 「[Fable 5.2] person says by where they press.」
    async fn delivered_into(
        &self,
        held: &mut Collected,
        into: &str,
        going: &[Said],
        says: Option<&str>,
        by: &By<'_>,
        now: u64,
    ) -> Result<Vec<Op>, Error> {
        if held.node {
            return Err(not_done(
                crate::governance::say("what-waits-for-is-its-nodes-to", &[("to", &held.to.to_string())]),
                crate::governance::say("a-nodes-own-agent-has-no-fork", &[]),
            ));
        }
        let read = |why| not_read(into, why);
        let whose = self.person_of_agent(&held.did).await.map_err(read)?;
        let theirs = self.person_of_agent(into).await.map_err(read)?;
        if !people::same(self.kept, &whose, &theirs)
            .await
            .map_err(read)?
        {
            return Err(not_done(
                crate::governance::say("what-waits-for-is-not-released-into", &[("to", &held.to.to_string()), ("said", into)]),
                crate::governance::say("they-are-not-one-persons-agents", &[]),
            ));
        }
        let mut to = Collected {
            to: self.called(into).await.map_err(read)?,
            did: into.into(),
            waiting: going.to_vec(),
            person: theirs,
            ..Collected::default()
        };
        let ops = self
            .delivered(&mut to, going, says, by, now)
            .await
            .map_err(|why| not_written(&to.to, why))?;
        held.waiting.retain(|s| !going.contains(s));
        Ok(ops)
    }

    async fn task_now(
        &self,
        one: &Said,
        held: &Collected,
        state: &str,
        says: &str,
    ) -> Result<Op, String> {
        let mut tasked = self.task(&one.task).await?.unwrap_or(Tasked {
            id: one.task.clone(),
            context: String::new(),
            state: String::new(),
            says: String::new(),
            to: held.to.clone(),
            did: held.did.clone(),
        });
        tasked.state = state.into();
        tasked.says = says.into();
        let stays = tasked.stays();
        Ok(Op::Put(format!("{TASKS}{}", one.task), to_json(&tasked)?, stays))
    }

    // "i want things that are overdue like that to still end up in ag for me to release when i start that session again, i can decide for myself for each of those due ones if i still want it or not."
    /// 「[Fable 5.2] What its agent did not take in the time it stood on the row waits for that」
    /// 「[Fable 5.2] agent again, said to be overdue. What a node is handed is the node's, and stays.」
    /// 「[Fable 5.2] C delivers nothing for being due, and has this done as a row is read. How many」
    /// 「[Fable 5.2] deliveries wait again, and why any does not.」
    pub async fn waits_again(&self, now: u64) -> (usize, Vec<String>) {
        self.waits_again_but(now, &|_| false).await
    }

    // "make it so the system cannot lie"
    /// 「[Opus 5.6] But for each that `has` says is with its agent, which etcd does not have yet: asked of each」
    /// 「[Opus 5.6] just before it would wait again.」
    async fn waits_again_but(
        &self,
        now: u64,
        has: &(dyn Fn(&str) -> bool + Send + Sync),
    ) -> (usize, Vec<String>) {
        let mut again = 0;
        let mut failed = Vec::new();
        let all = match self.kept.under(NEWS).await {
            Ok(all) => all,
            Err(why) => return (0, vec![why]),
        };
        for (key, kv) in all {
            let mut news: News = match serde_json::from_slice(&kv.value) {
                Ok(news) => news,
                Err(e) => {
                    failed.push(format!("{key} does not read: {e}"));
                    continue;
                }
            };
            if news.node
                || news.laye != self.laye
                || news.until > now
                || news.said.is_empty()
                || has(&news.id)
            {
                continue;
            }
            // "and keeps approved items in the waiting list,"
            // 「[Opus 5.6] What its person approved is done, and does not ask them again.」
            news.said.retain(|s| !s.approval());
            if news.said.is_empty() {
                let gone = vec![Op::Delete(key.clone())];
                if let Err(why) = self.kept.txn(&[(&key, kv.mod_revision)], gone).await {
                    failed.push(format!("{}: {why}", news.to));
                }
                continue;
            }
            match self.back(&key, kv.mod_revision, &news).await {
                Ok(()) => again += 1,
                Err(why) => failed.push(format!("{}: {why}", news.to)),
            }
        }
        (again, failed)
    }

    async fn back(&self, at: &str, read: i64, news: &News) -> Result<(), String> {
        let Some(first) = news.said.first() else {
            return Ok(());
        };
        for _ in 0..TRIES {
            let (mut held, key, revision) =
                self.said_into(&news.did, &first.from_did, &first.from).await?;
            held.to = news.to.clone();
            held.did = news.did.clone();
            held.from = first.from.clone();
            if held.person.is_empty() {
                held.person = news.for_person.clone();
            }
            let missed = stamp(news.until.saturating_sub(ON_THE_ROW));
            let mut waiting: Vec<Said> = news
                .said
                .iter()
                .cloned()
                .map(|s| Said {
                    missed: missed.clone(),
                    ..s
                })
                .collect();
            let mut ops = vec![Op::Delete(at.to_string())];
            for one in &waiting {
                if !one.task.is_empty() {
                    ops.push(
                        self.task_now(
                            one,
                            &held,
                            "TASK_STATE_INPUT_REQUIRED",
                            &say("not-taken", &[("agent", &news.to)]),
                        )
                        .await?,
                    );
                }
            }
            waiting.append(&mut held.waiting);
            held.waiting = waiting;
            held.settle();
            ops.push(Op::Put(key.clone(), to_json(&held)?, held.stays(news.until)));
            if self.kept.txn(&[(at, read), (&key, revision)], ops).await? {
                return Ok(());
            }
            // 「[Fable 5.2] Taken as this was read: it waits for nobody any more.」
            match self.kept.get(at).await? {
                Some(kv) if kv.mod_revision == read => {}
                _ => return Ok(()),
            }
        }
        Err(crate::governance::say("what-waits-for-it-kept-changing-under", &[]))
    }

    /// Delivers what is due now, for every agent something waits for here.
    pub async fn deliver_due(&self, now: u64) -> Vec<String> {
        self.deliver_due_but(now, &|_| false).await
    }

    /// 「[Opus 5.6] The same, by a laye that knows of what is with its agent before etcd does: `has`, by id.」
    pub async fn deliver_due_but(
        &self,
        now: u64,
        has: &(dyn Fn(&str) -> bool + Send + Sync),
    ) -> Vec<String> {
        let (_, mut failed) = self.waits_again_but(now, has).await;
        let all = match self.all().await {
            Ok(all) => all,
            Err(why) => {
                failed.push(why);
                return failed;
            }
        };
        for held in all {
            if let Err(why) = self.deliver_if_due(&held, now).await {
                failed.push(why);
            }
        }
        failed
    }

    // "It releases by itself. Everything A said reaches agent B."
    /// 「[Opus 5.6] The one collection, delivered where it is due now. Whether it was, or why it was not.」
    pub async fn deliver_if_due(&self, held: &Collected, now: u64) -> Result<bool, String> {
        let due = held.due_at();
        if due == 0 || now < due {
            return Ok(false);
        }
        let ids = held.go_by_themselves();
        if ids.is_empty() {
            return Ok(false);
        }
        let release = Act::Release {
            ids,
            says: None,
            into: None,
        };
        // 「[Opus 5.6] One kept before a collection was its own has no id: it is」
        // 「[Opus 5.6] taken apart, and what was due of it goes by what it is.」
        let collection = (!held.id.is_empty()).then_some(held.id.as_str());
        if let Err(failure) = self
            .act(&held.did, collection, &release, By::due(), now)
            .await
        {
            // 「[Opus 5.6] Kept with what waits, as QNTX keeps a failure (failedToDeliver).」
            let why = format!("{}: {}", failure.title(), failure.why());
            self.failed(&held.did, &held.id, &why, now).await;
            return Err(format!("{}: {why}", held.to));
        }
        Ok(true)
    }

    async fn failed(&self, did: &str, id: &str, why: &str, now: u64) {
        let Ok(kept) = self.of(did).await else {
            return;
        };
        for Kept {
            c: mut held,
            key,
            revision,
        } in kept.into_iter().filter(|k| id.is_empty() || k.c.id == id)
        {
            if held.failing_since.is_empty() {
                held.failing_since = stamp(now);
            }
            held.tries += 1;
            held.failure = why.into();
            if let Ok(value) = to_json(&held)
                && let Err(e) = self
                    .kept
                    .txn(&[(&key, revision)], vec![Op::Put(key.clone(), value, held.stays(now))])
                    .await
            {
                eprintln!("laye-front: that delivering to {did} failed was not kept: {e}");
            }
        }
    }

    // "but what ChatGPT or anyone should receive is an easy way to check later what the result is no?"
    //
    /// 「[Fable 5.2] How the turn a released say became stands or ended, as the node that ran」
    /// 「[Fable 5.2] it says: kept on the say's own Task, so whoever said it asks after that」
    /// 「[Fable 5.2] one Task and is told what came of it. Whether laye keeps such a Task.」
    pub async fn turned(
        &self,
        id: &str,
        state: &str,
        says: &str,
        now: u64,
    ) -> Result<bool, String> {
        let Some(mut tasked) = self.task(id).await? else {
            return Ok(false);
        };
        tasked.state = state.into();
        tasked.says = says.into();
        self.kept
            .txn(
                &[],
                vec![Op::Put(format!("{TASKS}{id}"), to_json(&tasked)?, tasked.stays())],
            )
            .await?;
        // 「[Fable 5.2] The release this Task was part of ended here: it stands with what the agent answered.」
        if state != "TASK_STATE_WORKING" && state != "TASK_STATE_SUBMITTED" {
            let runs = |t: &Turning| t.ended.is_empty() && t.tasks.iter().any(|task| task == id);
            for _ in 0..TRIES {
                let Some(mut kept) = self
                    .of(&tasked.did)
                    .await?
                    .into_iter()
                    .find(|k| k.c.turning.iter().any(runs))
                else {
                    break;
                };
                for turn in kept.c.turning.iter_mut().filter(|t| runs(t)) {
                    turn.ended = stamp(now);
                    turn.state = state.into();
                    turn.answered = says.chars().take(ANSWER_KEPT).collect();
                }
                kept.c.without_gone(now);
                if self
                    .kept
                    .txn(
                        &[(&kept.key, kept.revision)],
                        vec![Op::Put(kept.key.clone(), to_json(&kept.c)?, kept.c.stays(now))],
                    )
                    .await?
                {
                    break;
                }
            }
        }
        Ok(true)
    }

    /// 「[Fable 5.2] Whether laye admitted `did`: a key laye takes admitted it, at /auth/admit.」
    pub async fn admitted(&self, did: &str) -> Result<bool, String> {
        Ok(self.kept.get(&format!("/admitted/{did}")).await?.is_some())
    }

    /// The person an agent's key speaks for: the key that admitted it, which a
    /// person said yes to.
    pub async fn person_of_agent(&self, did: &str) -> Result<String, String> {
        if let Ok(kept) = self.of(did).await
            && let Some(person) = kept.into_iter().map(|k| k.c.person).find(|p| !p.is_empty())
        {
            return Ok(person);
        }
        let admitted = self
            .kept
            .get(&format!("/admitted/{did}"))
            .await?
            .ok_or_else(|| {
                crate::governance::say("is-not-admitted-at-laye-so-laye", &[("did", did)])
            })?;
        let by = serde_json::from_slice::<Value>(&admitted.value)
            .ok()
            .and_then(|v| v.get("by").and_then(Value::as_str).map(str::to_string))
            .ok_or_else(|| crate::governance::say("the-admission-of-names-no-key-that", &[("did", did)]))?;
        self.person_of_key(&by).await?.ok_or_else(|| {
            crate::governance::say("no-person-said-yes-at-laye-to", &[("by", &by.to_string()), ("did", did)])
        })
    }

    // "and we should not show did's the way you show them now"
    // "why not show the name"
    //
    /// What an agent is called where it is shown: the name it holds; else
    /// the label it was admitted under; else the person whose key it is, by
    /// their name; its DID only when laye knows none of these.
    pub async fn called(&self, did: &str) -> Result<String, String> {
        if let Some(named) = self.kept.get(&format!("/named/{did}")).await? {
            let at = String::from_utf8_lossy(&named.value).into_owned();
            if let Some(held) = self.kept.get(&at).await? {
                let name = serde_json::from_slice::<Value>(&held.value)
                    .ok()
                    .and_then(|v| v.get("name").and_then(Value::as_str).map(str::to_string))
                    .filter(|n| !n.is_empty());
                if let Some(name) = name {
                    return Ok(name);
                }
            }
        }
        if let Some(admitted) = self.kept.get(&format!("/admitted/{did}")).await? {
            let label = serde_json::from_slice::<Value>(&admitted.value)
                .ok()
                .and_then(|v| v.get("label").and_then(Value::as_str).map(str::to_string))
                .filter(|l| !l.trim().is_empty());
            if let Some(label) = label {
                return Ok(label);
            }
        }
        if let Some(yes) = self.yes_of(did).await?
            && let Some(shown) = self
                .kept
                .get(&format!("{PEOPLE}{}", yes.shown_by()))
                .await?
            && let Some(name) = serde_json::from_slice::<Value>(&shown.value)
                .ok()
                .and_then(|v| v.get("name").and_then(Value::as_str).map(str::to_string))
                .filter(|n| !n.is_empty())
        {
            return Ok(name);
        }
        Ok(did.to_string())
    }

    /// The person a key is: said yes to itself, or admitted by a key that was.
    pub async fn person_of_key(&self, did: &str) -> Result<Option<String>, String> {
        Ok(self.yes_of(did).await?.map(|yes| yes.person))
    }

    /// 「[Opus 5.5] The yes a key stands on: said to itself, or to the key that admitted it.」
    async fn yes_of(&self, did: &str) -> Result<Option<devices::Yes>, String> {
        if let Some(yes) = devices::whose(self.kept, did).await? {
            return Ok(Some(yes));
        }
        let Some(admitted) = self.kept.get(&format!("/admitted/{did}")).await? else {
            return Ok(None);
        };
        let Some(by) = serde_json::from_slice::<Value>(&admitted.value)
            .ok()
            .and_then(|v| v.get("by").and_then(Value::as_str).map(str::to_string))
        else {
            return Ok(None);
        };
        devices::whose(self.kept, &by).await
    }

    /// 「[Fable 5.2] What this laye let go and its agent has not taken yet: on a row still.」
    pub async fn on_the_row(&self, now: u64) -> Result<Vec<News>, String> {
        let mut still = Vec::new();
        for (key, kv) in self.kept.under(NEWS).await? {
            let news: News = serde_json::from_slice(&kv.value)
                .map_err(|e| crate::governance::say("does-not-read", &[("key", &key.to_string()), ("error", &e.to_string())]))?;
            if news.until > now && (news.laye.is_empty() || news.laye == self.laye) {
                still.push(news);
            }
        }
        Ok(still)
    }

    /// What stands on a person's row now, as the row draws it.
    // "we need to move on to completely using NATS"
    /// 「[Fable 5.2] `carried`: this laye puts what is released on NATS (laye-front, carried.rs), and」
    /// 「[Fable 5.2] the row says of each such item that it comes that way. A mycelia that takes from」
    /// 「[Fable 5.2] NATS draws it and hands it on from NATS alone; one that does not, from the row.」
    pub async fn row(&self, person: &str, now: u64, carried: bool) -> Result<Vec<Value>, String> {
        let mut items = Vec::new();
        let mut humans = people::Humans::of(self.kept);
        for (key, kv) in self.kept.under(NEWS).await? {
            let news: News = serde_json::from_slice(&kv.value)
                .map_err(|e| crate::governance::say("does-not-read", &[("key", &key.to_string()), ("error", &e.to_string())]))?;
            if news.until > now && humans.same(&news.for_person, person).await? {
                let mut item = if carried && !news.node {
                    json!({ "id": news.id, "name": news.name, "note": news.note, "symbol": WELL, "over": "nats" })
                } else {
                    json!({ "id": news.id, "name": news.name, "note": news.note, "symbol": WELL })
                };
                // 「[Opus 5.6] Beside the note and not in it: the note is what is said to the agent.」
                if let (Some(why), Some(item)) = (news.not_with_its_agent(now), item.as_object_mut()) {
                    item.insert("not_yet".into(), why.into());
                }
                items.push(item);
            }
        }
        Ok(items)
    }

    /// The whole of a news item, to its agent or to the person whose row it is
    /// on; the agent asking is it received. None when it is no news of laye's,
    /// or not the asker's.
    pub async fn detail(
        &self,
        id: &str,
        asker: &str,
        person: Option<&str>,
    ) -> Result<Option<Value>, String> {
        let key = format!("{NEWS}{id}");
        let mut told = None;
        loop {
            let Some(kv) = self.kept.get(&key).await? else {
                return Ok(told);
            };
            let news: News =
                serde_json::from_slice(&kv.value).map_err(|e| crate::governance::say("does-not-read", &[("key", &key.to_string()), ("error", &e.to_string())]))?;
            if asker != news.did {
                let theirs = match person {
                    Some(person) => people::same(self.kept, &news.for_person, person).await?,
                    None => false,
                };
                return Ok(if theirs { Some(news.detail()) } else { told });
            }
            told = Some(news.detail());
            // "A SESSION THATS SENDING TO ANOTHER SESSION BY NAME IS TOLD ABOUT THE MESSAGE BEING RECEIVED OR NOT"
            // 「[Opus 5.6] Where a laye wrote on it meanwhile (not_yet), its agent has it all the same: nothing」
            // 「[Opus 5.6] else would mark it, and its person would be asked again.」
            if self.has_it(&key, kv.mod_revision, &news).await? {
                return Ok(told);
            }
        }
    }

    /// 「[Fable 5.2] Its agent has it: it is off the row, and each Task of it is completed. False」
    /// 「[Fable 5.2] when it changed as this was read.」
    async fn has_it(&self, key: &str, read: i64, news: &News) -> Result<bool, String> {
        let mut ops = vec![Op::Delete(key.to_string())];
        let held = Collected {
            to: news.to.clone(),
            did: news.did.clone(),
            ..Collected::default()
        };
        for task in &news.tasks {
            let one = Said {
                task: task.clone(),
                ..Said::default()
            };
            ops.push(
                self.task_now(
                    &one,
                    &held,
                    "TASK_STATE_COMPLETED",
                    &say("received", &[("agent", &news.to)]),
                )
                .await?,
            );
        }
        self.kept.txn(&[(key, read)], ops).await
    }

    // "Just use NATS"
    /// 「[Fable 5.2] NATS says the agent's session has it (laye-front, carried.rs): it is received,」
    /// 「[Fable 5.2] as it is when the agent asks for it whole. False when it is no news here any more.」
    pub async fn received(&self, id: &str) -> Result<bool, String> {
        let key = format!("{NEWS}{id}");
        let Some(kv) = self.kept.get(&key).await? else {
            return Ok(false);
        };
        let news: News =
            serde_json::from_slice(&kv.value).map_err(|e| crate::governance::say("does-not-read", &[("key", &key.to_string()), ("error", &e.to_string())]))?;
        if news.node {
            return Ok(false);
        }
        self.has_it(&key, kv.mod_revision, &news).await
    }

    // "A SESSION THATS SENDING TO ANOTHER SESSION BY NAME IS TOLD ABOUT THE MESSAGE BEING RECEIVED OR NOT"
    /// 「[Opus 5.6] Why `news`, as it was last read, is not with its agent, and since when this laye finds」
    /// 「[Opus 5.6] that: kept on it, so it goes from the row as the news does, and said by each Task of it to」
    /// 「[Opus 5.6] who sent it. False when nothing new is said: its minute is not over, this laye said the」
    /// 「[Opus 5.6] same before, or it changed since. The same is written again now and then (STANDS_BY).」
    pub async fn not_yet(&self, news: &News, why: &str, since: u64, now: u64) -> Result<bool, String> {
        let released = news.until.saturating_sub(ON_THE_ROW);
        let said = |news: &News| {
            news.not_yet
                .get(self.laye)
                .is_some_and(|one| one.why == why && now < one.stood + STANDS_BY)
        };
        if now < released + SAID_AFTER || said(news) {
            return Ok(false);
        }
        let Some((mut news, read)) = self.news(&news.id).await? else {
            return Ok(false);
        };
        // 「[Opus 5.6] Two passes of this laye at once, its own and a press: the other said it meanwhile.」
        if said(&news) {
            return Ok(false);
        }
        let before = news.not_yet.remove(self.laye).filter(|one| one.why == why && one.stands(now));
        let new = before.is_none();
        news.not_yet.insert(
            self.laye.into(),
            NotYet {
                why: why.into(),
                since: before.map_or_else(|| stamp(since), |one| one.since),
                stood: now,
            },
        );
        Ok(self.says_why_not(news, read, now).await? && new)
    }

    /// 「[Opus 5.6] What this laye said of `news` does not hold any more, and it knows of nothing else yet.」
    /// 「[Opus 5.6] False when it had said nothing.」
    pub async fn not_so(&self, news: &News, now: u64) -> Result<bool, String> {
        if !news.not_yet.contains_key(self.laye) {
            return Ok(false);
        }
        let Some((mut news, read)) = self.news(&news.id).await? else {
            return Ok(false);
        };
        news.not_yet.remove(self.laye);
        self.says_why_not(news, read, now).await
    }

    async fn news(&self, id: &str) -> Result<Option<(News, i64)>, String> {
        let key = format!("{NEWS}{id}");
        let Some(kv) = self.kept.get(&key).await? else {
            return Ok(None);
        };
        let news: News =
            serde_json::from_slice(&kv.value).map_err(|e| crate::governance::say("does-not-read", &[("key", &key.to_string()), ("error", &e.to_string())]))?;
        Ok(Some((news, kv.mod_revision)))
    }

    /// 「[Opus 5.6] Keeps `news` with what the layes found, and has its Tasks say that, or, where none finds」
    /// 「[Opus 5.6] anything, what they said at its release.」
    async fn says_why_not(&self, mut news: News, read: i64, now: u64) -> Result<bool, String> {
        news.not_yet.retain(|_, one| one.stands(now));
        let held = Collected {
            to: news.to.clone(),
            did: news.did.clone(),
            ..Collected::default()
        };
        // 「[Opus 5.6] Who sent it reads what every laye found, as on the row: one that writes only its own」
        // 「[Opus 5.6] would take the other's away.」
        let says = news
            .not_with_its_agent(now)
            .unwrap_or_else(|| say("delivered", &[("agent", &news.to)]));
        let key = format!("{NEWS}{}", news.id);
        let mut ops = vec![Op::Put(key.clone(), to_json(&news)?, news.stays(now))];
        for task in &news.tasks {
            let one = Said {
                task: task.clone(),
                ..Said::default()
            };
            ops.push(self.task_now(&one, &held, "TASK_STATE_WORKING", &says).await?);
        }
        self.kept.txn(&[(&key, read)], ops).await
    }
}

// "and as a human i can dial it"
impl<K: Store> Collections<'_, K> {
    /// 「[Opus 5.5] Whether `person`, at `level`, sees and acts on what waits for `did`: the」
    /// 「[Opus 5.5] agent is theirs, or they are a root.」
    pub async fn theirs(&self, did: &str, person: &str, level: &str) -> bool {
        if level == crate::sessions::ROOT {
            return true;
        }
        let Ok(whose) = self.person_of_agent(did).await else {
            return false;
        };
        match people::same(self.kept, &whose, person).await {
            Ok(same) => same,
            // 「[Opus 5.5] Whose it is was not read: it is shown to nobody, and why is said.」
            Err(why) => {
                eprintln!("laye: whether {did} is {person}'s was not read: {why}");
                false
            }
        }
    }

    /// 「[Opus 5.5] What waits for the agents a person sees.」
    pub async fn shown_to(&self, person: &str, level: &str) -> Result<Vec<Collected>, String> {
        let mut seen = Vec::new();
        for one in self.all().await? {
            if (!one.waiting.is_empty() || !one.held_until.is_empty())
                && self.theirs(&one.did, person, level).await
            {
                seen.push(one);
            }
        }
        Ok(seen)
    }
}

/// 「[Opus 5.5] A person's press on what waits for an agent, read: the agent, the one」
/// 「[Opus 5.5] collection it is of when it names one, and the act. Else the status to」
/// 「[Opus 5.5] refuse it with, and why.」
///
/// 「[Opus 5.5] {"did", "act": release|hold|later|cancel|edit, "collection", "ids", "says",」
/// "until", "id"}. An act the path names stands for the body's, and `to` for
/// 「[Opus 5.5] `did`, as ag asks the node (QNTX server/collected.go).」
pub fn press(
    named: Option<&str>,
    body: &[u8],
) -> Result<(String, Option<String>, Act), (u16, String)> {
    #[derive(Deserialize)]
    struct Asked {
        #[serde(alias = "to")]
        did: String,
        #[serde(default)]
        act: String,
        #[serde(default)]
        collection: Option<String>,
        #[serde(default)]
        ids: Vec<String>,
        #[serde(default)]
        says: Option<String>,
        #[serde(default)]
        until: Option<String>,
        #[serde(default)]
        id: Option<String>,
        #[serde(default)]
        into: Option<String>,
    }
    let asked: Asked = serde_json::from_slice(body)
        .map_err(|e| (400, crate::governance::say("an-act-is-did-act", &[("error", &e.to_string())])))?;
    let says = asked.says.filter(|s| !s.trim().is_empty());
    let act = match named.unwrap_or(asked.act.as_str()) {
        // 「[Opus 5.5] One thing approved by its id, as ag and the island press it.」
        "release" => Act::Release {
            ids: if asked.ids.is_empty() {
                asked.id.clone().into_iter().collect()
            } else {
                asked.ids
            },
            says,
            into: None,
        },
        // 「[Fable 5.2] An act of its own: a laye that does not know it refuses, where a release」
        // 「[Fable 5.2] with a word it passed over would go to the one it was said to.」
        "into" => match asked.into.filter(|d| !d.trim().is_empty()) {
            Some(into) => Act::Release {
                ids: if asked.ids.is_empty() {
                    asked.id.clone().into_iter().collect()
                } else {
                    asked.ids
                },
                says,
                into: Some(into),
            },
            None => return Err((400, crate::governance::say("into-takes-into-the-agent-it-is", &[]))),
        },
        "later" => Act::Later,
        "cancel" => Act::Cancel { id: asked.id },
        "dismiss" => Act::Dismiss,
        "hold" => match asked.until.as_deref().map(secs) {
            Some(until) if until > 0 => Act::Hold { until },
            _ => return Err((400, crate::governance::say("hold-takes-until-as-rfc-3339", &[]))),
        },
        "edit" => match (asked.id, says) {
            (Some(id), Some(says)) => Act::Edit { id, says },
            _ => return Err((400, crate::governance::say("edit-takes-the-id-and-what-it", &[]))),
        },
        // 「[Opus 5.5] The option shown of a question, by its label as the press saw it (says).」
        "choose" => Act::Choose { label: says },
        "next" => Act::Next,
        other => {
            return Err((
                400,
                crate::governance::say("is-no-act-release-into-hold-later", &[("other", &format!("{:?}", other))]),
            ));
        }
    };
    let collection = asked.collection.filter(|c| !c.is_empty());
    Ok((asked.did, collection, act))
}

fn to_json<T: Serialize>(value: &T) -> Result<Vec<u8>, String> {
    serde_json::to_vec(value).map_err(|e| e.to_string())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod asks {
    use super::*;

    // "you could say like, timer still goes until like 00:00"
    // "otherwise we roll over onto 08:00"
    fn at(zone: chrono_tz::Tz, y: i32, m: u32, d: u32, h: u32, min: u32) -> u64 {
        use chrono::TimeZone;
        u64::try_from(
            zone.with_ymd_and_hms(y, m, d, h, min, 0)
                .single()
                .unwrap()
                .timestamp(),
        )
        .unwrap()
    }

    // "where does it say, No person said any of it ?"
    // "its wrong, because i explicitly released it."
    // "it needs to come out"
    #[test]
    fn what_is_collected_does_not_say_no_person_said_it() {
        let said = as_one_thing(&[weft("2026-12-07T11:25:26Z")], &By::due(), NOON);
        assert!(!said.contains("No person said any of it"), "{said}");
        assert!(said.contains("k runs mycelia v0.22.0"), "{said}");
    }

    /// 「[Opus 5.5, Fable 5.2] 2026-12-07T12:00:00Z.」
    const NOON: u64 = 1_796_644_800;

    fn weft(at: &str) -> Said {
        Said {
            from: "Weft".into(),
            says: "k runs mycelia v0.22.0".into(),
            at: at.into(),
            ..Default::default()
        }
    }

    fn first_line(said: &str) -> &str {
        said.lines().next().unwrap_or_default()
    }

    // "ROOT released this to you from the island: Weft said it at 11:25."
    // "this is already massively better than what we do today."
    #[test]
    fn what_root_released_from_the_island_says_so() {
        let by = By {
            root: true,
            from: "the island",
            ..By::from("google:110106507016968762213")
        };
        let said = as_one_thing(&[weft("2026-12-07T11:25:26Z")], &by, NOON);
        assert_eq!(
            first_line(&said),
            "ROOT released this to you from the island: Weft said it at 11:25."
        );
    }

    // "only if i did not release it, then it can say it was released byitself"
    #[test]
    fn what_was_due_says_it_was_released_by_itself() {
        let said = as_one_thing(&[weft("2026-12-07T11:25:26Z")], &By::due(), NOON);
        assert_eq!(
            first_line(&said),
            "Released by itself, as it was due: Weft said it at 11:25."
        );
    }

    // "and if it was said the previous day or its a very old collect, it may be stated in it as well."
    #[test]
    fn what_was_said_another_day_says_the_day() {
        let by = By {
            root: true,
            ..By::from("google:110106507016968762213")
        };
        let said = as_one_thing(&[weft("2026-12-06T23:10:02Z")], &by, NOON);
        assert_eq!(
            first_line(&said),
            "ROOT released this to you: Weft said it on 2026-12-06 at 23:10."
        );
    }

    // "in truth there is always the Agent name"
    #[test]
    fn each_agent_that_said_some_of_it_is_named_once() {
        let thole = Said {
            from: "Thole".into(),
            at: "2026-12-07T11:46:25Z".into(),
            ..Default::default()
        };
        let by = By {
            from: "ag",
            ..By::from("github:1")
        };
        let said = as_one_thing(
            &[
                weft("2026-12-07T11:25:26Z"),
                thole,
                weft("2026-12-07T11:50:00Z"),
            ],
            &by,
            NOON,
        );
        assert_eq!(
            first_line(&said),
            "github:1 released this to you from ag: Weft and Thole said it, the first at 11:25."
        );
    }

    #[test]
    fn a_wake_before_midnight_stays_where_it_is() {
        let ams = chrono_tz::Europe::Amsterdam;
        let due = at(ams, 2026, 11, 28, 23, 30);
        assert_eq!(wakes_at(due, ams), due);
        let morning = at(ams, 2026, 11, 29, 8, 0);
        assert_eq!(wakes_at(morning, ams), morning);
    }

    #[test]
    fn a_wake_in_the_night_rolls_over_onto_eight() {
        let ams = chrono_tz::Europe::Amsterdam;
        let eight = at(ams, 2026, 11, 29, 8, 0);
        assert_eq!(wakes_at(at(ams, 2026, 11, 29, 0, 0), ams), eight);
        assert_eq!(wakes_at(at(ams, 2026, 11, 29, 2, 53), ams), eight);
        assert_eq!(wakes_at(at(ams, 2026, 11, 29, 7, 59), ams), eight);
    }

    // 「[Opus 5.5] Something said at 20:53 waits eight hours: 04:53, in the night, so 08:00.」
    // 「[Opus 5.5] A time the person held it to is theirs, and stays.」
    #[test]
    fn what_is_collected_in_the_evening_wakes_in_the_morning() {
        let ams = chrono_tz::Europe::Amsterdam;
        let mut c = Collected {
            waiting: vec![Said {
                at: stamp(at(ams, 2026, 11, 28, 20, 53)),
                says: "for the morning".into(),
                ..Default::default()
            }],
            ..Default::default()
        };
        assert_eq!(c.due_in(None), at(ams, 2026, 11, 29, 4, 53));
        assert_eq!(c.due_in(Some(ams)), at(ams, 2026, 11, 29, 8, 0));
        c.held_until = stamp(at(ams, 2026, 11, 29, 9, 30));
        assert_eq!(c.due_in(Some(ams)), at(ams, 2026, 11, 29, 9, 30));
    }

    #[test]
    fn eight_is_the_persons_eight_in_summer_time_too() {
        let ams = chrono_tz::Europe::Amsterdam;
        let due = at(ams, 2026, 7, 1, 3, 0);
        let eight = at(ams, 2026, 7, 1, 8, 0);
        assert_eq!(wakes_at(due, ams), eight);
        assert_eq!(
            eight % 86_400,
            6 * 3600,
            "08:00 in Amsterdam's summer is 06:00 UTC"
        );
    }

    /// 「[Opus 5.6] The store the tests ask, and each key it was asked for alone.」
    #[derive(Default)]
    struct Asked {
        held: crate::held_in_tests::Held,
        gets: std::cell::RefCell<Vec<String>>,
    }

    impl Store for Asked {
        async fn get(&self, key: &str) -> Result<Option<crate::Kv>, String> {
            self.gets.borrow_mut().push(key.to_string());
            self.held.get(key).await
        }
        async fn under(&self, prefix: &str) -> Result<Vec<(String, crate::Kv)>, String> {
            self.held.under(prefix).await
        }
        async fn txn(&self, unchanged: &[(&str, i64)], ops: Vec<Op>) -> Result<bool, String> {
            self.held.txn(unchanged, ops).await
        }
    }

    // 「[Opus 5.6] A row is asked for every 30 seconds: however much stands, who each person is is read once.」
    #[test]
    fn a_row_reads_who_a_person_is_once() {
        use crate::held_in_tests::done;
        let kept = Asked::default();
        let put = |key: String, value: &str| Op::Put(key, value.as_bytes().to_vec(), Stays::UntilTakenOut);
        let mut ops = vec![
            put(format!("{}google:1", people::ROUTES), "one"),
            put(format!("{}github:1", people::ROUTES), "one"),
            put(format!("{}google:2", people::ROUTES), "two"),
        ];
        for (n, whose) in ["github:1", "github:1", "google:2", "github:1", "google:1", "google:2"].iter().enumerate() {
            let news = json!({ "id": format!("n-{n}"), "for": whose, "name": "", "note": "", "to": "", "did": "",
                "from": "", "tasks": [], "until": 100 });
            ops.push(put(format!("{NEWS}n-{n}"), &news.to_string()));
        }
        assert!(done(kept.txn(&[], ops)).unwrap());
        let held = Collections { kept: &kept, laye: "did:key:zLaye" };
        let row = done(held.row("google:1", 1, false)).unwrap();
        let shown: Vec<&str> = row.iter().filter_map(|item| item["id"].as_str()).collect();
        assert_eq!(shown, ["n-0", "n-1", "n-3", "n-4"], "every route of one human, and nobody else's");
        let mut gets = kept.gets.borrow().clone();
        gets.sort();
        assert_eq!(gets, ["/routes/github:1", "/routes/google:1", "/routes/google:2"]);
    }

    // "CAN WE PLEASE STOP EXPECTING AN AGENT TO REQUEST IT OWN PERMISSIONS AND ALSO BE PERFECT?"
    #[test]
    fn a_key_that_said_no_name_is_admitted_by_its_did() {
        let unnamed = Admit {
            peer: "did:key:zK".into(),
            did: "did:key:z6Mkgd5".into(),
            label: " ".into(),
        };
        assert_eq!(unnamed.named(), "did:key:z6Mkgd5");
        let named = Admit {
            label: "ramen".into(),
            ..unnamed
        };
        assert_eq!(named.named(), "ramen");
    }

    #[test]
    fn a_key_to_admit_reads_as_itself_and_waits_on_the_person() {
        let admit = Admit {
            peer: "did:key:zK".into(),
            did: "did:key:zRamen".into(),
            label: "ramen".into(),
        };
        assert_eq!(admit.line(), "ramen asks for ROOT (did:key:zRamen)");
        assert_eq!(
            admit.asks_on("q"),
            "ramen asks for ROOT on q: everything you can do there (did:key:zRamen)"
        );
        let unnamed = Admit {
            label: String::new(),
            ..admit.clone()
        };
        assert_eq!(
            unnamed.line(),
            "a key that gave no name asks for ROOT (did:key:zRamen)"
        );
        let said = Said {
            admit: Some(admit.clone()),
            ..Said::default()
        };
        assert!(said.approval());
        assert!(Ask::Admit(admit.clone()).waits_in(&said));
        assert!(!Said::default().approval());
        // It is kept as itself, and read back so.
        let kept: Said = serde_json::from_str(&serde_json::to_string(&said).unwrap()).unwrap();
        assert_eq!(kept.admit, Some(admit));
    }
}
