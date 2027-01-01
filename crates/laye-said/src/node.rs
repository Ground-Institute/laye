// "laye owning collections, with the island in laye."
// "i see, first of all, that should be me, and second of all, LGI also should get one, but it should be it's own namespace"

//! 「[Opus 5.6] What a node hands the laye it collects at, signed as itself: what a person's connector said to an」
//! 「[Opus 5.6] agent, how the turn it became ended, what became of it, and what waits for a person the node admitted.」
//! 「[Opus 5.6] laye-front and C answer it alike.」

use crate::{Refusable, broke};
use crate::Result;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::Store;
use crate::at_c::ACTS;
use crate::collected::{Collections, Whose};
use crate::governance::say;

/// 「[Opus 5.6] Where QNTX hands what a person's connector said to a name.」
pub const CONNECTOR_SAID: &str = "/laye/collected/said";

/// 「[Fable 5.2] Where QNTX says how the turn a released say became ended.」
pub const TURNED: &str = "/laye/collected/turned";

/// 「[Fable 5.2] Where a node asks after a Task laye collected for one of its agents (QNTX」
/// 「[Fable 5.2] server/laye_task.go).」
pub const TASK_ASKED: &str = "/laye/collected/task";

/// 「[Opus 5.5] Where a node asks what waits for a person it admitted, and presses for them」
/// 「[Opus 5.5] at COLLECTED_FOR/<act> (QNTX server/collected.go).」
pub const COLLECTED_FOR: &str = "/laye/collected/for";

/// 「[Opus 5.6] Where laye hands QNTX what a person released, or what came due, for」
/// 「[Opus 5.6] QNTX's own agent (QNTX server/auth/laye_delivered.go).」
pub const DELIVERED_TO_NODE: &str = "/auth/laye/delivered";

/// 「[Opus 5.6] What a node asks of the laye it collects at.」
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hands<'a> {
    Said,
    Turned,
    Task,
    /// 「[Opus 5.5] What waits for a person (None), or one of ACTS pressed for them.」
    For(Option<&'a str>),
}

/// 「[Opus 5.6] What a request is of a node's; None is nothing a node hands.」
pub fn hands<'a>(method: &str, path: &'a str) -> Option<Hands<'a>> {
    if method != "POST" {
        return None;
    }
    match path {
        CONNECTOR_SAID => Some(Hands::Said),
        TURNED => Some(Hands::Turned),
        TASK_ASKED => Some(Hands::Task),
        COLLECTED_FOR => Some(Hands::For(None)),
        _ => {
            let act = path.strip_prefix(COLLECTED_FOR)?.strip_prefix('/')?;
            ACTS.contains(&act).then_some(Hands::For(Some(act)))
        }
    }
}

/// 「[Opus 5.6] What a node is answered: a body, or the status it is refused with and why.」
pub type Answered = Refusable<Value>;

/// 「[Fable 5.2] What QNTX hands laye of a turn: the Tasks of the says it was, the state it」
/// 「[Fable 5.2] is in as A2A 1.0 names it, and what the agent answered.」
#[derive(Deserialize)]
struct Turned {
    tasks: Vec<String>,
    state: String,
    #[serde(default)]
    says: String,
}

/// 「[Fable 5.2] Keeps how a turn ended on each say's Task it was, and says how many it kept.」
pub async fn turned<S: Store>(held: &Collections<'_, S>, body: &[u8], now: u64) -> Answered {
    let asked = match serde_json::from_slice::<Turned>(body) {
        Ok(t) if !t.tasks.is_empty() && t.state.starts_with("TASK_STATE_") => t,
        Ok(_) => return Err((400, broke(say("tasks-and-a-state-as-a2a-names", &[])))),
        Err(e) => return Err((400, broke(say("not-how-a-turn-ended", &[("error", &e.to_string())])))),
    };
    let mut kept = 0;
    for id in &asked.tasks {
        if held
            .turned(id, &asked.state, &asked.says, now)
            .await
            .map_err(|why| (503, why))?
        {
            kept += 1;
        }
    }
    Ok(json!({ "kept": kept }))
}

