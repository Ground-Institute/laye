#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

// 「[Opus 5.5] Five refusals of the same ask in one second were kept as five collections,」
// 「[Opus 5.5] each its own Live Activity and its own row in ag (q, 2026-11-28 09:03:13).」
// 「[Opus 5.5] The same ask, refused at once, is kept once. Runs a real etcd, the `etcd`」
// 「[Opus 5.5] on PATH or the one $ETCD names.」


use hyper_util::client::legacy::Client;
use hyper_util::rt::TokioExecutor;
use laye_front::collected::{Admit, Ask, Collections};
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

const KAPTEYN: &str = "did:key:z6MkKapteyn";
const ASKER: &str = "did:key:z6MkAsker";

#[tokio::test]
async fn the_same_ask_refused_at_once_is_kept_once() {
    let etcd = etcd("one-ask").await;
    let kv = store(&etcd.at);
    let held = Collections {
        kept: &kv,
        laye: LAYE,
    };
    for round in 0..10 {
        let asker = format!("{ASKER}{round}");
        let ask = Ask::Admit(Admit {
            peer: KAPTEYN.into(),
            did: asker.clone(),
            label: String::new(),
        });
        let put = futures::future::join_all(
            (0..20).map(|_| held.lacked(&ask, "kapteyn", &asker, "Keeper", PERSON, 1_764_320_593)),
        )
        .await;
        let put: Vec<bool> = put.into_iter().map(|p| p.unwrap()).collect();
        assert_eq!(
            put.iter().filter(|p| **p).count(),
            1,
            "round {round}: {put:?}"
        );
    }
    let all = held.all().await.unwrap();
    let waiting: usize = all.iter().map(|c| c.waiting.len()).sum();
    assert_eq!((all.len(), waiting), (10, 10));
}
