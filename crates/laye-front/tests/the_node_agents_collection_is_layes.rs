#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

// "yeah, because right now, i dont even see the outgoing towards node agent in ag right? yeah thats fucked up as well"
// "yes, you move that to laye too"
//
// What QNTX hands laye for its own agent waits beside everything else on the
// person, and once released is news laye hands back to QNTX. Each test runs a
// real etcd, the `etcd` on PATH or the one $ETCD names.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use bytes::Bytes;
use http_body_util::{BodyExt, Full};
use hyper::Request;
use hyper_util::client::legacy::Client;
use hyper_util::rt::{TokioExecutor, TokioIo};
use laye_front::collected::{Act, Collections, NEWS, News, Whose};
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
    let dir = std::env::temp_dir().join(format!("laye-passkeys-{name}-{}", std::process::id()));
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

// The same answer the other tests read; here only its status, while etcd starts.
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
const LAMPLIGHTER: &str = "did:key:z6MkLamplighter";
const PERSON: &str = "google:110106507016968762213";

#[tokio::test]
async fn what_is_released_for_the_nodes_agent_is_news_laye_hands_back() {
    let etcd = etcd("node-agent").await;
    let kv = store(&etcd.at);
    let held = Collections {
        kept: &kv,
        laye: LAYE,
    };
    let whose = Whose {
        person: PERSON.into(),
        node: true,
        quiet: false,
        ..Whose::default()
    };
    held.collect(
        LAMPLIGHTER,
        "Lamplighter",
        "did:key:z6MkAlder",
        "Alder",
        "the build is green",
        &[],
        "c1",
        &whose,
        1_795_000_000,
    )
    .await
    .unwrap();
    let all = held.all().await.unwrap();
    let waits = all.iter().find(|c| c.did == LAMPLIGHTER).unwrap();
    assert!(waits.node);
    assert_eq!(waits.person, PERSON);

    held.act(
        LAMPLIGHTER,
        None,
        &Act::Release {
            ids: Vec::new(),
            says: None,
            into: None,
        },
        PERSON,
        1_795_000_060,
    )
    .await
    .unwrap();
    let news: Vec<News> = kv
        .under(NEWS)
        .await
        .unwrap()
        .into_iter()
        .map(|(_, kv)| serde_json::from_slice(&kv.value).unwrap())
        .collect();
    assert_eq!(news.len(), 1);
    assert!(
        news[0].node,
        "what was released for the node's agent is not marked the node's"
    );
    assert_eq!(news[0].for_person, PERSON);
    assert_eq!(news[0].did, LAMPLIGHTER);
    assert!(news[0].note.contains("the build is green"));
}

// "but what ChatGPT or anyone should receive is an easy way to check later what the result is no?"
//
// 「[Fable 5.2] Whoever said something to the node's agent asks after the one Task it was」
// 「[Fable 5.2] answered with: it waits on a person, then it is the agent's turn, and when」
// 「[Fable 5.2] the node says how the turn ended, that Task holds what the agent answered.」
#[tokio::test]
async fn the_task_of_a_released_say_holds_what_came_of_it() {
    let etcd = etcd("turned").await;
    let kv = store(&etcd.at);
    let held = Collections {
        kept: &kv,
        laye: LAYE,
    };
    let whose = Whose {
        person: PERSON.into(),
        node: true,
        quiet: false,
        ..Whose::default()
    };
    let said = held
        .collect(
            LAMPLIGHTER,
            "Lamplighter",
            "did:key:z6MkAlder",
            "Alder",
            "how long has the box been up?",
            &[],
            "c1",
            &whose,
            1_795_000_000,
        )
        .await
        .unwrap();
    let waits = held.task(&said.id).await.unwrap().unwrap();
    assert_eq!(waits.state, "TASK_STATE_INPUT_REQUIRED");

    held.act(
        LAMPLIGHTER,
        None,
        &Act::Release {
            ids: Vec::new(),
            says: None,
            into: None,
        },
        PERSON,
        1_795_000_060,
    )
    .await
    .unwrap();
    let released = held.task(&said.id).await.unwrap().unwrap();
    assert_eq!(released.state, "TASK_STATE_WORKING");
    // "the turn that follows from releasing, the live activity needs to remain on screen until that turn has actually ended, that is the true end, not me releasing but the full end of it"
    let runs = held.all().await.unwrap();
    assert_eq!(runs.len(), 1);
    assert!(runs[0].waiting.is_empty());
    assert_eq!(runs[0].turning.len(), 1);
    assert_eq!(runs[0].turning[0].says, "how long has the box been up?");
    assert_eq!(runs[0].turning[0].ended, "");
    assert!(laye_front::island::shown(&[&runs[0]]).is_some());

    assert!(
        held.turned(
            &said.id,
            "TASK_STATE_COMPLETED",
            "Up 3 days. Nothing else to say.",
            1_795_000_073
        )
        .await
        .unwrap()
    );
    // "and i see the first sentence of the last message of an agent in the live activity as the last thing"
    // "and that is the thing to dismiss or be dismissed automatically after 25 minutes"
    let answered = held.all().await.unwrap();
    assert_eq!(answered[0].turning[0].state, "TASK_STATE_COMPLETED");
    assert_eq!(
        answered[0].turning[0].answered,
        "Up 3 days. Nothing else to say."
    );
    let shown = laye_front::island::shown(&[&answered[0]]).unwrap();
    assert_eq!(
        shown["a2ui"][0]["createSurface"]["dataModel"]["title"],
        "Up 3 days."
    );
    let mut after_25 = answered[0].clone();
    after_25.without_gone(1_795_000_073 + 25 * 60);
    assert!(laye_front::island::shown(&[&after_25]).is_none());
    held.act(LAMPLIGHTER, None, &Act::Dismiss, PERSON, 1_795_000_100)
        .await
        .unwrap();
    let dismissed = held.all().await.unwrap();
    assert!(dismissed[0].turning.is_empty());
    assert!(laye_front::island::shown(&[&dismissed[0]]).is_none());
    let ended = held.task(&said.id).await.unwrap().unwrap();
    assert_eq!(ended.state, "TASK_STATE_COMPLETED");
    assert_eq!(ended.says, "Up 3 days. Nothing else to say.");
    assert_eq!(
        ended.a2a()["status"]["message"]["parts"][0]["text"],
        "Up 3 days. Nothing else to say."
    );

    // 「[Fable 5.2] A Task laye does not keep is none it writes.」
    assert!(
        !held
            .turned("no-such-task", "TASK_STATE_COMPLETED", "x", 1_795_000_200)
            .await
            .unwrap()
    );
    assert!(held.task("no-such-task").await.unwrap().is_none());
}

