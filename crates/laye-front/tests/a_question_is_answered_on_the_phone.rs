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

use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use bytes::Bytes;
use http_body_util::{BodyExt, Full};
use hyper::Request;
use hyper_util::client::legacy::Client;
use hyper_util::rt::{TokioExecutor, TokioIo};
use laye_front::collected::{Act, Asked, By, Choice, Collections, Question};
use laye_front::etcd::Etcd as Store;
use tokio::net::TcpListener;

struct Etcd {
    child: Child,
    at: String,
    data: PathBuf,
}

impl Drop for Etcd {
    fn drop(&mut self) {
        if let Err(e) = self.child.kill() {
            eprintln!("the etcd of this test was not stopped: {e}");
        }
        if let Err(e) = self.child.wait() {
            eprintln!("the etcd of this test did not end: {e}");
        }
        if let Err(e) = std::fs::remove_dir_all(&self.data) {
            eprintln!("{} was not removed: {e}", self.data.display());
        }
    }
}

async fn free_addr() -> SocketAddr {
    let held = TcpListener::bind("127.0.0.1:0").await.unwrap();
    held.local_addr().unwrap()
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("laye-asked-{name}-{}", std::process::id()));
    if let Err(e) = std::fs::remove_dir_all(&dir) {
        assert_eq!(e.kind(), std::io::ErrorKind::NotFound, "{e}");
    }
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

async fn etcd(name: &str) -> Etcd {
    let binary = std::env::var("ETCD").unwrap_or_else(|_| "etcd".into());
    let client = free_addr().await;
    let peer = free_addr().await;
    let data = scratch(&format!("{name}-etcd"));
    let child = Command::new(&binary)
        .args(["--name", "t", "--data-dir"])
        .arg(&data)
        .args([
            "--listen-client-urls",
            &format!("http://{client}"),
            "--advertise-client-urls",
            &format!("http://{client}"),
            "--listen-peer-urls",
            &format!("http://{peer}"),
            "--initial-advertise-peer-urls",
            &format!("http://{peer}"),
            "--initial-cluster",
            &format!("t=http://{peer}"),
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap_or_else(|e| panic!("{binary} did not start; these tests run a real etcd: {e}"));
    let etcd = Etcd {
        child,
        at: format!("http://{client}"),
        data,
    };
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        if let Ok(answer) = ask(
            client,
            "127.0.0.1",
            "POST",
            "/v3/kv/range",
            "",
            r#"{"key":"AA=="}"#,
        )
        .await
            && answer.status == 200
        {
            return etcd;
        }
        assert!(Instant::now() < deadline, "etcd at {client} never answered");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

// 「[Opus 5.5] The same answer the other tests read; here only its status, while etcd starts.」
#[allow(dead_code)]
struct Answer {
    status: u16,
    body: serde_json::Value,
    text: String,
    cookie: Option<String>,
}

async fn ask(
    to: SocketAddr,
    host: &str,
    method: &str,
    path: &str,
    cookie: &str,
    body: &str,
) -> Result<Answer, String> {
    asked(to, host, method, path, cookie, "", body).await
}

async fn asked(
    to: SocketAddr,
    host: &str,
    method: &str,
    path: &str,
    cookie: &str,
    authorization: &str,
    body: &str,
) -> Result<Answer, String> {
    let stream = tokio::net::TcpStream::connect(to)
        .await
        .map_err(|e| e.to_string())?;
    let (mut sender, conn) = hyper::client::conn::http1::handshake(TokioIo::new(stream))
        .await
        .map_err(|e| e.to_string())?;
    tokio::spawn(conn);
    let mut req = Request::builder()
        .method(method)
        .uri(path)
        .header("host", host)
        .header("content-type", "application/json");
    if !cookie.is_empty() {
        req = req.header("cookie", cookie);
    }
    if !authorization.is_empty() {
        req = req.header("authorization", authorization);
    }
    let resp = sender
        .send_request(req.body(Full::new(Bytes::from(body.to_string()))).unwrap())
        .await
        .map_err(|e| e.to_string())?;
    let status = resp.status().as_u16();
    let cookie = resp
        .headers()
        .get("set-cookie")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(';').next())
        .map(str::to_string);
    let bytes = resp
        .into_body()
        .collect()
        .await
        .map_err(|e| e.to_string())?
        .to_bytes();
    let text = String::from_utf8_lossy(&bytes).into_owned();
    Ok(Answer {
        status,
        body: serde_json::from_str(&text).unwrap_or(serde_json::Value::Null),
        text,
        cookie,
    })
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
