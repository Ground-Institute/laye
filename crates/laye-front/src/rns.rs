// "check the proto that's being created for rns"
// "utlimately it needs to be remote notification service"
// "i am saying it sthe agent name"
// "you think you can make a start on the laye side? start and end  ?"

//! 「[Opus 5.6] What a session asks its person, on their phone through Remote Notification Service, by its」
//! 「[Opus 5.6] contract (proto/rns/v1/rns.proto, as teranos/ios-common has it).」

use std::sync::Arc;
use std::time::Duration;

use base64::Engine;
use bytes::Bytes;
use http_body_util::{BodyExt, Full};
use hyper::{Request, StatusCode};
use laye_said::governance::say;
use prost::Message;
use sacred_error::Error;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::asks_the_phone::Rns;
use crate::etcd::{Etcd, Kv, Op, Stays};
use crate::{Inner, collected, island, made, now, signed_for};

#[allow(clippy::all, clippy::pedantic)]
pub mod v1 {
    include!(concat!(env!("OUT_DIR"), "/rns.v1.rs"));
}

const ACTIVITY_SERVICE: &str = "/rns.v1.ActivityService/";

// "for the activity cli specifically the default is 25 minutes."
// "if it expires, its gone, and you would need to do activity start again"
const LASTS: u64 = 25 * 60;

const CATALOG: &str = "https://github.com/teranos/elements/blob/main/catalog/v1/catalog.json";

/// 「[Opus 5.6] The service holds a feed for 20 seconds at most.」
const HELD: Duration = Duration::from_secs(25);

/// 「[Opus 5.6] What the service would not do yet is asked again after this.」
const AGAIN_AFTER: Duration = Duration::from_secs(15);

/// 「[Opus 5.6] Fewer than 8 characters: the contract's REASON_MAX8CHAR.」
const WORD_AT_MOST: usize = 7;

/// 「[Opus 5.6] The question goes to Apple twice in one push, of 4096 bytes at most.」
const QUESTION_AT_MOST: usize = 300;

pub const ON_THE_PHONE: &str = "/island/rns/";

/// 「[Opus 5.6] A question's activity, kept until it is answered or its time is over, under the laye that asked it:」
/// 「[Opus 5.6] an activity belongs to the caller that started it.」
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct OnThePhone {
    session: String,
    agent: String,
    ends: u64,
    /// 「[Opus 5.6] The service's name of the start. Empty until it is started.」
    start: String,
    question: String,
    /// 「[Opus 5.6] The refusal reported last, so the same one is reported once. Empty is none was.」
    refused: String,
}

/// 「[Opus 5.6] A question is put on its person's phone: started beside this, by keeps_the_phone.」
pub(crate) async fn asks(inner: &Inner, etcd: &Etcd, session: &str, id: &str, agent: &str) {
    if inner.rns.is_none() {
        return;
    }
    let row = OnThePhone {
        session: session.into(),
        agent: agent.into(),
        ends: now() + LASTS,
        start: String::new(),
        question: String::new(),
        refused: String::new(),
    };
    let key = format!("{}{id}", under(inner));
    if let Err(why) = write(etcd, &key, 0, &row).await {
        sacred_error::report::shown(&made(
            503,
            format!("{agent}'s question was not put on the phone"),
            format!("{key}: {why}"),
        ));
    }
}

fn under(inner: &Inner) -> String {
    format!("{ON_THE_PHONE}{}/", inner.did)
}

/// 「[Opus 5.6] Nobody who asks or answers waits for the service: the phone is brought up to date beside them,」
/// 「[Opus 5.6] when a question was asked or answered, and once as laye starts.」
pub(crate) async fn keeps_the_phone(inner: Arc<Inner>) {
    let (Some(rns), Some(keys)) = (&inner.rns, &inner.passkeys) else {
        return;
    };
    loop {
        let changed = inner.asks_changed.notified();
        if all_brought_up_to_date(&inner, rns, &keys.etcd).await {
            changed.await;
        } else {
            drop(tokio::time::timeout(AGAIN_AFTER, changed).await);
        }
    }
}

