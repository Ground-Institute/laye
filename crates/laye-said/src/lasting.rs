//! "connectivity is state btw."
//!
//! 「[Opus 5.6] What goes wrong at each look is one thing that lasts, and not a new one each time: one Error, under」
//! 「[Opus 5.6] one id, until it has not been so for a while. What lasts for another reason is another.」

use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};

use sacred_error::Error;

/// 「[Opus 5.6] Seconds after which what was told is over: the same after that is told again.」
const OVER_AFTER: u64 = 600;

#[derive(Debug, Default)]
pub struct Lasting(Mutex<BTreeMap<String, (String, u64)>>);

static HERE: Lasting = Lasting::new();

impl Lasting {
    pub const fn new() -> Self {
        Self(Mutex::new(BTreeMap::new()))
    }

    /// 「[Opus 5.6] It was looked at: what has not been so for a while is over.」
    pub fn looked(&self, now: u64) {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).retain(|_, (_, last)| now < *last + OVER_AFTER);
    }

    /// 「[Opus 5.6] `why` is so at `now`, and is one with what was so as `what`. True: it was not, and is told.」
    pub fn so(&self, what: String, why: Error, now: u64) -> bool {
        let mut held = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((id, last)) = held.get_mut(&what) {
            *last = now;
            let id = id.clone();
            drop(held);
            why.repeats(&id);
            return false;
        }
        held.insert(what, (why.id().to_string(), now));
        // 「[Opus 5.6] Not under the lock: who keeps Errors may have one of its own that lasts.」
        drop(held);
        why.tell();
        true
    }
}

/// 「[Opus 5.6] What failed, and what laye was doing as it did.」
pub fn words(why: &Error) -> String {
    let hops: Vec<&str> = why.trace().iter().map(String::as_str).collect();
    if hops.is_empty() { why.title().to_string() } else { format!("{}: {}", hops.join(": "), why.title()) }
}

/// 「[Opus 5.6] By what one that lasts is known: all it says, and not its id.」
pub fn known_by(why: &Error) -> String {
    format!("{}: {}", words(why), why.why())
}

/// 「[Opus 5.6] Told as it begins, by what it says. For what is looked at again and again.」
pub fn lasts(why: Error, now: u64) {
    HERE.looked(now);
    HERE.so(known_by(&why), why, now);
}

/// 「[Opus 5.6] The same, by its kind: where what it says has somebody else's words in it, who could make each new.」
pub fn lasts_as(kind: &str, why: Error, now: u64) {
    HERE.looked(now);
    HERE.so(kind.to_string(), why, now);
}

#[cfg(test)]
mod tests {
    use super::Lasting;
    use crate::broke;

    #[test]
    fn what_is_so_at_each_look_is_told_once_until_it_is_over() {
        let held = Lasting::new();
        let says = |words: &str, now| {
            held.looked(now);
            held.so(words.into(), broke(words), now)
        };
        assert!(says("the row does not read", 100));
        for now in (105..2000).step_by(5) {
            assert!(!says("the row does not read", now), "{now}: it still is");
        }
        assert!(says("another row does not read", 2000), "another is another");
        assert!(says("the row does not read", 2000 + 600), "it was over, and is so again");
    }

    #[test]
    fn an_error_names_a_route_and_nothing_somebody_put_in_the_path() {
        let of = crate::route_of;
        assert_eq!(of("/laye/passkey/signin/begin"), "/laye/passkey/signin/begin");
        assert_eq!(of("/laye/device/pressed/5f0c9ab1"), "/laye/device/pressed/…");
        assert_eq!(of("/laye/device/pressed/onlylettersyetfartoolongforaroute"), "/laye/device/pressed/…");
        assert_eq!(of("/laye/collected/Lighthouse/x%2Fy"), "/laye/collected/…/…");
    }
}
