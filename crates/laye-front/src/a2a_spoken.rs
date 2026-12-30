//! A2A at laye: every version laye speaks is a row, where its path says, and
//! laye's own card names each.

// "do we support 0.3 yes or not, if not, make it support it, period"
// "laye would help us still be A2A capable, even when QNTX is down"
// "For the 0.3 rows, laye either answers 0.3 itself,"
// "sure, this is fine"
// "for agents"
// "talkign to agents"
// "laye is foundational, while QNTX can remain to be doing experimental things"
//
// 1.0 is a2a-rs's, pinned: the A2A version QNTX speaks through a2a-go. a2a-rs
// has no 0.3, so laye says 0.3 itself, as a2a-go's a2av0 says it.

use a2a::{
    JsonRpcId, JsonRpcRequest, JsonRpcResponse, SendMessageRequest, SendMessageResponse,
    TRANSPORT_PROTOCOL_HTTP_JSON, TRANSPORT_PROTOCOL_JSONRPC, Task, TaskState, TaskStatus,
};
use serde_json::{Value, json};

/// Where a card is served (A2A §8.2).
pub const CARD_PATH: &str = "/.well-known/agent-card.json";

/// The 1.0 HTTP+JSON send, beneath the interface, or beneath a tenant there
/// (a2a-rs a2a-server/src/rest.rs REST_SEND_MESSAGE_PATH).
const SEND_10_REST: &str = "/message:send";

/// The 0.3 HTTP+JSON send, beneath the interface (a2a-go a2av0
/// RESTPathPrefix + SendMessage).
const SEND_03_REST: &str = "/v1/message:send";

/// The 0.3 JSON-RPC send (a2a-go a2alegacy MethodMessageSend).
const SEND_03_RPC: &str = "message/send";

/// Where a Task is asked after over HTTP+JSON, beneath the interface or a
/// tenant there in 1.0, and beneath the interface in 0.3.
const TASK_10_REST: &str = "/tasks/";
const TASK_03_REST: &str = "/v1/tasks/";

/// A Task asked after over 0.3 JSON-RPC (a2a-go jsonrpc MethodTasksGet).
const TASK_03_RPC: &str = "tasks/get";

/// One A2A version laye speaks: where its bindings are reached, and which.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spoken {
    pub version: &'static str,
    pub base: &'static str,
    pub bindings: &'static [&'static str],
}

/// Every A2A version laye speaks, the newest first: the order its card lists
/// them in. Where a request arrives is the version it is in.
pub const SPOKEN: &[Spoken] = &[
    Spoken {
        version: a2a::VERSION,
        base: "/a2a",
        bindings: &[TRANSPORT_PROTOCOL_HTTP_JSON, TRANSPORT_PROTOCOL_JSONRPC],
    },
    Spoken {
        version: "0.3",
        base: "/a2a/0.3",
        bindings: &[TRANSPORT_PROTOCOL_HTTP_JSON, TRANSPORT_PROTOCOL_JSONRPC],
    },
];

/// A send laye answers: the version and binding it arrived in, and what its
/// answer carries.
#[derive(Debug, PartialEq)]
pub struct Send {
    pub version: String,
    pub binding: String,
    /// The JSON-RPC request's id, answered under the same.
    rpc: Option<JsonRpcId>,
    pub context: String,
    /// The tenant it is said to: a name. None is the node's own agent.
    pub tenant: Option<String>,
}

/// A Task asked after: the version and binding it was asked in, and its id.
#[derive(Debug, PartialEq)]
pub struct Asked {
    version: &'static str,
    binding: &'static str,
    rpc: Option<JsonRpcId>,
    pub id: String,
}

/// How a Task stands, as laye says it.
#[derive(Debug)]
pub struct Stands<'a> {
    pub id: &'a str,
    pub context: &'a str,
    pub state: TaskState,
    /// Why, in words. Empty says none.
    pub says: &'a str,
}

/// What `path` is beneath `at`: empty when it is `at`. None when it is not
/// beneath it.
fn beneath<'a>(path: &'a str, at: &str) -> Option<&'a str> {
    let rest = path.strip_prefix(at)?;
    (rest.is_empty() || rest.starts_with('/')).then_some(rest)
}

/// The version whose base is the deepest that holds `path`, and what `path` is
/// beneath it.
fn spoken_at(path: &str) -> Option<(&'static Spoken, &str)> {
    let path = path.split_once('?').map_or(path, |(p, _)| p);
    SPOKEN
        .iter()
        .filter_map(|s| Some((s, beneath(path, s.base)?)))
        .max_by_key(|(s, _)| s.base.len())
}

fn rpc_id(body: &Value) -> Option<JsonRpcId> {
    serde_json::from_value(body.get("id").cloned().unwrap_or(Value::Null)).ok()
}

