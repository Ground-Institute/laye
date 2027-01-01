// "check the proto that's being created for rns"
// "utlimately it needs to be remote notification service"
// "i am saying it sthe agent name"
// "you think you can make a start on the laye side? start and end  ?"

//! 「[Opus 5.6] What a session asks its person, on their phone through Remote Notification Service, by its」
//! 「[Opus 5.6] contract (proto/rns/v1/rns.proto, as teranos/ios-common has it).」

// "yes, because I should be running on my laye, me being myself as my own operator with my own agents."
//! 「[Opus 5.6] Whichever laye a session asks at keeps its question on the phone itself: laye-front with etcd, a」
//! 「[Opus 5.6] CFLaye with its Durable Object.」

use laye_said::{Result, broke};
use std::future::Future;
use std::time::Duration;

use base64::Engine;
use laye_said::collected::{self, Collections};
use laye_said::governance::say;
use laye_said::{Op, Stays, Store};
use prost::Message;
use sacred_error::Error;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

mod asked;
pub use asked::{ASKED_PATH, Became, answered};
pub mod speaks;
pub use speaks::DISMISS;

#[allow(clippy::all, clippy::pedantic)]
pub mod v1 {
    include!(concat!(env!("OUT_DIR"), "/rns.v1.rs"));
}

/// 「[Opus 5.6] Remote Notification Service as one laye reaches it, and that laye as the service knows it.」
pub trait Service {
    /// 「[Opus 5.6] Where the service answers, as an origin.」
    fn origin(&self) -> &str;
    /// 「[Opus 5.6] The person's phone, by its name there.」
    fn phone(&self) -> &str;
    /// 「[Opus 5.6] The person, by the route an answer pressed on the island is theirs by.」
    fn person(&self) -> String;
    /// 「[Opus 5.6] Asks `path` with a body in protobuf, signed by this laye: the status and the body it was」
    /// 「[Opus 5.6] answered with, or why it was not.」
    fn post(
        &self,
        path: &str,
        body: Vec<u8>,
    ) -> impl Future<Output = Result<(u16, Vec<u8>)>>;
    fn now(&self) -> u64;
    /// 「[Opus 5.6] One line of what was done.」
    fn says(&self, line: &str);
    /// 「[Opus 5.6] What waits on the person is no longer what it was.」
    fn changed(&self) -> impl Future<Output = ()>;
}

/// 「[Opus 5.6] The person's phone, as the laye that keeps the questions keeps them on it.」
pub struct Phone<'a, S, R> {
    pub kept: &'a S,
    pub laye: &'a str,
    pub service: &'a R,
}

const ACTIVITY_SERVICE: &str = "/rns.v1.ActivityService/";

// "day is fine, make it day, sure"
const LASTS: u64 = 24 * 60 * 60;

// "you can have max 5h of live activity on something"
const ON_THE_PHONE_AT_MOST: u64 = 5 * 60 * 60;

pub const CATALOG: &str = "https://github.com/teranos/elements/blob/main/catalog/v1/catalog.json";

/// 「[Opus 5.6] The service holds a feed for 20 seconds at most.」
pub const HELD: Duration = Duration::from_secs(25);

/// 「[Opus 5.6] What the service would not do yet is asked again after this.」
pub const AGAIN_AFTER: Duration = Duration::from_secs(15);

const LISTENS_EVERY: Duration = Duration::from_secs(2);
const JUST_ASKED: u64 = 10 * 60;
const LISTENS_LATER_EVERY: Duration = Duration::from_secs(10);

/// 「[Opus 5.6] The island's slot 4 is 4a, 4b, 4c and 4d.」
const OPTIONS_AT_MOST: usize = 4;

/// 「[Opus 5.6] Fewer than 8 characters: the contract's REASON_MAX8CHAR.」
const WORD_AT_MOST: usize = 7;

/// 「[Opus 5.6] The question goes to Apple twice in one push, of 4096 bytes at most.」
const QUESTION_AT_MOST: usize = 300;

/// 「[Opus 5.6] The question once more, as the alert says it.」
const NAME_AT_MOST: usize = 100;

/// 「[Opus 5.6] What became of an answer goes to Apple once, and not in the alert as well.」
const BECAME_AT_MOST: usize = 800;

/// 「[Opus 5.6] As long as an activity stays after its answer.」
const BECAME_STAYS: u64 = 5 * 60;

pub const ON_THE_PHONE: &str = "/island/rns/";

/// 「[Opus 5.6] A question's activity, kept until it is answered or its time is over, under the laye that asked it:」
/// 「[Opus 5.6] an activity belongs to the caller that started it.」
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct OnThePhone {
    session: String,
    agent: String,
    ends: u64,
    /// 「[Opus 5.6] This start's end. A question that waits longer is started anew then.」
    start_ends: u64,
    /// 「[Opus 5.6] The service's name of the start. Empty until it is started.」
    start: String,
    // 「[Opus 5.6] Each the name of a question (Question.name), empty where there is none.」
    displayed: String,
    fed: String,
    asked: String,
    answered: String,
    without_options: String,
    /// 「[Opus 5.6] Asked and answered on this activity before this question came to it.」
    before: String,
    /// 「[Opus 5.6] The refusal reported last, so the same one is reported once. Empty is none was.」
    // "we make sure its not hidden"
    /// 「[Fable 5.2] With what was refused, not its reason alone: on 2026-12-29 a feed and then an end were refused」
    /// 「[Fable 5.2] for one reason, and the end, tried every 15 seconds for hours, was never said.」
    refused: String,
    /// 「[Fable 5.2] That refusal in its own words, for the session that asks what became of its question.」
    refusal: String,
    // "connectivity is state btw."
    /// 「[Opus 5.6] The id of the Error that refusal is, while it lasts.」
    refused_as: String,
    // "the phone did not tell me, the activity is still there."
    /// 「[Opus 5.6] What became of the answer, for the person who gave it. Empty on a question's row.」
    became: String,
}