async fn all_brought_up_to_date(inner: &Inner, rns: &Rns, etcd: &Etcd) -> bool {
    let rows = match etcd.under(&under(inner)).await {
        Ok(rows) => rows,
        Err(why) => {
            sacred_error::report::shown(&made(
                503,
                "the questions on the phone were not read".into(),
                format!("{}: {why}", under(inner)),
            ));
            return false;
        }
    };
    let mut each = Vec::new();
    for (key, kv) in &rows {
        each.push(brought_up_to_date(inner, rns, etcd, key, kv));
    }
    futures::future::join_all(each).await.into_iter().all(|done| done)
}

/// 「[Opus 5.6] False is that it is worth another try.」
async fn brought_up_to_date(inner: &Inner, rns: &Rns, etcd: &Etcd, key: &str, kv: &Kv) -> bool {
    let id = key.rsplit('/').next().unwrap_or(key);
    let mut row: OnThePhone = match serde_json::from_slice(&kv.value) {
        Ok(row) => row,
        Err(e) => {
            sacred_error::report::shown(&made(
                500,
                "a question on the phone was not read".into(),
                format!("{key}: {e}"),
            ));
            return true;
        }
    };
    if row.ends <= now() {
        return true;
    }
    let held = collected::Collections {
        kept: etcd,
        laye: &inner.did,
    };
    let asks = match held.asking(&row.session, id).await {
        Ok(collection) => collection.as_ref().and_then(|c| waiting(c, id)),
        Err(why) => {
            sacred_error::report::shown(&made(
                503,
                format!("{}'s question on the phone was not brought up to date", row.agent),
                format!("{id}: {why}"),
            ));
            return false;
        }
    };
    let started = !row.start.is_empty();
    let did = match &asks {
        None if !started => Ok(()),
        None => rns.end(inner, &row).await,
        Some(question) if !started => rns.start(inner, &row, question).await.map(|start| {
            row.start = start;
            row.question.clone_from(question);
        }),
        Some(question) if *question != row.question => {
            rns.feed(inner, &row, question).await.map(|()| {
                row.question.clone_from(question);
            })
        }
        Some(_) => return true,
    };
    let done = !matches!(&did, Err(refused) if again(refused));
    let stays = match &did {
        Ok(()) => {
            eprintln!(
                "laye-front: {}'s question {id} on the phone: {}",
                row.agent,
                match (&asks, started) {
                    (None, false) => "answered before it was started".to_string(),
                    (None, true) => format!("ended, {}", row.start),
                    (Some(_), false) => format!("started, {}", row.start),
                    (Some(_), true) => format!("the next one was fed, {}", row.start),
                }
            );
            row.refused.clear();
            asks.is_some()
        }
        Err(refused) => {
            let why = reason(refused);
            if why != row.refused {
                sacred_error::report::shown(refused);
            }
            why.clone_into(&mut row.refused);
            // 「[Opus 5.6] A question the service will not show is not fed again, and the activity is still to be ended.」
            if let (Some(question), true, true) = (&asks, started, done) {
                row.question.clone_from(question);
                true
            } else {
                !done
            }
        }
    };
    let kept = if stays {
        write(etcd, key, kv.mod_revision, &row).await
    } else {
        etcd.txn(&[(key, kv.mod_revision)], vec![Op::Delete(key.into())])
            .await
            .and_then(unchanged)
    };
    if let Err(why) = kept {
        sacred_error::report::shown(&made(
            503,
            format!("what the phone shows of {}'s question was not kept", row.agent),
            format!("{key}: {why}"),
        ));
    }
    done
}

async fn write(etcd: &Etcd, key: &str, revision: i64, row: &OnThePhone) -> Result<(), String> {
    let value = serde_json::to_vec(row).map_err(|e| e.to_string())?;
    let stays = Stays::until(row.ends, now());
    etcd.txn(&[(key, revision)], vec![Op::Put(key.into(), value, stays)])
        .await
        .and_then(unchanged)
}

fn unchanged(kept: bool) -> Result<(), String> {
    if kept {
        Ok(())
    } else {
        Err("it changed meanwhile".into())
    }
}

/// 「[Opus 5.6] The question id asks now, as it goes on the phone. None is every one of them has its answer.」
fn waiting(collection: &collected::Collected, id: &str) -> Option<String> {
    collection
        .waiting
        .iter()
        .find(|said| said.id == id)?
        .asked
        .as_ref()?
        .question()
        .map(|q| island::line(&q.question, QUESTION_AT_MOST))
}

