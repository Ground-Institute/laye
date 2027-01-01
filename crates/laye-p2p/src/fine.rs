use laye_me::line::{NONCE, sealed};
use sacred_error::Severity;

use crate::error::{Result, build};

/// 「[Opus 5.6] What `says` writes for the key a passkey's seed gives, signed with it. Why not on a seed that」
/// 「[Opus 5.6] gives none, and on a nonce that is not one.」
pub fn signed(seed: &[u8], nonce: &[u8], says: impl Fn(&str, &[u8; NONCE]) -> Vec<u8>) -> Result<Vec<u8>> {
    let not = |why: String| build(Severity::Error, "laye-p2p", "fine", "a line was not signed", why);
    let key = crate::didkey::keypair_from_seed(seed)?;
    let nonce = nonce.try_into().map_err(|e| not(format!("a nonce is {NONCE} bytes, and this is {}: {e}", nonce.len())))?;
    let said = says(&crate::didkey::encode(&key.public().to_bytes()), nonce);
    let signature = key.sign(&said);
    let signature = signature.as_slice().try_into().map_err(|e| not(format!("the signature is {} bytes: {e}", signature.len())))?;
    Ok(sealed(signature, &said))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use laye_me::line::{Line, is_said};

    use super::*;

    #[test]
    fn what_a_passkey_signs_is_what_laye_holds_it_to() {
        let (seed, aud, sub) = ([4; 32], crate::didkey::encode(&[5; 32]), crate::didkey::encode(&[6; 32]));
        let bob = crate::didkey::encode(&crate::didkey::keypair_from_seed(&seed).unwrap().public().to_bytes());
        let line = |iss: &str, nonce: &[u8; NONCE]| Line { aud: &aud, cmd: "/read", sub: &sub, iss }.to_sign(nonce);
        let said = signed(&seed, &[7; NONCE], line).unwrap();
        assert_eq!(is_said(&said, &bob, |nonce| line(&bob, nonce)), Ok(()));
        assert!(signed(&[4; 31], &[7; NONCE], line).err().is_some());
        assert!(signed(&seed, &[7; 11], line).err().is_some());
    }
}