/// 「[Opus 5.6] The question a session waits on now, as it goes on the phone.」
#[derive(Clone, Debug, PartialEq)]
struct Question {
    name: String,
    says: String,
    /// 「[Opus 5.6] Pressed on the island. None where more than one may be chosen, or the island has no room.」
    options: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Does {
    Start,
    Feed,
    Ask,
    Listen,
    Rest,
    StartAnew,
    Close,
    End,
    Forget,
}

// "same rule for approval, but for an approval a feed needs to have been displayed first."
fn next(row: &OnThePhone, waits: Option<&Question>) -> Does {
    let started = !row.start.is_empty();
    let was_answered = !row.asked.is_empty() && row.answered == row.asked;
    let Some(question) = waits else {
        // "An end can be said only while it is unanswered." (rns.proto)
        return match (started, was_answered) {
            (false, _) => Does::Forget,
            (true, false) => Does::End,
            (true, true) if row.displayed.is_empty() || row.displayed == row.answered => {
                Does::Forget
            }
            (true, true) => Does::Close,
        };
    };
    let name = &question.name;
    let pressable = !question.options.is_empty() && row.without_options != *name;
    let answered_elsewhere =
        !row.asked.is_empty() && row.asked != *name && row.answered != row.asked;
    if !started {
        Does::Start
    } else if answered_elsewhere {
        Does::StartAnew
    } else if row.displayed != *name || (pressable && row.fed != *name) {
        Does::Feed
    } else if !pressable {
        Does::Rest
    } else if row.asked != *name {
        Does::Ask
    } else {
        Does::Listen
    }
}

pub fn under(laye: &str) -> String {
    format!("{ON_THE_PHONE}{laye}/")
}

/// 「[Opus 5.6] When a question is looked at next.」
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Then {
    AtOnce,
    /// 「[Opus 5.6] Its options are on the phone: what was pressed is asked after this long.」
    Listen(Duration),
    After(Duration),
    Over,
}

impl<S: Store, R: Service> Phone<'_, S, R> {
    fn held(&self) -> Collections<'_, S> {
        Collections {
            kept: self.kept,
            laye: self.laye,
        }
    }

    /// 「[Opus 5.6] A question is put on its person's phone: kept here, and started by whoever takes its steps.」
    pub async fn asks(&self, session: &str, id: &str, agent: &str) {
        let now = self.service.now();
        let row = OnThePhone {
            session: session.into(),
            agent: agent.into(),
            ends: now + LASTS,
            ..OnThePhone::default()
        };
        let key = format!("{}{id}", under(self.laye));
        if let Err(why) = write(self.kept, &key, 0, &row, now).await {
            why.pass(format!("{agent}'s question was not put on the phone: {key}")).tell();
        }
    }

    // "it would be way more interesting if it kept streaming for like 5 minutes, so you actually see what happened."
    /// 「[Opus 5.6] The answer to the question `id` was taken, and what it allowed was refused after: its person is told」
    /// 「[Opus 5.6] where they answered.」
    pub async fn tells(
        &self,
        session: &str,
        id: &str,
        agent: &str,
        became: &str,
    ) -> Result<()> {
        let now = self.service.now();
        let row = OnThePhone {
            session: session.into(),
            agent: agent.into(),
            ends: now + LASTS,
            became: became.into(),
            ..OnThePhone::default()
        };
        let key = format!("{}{id}-became", under(self.laye));
        if self.kept.get(&key).await?.is_some() {
            return Ok(());
        }
        write(self.kept, &key, 0, &row, now).await
    }

    /// 「[Fable 5.2] Why the question `id` is not on its person's phone as it should be, in the service's words. None」
    /// 「[Fable 5.2] where nothing is refused.」
    pub async fn refusal(&self, id: &str) -> Result<Option<String>> {
        let key = format!("{}{id}", under(self.laye));
        let Some(kv) = self.kept.get(&key).await? else {
            return Ok(None);
        };
        let row: OnThePhone =
            serde_json::from_slice(&kv.value).map_err(|e| broke(format!("{key}: {e}")))?;
        Ok(Some(row.refusal).filter(|said| !said.is_empty()))
    }

    /// 「[Opus 5.6] The next thing the question kept at `key` needs of the phone, done.」
    pub async fn step(&self, key: &str) -> Then {
        let (etcd, rns) = (self.kept, self.service);
        let now = || rns.now();
        let id = key.rsplit('/').next().unwrap_or(key);
        let unread = |why: Error| {
            why.pass(format!("a question on the phone was not brought up to date: {key}")).tell();
            Then::After(AGAIN_AFTER)
        };
        let kv = match etcd.get(key).await {
            Ok(Some(kv)) => kv,
            Ok(None) => return Then::Over,
            Err(why) => return unread(why),
        };
        let mut row: OnThePhone = match serde_json::from_slice(&kv.value) {
            Ok(row) => row,
            Err(e) => {
                unread(broke(e.to_string()));
                return Then::Over;
            }
        };
        if row.ends <= now() {
            return Then::Over;
        }
        if !row.became.is_empty() {
            let was = row.clone();
            let then = self.told(&mut row).await;
            let kept = match then {
                Then::Over => etcd
                    .txn(&[(key, kv.mod_revision)], vec![Op::Delete(key.into())])
                    .await
                    .and_then(unchanged),
                _ if row != was => write(etcd, key, kv.mod_revision, &row, now()).await,
                _ => Ok(()),
            };
            return match kept {
                Ok(()) => then,
                Err(why) => unread(why),
            };
        }
        if row.start.is_empty() {
            row.start_ends = row.ends.min(now() + ON_THE_PHONE_AT_MOST);
        } else if row.start_ends <= now() {
            row.leaves();
            return match write(etcd, key, kv.mod_revision, &row, now()).await {
                Ok(()) => Then::AtOnce,
                Err(why) => unread(why),
            };
        }
        let held = self.held();
        let collection = match held.asking(&row.session, id).await {
            Ok(collection) => collection,
            Err(why) => return unread(why),
        };
        let waits = collection
            .as_ref()
            .and_then(|c| waiting(c, id))
            .map(|question| question.after(&row.before));
        let does = next(&row, waits.as_ref());
        let did = match (does, &waits) {
            (Does::Rest, _) => {
                return Then::After(Duration::from_secs(row.start_ends.saturating_sub(now())));
            }
            (Does::Listen, Some(question)) => match self.answer(&row).await {
                Ok(None) => return Then::Listen(listens_every(&row, now())),
                Ok(Some(option)) => {
                    let collection = collection.as_ref().map(|c| c.id.as_str());
                    if self.chosen(&held, &row, id, collection, &option).await {
                        row.answered.clone_from(&question.name);
                    } else {
                        row.without_options.clone_from(&question.name);
                    }
                    Ok(format!("{} was answered {option:?}", question.name))
                }
                Err(refused) => Err(refused),
            },
            (Does::Start, Some(question)) => self.start(&row, question).await.map(|start| {
                row.start = start;
                row.displayed.clone_from(&question.name);
                format!("{} started", question.name)
            }),
            (Does::Feed, Some(question)) => self.feed(&row, question).await.map(|()| {
                row.displayed.clone_from(&question.name);
                row.fed.clone_from(&question.name);
                format!("{} was fed", question.name)
            }),
            (Does::Ask, Some(question)) => self.ask_with_options(&row, question).await.map(|()| {
                row.asked.clone_from(&question.name);
                format!("{} has its options", question.name)
            }),
            (Does::StartAnew, _) => self.end(&row).await.map(|()| {
                row.leaves();
                "answered elsewhere, and is started anew".into()
            }),
            (Does::Close, _) => self
                .feed(&row, &Question::closed())
                .await
                .map(|()| "answered in its terminal, and stays its 5 minutes".into()),
            (Does::End, _) => self.end(&row).await.map(|()| "ended".into()),
            (_, _) if row.start.is_empty() => Ok("answered before it was started".into()),
            (_, _) => Ok("every question is answered, and it stays its 5 minutes".into()),
        };
        let mut stays = !matches!(does, Does::Close | Does::End | Does::Forget);
        let then = match did {
            Ok(what) => {
                rns.says(&format!(
                    "{}'s question {id} on the phone: {what}, {}",
                    row.agent, row.start
                ));
                row.stands();
                Then::AtOnce
            }
            // 「[Opus 5.6] An activity stays 5 minutes after an answer. What is asked after that starts anew.」
            Err(refused) if stays && gone(&refused) && !row.answered.is_empty() => {
                refused.pass("its 5 minutes were over: it is started anew").tell();
                row.leaves();
                Then::AtOnce
            }
            // 「[Opus 5.6] Answered in the terminal as it was pressed or as its time came: the service ends it.」
            Err(refused) if !stays && (gone(&refused) || reason(&refused) == "REASON_ANSWERED") => {
                refused.pass(format!("{}'s question {id} ends by itself, {}", row.agent, row.start)).tell();
                Then::Over
            }
            Err(refused) if does == Does::Start && reason(&refused) == "REASON_NAME_TAKEN" => {
                let taken = refused;
                match self.going(&row).await {
                    Ok(Some((start, before))) => {
                        taken.pass(format!("it goes on, on the one that has the name: {start}")).tell();
                        row.start = start;
                        row.asked.clone_from(&before);
                        row.answered.clone_from(&before);
                        row.before = before;
                        Then::AtOnce
                    }
                    Ok(None) => {
                        row.refuses(format!("{does:?}"), taken);
                        Then::After(AGAIN_AFTER)
                    }
                    Err(refused) => {
                        taken.pass(format!("which one has the name was not read: {}", refused.id())).tell();
                        row.refuses("Answer".into(), refused);
                        Then::After(AGAIN_AFTER)
                    }
                }
            }
            Err(refused) => {
                let (later, off) = (again(&refused), gone(&refused));
                row.refuses(format!("{does:?}"), refused);
                match (&waits, does) {
                    _ if later => {
                        stays = true;
                        Then::After(AGAIN_AFTER)
                    }
                    (Some(question), Does::Feed | Does::Ask | Does::Listen) if !off => {
                        row.displayed.clone_from(&question.name);
                        row.without_options.clone_from(&question.name);
                        Then::AtOnce
                    }
                    _ => {
                        stays = false;
                        Then::Over
                    }
                }
            }
        };
        let kept = if stays {
            write(etcd, key, kv.mod_revision, &row, now()).await
        } else {
            etcd.txn(&[(key, kv.mod_revision)], vec![Op::Delete(key.into())])
                .await
                .and_then(unchanged)
        };
        match kept {
            Err(why) => unread(why),
            Ok(()) if stays => then,
            Ok(()) => Then::Over,
        }
    }

    /// 「[Opus 5.6] On the activity the answer was given on, while it stays. Where it is off the phone, on one of its」
    /// 「[Opus 5.6] own, which alerts. While the agent asks something new there, it waits for that answer.」
    async fn told(&self, row: &mut OnThePhone) -> Then {
        let rns = self.service;
        row.start_ends = rns.now() + BECAME_STAYS;
        let says = Question {
            name: line(&row.became, NAME_AT_MOST),
            says: line(&row.became, BECAME_AT_MOST),
            options: Vec::new(),
        };
        let fed = match self.feed(row, &says).await {
            Err(refused) if gone(&refused) => {
                refused.pass("what became of the answer is put on the phone anew").tell();
                self.start(row, &says).await.map(|_| ())
            }
            fed => fed,
        };
        match fed {
            Ok(()) => {
                rns.says(&format!(
                    "{}'s person is told on the phone: {}",
                    row.agent, says.name
                ));
                Then::Over
            }
            Err(refused) if again(&refused) || reason(&refused) == "REASON_ASKING" => {
                row.refuses("Feed".into(), refused);
                Then::After(AGAIN_AFTER)
            }
            Err(refused) => {
                refused
                    .pass(format!("{}'s person was not told what became of their answer: {}", row.agent, says.name))
                    .tell();
                Then::Over
            }
        }
    }
}