impl Rns {
    async fn start(&self, inner: &Inner, row: &OnThePhone, question: &str) -> Result<String, Error> {
        let asked = starting(&self.phone, row, question);
        let said: v1::StartResponse = self
            .call(inner, "Start", &asked, &format!("{}'s question was not put on the phone", row.agent))
            .await?;
        Ok(said.start)
    }

    async fn feed(&self, inner: &Inner, row: &OnThePhone, question: &str) -> Result<(), Error> {
        let asked = feeding(row, question);
        let _: v1::FeedResponse = self
            .call(inner, "Feed", &asked, &format!("{}'s next question was not put on the phone", row.agent))
            .await?;
        Ok(())
    }

    async fn end(&self, inner: &Inner, row: &OnThePhone) -> Result<(), Error> {
        let asked = ending(row, now());
        let _: v1::EndResponse = self
            .call(inner, "End", &asked, &format!("{}'s question was not taken off the phone", row.agent))
            .await?;
        Ok(())
    }

    async fn call<A: Message + Default>(
        &self,
        inner: &Inner,
        method: &str,
        asked: &impl Message,
        title: &str,
    ) -> Result<A, Error> {
        let surface = format!("{}{ACTIVITY_SERVICE}{method}", self.at.origin());
        let not = |why: String| made(502, title.to_string(), format!("{surface}: {why}"));
        let signed = signed_for(inner, self.at.origin())
            .map_err(|why| not(format!("laye's signature was not made: {why}")))?;
        let req = Request::post(format!("{ACTIVITY_SERVICE}{method}"))
            .header(hyper::header::HOST, self.at.host())
            .header(hyper::header::CONTENT_TYPE, "application/proto")
            .header("connect-protocol-version", "1")
            .header(hyper::header::AUTHORIZATION, signed)
            .body(Full::new(Bytes::from(asked.encode_to_vec())))
            .map_err(|e| not(e.to_string()))?;
        let (status, body) = tokio::time::timeout(HELD, async {
            let resp = self.at.ask(req).await?;
            let status = resp.status();
            let body = resp.into_body().collect().await.map_err(|e| e.to_string())?;
            Ok::<_, String>((status, body.to_bytes()))
        })
        .await
        .map_err(|e| e.to_string())
        .and_then(|heard| heard)
        .map_err(not)?;
        if status == StatusCode::OK {
            return A::decode(body.as_ref())
                .map_err(|e| not(format!("answered 200 with no {method}Response: {e}")));
        }
        Err(refused(&surface, &body).pass(format!("{title}: {surface} answered {status}")))
    }
}

// "when a start happens, perhaps you can give it one single word, less than 8 characters,"
/// 「[Opus 5.6] The agent's name as that word: its first word, as far as it fits.」
fn word(agent: &str) -> String {
    agent
        .split_whitespace()
        .next()
        .unwrap_or_default()
        .chars()
        .take(WORD_AT_MOST)
        .collect()
}

fn starting(phone: &str, row: &OnThePhone, question: &str) -> v1::StartRequest {
    v1::StartRequest {
        activity: row.agent.clone(),
        phone: phone.into(),
        word: word(&row.agent),
        title: row.agent.clone(),
        body: say("asks-you-something", &[]),
        a2ui: vec![structed(&surface(&row.agent, question, row.ends))],
        // "When the time expires, it's gone"
        ends: Some(prost_types::Timestamp {
            seconds: i64::try_from(row.ends).unwrap_or(i64::MAX),
            nanos: 0,
        }),
    }
}

fn feeding(row: &OnThePhone, question: &str) -> v1::FeedRequest {
    v1::FeedRequest {
        activity: row.agent.clone(),
        name: question.into(),
        a2ui: vec![structed(&surface(&row.agent, question, row.ends))],
    }
}

fn ending(row: &OnThePhone, now: u64) -> v1::EndRequest {
    v1::EndRequest {
        activity: row.agent.clone(),
        a2ui: vec![structed(&surface(&row.agent, &row.agent, now))],
        unanswered: String::new(),
        start: row.start.clone(),
    }
}

