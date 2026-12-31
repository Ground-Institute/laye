// "yes, because I should be running on my laye, me being myself as my own operator with my own agents."
//! 「[Opus 5.6] The questions this laye keeps on its person's phone (laye-rns), over its own HTTP and etcd, each」
//! 「[Opus 5.6] by a task of its own.」

use std::collections::HashMap;
use std::sync::Arc;

use bytes::Bytes;
use http_body_util::{BodyExt, Full};
use hyper::Request;
use laye_rns::{AGAIN_AFTER, HELD, Phone, Service, Then, under};
pub use laye_rns::{CATALOG, ON_THE_PHONE, gone, json_of_struct, reason, structed, v1, word};
use prost::Message;
use sacred_error::Error;
use tokio::task::{AbortHandle, JoinSet};

use crate::asks_the_phone::Rns;
use crate::etcd::Etcd;
use crate::{Inner, made, now, signed_for};

/// 「[Opus 5.6] Remote Notification Service, as this laye asks it.」
pub(crate) struct AskedBy<'a> {
    inner: &'a Inner,
    rns: &'a Rns,
}

impl Service for AskedBy<'_> {
    fn origin(&self) -> &str {
        self.rns.at.origin()
    }

    fn phone(&self) -> &str {
        &self.rns.phone
    }

    fn person(&self) -> String {
        self.inner.roots.all().into_iter().next().unwrap_or_default()
    }

    async fn post(&self, path: &str, body: Vec<u8>) -> Result<(u16, Vec<u8>), String> {
        let signed = signed_for(self.inner, self.origin()).map_err(|why| format!("laye's signature was not made: {why}"))?;
        let req = Request::post(path)
            .header(hyper::header::HOST, self.rns.at.host())
            .header(hyper::header::CONTENT_TYPE, "application/proto")
            .header("connect-protocol-version", "1")
            .header(hyper::header::AUTHORIZATION, signed)
            .body(Full::new(Bytes::from(body)))
            .map_err(|e| e.to_string())?;
        tokio::time::timeout(HELD, async {
            let resp = self.rns.at.ask(req).await?;
            let status = resp.status().as_u16();
            let body = resp.into_body().collect().await.map_err(|e| e.to_string())?;
            Ok((status, body.to_bytes().to_vec()))
        })
        .await
        .map_err(|e| e.to_string())?
    }

    fn now(&self) -> u64 {
        now()
    }

    fn says(&self, line: &str) {
        eprintln!("laye-front: {line}");
    }

    fn reported(&self, failure: &Error) {
        reported(failure);
    }

    async fn changed(&self) {
        crate::changed_now(self.inner);
    }
}

/// 「[Opus 5.6] None where this laye puts nothing on a phone.」
pub(crate) fn service(inner: &Inner) -> Option<AskedBy<'_>> {
    inner.rns.as_ref().map(|rns| AskedBy { inner, rns })
}

pub(crate) fn phone<'a>(inner: &'a Inner, etcd: &'a Etcd, service: &'a AskedBy<'a>) -> Phone<'a, Etcd, AskedBy<'a>> {
    Phone { kept: etcd, laye: &inner.did, service }
}

impl Rns {
    pub(crate) async fn call_of<A: Message + Default>(
        &self,
        inner: &Inner,
        service: &str,
        method: &str,
        asked: &impl Message,
        title: &str,
    ) -> Result<A, Error> {
        laye_rns::call_of(&AskedBy { inner, rns: self }, service, method, asked, title).await
    }
}

pub(crate) fn reported(failure: &Error) {
    eprintln!("laye-front: {}: {}", failure.title(), failure.why());
    sacred_error::report::shown(failure);
}

/// 「[Opus 5.6] Nobody who asks or answers waits for the service: each question is kept on the phone beside them.」
pub(crate) async fn keeps_the_phone(inner: Arc<Inner>) {
    let Some(keys) = &inner.passkeys else {
        return;
    };
    if inner.rns.is_none() {
        return;
    }
    let mut changed = inner.asks_changed.subscribe();
    let mut tasks = JoinSet::new();
    let mut kept: HashMap<String, AbortHandle> = HashMap::new();
    loop {
        changed.mark_unchanged();
        while tasks.try_join_next().is_some() {}
        kept.retain(|_, task| !task.is_finished());
        let read = keys.etcd.under(&under(&inner.did)).await;
        let was_read = read.is_ok();
        match read {
            Ok(rows) => {
                for (key, _) in rows {
                    if !kept.contains_key(&key) {
                        let task = tasks.spawn(stands(inner.clone(), key.clone()));
                        kept.insert(key, task);
                    }
                }
            }
            Err(why) => reported(&made(
                503,
                "the questions on the phone were not read".into(),
                format!("{}: {why}", under(&inner.did)),
            )),
        }
        if was_read {
            if changed.changed().await.is_err() {
                return;
            }
        } else {
            drop(tokio::time::timeout(AGAIN_AFTER, changed.changed()).await);
        }
    }
}

async fn stands(inner: Arc<Inner>, key: String) {
    let (Some(service), Some(keys)) = (service(&inner), &inner.passkeys) else {
        return;
    };
    let phone = phone(&inner, &keys.etcd, &service);
    let mut changed = inner.asks_changed.subscribe();
    loop {
        changed.mark_unchanged();
        let after = match phone.step(&key).await {
            Then::Over => return,
            Then::AtOnce => continue,
            Then::Listen(wait) | Then::After(wait) => wait,
        };
        drop(tokio::time::timeout(after, changed.changed()).await);
    }
}
