//! laye-front <laye.toml>: laye in front of QNTX. Its settings are its own
//! file, apart from QNTX's am.toml; `laye.toml` in this crate is one.
//! Says who it is and where it listens, one JSON line on stdout. A failure is
//! one sacred-error JSON line on stderr.

use std::path::PathBuf;

use serde::Deserialize;

#[derive(Deserialize)]
struct File {
    listen: String,
    key: PathBuf,
    held: PathBuf,
    invitations: PathBuf,
    ceremony: String,
    public_origins: Vec<String>,
    // "that laye itself laye ground institue itself has its own pbt governing itself, and you can see it on github, and that is what verified means"
    /// 「[Fable 5.2] The routes that are root, while a laye still lists them. A laye that」
    /// 「[Fable 5.2] names none goes by the User ground names (`governed_by`, roots.rs).」
    #[serde(default)]
    root_identities: Vec<String>,
    binding_signers: Vec<String>,
    issuer: String,
    #[serde(default)]
    nodes: Vec<laye_front::Node>,
    qntx: Qntx,
    #[serde(default)]
    names: Option<laye_front::NamesAt>,
    #[serde(default)]
    passkeys: Option<laye_front::passkeys::PasskeysAt>,
    #[serde(default)]
    web: Option<std::path::PathBuf>,
    #[serde(default)]
    apns: Option<laye_front::apns::ApnsAt>,
    #[serde(default)]
    pack_nodes: Vec<String>,
    /// 「[Fable 5.2] Where each of pack_nodes takes what is released for its own agent: its」
    /// 「[Fable 5.2] did:key, and its origin as laye reaches it.」
    #[serde(default)]
    pack_at: std::collections::BTreeMap<String, String>,
    /// The file `ground laye json` wrote: what ground's pbt says of this laye.
    #[serde(default)]
    governed_by: Option<PathBuf>,
    /// "otherwise we roll over onto 08:00"
    /// 「[Opus 5.5] The person's zone, as the IANA names it (Europe/Amsterdam): a wake that」
    /// 「[Opus 5.5] would fall in their night, 00:00 to 08:00, wakes at their 08:00.」
    #[serde(default)]
    night_zone: Option<String>,
    // "a user setting in my mind"
    /// 「[Opus 5.6] How many hours what one agent says to another waits for the person. Without it, 8.」
    #[serde(default)]
    wait_hours: Option<u64>,
    /// 「[Opus 5.5] The node QNTX-Provenance runs on, told what is done to each Live Activity.」
    #[serde(default)]
    provenance: Option<laye_front::ProvenanceAt>,
    // "so comms stay online, even when working on a QNTX heavily"
    /// 「[Opus 5.5] C at its own name, https://c.sbvh.nl, asked first of names and what is」
    /// 「[Opus 5.5] said to them. None answers all of it here.」
    #[serde(default)]
    c: Option<String>,
    // "Just use NATS"
    /// 「[Fable 5.2] The person's NATS, which carries what is released to their agents.」
    #[serde(default)]
    nats: Option<laye_front::carried::NatsAt>,
    #[serde(default)]
    rns: Option<laye_front::asks_the_phone::RnsAt>,
    // "no, im saying, it sits next to it, as a 2nd dsn, and we still send to sentry if we cant send to the node"
    /// 「[Opus 5.5] Sentry's DSN, where laye's errors go when its node does not take them. None: the node alone.」
    #[serde(default)]
    sentry: Option<String>,
    /// 「[Claude] The file sacred-error keeps what the node did not take in, so a restart does not」
    /// 「[Claude] lose it: the next laye-front to start with it asks the node again. None: kept in memory.」
    #[serde(default)]
    errors_kept_in: Option<PathBuf>,
}

// "so what if that dsn is our own node, and it forwards?"
/// 「[Opus 5.5] The node laye stands in front of, as the DSN laye's errors go to: laye is who sends.」
fn errors_at(qntx: &str) -> String {
    let qntx = qntx.trim_end_matches('/');
    match qntx.split_once("://") {
        Some((scheme, host)) => format!("{scheme}://laye{}{host}/ix/sentry/1", '\u{40}'),
        None => String::new(),
    }
}

/// What ground's pbt says of this laye, read whole from the file ground wrote;
/// none when the settings name no such file.
fn governed(
    at: Option<&PathBuf>,
) -> Result<Option<laye_front::Governed>, Box<sacred_error::Error>> {
    let Some(at) = at else {
        return Ok(None);
    };
    let text = std::fs::read_to_string(at).map_err(|e| {
        laye_peer::error(
            "governed_by",
            "what ground says of laye does not read",
            format!("{}: {e}", at.display()),
        )
    })?;
    serde_json::from_str(&text).map(Some).map_err(|e| {
        laye_peer::error(
            "governed_by",
            "what ground says of laye is not what `ground laye json` writes",
            format!("{}: {e}", at.display()),
        )
    })
}

