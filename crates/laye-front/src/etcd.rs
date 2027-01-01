//! etcd, as laye asks it: through its JSON gateway (`/v3/...`), with keys and
//! values in base64, over the HTTP client laye already holds.

// "Isn't it covered by using etcd ?"
// "I'd put names under /names/ there from the start,"
// "all right"

use laye_said::reached::Reached;
use laye_said::{Result, broke, whole};
use std::collections::BTreeMap;

use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use bytes::Bytes;
use http_body_util::{BodyExt, Full};
use hyper::Request;
use hyper_util::client::legacy::Client;
use hyper_util::client::legacy::connect::HttpConnector;
use serde_json::{Value, json};

pub struct Etcd {
    /// Where etcd answers its clients: http://127.0.0.1:2379.
    at: String,
    client: Client<HttpConnector, Full<Bytes>>,
    /// The user and password laye asks as, when it asks as one.
    user: Option<(String, String)>,
    /// The token etcd gave for them, until it says it is no longer one.
    token: std::sync::Mutex<Option<String>>,
    /// "connectivity is state btw."
    pub(crate) reached: Reached,
}

pub use laye_said::{Kv, Op, Stays};

/// 「[Opus 5.5] etcd keeps what is said, for laye-front: the store laye-said's collections」
/// 「[Opus 5.5] are kept in here, as a Durable Object is in C.」
impl laye_said::Store for Etcd {
    async fn get(&self, key: &str) -> Result<Option<Kv>> {
        Etcd::get(self, key).await
    }

    async fn under(&self, prefix: &str) -> Result<Vec<(String, Kv)>> {
        Etcd::under(self, prefix).await
    }

    async fn txn(&self, unchanged: &[(&str, i64)], ops: Vec<Op>) -> Result<bool> {
        Etcd::txn(self, unchanged, ops).await
    }
}

impl Etcd {
    pub fn new(at: &str, client: Client<HttpConnector, Full<Bytes>>) -> Self {
        Etcd {
            at: at.trim_end_matches('/').to_string(),
            client,
            user: None,
            token: std::sync::Mutex::new(None),
            reached: Reached::new(format!("etcd at {at}")),
        }
    }

    // "names and collections and just smaller things, messages say's status"
    //
    /// Asks as `user`, whose role reaches only the keys laye keeps. An etcd
    /// whose authentication is not enabled yet is asked as nobody.
    pub fn as_user(mut self, user: &str, password: &str) -> Self {
        self.user = Some((user.to_string(), password.to_string()));
        self
    }

    /// The token to ask with: the one held, or a new one when `fresh` or
    /// none is held. None when laye asks as nobody, or etcd authenticates
    /// nobody yet.
    async fn token(&self, fresh: bool) -> Result<Option<String>> {
        let Some((user, password)) = &self.user else {
            return Ok(None);
        };
        if !fresh && let Some(held) = self.token.lock().map_err(|e| broke(e.to_string()))?.clone() {
            return Ok(Some(held));
        }
        let given = match self
            .post(
                "/v3/auth/authenticate",
                &json!({ "name": user, "password": password }),
                None,
            )
            .await
        {
            Ok(answer) => answer
                .get("token")
                .and_then(Value::as_str)
                .map(str::to_string)
                .ok_or_else(|| broke(format!("etcd gave {user} no token")))?,
            Err(why) if why.title().contains("authentication is not enabled") => {
                laye_said::theirs::<()>(Err(why));
                return Ok(None);
            }
            Err(why) => return Err(why),
        };
        *self.token.lock().map_err(|e| broke(e.to_string()))? = Some(given.clone());
        Ok(Some(given))
    }

    /// The key's value, or None when nothing is kept at it.
    pub async fn get(&self, key: &str) -> Result<Option<Kv>> {
        let answer = self
            .ask("/v3/kv/range", json!({ "key": B64.encode(key) }))
            .await?;
        let Some(kv) = answer
            .get("kvs")
            .and_then(Value::as_array)
            .and_then(|kvs| kvs.first())
        else {
            return Ok(None);
        };
        let value = kv
            .get("value")
            .and_then(Value::as_str)
            .map(|v| B64.decode(v))
            .transpose()
            .map_err(|e| broke(format!("etcd's value at {key} is not base64: {e}")))?
            .unwrap_or_default();
        Ok(Some(Kv {
            value,
            mod_revision: revision(kv.get("mod_revision"))?,
        }))
    }

