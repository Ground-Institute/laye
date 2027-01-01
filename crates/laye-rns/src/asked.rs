//! 「[Opus 5.5] Where a session asks its person (POST), asks after the answer (GET /<id>), and says its terminal took」
//! 「[Opus 5.5] the answer first (POST /<id>/answered) (Ground-Code source/asked.d).」
//! 「[Opus 5.6] POST /<id>/refused says that what the person allowed was refused after their answer.」

use sacred_error::Error;
use laye_said::{Refusable, broke};
use laye_said::Store;
use laye_said::collected::{self, Collections};
use laye_said::governance::say;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{Phone, Service};

pub const ASKED_PATH: &str = "/laye/asked";

/// 「[Opus 5.6] What a session is answered, and what became of its question where something did: a line of it.」
#[derive(Debug)]
pub struct Became {
    pub answer: Refusable<Value>,
    pub changed: Option<String>,
}

impl From<Refusable<Value>> for Became {
    fn from(answer: Refusable<Value>) -> Self {
        Self {
            answer,
            changed: None,
        }
    }
}

/// 「[Opus 5.5] What a session asks: AskUserQuestion's input, of which laye reads the questions.」
#[derive(Deserialize)]
struct Asking {
    questions: Vec<collected::Question>,
    // "the provenance line being accurate in it is important to me."
    /// 「[Opus 5.5] Beside AskUserQuestion's input, what the session hands with it (ground asked.d): its provenance line」
    /// 「[Opus 5.5] before the turn it asks in, and the last of what was said, which the App draws above the question.」
    #[serde(default)]
    line: String,
    #[serde(default)]
    said: Vec<collected::Spoken>,
}

#[derive(Deserialize)]
struct Here {
    #[serde(default)]
    answers: serde_json::Map<String, Value>,
}

#[derive(Deserialize)]
struct Refused {
    why: String,
}

// "the next time i will be randomly facing a multiple choice question in a terminal screen in tmux on my laptop, while i am somewhere else"
// "it arrives to me on my phone / via laye / as a live activity / and i answer from my phone"
/// 「[Opus 5.5] A session's question to its person: kept for them and shown on their phone at」
/// 「[Opus 5.5] once; what became of it; or that its terminal answered it. `rest` is what comes after ASKED_PATH.」
pub async fn answered<S: Store, R: Service>(
    held: &Collections<'_, S>,
    phone: Option<&Phone<'_, S, R>>,
    subject: &str,
    method: &str,
    rest: &str,
    body: &[u8],
    now: u64,
) -> Became {
    let post = method == "POST";
    match rest
        .strip_prefix('/')
        .map(|r| r.split_once('/').unwrap_or((r, "")))
    {
        None if post && rest.is_empty() => asks(held, phone, subject, body, now).await,
        Some((id, "")) if method == "GET" && !id.is_empty() => {
            now_of(held, phone, subject, id).await.into()
        }
        Some((id, "answered")) if post && !id.is_empty() => {
            here(held, subject, id, body, now).await
        }
        Some((id, "refused")) if post && !id.is_empty() => {
            refused_after(held, phone, subject, id, body).await
        }
        _ => Err((
            404,
            broke(say(
                "is-asked-with-post-and-what-became",
                &[("asked-path", ASKED_PATH)],
            )),
        ))
        .into(),
    }
}

fn not_kept(why: Error) -> (u16, Error) {
    (503, why)
}

async fn now_of<S: Store, R: Service>(
    held: &Collections<'_, S>,
    phone: Option<&Phone<'_, S, R>>,
    subject: &str,
    id: &str,
) -> Refusable<Value> {
    let Some(mut now) = held.asked_now(subject, id).await.map_err(not_kept)? else {
        return Err((
            404,
            broke(say(
                "asked-nothing-at-laye-that-is",
                &[("subject", subject), ("id", id)],
            )),
        ));
    };
    // "control is hidden from me"
    // 「[Fable 5.2] A question the phone does not show as it should says so to the session that waits on it.」
    if let Some(phone) = phone
        && now.get("state").and_then(Value::as_str) == Some("waiting")
        && let Some(why) = phone.refusal(id).await.unwrap_or_else(|why| Some(why.to_string()))
        && let Some(now) = now.as_object_mut()
    {
        now.insert("phone".into(), why.into());
    }
    Ok(now)
}