fn listens_every(row: &OnThePhone, now: u64) -> Duration {
    if now + LASTS < row.ends + JUST_ASKED {
        LISTENS_EVERY
    } else {
        LISTENS_LATER_EVERY
    }
}

impl OnThePhone {
    /// 「[Opus 5.6] Refused, and for what: told as it begins. Refused for the same again, it is that one still.」
    fn refuses(&mut self, does: String, refused: Error) {
        let why = format!("{does} {}", reason(&refused));
        if why == self.refused {
            // 「[Opus 5.6] A row from before rows had it has no id yet: this is the one.」
            if self.refused_as.is_empty() {
                self.refused_as = refused.id().into();
            }
            refused.repeats(&self.refused_as);
            return;
        }
        self.refused = why;
        self.refusal = refused.to_string();
        self.refused_as = refused.id().into();
        refused.tell();
    }

    fn stands(&mut self) {
        self.refused.clear();
        self.refusal.clear();
        self.refused_as.clear();
    }

    /// 「[Opus 5.6] The activity is off the phone, and its question is not answered yet.」
    fn leaves(&mut self) {
        *self = Self {
            session: std::mem::take(&mut self.session),
            agent: std::mem::take(&mut self.agent),
            ends: self.ends,
            without_options: std::mem::take(&mut self.without_options),
            ..Self::default()
        };
    }
}