    /// Every key under `prefix`, with its value and revision, in key order.
    pub async fn under(&self, prefix: &str) -> Result<Vec<(String, Kv)>> {
        let mut end = prefix.as_bytes().to_vec();
        // The range's end is the prefix with its last byte one past.
        if let Some(last) = end.last_mut() {
            *last = last.saturating_add(1);
        }
        let answer = self
            .ask(
                "/v3/kv/range",
                json!({ "key": B64.encode(prefix), "range_end": B64.encode(end) }),
            )
            .await?;
        let Some(kvs) = answer.get("kvs").and_then(Value::as_array) else {
            return Ok(Vec::new());
        };
        kvs.iter().map(|kv| read(kv, prefix)).collect()
    }

    /// 「[Opus 5.6] What is under `prefix` with no lease: etcd keeps it until it is taken out. A page at」
    /// 「[Opus 5.6] a time, since what never ended is as much as was ever written.」
    pub async fn without_end(&self, prefix: &str) -> Result<Vec<(String, Kv)>> {
        let mut end = prefix.as_bytes().to_vec();
        if let Some(last) = end.last_mut() {
            *last = last.saturating_add(1);
        }
        let mut from = prefix.as_bytes().to_vec();
        let mut found = Vec::new();
        loop {
            let answer = self
                .ask(
                    "/v3/kv/range",
                    json!({ "key": B64.encode(&from), "range_end": B64.encode(&end), "limit": "128" }),
                )
                .await?;
            let Some(kvs) = answer.get("kvs").and_then(Value::as_array) else {
                return Ok(found);
            };
            for kv in kvs {
                let (key, held) = read(kv, prefix)?;
                from = key.as_bytes().to_vec();
                from.push(0);
                if revision(kv.get("lease"))? == 0 {
                    found.push((key, held));
                }
            }
            if answer.get("more").and_then(Value::as_bool) != Some(true) {
                return Ok(found);
            }
        }
    }

    /// The ops, done together, only when each key is still at the revision it
    /// was read at: 0 for a key nothing is kept at. Whether they were done.
    pub async fn txn(&self, unchanged: &[(&str, i64)], ops: Vec<Op>) -> Result<bool> {
        let compare: Vec<Value> = unchanged
            .iter()
            .map(|(key, at)| {
                json!({
                    "key": B64.encode(key),
                    "target": "MOD",
                    "result": "EQUAL",
                    "mod_revision": at.to_string(),
                })
            })
            .collect();
        // 「[Opus 5.6] One lease for all that stays as long: each is one more ask of etcd.」
        let mut leases: BTreeMap<u64, String> = BTreeMap::new();
        for op in &ops {
            if let Op::Put(_, _, Stays::For(seconds)) = op
                && !leases.contains_key(seconds)
            {
                leases.insert(*seconds, self.lease(*seconds).await?);
            }
        }
        let success: Vec<Value> = ops
            .into_iter()
            .map(|op| match op {
                Op::Put(key, value, Stays::UntilTakenOut) => json!({
                    "request_put": { "key": B64.encode(key), "value": B64.encode(value) }
                }),
                Op::Put(key, value, Stays::For(seconds)) => json!({
                    "request_put": {
                        "key": B64.encode(key),
                        "value": B64.encode(value),
                        "lease": leases.get(&seconds),
                    }
                }),
                Op::Delete(key) => json!({
                    "request_delete_range": { "key": B64.encode(key) }
                }),
            })
            .collect();
        let answer = self
            .ask(
                "/v3/kv/txn",
                json!({ "compare": compare, "success": success }),
            )
            .await;
        // The gateway leaves out a field that is false.
        let done = answer.map(|a| a.get("succeeded").and_then(Value::as_bool) == Some(true));
        // 「[Opus 5.6] Of a transaction etcd said it did not do, nothing holds the leases. One whose」
        // 「[Opus 5.6] answer never came may have been done: its leases are left, and end by themselves.」
        if done == Ok(false) {
            for id in leases.values() {
                if let Err(why) = self.ask("/v3/lease/revoke", json!({ "ID": id })).await {
                    why.pass("a lease nothing is held by was not given back, and ends by itself").tell();
                }
            }
        }
        done
    }

    /// 「[Opus 5.6] A lease of so many seconds: etcd takes out what is put under it once they are over.」
    async fn lease(&self, seconds: u64) -> Result<String> {
        let answer = self
            .ask("/v3/lease/grant", json!({ "TTL": seconds.to_string() }))
            .await?;
        answer
            .get("ID")
            .and_then(Value::as_str)
            .map(str::to_string)
            .ok_or_else(|| broke(format!("etcd gave no lease of {seconds} seconds: {answer}")))
    }

