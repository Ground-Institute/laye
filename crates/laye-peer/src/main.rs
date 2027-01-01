//! laye-peer --key <path> --listen <multiaddr>... --dial <multiaddr>... --topic <topic>...
//!
//! Starts a laye peer others connect to, connected to the peers it dials,
//! each named with its /p2p/ id and dialed again while it is away. Says who it is and every address it
//! listens on, then every laye event, one JSON line each on stdout. A failure
//! is one sacred-error JSON line on stderr.

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

use laye_net::{NetEvent, Topic};

/// What `--help` answers: how laye-peer is run.
// "A person's first move with a binary they just downloaded is --help."
const USAGE: &str =
    "laye-peer --key <path> --listen <multiaddr>... [--dial <multiaddr>...] [--topic <topic>...] [--errors <node>]

  --key <path>          your party's key; made at that path the first time, and kept there
  --listen <multiaddr>  where others connect to this peer, e.g. /ip4/0.0.0.0/tcp/4001/ws
  --dial <multiaddr>    a peer to connect to, named with its /p2p/ id; dialed again while it is away
  --topic <topic>       a topic to take part in
  --errors <node>       your QNTX node, e.g. https://api.q.sbvh.nl: what fails goes there too, and not only in this log

Says who it is and every address it listens on, then every laye event, one JSON line each on stdout.
https://c.sbvh.nl/health says where to dial laye.ground.institute's peer.
";

struct Args {
    key: PathBuf,
    listen: Vec<String>,
    dial: Vec<String>,
    topics: Vec<Topic>,
    errors: String,
}

fn args() -> laye_peer::Result<Args> {
    let mut key = None;
    let mut listen = Vec::new();
    let mut dial = Vec::new();
    let mut topics = Vec::new();
    let mut errors = String::new();
    let mut it = std::env::args().skip(1);
    while let Some(flag) = it.next() {
        if flag == "--help" || flag == "-h" {
            print!("{USAGE}");
            std::process::exit(0);
        }
        let value = it.next().ok_or_else(|| {
            laye_peer::error(
                "args",
                "a flag was given no value",
                format!("{flag} names nothing"),
            )
        })?;
        match flag.as_str() {
            "--key" => key = Some(PathBuf::from(value)),
            "--listen" => listen.push(value),
            "--dial" => dial.push(value),
            "--topic" => topics.push(Topic(value)),
            "--errors" => errors = value,
            _ => {
                return Err(laye_peer::error(
                    "args",
                    "laye-peer does not know this flag",
                    format!(
                        "{flag}; it takes --key, --listen, --dial and --topic, and --help says how"
                    ),
                ));
            }
        }
    }
    let key = key.ok_or_else(|| {
        laye_peer::error(
            "args",
            "laye-peer was not told where its key is",
            "--key <path> names it; a key is made there when none is",
        )
    })?;
    if listen.is_empty() {
        return Err(laye_peer::error(
            "args",
            "laye-peer was not told where to listen",
            "--listen <multiaddr>, e.g. /ip4/0.0.0.0/tcp/4001/ws",
        ));
    }
    Ok(Args {
        key,
        listen,
        dial,
        topics,
        errors,
    })
}

/// "why dont they all just have error routing set?"
/// 「[Opus 5.6] What fails is in this log, whole, and goes to the node the one who runs it names.」
#[tokio::main]
async fn main() -> ExitCode {
    sacred_error::kept_by(sacred_error::says);
    let args = match args() {
        Ok(args) => args,
        Err(why) => {
            why.tell();
            return ExitCode::FAILURE;
        }
    };
    let reporting = sacred_error::report::report(sacred_error::report::Reporting {
        node: laye_peer::errors_at("laye", &args.errors),
        environment: Some("laye-peer".into()),
        ..Default::default()
    })
    .map_err(|why| laye_peer::error("args", "--errors names no node", why));
    let ran = match &reporting {
        Ok(_) => runs(args).await,
        Err(why) => Err(why.clone()),
    };
    let Err(why) = ran else {
        return ExitCode::SUCCESS;
    };
    why.tell();
    drop(reporting);
    ExitCode::FAILURE
}

async fn runs(args: Args) -> laye_peer::Result<()> {
    let keypair = laye_peer::key_at(&args.key)?;
    let did = laye_peer::did_of(&keypair)?;
    let (net, drive) = laye_peer::listening(keypair, args.listen, args.dial, args.topics)
        .map_err(|e| laye_peer::error("start", "the peer did not start", e.to_string()))?;
    tokio::spawn(drive);

    println!(
        "{}",
        serde_json::json!({ "peer": net.identity().0, "did": did })
    );
    let began = std::time::Instant::now();
    loop {
        for event in net.poll_events() {
            match serde_json::to_string(&event) {
                Ok(line) => println!("{line}"),
                Err(e) => {
                    return Err(laye_peer::error(
                        "event",
                        "a laye event did not serialize",
                        e.to_string(),
                    ));
                }
            }
            match &event {
                NetEvent::Listening { addr } => println!(
                    "{}",
                    serde_json::json!({ "dial": format!("{addr}/p2p/{}", net.identity().0) })
                ),
                // A peer nobody can connect to is no peer: it stops, and says why.
                NetEvent::Unreachable { reason } => {
                    return Err(laye_peer::error(
                        "listen",
                        "the peer listens on nothing, so nobody can connect to it",
                        reason.clone(),
                    ));
                }
                // 「[Opus 5.6] By its kind: what it says has the address of whoever dialled in it. Each is a line above.」
                NetEvent::Error(e) => {
                    let why = laye_peer::error("net", "laye's net met a failure", e.to_string());
                    laye_said::lasting::lasts_as(e.kind(), why, began.elapsed().as_secs());
                }
                _ => {}
            }
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
}
