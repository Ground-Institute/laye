//! 「[Opus 5.6] Whose a machine is, asked on the person's phone as an approval of Remote Notification」
//! 「[Opus 5.6] Service (teranos/ios-common proto/rns/v1/rns.proto, ApprovalService).」

// "but why cant i receive a live activity on my phone and in that press yes"
// "so an approval is its own thing, and should be an rns thing, and should require face id"
//
// 「[Opus 5.6] Any key may ask laye to be somebody's (devices.rs). What reaches the phone is only what a key」
// 「[Opus 5.6] that is that person's already puts there, by the user code of the one asking.」

use laye_said::{Result, Words, broke};
use sacred_error::Error;
use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use http_body_util::{BodyExt, Full};
use hyper::{Method, Request, Response, StatusCode};
use laye_said::governance::say;
use laye_said::{devices, jwt, sessions};
use serde::Deserialize;

use crate::origin::Origin;
use crate::{Body, Inner, SIGNED, bring_to_c, code, devices_of, json, now, passkeys, signer_of, user_of};

pub const PATH: &str = "/laye/device/ask";

const ASK: &str = "/rns.v1.ApprovalService/Ask";
/// 「[Opus 5.6] RNS holds an ask for 20 seconds at most.」
const HELD: Duration = Duration::from_secs(25);
const BETWEEN: Duration = Duration::from_secs(1);
/// 「[Opus 5.6] The phone's question ends this long before the sign-in does: a yes pressed last is still kept.」
const KEPT_WITHIN: u64 = 45;
const LASTS: u64 = 60;

#[derive(Clone, Debug, Deserialize)]
pub struct RnsAt {
    pub origin: String,
    /// 「[Opus 5.6] The phone, by its name there, of who administers this laye.」
    pub phone: String,
}

pub struct Rns {
    pub(crate) at: Origin,
    pub(crate) phone: String,
}

/// 「[Opus 5.6] Why an ask has no answer: Again is worth asking once more, Refused is not.」
enum Not {
    Again(Error),
    Refused(Error),
}

struct Asking {
    approval: String,
    word: String,
    question: String,
    ends: u64,
}

impl Rns {
    pub fn new(at: RnsAt) -> Result<Self> {
        if at.phone.is_empty() {
            return Err(broke("[rns] phone names no phone"));
        }
        Ok(Self {
            at: Origin::new(&at.origin)?,
            phone: at.phone,
        })
    }

    /// 「[Opus 5.6] Whether the person approved, asked until they answered or its time is over: None is nobody answered.」
    async fn approved(&self, inner: &Inner, asking: &Asking) -> Result<Option<bool>> {
        let mut last: Option<Error> = None;
        while now() < asking.ends {
            match self.ask(inner, asking).await {
                Ok(Some(yes)) => return Ok(Some(yes)),
                Ok(None) => last = None,
                Err(Not::Again(why)) => {
                    // 「[Opus 5.6] The same said at each ask is one Error, and not one for each second.」
                    last = Some(match last {
                        Some(was) if was.title() == why.title() => {
                            why.repeats(was.id());
                            was
                        }
                        _ => {
                            let why = why.pass(format!("{} is asked again", asking.approval));
                            why.tell();
                            why
                        }
                    });
                }
                Err(Not::Refused(why)) => return Err(why),
            }
            tokio::time::sleep(BETWEEN).await;
        }
        last.map_or(Ok(None), Err)
    }

    async fn ask(&self, inner: &Inner, asking: &Asking) -> core::result::Result<Option<bool>, Not> {
        let t = now();
        let signed = jwt::sign(
            &inner.key,
            &jwt::Claims {
                iss: inner.did.clone(),
                sub: inner.did.clone(),
                aud: vec![self.at.origin().to_string()],
                exp: t + LASTS,
                iat: t,
                jti: jwt::fresh_jti(),
                ..Default::default()
            },
        )
        .map_err(|e| Not::Refused(broke(format!("the ask of the phone was not signed: {e}"))))?;
        let ends = chrono::DateTime::from_timestamp(asking.ends.cast_signed(), 0)
            .ok_or_else(|| Not::Refused(broke(format!("{} is no time", asking.ends))))?;
        let req = Request::post(ASK)
            .header(hyper::header::HOST, self.at.host())
            .header(hyper::header::AUTHORIZATION, format!("{SIGNED}{signed}"))
            .header(hyper::header::CONTENT_TYPE, "application/json")
            .header("connect-protocol-version", "1")
            .body(Full::new(Bytes::from(
                serde_json::json!({
                    "approval": asking.approval, "phone": self.phone,
                    "word": asking.word, "question": asking.question,
                    "ends": ends.to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
                })
                .to_string(),
            )))
            .map_err(|e| Not::Refused(broke(format!("the ask was not made: {e}"))))?;
        let heard = tokio::time::timeout(HELD, async {
            let resp = self.at.ask(req).await?;
            let status = resp.status();
            let body = resp
                .into_body()
                .collect()
                .await
                .map_err(|e| broke(format!("RNS's answer did not arrive: {e}")))?;
            Ok::<_, Error>((status, body.to_bytes()))
        })
        .await;
        let (status, body) = match heard {
            Ok(Ok(heard)) => heard,
            Ok(Err(why)) => return Err(Not::Again(why)),
            Err(elapsed) => return Err(Not::Again(self.at.reached.silent(crate::now(), broke(format!("RNS did not answer: {elapsed}"))))),
        };
        answered(status, &body)
    }
}

