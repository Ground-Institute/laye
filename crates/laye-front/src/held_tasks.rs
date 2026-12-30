//! The Task of what laye keeps for QNTX: what became of it, asked after at laye, QNTX up or not.
//!
//! What was said while QNTX did not answer is answered as a Task. laye keeps that Task until it has
//! ended: QNTX took it, QNTX refused it, or nobody held the name in time.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use a2a::TaskState;
use hyper::StatusCode;
use laye_said::governance::say;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// How long what was said to a name nobody holds waits for somebody to hold it.
pub(crate) const NAME_WAITS: u64 = 3600;

/// How long a Task is kept after the last that became of it.
const KEPT: u64 = laye_said::A_WEEK;

/// How much of QNTX's own words is kept as why it did not take it.
const WHY_MOST: usize = 500;

/// What every id laye gives such a Task begins with.
pub(crate) const HELD: &str = "laye-held-";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct HeldTask {
    pub id: String,
    /// The session that said it: nobody else is told of it.
    pub subject: String,
    pub context: String,
    /// The name it was said to. None is the node's own agent, which waits for its node.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub state: TaskState,
    /// Why it is in that state, in words.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub says: String,
    /// When it was said, and when the last became of it.
    pub said: u64,
    pub changed: u64,
    /// The Task QNTX made of it. From then on it is QNTX's to say how it goes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at_qntx: Option<String>,
}

impl HeldTask {
    /// Whether it waits here still: not ended, and not QNTX's.
    pub fn waits(&self) -> bool {
        self.at_qntx.is_none() && !self.state.is_terminal()
    }

    /// Whether its name has had its time to be held by somebody.
    pub fn is_due(&self, now: u64) -> bool {
        self.waits() && self.name.is_some() && now >= self.said + NAME_WAITS
    }

    fn is_over(&self, now: u64) -> bool {
        !self.waits() && now >= self.changed + KEPT
    }
}

/// The Tasks, in a file beside what is held.
pub(crate) struct HeldTasks {
    at: PathBuf,
    all: Mutex<Vec<HeldTask>>,
}

