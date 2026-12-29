// "yeah, but the idea is, i have my own laye the C one in Cloudflare and AWS could technically go down and i am fine for laye's A2a"
// "Two agents of the same person: agent A and agent B."
// "The live activity starts on the phone. It says A wants to speak to B, and the message."

//! 「[Opus 5.6] What waits at C on the person of this laye. C keeps what their agents say to each other,」
//! 「[Opus 5.6] and this laye holds their phone: it watches there, as mycelia does, and what is pressed on」
//! 「[Opus 5.6] the phone is done at C.」

use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use http_body_util::{BodyExt, Full};
use hyper::header::{AUTHORIZATION, CONTENT_TYPE, HOST};
use hyper::{Method, Request, StatusCode};
use laye_said::jwt::{self, Claims};
use sacred_error::Error;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::collected::{Act, Collected};
use crate::origin::Origin;
use crate::{Inner, made, now};

const WATCH: &str = "/laye/collected/watch";
const ACT: &str = "/laye/collected/act";

/// 「[Opus 5.6] Where a press was made, as C takes it from this laye (cflaye/src/lib.rs, PRESSED_ON).」
const PRESSED_ON: &str = "x-laye-pressed-on";
pub(crate) const THE_ISLAND: &str = "the island";

/// 「[Opus 5.6] C says it is still there every 25 seconds (cflaye/src/sentry.ts, STILL_THERE).」
const SAYS_NOTHING_FOR: Duration = Duration::from_secs(75);
const WAIT: Duration = Duration::from_secs(10);
const HEARD_WITHIN: Duration = Duration::from_secs(30);
const OPENED_AGAIN: Duration = Duration::from_secs(5);
const OPENED_AGAIN_AT_LAST: Duration = Duration::from_secs(300);

/// 「[Opus 5.6] None until C said it once.」
pub(crate) struct KeptAtC(tokio::sync::watch::Sender<Option<Vec<Collected>>>);

impl Default for KeptAtC {
    fn default() -> Self {
        Self(tokio::sync::watch::Sender::new(None))
    }
}

impl KeptAtC {
    pub(crate) fn all(&self) -> Vec<Collected> {
        self.0.borrow().clone().unwrap_or_default()
    }

    /// 「[Opus 5.6] A laye that starts again waits for C's word: without it, what stands on the phone of what」
    /// 「[Opus 5.6] C keeps was taken off, and alerted a second time.」
    pub(crate) async fn is_heard(&self) {
        let mut said = self.0.subscribe();
        // 「[Opus 5.6] Not said in time, the phone is brought up to date with what this laye keeps.」
        let _ = tokio::time::timeout(HEARD_WITHIN, said.wait_for(Option::is_some)).await;
    }

    /// 「[Opus 5.6] Whether it is not what was said before.」
    fn is(&self, all: Vec<Collected>) -> bool {
        self.0.send_if_modified(|kept| {
            let other = kept.as_ref() != Some(&all);
            *kept = Some(all);
            other
        })
    }

    /// 「[Opus 5.6] What C says is left of one collection stands for it until the watch says all of it.」
    fn is_left(&self, one: &str, left: Option<Collected>) {
        self.0.send_modify(|kept| {
            let all = kept.get_or_insert_default();
            all.retain(|c| c.id != one);
            all.extend(left);
        });
    }
}

#[derive(Deserialize)]
struct Whole {
    collected: Option<Vec<Collected>>,
    #[serde(default)]
    error: Value,
}

/// 「[Opus 5.6] The data of each event that is whole, and what is left of said. A comment has none.」
fn events(said: &mut String) -> Vec<String> {
    let mut whole = Vec::new();
    while let Some((event, rest)) = said.split_once("\n\n") {
        if let Some(data) = event.strip_prefix("data: ") {
            whole.push(data.to_string());
        }
        *said = rest.to_string();
    }
    whole
}

fn whole(data: &str) -> Result<Vec<Collected>, String> {
    let said: Whole = serde_json::from_str(data).map_err(|e| format!("C's watch said what does not read: {e}"))?;
    said.collected.ok_or_else(|| format!("C did not read what waits: {}", said.error))
}

