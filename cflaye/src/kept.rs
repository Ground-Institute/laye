// "so comms stay online, even when working on a QNTX heavily"
// "3. yes, C is reliable"

//! 「[Opus 5.5] What C keeps of what is said, in its Durable Object: keys, their values, and」
//! 「[Opus 5.5] the revision each was last written at, as etcd keeps them for laye-front. So」
//! 「[Opus 5.5] laye-said's collections run here as they run there (laye PLAN P2P2A2A_006).」

use laye_said::{Kv, Op, Stays, Store};

/// 「[Opus 5.6] One row: its value, the revision it was last written at, and when it is over, in」
/// 「[Opus 5.6] seconds since 1970. None is until something takes it out.」
#[derive(Clone)]
pub struct Row {
    pub value: Vec<u8>,
    pub revision: i64,
    pub until: Option<u64>,
}

impl Row {
    // "if we want to keep things longer that is an intentional act, not something the system should decide to just linger on."
    /// 「[Opus 5.6] A Durable Object keeps no time of its own, as etcd's leases do: a row that is over is」
    /// 「[Opus 5.6] not there for whoever reads, and the alarm takes it out (InStorage::take_out_over).」
    fn over(&self, now: u64) -> bool {
        self.until.is_some_and(|until| until <= now)
    }
}

/// 「[Opus 5.5] The rows C keeps, one per key, and the store's revision.」
#[allow(async_fn_in_trait)]
pub trait Rows {
    /// 「[Opus 5.6] The key's row, over or not.」
    async fn row(&self, key: &str) -> Result<Option<Row>, String>;
    /// 「[Opus 5.5] Every row whose key starts with `prefix`, in key order.」
    async fn rows(&self, prefix: &str) -> Result<Vec<(String, Row)>, String>;
    async fn put(&self, key: &str, row: Row) -> Result<(), String>;
    async fn delete(&self, key: &str) -> Result<(), String>;
    /// 「[Opus 5.5] The revision the store was last written at; 0 before anything was.」
    async fn revision(&self) -> Result<i64, String>;
    async fn set_revision(&self, revision: i64) -> Result<(), String>;
}

/// 「[Opus 5.5] Rows kept as etcd keeps keys: each write of a transaction at one revision,」
/// 「[Opus 5.5] one past the last, and a transaction done only while what it compares holds.」
pub struct Kept<R: Rows>(pub R);

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn now() -> u64 {
    (js_sys::Date::now() / 1000.0) as u64
}

impl<R: Rows> Store for Kept<R> {
    async fn get(&self, key: &str) -> Result<Option<Kv>, String> {
        let now = now();
        let row = self.0.row(key).await?.filter(|row| !row.over(now));
        Ok(row.map(|row| Kv {
            value: row.value,
            mod_revision: row.revision,
        }))
    }

    async fn under(&self, prefix: &str) -> Result<Vec<(String, Kv)>, String> {
        let now = now();
        Ok(self
            .0
            .rows(prefix)
            .await?
            .into_iter()
            .filter(|(_, row)| !row.over(now))
            .map(|(key, row)| {
                (
                    key,
                    Kv {
                        value: row.value,
                        mod_revision: row.revision,
                    },
                )
            })
            .collect())
    }

    async fn txn(&self, unchanged: &[(&str, i64)], ops: Vec<Op>) -> Result<bool, String> {
        // 「[Opus 5.5] A Durable Object takes no other request while its storage is asked:」
        // 「[Opus 5.5] the comparing and the writing are one.」
        let now = now();
        for (key, at) in unchanged {
            let held = self.0.row(key).await?.filter(|row| !row.over(now));
            if held.map_or(0, |row| row.revision) != *at {
                return Ok(false);
            }
        }
        let revision = self.0.revision().await? + 1;
        for op in ops {
            match op {
                Op::Put(key, value, stays) => {
                    let until = match stays {
                        Stays::For(seconds) => Some(now.saturating_add(seconds)),
                        Stays::UntilTakenOut => None,
                    };
                    let row = Row {
                        value,
                        revision,
                        until,
                    };
                    self.0.put(&key, row).await?;
                }
                Op::Delete(key) => self.0.delete(&key).await?,
            }
        }
        self.0.set_revision(revision).await?;
        Ok(true)
    }
}

/// 「[Opus 5.5] The same store, lent: names and what is said are kept in one, and each is」
/// 「[Opus 5.5] handed it.」
impl<R: Rows> Store for &Kept<R> {
    async fn get(&self, key: &str) -> Result<Option<Kv>, String> {
        (**self).get(key).await
    }

    async fn under(&self, prefix: &str) -> Result<Vec<(String, Kv)>, String> {
        (**self).under(prefix).await
    }

    async fn txn(&self, unchanged: &[(&str, i64)], ops: Vec<Op>) -> Result<bool, String> {
        (**self).txn(unchanged, ops).await
    }
}

/// 「[Opus 5.5] Where a key is kept in the Durable Object's storage: beside the revision.」
const KEY: &str = "kept:";
const REVISION: &str = "revision";

