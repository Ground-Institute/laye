//! 「[Opus 5.5] What is said to a name at laye, and whose key speaks for whom: kept in」
//! 「[Opus 5.5] whatever store holds it. laye-front keeps it in the etcd q, k and l share;」
//! 「[Opus 5.5] C keeps it in its Durable Object, so what is said stays when they are down.」

// "so comms stay online, even when working on a QNTX heavily"
// "can't we have it work in a way that we dont need to build the same parser twice?"

pub mod at_c;
pub mod collected;
pub mod devices;
pub mod governance;
pub mod jwt;
pub mod names;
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

/// 「[Opus 5.5] One thing a transaction does when every comparison holds.」
pub enum Op {
    Put(String, Vec<u8>),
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