/// 「[Opus 5.6] RNS's answer, as Connect says it in JSON: the response where it is 200, else its code and message.」
fn answered(status: StatusCode, body: &[u8]) -> core::result::Result<Option<bool>, Not> {
    #[derive(Deserialize)]
    struct Answer {
        #[serde(default)]
        answer: String,
    }
    #[derive(Deserialize)]
    struct Refusal {
        code: String,
        #[serde(default)]
        message: String,
    }
    let whole = String::from_utf8_lossy(body);
    if status == StatusCode::OK {
        let said: Answer = serde_json::from_slice(body)
            .map_err(|e| Not::Refused(broke(format!("RNS answered {whole:?}, which does not read: {e}"))))?;
        return match said.answer.as_str() {
            "APPROVAL_APPROVED" => Ok(Some(true)),
            "APPROVAL_DENIED" => Ok(Some(false)),
            "" | "APPROVAL_UNSPECIFIED" => Ok(None),
            other => Err(Not::Refused(broke(format!("RNS answered {other:?}, which is no answer laye knows")))),
        };
    }
    let why = format!("RNS answered {status}: {whole}");
    match serde_json::from_slice::<Refusal>(body) {
        Ok(refusal) if refusal.code == "unavailable" => Err(Not::Again(broke(refusal.message))),
        Ok(_) => Err(Not::Refused(broke(why))),
        Err(e) if status.is_server_error() => Err(Not::Again(broke(format!("{why} ({e})")))),
        Err(e) => Err(Not::Refused(broke(format!("{why} ({e})")))),
    }
}

/// 「[Opus 5.6] Who administers this laye, whose phone it is: their one id, and a route of theirs.」
struct Person {
    id: String,
    route: String,
}

/// 「[Opus 5.6] What is not done, as OAuth says it, under the id it is found by where laye broke.」
fn says(status: u16, error: &str, why: Error) -> serde_json::Value {
    let said = Words::of(status, why);
    let mut answer = serde_json::json!({ "error": error, "error_description": said.says });
    if let (Some(id), Some(answer)) = (said.id, answer.as_object_mut()) {
        answer.insert("error_id".into(), id.into());
    }
    answer
}

fn no(status: u16, error: &str, why: Error) -> Response<Body> {
    json(code(status), says(status, error, why).to_string())
}

/// 「[Opus 5.6] Whether signer is a key of person's: one laye's settings name, or one they said yes to.」
async fn is_theirs(
    inner: &Inner,
    keys: &passkeys::Passkeys,
    signer: &str,
    person: &Person,
) -> Result<bool> {
    if inner
        .names
        .as_ref()
        .is_some_and(|names| names.admitters.iter().any(|a| a == signer))
    {
        return Ok(true);
    }
    Ok(devices::whose(&keys.etcd, signer)
        .await?
        .is_some_and(|yes| yes.person == person.id || yes.person == person.route))
}

