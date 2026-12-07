//! laye-peer --key <path> --listen <multiaddr>... --dial <multiaddr>... --topic <topic>...
//!
//! Starts a laye peer others connect to, connected to the peers it dials,
//! each named with its /p2p/ id and dialed again while it is away. Says who it is and every address it
//! listens on, then every laye event, one JSON line each on stdout. A failure
//! is one sacred-error JSON line on stderr.

use std::path::PathBuf;
use std::time::Duration;

use laye_net::{NetEvent, Topic};

/// What `--help` answers: how laye-peer is run.
// "A person's first move with a binary they just downloaded is --help."
const USAGE: &str =
    "laye-peer --key <path> --listen <multiaddr>... [--dial <multiaddr>...] [--topic <topic>...]

  --key <path>          your party's key; made at that path the first time, and kept there
  --listen <multiaddr>  where others connect to this peer, e.g. /ip4/0.0.0.0/tcp/4001/ws
  --dial <multiaddr>    a peer to connect to, named with its /p2p/ id; dialed again while it is away
  --topic <topic>       a topic to take part in

Says who it is and every address it listens on, then every laye event, one JSON line each on stdout.
https://c.sbvh.nl/health says where to dial laye.ground.institute's peer.
";

struct Args {
    key: PathBuf,
    listen: Vec<String>,
    dial: Vec<String>,
    topics: Vec<Topic>,
}

fn args() -> Result<Args, Box<sacred_error::Error>> {
    let mut key = None;
    let mut listen = Vec::new();
    let mut dial = Vec::new();
    let mut topics = Vec::new();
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
    })
}

fn fail(error: &sacred_error::Error) -> ! {
    match serde_json::to_string(error) {
        Ok(line) => eprintln!("{line}"),
        Err(e) => eprintln!("{error:?}; and it did not serialize: {e}"),
    }
    std::process::exit(1)
}

#[tokio::main]
async fn main() {
    let args = args().unwrap_or_else(|e| fail(&e));
    let keypair = laye_peer::key_at(&args.key).unwrap_or_else(|e| fail(&e));
    let did = laye_peer::did_of(&keypair).unwrap_or_default();
    let (net, drive) = laye_peer::listening(keypair, args.listen, args.dial, args.topics)
        .unwrap_or_else(|e| {
            fail(&laye_peer::error(
                "start",
                "the peer did not start",
                e.to_string(),
            ))
        });
    tokio::spawn(drive);

    println!(
        "{}",
        serde_json::json!({ "peer": net.identity().0, "did": did })
    );
    loop {
        for event in net.poll_events() {
            match serde_json::to_string(&event) {
                Ok(line) => println!("{line}"),
                Err(e) => fail(&laye_peer::error(
                    "event",
                    "a laye event did not serialize",
                    e.to_string(),
                )),
            }
            match &event {
                NetEvent::Listening { addr } => println!(
                    "{}",
                    serde_json::json!({ "dial": format!("{addr}/p2p/{}", net.identity().0) })
                ),
                // A peer nobody can connect to is no peer: it stops, and says why.
                NetEvent::Unreachable { reason } => fail(&laye_peer::error(
                    "listen",
                    "the peer listens on nothing, so nobody can connect to it",
                    reason.clone(),
                )),
                _ => {}
            }
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
}
