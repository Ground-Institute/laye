// "Just use NATS"

//! 「[Fable 5.2] What a person releases to an agent is put on NATS under that agent's own key,」
//! 「[Fable 5.2] where it waits on each of the person's machines until the agent has it. From」
//! 「[Fable 5.2] 2026-12-08 to 2026-12-17 what was released reached no window on l, and nothing」
//! 「[Fable 5.2] said so: it was looked up by name on the machine it came to.」

use std::collections::HashSet;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use async_nats::jetstream::{self, stream};
use laye_me::Keypair;
use laye_said::Store;
use laye_said::collected::{NEWS, News, ON_THE_ROW};
use serde::Deserialize;

/// 「[Fable 5.2] Where everything said to an agent is kept, and what each is said under.」
pub const STREAM: &str = "SAID";
const SAID_TO: &str = "said.";

/// 「[Fable 5.2] Where this laye's NATS is, as it reaches it: nats://127.0.0.1:4222.」
#[derive(Clone, Debug, Deserialize)]
pub struct NatsAt {
    pub at: String,
    /// 「[Fable 5.2] How many of the person's machines each thing said stands on.」
    pub replicas: usize,
}

/// 「[Fable 5.2] What is said to the agent `did` is said under its key: `said.z6Mk…`.」
pub fn said_to(did: &str) -> Option<String> {
    let key = did.strip_prefix("did:key:")?;
    (!key.is_empty() && key.bytes().all(|b| b.is_ascii_alphanumeric()))
        .then(|| format!("{SAID_TO}{key}"))
}

/// 「[Fable 5.2] laye's own key, as NATS writes an ed25519 key: base32 of its kind, the key and」
/// 「[Fable 5.2] its crc16. No password is kept for NATS.」
pub fn as_nats_writes_it(public: &[u8; 32]) -> String {
    const OF_A_USER: u8 = 20 << 3;
    let mut raw = vec![OF_A_USER];
    raw.extend_from_slice(public);
    let crc = raw.iter().fold(0u16, |crc, b| {
        (0..8).fold(crc ^ (u16::from(*b) << 8), |crc, _| {
            if crc & 0x8000 == 0 {
                crc << 1
            } else {
                (crc << 1) ^ 0x1021
            }
        })
    });
    raw.extend_from_slice(&crc.to_le_bytes());
    let mut out = String::new();
    let (mut held, mut bits) = (0u32, 0u32);
    for b in raw {
        held = (held << 8) | u32::from(b);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(letter(held >> bits));
        }
        held &= (1 << bits) - 1;
    }
    if bits > 0 {
        out.push(letter(held << (5 - bits)));
    }
    out
}

fn letter(five: u32) -> char {
    let five = u8::try_from(five & 31).unwrap_or_default();
    char::from(if five < 26 { b'A' + five } else { b'2' + five - 26 })
}

/// 「[Fable 5.2] laye's link to its NATS.」
pub struct Carrier {
    client: async_nats::Client,
    js: jetstream::Context,
    replicas: usize,
    /// 「[Fable 5.2] The news this laye put there. NATS keeps one of each id, so a laye that」
    /// 「[Fable 5.2] starts again, or another of the person's, puts nothing there twice.」
    put: Mutex<HashSet<String>>,
}

impl Carrier {
    /// 「[Fable 5.2] NATS is dialed beside what laye answers, again until it answers.」
    pub async fn new(at: &NatsAt, key: &Keypair) -> Result<Self, String> {
        let public = key
            .public()
            .try_into_ed25519()
            .map_err(|e| format!("laye's key is not an ed25519 key: {e}"))?
            .to_bytes();
        let named = as_nats_writes_it(&public);
        let key = key.clone();
        let client = async_nats::ConnectOptions::with_auth_callback(move |nonce| {
            let (key, named) = (key.clone(), named.clone());
            async move {
                let mut auth = async_nats::Auth::new();
                auth.nkey = Some(named);
                auth.signature = Some(key.sign(&nonce).map_err(async_nats::AuthError::new)?);
                Ok(auth)
            }
        })
        .name("laye")
        .retry_on_initial_connect()
        .connect(&at.at)
        .await
        .map_err(|e| format!("{} is nowhere to reach NATS at: {e}", at.at))?;
        let mut js = jetstream::new(client.clone());
        js.set_timeout(Duration::from_secs(5));
        Ok(Self {
            client,
            js,
            replicas: at.replicas,
            put: Mutex::new(HashSet::new()),
        })
    }

