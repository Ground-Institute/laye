//! 「[Opus 5.6] An agent's first line: who lets it in is read of it, by itself. Every chain of lines that is of」
//! 「[Opus 5.6] it begins with this one.」

// "but we interop with UCAN with our DSL"

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use laye_me::line::{Line, NotSaid, is_said};

use crate::governance::say;

/// 「[Opus 5.6] Nothing where `ucan` is `person` is read of `agent` by `agent`, signed by `agent`. Else why not.」
pub fn check(ucan: &str, person: &str, agent: &str) -> Result<(), String> {
    let sealed = STANDARD
        .decode(ucan)
        .map_err(|e| say("the-ucan-is-not-base64", &[("error", &e.to_string())]))?;
    let first = Line { aud: person, cmd: "/read", sub: agent, iss: agent };
    is_said(&sealed, agent, |nonce| first.to_sign(nonce)).map_err(|not| match not {
        NotSaid::Another => say("the-ucan-is-another-line", &[("person", person), ("agent", agent)]),
        NotSaid::NotSigned(error) => say("the-ucan-is-not-signed-by", &[("agent", agent), ("error", &error)]),
    })
}