impl<S: Store, R: Service> Phone<'_, S, R> {
    /// 「[Opus 5.6] The option pressed on the island is the person's answer, as one pressed in laye's App is.」
    async fn chosen(
        &self,
        held: &Collections<'_, S>,
        row: &OnThePhone,
        id: &str,
        collection: Option<&str>,
        option: &str,
    ) -> bool {
        let route = self.service.person();
        let choice = collected::Act::Choose {
            label: Some(option.into()),
        };
        let by = collected::By::pressed(&route, true, "the island");
        match held
            .act(&row.session, collection, &choice, by, self.service.now())
            .await
        {
            Ok(_) => {
                self.service.changed().await;
                true
            }
            Err(failure) => {
                // 「[Opus 5.6] Answered in the terminal as it was pressed: nothing waits for the press any more.」
                let how = match held.asking(&row.session, id).await {
                    Ok(None) => "nothing waits for it any more".to_string(),
                    Ok(Some(_)) => "it still waits".to_string(),
                    Err(why) => {
                        let id = why.id().to_string();
                        why.tell();
                        format!("whether it still waits was not read: {id}")
                    }
                };
                failure
                    .pass(format!("{option:?}, pressed on the island, was not taken as the answer to {}: {how}", row.agent))
                    .tell();
                false
            }
        }
    }
}

async fn write<S: Store>(
    kept: &S,
    key: &str,
    revision: i64,
    row: &OnThePhone,
    now: u64,
) -> Result<()> {
    let value = serde_json::to_vec(row).map_err(|e| broke(e.to_string()))?;
    let stays = Stays::until(row.ends, now);
    kept.txn(&[(key, revision)], vec![Op::Put(key.into(), value, stays)])
        .await
        .and_then(unchanged)
}

fn unchanged(kept: bool) -> Result<()> {
    if kept {
        Ok(())
    } else {
        Err(broke("it changed meanwhile"))
    }
}

impl Question {
    /// 「[Opus 5.6] The service takes a proposal of the same name as the same asking, with the answer it had.」
    fn after(mut self, before: &str) -> Self {
        if self.name == before {
            self.name = say("asked-again", &[("question", &self.name)]);
        }
        self
    }

    fn closed() -> Self {
        let says = say("answered-in-its-terminal", &[]);
        Self {
            name: says.clone(),
            says,
            options: Vec::new(),
        }
    }
}

/// 「[Opus 5.6] None is every one of them has its answer.」
fn waiting(collection: &collected::Collected, id: &str) -> Option<Question> {
    let asked = collection
        .waiting
        .iter()
        .find(|said| said.id == id)?
        .asked
        .as_ref()?;
    let question = asked.question()?;
    let name = line(&question.question, NAME_AT_MOST);
    let pressable = !question.multi_select && question.options.len() <= OPTIONS_AT_MOST;
    Some(Question {
        name: if asked.questions.len() == 1 {
            name
        } else {
            say(
                "question-of",
                &[
                    ("number", &(asked.answers.len() + 1).to_string()),
                    ("of", &asked.questions.len().to_string()),
                    ("question", &name),
                ],
            )
        },
        says: line(&question.question, QUESTION_AT_MOST),
        options: if pressable {
            question.options.iter().map(|o| o.label.clone()).collect()
        } else {
            Vec::new()
        },
    })
}