/// 「[Opus 5.6] POST /laye/device/ask, signed, with the user code of the key asking: held until the person」
/// 「[Opus 5.6] answered on their phone. None is another request.」
pub(crate) async fn asked(
    inner: &Arc<Inner>,
    parts: &hyper::http::request::Parts,
    body: &Bytes,
) -> Option<Response<Body>> {
    if parts.method != Method::POST || parts.uri.path() != PATH {
        return None;
    }
    let (Some(_), Some(keys)) = (&inner.rns, &inner.passkeys) else {
        return Some(no(503, "temporarily_unavailable", broke(say("this-laye-reaches-no-phone", &[]))));
    };
    let signer = match signer_of(inner, parts) {
        Ok(Some(signer)) => signer,
        Ok(None) => return Some(no(401, "invalid_client", broke(say("a-question-on-the-phone-is-signed", &[])))),
        Err(why) => return Some(no(401, "invalid_client", why)),
    };
    let Some(route) = inner.roots.all().into_iter().next() else {
        return Some(no(503, "temporarily_unavailable", broke(say("nobody-administers-this-laye", &[]))));
    };
    let person = Person {
        id: user_of(&keys.etcd, &route)
            .await
            .unwrap_or_else(|| route.clone()),
        route,
    };
    match is_theirs(inner, keys, &signer, &person).await {
        Ok(true) => {}
        Ok(false) => {
            return Some(no(
                403,
                "unauthorized_client",
                broke(say("is-not-a-key-that-asks-the-phone", &[("signer", &signer)])),
            ));
        }
        Err(why) => return Some(no(503, "server_error", why)),
    }
    let form = crate::issuer::form(&String::from_utf8_lossy(body));
    let user_code = form.get("user_code").map_or("", |v| v.trim());
    let asks = match devices_of(inner, keys).asks(user_code, now()).await {
        Ok(asks) => asks,
        Err((status, body)) => return Some(json(code(status), body.to_string())),
    };
    let asking = Asking {
        approval: format!("machine/{}", asks.user_code),
        word: say("machine-word", &[]),
        question: say("machine", &[("label", &asks.label)]),
        ends: asks.until.saturating_sub(KEPT_WITHIN),
    };
    // 「[Opus 5.6] The press is kept whether or not whoever asked still holds on. A laye that stopped in between」
    // 「[Opus 5.6] is asked the same again, and RNS answers it with the press it has.」
    let held = inner.clone();
    let told = tokio::spawn(async move { settled(&held, &person, &asks.user_code, &asking).await });
    Some(match told.await {
        Ok((status, body)) => json(code(status), body.to_string()),
        Err(e) => no(500, "server_error", broke(format!("the answer on the phone was not waited for: {e}"))),
    })
}

/// 「[Opus 5.6] The person's answer, kept: the key is theirs, or it is denied.」
async fn settled(
    inner: &Inner,
    person: &Person,
    user_code: &str,
    asking: &Asking,
) -> devices::Answer {
    let failed = |status: u16, error: &str, why: Error| (status, says(status, error, why.pass(asking.approval.as_str())));
    let (Some(rns), Some(keys)) = (&inner.rns, &inner.passkeys) else {
        return failed(503, "temporarily_unavailable", broke(say("this-laye-reaches-no-phone", &[])));
    };
    let devices = devices_of(inner, keys);
    match rns.approved(inner, asking).await {
        Ok(Some(true)) => {
            let said = devices
                .approve(user_code, &person.id, &person.route, sessions::ROOT, now())
                .await;
            if said.0 == 200 {
                bring_to_c(inner, &[devices::KEYS]).await;
            }
            said
        }
        Ok(Some(false)) => devices.deny(user_code, now()).await,
        Ok(None) => failed(400, "expired_token", broke(say("nobody-answered-on-the-phone", &[]))),
        Err(why) => {
            let says = say("the-phone-was-not-asked", &[("error", why.title())]);
            failed(502, "server_error", why.pass(says))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_rns_answers_is_read_as_the_contract_says_it() {
        assert!(matches!(
            answered(StatusCode::OK, br#"{"answer":"APPROVAL_APPROVED","at":"2026-12-26T16:00:00Z"}"#),
            Ok(Some(true))
        ));
        assert!(matches!(
            answered(StatusCode::OK, br#"{"answer":"APPROVAL_DENIED"}"#),
            Ok(Some(false))
        ));
        assert!(matches!(answered(StatusCode::OK, b"{}"), Ok(None)));
        assert!(matches!(
            answered(StatusCode::OK, br#"{"answer":"APPROVAL_LATER"}"#),
            Err(Not::Refused(_))
        ));
        assert!(matches!(
            answered(
                StatusCode::SERVICE_UNAVAILABLE,
                br#"{"code":"unavailable","message":"the phone has not said it has it"}"#
            ),
            Err(Not::Again(_))
        ));
        assert!(matches!(
            answered(
                StatusCode::BAD_REQUEST,
                br#"{"code":"failed_precondition","message":"the phone has registered no face"}"#
            ),
            Err(Not::Refused(_))
        ));
        assert!(matches!(
            answered(StatusCode::BAD_GATEWAY, b"Internal Server Error"),
            Err(Not::Again(_))
        ));
    }
}
