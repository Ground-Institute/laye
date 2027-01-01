// "make it structurally impossible, to drop this shit."
// "why dont they all just have error routing set?"

//! 「[Opus 5.6] Each Error of this laye that was let go of or told, until src/sentry.ts takes it to where this」
//! 「[Opus 5.6] laye's Errors are kept and sent from, and whether what this laye asks answers.」

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use laye_said::reached::{Reached, Standing};
use laye_said::{Op, Result, Stays, Store, broke, told};
use sacred_error::Error;
use serde_json::Value;
use worker::State;

thread_local! {
    static GONE: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static TAKES: RefCell<Option<js_sys::Function>> = const { RefCell::new(None) };
}

fn keep(error: &Error) {
    // 「[Opus 5.6] An Error is text, numbers and lists of them. Were it not to write, it is said as Rust prints it.」
    let whole = match serde_json::to_string(error) {
        Ok(whole) => whole,
        Err(why) => format!("{error:?} (it did not write as JSON: {why})"),
    };
    GONE.with_borrow_mut(|gone| gone.push(whole));
}

/// 「[Opus 5.6] Each Error let go of since this was last asked, as JSON.」
pub fn let_go() -> Vec<String> {
    sacred_error::kept_by(keep);
    GONE.take()
}

/// 「[Opus 5.6] `takes` is called when there are Errors to take outside a request.」
pub fn taken_by(takes: js_sys::Function) {
    sacred_error::kept_by(keep);
    TAKES.set(Some(takes));
}

pub fn handed_over() {
    if GONE.with_borrow(Vec::is_empty) {
        return;
    }
    let Some(takes) = TAKES.with_borrow(Clone::clone) else { return };
    if let Err(why) = takes.call0(&wasm_bindgen::JsValue::NULL) {
        // 「[Opus 5.6] They stay here, and go with the next request.」
        broke(format!("this laye's Errors were not taken to where they are kept: {why:?}")).tell();
    }
}

/// 「[Opus 5.6] Beside whoever asked. What fails in it is handed over as it ends.」
pub fn beside(state: &State, does: impl Future<Output = ()> + 'static) {
    state.wait_until(async move {
        does.await;
        handed_over();
    });
}

// "connectivity is state btw."
/// 「[Opus 5.6] Where C keeps whether something answers: it sleeps, and is the same C when it wakes.」
const STANDS: &str = "reached:";

#[derive(Clone)]
pub struct Standings {
    state: Rc<State>,
    held: Rc<RefCell<BTreeMap<String, Rc<Reached>>>>,
}

impl Standings {
    pub fn of(state: &Rc<State>) -> Self {
        Self { state: state.clone(), held: Rc::default() }
    }

    /// 「[Opus 5.6] `done` is what came of asking `what`: that it stopped answering is one Error, until it does.」
    pub async fn heard<T>(&self, what: &str, now: u64, done: Result<T>) -> Result<T> {
        let reached = self.reached(what).await;
        let was_up = matches!(reached.standing(), Standing::Up { .. });
        let done = match done {
            Ok(done) => {
                reached.answered(now);
                if was_up {
                    return Ok(done);
                }
                Ok(done)
            }
            Err(why) => Err(reached.silent(now, why)),
        };
        told(self.kept(what, &reached).await);
        done
    }

    async fn kept(&self, what: &str, reached: &Reached) -> Result<()> {
        let stands = String::from_utf8_lossy(&laye_said::written(what, &reached.standing())?).into_owned();
        let kept = self.state.storage().put(&format!("{STANDS}{what}"), stands).await;
        kept.map_err(|e| broke(format!("whether {what} answers was not kept: {e}")))
    }

    async fn reached(&self, what: &str) -> Rc<Reached> {
        let held = self.held.borrow().get(what).cloned();
        if let Some(held) = held {
            return held;
        }
        let was = match told(self.was(what).await).flatten() {
            Some(was) => Reached::as_it_was(what, was),
            None => Reached::new(what),
        };
        self.held.borrow_mut().entry(what.into()).or_insert_with(|| Rc::new(was)).clone()
    }

