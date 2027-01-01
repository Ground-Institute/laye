// "yes, because I should be running on my laye, me being myself as my own operator with my own agents."
// "i see, first of all, that should be me, and second of all, LGI also should get one, but it should be it's own namespace"

//! 「[Opus 5.6] A person's own node hands their own laye what was said there to their agents, signed as itself」
//! 「[Opus 5.6] (laye-said node.rs), and is handed back what was let go for an agent the node runs.」

use laye_said::{Op, Result, broke};
use laye_said::collected::{Collections, NEWS, News};
use laye_said::node::{DELIVERED_TO_NODE, Hands};
use laye_said::sessions::Who;
use sacred_error::Error;
use worker::{Env, Fetch, Headers, Method, Request, RequestInit};

use crate::Own;
use crate::kept::{InStorage, Kept};
use crate::said::{self, Answer, Asked, made};
use crate::told::Standings;

/// 「[Opus 5.6] The person's own nodes, each by its did:key and where it answers: `<did:key>=<origin>`, by commas.」
/// 「[Opus 5.6] Unset, no node hands this laye anything.」
const NODES: &str = "NODES";

/// 「[Opus 5.6] How long a node is given to take what was let go.」
const TAKES_AT_MOST: u32 = 10_000;

pub struct Nodes(Vec<(String, String)>);

impl Nodes {
    pub fn of(env: &Env) -> Self {
        Self::read(&crate::var(env, NODES).unwrap_or_default())
    }

    fn read(said: &str) -> Self {
        Self(
            said.split(',')
                .filter_map(|one| one.trim().split_once('='))
                .map(|(did, origin)| (did.trim().to_string(), origin.trim().trim_end_matches('/').to_string()))
                .collect(),
        )
    }

    fn origin(&self, did: &str) -> Option<&str> {
        self.0.iter().find(|(node, _)| node == did).map(|(_, origin)| origin.as_str())
    }
}

/// 「[Opus 5.6] The name in the signature is what says which laye it is for: another's, passed on here, is not taken.」
pub fn own_names(env: &Env) -> Vec<String> {
    let said = |name: &str| crate::var(env, name).unwrap_or_default();
    crate::signed_at(&said(crate::OWN_NAME), &said(crate::ALSO_NAMED))
}

/// 「[Opus 5.6] What a node hands, answered from what this laye keeps.」
pub async fn answer(held: &Collections<'_, Kept<InStorage>>, nodes: &Nodes, signer: &str, operator: &str, hands: Hands<'_>, body: &[u8], now: u64) -> Answer {
    if nodes.origin(signer).is_none() {
        return Answer::failed(403, made(403, "nothing was taken of this node", format!("{signer} is no node this laye collects for")));
    }
    let answered = match hands {
        Hands::Said => laye_said::node::said(held, signer, laye_said::jwt::fresh_jti, body, now).await,
        Hands::Turned => laye_said::node::turned(held, body, now).await,
        Hands::Task => laye_said::node::task(held, body).await,
        Hands::For(act) => return for_a_person(held, operator, act, body, now).await,
    };
    match answered {
        Ok(answer) => Answer::Said(200, answer.to_string()),
        Err((status, why)) => Answer::failed(status, why.pass("what the node handed was not taken")),
    }
}

/// 「[Opus 5.6] The node asks for a person it admitted, by the route they came in by. The operator is ROOT here.」
async fn for_a_person(held: &Collections<'_, Kept<InStorage>>, operator: &str, act: Option<&str>, body: &[u8], now: u64) -> Answer {
    let (route, from) = match laye_said::node::for_whom(body) {
        Ok(asked) => asked,
        Err((status, why)) => return Answer::failed(status, why.pass("whom the node asks for was not read")),
    };
    let not_read = |why: Error| Answer::failed(503, why.pass("who the node asks for was not read"));
    let person = match laye_said::people::human(held.kept, &route).await {
        Ok(person) => person,
        Err(why) => return not_read(why),
    };
    let root = match laye_said::people::same(held.kept, &route, operator).await {
        Ok(root) => root,
        Err(why) => return not_read(why),
    };
    let level = if root { laye_said::sessions::ROOT } else { "" };
    let who = Who { person, route, level: level.into(), until: 0 };
    let asked = match act {
        None => Asked::Collected,
        Some(act) => Asked::Act { named: Some(act), from: &from },
    };
    let why = said::nobody_has(&asked);
    match said::person_answer(held, asked, &who, body, now).await {
        Answer::Said(status, answer) => Answer::Said(status, answer),
        Answer::HandOn | Answer::Own => Answer::failed(404, made(404, "this laye has no answer", why)),
        refused @ Answer::Failed(..) => refused,
    }
}