/// 「[Opus 5.6] As the activity CLI says one (teranos/ios-common activity/source/activity.d, surface).」
fn surface(agent: &str, says: &str, due: u64) -> Value {
    let waits = format!("activity/{agent}");
    json!({
        "version": "1.0",
        "createSurface": {
            "surfaceId": waits,
            "catalogId": CATALOG,
            "components": [
                { "id": "root", "component": "Pill", "child": "waits", "title": { "@path": "/title" } },
                {
                    "id": "waits",
                    "component": "Approval",
                    "checks": [],
                    "value": { "@path": "/stands" },
                    "says": "",
                    "options": [],
                    "title": says,
                    "action": {
                        "event": {
                            "name": "decided",
                            "context": { "stands": { "@path": "/stands" }, "waits": waits },
                        },
                    },
                },
            ],
            "dataModel": { "title": says },
            "metadata": { "due": due },
        },
    })
}

/// 「[Opus 5.5] A JSON object as google.protobuf.Struct; anything else is an empty one.」
fn structed(v: &Value) -> prost_types::Struct {
    prost_types::Struct {
        fields: v
            .as_object()
            .map(|o| o.iter().map(|(k, v)| (k.clone(), valued(v))).collect())
            .unwrap_or_default(),
    }
}

fn valued(v: &Value) -> prost_types::Value {
    use prost_types::value::Kind;
    prost_types::Value {
        kind: Some(match v {
            Value::Null => Kind::NullValue(0),
            Value::Bool(b) => Kind::BoolValue(*b),
            Value::Number(n) => Kind::NumberValue(n.as_f64().unwrap_or_default()),
            Value::String(s) => Kind::StringValue(s.clone()),
            Value::Array(a) => Kind::ListValue(prost_types::ListValue {
                values: a.iter().map(valued).collect(),
            }),
            Value::Object(_) => Kind::StructValue(structed(v)),
        }),
    }
}

fn json_of(v: &prost_types::Value) -> Value {
    use prost_types::value::Kind;
    match &v.kind {
        None | Some(Kind::NullValue(_)) => Value::Null,
        Some(Kind::BoolValue(b)) => Value::Bool(*b),
        Some(Kind::NumberValue(n)) => {
            serde_json::Number::from_f64(*n).map_or(Value::Null, Value::Number)
        }
        Some(Kind::StringValue(s)) => Value::String(s.clone()),
        Some(Kind::ListValue(l)) => Value::Array(l.values.iter().map(json_of).collect()),
        Some(Kind::StructValue(s)) => Value::Object(
            s.fields
                .iter()
                .map(|(k, v)| (k.clone(), json_of(v)))
                .collect(),
        ),
    }
}

/// 「[Opus 5.5] google.rpc.ErrorInfo, which the contract's refusals carry beside the Error (rns.proto): only」
/// 「[Opus 5.5] its reason and domain are read.」
#[derive(Clone, PartialEq, Message)]
struct ErrorInfo {
    #[prost(string, tag = "1")]
    reason: String,
    #[prost(string, tag = "2")]
    domain: String,
}

/// 「[Opus 5.5] Connect's error, as it comes over HTTP: its details each a message in base64.」
#[derive(Deserialize)]
struct ConnectError {
    #[serde(default)]
    message: String,
    #[serde(default)]
    details: Vec<ConnectDetail>,
}

#[derive(Deserialize)]
struct ConnectDetail {
    #[serde(rename = "type", default)]
    kind: String,
    #[serde(default)]
    value: String,
}

