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
use laye_front::handed::{Not, handed_to};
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
    let keeps = format!("jetstream {{ store_dir: \"{}\" }}", data.display());
    nats_that(at, data, laye, &keeps, "").await
}

/// 「[Opus 5.6] The same, with what it keeps, and what `laye` may do there.」
async fn nats_that(at: SocketAddr, data: PathBuf, laye: &laye_me::Keypair, keeps: &str, may: &str) -> Running {
    let public = laye.public().try_into_ed25519().unwrap().to_bytes();
    let conf = data.join("nats.conf");
    std::fs::write(
        &conf,
        format!(
            "listen: \"{at}\"\n{keeps}\nauthorization {{ users: [ {{ nkey: {} {may} }} ] }}\n",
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

// "is the issue we were using NATS as a database in a sense?"

/// 「[Opus 5.6] A mycelia that answers (carried.d), for one agent: what it was asked, and the answer to」
/// 「[Opus 5.6] each, which is this test's to give.」
struct Listens {
    client: async_nats::Client,
    asked: async_nats::Subscriber,
}

impl Listens {
    async fn under(at: &NatsAt, laye: &laye_me::Keypair, did: &str) -> Self {
        let carrier = Carrier::new(at, laye).await.unwrap();
        let client = carrier.jetstream().client();
        let asked = client.subscribe(handed_to(did).unwrap()).await.unwrap();
        client.flush().await.unwrap();
        Self { client, asked }
    }

    async fn next(&mut self) -> (String, String) {
        let message = tokio::time::timeout(Duration::from_secs(10), self.asked.next())
            .await
            .expect("nothing was asked")
            .unwrap();
        let says: serde_json::Value = serde_json::from_slice(&message.payload).unwrap();
        (
            says.get("id").unwrap().as_str().unwrap().into(),
            message.reply.unwrap().to_string(),
        )
    }

    async fn answers(&self, to: &str, says: String) {
        self.client.publish(to.to_string(), says.into()).await.unwrap();
        self.client.flush().await.unwrap();
    }
}

fn landed(id: &str) -> String {
    serde_json::json!({ "id": id, "landed": true }).to_string()
}

/// 「[Opus 5.6] One person's etcd and NATS, and what one agent was sent, released.」
struct Released {
    _etcd: Running,
    nats: Option<Running>,
    addr: SocketAddr,
    kept: Store,
    at: NatsAt,
    key: laye_me::Keypair,
}

impl Released {
    async fn to(agents: &[(&str, &str)]) -> (Self, Vec<String>) {
        let (_etcd, kept) = etcd().await;
        let key = laye_me::fresh();
        let addr = free_addr().await;
        let at = NatsAt {
            at: format!("nats://{addr}"),
            replicas: 1,
        };
        let nats = Some(nats(addr, scratch("nats-asked"), &key).await);
        let this = Self {
            _etcd,
            nats,
            addr,
            kept,
            at,
            key,
        };
        let held = this.held(LAYE);
        let whose = Whose {
            person: "google:1".into(),
            ..Whose::default()
        };
        let release = Act::Release {
            ids: Vec::new(),
            says: None,
            into: None,
        };
        let mut tasks = Vec::new();
        for (did, called) in agents {
            let tasked = held
                .collect(did, called, FIA, "Fia", "send the export", &[], "c", &whose, NOW)
                .await
                .unwrap();
            held.act(did, None, &release, By::due(), NOW).await.unwrap();
            tasks.push(tasked.id);
        }
        (this, tasks)
    }

    fn held<'a>(&'a self, laye: &'a str) -> Collections<'a, Store> {
        Collections {
            kept: &self.kept,
            laye,
        }
    }

    async fn laye(&self) -> Carrier {
        let carrier = Carrier::new(&self.at, &self.key).await.unwrap();
        let deadline = Instant::now() + Duration::from_secs(30);
        while let Err(e) = carrier.jetstream().query_account().await {
            assert!(Instant::now() < deadline, "NATS never answered: {e}");
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        carrier
    }

    /// 「[Opus 5.6] NATS goes, and `carrier` has seen that.」
    async fn nats_gone(&mut self, carrier: &Carrier) {
        use async_nats::connection::State;
        self.nats = None;
        let deadline = Instant::now() + Duration::from_secs(30);
        while carrier.jetstream().client().connection_state() == State::Connected {
            assert!(Instant::now() < deadline, "laye did not see that NATS went");
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }

    /// 「[Opus 5.6] That NATS goes, and another stands where it stood. Back once `carrier` is on it.」
    async fn nats_again(&mut self, carrier: &Carrier, keeps: &str, may: &str) {
        use async_nats::connection::State;
        self.nats_gone(carrier).await;
        let client = carrier.jetstream().client();
        let deadline = Instant::now() + Duration::from_secs(30);
        self.nats = Some(nats_that(self.addr, scratch("nats-again"), &self.key, keeps, may).await);
        while client.connection_state() != State::Connected {
            assert!(Instant::now() < deadline, "laye did not come back to NATS");
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }

    async fn news(&self) -> Vec<(String, laye_said::Kv)> {
        laye_said::Store::under(&self.kept, NEWS).await.unwrap()
    }
}

/// 「[Opus 5.6] One pass of laye-front's own (carried.rs, pass), at `now`: what it wrote of what is not with」
/// 「[Opus 5.6] its session.」
async fn passes(carrier: &Carrier, held: &Collections<'_, Store>, now: u64) -> usize {
    let (wrote, failed) = passes_and_says(carrier, held, now).await;
    assert_eq!(failed, Vec::<String>::new());
    wrote
}

/// 「[Opus 5.6] With what laye could not do or read in it. What is answered at once is here before the next.」
async fn passes_and_says(carrier: &Carrier, held: &Collections<'_, Store>, now: u64) -> (usize, Vec<String>) {
    let passed = carrier.pass(held, || now, |_| {}).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    (passed.wrote, passed.failed)
}

// 「[Opus 5.6] The change-over: a new laye and a new mycelia.」
#[tokio::test]
async fn a_session_that_answers_has_received_it() {
    let (this, tasks) = Released::to(&[(MARIA, "Maria")]).await;
    let held = this.held(LAYE);
    let laye = this.laye().await;
    let mut maria = Listens::under(&this.at, &this.key, MARIA).await;

    passes(&laye, &held, NOW).await;
    assert_eq!(this.news().await.len(), 1, "asked for, and not answered: it stands");
    let (id, reply) = maria.next().await;

    // 「[Opus 5.6] None of these says that it landed.」
    for not in [
        r#"{"stream":"SAID","seq":1}"#.to_string(),
        landed("another"),
        serde_json::json!({ "id": id, "landed": false, "why": "no store" }).to_string(),
    ] {
        maria.answers(&reply, not.clone()).await;
        passes(&laye, &held, NOW).await;
        assert_eq!(this.news().await.len(), 1, "{not}");
    }

    // 「[Opus 5.6] It lands after laye asked four times, and the answer is to the first.」
    maria.answers(&reply, landed(&id)).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    passes(&laye, &held, NOW).await;
    assert_eq!(this.news().await.len(), 0, "it is off the row");
    let task = held.task(tasks.first().unwrap()).await.unwrap().unwrap();
    assert_eq!(task.state, "TASK_STATE_COMPLETED");
    assert_eq!(task.says, "Maria received it");
}

// "is the issue we were using NATS as a database in a sense?"
// 「[Opus 5.6] A release stands in etcd until its session has it, and NATS keeps nothing of it at any time.」
#[tokio::test]
async fn nothing_that_is_said_is_kept_in_nats() {
    let (this, _) = Released::to(&[(MARIA, "Maria"), ("did:key:z6MkNobody", "Nobody")]).await;
    let held = this.held(LAYE);
    let laye = this.laye().await;
    let mut maria = Listens::under(&this.at, &this.key, MARIA).await;
    let nats = maria.client.clone();
    passes(&laye, &held, NOW).await;
    assert_eq!(kept_in(&nats).await, Vec::<String>::new());
    let (id, reply) = maria.next().await;
    maria.answers(&reply, landed(&id)).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    passes(&laye, &held, NOW + 5).await;
    let left = this.news().await;
    assert_eq!(left.len(), 1, "Maria has hers, and what nobody took stands in etcd");
    assert_eq!(kept_in(&nats).await, Vec::<String>::new());
}

/// 「[Opus 5.6] The name of each stream there is.」
async fn kept_in(nats: &async_nats::Client) -> Vec<String> {
    let streams = async_nats::jetstream::new(nats.clone()).stream_names();
    streams.map(|name| name.unwrap()).collect().await
}

// 「[Opus 5.6] The change-over: a new laye and an old mycelia, which listens nowhere and pulls.」
#[tokio::test]
async fn a_mycelia_that_only_pulls_is_received_from() {
    let (this, tasks) = Released::to(&[(MARIA, "Maria")]).await;
    let held = this.held(LAYE);
    let laye = this.laye().await;

    passes(&laye, &held, NOW).await;
    assert_eq!(its_session_takes(&this.at, &this.key, MARIA).await, 1, "it is on the stream at the first pass");
    passes(&laye, &held, NOW).await;
    assert_eq!(this.news().await.len(), 0);
    let task = held.task(tasks.first().unwrap()).await.unwrap().unwrap();
    assert_eq!(task.state, "TASK_STATE_COMPLETED");
}

// 「[Opus 5.6] Two layes that both ask. One older than the asking is run as it was built, beside this one,」
// 「[Opus 5.6] and not here.」
#[tokio::test]
async fn two_layes_ask_and_one_thing_is_received_once() {
    let (this, _) = Released::to(&[(MARIA, "Maria")]).await;
    let (on_l, on_q) = (this.held(LAYE), this.held("did:key:z6MkLayeThere"));
    let (l, q) = (this.laye().await, this.laye().await);
    let mut maria = Listens::under(&this.at, &this.key, MARIA).await;

    passes(&l, &on_l, NOW).await;
    passes(&q, &on_q, NOW).await;
    let ((first, to_l), (second, to_q)) = (maria.next().await, maria.next().await);
    assert_eq!(first, second, "both ask for one message, by one id");
    assert_ne!(to_l, to_q);
    maria.answers(&to_l, landed(&first)).await;
    maria.answers(&to_q, landed(&first)).await;
    tokio::time::sleep(Duration::from_millis(300)).await;

    let (said_to_l, said_to_q) = (l.received().await, q.received().await);
    assert_eq!((said_to_l.0.len(), said_to_q.0.len()), (1, 1));
    assert!(on_l.received(&first).await.unwrap());
    assert!(!on_q.received(&first).await.unwrap(), "once");

    // 「[Opus 5.6] What two layes put on the stream is one message there, and what takes it from there」
    // 「[Opus 5.6] now, or a laye that only reads the stream, changes nothing any more.」
    assert_eq!(its_session_takes(&this.at, &this.key, MARIA).await, 1);
    assert_eq!(passes(&l, &on_l, NOW).await, 0);
    assert_eq!(passes(&q, &on_q, NOW).await, 0);
    assert_eq!(this.news().await.len(), 0);
}

// "A SESSION THATS SENDING TO ANOTHER SESSION BY NAME IS TOLD ABOUT THE MESSAGE BEING RECEIVED OR NOT"
#[tokio::test]
async fn what_is_not_with_its_session_says_why_and_holds_up_no_other() {
    const NOBODY: &str = "did:key:z6MkNobody";
    const DARK: &str = "did:key:z6MkDark";
    const NO: &str = "did:key:z6MkNo";
    let (this, tasks) = Released::to(&[
        (NOBODY, "Nobody"),
        (DARK, "Dark"),
        (NO, "No"),
        (MARIA, "Maria"),
    ])
    .await;
    let held = this.held(LAYE);
    let laye = this.laye().await;
    let _dark = Listens::under(&this.at, &this.key, DARK).await;
    let mut no = Listens::under(&this.at, &this.key, NO).await;
    let mut maria = Listens::under(&this.at, &this.key, MARIA).await;

    let begun = Instant::now();
    assert_eq!(passes(&laye, &held, NOW).await, 0, "its minute is not over");
    assert!(begun.elapsed() < Duration::from_secs(5), "a pass waited: {:?}", begun.elapsed());
    let (id, reply) = no.next().await;
    let why = serde_json::json!({ "id": id, "landed": false, "why": "ground's store did not take it" });
    no.answers(&reply, why.to_string()).await;
    let (id, reply) = maria.next().await;
    maria.answers(&reply, landed(&id)).await;
    tokio::time::sleep(Duration::from_millis(300)).await;

    assert_eq!(passes(&laye, &held, NOW + 59).await, 0, "its minute is not over");
    assert_eq!(this.news().await.len(), 3, "Maria has hers, whoever is silent");
    let (id, reply) = no.next().await;
    let why = serde_json::json!({ "id": id, "landed": false, "why": "ground's store did not take it" });
    no.answers(&reply, why.to_string()).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(passes(&laye, &held, NOW + 60).await, 3);

    let row = held.row("google:1", NOW + 60, true).await.unwrap();
    let mut said = Vec::new();
    for (task, called) in tasks.iter().zip(["Nobody", "Dark", "No"]) {
        let says = held.task(task).await.unwrap().unwrap();
        assert_eq!(says.state, "TASK_STATE_WORKING");
        let on_the_row = row
            .iter()
            .find(|i| i.get("name").unwrap().as_str().unwrap().ends_with(called))
            .and_then(|i| i.get("not_yet"))
            .and_then(|w| w.as_str())
            .unwrap();
        assert!(on_the_row.contains(&says.says), "{on_the_row}: {}", says.says);
        // 「[Opus 5.6] Each is said as itself: nobody listens for Nobody, Dark's machine is silent.」
        match called {
            "Nobody" => assert!(says.says.starts_with(&Not::Refused.says(called)), "{}", says.says),
            "Dark" => assert!(says.says.starts_with(&Not::NoAnswer.says(called)), "{}", says.says),
            _ => {
                let no = Not::AnsweredNo("ground's store did not take it".into());
                assert!(says.says.starts_with(&no.says(called)), "{}", says.says);
            }
        }
        said.push(says.says);
    }
    said.sort();
    said.dedup();
    assert_eq!(said.len(), 3, "refused, no answer and answered no are three things: {said:?}");
    assert!(said.iter().any(|s| s.contains("ground's store did not take it")), "{said:?}");

    // 「[Opus 5.6] The same is not written again at the next pass, by this laye or one that starts anew.」
    let before: Vec<i64> = this.news().await.iter().map(|(_, kv)| kv.mod_revision).collect();
    let (id, reply) = no.next().await;
    let why = serde_json::json!({ "id": id, "landed": false, "why": "ground's store did not take it" });
    no.answers(&reply, why.to_string()).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(passes(&laye, &held, NOW + 65).await, 0);
    let after: Vec<i64> = this.news().await.iter().map(|(_, kv)| kv.mod_revision).collect();
    assert_eq!(before, after);
}

// 「[Opus 5.6] What cannot be read is not nothing: it is said, and what stands beside it goes on.」
#[tokio::test]
async fn a_release_that_does_not_read_is_said_and_holds_up_no_other() {
    let (this, _) = Released::to(&[(MARIA, "Maria")]).await;
    let laye = this.laye().await;
    let mut maria = Listens::under(&this.at, &this.key, MARIA).await;
    let broken = laye_said::Op::Put(format!("{NEWS}broken"), b"{\"id\":".to_vec());
    assert!(laye_said::Store::txn(&this.kept, &[], vec![broken]).await.unwrap());

    let failed = laye.carry(&this.kept, NOW).await;
    assert_eq!(failed.len(), 1, "{failed:?}");
    assert!(failed.iter().all(|why| why.contains("broken does not read")), "{failed:?}");
    maria.next().await;
}

#[tokio::test]
async fn a_key_that_two_machines_answer_for_is_said_once_and_the_first_counts() {
    let (this, _) = Released::to(&[(MARIA, "Maria")]).await;
    let held = this.held(LAYE);
    let laye = this.laye().await;
    let mut one = Listens::under(&this.at, &this.key, MARIA).await;
    let mut other = Listens::under(&this.at, &this.key, MARIA).await;
    let by = |id: &str, landed: bool, machine: &str| {
        serde_json::json!({ "id": id, "landed": landed, "why": "it does not run here", "by": machine }).to_string()
    };

    passes(&laye, &held, NOW).await;
    let ((id, reply), (_, to_other)) = (one.next().await, other.next().await);
    one.answers(&reply, by(&id, true, "did:key:z6MkOne")).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    other.answers(&to_other, by(&id, false, "did:key:z6MkOther")).await;
    tokio::time::sleep(Duration::from_millis(300)).await;

    assert_eq!(laye.received().await.0, [id], "a no after it landed takes nothing back");
    let said = laye.on_two_machines();
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said.iter().all(|s| s.contains("z6MkOne") && s.contains("z6MkOther")), "{said:?}");
    assert!(laye.on_two_machines().is_empty(), "once");
}

// 「[Opus 5.6] The change-over, and JetStream does not answer while NATS does: the session took it from the」
// 「[Opus 5.6] stream, laye cannot read that, and nobody listens. That laye could not read is what is said.」
#[tokio::test]
async fn what_laye_could_not_read_is_not_said_to_be_refused() {
    let (mut this, tasks) = Released::to(&[(MARIA, "Maria")]).await;
    let laye = this.laye().await;
    assert_eq!(passes(&laye, &this.held(LAYE), NOW).await, 0);
    assert_eq!(its_session_takes(&this.at, &this.key, MARIA).await, 1);
    this.nats_again(&laye, "", "").await;

    let held = this.held(LAYE);
    let mut unread = Vec::new();
    for at in [60, 65, 90] {
        unread.extend(passes_and_says(&laye, &held, NOW + at).await.1);
    }
    assert!(!unread.is_empty(), "JetStream is not there, and nothing was said of it");
    assert_eq!(this.news().await.len(), 1, "it stands until it is read that it was received");
    let says = held.task(tasks.first().unwrap()).await.unwrap().unwrap().says;
    // 「[Opus 5.6] That nobody listens is true as well, and does not stand there alone.」
    assert!(says.starts_with("laye could not read"), "{says}");
}

// "make it so the system cannot lie"
// 「[Opus 5.6] NATS does not let laye read what Maria's session has. That is not that nothing asks for her, and」
// 「[Opus 5.6] it does not take the place of what laye does know: nobody listens.」
#[tokio::test]
async fn what_is_known_is_said_beside_what_could_not_be_read() {
    let (mut this, tasks) = Released::to(&[(MARIA, "Maria")]).await;
    let laye = this.laye().await;
    let keeps = format!("jetstream {{ store_dir: \"{}\" }}", scratch("nats-unread").display());
    this.nats_again(&laye, &keeps, ", permissions: { publish: { deny: \"$JS.API.CONSUMER.INFO.>\" } }").await;
    let held = this.held(LAYE);
    let deadline = Instant::now() + Duration::from_secs(30);
    while !laye.carry(&this.kept, NOW).await.is_empty() {
        assert!(Instant::now() < deadline, "it was never put on the stream");
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    assert_eq!(its_session_takes(&this.at, &this.key, MARIA).await, 1);
    for at in [60, 65] {
        passes_and_says(&laye, &held, NOW + at).await;
    }
    let says = held.task(tasks.first().unwrap()).await.unwrap().unwrap().says;
    assert!(says.contains("could not read"), "{says}");
    assert!(!says.contains("nothing asks under its key"), "{says}");
    assert!(says.contains(&Not::Refused.says("Maria")), "{says}");
}

// 「[Opus 5.6] Reading the stream takes its time, and what is answered meanwhile was answered.」
#[tokio::test]
async fn what_was_answered_while_laye_read_the_stream_is_an_answer() {
    const NO: &str = "did:key:z6MkNo";
    let (this, _) = Released::to(&[(MARIA, "Maria"), (NO, "No")]).await;
    let laye = this.laye().await;
    let mut maria = Listens::under(&this.at, &this.key, MARIA).await;
    let mut no = Listens::under(&this.at, &this.key, NO).await;
    assert_eq!(laye.carry(&this.kept, NOW).await, Vec::<String>::new());
    let ((id, reply), (other, to)) = (maria.next().await, no.next().await);
    laye.received().await;
    maria.answers(&reply, landed(&id)).await;
    no.answers(&to, serde_json::json!({ "id": other, "landed": false, "why": "no store" }).to_string()).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    let not: Vec<_> = laye.not(NOW + 60).into_iter().map(|(news, not)| (news.to, not)).collect();
    assert_eq!(not, [("No".to_string(), Not::AnsweredNo("no store".into()))]);
}

// 「[Opus 5.6] tokio lets one poll read 128 of a channel and then says "later", which is not "no more".」
#[tokio::test]
async fn more_answers_than_one_poll_reads_are_all_read() {
    const MANY: usize = 300;
    let (this, _) = Released::to(&[(MARIA, "Maria"); MANY]).await;
    let laye = this.laye().await;
    let mut maria = Listens::under(&this.at, &this.key, MARIA).await;
    assert_eq!(laye.carry(&this.kept, NOW).await, Vec::<String>::new());
    for _ in 0..MANY {
        let (id, reply) = maria.next().await;
        maria.answers(&reply, landed(&id)).await;
    }
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(laye.received().await.0.len(), MANY);
}

// 「[Opus 5.6] NATS says that laye may not ask there, or may not hear, and that is what is said.」
#[tokio::test]
async fn what_nats_does_not_let_laye_do_is_said_with_its_words() {
    for may in [
        ", permissions: { publish: { deny: \"handed.>\" } }",
        ", permissions: { subscribe: { deny: \"_INBOX.>\" } }",
    ] {
        let (mut this, tasks) = Released::to(&[(MARIA, "Maria")]).await;
        let laye = this.laye().await;
        this.nats_again(&laye, "", may).await;
        let held = this.held(LAYE);
        for at in [60, 65, 90] {
            passes_and_says(&laye, &held, NOW + at).await;
        }
        let says = held.task(tasks.first().unwrap()).await.unwrap().unwrap().says;
        assert!(says.to_lowercase().contains("permissions violation"), "{may}: {says}");
    }
}

// 「[Opus 5.6] A machine that may answer and no more, as T may on K's NATS: one answer to each address it was」
// 「[Opus 5.6] asked from. Asked twice before it looks, it says no to the first and that it landed to the second.」
#[tokio::test]
async fn a_machine_that_may_only_answer_is_heard_at_each_ask() {
    let (mut this, _) = Released::to(&[(MARIA, "Maria")]).await;
    let laye = this.laye().await;
    let there = laye_me::Keypair::generate_ed25519();
    let public = there.public().try_into_ed25519().unwrap().to_bytes();
    let may = format!(
        "}}, {{ nkey: {}, permissions: {{ publish: \"$JS.ACK.SAID.>\", subscribe: [\"_INBOX.>\", \"handed.*\"], allow_responses: true }}",
        as_nats_writes_it(&public)
    );
    this.nats_again(&laye, "", &may).await;
    let held = this.held(LAYE);
    let mut maria = Listens::under(&this.at, &there, MARIA).await;
    for at in [0, 5] {
        passes_and_says(&laye, &held, NOW + at).await;
    }
    let ((id, first), (_, second)) = (maria.next().await, maria.next().await);
    let no = serde_json::json!({ "id": id, "landed": false, "why": "ground's store did not take it" });
    maria.answers(&first, no.to_string()).await;
    maria.answers(&second, landed(&id)).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    passes_and_says(&laye, &held, NOW + 10).await;
    assert_eq!(this.news().await.len(), 0, "NATS let the machine answer once, and laye asked twice");
}

// "A SESSION THATS SENDING TO ANOTHER SESSION BY NAME IS TOLD ABOUT THE MESSAGE BEING RECEIVED OR NOT"
// 「[Opus 5.6] Two layes find two things. Who sent it reads both, as its person does on the row, and one」
// 「[Opus 5.6] that changes takes nothing of the other away.」
#[tokio::test]
async fn who_sent_it_is_told_what_each_laye_found() {
    let (this, tasks) = Released::to(&[(MARIA, "Maria")]).await;
    let (on_l, on_q) = (this.held(LAYE), this.held("did:key:z6MkLayeThere"));
    let read = || async {
        let news = this.news().await;
        serde_json::from_slice::<laye_said::collected::News>(&news.first().unwrap().1.value).unwrap()
    };
    let first = read().await;
    assert!(on_l.not_yet(&first, "ground's store did not take it", NOW + 60, NOW + 60).await.unwrap());
    // 「[Opus 5.6] Two passes of one laye at once, a press and its own: the second read it before the first wrote.」
    assert!(!on_l.not_yet(&first, "ground's store did not take it", NOW + 70, NOW + 70).await.unwrap(), "written twice");
    assert!(on_q.not_yet(&read().await, "NATS is disconnected", NOW + 65, NOW + 65).await.unwrap());
    let says = on_l.task(tasks.first().unwrap()).await.unwrap().unwrap().says;
    for one in ["ground's store did not take it", "NATS is disconnected"] {
        assert!(says.contains(one), "{one} is not in: {says}");
    }
}

// 「[Opus 5.6] The first landed and laye let go of the release; the second machine showed it as well.」
#[tokio::test]
async fn a_second_machine_that_answers_late_is_said() {
    let (this, _) = Released::to(&[(MARIA, "Maria")]).await;
    let held = this.held(LAYE);
    let laye = this.laye().await;
    let mut one = Listens::under(&this.at, &this.key, MARIA).await;
    let mut other = Listens::under(&this.at, &this.key, MARIA).await;
    let by = |id: &str, machine: &str| serde_json::json!({ "id": id, "landed": true, "by": machine }).to_string();
    passes(&laye, &held, NOW).await;
    let ((id, reply), (_, to_other)) = (one.next().await, other.next().await);
    one.answers(&reply, by(&id, "did:key:z6MkOne")).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    passes(&laye, &held, NOW + 5).await;
    assert_eq!(this.news().await.len(), 0);
    passes(&laye, &held, NOW + 10).await;
    other.answers(&to_other, by(&id, "did:key:z6MkOther")).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    let log = std::sync::Mutex::new(Vec::new());
    let passed = laye.pass(&held, || NOW + 15, |what| log.lock().unwrap().push(what.to_string())).await;
    assert_eq!(passed.failed, Vec::<String>::new());
    let log = log.into_inner().unwrap();
    let said = log.iter().filter(|l| l.contains("is on more than one machine")).count();
    assert_eq!(said, 1, "{log:?}");
}

// 「[Opus 5.6] It landed, and its day on the row ended before etcd had that: it is received, and its person」
// 「[Opus 5.6] is not asked again.」
#[tokio::test]
async fn what_landed_as_its_day_ended_is_received() {
    let (this, tasks) = Released::to(&[(MARIA, "Maria")]).await;
    let held = this.held(LAYE);
    let laye = this.laye().await;
    let mut maria = Listens::under(&this.at, &this.key, MARIA).await;
    let day = laye_said::collected::ON_THE_ROW;
    passes(&laye, &held, NOW + day - 61).await;
    let (id, reply) = maria.next().await;
    maria.answers(&reply, landed(&id)).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    passes(&laye, &held, NOW + day + 1).await;
    assert_eq!(this.news().await.len(), 0);
    let task = held.task(tasks.first().unwrap()).await.unwrap().unwrap();
    assert_eq!(task.state, "TASK_STATE_COMPLETED", "{}", task.says);
}

// "make it so the system cannot lie"
// 「[Opus 5.6] The answer that it landed is here and etcd does not have it yet, as its day ends: its person is」
// 「[Opus 5.6] not asked again.」
#[tokio::test]
async fn what_landed_is_not_before_its_person_again_as_its_day_ends() {
    let (this, tasks) = Released::to(&[(MARIA, "Maria")]).await;
    let held = this.held(LAYE);
    let laye = this.laye().await;
    let mut maria = Listens::under(&this.at, &this.key, MARIA).await;
    let day = laye_said::collected::ON_THE_ROW;
    passes(&laye, &held, NOW + day - 61).await;
    let (id, reply) = maria.next().await;
    maria.answers(&reply, landed(&id)).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(laye.deliver_due(&held, NOW + day + 1).await, Vec::<String>::new());
    passes(&laye, &held, NOW + day + 5).await;
    let task = held.task(tasks.first().unwrap()).await.unwrap().unwrap();
    assert_eq!(task.state, "TASK_STATE_COMPLETED", "{}", task.says);
    assert_eq!(this.news().await.len(), 0);
}

// 「[Opus 5.6] The same of what laye read on the stream, for as long as etcd does not have it.」
#[tokio::test]
async fn what_the_stream_said_was_received_is_known_after_its_day() {
    let (this, tasks) = Released::to(&[(MARIA, "Maria")]).await;
    let laye = this.laye().await;
    assert_eq!(laye.carry(&this.kept, NOW).await, Vec::<String>::new());
    assert_eq!(its_session_takes(&this.at, &this.key, MARIA).await, 1);
    assert_eq!(laye.received().await.0.len(), 1);

    let held = this.held(LAYE);
    let day = laye_said::collected::ON_THE_ROW;
    assert_eq!(laye.deliver_due(&held, NOW + day + 1).await, Vec::<String>::new());
    passes(&laye, &held, NOW + day + 5).await;
    let task = held.task(tasks.first().unwrap()).await.unwrap().unwrap();
    assert_eq!(task.state, "TASK_STATE_COMPLETED", "{}", task.says);
    assert_eq!(this.news().await.len(), 0);
}

/// 「[Opus 5.6] etcd, in which another laye writes why a release is not handed on just before the first」
/// 「[Opus 5.6] change that is made through this.」
struct Between<'a> {
    kept: &'a Store,
    came: std::sync::atomic::AtomicBool,
}

impl laye_said::Store for Between<'_> {
    async fn get(&self, key: &str) -> Result<Option<laye_said::Kv>, String> {
        laye_said::Store::get(self.kept, key).await
    }

    async fn under(&self, prefix: &str) -> Result<Vec<(String, laye_said::Kv)>, String> {
        laye_said::Store::under(self.kept, prefix).await
    }

    async fn txn(&self, unchanged: &[(&str, i64)], ops: Vec<laye_said::Op>) -> Result<bool, String> {
        if !self.came.swap(true, std::sync::atomic::Ordering::Relaxed) {
            let other = Collections {
                kept: self.kept,
                laye: "did:key:z6MkLayeThere",
            };
            for (_, kv) in laye_said::Store::under(self.kept, NEWS).await? {
                let news = serde_json::from_slice(&kv.value).map_err(|e| e.to_string())?;
                assert!(other.not_yet(&news, "ground's store did not take it", NOW + 60, NOW + 60).await?);
            }
        }
        laye_said::Store::txn(self.kept, unchanged, ops).await
    }
}

// "i released it, nothing happened"
// 「[Opus 5.6] Its agent fetches it as a laye writes why it is not there. It has it, and is not asked twice.」
#[tokio::test]
async fn what_its_agent_fetched_as_a_laye_wrote_of_it_is_received() {
    let (this, tasks) = Released::to(&[(MARIA, "Maria")]).await;
    let id = this.news().await.first().unwrap().0.trim_start_matches(NEWS).to_string();
    let between = Between {
        kept: &this.kept,
        came: std::sync::atomic::AtomicBool::new(false),
    };
    let held = Collections {
        kept: &between,
        laye: LAYE,
    };
    let whole = held.detail(&id, MARIA, None).await.unwrap().expect("Maria was not given hers");
    assert_eq!(whole.get("id").unwrap().as_str(), Some(id.as_str()));
    assert_eq!(this.news().await.len(), 0, "Maria has it, and it is still on the row");
    let task = this.held(LAYE).task(tasks.first().unwrap()).await.unwrap().unwrap();
    assert_eq!(task.state, "TASK_STATE_COMPLETED", "{}", task.says);
}

// 「[Opus 5.6] It landed before its day ended, and that is heard after: a link was down in between.」
#[tokio::test]
async fn what_landed_is_received_though_it_is_heard_after_its_day() {
    let (this, tasks) = Released::to(&[(MARIA, "Maria")]).await;
    let held = this.held(LAYE);
    let laye = this.laye().await;
    let mut maria = Listens::under(&this.at, &this.key, MARIA).await;
    let day = laye_said::collected::ON_THE_ROW;
    passes(&laye, &held, NOW + day - 61).await;
    let (id, reply) = maria.next().await;
    assert_eq!(passes(&laye, &held, NOW + day + 1).await, 0, "its day is over, and why it is not there is said");
    assert_eq!(this.news().await.len(), 1);
    maria.answers(&reply, landed(&id)).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    passes(&laye, &held, NOW + day + 5).await;
    assert_eq!(this.news().await.len(), 0, "it was received, and its person would be asked again");
    let task = held.task(tasks.first().unwrap()).await.unwrap().unwrap();
    assert_eq!(task.state, "TASK_STATE_COMPLETED", "{}", task.says);
}

// 「[Opus 5.6] The change-over: laye read on the stream that a session has it, etcd did not take that, and at」
// 「[Opus 5.6] the next look the stream does not read. What was read stays read.」
#[tokio::test]
async fn what_the_stream_said_was_received_is_not_forgotten() {
    let (mut this, tasks) = Released::to(&[(MARIA, "Maria")]).await;
    let laye = this.laye().await;
    assert_eq!(laye.carry(&this.kept, NOW).await, Vec::<String>::new());
    assert_eq!(its_session_takes(&this.at, &this.key, MARIA).await, 1);
    assert_eq!(laye.received().await.0.len(), 1);
    this.nats_again(&laye, "", "").await;

    let held = this.held(LAYE);
    let (wrote, _) = passes_and_says(&laye, &held, NOW + 60).await;
    let task = held.task(tasks.first().unwrap()).await.unwrap().unwrap();
    assert_eq!(wrote, 0, "something was said of what was received: {}", task.says);
    assert_eq!(this.news().await.len(), 0);
    assert_eq!(task.state, "TASK_STATE_COMPLETED", "{}", task.says);
}

/// 「[Opus 5.6] What stands beside Maria's message on the row: why it is not with its session.」
async fn on_the_row(held: &Collections<'_, Store>, now: u64) -> String {
    let row = held.row("google:1", now, true).await.unwrap();
    let why = row.first().unwrap().get("not_yet");
    why.map(|w| w.as_str().unwrap().to_string()).unwrap_or_default()
}

/// 「[Opus 5.6] etcd that is read, and takes nothing while `full`.」
struct Full<'a> {
    kept: &'a Store,
    full: std::sync::atomic::AtomicBool,
}

impl laye_said::Store for Full<'_> {
    async fn get(&self, key: &str) -> Result<Option<laye_said::Kv>, String> {
        laye_said::Store::get(self.kept, key).await
    }

    async fn under(&self, prefix: &str) -> Result<Vec<(String, laye_said::Kv)>, String> {
        laye_said::Store::under(self.kept, prefix).await
    }

    async fn txn(&self, unchanged: &[(&str, i64)], ops: Vec<laye_said::Op>) -> Result<bool, String> {
        if self.full.load(std::sync::atomic::Ordering::Relaxed) {
            return Err("etcd: database space exceeded".into());
        }
        laye_said::Store::txn(self.kept, unchanged, ops).await
    }
}

// "make it so the system cannot lie"
// 「[Opus 5.6] It landed, laye knows, and etcd does not take that. The row does not go on saying that no」
// 「[Opus 5.6] machine listens: it says what laye knows, and why it is still there.」
#[tokio::test]
async fn what_landed_and_is_not_kept_is_said_on_the_row() {
    let (this, _) = Released::to(&[(MARIA, "Maria")]).await;
    let kept = Full {
        kept: &this.kept,
        full: std::sync::atomic::AtomicBool::new(false),
    };
    let held = Collections {
        kept: &kept,
        laye: LAYE,
    };
    let laye = this.laye().await;
    let why = async |now: u64| {
        let row = laye.row(&held, "google:1", now).await.unwrap();
        let why = row.first().and_then(|i| i.get("not_yet")).and_then(|w| w.as_str());
        why.unwrap_or_default().to_string()
    };
    for at in [NOW, NOW + 60] {
        assert_eq!(laye.pass(&held, || at, |_| {}).await.failed, Vec::<String>::new());
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    laye.pass(&held, || NOW + 65, |_| {}).await;
    assert!(why(NOW + 65).await.contains(&Not::Refused.says("Maria")), "{}", why(NOW + 65).await);

    let mut maria = Listens::under(&this.at, &this.key, MARIA).await;
    laye.pass(&held, || NOW + 70, |_| {}).await;
    let (id, reply) = maria.next().await;
    kept.full.store(true, std::sync::atomic::Ordering::Relaxed);
    maria.answers(&reply, landed(&id)).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    let passed = laye.pass(&held, || NOW + 75, |_| {}).await;
    assert!(passed.failed.iter().any(|f| f.contains("database space exceeded")), "{:?}", passed.failed);
    let says = why(NOW + 75).await;
    assert!(says.contains("database space exceeded"), "{says}");
    assert!(!says.contains(&Not::Refused.says("Maria")), "{says}");

    kept.full.store(false, std::sync::atomic::Ordering::Relaxed);
    laye.pass(&held, || NOW + 80, |_| {}).await;
    assert_eq!(this.news().await.len(), 0, "etcd takes it again, and it is still on the row");
}

// 「[Opus 5.6] What laye could not do is reported when it begins, and again when it comes back after it was」
// 「[Opus 5.6] over. Not every five seconds while it lasts.」
#[tokio::test]
async fn what_laye_could_not_do_is_reported_once_while_it_lasts() {
    let (this, _) = Released::to(&[(MARIA, "Maria")]).await;
    let held = this.held(LAYE);
    let laye = this.laye().await;
    let mut one = Listens::under(&this.at, &this.key, MARIA).await;
    let mut other = Listens::under(&this.at, &this.key, MARIA).await;
    let writes = async |what: &[u8]| {
        let op = laye_said::Op::Put(format!("{NEWS}broken"), what.to_vec());
        assert!(laye_said::Store::txn(&this.kept, &[], vec![op]).await.unwrap());
    };
    let reported = async |now: u64| laye.pass(&held, || now, |_| {}).await.anew;
    writes(b"{\"id\":").await;
    let first = reported(NOW).await;
    assert_eq!(first.len(), 1, "{first:?}");
    assert!(first.iter().all(|why| why.contains("broken does not read")), "{first:?}");
    assert_eq!(reported(NOW + 5).await, Vec::<String>::new(), "it lasts, and was reported");
    assert_eq!(reported(NOW + 1200).await, Vec::<String>::new(), "it lasts, and was reported");

    // 「[Opus 5.6] A key that is on two machines is nobody's to see in a log.」
    let ((id, reply), (_, to_other)) = (one.next().await, other.next().await);
    let by = |machine: &str| serde_json::json!({ "id": id, "landed": true, "by": machine }).to_string();
    one.answers(&reply, by("did:key:z6MkOne")).await;
    other.answers(&to_other, by("did:key:z6MkOther")).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    let two = reported(NOW + 1205).await;
    assert_eq!(two.len(), 1, "{two:?}");
    assert!(two.iter().all(|why| why.contains("z6MkOne") && why.contains("z6MkOther")), "{two:?}");

    let gone = laye_said::Op::Delete(format!("{NEWS}broken"));
    assert!(laye_said::Store::txn(&this.kept, &[], vec![gone]).await.unwrap());
    assert_eq!(reported(NOW + 1210).await, Vec::<String>::new());
    assert_eq!(reported(NOW + 1900).await, Vec::<String>::new());
    writes(b"{\"id\":").await;
    assert_eq!(reported(NOW + 1905).await.len(), 1, "it was over, and began again");
}

// "make it so the system cannot lie"
// 「[Opus 5.6] That laye could not ask is not said any more from the moment it asked.」
#[tokio::test]
async fn that_laye_could_not_ask_ends_as_it_asks() {
    let (mut this, tasks) = Released::to(&[(MARIA, "Maria")]).await;
    let laye = this.laye().await;
    let maria = Listens::under(&this.at, &this.key, MARIA).await;
    this.nats_gone(&laye).await;
    passes_and_says(&laye, &this.held(LAYE), NOW + 60).await;
    let before = on_the_row(&this.held(LAYE), NOW + 60).await;
    assert!(before.contains("could not ask"), "{before}");

    this.nats_again(&laye, "", "").await;
    let deadline = Instant::now() + Duration::from_secs(20);
    while maria.client.connection_state() != async_nats::connection::State::Connected {
        assert!(Instant::now() < deadline, "Maria's machine did not come back to NATS");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let held = this.held(LAYE);
    passes_and_says(&laye, &held, NOW + 65).await;
    let after = on_the_row(&held, NOW + 65).await;
    let says = held.task(tasks.first().unwrap()).await.unwrap().unwrap().says;
    assert!(!after.contains("could not ask"), "{after}");
    assert!(!says.contains("could not ask"), "{says}");
}

// "make it so the system cannot lie"
// 「[Opus 5.6] laye was away, is back, and the machine it asks says nothing: that is said once, and stays.」
#[tokio::test]
async fn silence_after_laye_was_away_is_said_and_stays() {
    let (mut this, tasks) = Released::to(&[(MARIA, "Maria")]).await;
    let laye = this.laye().await;
    let maria = Listens::under(&this.at, &this.key, MARIA).await;
    this.nats_gone(&laye).await;
    passes_and_says(&laye, &this.held(LAYE), NOW + 60).await;
    let keeps = format!("jetstream {{ store_dir: \"{}\" }}", scratch("nats-silent").display());
    this.nats_again(&laye, &keeps, "").await;
    let deadline = Instant::now() + Duration::from_secs(20);
    while maria.client.connection_state() != async_nats::connection::State::Connected {
        assert!(Instant::now() < deadline, "Maria's machine did not come back to NATS");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let held = this.held(LAYE);
    for at in [65, 70, 75] {
        passes_and_says(&laye, &held, NOW + at).await;
    }
    let mut wrote = 0;
    for at in [80, 85, 90, 95, 100] {
        wrote += passes_and_says(&laye, &held, NOW + at).await.0;
        let row = on_the_row(&held, NOW + at).await;
        let says = held.task(tasks.first().unwrap()).await.unwrap().unwrap().says;
        for said in [&row, &says] {
            assert!(said.contains(&Not::NoAnswer.says("Maria")), "{at} s after its release: {said}");
        }
    }
    assert_eq!(wrote, 1, "it is said once");
}

// 「[Opus 5.6] A laye says since when it found it, and not when it wrote it down. One that stopped says」
// 「[Opus 5.6] nothing any more after a while; what one that goes on says stays, with its first time.」
#[tokio::test]
async fn a_reason_is_said_since_it_was_found_and_as_long_as_its_laye_stands_by_it() {
    let (this, tasks) = Released::to(&[(MARIA, "Maria")]).await;
    let (held, stopped) = (this.held(LAYE), this.held("did:key:z6MkLayeThere"));
    let laye = this.laye().await;
    for at in [0, 5, 10] {
        assert_eq!(passes(&laye, &held, NOW + at).await, 0, "its minute is not over");
    }
    let first = this.news().await;
    let first = serde_json::from_slice(&first.first().unwrap().1.value).unwrap();
    assert!(stopped.not_yet(&first, "ground's store did not take it", NOW + 60, NOW + 60).await.unwrap());
    assert_eq!(passes(&laye, &held, NOW + 60).await, 1);
    // 「[Opus 5.6] NATS refuses at once: the pass that asked can hear it itself, or the next one does.」
    let row = on_the_row(&held, NOW + 60).await;
    let found = [NOW, NOW + 5].map(laye_said::collected::stamp).into_iter().find(|at| row.contains(at));
    let found = found.unwrap_or_else(|| panic!("it was found in the first two passes: {row}"));
    assert!(row.contains("ground's store did not take it"), "{row}");

    let mut again = 0;
    for minutes in 2..=60 {
        again += passes(&laye, &held, NOW + minutes * 60).await;
    }
    assert_eq!(again, 0, "the same is said to be new");
    let row = on_the_row(&held, NOW + 3600).await;
    let says = held.task(tasks.first().unwrap()).await.unwrap().unwrap().says;
    for said in [&row, &says] {
        assert!(said.contains(&found) && said.contains(&Not::Refused.says("Maria")), "{said}");
        assert!(!said.contains("ground's store did not take it"), "its laye stopped an hour ago: {said}");
    }
}

// "make it so the system cannot lie"
// 「[Opus 5.6] NATS does not let laye in: its words for that are on the row and with who sent it.」
#[tokio::test]
async fn why_nats_let_the_link_go_is_said() {
    let (mut this, tasks) = Released::to(&[(MARIA, "Maria")]).await;
    let laye = this.laye().await;
    this.nats_gone(&laye).await;
    this.nats = Some(nats_that(this.addr, scratch("nats-another"), &laye_me::fresh(), "", "").await);
    let held = this.held(LAYE);
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        passes_and_says(&laye, &held, NOW + 60).await;
        let row = on_the_row(&held, NOW + 60).await;
        let says = held.task(tasks.first().unwrap()).await.unwrap().unwrap().says;
        if [&row, &says].iter().all(|s| s.to_lowercase().contains("authorization violation")) {
            break;
        }
        assert!(Instant::now() < deadline, "why is not said: {row}");
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
}

// 「[Opus 5.6] Of what went onto the stream, laye's log does not say that it is not on NATS.」
#[tokio::test]
async fn the_log_says_of_each_failure_what_failed() {
    let (mut this, _) = Released::to(&[(MARIA, "Maria")]).await;
    let laye = this.laye().await;
    this.nats_again(&laye, "", ", permissions: { subscribe: { deny: \"_INBOX.>\" } }").await;
    let held = this.held(LAYE);
    let log = std::sync::Mutex::new(Vec::new());
    for at in [60, 65] {
        laye.pass(&held, || NOW + at, |what| log.lock().unwrap().push(what.to_string())).await;
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
    let deaf: Vec<String> = log
        .into_inner()
        .unwrap()
        .into_iter()
        .filter(|l| l.to_lowercase().contains("permissions violation") && !l.contains("is not handed on"))
        .collect();
    assert!(!deaf.is_empty(), "that laye may not hear is not in the log");
    assert!(deaf.iter().all(|l| !l.contains("is not on NATS")), "{deaf:?}");
}