/// 「[Opus 5.5] The session's terminal took the answer first: the phone no longer shows it.」
async fn here<S: Store>(
    held: &Collections<'_, S>,
    subject: &str,
    id: &str,
    body: &[u8],
    now: u64,
) -> Became {
    let here = match serde_json::from_slice::<Here>(body) {
        Ok(here) => here,
        Err(e) => {
            return Err((
                400,
                broke(say(
                    "what-the-terminal-answered-is-answers",
                    &[("error", &e.to_string())],
                )),
            ))
            .into();
        }
    };
    let became = if here.answers.is_empty() {
        "is no longer waited for, and has no answer"
    } else {
        "was answered in its terminal"
    };
    match held.asked_here(subject, id, here.answers, now).await {
        Ok(true) => Became {
            answer: Ok(json!({ "answered": id })),
            changed: Some(format!(
                "{subject}'s question {id} {became}: the phone no longer shows it"
            )),
        },
        Ok(false) => Err((
            404,
            broke(say(
                "asks-nothing-at-laye-that-is",
                &[("subject", subject), ("id", id)],
            )),
        ))
        .into(),
        Err(why) => Err(not_kept(why)).into(),
    }
}

async fn asks<S: Store, R: Service>(
    held: &Collections<'_, S>,
    phone: Option<&Phone<'_, S, R>>,
    subject: &str,
    body: &[u8],
    now: u64,
) -> Became {
    match held.admitted(subject).await {
        Ok(true) => {}
        Ok(false) => return Err((403, broke(say("no-person-to-ask", &[("did", subject)])))).into(),
        Err(why) => return Err(not_kept(why)).into(),
    }
    let questions = match serde_json::from_slice::<Asking>(body)
        .map_err(|e| {
            broke(say(
                "what-is-asked-is-askuserquestions-input-with",
                &[("error", &e.to_string())],
            ))
        })
        .and_then(|a| {
            collected::Asked::of(a.questions).map(|asked| collected::Asked {
                line: a.line,
                said: a.said,
                ..asked
            })
        }) {
        Ok(questions) => questions,
        Err(why) => return Err((400, why)).into(),
    };
    let (called, person) = match (
        held.called(subject).await,
        held.person_of_agent(subject).await,
    ) {
        (Ok(called), Ok(person)) => (called, person),
        (Err(why), _) | (_, Err(why)) => return Err((409, why)).into(),
    };
    let first = questions
        .question()
        .map(|q| q.question.clone())
        .unwrap_or_default();
    let of = questions.questions.len();
    let id = match held.ask(subject, &called, &person, questions, now).await {
        Ok(id) => id,
        Err(why) => return Err(not_kept(why)).into(),
    };
    if let Some(phone) = phone {
        phone.asks(subject, &id, &called).await;
    }
    Became {
        answer: Ok(json!({ "id": id })),
        changed: Some(format!(
            "{called} asks {person} {of} question(s), as {id}: {first}"
        )),
    }
}

// "the phone did not tell me, the activity is still there."
/// 「[Opus 5.6] Only of an answer the person gave here: one given in the terminal was refused where they sit.」
async fn refused_after<S: Store, R: Service>(
    held: &Collections<'_, S>,
    phone: Option<&Phone<'_, S, R>>,
    subject: &str,
    id: &str,
    body: &[u8],
) -> Became {
    let refused = match serde_json::from_slice::<Refused>(body) {
        Ok(refused) => refused,
        Err(e) => {
            return Err((
                400,
                broke(say(
                    "what-refused-an-answer-is-why",
                    &[("error", &e.to_string())],
                )),
            ))
            .into();
        }
    };
    let answer = match held.answer_of(subject, id).await {
        Ok(Some(answer)) => answer,
        Ok(None) => {
            return Err((
                404,
                broke(say(
                    "asked-nothing-at-laye-that-is",
                    &[("subject", subject), ("id", id)],
                )),
            ))
            .into();
        }
        Err(why) => return Err(not_kept(why)).into(),
    };
    let called = match held.called(subject).await {
        Ok(called) => called,
        Err(why) => return Err((409, why)).into(),
    };
    let became = say(
        "answered-and-refused",
        &[("answer", &answer), ("why", &refused.why)],
    );
    if let Some(phone) = phone
        && let Err(why) = phone.tells(subject, id, &called, &became).await
    {
        return Err(not_kept(why)).into();
    }
    Became {
        answer: Ok(json!({ "refused": id })),
        changed: Some(format!("{called}'s question {id}: {became}")),
    }
}