// "im seeing the room wake one"
// "and i cant get rid of it"
//
// 「[Opus 5.6] A node that ends while the turn runs never says how it ended. The person takes it off.」
#[tokio::test]
async fn a_turn_nobody_says_the_end_of_is_dismissed() {
    let etcd = etcd("unended").await;
    let kv = store(&etcd.at);
    let held = Collections {
        kept: &kv,
        laye: LAYE,
    };
    let whose = Whose {
        person: PERSON.into(),
        node: true,
        ..Whose::default()
    };
    let release = Act::Release {
        ids: Vec::new(),
        says: None,
        into: None,
    };
    let mut tasks = Vec::new();
    for (context, says, at) in [
        ("c1", "GitHub woke you", 1_795_000_000),
        ("c2", "how long has the box been up?", 1_795_000_100),
    ] {
        let said = held
            .collect(
                LAMPLIGHTER,
                "Lamplighter",
                "did:key:z6MkAlder",
                "Alder",
                says,
                &[],
                context,
                &whose,
                at,
            )
            .await
            .unwrap();
        held.act(LAMPLIGHTER, None, &release, PERSON, at + 60)
            .await
            .unwrap();
        tasks.push(said.id);
    }
    held.turned(&tasks[1], "TASK_STATE_COMPLETED", "Up 3 days.", 1_795_000_170)
        .await
        .unwrap();
    let left = |all: Vec<laye_said::collected::Collected>| -> Vec<String> {
        all.into_iter()
            .flat_map(|c| c.turning)
            .map(|t| t.says)
            .collect()
    };
    assert_eq!(left(held.all().await.unwrap()).len(), 2);

    held.act(LAMPLIGHTER, None, &Act::Dismiss, PERSON, 1_795_000_180)
        .await
        .unwrap();
    assert_eq!(
        left(held.all().await.unwrap()),
        ["GitHub woke you"],
        "what was answered goes first, and the turn that runs stays"
    );
    held.act(LAMPLIGHTER, None, &Act::Dismiss, PERSON, 1_795_000_190)
        .await
        .unwrap();
    assert!(left(held.all().await.unwrap()).is_empty());
    assert!(
        held.act(LAMPLIGHTER, None, &Act::Dismiss, PERSON, 1_795_000_200)
            .await
            .is_err(),
        "nothing is left to dismiss"
    );

    // 「[Opus 5.6] Off the phone is not undone: a node that says the end after all is kept on the Task.」
    assert!(
        held.turned(&tasks[0], "TASK_STATE_COMPLETED", "done", 1_795_000_300)
            .await
            .unwrap()
    );
    assert!(left(held.all().await.unwrap()).is_empty());
    assert_eq!(
        held.task(&tasks[0]).await.unwrap().unwrap().state,
        "TASK_STATE_COMPLETED"
    );
}

#[tokio::test]
async fn what_wakes_nobody_is_never_due_by_itself() {
    let etcd = etcd("quiet").await;
    let kv = store(&etcd.at);
    let held = Collections {
        kept: &kv,
        laye: LAYE,
    };
    let quiet = Whose {
        person: PERSON.into(),
        node: true,
        quiet: true,
        ..Whose::default()
    };
    held.collect(
        LAMPLIGHTER,
        "Lamplighter",
        "did:key:z6MkNode",
        "GitHub",
        "#1 merged",
        &[],
        "c2",
        &quiet,
        1_795_000_000,
    )
    .await
    .unwrap();
    // Long past any wait: what wakes nobody is still not delivered.
    assert!(held.deliver_due(1_795_000_000 + 86_400).await.is_empty());
    assert!(
        kv.under(NEWS).await.unwrap().is_empty(),
        "a quiet thing alone was delivered"
    );
    let all = held.all().await.unwrap();
    assert_eq!(
        all.iter()
            .find(|c| c.did == LAMPLIGHTER)
            .unwrap()
            .waiting
            .len(),
        1
    );
}

// "i expect in my mentalmodel to have multiple pending individual collections"
// "two Keeper messages, i change one time and both change"
//
// A collection is what one agent said to one other, and its own: with its own
// time, held and released by itself.

const KEEPER: &str = "did:key:z6MkKeeper";
const ALDER: &str = "did:key:z6MkAlder";
const BIRCH: &str = "did:key:z6MkBirch";
const T0: u64 = 1_795_000_000;

