#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

// "Just use NATS"
// 「[Fable 5.2] What a person releases stands on NATS under the agent's own key, once, however」
// 「[Fable 5.2] many layes carry it. Runs a real etcd and a real nats-server: those on PATH, or」
// 「[Fable 5.2] the ones $ETCD and $NATS name.」

use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use futures::StreamExt;
use hyper_util::client::legacy::Client;
use hyper_util::rt::TokioExecutor;
use laye_front::carried::{Carrier, NatsAt, STREAM, as_nats_writes_it, said_to};
use laye_front::collected::{Act, By, Collections, Whose};
use laye_said::collected::NEWS;
use laye_front::etcd::Etcd as Store;
use tokio::net::TcpListener;

struct Running {
    child: Child,
    data: PathBuf,
}

impl Drop for Running {
    fn drop(&mut self) {
        if let Err(e) = self.child.kill().and_then(|()| self.child.wait().map(|_| ())) {
            eprintln!("what this test ran was not stopped: {e}");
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
    // 「[Fable 5.2] The tests here run at once, each with an etcd of its own.」
    static NTH: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let nth = NTH.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("laye-nats-{name}-{}-{nth}", std::process::id()));
    if let Err(e) = std::fs::remove_dir_all(&dir) {
        assert_eq!(e.kind(), std::io::ErrorKind::NotFound, "{e}");
    }
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn run(named: &str, or: &str, args: &[String], data: PathBuf) -> Running {
    let binary = std::env::var(named).unwrap_or_else(|_| or.into());
    let child = Command::new(&binary)
        .args(args)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap_or_else(|e| panic!("{binary} did not start; this test runs a real one: {e}"));
    Running { child, data }
}

async fn etcd() -> (Running, Store) {
    let (client, peer) = (free_addr().await, free_addr().await);
    let data = scratch("etcd");
    let args = [
        "--name=t".into(),
        format!("--data-dir={}", data.display()),
        format!("--listen-client-urls=http://{client}"),
        format!("--advertise-client-urls=http://{client}"),
        format!("--listen-peer-urls=http://{peer}"),
        format!("--initial-advertise-peer-urls=http://{peer}"),
        format!("--initial-cluster=t=http://{peer}"),
    ];
    let running = run("ETCD", "etcd", &args, data);
    let store = Store::new(
        &format!("http://{client}"),
        Client::builder(TokioExecutor::new()).build_http(),
    );
    let deadline = Instant::now() + Duration::from_secs(20);
    while let Err(e) = laye_said::Store::get(&store, "/any").await {
        assert!(Instant::now() < deadline, "etcd never answered: {e}");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    (running, store)
}

/// 「[Fable 5.2] A NATS that lets in `laye` alone, by its key.」
async fn nats(at: SocketAddr, data: PathBuf, laye: &laye_me::Keypair) -> Running {
    let public = laye.public().try_into_ed25519().unwrap().to_bytes();
    let conf = data.join("nats.conf");
    std::fs::write(
        &conf,
        format!(
            "listen: \"{at}\"\njetstream {{ store_dir: \"{}\" }}\nauthorization {{ users: [ {{ nkey: {} }} ] }}\n",
            data.display(),
            as_nats_writes_it(&public)
        ),
    )
    .unwrap();
    run("NATS", "nats-server", &["-c".into(), conf.display().to_string()], data)
}

const LAYE: &str = "did:key:z6MkLayeHere";
const MARIA: &str = "did:key:z6MkMaria";
const FIA: &str = "did:key:z6MkFia";
const NOW: u64 = 1_796_000_000;

async fn on_nats(at: &NatsAt, laye: &laye_me::Keypair) -> Vec<(String, serde_json::Value)> {
    let carrier = Carrier::new(at, laye).await.unwrap();
    let stream = carrier.jetstream().get_stream(STREAM).await.unwrap();
    let consumer = stream
        .create_consumer(async_nats::jetstream::consumer::pull::Config::default())
        .await
        .unwrap();
    let mut batch = consumer
        .fetch()
        .max_messages(10)
        .messages()
        .await
        .unwrap();
    let mut got = Vec::new();
    while let Some(message) = batch.next().await {
        let message = message.unwrap();
        got.push((
            message.subject.to_string(),
            serde_json::from_slice(&message.payload).unwrap(),
        ));
        message.double_ack().await.unwrap();
    }
    got
}

#[tokio::test]
async fn a_release_stands_on_nats_once_under_the_agents_key() {
    let (_etcd, kept) = etcd().await;
    let held = Collections {
        kept: &kept,
        laye: LAYE,
    };
    let whose = Whose {
        person: "google:1".into(),
        ..Whose::default()
    };
    held.collect(MARIA, "Maria", FIA, "Fia", "send the export", &[], "c", &whose, NOW)
        .await
        .unwrap();
    let key = laye_me::fresh();
    let addr = free_addr().await;
    let at = NatsAt {
        at: format!("nats://{addr}"),
        replicas: 1,
    };
    let carrier = Carrier::new(&at, &key).await.unwrap();

    assert!(carrier.carry(&kept, NOW).await.is_empty(), "nothing is released yet");
    let release = Act::Release {
        ids: Vec::new(),
        says: None,
        into: None,
    };
    held.act(MARIA, None, &release, By::due(), NOW).await.unwrap();

    let not = carrier.carry(&kept, NOW).await;
    assert_eq!(not.len(), 1, "NATS is off, and that is said: {not:?}");

    let data = scratch("nats");
    let _nats = nats(addr, data, &key).await;
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        let left = carrier.carry(&kept, NOW).await;
        if left.is_empty() {
            break;
        }
        assert!(Instant::now() < deadline, "{left:?}");
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    // 「[Fable 5.2] Another laye, or this one started again, holds nothing of what was put.」
    let another = Carrier::new(&at, &key).await.unwrap();
    assert_eq!(another.carry(&kept, NOW).await, Vec::<String>::new());

    let got = on_nats(&at, &key).await;
    assert_eq!(got.len(), 1, "{got:?}");
    let (under, said) = got.first().unwrap();
    assert_eq!(Some(under.clone()), said_to(MARIA));
    assert_eq!(said.get("to").unwrap(), "Maria");
    assert!(said.get("note").unwrap().as_str().unwrap().contains("send the export"));

    // 「[Fable 5.2] It left NATS, and no session asks under Maria's key: that is not received, and」
    // 「[Fable 5.2] is said once.」
    let (received, unsaid) = carrier.received().await;
    assert_eq!(received, Vec::<String>::new());
    assert_eq!(unsaid.len(), 1, "{unsaid:?}");
    assert!(unsaid.first().unwrap().contains("nothing asks under its key"), "{unsaid:?}");
    assert_eq!(carrier.received().await, (Vec::new(), Vec::new()));
    assert_eq!(laye_said::Store::under(&kept, NEWS).await.unwrap().len(), 1, "it stays on the row");
}

/// 「[Fable 5.2] What mycelia does for a session that runs (carry.c): asks NATS under the agent's」
/// 「[Fable 5.2] key, by that key, and says of each thing that it has it.」
async fn its_session_takes(at: &NatsAt, laye: &laye_me::Keypair, did: &str) -> usize {
    use async_nats::jetstream::consumer::pull;
    let carrier = Carrier::new(at, laye).await.unwrap();
    let stream = carrier.jetstream().get_stream(STREAM).await.unwrap();
    let consumer = stream
        .create_consumer(pull::Config {
            durable_name: Some(did.trim_start_matches("did:key:").into()),
            filter_subject: said_to(did).unwrap(),
            ..pull::Config::default()
        })
        .await
        .unwrap();
    let mut batch = consumer
        .fetch()
        .max_messages(10)
        .messages()
        .await
        .unwrap();
    let mut took = 0;
    while let Some(message) = batch.next().await {
        message.unwrap().double_ack().await.unwrap();
        took += 1;
    }
    took
}

#[tokio::test]
async fn what_its_session_took_from_nats_is_received() {
    let (_etcd, kept) = etcd().await;
    let held = Collections {
        kept: &kept,
        laye: LAYE,
    };
    let whose = Whose {
        person: "google:1".into(),
        ..Whose::default()
    };
    let tasked = held
        .collect(MARIA, "Maria", FIA, "Fia", "send the export", &[], "c", &whose, NOW)
        .await
        .unwrap();
    let key = laye_me::fresh();
    let addr = free_addr().await;
    let at = NatsAt {
        at: format!("nats://{addr}"),
        replicas: 1,
    };
    let _nats = nats(addr, scratch("nats-received"), &key).await;
    let carrier = Carrier::new(&at, &key).await.unwrap();
    let release = Act::Release {
        ids: Vec::new(),
        says: None,
        into: None,
    };
    held.act(MARIA, None, &release, By::due(), NOW).await.unwrap();
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        let left = carrier.carry(&kept, NOW).await;
        if left.is_empty() {
            break;
        }
        assert!(Instant::now() < deadline, "{left:?}");
        tokio::time::sleep(Duration::from_millis(200)).await;
    }

    // "we need to move on to completely using NATS"
    // 「[Fable 5.2] The row says it comes over NATS where this laye puts it there, and not otherwise.」
    let row = held.row("google:1", NOW, true).await.unwrap();
    assert_eq!(row.len(), 1, "{row:?}");
    assert_eq!(row.first().unwrap().get("over").unwrap(), "nats");
    let row = held.row("google:1", NOW, false).await.unwrap();
    assert!(row.first().unwrap().get("over").is_none(), "{row:?}");

    // 「[Fable 5.2] On NATS and taken by nobody: it is not received.」
    assert_eq!(carrier.received().await, (Vec::new(), Vec::new()));
    let task = held.task(&tasked.id).await.unwrap().unwrap();
    assert_ne!(task.state, "TASK_STATE_COMPLETED", "{}", task.says);

    assert_eq!(its_session_takes(&at, &key, MARIA).await, 1);

    // 「[Fable 5.2] A laye that started again since it was put there hears it as well.」
    let again = Carrier::new(&at, &key).await.unwrap();
    assert_eq!(again.carry(&kept, NOW).await, Vec::<String>::new());
    for carrier in [&carrier, &again] {
        let (received, unsaid) = carrier.received().await;
        assert_eq!(unsaid, Vec::<String>::new());
        assert_eq!(received.len(), 1, "{received:?}");
    }
    let (received, _) = carrier.received().await;
    assert!(held.received(received.first().unwrap()).await.unwrap());
    assert!(!held.received(received.first().unwrap()).await.unwrap(), "once");

    assert_eq!(laye_said::Store::under(&kept, NEWS).await.unwrap().len(), 0, "it is off the row");
    let task = held.task(&tasked.id).await.unwrap().unwrap();
    assert_eq!(task.state, "TASK_STATE_COMPLETED");
    assert_eq!(task.says, "Maria received it");
    assert_eq!(carrier.carry(&kept, NOW).await, Vec::<String>::new());
    assert_eq!(carrier.received().await, (Vec::new(), Vec::new()));
}