impl HeldTasks {
    pub fn load(held_at: &Path) -> Result<Self, String> {
        let at = held_at.with_extension("tasks.jsonl");
        let text = match std::fs::read_to_string(&at) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => return Err(format!("{}: {e}", at.display())),
        };
        let all = text
            .lines()
            .filter(|line| !line.trim().is_empty())
            .map(|line| serde_json::from_str(line).map_err(|e| format!("{}: {e}", at.display())))
            .collect::<Result<_, _>>()?;
        Ok(Self {
            at,
            all: Mutex::new(all),
        })
    }

    pub fn get(&self, id: &str) -> Option<HeldTask> {
        let all = self.all.lock().unwrap_or_else(|p| p.into_inner());
        all.iter().find(|t| t.id == id).cloned()
    }

    pub fn due(&self, now: u64) -> Vec<HeldTask> {
        let all = self.all.lock().unwrap_or_else(|p| p.into_inner());
        all.iter().filter(|t| t.is_due(now)).cloned().collect()
    }

    pub fn add(&self, task: HeldTask) -> Result<(), String> {
        self.write(|all| {
            all.retain(|t| !t.is_over(task.said));
            all.push(task.clone());
        })
    }

    pub fn remove(&self, id: &str) -> Result<(), String> {
        self.write(|all| all.retain(|t| t.id != id))
    }

    /// What became of a Task that still waits. One that has ended stays as it ended.
    pub fn became(&self, id: &str, became: Became, now: u64) -> Result<(), String> {
        self.write(|all| {
            if let Some(task) = all.iter_mut().find(|t| t.id == id && t.waits()) {
                task.state = became.state.clone();
                task.says.clone_from(&became.says);
                task.at_qntx.clone_from(&became.at_qntx);
                task.changed = now;
            }
        })
    }

    /// Changed in memory only once it is on disk.
    fn write(&self, change: impl FnOnce(&mut Vec<HeldTask>)) -> Result<(), String> {
        let mut all = self.all.lock().unwrap_or_else(|p| p.into_inner());
        let mut next = all.clone();
        change(&mut next);
        let mut text = String::new();
        for task in &next {
            text.push_str(&serde_json::to_string(task).map_err(|e| e.to_string())?);
            text.push('\n');
        }
        crate::write_whole(&self.at, text.as_bytes())?;
        *all = next;
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Became {
    pub state: TaskState,
    pub says: String,
    pub at_qntx: Option<String>,
}

impl Became {
    pub fn failed(says: String) -> Self {
        Self {
            state: TaskState::Failed,
            says,
            at_qntx: None,
        }
    }
}

/// What became of a send QNTX answered: refused, over HTTP or in a JSON-RPC answer that is 200, a
/// Task of its own, or answered at once with a message.
pub(crate) fn answered(status: StatusCode, body: &[u8]) -> Became {
    let read: Value = serde_json::from_slice(body).unwrap_or_default();
    let error = read.get("error").filter(|e| !e.is_null());
    if !status.is_success() || error.is_some() {
        let words = error
            .and_then(|e| e.get("message").or(Some(e)))
            .and_then(Value::as_str)
            .map_or_else(|| String::from_utf8_lossy(body).into_owned(), str::to_string);
        let why: String = words.trim().chars().take(WHY_MOST).collect();
        let why = if why.is_empty() { status.to_string() } else { why };
        return Became::failed(say("qntx-did-not-take-what-was-kept", &[("error", &why)]));
    }
    let result = read.get("result").unwrap_or(&read);
    let task = result.get("task").unwrap_or(result);
    let id = task.get("id").and_then(Value::as_str);
    let state = task.pointer("/status/state").and_then(Value::as_str);
    if let (Some(id), Some(state)) = (id, state) {
        return Became {
            state: state_of(state),
            says: String::new(),
            at_qntx: Some(id.to_string()),
        };
    }
    let message = result.get("message").unwrap_or(result);
    let text: Vec<&str> = message
        .get("parts")
        .or_else(|| message.get("content"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|part| part.get("text").and_then(Value::as_str))
        .collect();
    Became {
        state: TaskState::Completed,
        says: text.join("\n"),
        at_qntx: None,
    }
}

/// A state as 1.0 or 0.3 writes it. One that does not read is submitted: QNTX is asked for it.
fn state_of(said: &str) -> TaskState {
    let said = match said.strip_prefix("TASK_STATE_") {
        Some(bare) => bare.to_string(),
        None => said.replace('-', "_").to_uppercase(),
    };
    let said = if said == "CANCELLED" { "CANCELED".into() } else { said };
    serde_json::from_value(Value::String(format!("TASK_STATE_{said}")))
        .unwrap_or(TaskState::Submitted)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn what_qntx_answers_is_what_became_of_it() {
        let ok = StatusCode::OK;
        let took = |body: &str| {
            let b = answered(ok, body.as_bytes());
            (b.state, b.at_qntx)
        };
        assert_eq!(
            took(r#"{"task":{"id":"q-1","status":{"state":"TASK_STATE_INPUT_REQUIRED"}}}"#),
            (TaskState::InputRequired, Some("q-1".into()))
        );
        assert_eq!(
            took(r#"{"jsonrpc":"2.0","id":1,"result":{"task":{"id":"q-2","status":{"state":"TASK_STATE_WORKING"}}}}"#),
            (TaskState::Working, Some("q-2".into()))
        );
        assert_eq!(
            took(r#"{"jsonrpc":"2.0","id":1,"result":{"kind":"task","id":"q-3","status":{"state":"input-required"}}}"#),
            (TaskState::InputRequired, Some("q-3".into()))
        );
        let at_once = answered(ok, br#"{"message":{"messageId":"m","parts":[{"text":"done"}]}}"#);
        assert_eq!((at_once.state, at_once.says.as_str()), (TaskState::Completed, "done"));
    }

    #[test]
    fn what_qntx_refuses_failed_with_its_words() {
        let rest = br#"{"error":{"code":404,"message":"no agent is served at tenant Nobody"}}"#;
        let rpc = br#"{"jsonrpc":"2.0","id":1,"error":{"code":-32001,"message":"no agent is served at tenant Nobody"}}"#;
        for (status, body) in [(StatusCode::NOT_FOUND, &rest[..]), (StatusCode::OK, &rpc[..])] {
            let became = answered(status, body);
            assert_eq!(became.state, TaskState::Failed);
            assert!(became.says.contains("no agent is served at tenant Nobody"), "{}", became.says);
        }
        assert!(answered(StatusCode::BAD_GATEWAY, b"").says.contains("502"));
    }

    #[test]
    fn a_task_that_ended_stays_as_it_ended() {
        let dir = std::env::temp_dir().join(format!("laye-held-tasks-{}", laye_said::jwt::fresh_jti()));
        std::fs::create_dir_all(&dir).unwrap();
        let tasks = HeldTasks::load(&dir.join("held.jsonl")).unwrap();
        let task = |id: &str, said| HeldTask {
            id: id.into(),
            subject: "did:key:zA".into(),
            context: "c".into(),
            name: Some("Nobody".into()),
            state: TaskState::Submitted,
            says: String::new(),
            said,
            changed: said,
            at_qntx: None,
        };
        tasks.add(task("one", 1000)).unwrap();
        assert!(tasks.due(1000 + NAME_WAITS - 1).is_empty());
        assert_eq!(tasks.due(1000 + NAME_WAITS).len(), 1);
        tasks.became("one", Became::failed("nobody".into()), 5000).unwrap();
        let later = answered(StatusCode::OK, br#"{"task":{"id":"q","status":{"state":"TASK_STATE_WORKING"}}}"#);
        tasks.became("one", later, 5001).unwrap();

        let read = HeldTasks::load(&dir.join("held.jsonl")).unwrap();
        let one = read.get("one").unwrap();
        assert_eq!((one.state, one.says.as_str()), (TaskState::Failed, "nobody"));

        read.add(task("two", 5000 + KEPT)).unwrap();
        assert!(read.get("one").is_none(), "it is kept a week after it ended");
        assert!(read.get("two").is_some());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
