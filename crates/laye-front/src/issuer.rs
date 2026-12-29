//! Where QNTX's people log in: laye's screen, and the four addresses a node
//! that names laye as its primary asks (QNTX server/auth/login_elsewhere.go).

// "so laye owns login as well"
// "the lgin screen, you would be seeing laye"
// "and QNTX and a QNTX Node Namespaces, likewise delegate this out to laye"

use std::collections::HashMap;
use std::sync::Mutex;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64URL;
use serde::Deserialize;
use sha2::{Digest, Sha256};

use laye_me::SignedBinding;

use crate::invitations::{Account, Admitted, Invitation, Invitations};
use crate::roots::Roots;
use crate::signa;
use crate::{door, jwt};

/// A node that logs its people in at laye: its did:key, and where they are
/// sent back to.
#[derive(Debug, Clone, Deserialize)]
pub struct Node {
    pub did: String,
    pub back: String,
}

const ASSERTION: &str = "urn:ietf:params:oauth:client-assertion-type:jwt-bearer";
/// What QNTX takes as a token (internal/access TokenPrefix).
pub(crate) const TOKEN_PREFIX: &str = "qntx_";
const CHALLENGE_LIFE: u64 = 120;
const CODE_LIFE: u64 = 60;
const TOKEN_LIFE: u64 = 3600;
const MAX_ASSERTION_LIFE: u64 = 300;

struct Code {
    node: String,
    back: String,
    challenge: String,
    identity: String,
    level: &'static str,
    did: String,
    until: u64,
}

struct Token {
    node: String,
    identity: String,
    level: &'static str,
    did: String,
    until: u64,
}

/// QNTX's levels (internal/access): a root, or somebody a root invited.
pub(crate) const ROOT: &str = "ROOT";
pub(crate) const USER: &str = "USER";

#[derive(Default)]
pub(crate) struct Issued {
    challenges: Mutex<HashMap<String, u64>>,
    codes: Mutex<HashMap<String, Code>>,
    tokens: Mutex<HashMap<String, Token>>,
    assertions: Mutex<HashMap<String, u64>>,
}

