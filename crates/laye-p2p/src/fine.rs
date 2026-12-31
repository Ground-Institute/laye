use laye_me::line::{NONCE, sealed};

/// 「[Opus 5.6] What `says` writes for the key a passkey's seed gives, signed with it. Empty on a seed that gives」
/// 「[Opus 5.6] none, and on a nonce that is not one.」
pub fn signed(seed: &[u8], nonce: &[u8], says: impl Fn(&str, &[u8; NONCE]) -> Vec<u8>) -> Vec<u8> {
    let (Some(key), Ok(nonce)) = (crate::didkey::keypair_from_seed(seed), nonce.try_into()) else {
        return Vec::new();
    };
    let said = says(&crate::didkey::encode(&key.public().to_bytes()), nonce);
    match key.sign(&said).try_into() {
        Ok(signature) => sealed(&signature, &said),
        Err(_) => Vec::new(),
    }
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
        let said = signed(&seed, &[7; NONCE], line);
        assert_eq!(is_said(&said, &bob, |nonce| line(&bob, nonce)), Ok(()));
        assert!(signed(&[4; 31], &[7; NONCE], line).is_empty());
        assert!(signed(&seed, &[7; 11], line).is_empty());
    }
}
