//! 「[Opus 5.6] The one way a test here runs a real etcd, or another program, and stops it with itself.」

// "On 2026-11-29 one etcd of thirteen never answered in CI"
// "Make sure that nothing you create is a black box."
// 「[Opus 5.6] The tests of a file run at once, and what was a free port may be taken by the time etcd asks for it.」
// 「[Opus 5.6] etcd then ends, and says so: its words are kept, and it is started again on other ports.」

#![allow(dead_code, reason = "not every file here uses all of it")]

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use http_body_util::{BodyExt, Full};
use hyper::body::Bytes;
use hyper_util::{client::legacy::Client, rt::TokioExecutor};
use tokio::net::TcpListener;

pub struct Running {
    pub child: Child,
    pub data: PathBuf,
}

impl Drop for Running {
    fn drop(&mut self) {
        if let Err(e) = self.child.kill().and_then(|()| self.child.wait().map(|_| ())) {
            eprintln!("what this test ran was not stopped: {e}");
        }
        for gone in [std::fs::remove_dir_all(&self.data), std::fs::remove_file(log_of(&self.data))] {
            if let Err(e) = gone {
                eprintln!("{} was not removed: {e}", self.data.display());
            }
        }
    }
}

fn log_of(data: &Path) -> PathBuf {
    data.with_extension("log")
}

impl Running {
    /// 「[Opus 5.6] What it said last, in its own words.」
    pub fn said(&self) -> String {
        let said = std::fs::read_to_string(log_of(&self.data)).unwrap_or_else(|e| format!("what it said was not read: {e}"));
        let lines: Vec<&str> = said.lines().collect();
        lines[lines.len().saturating_sub(6)..].join("\n")
    }
}

/// 「[Opus 5.6] etcd, run for one test.」
pub struct Etcd {
    pub at: String,
    _running: Running,
}

pub async fn free_addr() -> SocketAddr {
    TcpListener::bind("127.0.0.1:0").await.unwrap().local_addr().unwrap()
}

pub fn scratch(name: &str) -> PathBuf {
    static NTH: AtomicUsize = AtomicUsize::new(0);
    let nth = NTH.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("laye-test-{name}-{}-{nth}", std::process::id()));
    if let Err(e) = std::fs::remove_dir_all(&dir) {
        assert_eq!(e.kind(), std::io::ErrorKind::NotFound, "{e}");
    }
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// 「[Opus 5.6] The program `named` in the environment, or `or`, with what it says kept beside its data.」
pub fn run(named: &str, or: &str, args: &[String], data: PathBuf) -> Running {
    let binary = std::env::var(named).unwrap_or_else(|_| or.into());
    let log = std::fs::File::create(log_of(&data)).unwrap();
    let child = Command::new(&binary)
        .args(args)
        .stdout(Stdio::from(log.try_clone().unwrap()))
        .stderr(Stdio::from(log))
        .spawn()
        .unwrap_or_else(|e| panic!("{binary} did not start; this test runs a real one: {e}"));
    Running { child, data }
}

async fn answers(at: &str) -> Result<(), String> {
    let asked = hyper::Request::post(format!("{at}/v3/kv/range"))
        .header("Content-Type", "application/json")
        .body(Full::new(Bytes::from(r#"{"key":"AA=="}"#)))
        .unwrap();
    let client = Client::builder(TokioExecutor::new()).build_http::<Full<Bytes>>();
    let answered = client.request(asked).await.map_err(|e| format!("{e:?}"))?;
    let status = answered.status();
    let body = answered.into_body().collect().await.map_err(|e| e.to_string())?.to_bytes();
    if status == 200 { Ok(()) } else { Err(format!("{status} {}", String::from_utf8_lossy(&body))) }
}

pub async fn etcd(name: &str) -> Etcd {
    let mut ended = Vec::new();
    for _ in 0..5 {
        let (client, peer) = (free_addr().await, free_addr().await);
        let data = scratch(&format!("{name}-etcd"));
        let at = format!("http://{client}");
        let args = [
            "--name=t".into(),
            format!("--data-dir={}", data.display()),
            format!("--listen-client-urls={at}"),
            format!("--advertise-client-urls={at}"),
            format!("--listen-peer-urls=http://{peer}"),
            format!("--initial-advertise-peer-urls=http://{peer}"),
            format!("--initial-cluster=t=http://{peer}"),
        ];
        let mut running = run("ETCD", "etcd", &args, data);
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            let why = match answers(&at).await {
                Ok(()) => return Etcd { at, _running: running },
                Err(why) => why,
            };
            if let Some(status) = running.child.try_wait().unwrap() {
                let said = format!("etcd at {at} ended ({status}) before it answered:\n{}", running.said());
                eprintln!("{said}\nand is started again");
                ended.push(said);
                break;
            }
            assert!(Instant::now() < deadline, "etcd at {at} did not answer: {why}\n{}", running.said());
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }
    panic!("five times: {}", ended.join("\n"));
}