/// 「[Opus 5.6] What was let go for an agent a node runs, handed to that node. What it did not take stays, and is」
/// 「[Opus 5.6] handed again. Why each one was not, by what it was.」
pub async fn hand_back(kept: &Kept<InStorage>, nodes: &Nodes, standings: &Standings, own: &Own, now: u64) -> Vec<(String, Error)> {
    if nodes.0.is_empty() {
        return Vec::new();
    }
    let all = match laye_said::Store::under(kept, NEWS).await {
        Ok(all) => all,
        Err(why) => return vec![(NEWS.into(), why)],
    };
    let mut not = Vec::new();
    for (key, kv) in all {
        let news: News = match laye_said::kept_as(&key, &kv.value) {
            Ok(news) => news,
            Err(why) => {
                not.push((key, why));
                continue;
            }
        };
        if !news.node {
            continue;
        }
        let Some(origin) = nodes.origin(&news.node_did) else {
            let why = broke(format!("{}: {NODES} says nowhere {} is reached, so what was released for its agent stays", news.to, news.node_did));
            not.push((key, why));
            continue;
        };
        let done = standings.heard(origin, now, delivered(&news, origin, own, now).await).await;
        if let Err(why) = done.and_then(|taken| taken) {
            not.push((key, why.pass(format!("what was let go for {} was not handed to it", news.to))));
            continue;
        }
        if let Err(why) = laye_said::Store::txn(kept, &[], vec![Op::Delete(key.clone())]).await {
            let why = why.pass(format!("{} was handed to {origin} and {key} stays", news.to));
            not.push((key, why));
        }
    }
    not
}

/// 「[Opus 5.6] The outer failure is that the node does not answer, the inner that it does, and did not take it.」
async fn delivered(news: &News, origin: &str, own: &Own, now: u64) -> Result<Result<()>> {
    // 「[Opus 5.6] For the node by its key, and by its name for the laye that stands before it.」
    let signed = laye_said::jwt::sign(
        &own.keypair,
        &laye_said::jwt::Claims {
            iss: own.did.clone(),
            sub: own.did.clone(),
            aud: vec![origin.to_string(), news.node_did.clone()],
            exp: now + 60,
            iat: now,
            jti: laye_said::jwt::fresh_jti(),
            label: "laye".into(),
            ..Default::default()
        },
    )
    .map_err(|e| broke(format!("this laye's signature was not made: {e}")))?;
    let body = serde_json::json!({ "did": news.did, "to": news.to, "from": news.from, "says": news.note, "tasks": news.tasks });
    let not = |e: worker::Error| broke(format!("{origin} did not answer: {e}"));
    let headers = Headers::new();
    headers.set("Content-Type", "application/json").map_err(not)?;
    headers.set("Authorization", &format!("Signed {signed}")).map_err(not)?;
    let mut init = RequestInit::new();
    init.with_method(Method::Post).with_headers(headers).with_body(Some(body.to_string().into()));
    let asked = Request::new_with_init(&format!("{origin}{DELIVERED_TO_NODE}"), &init).map_err(not)?;
    let signal = worker::AbortSignal::from(web_sys::AbortSignal::timeout_with_u32(TAKES_AT_MOST));
    let mut answered = Fetch::Request(asked).send_with_signal(&signal).await.map_err(not)?;
    let status = answered.status_code();
    if (200..300).contains(&status) {
        return Ok(Ok(()));
    }
    let said = answered.text().await.map_err(not)?;
    let why = broke(format!("{origin} answered {status}: {said}"));
    if status >= 500 { Err(why) } else { Ok(Err(why)) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wasm_bindgen_test::wasm_bindgen_test;

    #[wasm_bindgen_test]
    fn a_node_is_known_by_its_key_and_reached_where_it_answers() {
        let nodes = Nodes::read("did:key:zQ=https://api.q.example/, did:key:zK=https://k.example");
        assert_eq!(nodes.origin("did:key:zQ"), Some("https://api.q.example"));
        assert_eq!(nodes.origin("did:key:zK"), Some("https://k.example"));
        assert_eq!(nodes.origin("did:key:zL"), None);
        assert_eq!(Nodes::read("").origin(""), None);
    }
}