/// The send a POST to `path` is: in the version whose base is the deepest
/// that holds it, over the binding that takes it. None is no send laye takes.
pub fn send_of(path: &str, body: &[u8]) -> Option<Send> {
    let body: Value = serde_json::from_slice(body).ok()?;
    let (spoken, under) = spoken_at(path)?;
    spoken.bindings.iter().find_map(|binding| {
        let context = taken(spoken.version, binding, under, &body)?;
        let rpc = if *binding == TRANSPORT_PROTOCOL_JSONRPC {
            rpc_id(&body)
        } else {
            None
        };
        Some(Send {
            version: spoken.version.to_string(),
            binding: binding.to_string(),
            rpc,
            context: context.unwrap_or_else(a2a::new_context_id),
            tenant: tenant_of(spoken.version, binding, under, &body),
        })
    })
}

/// Whether `body`, POSTed `beneath` an interface of `version` over `binding`,
/// is a send there, and the context its message names.
fn taken(version: &str, binding: &str, beneath: &str, body: &Value) -> Option<Option<String>> {
    match (version, binding) {
        (a2a::VERSION, TRANSPORT_PROTOCOL_HTTP_JSON) => {
            // At no tenant, or beneath one: a single segment.
            let tenant = beneath.strip_suffix(SEND_10_REST)?;
            if tenant.matches('/').count() > 1 {
                return None;
            }
            let send = serde_json::from_value::<SendMessageRequest>(body.clone()).ok()?;
            Some(send.message.context_id)
        }
        (a2a::VERSION, TRANSPORT_PROTOCOL_JSONRPC) => {
            let rpc = serde_json::from_value::<JsonRpcRequest>(body.clone()).ok()?;
            if !beneath.is_empty() || rpc.method != a2a::methods::SEND_MESSAGE {
                return None;
            }
            let send = serde_json::from_value::<SendMessageRequest>(rpc.params?).ok()?;
            Some(send.message.context_id)
        }
        ("0.3", TRANSPORT_PROTOCOL_HTTP_JSON) => {
            if beneath != SEND_03_REST {
                return None;
            }
            Some(context_in(body.get("message")?))
        }
        ("0.3", TRANSPORT_PROTOCOL_JSONRPC) => {
            if !beneath.is_empty() || body.get("method")?.as_str()? != SEND_03_RPC {
                return None;
            }
            Some(context_in(body.get("params")?.get("message")?))
        }
        _ => None,
    }
}

/// The tenant a send names: in its path over HTTP+JSON, in its params over
/// JSON-RPC. 0.3 has none.
fn tenant_of(version: &str, binding: &str, beneath: &str, body: &Value) -> Option<String> {
    let tenant = match (version, binding) {
        (a2a::VERSION, TRANSPORT_PROTOCOL_HTTP_JSON) => {
            beneath.strip_suffix(SEND_10_REST)?.trim_start_matches('/')
        }
        (a2a::VERSION, TRANSPORT_PROTOCOL_JSONRPC) => body.pointer("/params/tenant")?.as_str()?,
        _ => return None,
    };
    (!tenant.trim().is_empty()).then(|| tenant.to_string())
}

/// The Task a request asks after. None is no such request.
pub fn asked_after(get: bool, path: &str, body: &[u8]) -> Option<Asked> {
    let (spoken, under) = spoken_at(path)?;
    let asked = |binding, rpc, id: &str| {
        (!id.is_empty() && !id.contains(['/', ':'])).then(|| Asked {
            version: spoken.version,
            binding,
            rpc,
            id: id.to_string(),
        })
    };
    if get {
        let id = if spoken.version == a2a::VERSION {
            let (tenant, id) = under.split_once(TASK_10_REST)?;
            if tenant.matches('/').count() > 1 {
                return None;
            }
            id
        } else {
            under.strip_prefix(TASK_03_REST)?
        };
        return asked(TRANSPORT_PROTOCOL_HTTP_JSON, None, id);
    }
    if !under.is_empty() {
        return None;
    }
    let body: Value = serde_json::from_slice(body).ok()?;
    let method = if spoken.version == a2a::VERSION {
        a2a::methods::GET_TASK
    } else {
        TASK_03_RPC
    };
    if body.get("method")?.as_str()? != method {
        return None;
    }
    let id = body.pointer("/params/id")?.as_str()?;
    asked(TRANSPORT_PROTOCOL_JSONRPC, rpc_id(&body), id)
}

/// The same request, asking after the Task `id` in its place.
pub fn asking_after(asked: &Asked, path: &str, body: &[u8], id: &str) -> (String, Vec<u8>) {
    if asked.binding == TRANSPORT_PROTOCOL_HTTP_JSON {
        return (path.replacen(&asked.id, id, 1), body.to_vec());
    }
    let mut asks: Value = serde_json::from_slice(body).unwrap_or_default();
    if let Some(at) = asks.pointer_mut("/params/id") {
        *at = id.into();
    }
    (path.to_string(), asks.to_string().into_bytes())
}

