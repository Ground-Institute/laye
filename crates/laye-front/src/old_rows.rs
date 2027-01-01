//! "from 13 December, which has hung for 12 days."
//! "if we want to keep things longer that is an intentional act, not something the system should decide to just linger on."
//!
//! 「[Opus 5.6] The rows from before a write said how long its row stays have no end. Each is given the」
//! 「[Opus 5.6] one it would be written with now, and holds what it held.」

use laye_said::{Result, broke};
use sacred_error::Error;
use laye_said::collected::{ASKED, COLLECTED, Collected, TASKS, Tasked};
use laye_said::{A_WEEK, Op, Stays};

use crate::etcd::Etcd;

/// 「[Opus 5.6] How long what is at `key` stays, as it is written now. None where that is not known:」
/// 「[Opus 5.6] the row is left as it is.」
fn stays(key: &str, value: &[u8], now: u64) -> Result<Option<Stays>> {
    let read = |e: serde_json::Error| broke(format!("{key} does not read, and is left without an end: {e}"));
    if key.starts_with(COLLECTED) {
        let held: Collected = serde_json::from_slice(value).map_err(read)?;
        return Ok(Some(held.stays(now)));
    }
    if key.starts_with(TASKS) {
        let tasked: Tasked = serde_json::from_slice(value).map_err(read)?;
        return Ok(Some(tasked.stays()));
    }
    Ok(match key {
        _ if key.starts_with(ASKED) => Some(Stays::For(A_WEEK)),
        _ => None,
    })
}

/// 「[Fable 5.2] Where laye kept phones, the activities it took to stand and the starts it made.」
pub const WAS_OF_PHONES: &str = "/island/";

/// 「[Opus 5.6] Gives each old row its end. How many it gave one, and what it could not: that is asked」
/// 「[Opus 5.6] again. What waits on a person has none, and stays.」
pub async fn end(etcd: &Etcd, laye: &str, now: u64) -> (usize, Vec<Error>) {
    let mut given = 0;
    let mut failed = Vec::new();
    let own = format!("{COLLECTED}{laye}/");
    for prefix in [own.as_str(), TASKS, ASKED] {
        let rows = match etcd.without_end(prefix).await {
            Ok(rows) => rows,
            Err(why) => {
                failed.push(why.pass(format!("what is under {prefix} was not read")));
                continue;
            }
        };
        for (key, kv) in rows {
            let ends = match stays(&key, &kv.value, now) {
                Ok(Some(ends @ Stays::For(_))) => ends,
                Ok(_) => continue,
                Err(why) => {
                    why.pass("laye goes on without it").tell();
                    continue;
                }
            };
            // 「[Opus 5.6] Written by another meanwhile, it was written with its end.」
            match etcd
                .txn(&[(&key, kv.mod_revision)], vec![Op::Put(key.clone(), kv.value, ends)])
                .await
            {
                Ok(true) => given += 1,
                Ok(false) => {}
                Err(why) => failed.push(why.pass(format!("{key} was given no end"))),
            }
        }
    }
    // "only RNS is allowed to own this capability, not laye itself"
    //
    // 「[Fable 5.2] What laye kept of phones while it sent to them by itself goes: the tokens Apple」
    // 「[Fable 5.2] gave an app, what laye took to stand, and each start it made.」
    match etcd.under(WAS_OF_PHONES).await {
        Ok(rows) => {
            for (key, _) in rows {
                if let Err(why) = etcd.txn(&[], vec![Op::Delete(key.clone())]).await {
                    failed.push(why.pass(format!("{key} was not taken out")));
                }
            }
        }
        Err(why) => failed.push(why.pass(format!("what is under {WAS_OF_PHONES} was not read"))),
    }
    (given, failed)
}