/// 「[Opus 5.6] An act as C reads one (laye-said collected.rs, press).」
fn pressed(did: &str, collection: &str, act: &Act) -> Result<Value, String> {
    let mut press = json!({ "did": did, "collection": collection });
    let more = match act {
        Act::Release { ids, says: None, into: None } => json!({ "act": "release", "ids": ids }),
        Act::Cancel { id: Some(id) } => json!({ "act": "cancel", "id": id }),
        Act::Hold { until } => {
            let until = i64::try_from(*until)
                .ok()
                .and_then(|at| chrono::DateTime::from_timestamp(at, 0))
                .ok_or_else(|| format!("{until} is no time"))?;
            json!({ "act": "hold", "until": until.to_rfc3339() })
        }
        other => return Err(format!("{other:?} is not pressed on a phone")),
    };
    if let (Some(press), Some(more)) = (press.as_object_mut(), more.as_object()) {
        press.extend(more.clone());
    }
    Ok(press)
}

/// 「[Opus 5.6] Asked as the person whose phone it is: root here, in a session this laye signs, which is」
/// 「[Opus 5.6] whose C takes.」
fn request(inner: &Inner, c: &Origin, method: Method, path: &str, body: Bytes) -> Result<Request<Full<Bytes>>, String> {
    let route = inner.roots.all().into_iter().next().ok_or("nobody is root here, and C is asked as them")?;
    let now = now();
    let claims = Claims {
        iss: inner.did.clone(),
        sub: route.clone(),
        aud: vec![laye_said::sessions::SESSION_AUD.into()],
        exp: now + 3600 + 60,
        iat: now,
        jti: jwt::fresh_jti(),
        label: laye_said::sessions::ROOT.into(),
        route,
    };
    let session = jwt::sign(&inner.key, &claims).map_err(|e| e.to_string())?;
    Request::builder()
        .method(method)
        .uri(path)
        .header(HOST, c.host())
        .header(AUTHORIZATION, format!("Bearer {session}"))
        .header(CONTENT_TYPE, "application/json")
        .header(PRESSED_ON, THE_ISLAND)
        .body(Full::new(body))
        .map_err(|e| format!("the request to {} was not made: {e}", c.host()))
}

pub(crate) async fn watches(inner: Arc<Inner>) {
    let (Some(c), Some(_)) = (&inner.c, &inner.rns) else {
        return;
    };
    let mut again = OPENED_AGAIN;
    let mut said = String::new();
    loop {
        let mut heard = false;
        match watched(&inner, c.at(), &mut heard).await {
            Ok(()) => said.clear(),
            Err(why) if why == said => {}
            Err(why) => {
                crate::rns::reported(&made(
                    502,
                    "what waits at C does not reach the phone until its watch is open again".into(),
                    why.clone(),
                ));
                said = why;
            }
        }
        again = if heard { OPENED_AGAIN } else { (again * 2).min(OPENED_AGAIN_AT_LAST) };
        tokio::time::sleep(again).await;
    }
}

/// 「[Opus 5.6] Held until C ends it. What it said last stands while it is opened again: what went」
/// 「[Opus 5.6] meanwhile is refused by C as it is pressed.」
async fn watched(inner: &Inner, c: &Origin, heard: &mut bool) -> Result<(), String> {
    let asked = request(inner, c, Method::GET, WATCH, Bytes::new())?;
    let answered = tokio::time::timeout(WAIT, c.ask(asked))
        .await
        .map_err(|_| format!("{} did not answer in {} s", c.host(), WAIT.as_secs()))??;
    let status = answered.status();
    let mut body = answered.into_body();
    if status != StatusCode::OK {
        let words = body.collect().await.map_err(|e| e.to_string())?.to_bytes();
        return Err(format!("C answered {status}: {}", String::from_utf8_lossy(&words)));
    }
    let (mut bytes, mut said) = (Vec::new(), String::new());
    loop {
        let frame = tokio::time::timeout(SAYS_NOTHING_FOR, body.frame())
            .await
            .map_err(|_| format!("C's watch said nothing for {} s", SAYS_NOTHING_FOR.as_secs()))?;
        let Some(frame) = frame else {
            return Ok(());
        };
        let frame = frame.map_err(|e| format!("C's watch broke: {e}"))?;
        let Some(data) = frame.data_ref() else {
            continue;
        };
        // 「[Opus 5.6] A frame may end within a character: what is not whole yet waits for the next.」
        bytes.extend_from_slice(data);
        let reads = match std::str::from_utf8(&bytes) {
            Ok(all) => all.len(),
            Err(e) => e.valid_up_to(),
        };
        let rest = bytes.split_off(reads);
        said.push_str(&String::from_utf8_lossy(&bytes));
        bytes = rest;
        for data in events(&mut said) {
            let all = whole(&data)?;
            *heard = true;
            if inner.kept_at_c.is(all) {
                inner.collected_changed.send_replace(());
            }
        }
    }
}