/// An answer: status, content type, body.
pub(crate) type Said = (u16, &'static str, String);

/// 「[Fable 5.2] A `Said` of this kind sends the browser on: its text is the address.」
pub(crate) const SENT_ON: &str = "sent on";
/// 「[Fable 5.2] The sign-in screen's path at laye's own name.」
pub(crate) const SCREEN: &str = "/signin";

pub(crate) fn json(status: u16, value: serde_json::Value) -> Said {
    (status, "application/json", value.to_string())
}

pub(crate) fn refused(status: u16, error: &str, why: impl Into<String>) -> Said {
    json(
        status,
        serde_json::json!({ "error": error, "error_description": why.into() }),
    )
}

pub(crate) fn random_hex(n: usize) -> String {
    (0..n)
        .map(|_| format!("{:02x}", rand::random::<u8>()))
        .collect()
}

pub(crate) fn hash(s: &str) -> String {
    Sha256::digest(s.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// A form or a query, decoded.
pub(crate) fn form(s: &str) -> HashMap<String, String> {
    s.split('&')
        .filter_map(|pair| {
            let (k, v) = pair.split_once('=')?;
            Some((decode(k), decode(v)))
        })
        .collect()
}

pub(crate) fn decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while let Some(&b) = bytes.get(i) {
        match b {
            b'+' => out.push(b' '),
            b'%' => {
                let hex = bytes
                    .get(i + 1..i + 3)
                    .and_then(|h| std::str::from_utf8(h).ok())
                    .and_then(|h| u8::from_str_radix(h, 16).ok());
                match hex {
                    Some(byte) => {
                        out.push(byte);
                        i += 2;
                    }
                    None => out.push(b'%'),
                }
            }
            _ => out.push(b),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub(crate) fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

pub(crate) struct Laye<'a> {
    pub issuer: &'a str,
    pub did: &'a str,
    pub nodes: &'a [Node],
    pub roots: &'a Roots,
    pub signers: &'a [String],
    pub issued: &'a Issued,
    pub invitations: &'a Invitations,
    /// Where an account proves itself: the provider ceremony's origin.
    pub ceremony: &'a str,
    /// 「[Fable 5.2] The node this laye stands in front of, by its did:key.」
    pub in_front_of: &'a str,
    pub now: u64,
}

impl Laye<'_> {
    pub(crate) fn metadata(&self) -> Said {
        json(
            200,
            serde_json::json!({
                "issuer": self.issuer,
                "did": self.did,
                "authorization_endpoint": format!("{}/auth/authorize", self.issuer),
                "token_endpoint": format!("{}/auth/token", self.issuer),
                "introspection_endpoint": format!("{}/auth/introspect", self.issuer),
                "response_types_supported": ["code"],
                // A connector, claude.ai or ChatGPT, is handed a refresh
                // token, and presents its secret (connectors.rs).
                "grant_types_supported": ["authorization_code", "refresh_token"],
                // 「[Fable 5.2] "none" and the document: a connector laye keeps by the id it」
                // 「[Fable 5.2] names itself with is asked for no secret (connectors.rs, arrives).」
                // 「[Fable 5.2] laye reads no document: it takes the ids it keeps and no other.」
                "token_endpoint_auth_methods_supported": ["private_key_jwt", "client_secret_basic", "client_secret_post", "none"],
                "client_id_metadata_document_supported": true,
                "code_challenge_methods_supported": ["S256"],
            }),
        )
    }

    // "laye owns identity, laye owns login, laye owns A2A"
    //
    /// 「[Fable 5.2] What a connector added at laye's own name is told of the address it was」
    /// 「[Fable 5.2] added by, `/mcp` or `/mcp/<namespace>`: that address, and that it signs in here.」
    pub(crate) fn its_address(&self, at: &str) -> Said {
        json(
            200,
            serde_json::json!({
                "resource": format!("{}{at}", self.issuer),
                "authorization_servers": [self.issuer],
                "bearer_methods_supported": ["header"],
            }),
        )
    }

    /// The node a journey names, when laye knows it and it asks to be sent
    /// back where it is known to be.
    fn node_of(&self, asked: &HashMap<String, String>) -> Result<&Node, String> {
        let client = asked
            .get("client_id")
            .map(String::as_str)
            .unwrap_or_default();
        let back = asked
            .get("redirect_uri")
            .map(String::as_str)
            .unwrap_or_default();
        let node = self
            .nodes
            .iter()
            .find(|n| n.did == client)
            .ok_or_else(|| laye_said::governance::say("laye-logs-nobody-in-for", &[("client", &format!("{:?}", client))]))?;
        if node.back != back {
            return Err(laye_said::governance::say("is-sent-back-to-not", &[("client", client), ("back", &node.back.to_string()), ("back2", back)]));
        }
        Ok(node)
    }

    /// laye's login screen.
    pub(crate) fn authorize(&self, query: &str) -> Said {
        let asked = form(query);
        if let Err(why) = self.node_of(&asked) {
            return refused(400, "invalid_client", why);
        }
        let s256 = asked.get("code_challenge_method").map(String::as_str) == Some("S256");
        let has_challenge = asked.get("code_challenge").is_some_and(|c| !c.is_empty());
        if !s256 || !has_challenge {
            return refused(400, "invalid_request", laye_said::governance::say("laye-takes-a-code-challenge-s256", &[]));
        }
        self.screen(query)
    }

    /// Where the provider ceremony sends somebody back to: the same screen,
    /// with the journey the browser kept.
    pub(crate) fn back(&self, query: &str) -> Said {
        self.screen(query)
    }

    // "the frontend needs to be separated from the api, or server"
    // "i should be able to edit the login screen easily"
    /// 「[Fable 5.2] The sign-in screen is laye's page's (Ground-Institute/laye.ground.institute,」
    /// 「[Fable 5.2] invitation/signin.html), at laye's own name. laye sends the browser there with」
    /// 「[Fable 5.2] what it was asked, and holds no screen.」
    pub(crate) fn screen(&self, query: &str) -> Said {
        let at = self.issuer.trim_end_matches('/');
        let to = if query.is_empty() {
            format!("{at}{SCREEN}")
        } else {
            format!("{at}{SCREEN}?{query}")
        };
        (302, SENT_ON, to)
    }

    /// 「[Fable 5.2] Where an account proves itself, as the screen asks it.」
    pub(crate) fn proven_at(&self) -> Said {
        json(200, serde_json::json!({ "ceremony": self.ceremony }))
    }

    pub(crate) fn challenge(&self) -> Said {
        let challenge = B64URL.encode(rand::random::<[u8; 32]>());
        let mut held = self
            .issued
            .challenges
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        held.retain(|_, until| *until > self.now);
        held.insert(challenge.clone(), self.now + CHALLENGE_LIFE);
        json(200, serde_json::json!({ "challenge": challenge }))
    }

    /// Who a key is: the challenge laye issued, signed by the key, and the
    /// account the key is bound to, a root or one a root invited. The
    /// challenge is spent.
    pub(crate) fn proven(&self, body: &[u8]) -> Result<(door::Login, String, &'static str), Said> {
        let Ok(presented) = serde_json::from_slice::<door::Login>(body) else {
            return Err(refused(400, "invalid_request", laye_said::governance::say("the-login-does-not-read-2", &[])));
        };
        let fresh = self
            .issued
            .challenges
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(&presented.challenge)
            .is_some_and(|until| until > self.now);
        if !fresh {
            return Err(refused(
                401,
                "invalid_request",
                laye_said::governance::say("laye-issued-no-such-challenge-or-it", &[]),
            ));
        }
        match self.who_logs_in(&presented) {
            Ok((identity, level)) => Ok((presented, identity, level)),
            Err(why) => Err(refused(403, "access_denied", why)),
        }
    }

    /// A login on laye's screen: the challenge laye issued, signed by a root,
    /// and the journey the node started. Answered with where to go back to.
    pub(crate) fn login(&self, body: &[u8]) -> Said {
        #[derive(Deserialize)]
        struct Journey {
            authorize: String,
        }
        let Ok(journey) = serde_json::from_slice::<Journey>(body) else {
            return refused(400, "invalid_request", laye_said::governance::say("the-login-does-not-read-2", &[]));
        };
        let (presented, identity, level) = match self.proven(body) {
            Ok(proven) => proven,
            Err(refusal) => return refusal,
        };
        let asked = form(&journey.authorize);
        let node = match self.node_of(&asked) {
            Ok(node) => node.clone(),
            Err(why) => return refused(400, "invalid_client", why),
        };
        let code = random_hex(32);
        self.issued
            .codes
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .insert(
                code.clone(),
                Code {
                    node: node.did,
                    back: node.back.clone(),
                    challenge: asked.get("code_challenge").cloned().unwrap_or_default(),
                    identity,
                    level,
                    did: presented.did,
                    until: self.now + CODE_LIFE,
                },
            );
        let state = asked.get("state").cloned().unwrap_or_default();
        json(
            200,
            serde_json::json!({
                "redirect": format!("{}?code={}&state={}", node.back, encode(&code), encode(&state)),
            }),
        )
    }

    /// The node asking is the node it says, signing as its own key for laye's
    /// token address, once.
    pub(crate) fn node_asking(&self, asked: &HashMap<String, String>) -> Result<String, String> {
        if asked.get("client_assertion_type").map(String::as_str) != Some(ASSERTION) {
            return Err(laye_said::governance::say("a-node-asks-by-signing-as-its", &[]));
        }
        let assertion = asked
            .get("client_assertion")
            .map(String::as_str)
            .unwrap_or_default();
        let claims = jwt::read(assertion).map_err(|e| e.to_string())?;
        let client = asked
            .get("client_id")
            .map(String::as_str)
            .unwrap_or_default();
        if claims.iss != client || claims.sub != client {
            return Err(laye_said::governance::say("the-assertion-is-s-about-and-the", &[("iss", &claims.iss.to_string()), ("sub", &claims.sub.to_string()), ("client", client)]));
        }
        if !self.nodes.iter().any(|n| n.did == client) {
            return Err(laye_said::governance::say("laye-knows-no-node", &[("client", client)]));
        }
        let token_address = format!("{}/auth/token", self.issuer);
        if !claims.aud.contains(&token_address) {
            return Err(laye_said::governance::say("the-assertion-is-for-not", &[("aud", &format!("{:?}", claims.aud)), ("token-address", &token_address.to_string())]));
        }
        if claims.exp <= self.now || claims.exp > self.now + MAX_ASSERTION_LIFE {
            return Err(laye_said::governance::say("the-assertion-is-out-of-its-time", &[]));
        }
        let mut spent = self
            .issued
            .assertions
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        spent.retain(|_, until| *until > self.now);
        if spent.insert(claims.jti.clone(), claims.exp).is_some() {
            return Err(laye_said::governance::say("the-assertion-was-already-presented", &[("jti", &claims.jti.to_string())]));
        }
        Ok(client.to_string())
    }

    /// A code, spent once by the node it was issued for, holding the verifier.
    pub(crate) fn token(&self, body: &[u8]) -> Said {
        let asked = form(&String::from_utf8_lossy(body));
        let node = match self.node_asking(&asked) {
            Ok(node) => node,
            Err(why) => return refused(401, "invalid_client", why),
        };
        if asked.get("grant_type").map(String::as_str) != Some("authorization_code") {
            return refused(
                400,
                "unsupported_grant_type",
                laye_said::governance::say("laye-issues-for-a-code-alone", &[]),
            );
        }
        let code = asked.get("code").map(String::as_str).unwrap_or_default();
        let Some(held) = self
            .issued
            .codes
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(code)
        else {
            return refused(
                400,
                "invalid_grant",
                laye_said::governance::say("laye-issued-no-such-code-or-it", &[]),
            );
        };
        let verifier = asked
            .get("code_verifier")
            .map(String::as_str)
            .unwrap_or_default();
        let verified = B64URL.encode(Sha256::digest(verifier.as_bytes())) == held.challenge;
        let back = asked
            .get("redirect_uri")
            .map(String::as_str)
            .unwrap_or_default();
        if held.until <= self.now || held.node != node || held.back != back || !verified {
            return refused(
                400,
                "invalid_grant",
                laye_said::governance::say("the-code-is-not-this-nodes-not", &[]),
            );
        }
        let token = format!("{TOKEN_PREFIX}{}", random_hex(32));
        self.issued
            .tokens
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .insert(
                hash(&token),
                Token {
                    node,
                    identity: held.identity,
                    level: held.level,
                    did: held.did,
                    until: self.now + TOKEN_LIFE,
                },
            );
        json(
            200,
            serde_json::json!({
                "access_token": token,
                "token_type": "bearer",
                "expires_in": TOKEN_LIFE,
            }),
        )
    }

    /// The challenge laye issued, spent once. Whether it was laye's and fresh.
    fn spend(&self, challenge: &str) -> bool {
        self.issued
            .challenges
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(challenge)
            .is_some_and(|until| until > self.now)
    }

    /// Who a login proves, for a passkey to be made on: a root, or the account
    /// an invitation lets in, and the binding that reached them. The binding is
    /// kept with the passkey, so laye asks it again at every sign-in without
    /// the ceremony that made it.
    pub(crate) fn first_half(
        &self,
        presented: &door::Login,
    ) -> Result<(String, &'static str, Option<SignedBinding>), (u16, String)> {
        if !self.spend(&presented.challenge) {
            return Err((401, laye_said::governance::say("laye-issued-no-such-challenge-or-it", &[])));
        }
        let vouched = door::vouched(presented, self.signers).map_err(|why| (403, why))?;
        if self.roots.holds(&presented.did) {
            return Ok((presented.did.clone(), ROOT, None));
        }
        if let Some(b) = vouched
            .iter()
            .find(|b| self.roots.holds(&b.claim.canonical_id))
        {
            return Ok((b.claim.canonical_id.clone(), ROOT, Some((*b).clone())));
        }
        match self
            .invitations
            .admit(&vouched, presented.invite.as_deref(), self.now)
        {
            Ok(Admitted::In(account)) => {
                let binding = vouched
                    .iter()
                    .find(|b| b.claim.canonical_id == account)
                    .map(|b| (*b).clone());
                Ok((account, USER, binding))
            }
            Ok(Admitted::Nobody) => Err((
                403,
                laye_said::governance::say("nothing-presented-is-a-root-or-an", &[]),
            )),
            Ok(Admitted::Refused(why)) => Err((403, why)),
            Err(why) => Err((500, why)),
        }
    }

    /// Whether what a passkey was made on still holds, asked now: the binding
    /// still its signer's, the signer still trusted, the account still a root
    /// or still let in. Else why not.
    pub(crate) fn still_vouched(
        &self,
        person: &str,
        level: &str,
        binding: Option<&SignedBinding>,
    ) -> Result<(), String> {
        if let Some(b) = binding {
            b.verify().map_err(|e| {
                laye_said::governance::say("the-binding-was-reached-by-no-longer", &[("person", person), ("error", &format!("{:?}", e))])
            })?;
            if !self.signers.contains(&door::hex(&b.signer_pubkey)) {
                return Err(laye_said::governance::say("the-binding-was-reached-by-is-signed", &[("person", person)]));
            }
            if b.claim.canonical_id != person {
                return Err(laye_said::governance::say("the-binding-kept-is-s-not-s", &[("canonical-id", &b.claim.canonical_id.to_string()), ("person", person)]));
            }
        }
        let held = match level {
            ROOT => self.roots.holds(person),
            USER => self.invitations.holds(person),
            _ => false,
        };
        if held {
            Ok(())
        } else {
            Err(laye_said::governance::say("is-no-longer-a-root-or-let", &[("person", person)]))
        }
    }

    /// Who a token is, to the node it was issued for.
    pub(crate) fn introspect(&self, body: &[u8]) -> Said {
        let asked = form(&String::from_utf8_lossy(body));
        let node = match self.node_asking(&asked) {
            Ok(node) => node,
            Err(why) => return refused(401, "invalid_client", why),
        };
        let token = asked.get("token").map(String::as_str).unwrap_or_default();
        self.held(&node, token)
            .unwrap_or_else(|| json(200, serde_json::json!({ "active": false })))
    }

    /// Who a token laye issued a node is, to that node, while it stands.
    pub(crate) fn held(&self, node: &str, token: &str) -> Option<Said> {
        let tokens = self.issued.tokens.lock().unwrap_or_else(|p| p.into_inner());
        let held = tokens.get(&hash(token))?;
        if held.until <= self.now || held.node != node || !self.still_as(&held.identity, held.level)
        {
            return None;
        }
        Some(json(
            200,
            serde_json::json!({
                "active": true,
                "iss": self.issuer,
                "sub": held.identity,
                "client_id": held.node,
                "token_type": "bearer",
                "level": held.level,
                "did": held.did,
                "label": "laye",
            }),
        ))
    }

    /// Who a login is: a root, or the account an invitation lets in.
    fn who_logs_in(&self, presented: &door::Login) -> Result<(String, &'static str), String> {
        if let Ok(root) = door::admitted_as(presented, self.roots, self.signers) {
            return Ok((root, ROOT));
        }
        let vouched = door::vouched(presented, self.signers)?;
        match self
            .invitations
            .admit(&vouched, presented.invite.as_deref(), self.now)?
        {
            Admitted::In(account) => Ok((account, USER)),
            Admitted::Nobody => Err(laye_said::governance::say("nothing-presented-is-a-root-or-an", &[])),
            Admitted::Refused(why) => Err(why),
        }
    }

    /// A token stands only while who it is still is: a root still listed, or
    /// an invited account not kicked.
    pub(crate) fn still_as(&self, identity: &str, level: &str) -> bool {
        if level == ROOT {
            return self.roots.holds(identity);
        }
        self.invitations.holds(identity)
    }

    // "i want both link and qr code and mail"
    //
    /// 「[Fable 5.2] The link of an invitation that is one: laye's page, carrying its code.」
    pub(crate) fn link_of(&self, inv: &Invitation) -> Option<String> {
        inv.code
            .as_deref()
            .map(|code| format!("{}/invite?invite={}", self.issuer, encode(code)))
    }

    /// 「[Fable 5.2] An invitation as a root is told it: its state, and its link when it is one.」
    fn told(&self, inv: &Invitation) -> serde_json::Value {
        let mut v = serde_json::json!(inv);
        if let Some(fields) = v.as_object_mut() {
            fields.insert("state".into(), serde_json::json!(inv.state(self.now)));
            if let Some(link) = self.link_of(inv) {
                fields.insert("link".into(), serde_json::json!(link));
                fields.insert("seats_left".into(), serde_json::json!(inv.seats_left()));
            }
        }
        v
    }

    /// 「[Opus 5.6] What became of the invitation a link carries, to whoever opened it: what laye's page shows」
    /// 「[Opus 5.6] itself by, before anybody signs in. Its state alone: not who claimed it, nor who made it.」
    pub(crate) fn opened(&self, query: &str) -> Said {
        let asked = form(query);
        let code = asked.get("invite").map(String::as_str).unwrap_or_default();
        let held = self.invitations.list();
        match held
            .iter()
            .find(|i| !code.is_empty() && i.code.as_deref() == Some(code))
        {
            Some(inv) => json(200, serde_json::json!({ "state": inv.state(self.now) })),
            None => refused(
                404,
                "invalid_request",
                laye_said::governance::say("laye-holds-no-such-link", &[]),
            ),
        }
    }

    /// 「[Fable 5.2] The link of an invitation as a QR code, to a root: an SVG, for a」
    /// 「[Fable 5.2] person to point their phone at.」
    pub(crate) fn qr(&self, signer: Option<&str>, query: &str) -> Said {
        if let Err(said) = self.root_asking(signer) {
            return said;
        }
        let asked = form(query);
        let id = asked.get("id").map(String::as_str).unwrap_or_default();
        let say = laye_said::governance::say;
        let Some(inv) = self.invitations.list().into_iter().find(|i| i.id == id) else {
            return refused(404, "invalid_request", format!("laye holds no invitation {id}"));
        };
        let Some(link) = self.link_of(&inv) else {
            return refused(400, "invalid_request", say("invitation-is-no-link", &[("id", id)]));
        };
        match qrcode::QrCode::new(link.as_bytes()) {
            Ok(code) => (
                200,
                "image/svg+xml",
                code.render::<qrcode::render::svg::Color<'_>>()
                    .min_dimensions(240, 240)
                    .build(),
            ),
            Err(e) => refused(
                500,
                "server_error",
                say("the-link-was-not-drawn-as-a-qr-code", &[("error", &e.to_string())]),
            ),
        }
    }

    /// A root's request about invitations: the signer is a root's own key.
    fn root_asking(&self, signer: Option<&str>) -> Result<String, Said> {
        match signer {
            Some(did) if self.roots.holds(did) => Ok(did.to_string()),
            Some(did) => Err(refused(
                403,
                "access_denied",
                laye_said::governance::say("is-not-a-root-and-only-a", &[("did", did)]),
            )),
            None => Err(refused(
                401,
                "invalid_request",
                laye_said::governance::say("a-root-signs-what-it-asks-of", &[]),
            )),
        }
    }

    /// A root invites: the accounts the invited person may sign in with.
    pub(crate) fn invite(&self, signer: Option<&str>, body: &[u8]) -> Said {
        let root = match self.root_asking(signer) {
            Ok(root) => root,
            Err(said) => return said,
        };
        #[derive(Deserialize)]
        struct Asked {
            #[serde(default)]
            accounts: Vec<Account>,
            // "invitation link with max x who can claim"
            #[serde(default)]
            seats: Option<u32>,
            #[serde(default)]
            email: Option<String>,
        }
        let Ok(asked) = serde_json::from_slice::<Asked>(body) else {
            return refused(
                400,
                "invalid_request",
                laye_said::governance::say("an-invitation-is-accounts-provider-account-email", &[]),
            );
        };
        match self
            .invitations
            .invite(&root, asked.accounts, asked.seats, asked.email, self.now)
        {
            Ok(inv) => json(200, self.told(&inv)),
            Err(why) => refused(400, "invalid_request", why),
        }
    }

    /// A root cancels an invitation, or kicks the one it let in.
    pub(crate) fn withdraw(&self, signer: Option<&str>, body: &[u8]) -> Said {
        if let Err(said) = self.root_asking(signer) {
            return said;
        }
        #[derive(Deserialize)]
        struct Asked {
            id: String,
            /// 「[Fable 5.2] One who claimed the link, to kick that one alone.」
            #[serde(default)]
            account: Option<String>,
        }
        let Ok(asked) = serde_json::from_slice::<Asked>(body) else {
            return refused(400, "invalid_request", laye_said::governance::say("a-withdrawal-is-id", &[]));
        };
        match self
            .invitations
            .withdraw(&asked.id, asked.account.as_deref(), self.now)
        {
            Ok(inv) => json(200, self.told(&inv)),
            Err(why) => refused(400, "invalid_request", why),
        }
    }

    /// Every invitation, to a root.
    pub(crate) fn invitations(&self, signer: Option<&str>) -> Said {
        if let Err(said) = self.root_asking(signer) {
            return said;
        }
        let all: Vec<serde_json::Value> = self
            .invitations
            .list()
            .iter()
            .map(|inv| self.told(inv))
            .collect();
        json(200, serde_json::json!({ "invitations": all }))
    }

    // "invitations_ / joined / list / make"
    //
    /// 「[Fable 5.2] A sigil of laye's, answered. Which sigil a request asks is the signa's to say」
    /// 「[Fable 5.2] (signa::at), and who reaches it the Tablet of Reach's, before this: neither is」
    /// 「[Fable 5.2] decided here a second time. `by` is who asks, as the tablet's floor found them.」
    pub(crate) fn sigil(&self, signum: &str, sigil: &str, by: Option<&str>) -> Said {
        let say = laye_said::governance::say;
        match (signum, sigil) {
            (signa::INVITATIONS, signa::JOINED) => {
                let joined = self.invitations.joined(self.now);
                let today = i64::try_from(self.now)
                    .ok()
                    .and_then(|now| chrono::DateTime::<chrono::Utc>::from_timestamp(now, 0))
                    .map(|now| now.format("%Y-%m-%d").to_string());
                json(
                    200,
                    serde_json::json!({
                        "days": joined.days,
                        "today": today,
                        "undated": joined.undated,
                    }),
                )
            }
            (signa::INVITATIONS, signa::LIST) => {
                let all: Vec<serde_json::Value> = self
                    .invitations
                    .list()
                    .iter()
                    .enumerate()
                    .map(|(place, inv)| {
                        let state = inv.said_as(self.now);
                        let mut one = serde_json::json!({ "number": place + 1, "state": state });
                        if let (true, Some(link), Some(fields)) =
                            (state == "not claimed", self.link_of(inv), one.as_object_mut())
                        {
                            fields.insert("link".into(), serde_json::json!(link));
                        }
                        one
                    })
                    .collect();
                json(200, serde_json::json!({ "invitations": all }))
            }
            (signa::INVITATIONS, signa::MAKE) => {
                let Some(by) = by else {
                    return refused(401, "invalid_request", say("an-invitation-is-made-by-somebody", &[]));
                };
                // "invitation link with max x who can claim"
                // 「[Fable 5.2] One seat: one person can claim it.」
                let made = self
                    .invitations
                    .invite(by, Vec::new(), Some(1), None, self.now)
                    .and_then(|inv| {
                        let number = self.invitations.number_of(&inv.id).ok_or_else(|| {
                            say("laye-made-an-invitation-and-does-not-hold-it", &[("id", &inv.id)])
                        })?;
                        let link = self
                            .link_of(&inv)
                            .ok_or_else(|| say("invitation-is-no-link", &[("id", &inv.id)]))?;
                        Ok((number, link))
                    });
                match made {
                    Ok((number, link)) => {
                        json(200, serde_json::json!({ "number": number, "link": link }))
                    }
                    Err(why) => refused(500, "server_error", why),
                }
            }
            _ => refused(
                404,
                "invalid_request",
                say("laye-holds-no-such-sigil", &[("sigil", &signa::named(signum, sigil))]),
            ),
        }
    }

    /// Who administers the network, to a node laye logs people in for: the
    /// node reads its roots from laye, not from its own am.toml.
    pub(crate) fn roots(&self, body: &[u8]) -> Said {
        let asked = form(&String::from_utf8_lossy(body));
        if let Err(why) = self.node_asking(&asked) {
            return refused(401, "invalid_client", why);
        }
        json(
            200,
            serde_json::json!({ "root_identities": self.roots.all() }),
        )
    }
}