#[derive(Deserialize)]
struct Qntx {
    origin: String,
    did: String,
}

fn fail(error: &sacred_error::Error) -> ! {
    match serde_json::to_string(error) {
        Ok(line) => eprintln!("{line}"),
        Err(e) => eprintln!("{error:?}; and it did not serialize: {e}"),
    }
    std::process::exit(1)
}

fn settings() -> Result<File, Box<sacred_error::Error>> {
    let path = std::env::args().nth(1).ok_or_else(|| {
        laye_peer::error(
            "args",
            "laye-front was not told where its settings are",
            "laye-front <laye.toml>",
        )
    })?;
    let text = std::fs::read_to_string(&path).map_err(|e| {
        laye_peer::error(
            "settings",
            "laye's settings do not read",
            format!("{path}: {e}"),
        )
    })?;
    toml::from_str(&text).map_err(|e| {
        laye_peer::error(
            "settings",
            "laye's settings are not what laye takes",
            format!("{path}: {e}"),
        )
    })
}

#[tokio::main]
async fn main() {
    let file = settings().unwrap_or_else(|e| fail(&e));
    let _reporting = sacred_error::report::report(sacred_error::report::Reporting {
        node: errors_at(&file.qntx.origin),
        dsn: file.sentry.clone().unwrap_or_default(),
        environment: Some("laye-front".into()),
        keep_in: file.errors_kept_in.clone(),
        ..Default::default()
    })
    .unwrap_or_else(|why| {
        fail(&laye_peer::error(
            "sentry",
            "where laye's errors go is no DSN",
            why,
        ))
    });
    let listen = file.listen.parse().unwrap_or_else(|e| {
        fail(&laye_peer::error(
            "settings",
            "listen is not an address",
            format!("{}: {e}", file.listen),
        ))
    });
    let key = laye_peer::key_at(&file.key).unwrap_or_else(|e| fail(&e));
    let governed = governed(file.governed_by.as_ref()).unwrap_or_else(|e| fail(&e));
    if let Some(hours) = file.wait_hours
        && (hours == 0 || !laye_front::collected::keep_wait(hours * 3600))
    {
        fail(&laye_peer::error(
            "wait_hours",
            "wait_hours is not held",
            format!("{hours}: at least 1, and said once"),
        ));
    }
    if let Some(zone) = &file.night_zone {
        let night = zone.parse::<chrono_tz::Tz>().unwrap_or_else(|e| {
            fail(&laye_peer::error(
                "night_zone",
                "night_zone is no zone the IANA names",
                format!("{zone}: {e}"),
            ))
        });
        if !laye_front::collected::keep_night(night) {
            fail(&laye_peer::error(
                "night_zone",
                "the person's zone was held twice",
                zone.clone(),
            ));
        }
    }
    let (front, run) = laye_front::start(
        laye_front::Config {
            listen,
            qntx: file.qntx.origin.trim_end_matches('/').to_string(),
            qntx_did: file.qntx.did,
            public_origins: file
                .public_origins
                .iter()
                .map(|origin| origin.trim_end_matches('/').to_string())
                .collect(),
            held_at: file.held,
            root_identities: file.root_identities,
            binding_signers: file.binding_signers,
            issuer: file.issuer.trim_end_matches('/').to_string(),
            nodes: file.nodes,
            invitations_at: file.invitations,
            ceremony_at: file.ceremony.trim_end_matches('/').to_string(),
            names: file.names,
            passkeys: file.passkeys,
            web: file.web,
            apns: file.apns,
            pack_nodes: file.pack_nodes,
            pack_at: file
                .pack_at
                .into_iter()
                .map(|(did, origin)| (did, origin.trim_end_matches('/').to_string()))
                .collect(),
            governed,
            provenance: file.provenance.map(|at| laye_front::ProvenanceAt {
                origin: at.origin.trim_end_matches('/').to_string(),
                audience: at.audience,
            }),
            c: file.c,
            nats: file.nats,
            rns: file.rns,
        },
        key,
    )
    .await
    .unwrap_or_else(|e| fail(&e));
    println!(
        "{}",
        serde_json::json!({ "did": front.did, "listening": front.addr.to_string() })
    );
    if let Err(e) = run.await {
        fail(&laye_peer::error("run", "laye stopped", e.to_string()));
    }
}

#[cfg(test)]
mod tests {
    use super::errors_at;

    // "so what if that dsn is our own node, and it forwards?"
    /// 「[Opus 5.5] laye sends as laye, to the node it stands in front of.」
    #[test]
    fn laye_sends_as_laye_to_the_node_it_stands_in_front_of() {
        assert_eq!(
            errors_at("http://127.0.0.1:8770/"),
            format!("http://laye{}127.0.0.1:8770/ix/sentry/1", '\u{40}')
        );
        assert_eq!(errors_at("no origin"), "");
    }
}