/// An answer about the Task `theirs`, as one about `ours`. None does not read.
pub fn told_as(answer: &[u8], theirs: &str, ours: &str) -> Option<String> {
    fn within(value: &mut Value, theirs: &str, ours: &str) {
        match value {
            Value::Object(fields) => {
                for (key, value) in fields.iter_mut() {
                    if matches!(key.as_str(), "id" | "taskId") && value.as_str() == Some(theirs) {
                        *value = ours.into();
                    } else {
                        within(value, theirs, ours);
                    }
                }
            }
            Value::Array(all) => all.iter_mut().for_each(|v| within(v, theirs, ours)),
            _ => {}
        }
    }
    let mut answer: Value = serde_json::from_slice(answer).ok()?;
    within(&mut answer, theirs, ours);
    Some(answer.to_string())
}

/// The answer to `asked`: how the Task stands, in the version and over the
/// binding it was asked in.
pub fn stands(asked: &Asked, task: &Stands) -> String {
    let state = serde_json::to_value(&task.state).unwrap_or_default();
    let state = state.as_str().unwrap_or_default();
    let said = format!("{}-said", task.id);
    // 1.0 says parts, 0.3's ProtoJSON says content, and 0.3's JSON-RPC names
    // the kind of each (a2a-go a2apb, a2alegacy).
    let (kind, state, message) = match (asked.version, asked.binding) {
        (a2a::VERSION, _) => (
            None,
            state.to_string(),
            json!({
                "messageId": said, "contextId": task.context, "taskId": task.id,
                "role": "ROLE_AGENT", "parts": [{ "text": task.says }],
            }),
        ),
        (_, TRANSPORT_PROTOCOL_HTTP_JSON) => (
            None,
            // a2a-go a2apb spells this one with two Ls.
            state.replace("CANCELED", "CANCELLED"),
            json!({
                "messageId": said, "contextId": task.context, "taskId": task.id,
                "role": "ROLE_AGENT", "content": [{ "text": task.says }],
            }),
        ),
        _ => (
            Some("task"),
            state.trim_start_matches("TASK_STATE_").to_lowercase().replace('_', "-"),
            json!({
                "kind": "message",
                "messageId": said, "contextId": task.context, "taskId": task.id,
                "role": "agent", "parts": [{ "kind": "text", "text": task.says }],
            }),
        ),
    };
    let mut status = serde_json::Map::from_iter([("state".to_string(), Value::from(state))]);
    if !task.says.is_empty() {
        status.insert("message".into(), message);
    }
    let mut told = serde_json::Map::from_iter([
        ("id".to_string(), Value::from(task.id)),
        ("contextId".to_string(), Value::from(task.context)),
        ("status".to_string(), Value::Object(status)),
    ]);
    if let Some(kind) = kind {
        told.insert("kind".into(), kind.into());
    }
    let told = Value::Object(told);
    if asked.binding == TRANSPORT_PROTOCOL_JSONRPC {
        let id = asked.rpc.clone().unwrap_or(JsonRpcId::Null);
        return serde_json::to_string(&JsonRpcResponse::success(id, told)).unwrap_or_default();
    }
    told.to_string()
}

fn context_in(message: &Value) -> Option<String> {
    message.get("contextId")?.as_str().map(str::to_string)
}

/// The answer to `send`: a Task submitted under `id`, in its version over its
/// binding.
pub fn submitted(send: &Send, id: &str) -> String {
    let rpc = |result: Value| {
        serde_json::to_string(&JsonRpcResponse::success(
            send.rpc.clone().unwrap_or(JsonRpcId::Null),
            result,
        ))
        .unwrap_or_default()
    };
    match (send.version.as_str(), send.binding.as_str()) {
        (a2a::VERSION, binding) => {
            let task = SendMessageResponse::Task(Task {
                id: id.to_string(),
                context_id: send.context.clone(),
                status: TaskStatus {
                    state: TaskState::Submitted,
                    message: None,
                    timestamp: None,
                },
                artifacts: None,
                history: None,
                metadata: None,
            });
            let task = serde_json::to_value(&task).unwrap_or_default();
            if binding == TRANSPORT_PROTOCOL_JSONRPC {
                rpc(task)
            } else {
                task.to_string()
            }
        }
        // a2a-go a2apb/v0/pbjson ToProtoSendMessageResult: the Task in a
        // SendMessageResponse, as ProtoJSON.
        (_, TRANSPORT_PROTOCOL_HTTP_JSON) => json!({
            "task": {
                "id": id,
                "contextId": send.context,
                "status": { "state": "TASK_STATE_SUBMITTED" }
            }
        })
        .to_string(),
        // a2a-go a2alegacy Task.MarshalJSON: the Task itself, of kind task.
        _ => rpc(json!({
            "kind": "task",
            "id": id,
            "contextId": send.context,
            "status": { "state": "submitted" }
        })),
    }
}
