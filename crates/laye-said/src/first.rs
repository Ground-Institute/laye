//! 「[Opus 5.6] An agent's first line: who lets it in is read of it, by itself. Every chain of lines that is of」
//! 「[Opus 5.6] it begins with this one.」

// "but we interop with UCAN with our DSL"

use crate::{Result, broke};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use laye_me::line::{Line, NotSaid, is_said};

use crate::governance::say;

/// 「[Opus 5.6] Nothing where `sealed` is `person` is read of `agent` by `agent`, signed by `agent`. Else why not.」
pub fn says(sealed: &[u8], person: &str, agent: &str) -> core::result::Result<(), NotSaid> {
    let first = Line { aud: person, cmd: "/read", sub: agent, iss: agent };
    is_said(sealed, agent, |nonce| first.to_sign(nonce))
}

/// 「[Opus 5.6] The same, of the line as it came.」
pub fn check(ucan: &str, person: &str, agent: &str) -> Result<()> {
    let sealed = STANDARD
        .decode(ucan)
        .map_err(|e| broke(say("the-ucan-is-not-base64", &[("error", &e.to_string())])))?;
    says(&sealed, person, agent).map_err(|not| broke(match not {
        NotSaid::Another => say("the-ucan-is-another-line", &[("person", person), ("agent", agent)]),
        NotSaid::NotSigned(error) => say("the-ucan-is-not-signed-by", &[("agent", agent), ("error", &error)]),
    }))
}
