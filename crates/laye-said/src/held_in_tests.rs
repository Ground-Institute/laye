//! 「[Opus 5.6] What is kept, held in a map: the store the tests ask.」

use std::cell::RefCell;
use std::collections::BTreeMap;

use laye_me::Keypair;

use crate::{Kv, Op, Store};

#[derive(Default)]
pub struct Held(pub RefCell<(i64, BTreeMap<String, (Vec<u8>, i64)>)>);

impl Store for Held {
    async fn get(&self, key: &str) -> Result<Option<Kv>, String> {
        Ok(self.0.borrow().1.get(key).map(|(value, at)| Kv { value: value.clone(), mod_revision: *at }))
    }
    async fn under(&self, prefix: &str) -> Result<Vec<(String, Kv)>, String> {
        let held = self.0.borrow();
        let under = held.1.iter().filter(|(key, _)| key.starts_with(prefix));
        Ok(under.map(|(key, (value, at))| (key.clone(), Kv { value: value.clone(), mod_revision: *at })).collect())
    }
    async fn txn(&self, unchanged: &[(&str, i64)], ops: Vec<Op>) -> Result<bool, String> {
        let mut held = self.0.borrow_mut();
        if unchanged.iter().any(|(key, at)| held.1.get(*key).map_or(0, |(_, is)| *is) != *at) {
            return Ok(false);
        }
        held.0 += 1;
        let revision = held.0;
        for op in ops {
            match op {
                Op::Put(key, value, _) => held.1.insert(key, (value, revision)),
                Op::Delete(key) => held.1.remove(&key),
            };
        }
        Ok(true)
    }
}

/// 「[Opus 5.6] The store above never waits: what asks it is done the first time it is polled.」
pub fn done<T>(asked: impl Future<Output = T>) -> T {
    let mut asked = std::pin::pin!(asked);
    match asked.as_mut().poll(&mut std::task::Context::from_waker(std::task::Waker::noop())) {
        std::task::Poll::Ready(is) => is,
        std::task::Poll::Pending => panic!("the store waited"),
    }
}

pub fn did(key: &Keypair) -> String {
    laye_me::didkey::encode(&key.public().try_into_ed25519().unwrap().to_bytes())
}