    /// A watch of every key under `prefix`, from now: etcd's answer as it
    /// streams, a message for each change. `fresh` asks for a new token, as a
    /// watch refused for its token ends with no status to say so.
    pub async fn watch(&self, prefix: &str, fresh: bool) -> Result<hyper::body::Incoming> {
        let mut end = prefix.as_bytes().to_vec();
        if let Some(last) = end.last_mut() {
            *last = last.saturating_add(1);
        }
        let body = json!({
            "create_request": { "key": B64.encode(prefix), "range_end": B64.encode(end) }
        });
        let token = self.token(fresh).await?;
        let url = format!("{}/v3/watch", self.at);
        let mut request =
            Request::post(&url).header(hyper::header::CONTENT_TYPE, "application/json");
        if let Some(token) = token {
            request = request.header(hyper::header::AUTHORIZATION, token);
        }
        let request = request
            .body(Full::new(Bytes::from(body.to_string())))
            .map_err(|e| broke(e.to_string()))?;
        let response = self
            .client
            .request(request)
            .await
            .map_err(|e| self.reached.silent(crate::now(), broke(format!("etcd at {} did not answer: {}", self.at, whole(&e)))))?;
        self.reached.answered(crate::now());
        if !response.status().is_success() {
            return Err(broke(format!("etcd at {url} answered {}", response.status())));
        }
        Ok(response.into_body())
    }

    async fn ask(&self, path: &str, body: Value) -> Result<Value> {
        let token = self.token(false).await?;
        match self.post(path, &body, token.as_deref()).await {
            // A token lasts while it is used: one left unused is asked for again.
            Err(why) if token.is_some() && why.title().contains("invalid auth token") => {
                laye_said::theirs::<()>(Err(why));
                let token = self.token(true).await?;
                self.post(path, &body, token.as_deref()).await
            }
            answered => answered,
        }
    }

    async fn post(&self, path: &str, body: &Value, token: Option<&str>) -> Result<Value> {
        let url = format!("{}{path}", self.at);
        let mut request =
            Request::post(&url).header(hyper::header::CONTENT_TYPE, "application/json");
        if let Some(token) = token {
            request = request.header(hyper::header::AUTHORIZATION, token);
        }
        let request = request
            .body(Full::new(Bytes::from(body.to_string())))
            .map_err(|e| broke(e.to_string()))?;
        let response = self
            .client
            .request(request)
            .await
            .map_err(|e| self.reached.silent(crate::now(), broke(format!("etcd at {} did not answer: {}", self.at, whole(&e)))))?;
        self.reached.answered(crate::now());
        let status = response.status();
        let bytes = response
            .into_body()
            .collect()
            .await
            .map_err(|e| broke(format!("etcd's answer at {url} did not arrive: {e}")))?
            .to_bytes();
        if !status.is_success() {
            return Err(broke(format!(
                "etcd at {url} answered {status}: {}",
                String::from_utf8_lossy(&bytes)
            )));
        }
        serde_json::from_slice(&bytes)
            .map_err(|e| broke(format!("etcd's answer at {url} is not JSON: {e}")))
    }
}

/// A revision as the gateway writes it: a string of digits, or left out for 0.
fn read(kv: &Value, prefix: &str) -> Result<(String, Kv)> {
    let decode = |field: &str| {
        kv.get(field)
            .and_then(Value::as_str)
            .map(|v| B64.decode(v))
            .transpose()
            .map_err(|e| broke(format!("etcd's {field} under {prefix} is not base64: {e}")))
            .map(Option::unwrap_or_default)
    };
    let key = String::from_utf8(decode("key")?)
        .map_err(|e| broke(format!("a key under {prefix} is not UTF-8: {e}")))?;
    let value = decode("value")?;
    let mod_revision = revision(kv.get("mod_revision"))?;
    Ok((key, Kv { value, mod_revision }))
}

/// 「[Opus 5.6] One that does not read is no 0: that says nothing is kept there.」
fn revision(field: Option<&Value>) -> Result<i64> {
    match field {
        None => Ok(0),
        Some(Value::String(s)) => s.parse().map_err(|e| broke(format!("etcd's revision {s:?} does not read: {e}"))),
        Some(other) => other.as_i64().ok_or_else(|| broke(format!("etcd's revision {other} does not read"))),
    }
}