impl<S: Store, R: Service> Phone<'_, S, R> {
    async fn start(&self, row: &OnThePhone, question: &Question) -> Result<String> {
        let asked = starting(self.service.phone(), row, question);
        let said: v1::StartResponse = self
            .call(
                "Start",
                &asked,
                &format!("{}'s question was not put on the phone", row.agent),
            )
            .await?;
        Ok(said.start)
    }

    async fn feed(&self, row: &OnThePhone, question: &Question) -> Result<()> {
        let asked = feeding(row, question);
        let _: v1::FeedResponse = self
            .call(
                "Feed",
                &asked,
                &format!("{}'s next question was not put on the phone", row.agent),
            )
            .await?;
        Ok(())
    }

    async fn ask_with_options(&self, row: &OnThePhone, question: &Question) -> Result<()> {
        let asked = asking(row, question);
        let _: v1::AskResponse = self
            .call(
                "Ask",
                &asked,
                &format!(
                    "{}'s question is on the phone without its options",
                    row.agent
                ),
            )
            .await?;
        Ok(())
    }

    async fn answer(&self, row: &OnThePhone) -> Result<Option<String>> {
        let said = self.said_last(row).await?;
        Ok(said
            .answer
            .filter(|_| said.start == row.start && said.proposal == row.asked)
            .map(|answer| answer.option))
    }

    /// 「[Opus 5.6] The agent's activity that stays after its answer, and what was answered on it.」
    async fn going(&self, row: &OnThePhone) -> Result<Option<(String, String)>> {
        let said = self.said_last(row).await?;
        Ok(said.answer.map(|_| (said.start, said.proposal)))
    }

    async fn said_last(&self, row: &OnThePhone) -> Result<v1::AnswerResponse> {
        let asked = v1::AnswerRequest {
            activity: row.agent.clone(),
        };
        self.call(
            "Answer",
            &asked,
            &format!("the answer to {} was not read from the phone", row.agent),
        )
        .await
    }

    async fn end(&self, row: &OnThePhone) -> Result<()> {
        let asked = ending(row, self.service.now());
        let _: v1::EndResponse = self
            .call(
                "End",
                &asked,
                &format!("{}'s question was not taken off the phone", row.agent),
            )
            .await?;
        Ok(())
    }

    async fn call<A: Message + Default>(
        &self,
        method: &str,
        asked: &impl Message,
        title: &str,
    ) -> Result<A> {
        call_of(self.service, ACTIVITY_SERVICE, method, asked, title).await
    }
}

/// 「[Opus 5.6] One call of the service, by its contract; what it refused with is the Error it made.」
pub async fn call_of<R: Service, A: Message + Default>(
    rns: &R,
    service: &str,
    method: &str,
    asked: &impl Message,
    title: &str,
) -> Result<A> {
    let surface = format!("{}{service}{method}", rns.origin());
    let title_at = || format!("{title}: {surface}");
    let (status, body) = rns
        .post(&format!("{service}{method}"), asked.encode_to_vec())
        .await
        .map_err(|why| why.pass(title_at()))?;
    if status == 200 {
        return A::decode(body.as_slice())
            .map_err(|e| broke(format!("{surface} answered 200 with no {method}Response: {e}")).pass(title_at()));
    }
    Err(refused(&surface, &body).pass(format!("{title}: {surface} answered {status}")))
}

// "when a start happens, perhaps you can give it one single word, less than 8 characters,"
/// 「[Opus 5.6] The agent's name as that word: its first word, as far as it fits.」
pub fn word(agent: &str) -> String {
    agent
        .split_whitespace()
        .next()
        .unwrap_or_default()
        .chars()
        .take(WORD_AT_MOST)
        .collect()
}