/// 「[Opus 5.6] What QNTX hands laye of a connector's words.」
#[derive(Deserialize)]
struct ConnectorSaid {
    /// 「[Opus 5.6] The name it was said to.」
    to: String,
    /// 「[Opus 5.6] The key of who it was said to, where QNTX names it: its Node Agent's,」
    /// 「[Opus 5.6] whose name is the node's to give.」
    #[serde(default)]
    to_did: String,
    /// 「[Opus 5.6] The person who sees what waits for QNTX's own agent.」
    #[serde(default)]
    person: String,
    /// 「[Opus 5.6] Said to QNTX's own agent: what is released goes to QNTX (hand_to_node).」
    #[serde(default)]
    node: bool,
    /// 「[Fable 5.2] The name the node that hands this says of itself.」
    #[serde(default)]
    node_name: String,
    /// 「[Opus 5.6] Wakes nobody (QNTX collectedSaid.Quiet).」
    #[serde(default)]
    quiet: bool,
    /// 「[Opus 5.6] The connector's own key.」
    from_did: String,
    /// 「[Opus 5.6] Who it is, as QNTX names it.」
    from: String,
    says: String,
    #[serde(default)]
    context: String,
}

/// 「[Opus 5.6] Who holds a name here: their key, and the name as they wrote it.」
pub async fn named<S: Store>(kept: &S, name: &str) -> Result<Option<(String, String)>> {
    let name = name.replace("%20", " ");
    let Some(kv) = kept
        .get(&format!("/names/{}", name.to_ascii_lowercase()))
        .await?
    else {
        return Ok(None);
    };
    let held: Value = serde_json::from_slice(&kv.value).map_err(|e| {
        broke(say("the-name-does-not-read", &[("name", &name), ("error", &e.to_string())]))
    })?;
    Ok(held.get("did").and_then(Value::as_str).map(|did| {
        let called = held
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or(&name)
            .to_string();
        (did.to_string(), called)
    }))
}

/// 「[Opus 5.6] Collects what a connector said to a name, and answers its Task.」
///
/// 「[Opus 5.6] node_did is the node that handed it, where what is released goes back to that one by its key; empty」
/// 「[Opus 5.6] is the node laye stands in front of. context is the conversation it is in where none was named.」
pub async fn said<S: Store>(
    held: &Collections<'_, S>,
    node_did: &str,
    context: impl FnOnce() -> String,
    body: &[u8],
    now: u64,
) -> Answered {
    let asked = match serde_json::from_slice::<ConnectorSaid>(body) {
        Ok(s) if !s.says.trim().is_empty() && !s.from_did.is_empty() => s,
        Ok(_) => return Err((400, broke(say("to-from-did-and-says-are-each", &[])))),
        Err(e) => return Err((400, broke(say("not-what-a-connector-said", &[("error", &e.to_string())])))),
    };
    let (did, called) = if asked.to_did.is_empty() {
        named(held.kept, &asked.to)
            .await
            .map_err(|why| (503, why))?
            .ok_or_else(|| (404, broke(say("nobody-holds-the-name", &[("to", &asked.to)]))))?
    } else {
        (asked.to_did.clone(), asked.to.clone())
    };
    let context = if asked.context.is_empty() {
        context()
    } else {
        asked.context
    };
    let whose = Whose {
        person: asked.person,
        node: asked.node,
        quiet: asked.quiet,
        // 「[Fable 5.2] Said to the agent of a node beside the one laye stands in front」
        // 「[Fable 5.2] of: what is released goes to the node that handed it.」
        node_did: if asked.node { node_did.into() } else { String::new() },
        node_name: if asked.node { asked.node_name } else { String::new() },
        handed: true,
    };
    held.collect(
        &did,
        &called,
        &asked.from_did,
        &asked.from,
        &asked.says,
        &[],
        &context,
        &whose,
        now,
    )
    .await
    .map(|task| json!({ "task": task.a2a() }))
    .map_err(|why| (503, why))
}