async fn says(held: &Collections<'_, Store>, from_did: &str, from: &str, says: &str, at: u64) {
    held.collect(
        KEEPER,
        "Keeper",
        from_did,
        from,
        says,
        &[],
        "c",
        &Whose {
            person: PERSON.into(),
            ..Whose::default()
        },
        at,
    )
    .await
    .unwrap();
}

async fn for_keeper(held: &Collections<'_, Store>) -> Vec<laye_front::collected::Collected> {
    let mut all: Vec<_> = held
        .all()
        .await
        .unwrap()
        .into_iter()
        .filter(|c| c.did == KEEPER)
        .collect();
    all.sort_by(|a, b| a.from.cmp(&b.from));
    all
}

#[tokio::test]
async fn what_two_agents_say_to_one_are_two_collections_each_with_its_own_time() {
    let etcd = etcd("its-own").await;
    let kv = store(&etcd.at);
    let held = Collections {
        kept: &kv,
        laye: LAYE,
    };
    says(&held, ALDER, "Alder", "the tide is in", T0).await;
    says(&held, BIRCH, "Birch", "the wind is up", T0 + 600).await;
    says(&held, ALDER, "Alder", "and going out", T0 + 900).await;

    let all = for_keeper(&held).await;
    assert_eq!(all.len(), 2, "{all:?}");
    let (alder, birch) = (&all[0], &all[1]);
    assert_eq!((alder.from.as_str(), alder.waiting.len()), ("Alder", 2));
    assert_eq!((birch.from.as_str(), birch.waiting.len()), ("Birch", 1));
    assert_ne!(alder.id, birch.id);
    // Each is due the wait after the first of its own.
    assert_eq!(
        laye_front::collected::secs(&alder.due),
        T0 + laye_front::collected::WAIT
    );
    assert_eq!(
        laye_front::collected::secs(&birch.due),
        T0 + 600 + laye_front::collected::WAIT
    );

    // Held by itself: the other's time stays.
    let until = T0 + 3 * 24 * 3600;
    let after = held
        .act(
            KEEPER,
            Some(&alder.id),
            &Act::Hold { until },
            PERSON,
            T0 + 1000,
        )
        .await
        .unwrap();
    assert_eq!(after.len(), 1);
    let all = for_keeper(&held).await;
    assert_eq!(laye_front::collected::secs(&all[0].due), until);
    assert_eq!(
        laye_front::collected::secs(&all[1].due),
        T0 + 600 + laye_front::collected::WAIT
    );
}

#[tokio::test]
async fn an_act_that_names_only_the_agent_is_on_each_collection_it_is_of() {
    let etcd = etcd("only-the-agent").await;
    let kv = store(&etcd.at);
    let held = Collections {
        kept: &kv,
        laye: LAYE,
    };
    says(&held, ALDER, "Alder", "the tide is in", T0).await;
    says(&held, BIRCH, "Birch", "the wind is up", T0 + 600).await;

    // One thing by its id is where it waits, and nowhere else.
    let all = for_keeper(&held).await;
    let birchs = all[1].waiting[0].id.clone();
    let edit = Act::Edit {
        id: birchs.clone(),
        says: "the wind dropped".into(),
    };
    let after = held
        .act(KEEPER, None, &edit, PERSON, T0 + 700)
        .await
        .unwrap();
    assert_eq!(after.len(), 1);
    assert_eq!(after[0].from, "Birch");
    assert_eq!(after[0].waiting[0].says, "the wind dropped");

    // A hold that names only the agent holds everything that waits for it.
    let until = T0 + 2 * 24 * 3600;
    let after = held
        .act(KEEPER, None, &Act::Hold { until }, PERSON, T0 + 800)
        .await
        .unwrap();
    assert_eq!(after.len(), 2);

    // What Birch said is released by itself; what Alder said waits on, and
    // no sooner than the wait after the agent was delivered to.
    let release = Act::Release {
        ids: vec![birchs],
        says: None,
        into: None,
    };
    let now = T0 + 900;
    held.act(KEEPER, None, &release, PERSON, now).await.unwrap();
    let all = for_keeper(&held).await;
    assert!(all[1].waiting.is_empty(), "{:?}", all[1]);
    assert_eq!(all[0].waiting.len(), 1);
    assert_eq!(laye_front::collected::secs(&all[0].delivered), now);
    assert!(laye_front::collected::secs(&all[0].due) >= now + laye_front::collected::WAIT);
}