    pub fn jetstream(&self) -> &jetstream::Context {
        &self.js
    }

    async fn stream(&self) -> Result<(), String> {
        let stands_for = Duration::from_secs(ON_THE_ROW);
        self.js
            .create_or_update_stream(stream::Config {
                name: STREAM.into(),
                subjects: vec![format!("{SAID_TO}*")],
                retention: stream::RetentionPolicy::WorkQueue,
                storage: stream::StorageType::File,
                num_replicas: self.replicas,
                max_age: stands_for,
                duplicate_window: stands_for,
                ..stream::Config::default()
            })
            .await
            .map(|_| ())
            .map_err(|e| format!("NATS does not keep what is said: {e}"))
    }

    /// 「[Fable 5.2] Each release on the person's row that NATS has not been handed is handed it,」
    /// 「[Fable 5.2] whichever laye let it go: any of them can carry it. Why each was not.」
    pub async fn carry<S: Store>(&self, kept: &S, now: u64) -> Vec<String> {
        let all = match kept.under(NEWS).await {
            Ok(all) => all,
            Err(why) => return vec![why],
        };
        let mut news: Vec<News> = all
            .iter()
            .filter_map(|(_, kv)| serde_json::from_slice(&kv.value).ok())
            .filter(|n: &News| !n.node && n.until > now)
            .collect();
        {
            let mut put = self.put.lock().unwrap_or_else(PoisonError::into_inner);
            put.retain(|id| news.iter().any(|n| n.id == *id));
            news.retain(|n| !put.contains(&n.id));
        }
        if news.is_empty() {
            return Vec::new();
        }
        if let Err(why) = self.stream().await {
            return vec![format!("{why} ({})", self.client.connection_state())];
        }
        let mut failed = Vec::new();
        for one in news {
            let Some(under) = said_to(&one.did) else {
                failed.push(format!("{}: {} is no key to say it under", one.to, one.did));
                continue;
            };
            let mut headers = async_nats::HeaderMap::new();
            headers.insert("Nats-Msg-Id", one.id.as_str());
            let body = one.detail().to_string();
            let kept = match self.js.publish_with_headers(under, headers, body.into()).await {
                Ok(taken) => taken.await.map(|_| ()).map_err(|e| e.to_string()),
                Err(e) => Err(e.to_string()),
            };
            match kept {
                Ok(()) => {
                    eprintln!("laye-front: {} for {} is on NATS", one.id, one.to);
                    self.put
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .insert(one.id);
                }
                Err(why) => failed.push(format!("{} for {}: {why}", one.id, one.to)),
            }
        }
        failed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_is_written_as_nats_writes_it() {
        // 「[Fable 5.2] RFC 8032's first test key.」
        let public: [u8; 32] = [
            0xd7, 0x5a, 0x98, 0x01, 0x82, 0xb1, 0x0a, 0xb7, 0xd5, 0x4b, 0xfe, 0xd3, 0xc9, 0x64,
            0x07, 0x3a, 0x0e, 0xe1, 0x72, 0xf3, 0xda, 0xa6, 0x23, 0x25, 0xaf, 0x02, 0x1a, 0x68,
            0xf7, 0x07, 0x51, 0x1a,
        ];
        assert_eq!(as_nats_writes_it(&public), "UDLVVGABQKYQVN6VJP7NHSLEA45A5YLS6PNKMIZFV4BBU2HXA5IRUVAL");
    }

    #[test]
    fn what_is_said_is_said_under_the_agents_key() {
        assert_eq!(said_to("did:key:z6MkA").as_deref(), Some("said.z6MkA"));
        assert_eq!(said_to("did:key:z6.*"), None, "a key names one agent");
        assert_eq!(said_to("Maria"), None, "a name is not a key");
    }
}