/// 「[Fable 5.2] The Task a node asks after: its id, and the name it was said to.」
#[derive(Deserialize)]
struct TaskAsked {
    id: String,
    to: String,
}

/// 「[Fable 5.2] The Task the node asks after, as laye keeps it of what was said to that」
/// 「[Fable 5.2] name, or that laye keeps none.」
pub async fn task<S: Store>(held: &Collections<'_, S>, body: &[u8]) -> Answered {
    let asked = match serde_json::from_slice::<TaskAsked>(body) {
        Ok(a) if !a.id.is_empty() && !a.to.is_empty() => a,
        Ok(_) => return Err((400, broke(say("id-and-to-are-each-named", &[])))),
        Err(e) => return Err((400, broke(say("not-a-task-asked-after", &[("error", &e.to_string())])))),
    };
    match held.task(&asked.id).await {
        Ok(Some(task)) if task.to.eq_ignore_ascii_case(&asked.to) => Ok(task.a2a()),
        Ok(_) => Err((
            404,
            broke(say("laye-keeps-no-task-of-what-was", &[("id", &asked.id), ("to", &asked.to)])),
        )),
        Err(why) => Err((503, why)),
    }
}

/// 「[Opus 5.5] Who the node asks for: the route they came in by. laye says their id, and」
/// 「[Opus 5.5] whether they are root, as it does for a session it issued.」
#[derive(Deserialize)]
struct ForAPerson {
    #[serde(default)]
    person: String,
    /// "whether it was the QNTX-App on the phone, the app's island, or a collected tool"
    /// 「[Opus 5.5] Where the person pressed at the node, as the node says it (QNTX pressedFrom).」
    #[serde(default)]
    from: String,
}

/// 「[Opus 5.5] The most chars a node's word for where a person pressed is said in (QNTX pressedFromMost).」
const PRESSED_FROM_MOST: usize = 40;

/// 「[Opus 5.6] The route of the person a node asks for, and where they pressed at it: one short line, or nothing.」
pub fn for_whom(body: &[u8]) -> Refusable<(String, String)> {
    let asked = match serde_json::from_slice::<ForAPerson>(body) {
        Ok(asked) if !asked.person.is_empty() => asked,
        Ok(_) => return Err((400, broke(say("person-names-whom-it-is-asked-for", &[])))),
        Err(e) => return Err((400, broke(say("not-what-is-asked-for-a-person", &[("error", &e.to_string())])))),
    };
    let from = asked.from.trim();
    let from = if from.contains(['\r', '\n']) || from.chars().count() > PRESSED_FROM_MOST {
        ""
    } else {
        from
    };
    Ok((asked.person, from.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_node_hands_is_read_by_its_path() {
        assert_eq!(hands("POST", "/laye/collected/said"), Some(Hands::Said));
        assert_eq!(hands("POST", "/laye/collected/turned"), Some(Hands::Turned));
        assert_eq!(hands("POST", "/laye/collected/task"), Some(Hands::Task));
        assert_eq!(hands("POST", "/laye/collected/for"), Some(Hands::For(None)));
        assert_eq!(hands("POST", "/laye/collected/for/release"), Some(Hands::For(Some("release"))));
        assert_eq!(hands("POST", "/laye/collected/for/burn"), None);
        assert_eq!(hands("POST", "/laye/collected/fortune"), None);
        assert_eq!(hands("POST", "/laye/collected/release"), None, "a person's own press");
        assert_eq!(hands("GET", "/laye/collected/said"), None);
    }

    #[test]
    fn where_a_person_pressed_is_one_short_line() {
        let from = |said: &str| for_whom(json!({"person": "github:1", "from": said}).to_string().as_bytes());
        assert_eq!(from(" the island "), Ok(("github:1".into(), "the island".into())));
        assert_eq!(from("a\nb"), Ok(("github:1".into(), String::new())));
        assert_eq!(from(&"x".repeat(41)), Ok(("github:1".into(), String::new())));
        assert_eq!(for_whom(b"{}").unwrap_err().0, 400, "nobody named");
    }
}
