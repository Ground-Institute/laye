// "so comms stay online, even when working on a QNTX heavily"
// "3. yes, C is reliable"

//! 「[Opus 5.5] What C keeps of what is said, in its Durable Object: keys, their values, and」
//! 「[Opus 5.5] the revision each was last written at, as etcd keeps them for laye-front. So」
//! 「[Opus 5.5] laye-said's collections run here as they run there (laye PLAN P2P2A2A_006).」

use laye_said::{Kv, Op, Store};

/// 「[Opus 5.5] The rows C keeps, one per key, and the store's revision.」
#[allow(async_fn_in_trait)]
pub trait Rows {
    /// 「[Opus 5.5] The key's value and the revision it was last written at.」
    async fn row(&self, key: &str) -> Result<Option<(Vec<u8>, i64)>, String>;
    /// 「[Opus 5.5] Every row whose key starts with `prefix`, in key order.」
    async fn rows(&self, prefix: &str) -> Result<Vec<(String, Vec<u8>, i64)>, String>;
    async fn put(&self, key: &str, value: &[u8], revision: i64) -> Result<(), String>;
    async fn delete(&self, key: &str) -> Result<(), String>;
    /// 「[Opus 5.5] The revision the store was last written at; 0 before anything was.」
    async fn revision(&self) -> Result<i64, String>;
    async fn set_revision(&self, revision: i64) -> Result<(), String>;
}

/// 「[Opus 5.5] Rows kept as etcd keeps keys: each write of a transaction at one revision,」
/// 「[Opus 5.5] one past the last, and a transaction done only while what it compares holds.」
pub struct Kept<R: Rows>(pub R);

impl<R: Rows> Store for Kept<R> {
    async fn get(&self, key: &str) -> Result<Option<Kv>, String> {
        Ok(self.0.row(key).await?.map(|(value, mod_revision)| Kv {
            value,
            mod_revision,
        }))
    }

    async fn under(&self, prefix: &str) -> Result<Vec<(String, Kv)>, String> {
        Ok(self
            .0
            .rows(prefix)
            .await?
            .into_iter()
            .map(|(key, value, mod_revision)| {
                (
                    key,
                    Kv {
                        value,
                        mod_revision,
                    },
                )
            })
            .collect())
    }

    async fn txn(&self, unchanged: &[(&str, i64)], ops: Vec<Op>) -> Result<bool, String> {
        // 「[Opus 5.5] A Durable Object takes no other request while its storage is asked:」
        // 「[Opus 5.5] the comparing and the writing are one.」
        for (key, at) in unchanged {
            let now = self.0.row(key).await?.map_or(0, |(_, revision)| revision);
            if now != *at {
                return Ok(false);
            }
        }
        let revision = self.0.revision().await? + 1;
        for op in ops {
            match op {
                Op::Put(key, value) => self.0.put(&key, &value, revision).await?,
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
}

/// 「[Opus 5.5] The rows in the Durable Object's storage.」
pub struct InStorage(pub worker::Storage);

impl Rows for InStorage {
    async fn row(&self, key: &str) -> Result<Option<(Vec<u8>, i64)>, String> {
        let held: Option<Held> = self
            .0
            .get(&format!("{KEY}{key}"))
            .await
            .map_err(|e| format!("{key} was not read: {e}"))?;
        held.map(|h| Ok((unbase64(&h.value, key)?, h.revision)))
            .transpose()
    }

    async fn rows(&self, prefix: &str) -> Result<Vec<(String, Vec<u8>, i64)>, String> {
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
            let value = unbase64(&held.value, &key)?;
            rows.push((key, value, held.revision));
        }
        Ok(rows)
    }

    async fn put(&self, key: &str, value: &[u8], revision: i64) -> Result<(), String> {
        use base64::Engine;
        let held = Held {
            value: base64::engine::general_purpose::STANDARD.encode(value),
            revision,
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

    use laye_said::{Op, Store};
    use wasm_bindgen_test::wasm_bindgen_test;

    use super::{Kept, Rows};

    /// 「[Opus 5.5] Rows in memory: what the store's own rules are proven against, where」
    /// 「[Opus 5.5] no Durable Object runs.」
    #[derive(Default)]
    pub(crate) struct Held {
        rows: RefCell<BTreeMap<String, (Vec<u8>, i64)>>,
        revision: RefCell<i64>,
    }

    impl Rows for Held {
        async fn row(&self, key: &str) -> Result<Option<(Vec<u8>, i64)>, String> {
            Ok(self.rows.borrow().get(key).cloned())
        }
        async fn rows(&self, prefix: &str) -> Result<Vec<(String, Vec<u8>, i64)>, String> {
            Ok(self
                .rows
                .borrow()
                .iter()
                .filter(|(k, _)| k.starts_with(prefix))
                .map(|(k, (v, r))| (k.clone(), v.clone(), *r))
                .collect())
        }
        async fn put(&self, key: &str, value: &[u8], revision: i64) -> Result<(), String> {
            self.rows
                .borrow_mut()
                .insert(key.to_string(), (value.to_vec(), revision));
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
        Op::Put(key.to_string(), value.as_bytes().to_vec())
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