    async fn was(&self, what: &str) -> Result<Option<Standing>> {
        let at = format!("{STANDS}{what}");
        let kept: Option<String> = self.state.storage().get(&at).await.map_err(|e| broke(format!("{at} was not read: {e}")))?;
        kept.map(|kept| laye_said::kept_as(&at, kept.as_bytes())).transpose()
    }

    /// "nothing you create is a black box"
    pub async fn each(&self) -> Result<Vec<Value>> {
        let not = |e: String| broke(format!("what this laye asks was not listed: {e}"));
        let options = worker::ListOptions::new().prefix(STANDS);
        let listed = self.state.storage().list_with_options(options).await.map_err(|e| not(e.to_string()))?;
        let mut each = Vec::new();
        for key in listed.keys() {
            let key = key.map_err(|e| not(format!("{e:?}")))?.as_string().unwrap_or_default();
            if let Some(what) = key.strip_prefix(STANDS) {
                each.push(self.reached(what).await.as_json());
            }
        }
        Ok(each)
    }
}

/// 「[Opus 5.6] Where C keeps, for a day, that it told why something does not go: tried again each minute, it」
/// 「[Opus 5.6] is that Error still.」
const TOLD: &str = "/told/";

/// 「[Opus 5.6] `what` does not go, and is tried again: told, unless it was told already and is the same.」
pub async fn once<S: Store>(kept: &S, what: &str, why: Error, now: u64) {
    let at = format!("{TOLD}{what}");
    let says = format!("{}: {}", why.title(), why.why());
    let before = told(kept.get(&at).await).flatten().and_then(|kv| told(laye_said::kept_as::<(String, String)>(&at, &kv.value)));
    if let Some((id, _)) = before.filter(|(_, said)| *said == says) {
        why.repeats(&id);
        return;
    }
    why.tell();
    let row = match laye_said::written(&at, &(why.id(), says)) {
        Ok(row) => row,
        Err(unwritten) => return unwritten.tell(),
    };
    let until = Stays::until(now + laye_said::A_DAY, now);
    told(kept.txn(&[], vec![Op::Put(at, row, until)]).await);
}

/// 「[Opus 5.6] `what` went: were it not to again, that is another Error.」
pub async fn over<S: Store>(kept: &S, what: &str) {
    let at = format!("{TOLD}{what}");
    if told(kept.get(&at).await).flatten().is_some() {
        told(kept.txn(&[], vec![Op::Delete(at)]).await);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kept::{Kept, tests::Held};
    use wasm_bindgen_test::wasm_bindgen_test;

    fn ids() -> Vec<String> {
        let each = let_go().into_iter().map(|whole| serde_json::from_str::<Value>(&whole).expect("an Error"));
        each.map(|error| error["id"].as_str().expect("an id").to_string()).collect()
    }

    // "make it structurally impossible, to drop this shit."
    #[wasm_bindgen_test]
    async fn what_is_dropped_is_taken_and_what_lasts_is_one() {
        let_go();
        let dropped = broke("nobody looked at this");
        let id = dropped.id().to_string();
        drop(dropped);
        assert_eq!(ids(), [id]);

        let kept = Kept(Held::default());
        let first = broke("it does not go");
        let id = first.id().to_string();
        once(&kept, "did:key:zA", first, 100).await;
        once(&kept, "did:key:zA", broke("it does not go"), 160).await;
        assert_eq!(ids(), [id], "tried again a minute later, it is the same Error");
        once(&kept, "did:key:zA", broke("and now for another reason"), 220).await;
        assert_eq!(ids().len(), 1);
        over(&kept, "did:key:zA").await;
        once(&kept, "did:key:zA", broke("and now for another reason"), 280).await;
        assert_eq!(ids().len(), 1, "it went in between, so this is another");
    }
}