/// 「[Opus 5.5] A key's value, as the Durable Object's storage holds it.」
#[derive(serde::Serialize, serde::Deserialize)]
struct Held {
    /// 「[Opus 5.5] The value, in base64: storage keeps text compactly, and bytes as a list.」
    value: String,
    revision: i64,
    /// 「[Opus 5.6] When it is over (Row).」
    #[serde(default, skip_serializing_if = "Option::is_none")]
    until: Option<u64>,
}

impl Held {
    fn row(self, key: &str) -> Result<Row, String> {
        Ok(Row {
            value: unbase64(&self.value, key)?,
            revision: self.revision,
            until: self.until,
        })
    }
}

/// 「[Opus 5.6] How often C takes out what is over, in milliseconds: an hour.」
const TAKEN_OUT_EVERY: i64 = 3_600_000;

/// 「[Opus 5.5] The rows in the Durable Object's storage.」
pub struct InStorage(pub worker::Storage);

/// 「[Opus 5.6] Deletes each row that is over. How many, and whether one is left that ends.」
async fn without_over<R: Rows>(rows: &R, now: u64) -> Result<(usize, bool), String> {
    let mut out = 0;
    let mut ends = false;
    for (key, row) in rows.rows("").await? {
        if row.over(now) {
            rows.delete(&key).await?;
            out += 1;
        } else if row.until.is_some() {
            ends = true;
        }
    }
    Ok((out, ends))
}

impl InStorage {
    /// 「[Opus 5.6] Takes out every row that is over, and says how many. It is asked for again while a」
    /// 「[Opus 5.6] row is left that ends, so a C nothing is said to sleeps.」
    pub async fn take_out_over(&self) -> Result<usize, String> {
        let (out, ends) = without_over(self, now()).await?;
        if ends {
            self.ask_for_alarm().await?;
        }
        Ok(out)
    }

    async fn ask_for_alarm(&self) -> Result<(), String> {
        let asked = self.0.get_alarm().await;
        if asked.map_err(|e| format!("whether C wakes to take out what is over was not read: {e}"))?.is_some() {
            return Ok(());
        }
        self.0
            .set_alarm(TAKEN_OUT_EVERY)
            .await
            .map_err(|e| format!("C was not asked to wake to take out what is over: {e}"))
    }
}

impl Rows for InStorage {
    async fn row(&self, key: &str) -> Result<Option<Row>, String> {
        let held: Option<Held> = self
            .0
            .get(&format!("{KEY}{key}"))
            .await
            .map_err(|e| format!("{key} was not read: {e}"))?;
        held.map(|held| held.row(key)).transpose()
    }

    async fn rows(&self, prefix: &str) -> Result<Vec<(String, Row)>, String> {
        let at = format!("{KEY}{prefix}");
        let listed = self
            .0
            .list_with_options(worker::ListOptions::new().prefix(&at))
            .await
            .map_err(|e| format!("what is under {prefix} was not read: {e}"))?;
        let mut rows = Vec::new();
        for entry in listed.entries() {
            let pair: js_sys::Array = entry
                .map_err(|e| format!("what is under {prefix} was not read: {e:?}"))?
                .into();
            let key = pair.get(0).as_string().unwrap_or_default();
            let held: Held = serde_wasm_bindgen::from_value(pair.get(1))
                .map_err(|e| format!("{key} does not read: {e}"))?;
            let key = key.strip_prefix(KEY).unwrap_or(&key).to_string();
            let row = held.row(&key)?;
            rows.push((key, row));
        }
        Ok(rows)
    }

    async fn put(&self, key: &str, row: Row) -> Result<(), String> {
        use base64::Engine;
        if row.until.is_some() {
            self.ask_for_alarm().await?;
        }
        let held = Held {
            value: base64::engine::general_purpose::STANDARD.encode(&row.value),
            revision: row.revision,
            until: row.until,
        };
        self.0
            .put(&format!("{KEY}{key}"), held)
            .await
            .map_err(|e| format!("{key} was not kept: {e}"))
    }

    async fn delete(&self, key: &str) -> Result<(), String> {
        self.0
            .delete(&format!("{KEY}{key}"))
            .await
            .map(|_| ())
            .map_err(|e| format!("{key} was not let go of: {e}"))
    }

    async fn revision(&self) -> Result<i64, String> {
        let at: Option<i64> = self
            .0
            .get(REVISION)
            .await
            .map_err(|e| format!("C's revision was not read: {e}"))?;
        Ok(at.unwrap_or(0))
    }

    async fn set_revision(&self, revision: i64) -> Result<(), String> {
        self.0
            .put(REVISION, revision)
            .await
            .map_err(|e| format!("C's revision was not kept: {e}"))
    }
}

fn unbase64(value: &str, key: &str) -> Result<Vec<u8>, String> {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD
        .decode(value)
        .map_err(|e| format!("{key} is not kept as base64: {e}"))
}

#[cfg(test)]
pub(crate) mod tests {
    use std::cell::RefCell;
    use std::collections::BTreeMap;

    use laye_said::{Op, Stays, Store};
    use wasm_bindgen_test::wasm_bindgen_test;