// "The ERROR is never collapsed, dropped, swallowed, truncated or suppressed;"
/// 「[Opus 5.5] The Error the service refused with, as it made it: Connect's error said as A2A's, which is」
/// 「[Opus 5.5] how sacred-error writes an Error into a google.protobuf.Struct. An answer that is not」
/// 「[Opus 5.5] Connect's error is kept whole, in laye's Error of it.」
pub fn refused(surface: &str, body: &[u8]) -> Error {
    let Ok(said) = serde_json::from_slice::<ConnectError>(body) else {
        return crate::HERE.receive_bytes(surface, body);
    };
    let unpadded = base64::engine::GeneralPurpose::new(
        &base64::alphabet::STANDARD,
        base64::engine::GeneralPurposeConfig::new()
            .with_decode_padding_mode(base64::engine::DecodePaddingMode::Indifferent),
    );
    let details: Vec<Value> = said
        .details
        .iter()
        .map(|d| {
            let bytes = unpadded.decode(&d.value).unwrap_or_default();
            match d.kind.as_str() {
                "google.protobuf.Struct" => match prost_types::Struct::decode(bytes.as_slice()) {
                    Ok(whole) => {
                        let mut carried = serde_json::Map::new();
                        carried.insert("@type".into(), sacred_error::A2A_STRUCT.into());
                        for (k, v) in &whole.fields {
                            carried.insert(k.clone(), json_of(v));
                        }
                        Value::Object(carried)
                    }
                    Err(_) => json!({ "@type": sacred_error::A2A_STRUCT, "value": d.value }),
                },
                "google.rpc.ErrorInfo" => match ErrorInfo::decode(bytes.as_slice()) {
                    Ok(info) => json!({
                        "@type": sacred_error::A2A_ERROR_INFO,
                        "reason": info.reason,
                        "domain": info.domain,
                    }),
                    Err(_) => json!({ "@type": sacred_error::A2A_ERROR_INFO, "value": d.value }),
                },
                other => {
                    json!({ "@type": format!("type.googleapis.com/{other}"), "value": d.value })
                }
            }
        })
        .collect();
    let a2a = json!({ "message": said.message, "details": details });
    crate::HERE.receive_a2a(surface, &a2a.to_string())
}

fn reason(refused: &Error) -> &str {
    refused.code().map_or("REFUSED_WITHOUT_ONE", |code| code.reason.as_str())
}

/// 「[Opus 5.6] Nothing was done, and later it may be: the service says so, the agent's last one still goes, the」
/// 「[Opus 5.6] phone is full, or the service was not reached.」
fn again(refused: &Error) -> bool {
    match refused.code() {
        Some(code) if code.domain == "remote-notification-service" => matches!(
            code.reason.as_str(),
            "REASON_AGAIN" | "REASON_NAME_TAKEN" | "REASON_TOO_MANY"
        ),
        _ => true,
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::let_underscore_must_use
)]
mod tests {
    use super::*;

    /// 「[Opus 5.5] What the service answered an unsigned Start with, 2026-12-20 22:03:33 UTC, as it came.」
    const REFUSED: &str = r#"{"code":"unauthenticated","message":"the call was not let in","details":[{"type":"google.rpc.ErrorInfo","value":"Cg5SRUFTT05fVU5LTk9XThIbcmVtb3RlLW5vdGlmaWNhdGlvbi1zZXJ2aWNl","debug":{"reason":"REASON_UNKNOWN","domain":"remote-notification-service"}},{"type":"google.protobuf.Struct","value":"CvgDCgtzYWNyZWRFcnJvchLoAyrlAwpPCgRjb2RlEkcqRQonCgZkb21haW4SHRobcmVtb3RlLW5vdGlmaWNhdGlvbi1zZXJ2aWNlChoKBnJlYXNvbhIQGg5SRUFTT05fVU5LTk9XTgozCgJpZBItGityZW1vdGUtbm90aWZpY2F0aW9uLXNlcnZpY2UtMTc5NzgwNDIxMzA1NC0yChwKCHNldmVyaXR5EhAaDlNFVkVSSVRZX0VSUk9SCioKB3N1cmZhY2USHxodL3Jucy52MS5BY3Rpdml0eVNlcnZpY2UvU3RhcnQKIgoFdGl0bGUSGRoXdGhlIGNhbGwgd2FzIG5vdCBsZXQgaW4KJgoCYXQSIBoeMjAyNi0xMi0yMFQyMjowMzozMy4wNTQxNjY5MjhaCsYBCgVjaGFpbhK8ATK5AQq2ASqzAQonCgZzb3VyY2USHRobcmVtb3RlLW5vdGlmaWNhdGlvbi1zZXJ2aWNlCi0KCGxvY2F0aW9uEiEaH21haW4uKCpzZXJ2aWNlKS5zaWduZWQuZnVuYzE6ODEKWQoHbWVzc2FnZRJOGkxhIGNhbGxlciBpcyBrbm93biBieSB0aGUgc2lnbmF0dXJlIGRxIHB1dHMgb24gaXRzIHJlcXVlc3QsIGFuZCB0aGlzIGhhcyBub25l","debug":{"sacredError":{"at":"2026-12-20T22:03:33.054166928Z","chain":[{"location":"main.(*service).signed.func1:81","message":"a caller is known by the signature dq puts on its request, and this has none","source":"remote-notification-service"}],"code":{"domain":"remote-notification-service","reason":"REASON_UNKNOWN"},"id":"remote-notification-service-1797804213054-2","severity":"SEVERITY_ERROR","surface":"/rns.v1.ActivityService/Start","title":"the call was not let in"}}}]}"#;

