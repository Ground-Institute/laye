//! 「[Opus 5.5] What is said to a name at laye, and whose key speaks for whom: kept in」
//! 「[Opus 5.5] whatever store holds it. laye-front keeps it in the etcd q, k and l share;」
//! 「[Opus 5.5] C keeps it in its Durable Object, so what is said stays when they are down.」

// "so comms stay online, even when working on a QNTX heavily"
// "can't we have it work in a way that we dont need to build the same parser twice?"

pub mod a2ui;
pub mod at_c;
pub mod begun;
pub mod collected;
pub mod devices;
pub mod door;
pub mod fine;
pub mod first;
pub mod governance;
#[cfg(test)]
mod held_in_tests;
pub mod itself;
pub mod jwt;
pub mod made;
pub mod names;
pub mod node;
pub mod own;
pub mod passkeys;
pub mod people;
pub mod sessions;
pub mod wire;

// "and what get's sent to sentry or anything else , is the user experience of an error,"
// "something that makes it easy for us to see and fix, because the experience being bad is immediatly clear and why"
/// 「[Fable 5.2] laye, as the layer that makes and receives Errors.」
pub static HERE: sacred_error::Origin = sacred_error::Origin::new("laye", clock);

// "i want A2UI typed sacred error throught the call chain from where it starts to whre it ends"
/// 「[Opus 5.5] Whose word an Error's code is: every Error laye makes carries A2UI's code, so each can」
/// 「[Opus 5.5] be said as A2UI's error wherever it ends.」
pub const A2UI: &str = "a2ui.org";

fn clock() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

/// 「[Opus 5.5] A key's value, and the revision it was last written at.」
pub struct Kv {
    pub value: Vec<u8>,
    pub mod_revision: i64,
}

// "if we want to keep things longer that is an intentional act, not something the system should decide to just linger on."
// "since when do we think it's okay to just trust callers with this?"
// "we need to fix it on all caller"
/// 「[Opus 5.6] How long a row stays. etcd has no setting for it and keeps what nobody gave an end, so」
/// 「[Opus 5.6] nothing is written here without one of these said.」
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stays {
    /// 「[Opus 5.6] This many seconds from the write. Written again, it starts over.」
    For(u64),
    /// 「[Opus 5.6] Until something takes it out: said on purpose, where it is written.」
    UntilTakenOut,
}

impl Stays {
    /// 「[Opus 5.6] Until `then`, in seconds since 1970, as seen at `now`: a second at the least.」
    pub fn until(then: u64, now: u64) -> Stays {
        Stays::For(then.saturating_sub(now).max(1))
    }
}

/// 「[Opus 5.6] A day.」
pub const A_DAY: u64 = 24 * 3600;
/// 「[Opus 5.6] A week.」
pub const A_WEEK: u64 = 7 * A_DAY;

/// 「[Opus 5.5] One thing a transaction does when every comparison holds.」
pub enum Op {
    Put(String, Vec<u8>, Stays),
    Delete(String),
}

/// 「[Opus 5.5] Where what is said is kept: keys and their values, each at the revision it」
/// 「[Opus 5.5] was last written at, as etcd keeps them.」
#[allow(async_fn_in_trait)]
pub trait Store {
    /// 「[Opus 5.5] One key's value; None when nothing is kept under it.」
    async fn get(&self, key: &str) -> Result<Option<Kv>, String>;
    /// 「[Opus 5.5] Every key under prefix, with its value.」
    async fn under(&self, prefix: &str) -> Result<Vec<(String, Kv)>, String>;
    /// 「[Opus 5.5] Does ops when each key in unchanged is still at the revision named (0」
    /// 「[Opus 5.5] for a key not kept); false when one moved, and then nothing was done.」
    async fn txn(&self, unchanged: &[(&str, i64)], ops: Vec<Op>) -> Result<bool, String>;
}