/// 「[Fable 5.2] What was answered, as its first sentence.」
pub fn first_sentence(answered: &str) -> String {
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

/// 「[Opus 5.5] What was said, as one line: its words, cut at `at_most` characters.」
pub fn line(said: &str, at_most: usize) -> String {
    let said: String = said.split_whitespace().collect::<Vec<_>>().join(" ");
    let cut: String = said.chars().take(at_most).collect();
    if cut.chars().count() < said.chars().count() {
        format!("{cut}…")
    } else {
        cut
    }
}

/// 「[Opus 5.5] An Error laye makes itself, where laye is where it broke.」
#[track_caller]
fn made(status: u16, title: String, why: String) -> Error {
    let severity = if status == 503 {
        sacred_error::Severity::Warn
    } else {
        sacred_error::Severity::Error
    };
    let mut what = sacred_error::What::new(severity, "rns", title, why);
    what.code = Some(sacred_error::Code::new(laye_said::A2UI, "EXECUTION_ERROR"));
    laye_said::here().make(what)
}

fn starting(phone: &str, row: &OnThePhone, question: &Question) -> v1::StartRequest {
    v1::StartRequest {
        activity: row.agent.clone(),
        phone: phone.into(),
        word: word(&row.agent),
        title: row.agent.clone(),
        body: if row.became.is_empty() {
            say("asks-you-something", &[])
        } else {
            say("your-answer-was-refused", &[])
        },
        a2ui: vec![structed(&surface(
            &row.agent,
            &question.says,
            row.start_ends,
            None,
        ))],
        // "When the time expires, it's gone"
        ends: Some(prost_types::Timestamp {
            seconds: row.start_ends.cast_signed(),
            nanos: 0,
        }),
    }
}

fn feeding(row: &OnThePhone, question: &Question) -> v1::FeedRequest {
    v1::FeedRequest {
        activity: row.agent.clone(),
        name: question.name.clone(),
        a2ui: vec![structed(&surface(
            &row.agent,
            &question.says,
            row.start_ends,
            None,
        ))],
    }
}

fn asking(row: &OnThePhone, question: &Question) -> v1::AskRequest {
    v1::AskRequest {
        activity: row.agent.clone(),
        proposal: question.name.clone(),
        of: question.name.clone(),
        a2ui: vec![structed(&surface(
            &row.agent,
            &question.says,
            row.start_ends,
            Some(question),
        ))],
    }
}

fn ending(row: &OnThePhone, now: u64) -> v1::EndRequest {
    v1::EndRequest {
        activity: row.agent.clone(),
        a2ui: vec![structed(&surface(&row.agent, &row.agent, now, None))],
        unanswered: String::new(),
        start: row.start.clone(),
    }
}

/// 「[Opus 5.6] As the activity CLI says one (teranos/ios-common activity/source/activity.d, surface).」
fn surface(agent: &str, says: &str, due: u64, pressed_on: Option<&Question>) -> Value {
    let waits = format!("activity/{agent}");
    let options: Vec<Value> = pressed_on
        .map(|question| question.options.as_slice())
        .unwrap_or_default()
        .iter()
        .map(|label| json!({ "label": label, "steps": [{ "says": label, "settles": "stands" }] }))
        .collect();
    let mut context = json!({ "stands": { "@path": "/stands" }, "waits": waits });
    if let (Some(question), Some(context)) = (pressed_on, context.as_object_mut()) {
        context.insert("proposal".into(), question.name.as_str().into());
    }
    json!({
        "version": "1.0",
        "createSurface": {
            "surfaceId": waits,
            "catalogId": CATALOG,
            "components": [
                { "id": "root", "component": "Pill", "child": "waits", "title": { "@path": "/title" } },
                {
                    "id": "waits",
                    "component": "Approval",
                    "checks": [],
                    "value": { "@path": "/stands" },
                    "says": "",
                    "options": options,
                    "title": says,
                    "action": {
                        "event": {
                            "name": "decided",
                            "context": context,
                        },
                    },
                },
            ],
            "dataModel": { "title": says },
            "metadata": { "due": due },
        },
    })
}

/// 「[Opus 5.5] A JSON object as google.protobuf.Struct; anything else is an empty one.」
pub fn structed(v: &Value) -> prost_types::Struct {
    prost_types::Struct {
        fields: v
            .as_object()
            .map(|o| o.iter().map(|(k, v)| (k.clone(), valued(v))).collect())
            .unwrap_or_default(),
    }
}

fn valued(v: &Value) -> prost_types::Value {
    use prost_types::value::Kind;
    prost_types::Value {
        kind: Some(match v {
            Value::Null => Kind::NullValue(0),
            Value::Bool(b) => Kind::BoolValue(*b),
            Value::Number(n) => Kind::NumberValue(n.as_f64().unwrap_or_default()),
            Value::String(s) => Kind::StringValue(s.clone()),
            Value::Array(a) => Kind::ListValue(prost_types::ListValue {
                values: a.iter().map(valued).collect(),
            }),
            Value::Object(_) => Kind::StructValue(structed(v)),
        }),
    }
}

pub fn json_of_struct(s: &prost_types::Struct) -> Value {
    Value::Object(
        s.fields
            .iter()
            .map(|(k, v)| (k.clone(), json_of(v)))
            .collect(),
    )
}

fn json_of(v: &prost_types::Value) -> Value {
    use prost_types::value::Kind;
    match &v.kind {
        None | Some(Kind::NullValue(_)) => Value::Null,
        Some(Kind::BoolValue(b)) => Value::Bool(*b),
        Some(Kind::NumberValue(n)) => {
            serde_json::Number::from_f64(*n).map_or(Value::Null, Value::Number)
        }
        Some(Kind::StringValue(s)) => Value::String(s.clone()),
        Some(Kind::ListValue(l)) => Value::Array(l.values.iter().map(json_of).collect()),
        Some(Kind::StructValue(s)) => json_of_struct(s),
    }
}

/// 「[Opus 5.5] google.rpc.ErrorInfo, which the contract's refusals carry beside the Error (rns.proto): only」
/// 「[Opus 5.5] its reason and domain are read.」
#[derive(Clone, PartialEq, Message)]
struct ErrorInfo {
    #[prost(string, tag = "1")]
    reason: String,
    #[prost(string, tag = "2")]
    domain: String,
}

/// 「[Opus 5.5] Connect's error, as it comes over HTTP: its details each a message in base64.」
#[derive(Deserialize)]
struct ConnectError {
    #[serde(default)]
    message: String,
    #[serde(default)]
    details: Vec<ConnectDetail>,
}

#[derive(Deserialize)]
struct ConnectDetail {
    #[serde(rename = "type", default)]
    kind: String,
    #[serde(default)]
    value: String,
}

// "The ERROR is never collapsed, dropped, swallowed, truncated or suppressed;"
/// 「[Opus 5.5] The Error the service refused with, as it made it: Connect's error said as A2A's, which is」
/// 「[Opus 5.5] how sacred-error writes an Error into a google.protobuf.Struct. An answer that is not」
/// 「[Opus 5.5] Connect's error is kept whole, in laye's Error of it.」
pub fn refused(surface: &str, body: &[u8]) -> Error {
    let said = match serde_json::from_slice::<ConnectError>(body) {
        Ok(said) => said,
        Err(e) => return laye_said::here().receive_bytes(surface, body).pass(format!("it is no Connect error: {e}")),
    };
    let unpadded = base64::engine::GeneralPurpose::new(
        &base64::alphabet::STANDARD,
        base64::engine::GeneralPurposeConfig::new()
            .with_decode_padding_mode(base64::engine::DecodePaddingMode::Indifferent),
    );
    let details: Vec<Value> = said
        .details
        .iter()
        .map(|d| {
            let unread = |e: &dyn std::fmt::Display| json!({ "@type": format!("type.googleapis.com/{}", d.kind), "value": d.value, "unread": e.to_string() });
            let bytes = match unpadded.decode(&d.value) {
                Ok(bytes) => bytes,
                Err(e) => return unread(&e),
            };
            match d.kind.as_str() {
                "google.protobuf.Struct" => match prost_types::Struct::decode(bytes.as_slice()) {
                    Ok(whole) => {
                        let mut carried = serde_json::Map::new();
                        carried.insert("@type".into(), sacred_error::A2A_STRUCT.into());
                        for (k, v) in &whole.fields {
                            carried.insert(k.clone(), json_of(v));
                        }
                        Value::Object(carried)
                    }
                    Err(e) => unread(&e),
                },
                "google.rpc.ErrorInfo" => match ErrorInfo::decode(bytes.as_slice()) {
                    Ok(info) => json!({
                        "@type": sacred_error::A2A_ERROR_INFO,
                        "reason": info.reason,
                        "domain": info.domain,
                    }),
                    Err(e) => unread(&e),
                },
                other => {
                    json!({ "@type": format!("type.googleapis.com/{other}"), "value": d.value })
                }
            }
        })
        .collect();
    let a2a = json!({ "message": said.message, "details": details });
    laye_said::here().receive_a2a(surface, &a2a.to_string())
}

pub fn reason(refused: &Error) -> &str {
    refused
        .code()
        .map_or("REFUSED_WITHOUT_ONE", |code| code.reason.as_str())
}

pub fn gone(refused: &Error) -> bool {
    matches!(
        reason(refused),
        "REASON_ENDED" | "REASON_PAST_ITS_TIME" | "REASON_STARTED_ANEW" | "REASON_NEVER_STARTED"
    )
}

/// 「[Opus 5.6] Nothing was done, and later it may be: the service says so, the agent's last one still goes, the」
/// 「[Opus 5.6] phone is full, or the service was not reached.」
fn again(refused: &Error) -> bool {
    match refused.code() {
        Some(code) if code.domain == "remote-notification-service" => matches!(
            code.reason.as_str(),
            "REASON_AGAIN" | "REASON_NAME_TAKEN" | "REASON_TOO_MANY"
        ),
        _ => true,
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::let_underscore_must_use
)]
mod tests {
    use super::*;

    /// 「[Opus 5.5] What the service answered an unsigned Start with, 2026-12-20 22:03:33 UTC, as it came.」
    const REFUSED: &str = r#"{"code":"unauthenticated","message":"the call was not let in","details":[{"type":"google.rpc.ErrorInfo","value":"Cg5SRUFTT05fVU5LTk9XThIbcmVtb3RlLW5vdGlmaWNhdGlvbi1zZXJ2aWNl","debug":{"reason":"REASON_UNKNOWN","domain":"remote-notification-service"}},{"type":"google.protobuf.Struct","value":"CvgDCgtzYWNyZWRFcnJvchLoAyrlAwpPCgRjb2RlEkcqRQonCgZkb21haW4SHRobcmVtb3RlLW5vdGlmaWNhdGlvbi1zZXJ2aWNlChoKBnJlYXNvbhIQGg5SRUFTT05fVU5LTk9XTgozCgJpZBItGityZW1vdGUtbm90aWZpY2F0aW9uLXNlcnZpY2UtMTc5NzgwNDIxMzA1NC0yChwKCHNldmVyaXR5EhAaDlNFVkVSSVRZX0VSUk9SCioKB3N1cmZhY2USHxodL3Jucy52MS5BY3Rpdml0eVNlcnZpY2UvU3RhcnQKIgoFdGl0bGUSGRoXdGhlIGNhbGwgd2FzIG5vdCBsZXQgaW4KJgoCYXQSIBoeMjAyNi0xMi0yMFQyMjowMzozMy4wNTQxNjY5MjhaCsYBCgVjaGFpbhK8ATK5AQq2ASqzAQonCgZzb3VyY2USHRobcmVtb3RlLW5vdGlmaWNhdGlvbi1zZXJ2aWNlCi0KCGxvY2F0aW9uEiEaH21haW4uKCpzZXJ2aWNlKS5zaWduZWQuZnVuYzE6ODEKWQoHbWVzc2FnZRJOGkxhIGNhbGxlciBpcyBrbm93biBieSB0aGUgc2lnbmF0dXJlIGRxIHB1dHMgb24gaXRzIHJlcXVlc3QsIGFuZCB0aGlzIGhhcyBub25l","debug":{"sacredError":{"at":"2026-12-20T22:03:33.054166928Z","chain":[{"location":"main.(*service).signed.func1:81","message":"a caller is known by the signature dq puts on its request, and this has none","source":"remote-notification-service"}],"code":{"domain":"remote-notification-service","reason":"REASON_UNKNOWN"},"id":"remote-notification-service-1797804213054-2","severity":"SEVERITY_ERROR","surface":"/rns.v1.ActivityService/Start","title":"the call was not let in"}}}]}"#;

    fn asked_by(agent: &str) -> OnThePhone {
        OnThePhone {
            session: "did:key:z6MkSession".into(),
            agent: agent.into(),
            ends: 1_797_873_900,
            start_ends: 1_797_805_500,
            start: "did:key:z6MkLaye/Cumulus#0123456789abcdef".into(),
            ..OnThePhone::default()
        }
    }

    fn question(name: &str, options: &[&str]) -> Question {
        Question {
            name: name.into(),
            says: "Ship it?".into(),
            options: options.iter().map(|&o| o.into()).collect(),
        }
    }

    #[test]
    fn a_question_is_started_fed_and_asked_with_its_options_and_then_its_answer_is_listened_for() {
        let (first, second) = (
            question("1", &["yes", "no"]),
            question("2", &["red", "blue"]),
        );
        let mut row = OnThePhone::default();
        assert_eq!(next(&row, None), Does::Forget);
        assert_eq!(next(&row, Some(&first)), Does::Start);
        row.start = "s".into();
        row.displayed = "1".into();
        assert_eq!(
            next(&row, Some(&first)),
            Does::Feed,
            "an ask asks of a feed"
        );
        row.fed = "1".into();
        assert_eq!(next(&row, Some(&first)), Does::Ask);
        row.asked = "1".into();
        assert_eq!(next(&row, Some(&first)), Does::Listen);
        assert_eq!(
            next(&row, Some(&second)),
            Does::StartAnew,
            "answered in laye's App: the service still asks the first"
        );
        row.answered = "1".into();
        assert_eq!(next(&row, Some(&second)), Does::Feed);
        assert_eq!(
            next(&row, None),
            Does::Forget,
            "answered: the service ends it"
        );
        row.displayed = "2".into();
        assert_eq!(
            next(&row, None),
            Does::Close,
            "the second was answered in the terminal"
        );
        row.asked = "2".into();
        assert_eq!(
            next(&row, None),
            Does::End,
            "asked, and not answered on the phone"
        );
    }

    #[test]
    fn a_question_is_listened_for_less_often_once_it_waits_long() {
        let row = asked_by("Cumulus");
        let asked_at = row.ends - LASTS;
        assert_eq!(listens_every(&row, asked_at), LISTENS_EVERY);
        assert_eq!(
            listens_every(&row, asked_at + JUST_ASKED),
            LISTENS_LATER_EVERY
        );
    }

    #[test]
    fn a_question_asked_again_is_another_proposal() {
        let ship = || question("Ship it?", &["yes", "no"]);
        assert_eq!(ship().after("Which colour?"), ship());
        assert_ne!(ship().after("Ship it?").name, "Ship it?");
    }

    #[test]
    fn a_question_without_options_is_displayed_and_rests() {
        let mut row = asked_by("Cumulus");
        row.displayed = "1".into();
        assert_eq!(next(&row, Some(&question("1", &[]))), Does::Rest);
        assert_eq!(next(&row, Some(&question("2", &[]))), Does::Feed);
        row.without_options = "1".into();
        assert_eq!(
            next(&row, Some(&question("1", &["yes", "no"]))),
            Does::Rest,
            "the service refused its options"
        );
    }

    #[test]
    fn a_press_says_its_option_and_the_question_it_is_on() {
        let asked = asking(
            &asked_by("Cumulus"),
            &question("question 1 of 2", &["Ship it", "Wait"]),
        );
        assert_eq!(
            (asked.proposal.as_str(), asked.of.as_str()),
            ("question 1 of 2", "question 1 of 2")
        );
        let shows = created(&asked.a2ui);
        let approval = &shows["components"][1];
        assert_eq!(approval["options"][0]["label"], "Ship it");
        assert_eq!(approval["options"][1]["label"], "Wait");
        assert_eq!(
            approval["options"][0]["means"],
            Value::Null,
            "drawn as its own words"
        );
        assert_eq!(
            approval["action"]["event"]["context"]["proposal"],
            "question 1 of 2"
        );
    }

    fn created(a2ui: &[prost_types::Struct]) -> Value {
        let whole = json_of(&prost_types::Value {
            kind: Some(prost_types::value::Kind::StructValue(a2ui[0].clone())),
        });
        whole["createSurface"].clone()
    }

    // "i am saying it sthe agent name"
    #[test]
    fn a_start_is_named_for_the_agent_and_displays_the_question() {
        let asked = starting(
            "iphone",
            &asked_by("Cumulus"),
            &question("a question", &["yes", "no"]),
        );
        assert_eq!(
            (
                asked.activity.as_str(),
                asked.word.as_str(),
                asked.title.as_str(),
                asked.phone.as_str()
            ),
            ("Cumulus", "Cumulus", "Cumulus", "iphone")
        );
        assert_eq!(asked.ends.unwrap().seconds, 1_797_805_500);
        let shows = created(&asked.a2ui);
        assert_eq!(shows["surfaceId"], "activity/Cumulus");
        assert_eq!(shows["dataModel"]["title"], "Ship it?");
        assert_eq!(shows["components"][1]["title"], "Ship it?");
        assert_eq!(shows["components"][1]["options"], json!([]));
        assert_eq!(shows["metadata"]["due"], 1_797_805_500f64);
    }

    #[test]
    fn the_lock_screen_s_alert_does_not_say_the_question() {
        let asked = starting(
            "iphone",
            &asked_by("Cumulus"),
            &question("a question", &["yes", "no"]),
        );
        assert_eq!(asked.body, "asks you something");
    }

    #[test]
    fn every_agent_s_name_makes_a_word_the_service_takes() {
        for (agent, says) in [
            ("Sandal", "Sandal"),
            ("Opportunist", "Opportu"),
            ("Network Efficiency Automata", "Network"),
        ] {
            assert_eq!(word(agent), says);
        }
    }

    #[test]
    fn an_end_names_its_start_and_has_no_time_left() {
        let asked = ending(&asked_by("Cumulus"), 1_797_804_600);
        assert_eq!(asked.start, "did:key:z6MkLaye/Cumulus#0123456789abcdef");
        assert_eq!(asked.unanswered, "");
        assert_eq!(created(&asked.a2ui)["metadata"]["due"], 1_797_804_600f64);
    }

    #[test]
    fn the_longest_question_fits_in_one_push() {
        let long = "\u{1F680}".repeat(2000);
        let shows = surface(
            "Cumulus",
            &line(&long, QUESTION_AT_MOST),
            1_797_805_500,
            None,
        );
        assert!(
            shows.to_string().len() < 3500,
            "{}",
            shows.to_string().len()
        );
    }

    // "The ERROR is never collapsed, dropped, swallowed, truncated or suppressed;"
    #[test]
    fn the_service_s_refusal_arrives_as_it_made_it() {
        let failure = refused(
            "https://rns.example/rns.v1.ActivityService/Start",
            REFUSED.as_bytes(),
        );
        assert_eq!(failure.id(), "remote-notification-service-1797804213054-2");
        assert_eq!(failure.title(), "the call was not let in");
        assert_eq!(failure.context().surface, "/rns.v1.ActivityService/Start");
        assert_eq!(reason(&failure), "REASON_UNKNOWN");
        assert!(
            serde_json::to_value(&failure)
                .unwrap()
                .to_string()
                .contains(
                    "a caller is known by the signature dq puts on its request, and this has none"
                )
        );
        assert!(!again(&failure));
    }

    #[test]
    fn an_answer_that_is_no_connect_error_is_kept_whole() {
        let failure = refused("https://rns.example", b"<html>Bad Gateway</html>");
        assert_eq!(failure.raw(), Some("<html>Bad Gateway</html>"));
        assert_ne!(
            reason(&failure),
            asked_by("Cumulus").refused,
            "it is reported"
        );
        assert!(again(&failure));
    }
}