#[tokio::test]
async fn what_was_kept_as_one_is_taken_apart_and_nothing_that_waited_is_lost() {
    let etcd = etcd("taken-apart").await;
    let kv = store(&etcd.at);
    let held = Collections {
        kept: &kv,
        laye: LAYE,
    };
    // As laye kept it before a collection was its own: one record for the
    // agent, what two agents said in it together, held to one time.
    let until = laye_front::collected::stamp(T0 + 5 * 24 * 3600);
    let one = serde_json::json!({
        "to": "Keeper", "did": KEEPER, "model": "", "waits": "6h0m0s",
        "due": until, "held_until": until, "delivered": "",
        "failing_since": "", "tries": 0, "failure": "", "person": PERSON,
        "waiting": [
            { "from": "Alder", "from_did": ALDER, "says": "one", "at": laye_front::collected::stamp(T0), "task": "", "id": "a1", "edited": false },
            { "from": "Birch", "from_did": BIRCH, "says": "two", "at": laye_front::collected::stamp(T0 + 1), "task": "", "id": "b1", "edited": false },
            { "from": "Alder", "from_did": ALDER, "says": "three", "at": laye_front::collected::stamp(T0 + 2), "task": "", "id": "a2", "edited": false },
        ],
    });
    let key = format!("/collected/{LAYE}/{KEEPER}");
    assert!(
        kv.txn(
            &[],
            vec![laye_front::etcd::Op::Put(
                key.clone(),
                one.to_string().into_bytes(),
                laye_front::etcd::Stays::UntilTakenOut,
            )]
        )
        .await
        .unwrap()
    );

    // The next thing said to the agent finds it apart.
    says(&held, BIRCH, "Birch", "four", T0 + 10).await;

    assert!(
        kv.get(&key).await.unwrap().is_none(),
        "the one record is gone"
    );
    let all = for_keeper(&held).await;
    assert_eq!(all.len(), 2, "{all:?}");
    let ids = |c: &laye_front::collected::Collected| -> Vec<String> {
        c.waiting.iter().map(|s| s.id.clone()).collect()
    };
    assert_eq!(ids(&all[0]), ["a1", "a2"]);
    assert_eq!(ids(&all[1]).len(), 2);
    assert_eq!(ids(&all[1])[0], "b1");
    // Each keeps the time the whole was held to, and whose it is.
    for c in &all {
        assert_eq!(c.held_until, until);
        assert_eq!(c.due, until);
        assert_eq!(c.person, PERSON);
    }
}

#[tokio::test]
async fn what_is_due_goes_by_itself_and_the_rest_waits_the_wait_after_it() {
    let etcd = etcd("due-by-itself").await;
    let kv = store(&etcd.at);
    let held = Collections {
        kept: &kv,
        laye: LAYE,
    };
    says(&held, ALDER, "Alder", "early", T0).await;
    says(&held, BIRCH, "Birch", "late", T0 + 3600).await;

    // Alder's is due, Birch's is not yet.
    let now = T0 + laye_front::collected::WAIT + 1;
    let failed = held.deliver_due(now).await;
    assert!(failed.is_empty(), "{failed:?}");
    let all = for_keeper(&held).await;
    assert!(all[0].waiting.is_empty(), "what was due went: {:?}", all[0]);
    // What was not due waits on, and is due no sooner than the wait after
    // the agent was delivered to.
    assert_eq!(all[1].waiting.len(), 1);
    assert_eq!(laye_front::collected::secs(&all[1].delivered), now);
    assert_eq!(
        laye_front::collected::secs(&all[1].due),
        now + laye_front::collected::WAIT
    );
}

// "i want things that are overdue like that to still end up in ag for me to release when i start that session again, i can decide for myself for each of those due ones if i still want it or not."
/// 「[Fable 5.2] What its agent did not take is not gone: it waits for that agent again, as it was」
/// 「[Fable 5.2] said, overdue. It does not go by itself a second time, what is said after it does, and」
/// 「[Fable 5.2] its person releases each, or holds it to a time.」
#[tokio::test]
async fn what_its_agent_did_not_take_waits_for_its_person() {
    let etcd = etcd("not-taken").await;
    let kv = store(&etcd.at);
    let held = Collections {
        kept: &kv,
        laye: LAYE,
    };
    let day = 24 * 3600;
    says(&held, ALDER, "Alder", "one", T0).await;
    says(&held, ALDER, "Alder", "two", T0 + 60).await;
    let went = T0 + laye_front::collected::WAIT + 1;
    assert!(held.deliver_due(went).await.is_empty());
    assert!(for_keeper(&held).await[0].waiting.is_empty());

    // 「[Fable 5.2] It stands on the row the whole day, and waits again after it.」
    assert!(held.deliver_due(went + day - 1).await.is_empty());
    assert!(for_keeper(&held).await[0].waiting.is_empty());
    let back = went + day;
    // 「[Fable 5.2] Another laye on the same etcd leaves it: it waits again where it waited.」
    let beside = Collections {
        kept: &kv,
        laye: "did:key:z6MkAnotherLaye",
    };
    assert_eq!(beside.waits_again(back).await, (0, vec![]));
    assert!(held.deliver_due(back).await.is_empty());
    let all = for_keeper(&held).await;
    let said: Vec<&str> = all[0].waiting.iter().map(|s| s.says.as_str()).collect();
    assert_eq!(said, ["one", "two"]);
    assert_eq!(laye_front::collected::secs(&all[0].due), went);
    assert!(!all[0].missed().is_empty());
    assert_eq!(all[0].goes_at(), 0);
    let task = held.task(&all[0].waiting[0].task).await.unwrap().unwrap();
    assert_eq!(task.state, "TASK_STATE_INPUT_REQUIRED");

    // 「[Fable 5.2] Never by itself again; what is said after it goes when it is due.」
    assert!(held.deliver_due(back + 30 * day).await.is_empty());
    assert_eq!(for_keeper(&held).await[0].waiting.len(), 2);
    says(&held, ALDER, "Alder", "three", back + 30 * day).await;
    let then = back + 31 * day;
    assert!(held.deliver_due(then).await.is_empty());
    let all = for_keeper(&held).await;
    let said: Vec<&str> = all[0].waiting.iter().map(|s| s.says.as_str()).collect();
    assert_eq!(said, ["one", "two"]);

    // 「[Fable 5.2] Each is its person's to release, and to hold to a time.」
    let one = Act::Release {
        ids: vec![all[0].waiting[0].id.clone()],
        says: None,
        into: None,
    };
    held.act(&all[0].did, Some(&all[0].id), &one, PERSON, then)
        .await
        .unwrap();
    let until = then + 8 * 3600;
    held.act(&all[0].did, Some(&all[0].id), &Act::Hold { until }, PERSON, then)
        .await
        .unwrap();
    let all = for_keeper(&held).await;
    assert_eq!((all[0].waiting.len(), all[0].goes_at()), (1, until));
    assert!(held.deliver_due(until).await.is_empty());
    assert!(for_keeper(&held).await[0].waiting.is_empty());
}