/// 「[Opus 5.6] A press on the phone on what C keeps, done at C.」
pub(crate) async fn act(inner: &Inner, did: &str, collection: &str, act: &Act) -> Result<(), Error> {
    let failed = |status: u16, why: String| made(status, "what was pressed on the phone was not done at C".into(), why);
    let Some(c) = &inner.c else {
        return Err(failed(503, "this laye names no C".into()));
    };
    let c = c.at();
    let press = pressed(did, collection, act).map_err(|why| failed(400, why))?;
    let asked = request(inner, c, Method::POST, ACT, press.to_string().into()).map_err(|why| failed(503, why))?;
    let (status, words) = tokio::time::timeout(WAIT, async {
        let answered = c.ask(asked).await?;
        let status = answered.status();
        let words = answered.into_body().collect().await.map_err(|e| e.to_string())?.to_bytes();
        Ok::<_, String>((status, words))
    })
    .await
    .map_err(|_| failed(504, format!("{} did not answer in {} s", c.host(), WAIT.as_secs())))?
    .map_err(|why| failed(502, why))?;
    if status != StatusCode::OK {
        return Err(failed(status.as_u16(), String::from_utf8_lossy(&words).into_owned()));
    }
    let left: Collected = serde_json::from_slice(&words)
        .map_err(|e| failed(502, format!("C's answer does not read: {e}: {}", String::from_utf8_lossy(&words))))?;
    inner.kept_at_c.is_left(collection, (!left.waiting.is_empty()).then_some(left));
    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn a_whole_is_read_as_its_event_ends_and_not_before() {
        let mut said = "data: {\"collected\":[]}\n".to_string();
        assert!(events(&mut said).is_empty());
        said.push_str("\n: still here\n\ndata: {\"coll");
        assert_eq!(events(&mut said), ["{\"collected\":[]}"]);
        assert_eq!(said, "data: {\"coll");
    }

    #[test]
    fn what_c_did_not_read_is_not_nothing_waiting() {
        assert_eq!(whole(r#"{"collected":[]}"#).unwrap(), Vec::new());
        assert!(whole(r#"{"error":"storage refused"}"#).unwrap_err().contains("storage refused"));
    }

    #[test]
    fn what_is_left_of_one_leaves_the_others() {
        let one = |id: &str, to: &str| Collected { id: id.into(), to: to.into(), ..Collected::default() };
        let kept = KeptAtC::default();
        let both = vec![one("c1", "Slate"), one("c2", "Alder")];
        assert!(kept.is(both.clone()));
        assert!(!kept.is(both), "the same list said again has the phone looked at");
        kept.is_left("c1", None);
        assert_eq!(kept.all(), [one("c2", "Alder")]);
        kept.is_left("c2", Some(one("c2", "Weft")));
        assert_eq!(kept.all(), [one("c2", "Weft")]);
    }

    // 「[Opus 5.6] C reads a press with laye-said's own reader: what is sent is what it takes.」
    #[test]
    fn a_press_reads_at_c_as_what_was_pressed() {
        let until = 1_798_480_000;
        for act in [
            Act::Release { ids: vec!["1".into(), "2".into()], says: None, into: None },
            Act::Cancel { id: Some("1".into()) },
            Act::Hold { until },
        ] {
            let sent = pressed("did:key:z6MkSlate", "c1", &act).unwrap().to_string();
            let read = laye_said::collected::press(None, sent.as_bytes()).unwrap();
            assert_eq!(read, ("did:key:z6MkSlate".into(), Some("c1".into()), act));
        }
    }
}
