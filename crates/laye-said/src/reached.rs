//! "connectivity is state btw."
//!
//! 「[Opus 5.6] Whether something laye asks answers: held, with since when and why not. That it stops」
//! 「[Opus 5.6] answering is one Error, told as it happens; whoever asks while it is down gets that Error. It may be」
//! 「[Opus 5.6] down for another reason than it began: each is told once.」

use std::sync::{Mutex, PoisonError};

use sacred_error::{Error, Severity, What};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Standing {
    /// 「[Opus 5.6] Not asked since this laye began: whether it answers is not known.」
    Unasked,
    Up { since: u64 },
    /// 「[Opus 5.6] why: as it was last. before: for what else since it stopped.」
    Down { since: u64, tries: u64, why: Error, before: Vec<Error> },
}

/// 「[Opus 5.6] The most reasons one time of being down is told for. A reason that is never twice the same words」
/// 「[Opus 5.6] is the last one told, past this.」
const REASONS: usize = 16;

#[derive(Debug)]
pub struct Reached {
    what: String,
    now: Mutex<Standing>,
}

impl Reached {
    pub fn new(what: impl Into<String>) -> Self {
        Self { what: what.into(), now: Mutex::new(Standing::Unasked) }
    }

    /// 「[Opus 5.6] As `standing` said it was, by a laye that slept since: what was down is the same Error still.」
    pub fn as_it_was(what: impl Into<String>, was: Standing) -> Self {
        if let Standing::Down { why, before, .. } = &was {
            before.iter().chain([why]).for_each(crate::was_told);
        }
        Self { what: what.into(), now: Mutex::new(was) }
    }

    pub fn standing(&self) -> Standing {
        self.now.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    fn becomes(&self, next: impl FnOnce(&Standing) -> Option<Standing>) -> Standing {
        let mut now = self.now.lock().unwrap_or_else(PoisonError::into_inner);
        match next(&now) {
            Some(next) => std::mem::replace(&mut *now, next),
            None => now.clone(),
        }
    }

    /// 「[Opus 5.6] It answered. Where it had not, that it does again is told too.」
    #[track_caller]
    pub fn answered(&self, at: u64) {
        let was = self.becomes(|was| (!matches!(was, Standing::Up { .. })).then_some(Standing::Up { since: at }));
        if let Standing::Down { since, tries, why, .. } = was {
            let lasted = at.saturating_sub(since);
            crate::here()
                .make(What::new(
                    Severity::Info,
                    crate::itself_named(),
                    format!("{} answers again", self.what),
                    format!("it did not for {lasted}s, asked {tries} times: {}", why.id()),
                ))
                .tell();
        }
    }

    /// 「[Opus 5.6] It did not answer, `why`: the Error of its being down, the same one until it answers.」
    #[track_caller]
    pub fn silent(&self, at: u64, why: Error) -> Error {
        let mut now = self.now.lock().unwrap_or_else(PoisonError::into_inner);
        let what = format!("{} does not answer", self.what);
        let down = if let Standing::Down { tries, why: last, before, .. } = &mut *now {
            *tries += 1;
            let same = |one: &Error| one.title() == why.title() && one.why() == why.why();
            if same(last) || before.len() >= REASONS {
                let last = last.clone();
                drop(now);
                why.repeats(last.id());
                return last;
            }
            if let Some(known) = before.iter_mut().find(|one| same(one)) {
                std::mem::swap(known, last);
                let last = last.clone();
                drop(now);
                why.repeats(last.id());
                return last;
            }
            let down = why.pass(what);
            before.push(std::mem::replace(last, down.clone()));
            down
        } else {
            let down = why.pass(what);
            *now = Standing::Down { since: at, tries: 1, why: down.clone(), before: Vec::new() };
            down
        };
        // 「[Opus 5.6] Not under the lock: who keeps Errors may ask this very thing.」
        drop(now);
        down.tell();
        down
    }

    pub fn as_json(&self) -> Value {
        match self.standing() {
            Standing::Unasked => json!({ "what": self.what, "state": "unasked" }),
            Standing::Up { since } => json!({ "what": self.what, "state": "up", "since": since }),
            Standing::Down { since, tries, why, .. } => json!({
                "what": self.what, "state": "down", "since": since, "tries": tries,
                "why": why.title(), "error_id": why.id(),
            }),
        }
    }
}

#[cfg(test)]
#[allow(clippy::panic)]
mod tests {
    use super::{Reached, Standing};
    use crate::broke;

    #[test]
    fn what_is_down_is_one_error_until_it_answers() {
        let q = Reached::new("q");
        assert_eq!(q.as_json()["state"], "unasked");
        let first = q.silent(100, broke("connection refused"));
        let second = q.silent(160, broke("connection refused"));
        assert_eq!(first.id(), second.id(), "still down is no second error");
        let other = q.silent(161, broke("authorization violation"));
        assert_ne!(first.id(), other.id(), "down for another reason is said, and not swallowed");
        assert_eq!(q.as_json()["why"], "authorization violation");
        assert_eq!(q.silent(162, broke("connection refused")).id(), first.id(), "and is told once");
        let Standing::Down { since, tries, .. } = q.standing() else {
            panic!("{:?}", q.standing());
        };
        assert_eq!((since, tries), (100, 4));
        assert_eq!(q.as_json()["error_id"], first.id(), "what is shown is what it is found under");
        let kept = crate::written("q", &q.standing()).unwrap_or_else(|why| panic!("{why:?}"));
        let woken = Reached::as_it_was("q", crate::kept_as("q", &kept).unwrap_or_else(|why| panic!("{why:?}")));
        assert_eq!(woken.silent(170, broke("connection refused")).id(), first.id(), "a laye that slept holds the same one");
        q.answered(200);
        q.answered(260);
        assert_eq!(q.as_json()["since"], 200, "up since it answered, not since it was last asked");
        assert_ne!(q.silent(300, broke("connection refused")).id(), first.id(), "down again is another error");
    }
}
