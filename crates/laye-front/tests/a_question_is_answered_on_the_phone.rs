#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

// "the next time i will be randomly facing a multiple choice question in a terminal screen in tmux on my laptop, while i am somewhere else"
// "it arrives to me on my phone / via laye / as a live activity / and i answer from my phone"
// 「[Opus 5.5] A session's question is answered by its person's presses, and what became of it is」
// 「[Opus 5.5] where the session asks. Runs a real etcd, the `etcd` on PATH or the one $ETCD names.」


use hyper_util::client::legacy::Client;
use hyper_util::rt::TokioExecutor;
use laye_front::collected::{Act, Asked, By, Choice, Collections, Question};
use laye_front::etcd::Etcd as Store;

mod an_etcd;
use an_etcd::etcd;

// 「[Opus 5.5] The same answer the other tests read; here only its status, while etcd starts.」
#[allow(dead_code)]
struct Answer {
    status: u16,
    body: serde_json::Value,
    text: String,
    cookie: Option<String>,
}

fn store(at: &str) -> Store {
    Store::new(at, Client::builder(TokioExecutor::new()).build_http())
}

const LAYE: &str = "did:key:z6MkLayeHere";
const PERSON: &str = "google:110106507016968762213";
const SESSION: &str = "did:key:z6MkSession";

fn questions() -> Asked {
    let q = |question: &str, labels: &[&str]| Question {
        question: question.into(),
        header: "Test".into(),
        options: labels
            .iter()
            .map(|l| Choice {
                label: (*l).into(),
                description: format!("{l}, as a test"),
            })
            .collect(),
        multi_select: false,
    };
    Asked::of(vec![q("Which colour?", &["red", "blue"]), q("Which day?", &["Monday", "Sunday"])]).unwrap()
}

fn root() -> By<'static> {
    By::pressed(PERSON, true, "the island")
}

#[tokio::test]
async fn each_press_answers_what_was_shown_and_the_session_reads_the_answers() {
    let etcd = etcd("answered").await;
    let kv = store(&etcd.at);
    let held = Collections { kept: &kv, laye: LAYE };
    let id = held.ask(SESSION, "Probe", PERSON, questions(), 1000).await.unwrap();

    let now = held.asked_now(SESSION, &id).await.unwrap().unwrap();
    assert_eq!(now["state"], "waiting", "{now}");
    assert_eq!(now["shown"], "red", "{now}");
    assert!(held.asked_now("did:key:z6MkOther", &id).await.unwrap().is_none(), "another key reads the question");

    held.act(SESSION, None, &Act::Next, root(), 1001).await.unwrap();
    assert_eq!(held.asked_now(SESSION, &id).await.unwrap().unwrap()["shown"], "blue");

    // 「[Opus 5.5] What the question does not offer answers nothing.」
    let offered = Act::Choose { label: Some("green".into()) };
    assert!(held.act(SESSION, None, &offered, root(), 1002).await.is_err());
    assert_eq!(held.asked_now(SESSION, &id).await.unwrap().unwrap()["answered"], 0);

    // 「[Opus 5.5] What was chosen is answered, whichever option the island shows now.」
    held.act(SESSION, None, &Act::Choose { label: Some("red".into()) }, root(), 1003).await.unwrap();
    let now = held.asked_now(SESSION, &id).await.unwrap().unwrap();
    assert_eq!((now["answered"].as_u64(), now["shown"].as_str()), (Some(1), Some("Monday")), "{now}");

    // 「[Opus 5.5] A release, as laye's page and ag press it, chooses what is shown.」
    let release = Act::Release { ids: vec![], says: None, into: None };
    held.act(SESSION, None, &release, root(), 1004).await.unwrap();
    let now = held.asked_now(SESSION, &id).await.unwrap().unwrap();
    assert_eq!(now["state"], "answered", "{now}");
    assert_eq!(now["by"], "ROOT", "{now}");
    assert_eq!(now["answers"], serde_json::json!({ "Which colour?": "red", "Which day?": "Monday" }));
    assert!(held.all().await.unwrap().iter().all(|c| c.waiting.is_empty()), "an answered question still waits");
}