    use super::{Kept, Row, Rows, now, without_over};

    /// 「[Opus 5.5] Rows in memory: what the store's own rules are proven against, where」
    /// 「[Opus 5.5] no Durable Object runs.」
    #[derive(Default)]
    pub(crate) struct Held {
        rows: RefCell<BTreeMap<String, Row>>,
        revision: RefCell<i64>,
    }

    impl Rows for Held {
        async fn row(&self, key: &str) -> Result<Option<Row>, String> {
            Ok(self.rows.borrow().get(key).cloned())
        }
        async fn rows(&self, prefix: &str) -> Result<Vec<(String, Row)>, String> {
            Ok(self
                .rows
                .borrow()
                .iter()
                .filter(|(k, _)| k.starts_with(prefix))
                .map(|(k, row)| (k.clone(), row.clone()))
                .collect())
        }
        async fn put(&self, key: &str, row: Row) -> Result<(), String> {
            self.rows.borrow_mut().insert(key.to_string(), row);
            Ok(())
        }
        async fn delete(&self, key: &str) -> Result<(), String> {
            self.rows.borrow_mut().remove(key);
            Ok(())
        }
        async fn revision(&self) -> Result<i64, String> {
            Ok(*self.revision.borrow())
        }
        async fn set_revision(&self, revision: i64) -> Result<(), String> {
            *self.revision.borrow_mut() = revision;
            Ok(())
        }
    }

    fn put(key: &str, value: &str) -> Op {
        Op::Put(key.to_string(), value.as_bytes().to_vec(), Stays::UntilTakenOut)
    }

    // "if we want to keep things longer that is an intentional act, not something the system should decide to just linger on."
    #[wasm_bindgen_test]
    async fn a_row_that_is_over_is_not_there() {
        let kept = Kept(Held::default());
        let over = Op::Put("/seen/one".into(), b"1".to_vec(), Stays::For(0));
        let stands = Op::Put("/seen/two".into(), b"2".to_vec(), Stays::For(60));
        assert!(kept.txn(&[], vec![over, stands]).await.unwrap());
        assert!(kept.get("/seen/one").await.unwrap().is_none());
        assert_eq!(kept.get("/seen/two").await.unwrap().unwrap().value, b"2");
        assert_eq!(kept.under("/seen/").await.unwrap().len(), 1);
        // 「[Opus 5.6] The alarm takes out that one alone, and is asked for again while one is left that ends.」
        assert_eq!(without_over(&kept.0, now()).await.unwrap(), (1, true));
        assert_eq!(without_over(&kept.0, now() + 61).await.unwrap(), (1, false));
        // 「[Opus 5.6] It is written as a key nothing is kept at.」
        assert!(kept.txn(&[("/seen/one", 0)], vec![put("/seen/one", "again")]).await.unwrap());
        assert_eq!(kept.get("/seen/one").await.unwrap().unwrap().value, b"again");
    }

    // "can't we have it work in a way that we dont need to build the same parser twice?"
    // 「[Opus 5.5] A transaction is done only while what it compares is at the revision it」
    // 「[Opus 5.5] names, 0 for a key not kept, as etcd does it.」
    #[wasm_bindgen_test]
    async fn a_transaction_is_done_only_while_nothing_moved() {
        let kept = Kept(Held::default());
        assert!(kept.txn(&[("/names/slate", 0)], vec![put("/names/slate", "a")]).await.unwrap());
        let one = kept.get("/names/slate").await.unwrap().unwrap();
        assert_eq!((one.value.as_slice(), one.mod_revision), (&b"a"[..], 1));

        // 「[Opus 5.5] Taken again as if nothing were kept there: refused, and nothing written.」
        assert!(!kept.txn(&[("/names/slate", 0)], vec![put("/names/slate", "b")]).await.unwrap());
        assert_eq!(kept.get("/names/slate").await.unwrap().unwrap().value, b"a");

        // 「[Opus 5.5] At the revision it was read at: done, at the next revision.」
        assert!(kept.txn(&[("/names/slate", 1)], vec![put("/names/slate", "b")]).await.unwrap());
        let two = kept.get("/names/slate").await.unwrap().unwrap();
        assert_eq!((two.value.as_slice(), two.mod_revision), (&b"b"[..], 2));

        assert!(kept.txn(&[], vec![Op::Delete("/names/slate".into())]).await.unwrap());
        assert!(kept.get("/names/slate").await.unwrap().is_none());
    }

    // 「[Opus 5.5] What is under a prefix is every key that starts with it, and nothing next to it.」
    #[wasm_bindgen_test]
    async fn under_a_prefix_is_what_starts_with_it() {
        let kept = Kept(Held::default());
        kept.txn(
            &[],
            vec![put("/news/a", "1"), put("/news/b", "2"), put("/news0", "x"), put("/names/a", "y")],
        )
        .await
        .unwrap();
        let under: Vec<String> = kept
            .under("/news/")
            .await
            .unwrap()
            .into_iter()
            .map(|(k, _)| k)
            .collect();
        assert_eq!(under, vec!["/news/a", "/news/b"]);
    }
}