    fn asked_by(agent: &str) -> OnThePhone {
        OnThePhone {
            session: "did:key:z6MkSession".into(),
            agent: agent.into(),
            ends: 1_797_805_500,
            start: "did:key:z6MkLaye/Cumulus#0123456789abcdef".into(),
            question: "Ship it?".into(),
            refused: String::new(),
        }
    }

    fn created(a2ui: &[prost_types::Struct]) -> Value {
        let whole = json_of(&prost_types::Value {
            kind: Some(prost_types::value::Kind::StructValue(a2ui[0].clone())),
        });
        whole["createSurface"].clone()
    }

    // "i am saying it sthe agent name"
    #[test]
    fn a_start_is_named_for_the_agent_and_displays_the_question() {
        let asked = starting("iphone", &asked_by("Cumulus"), "Ship it?");
        assert_eq!(
            (asked.activity.as_str(), asked.word.as_str(), asked.title.as_str(), asked.phone.as_str()),
            ("Cumulus", "Cumulus", "Cumulus", "iphone")
        );
        assert_eq!(asked.ends.unwrap().seconds, 1_797_805_500);
        let shows = created(&asked.a2ui);
        assert_eq!(shows["surfaceId"], "activity/Cumulus");
        assert_eq!(shows["dataModel"]["title"], "Ship it?");
        assert_eq!(shows["components"][1]["title"], "Ship it?");
        assert_eq!(shows["components"][1]["options"], json!([]));
        assert_eq!(shows["metadata"]["due"], 1_797_805_500f64);
    }

    #[test]
    fn the_lock_screen_s_alert_does_not_say_the_question() {
        let asked = starting("iphone", &asked_by("Cumulus"), "Ship it?");
        assert_eq!(asked.body, "asks you something");
    }

    #[test]
    fn every_agent_s_name_makes_a_word_the_service_takes() {
        for (agent, says) in [
            ("Sandal", "Sandal"),
            ("Opportunist", "Opportu"),
            ("Network Efficiency Automata", "Network"),
        ] {
            assert_eq!(word(agent), says);
        }
    }

    #[test]
    fn an_end_names_its_start_and_has_no_time_left() {
        let asked = ending(&asked_by("Cumulus"), 1_797_804_600);
        assert_eq!(asked.start, "did:key:z6MkLaye/Cumulus#0123456789abcdef");
        assert_eq!(asked.unanswered, "");
        assert_eq!(created(&asked.a2ui)["metadata"]["due"], 1_797_804_600f64);
    }

    #[test]
    fn the_longest_question_fits_in_one_push() {
        let long = "\u{1F680}".repeat(2000);
        let shows = surface("Cumulus", &island::line(&long, QUESTION_AT_MOST), 1_797_805_500);
        assert!(shows.to_string().len() < 3500, "{}", shows.to_string().len());
    }

    // "The ERROR is never collapsed, dropped, swallowed, truncated or suppressed;"
    #[test]
    fn the_service_s_refusal_arrives_as_it_made_it() {
        let failure = refused("https://rns.example/rns.v1.ActivityService/Start", REFUSED.as_bytes());
        assert_eq!(failure.id(), "remote-notification-service-1797804213054-2");
        assert_eq!(failure.title(), "the call was not let in");
        assert_eq!(failure.context().surface, "/rns.v1.ActivityService/Start");
        assert_eq!(reason(&failure), "REASON_UNKNOWN");
        assert!(serde_json::to_value(&failure).unwrap().to_string().contains(
            "a caller is known by the signature dq puts on its request, and this has none"
        ));
        assert!(!again(&failure));
    }

    #[test]
    fn an_answer_that_is_no_connect_error_is_kept_whole() {
        let failure = refused("https://rns.example", b"<html>Bad Gateway</html>");
        assert_eq!(failure.raw(), Some("<html>Bad Gateway</html>"));
        assert_ne!(reason(&failure), asked_by("Cumulus").refused, "it is reported");
        assert!(again(&failure));
    }
}