#[tokio::test]
async fn a_question_denied_is_said_denied_and_an_edit_answers_in_the_persons_words() {
    let etcd = etcd("denied").await;
    let kv = store(&etcd.at);
    let held = Collections { kept: &kv, laye: LAYE };
    let id = held.ask(SESSION, "Probe", PERSON, questions(), 1000).await.unwrap();
    let edit = Act::Edit { id: id.clone(), says: " green ".into() };
    held.act(SESSION, None, &edit, root(), 1001).await.unwrap();
    held.act(SESSION, None, &Act::Cancel { id: None }, root(), 1002).await.unwrap();
    let now = held.asked_now(SESSION, &id).await.unwrap().unwrap();
    assert_eq!(now["state"], "denied", "{now}");
    assert_eq!(now["answers"], serde_json::json!({}), "{now}");

    let id = held.ask(SESSION, "Probe", PERSON, questions(), 2000).await.unwrap();
    held.act(SESSION, None, &Act::Edit { id: id.clone(), says: " green ".into() }, root(), 2001).await.unwrap();
    held.act(SESSION, None, &Act::Choose { label: None }, root(), 2002).await.unwrap();
    let now = held.asked_now(SESSION, &id).await.unwrap().unwrap();
    assert_eq!(now["answers"], serde_json::json!({ "Which colour?": "green", "Which day?": "Monday" }), "{now}");
}

#[tokio::test]
async fn a_question_answered_in_its_terminal_no_longer_waits_on_the_phone() {
    let etcd = etcd("here").await;
    let kv = store(&etcd.at);
    let held = Collections { kept: &kv, laye: LAYE };
    let id = held.ask(SESSION, "Probe", PERSON, questions(), 1000).await.unwrap();
    assert!(held.asking(SESSION, &id).await.unwrap().is_some());
    let answers = serde_json::json!({ "Which colour?": "blue", "Which day?": "Sunday" });
    let answers = answers.as_object().unwrap().clone();
    assert!(held.asked_here(SESSION, &id, answers.clone(), 1001).await.unwrap());
    assert!(!held.asked_here(SESSION, "nothing", answers, 1002).await.unwrap());
    assert!(held.asking(SESSION, &id).await.unwrap().is_none(), "answered in its terminal, it still waits");
    let now = held.asked_now(SESSION, &id).await.unwrap().unwrap();
    assert_eq!((now["state"].as_str(), now["by"].as_str()), (Some("answered"), Some("its terminal")), "{now}");
    assert!(held.all().await.unwrap().iter().all(|c| c.waiting.is_empty()));
}

#[tokio::test]
async fn more_than_one_option_answers_a_question_that_takes_more() {
    let etcd = etcd("many").await;
    let kv = store(&etcd.at);
    let held = Collections { kept: &kv, laye: LAYE };
    let mut asked = questions();
    asked.questions[0].multi_select = true;
    let id = held.ask(SESSION, "Probe", PERSON, asked, 1000).await.unwrap();
    held.act(SESSION, None, &Act::Choose { label: Some("red, blue".into()) }, root(), 1001).await.unwrap();
    // 「[Opus 5.5] The second question takes one.」
    assert!(held.act(SESSION, None, &Act::Choose { label: Some("Monday, Sunday".into()) }, root(), 1002).await.is_err());
    held.act(SESSION, None, &Act::Choose { label: Some("Sunday".into()) }, root(), 1003).await.unwrap();
    let now = held.asked_now(SESSION, &id).await.unwrap().unwrap();
    assert_eq!(now["answers"], serde_json::json!({ "Which colour?": "red, blue", "Which day?": "Sunday" }), "{now}");
}