// "its the move of User from QNTX to laye bro, so laye truly owns identity"
// "they are all me."
//
/// 「[Opus 5.5] What waits on a person is theirs by any route of their User, and by its id:」
/// 「[Opus 5.5] to see, to act on, and on their row. It is nobody else's, and a route no User」
/// 「[Opus 5.5] holds is only itself.」
#[tokio::test]
async fn what_waits_is_a_persons_by_any_route_of_their_user() {
    let etcd = etcd("one-human").await;
    let kv = store(&etcd.at);
    let held = Collections {
        kept: &kv,
        laye: LAYE,
    };
    let put =
        |key: &str, id: &str| laye_front::etcd::Op::Put(key.to_string(), id.as_bytes().to_vec(), laye_front::etcd::Stays::UntilTakenOut);
    kv.txn(
        &[],
        vec![
            put(&format!("/routes/{PERSON}"), "one"),
            put("/routes/github:1", "one"),
            put("/routes/github:2", "another"),
        ],
    )
    .await
    .unwrap();
    let whose = Whose {
        person: PERSON.into(),
        node: true,
        quiet: false,
        ..Whose::default()
    };
    held.collect(
        LAMPLIGHTER,
        "Lamplighter",
        "did:key:z6MkAlder",
        "Alder",
        "the build is green",
        &[],
        "c1",
        &whose,
        1_795_000_000,
    )
    .await
    .unwrap();
    for theirs in [PERSON, "github:1", "one"] {
        assert!(held.theirs(LAMPLIGHTER, theirs, "USER").await, "{theirs}");
    }
    for not in ["github:2", "another", "github:3", ""] {
        assert!(!held.theirs(LAMPLIGHTER, not, "USER").await, "{not}");
    }

    held.act(
        LAMPLIGHTER,
        None,
        &Act::Release {
            ids: Vec::new(),
            says: None,
            into: None,
        },
        "github:1",
        1_795_000_060,
    )
    .await
    .unwrap();
    let now = 1_795_000_061;
    for theirs in [PERSON, "github:1", "one"] {
        let row = held.row(theirs, now, false).await.unwrap();
        assert_eq!(row.len(), 1, "{theirs}");
        let id = row[0]["id"].as_str().unwrap();
        let seen = held.detail(id, "did:key:z6MkAsker", Some(theirs)).await;
        assert!(seen.unwrap().is_some(), "{theirs}");
        let not = held.detail(id, "did:key:z6MkAsker", Some("github:2")).await;
        assert!(not.unwrap().is_none());
    }
    for not in ["github:2", "github:3", ""] {
        assert!(held.row(not, now, false).await.unwrap().is_empty(), "{not}");
    }
}

// "if i cant approve it, it should 1. not release by itself 2. get us in a state where i can approve or deny it"
// "no, laye should be the only way"
//
/// 「[Fable 5.2] What a node beside the one laye stands in front of hands for its own agent」
/// 「[Fable 5.2] waits at laye as any collection does, and released is news for that node.」
/// 「[Fable 5.2] No other node adds to what waits for that agent.」
#[tokio::test]
async fn what_is_released_for_the_agent_of_a_node_beside_goes_to_that_node() {
    let etcd = etcd("node-beside").await;
    let kv = store(&etcd.at);
    let held = Collections {
        kept: &kv,
        laye: LAYE,
    };
    const ITS_AGENT: &str = "did:key:z6MkAgentOfT";
    const NODE_T: &str = "did:key:z6MkNodeT";
    let whose = Whose {
        person: PERSON.into(),
        node: true,
        node_did: NODE_T.into(),
        ..Whose::default()
    };
    held.collect(
        ITS_AGENT,
        "Node Agent",
        ALDER,
        "Alder",
        "which machine is this?",
        &[],
        "c1",
        &whose,
        T0,
    )
    .await
    .unwrap();
    let all = held.all().await.unwrap();
    let waits = all.iter().find(|c| c.did == ITS_AGENT).unwrap();
    assert_eq!(waits.node_did, NODE_T);

    // The node laye stands in front of hands nothing for another node's agent.
    let front = Whose {
        person: PERSON.into(),
        node: true,
        ..Whose::default()
    };
    let refused = held
        .collect(
            ITS_AGENT,
            "Node Agent",
            BIRCH,
            "Birch",
            "and this?",
            &[],
            "c2",
            &front,
            T0 + 1,
        )
        .await;
    assert!(refused.is_err(), "{refused:?}");

    held.act(
        ITS_AGENT,
        None,
        &Act::Release {
            ids: Vec::new(),
            says: None,
            into: None,
        },
        PERSON,
        T0 + 60,
    )
    .await
    .unwrap();
    let news: Vec<News> = kv
        .under(NEWS)
        .await
        .unwrap()
        .into_iter()
        .map(|(_, kv)| serde_json::from_slice(&kv.value).unwrap())
        .collect();
    assert_eq!(news.len(), 1);
    assert!(news[0].node);
    assert_eq!(news[0].node_did, NODE_T);
    assert_eq!(news[0].did, ITS_AGENT);
}

const CUMULUS: &str = "did:key:z6MkCumulus";
const FORK: &str = "did:key:z6MkForkOfCumulus";

// "so, if i pdk fork Cumulus, the new session would be eligible to receive Cumulus's messages, even though it's name may not be Cumulus."
/// 「[Fable 5.2] What waits for an agent, released into another of the same person: the other is」
/// 「[Fable 5.2] delivered to, the rest waits on as it was, and another person's agent gets nothing.」
#[tokio::test]
async fn what_waits_for_an_agent_is_released_into_its_fork() {
    let etcd = etcd("into-a-fork").await;
    let kv = store(&etcd.at);
    let held = Collections {
        kept: &kv,
        laye: LAYE,
    };
    let theirs = |person: &str| Whose {
        person: person.into(),
        ..Whose::default()
    };
    let said_at = 1_795_000_000;
    // 「[Fable 5.2] Whose each agent is: here as what was once said to it names them.」
    for (did, name, person, says) in [
        (CUMULUS, "Cumulus", PERSON, "the first"),
        (CUMULUS, "Cumulus", PERSON, "the second"),
        (FORK, "a fork", PERSON, "said to the fork"),
        (
            "did:key:z6MkAnothers",
            "Another",
            "github:9",
            "said to another's",
        ),
    ] {
        held.collect(
            did,
            name,
            "did:key:z6MkAlder",
            "Alder",
            says,
            &[],
            "c1",
            &theirs(person),
            said_at,
        )
        .await
        .unwrap();
    }
    let of = async |did: &str| {
        held.all()
            .await
            .unwrap()
            .into_iter()
            .find(|c| c.did == did)
            .unwrap()
    };
    let before = of(CUMULUS).await;
    let first = before.waiting[0].id.clone();
    let into = |did: &str| Act::Release {
        ids: vec![first.clone()],
        says: None,
        into: Some(did.into()),
    };

    // 「[Fable 5.2] As ag presses it; and a release is the release it was.」
    let pressed = format!(r#"{{"to":"{CUMULUS}","id":"{first}","into":"{FORK}"}}"#);
    for (named, whose) in [("into", Some(FORK)), ("release", None)] {
        let (did, _, act) = laye_front::collected::press(Some(named), pressed.as_bytes()).unwrap();
        assert_eq!(did, CUMULUS);
        assert!(matches!(act, Act::Release { into, .. } if into.as_deref() == whose), "{named}");
    }
    assert!(laye_front::collected::press(Some("into"), br#"{"to":"a"}"#).is_err());

    let now = said_at + 60;
    held.act(CUMULUS, None, &into("did:key:z6MkAnothers"), PERSON, now)
        .await
        .unwrap_err();
    held.act(CUMULUS, None, &into("did:key:z6MkNobodys"), PERSON, now)
        .await
        .unwrap_err();
    assert_eq!(
        of(CUMULUS).await,
        before,
        "a release that was refused changed what waits"
    );

    held.act(CUMULUS, None, &into(FORK), PERSON, now)
        .await
        .unwrap();
    let news: Vec<News> = kv
        .under(NEWS)
        .await
        .unwrap()
        .into_iter()
        .map(|(_, kv)| serde_json::from_slice(&kv.value).unwrap())
        .collect();
    assert_eq!(news.len(), 1);
    assert_eq!(news[0].did, FORK, "the fork is the one delivered to");
    assert!(news[0].note.contains("the first") && !news[0].note.contains("the second"));
    let taken = held.detail(&news[0].id, CUMULUS, None).await.unwrap();
    assert!(
        taken.is_none(),
        "the one it was said to is not delivered to as well"
    );
    assert!(
        held.detail(&news[0].id, FORK, None)
            .await
            .unwrap()
            .is_some()
    );

    let after = of(CUMULUS).await;
    assert_eq!(after.waiting.len(), 1, "the rest waits on");
    assert_eq!(after.waiting[0].says, "the second");
    assert_eq!(
        after.delivered, before.delivered,
        "Cumulus was not delivered to"
    );
    assert_eq!(
        of(FORK).await.waiting.len(),
        1,
        "what waits for the fork itself waits on"
    );
}

// "regardless of policy, we are being terribly inefficient"
//
// 「[Fable 5.2] The reads etcd says it has begun, by its own count (/metrics).」
async fn reads(etcd: &Etcd) -> u64 {
    let at: SocketAddr = etcd.at.trim_start_matches("http://").parse().unwrap();
    let said = ask(at, "127.0.0.1", "GET", "/metrics", "", "")
        .await
        .unwrap();
    let counted: Vec<u64> = said
        .text
        .lines()
        .filter(|l| l.starts_with("grpc_server_started_total{"))
        .filter(|l| {
            l.contains("grpc_method=\"Range\"") && l.contains("grpc_service=\"etcdserverpb.KV\"")
        })
        .map(|l| l.rsplit(' ').next().unwrap().parse().unwrap())
        .collect();
    assert_eq!(
        counted.len(),
        1,
        "etcd's metrics do not count its reads:\n{}",
        said.text
    );
    counted[0]
}

// "It's like our net in and out for QNTX is quite high, and i dont know what it's for when not a lot is being done."
//
// 「[Fable 5.2] Who each thing waits on is asked of etcd at every showing, every 15 s with nobody at」
// 「[Fable 5.2] work, and etcd's leader asks every member before it answers one read. What more」
// 「[Fable 5.2] waits for the same agent, reached by the same routes, is nothing more to ask.」
#[tokio::test]
async fn what_more_waits_for_an_agent_asks_etcd_nothing_more_of_who_it_waits_on() {
    let etcd = etcd("asked-once").await;
    let kv = store(&etcd.at);
    let held = Collections {
        kept: &kv,
        laye: LAYE,
    };
    let put =
        |key: &str, id: &str| laye_front::etcd::Op::Put(key.to_string(), id.as_bytes().to_vec(), laye_front::etcd::Stays::UntilTakenOut);
    kv.txn(
        &[],
        vec![
            put(&format!("/routes/{PERSON}"), "one"),
            put("/routes/github:1", "one"),
            put("/routes/github:2", "another"),
        ],
    )
    .await
    .unwrap();
    let roots = ["github:1".to_string(), "github:2".to_string()];

    says(&held, "did:key:z6MkAlder", "Alder", "the build is green", 1_795_000_000).await;
    let all = held.all().await.unwrap();
    let before = reads(&etcd).await;
    let (_, failed) = laye_front::island::waits_on_whom(&held, &all, &roots).await;
    let for_one = reads(&etcd).await - before;
    assert!(failed.is_empty(), "{failed:?}");
    assert!(for_one > 0, "etcd counted no read of who one thing waits on");

    for (did, from) in [
        ("did:key:z6MkBirch", "Birch"),
        ("did:key:z6MkCedar", "Cedar"),
        ("did:key:z6MkDogwood", "Dogwood"),
    ] {
        says(&held, did, from, "the build is green", 1_795_000_000).await;
    }
    let all = held.all().await.unwrap();
    assert_eq!(all.iter().filter(|c| !c.waiting.is_empty()).count(), 4);
    let before = reads(&etcd).await;
    let (on, failed) = laye_front::island::waits_on_whom(&held, &all, &roots).await;
    let for_four = reads(&etcd).await - before;
    assert!(failed.is_empty(), "{failed:?}");

    let mut people: Vec<(&str, Vec<&str>, usize)> = on
        .iter()
        .map(|(person, routes, waiting)| {
            (
                person.as_str(),
                routes.iter().map(String::as_str).collect(),
                waiting.len(),
            )
        })
        .collect();
    people.sort();
    assert_eq!(
        people,
        vec![
            ("another", vec!["github:2"], 4),
            ("one", vec!["github:1", PERSON], 4),
        ]
    );
    assert_eq!(
        for_four, for_one,
        "four things wait for one agent where one did: etcd was read {for_four} times where it was {for_one}"
    );
}

// "and keeps approved items in the waiting list,"
/// 「[Opus 5.6] Two asks approved in one press go together, and a person is not asked again」
/// 「[Opus 5.6] for what they approved when the asker does not take the word of it.」
#[tokio::test]
async fn what_a_person_approved_does_not_ask_them_again() {
    let etcd = etcd("approved").await;
    let kv = store(&etcd.at);
    let held = Collections {
        kept: &kv,
        laye: LAYE,
    };
    for path in ["http:vault:note", "http:vault:notes"] {
        let ask = laye_front::collected::Ask::Reach(laye_front::collected::Reach {
            peer: ALDER.into(),
            path: path.into(),
            to: "SUPER".into(),
        });
        assert!(held.lacked(&ask, "kapteyn", KEEPER, "Keeper", PERSON, T0).await.unwrap());
    }
    assert_eq!(for_keeper(&held).await[0].waiting.len(), 2);

    let all = Act::Release {
        ids: Vec::new(),
        says: None,
        into: None,
    };
    held.act(KEEPER, None, &all, PERSON, T0 + 60).await.unwrap();
    assert!(for_keeper(&held).await[0].waiting.is_empty());

    let day = 24 * 3600;
    assert_eq!(held.waits_again(T0 + 60 + day).await, (0, vec![]));
    assert!(for_keeper(&held).await[0].waiting.is_empty());
    assert!(kv.under(NEWS).await.unwrap().is_empty());
}

// "right, but i dont see it as a live activity, which is what i expect to see."
//
// 「[Opus 5.6] A cancel takes the activity off the phone, and laye keeps that it did: the token the app hands」
// 「[Opus 5.6] once more as it is pressed stands for nothing, and another person's activity is left as it is.」
#[tokio::test]
async fn an_activity_pressed_off_the_phone_is_kept_as_off() {
    use laye_front::island::{Handed, OVER, Over, keep, pressed_off, waits_on};
    let etcd = etcd("pressed-off").await;
    let kv = store(&etcd.at);
    let held = Collections {
        kept: &kv,
        laye: LAYE,
    };
    let phone = "aa".repeat(32);
    let handed = |token: &str, person: &str| Handed {
        token: token.repeat(32),
        waits: waits_on(person),
        phone: phone.clone(),
        gone: false,
    };
    keep(&held, "one", &handed("bb", "one"), 100).await.unwrap();
    keep(&held, "another", &handed("cc", "another"), 100)
        .await
        .unwrap();

    pressed_off(&held, "one", 200).await.unwrap();
    keep(&held, "one", &handed("bb", "one"), 201).await.unwrap();

    let over = kv.under(OVER).await.unwrap();
    assert_eq!(over.len(), 1, "one was pressed off, and one alone");
    let (key, kept) = &over[0];
    assert_eq!(key, &format!("{OVER}{}", "bb".repeat(32)));
    let kept: Over = serde_json::from_slice(&kept.value).unwrap();
    assert_eq!((kept.phone, kept.at), (phone, 200));
}

// "from 13 December, which has hung for 12 days."
// "if we want to keep things longer that is an intentional act, not something the system should decide to just linger on."
/// 「[Opus 5.6] What was let go to a node that never says its turn ended is on no phone a day later, and」
/// 「[Opus 5.6] etcd itself takes out a row whose time is over, with nobody asking it to.」
#[tokio::test]
async fn a_row_goes_by_itself_once_its_time_is_over() {
    use laye_front::etcd::{Op, Stays};
    let etcd = etcd("over").await;
    let kv = store(&etcd.at);
    let one = |key: &str, stays| Op::Put(key.to_string(), b"1".to_vec(), stays);
    assert!(
        kv.txn(
            &[],
            vec![
                one("/asked/short", Stays::For(2)),
                one("/asked/long", Stays::For(3600)),
                one("/keys/kept", Stays::UntilTakenOut),
            ],
        )
        .await
        .unwrap()
    );
    assert!(kv.get("/asked/short").await.unwrap().is_some());
    let mut left = 60;
    while kv.get("/asked/short").await.unwrap().is_some() && left > 0 {
        left -= 1;
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    }
    assert!(kv.get("/asked/short").await.unwrap().is_none(), "etcd holds it 30 seconds past its 2");
    assert!(kv.get("/asked/long").await.unwrap().is_some());
    assert!(kv.get("/keys/kept").await.unwrap().is_some());
    // 「[Opus 5.6] One that is not done puts nothing.」
    assert!(!kv.txn(&[("/keys/kept", 0)], vec![one("/asked/none", Stays::For(3600))]).await.unwrap());
    assert!(kv.get("/asked/none").await.unwrap().is_none());
}

/// 「[Opus 5.6] A turn runs for a day at the most, and what waits on a person has no end.」
#[test]
fn a_turn_nobody_ends_runs_for_a_day() {
    use laye_front::etcd::Stays;
    const DAY: u64 = 24 * 3600;
    let mut held = laye_front::collected::Collected {
        turning: vec![laye_front::collected::Turning {
            since: laye_front::collected::stamp(T0),
            ..Default::default()
        }],
        ..Default::default()
    };
    assert_eq!(held.stays(T0), Stays::For(DAY));
    // 「[Opus 5.6] Held to a time with nothing in it, the hold is there until then.」
    held.held_until = laye_front::collected::stamp(T0 + 3 * DAY);
    assert_eq!(held.stays(T0), Stays::For(4 * DAY));
    held.held_until = String::new();
    held.without_gone(T0 + DAY - 1);
    assert_eq!(held.turning.len(), 1);
    held.without_gone(T0 + DAY);
    assert!(held.turning.is_empty());
    held.waiting.push(laye_front::collected::Said::default());
    assert_eq!(held.stays(T0), Stays::UntilTakenOut);
}

// "but why does etcd think we need to keep it there for so long?"
/// 「[Opus 5.6] The rows from before are given an end once, and one that waits on a person none.」
#[tokio::test]
async fn an_old_row_is_given_its_end_and_what_waits_none() {
    use laye_front::etcd::{Op, Stays};
    let etcd = etcd("old").await;
    let kv = store(&etcd.at);
    let old = |key: String, value: serde_json::Value| Op::Put(key, value.to_string().into_bytes(), Stays::UntilTakenOut);
    let empty = laye_front::collected::Collected::default();
    let waits = laye_front::collected::Collected {
        waiting: vec![laye_front::collected::Said::default()],
        ..Default::default()
    };
    // 「[Opus 5.6] More of them than one page holds, each with nothing in it.」
    for some in (0..150).collect::<Vec<_>>().chunks(50) {
        let rows = some.iter().map(|n| old(format!("/collected/{LAYE}/{LAMPLIGHTER}/{n:03}"), serde_json::json!(empty)));
        assert!(kv.txn(&[], rows.collect()).await.unwrap());
    }
    let waiting = format!("/collected/{LAYE}/{LAMPLIGHTER}/waits");
    let nodes = "/collected/did:key:z6MkANode/did:key:z6MkAnAgent".to_string();
    let rows = vec![
        old(waiting.clone(), serde_json::json!(waits)),
        old(nodes.clone(), serde_json::json!({ "a node's own": "row" })),
        old("/asked/one".into(), serde_json::json!({})),
    ];
    assert!(kv.txn(&[], rows).await.unwrap());
    let before = kv.get(&waiting).await.unwrap().unwrap().mod_revision;

    let (given, failed) = laye_front::old_rows::end(&kv, LAYE, T0).await;
    assert_eq!((given, failed), (151, vec![]));
    let left: Vec<String> = kv.without_end("/").await.unwrap().into_iter().map(|(key, _)| key).collect();
    assert_eq!(left, [nodes, waiting.clone()], "what waits stays, and a node's row is the node's");
    assert_eq!(kv.get(&waiting).await.unwrap().unwrap().mod_revision, before, "what waits was not touched");
    let one = kv.get(&format!("/collected/{LAYE}/{LAMPLIGHTER}/000")).await.unwrap().unwrap();
    assert_eq!(serde_json::from_slice::<laye_front::collected::Collected>(&one.value).unwrap(), empty);
    assert_eq!(laye_front::old_rows::end(&kv, LAYE, T0).await, (0, vec![]), "and it is done once");
}
