//! The connectors' authorization server: claude.ai and ChatGPT send a person
//! to laye's screen, and are handed a token and a refresh token laye keeps in
//! the etcd q, k and l share. A refresh is one transaction: the next token is
//! written and the one presented is spent together, or neither is. QNTX asks
//! laye who a token is (QNTX server/auth/issuer.go).

// "BUT I WANT LAYE TO OWN IT, LAYE IS SUPPOSED TO FALL DOWN LESS EASILY THAN QNTX"

use std::collections::HashMap;

use base64::Engine;
use base64::engine::general_purpose::{STANDARD as B64, URL_SAFE_NO_PAD as B64URL};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::etcd::{Etcd, Op, Stays};
use crate::issuer::{self, Laye, Said, form, hash, json, random_hex, refused};

/// A connector, by its client id: its did:key.
pub const CLIENTS: &str = "/oauth/clients/";
const CODES: &str = "/oauth/codes/";
const TOKENS: &str = "/oauth/tokens/";
const REFRESH: &str = "/oauth/refresh/";
// "and green when it knows its connected"
// "The page does not turn green yet; nothing tells it a connector is there."
// "lame"
//
/// 「[Fable 5.2] A connector that came for its token, by the hash of the code it came」
/// 「[Fable 5.2] with: what laye's page asks about, to say a person is connected.」
const CAME: &str = "/oauth/came/";

const CODE_LIFE: u64 = 120;
const TOKEN_LIFE: u64 = 3600;
// "like if the user returns to the page, maybe we know about this"
//
/// 「[Fable 5.2] How long laye says a connector came: a day.」
const CAME_LIFE: u64 = 24 * 3600;
/// A yes lasts thirty days of silence, as it did at QNTX: every refresh is
/// handed a new thirty days.
const REFRESH_LIFE: u64 = 30 * 24 * 3600;
/// How far the refresh tokens issued after a stolen one are followed.
const CHAIN: usize = 64;

/// A connector laye issues for: where its codes go, what of its secret is
/// kept, and the node its tokens are for.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Client {
    pub did: String,
    pub label: String,
    /// Its one return address.
    pub back: String,
    /// The secret's sha256 in hex, the form QNTX kept it in.
    pub secret: String,
    /// ROOT's client is sent a code for ROOT and nobody else (QNTX ADR-038).
    #[serde(default)]
    pub root: bool,
    #[serde(default)]
    pub namespaces: Vec<String>,
    /// The node its tokens are for, by its did:key: the one laye answers
    /// about them.
    pub node: String,
    /// That node's public origin, the resource a request may name.
    pub resource: String,
    // "without them needing to do more than getting the MCP connector done"
    // "this is not how a person would do or experience it."
    //
    /// 「[Fable 5.2] It arrives as itself: kept by the id it names itself with, and asked」
    /// 「[Fable 5.2] for no secret. Its `did` is the client it is at the node. Its codes go」
    /// 「[Fable 5.2] to its one return address and are exchanged by whoever holds the」
    /// 「[Fable 5.2] verifier; who gets a code is still laye's sign-in to say.」
    #[serde(default)]
    pub arrives: bool,
    // "this is what i was trying to make easier in a way."
    //
    /// 「[Fable 5.2] laye keeps it itself and no node minted it: laye tells the node it」
    /// 「[Fable 5.2] is a connector, and what its agent is told (QNTX ADR-038).」
    #[serde(default)]
    pub layes: bool,
    /// 「[Fable 5.2] What its agent is told on initialize, when laye keeps it itself.」
    #[serde(default)]
    pub told: String,
    // "I just want the root MCP connector to be like clearly root."
    //
    /// 「[Opus 5.6] ROOT signs in for it and nobody else, though the node knows it as a connector: it is not the client」
    /// 「[Opus 5.6] ROOT minted at a node (`root`), which reaches all of that node.」
    #[serde(default)]
    pub for_root: bool,
}

/// 「[Fable 5.2] The ids Claude names itself with, as Anthropic publishes them.」
const CLAUDE_ARRIVES_AS: [&str; 2] = [
    "https://claude.ai/oauth/mcp-oauth-client-metadata",
    "https://claude.ai/oauth/mcp-oauth-client-metadata/confidential_client",
];
/// 「[Fable 5.2] Where Claude is sent back to, as those documents say.」
pub const CLAUDE_IS_SENT_BACK_TO: &str = "https://claude.ai/api/mcp/auth_callback";
/// 「[Fable 5.2] laye's own connector is named laye and stays in the namespace laye.」
pub const OWN: &str = "laye";
// "Laye is your ambassador who manages everything Ground Institute related to you."
const OWN_IS_TOLD: &str =
    "Laye is your ambassador who manages everything Ground Institute related to you.";

// "what if root had its own, that is not like the one that you would get if you would be invited as a normal person"
/// 「[Opus 5.6] Where ROOT adds laye: under the address anybody adds it by, so the node serves laye's Signum at both.」
pub const ROOTS_ADDRESS: &str = "/mcp/laye/root";
/// 「[Opus 5.6] What the node, and whoever asks `laye_am`, is told ROOT's connector is.」
pub const ROOTS: &str = "laye-root";

/// 「[Fable 5.2] The client id of this laye's own connector: a did:key nobody holds」
/// 「[Fable 5.2] the secret of to any use, named after this laye. It is an id and no」
/// 「[Fable 5.2] credential: who gets a code is laye's sign-in to say.」
pub fn own_id(laye_did: &str) -> String {
    let seed: [u8; 32] =
        Sha256::digest(format!("laye's own connector, of {laye_did}").as_bytes()).into();
    did_of_seed(seed)
}

/// 「[Opus 5.6] The same of ROOT's.」
fn roots_id(laye_did: &str) -> String {
    let seed: [u8; 32] =
        Sha256::digest(format!("laye's own connector for ROOT, of {laye_did}").as_bytes()).into();
    did_of_seed(seed)
}

/// 「[Opus 5.6] Of laye's own two connectors, the one a journey is for: Claude names itself the same for both, and the」
/// 「[Opus 5.6] address it was added by says which. Any other client is itself.」
pub fn added_by(laye: &Laye<'_>, client: Client, asked: &HashMap<String, String>) -> Client {
    let at_roots = asked.get("resource").is_some_and(|resource| {
        origin(resource) == origin(laye.issuer) && resource.trim_end_matches('/').ends_with(ROOTS_ADDRESS)
    });
    if client.layes && at_roots { as_roots(laye, client) } else { client }
}

/// 「[Opus 5.6] Of the same two, the one a code or a refresh token was issued to.」
fn issued_to(laye: &Laye<'_>, client: &Client, did: &str) -> Client {
    if client.layes && did == roots_id(laye.did) {
        as_roots(laye, client.clone())
    } else {
        client.clone()
    }
}

fn as_roots(laye: &Laye<'_>, own: Client) -> Client {
    Client {
        did: roots_id(laye.did),
        label: ROOTS.to_string(),
        for_root: true,
        ..own
    }
}

// "but, i think i just want to make collected messages into the hands of people, without them needing to do more than getting the MCP connector done"
// "which i refuse to do"
//
/// 「[Fable 5.2] laye's own connector, which nobody minted and nothing keeps: laye in」
/// 「[Fable 5.2] front of a node knows its own name and its namespace. Claude arriving as」
/// 「[Fable 5.2] itself is it, and so is whoever names its own id.」
pub fn layes_own(laye: &Laye<'_>, id: &str) -> Option<Client> {
    if laye.in_front_of.is_empty() {
        return None;
    }
    let did = own_id(laye.did);
    let roots = id == roots_id(laye.did);
    if did.is_empty() || (id != did && !roots && !CLAUDE_ARRIVES_AS.contains(&id)) {
        return None;
    }
    let own = Client {
        did,
        label: OWN.to_string(),
        back: CLAUDE_IS_SENT_BACK_TO.to_string(),
        secret: String::new(),
        root: false,
        namespaces: vec![OWN.to_string()],
        node: laye.in_front_of.to_string(),
        resource: laye.issuer.to_string(),
        arrives: true,
        layes: true,
        told: OWN_IS_TOLD.to_string(),
        for_root: false,
    };
    Some(if roots { as_roots(laye, own) } else { own })
}

#[derive(Serialize, Deserialize)]
struct Code {
    client: String,
    back: String,
    challenge: String,
    person: String,
    level: String,
    until: u64,
}

#[derive(Serialize, Deserialize)]
struct Access {
    client: String,
    person: String,
    level: String,
    /// The did:key the token's seed names, as QNTX names its own tokens.
    did: String,
    until: u64,
}

#[derive(Serialize, Deserialize)]
struct Refresh {
    client: String,
    person: String,
    level: String,
    until: u64,
    /// The access token issued with it, by hash.
    access: String,
    /// When it was spent.
    #[serde(default)]
    spent: Option<u64>,
    /// The refresh token it was spent for, by hash.
    #[serde(default)]
    next: Option<String>,
}

/// 「[Fable 5.2] A connector that came for its token: its label, and the person it is for.」
#[derive(Serialize, Deserialize)]
struct Came {
    label: String,
    person: String,
    until: u64,
}

#[derive(Deserialize)]
struct Until {
    until: u64,
}

/// What laye answers a token request with, or that the refresh token is not
/// one laye issued: it is QNTX's, issued before laye issued for connectors.
pub enum Answered {
    Said(Said),
    NotLayes,
}

/// 「[Fable 5.2] The connector a client id names, when laye issues for it: one kept, or」
/// 「[Fable 5.2] laye's own.」
pub async fn client(laye: &Laye<'_>, etcd: &Etcd, did: &str) -> Result<Option<Client>, String> {
    if did.is_empty() {
        return Ok(None);
    }
    let key = format!("{CLIENTS}{did}");
    match etcd.get(&key).await? {
        Some(kv) => serde_json::from_slice(&kv.value)
            .map(Some)
            .map_err(|e| laye_said::governance::say("the-client-kept-at-does-not-read", &[("key", &key.to_string()), ("error", &e.to_string())])),
        None => Ok(layes_own(laye, did)),
    }
}

/// The client id and secret a token request presents: as Basic
/// (RFC 6749 §2.3.1, each form-encoded), or in the form.
pub fn presented(authorization: Option<&str>, asked: &HashMap<String, String>) -> (String, String) {
    if let Some(basic) = authorization.and_then(|a| a.strip_prefix("Basic "))
        && let Ok(decoded) = B64.decode(basic.trim())
        && let Ok(pair) = String::from_utf8(decoded)
        && let Some((id, secret)) = pair.split_once(':')
    {
        return (issuer::decode(id), issuer::decode(secret));
    }
    let field = |name: &str| asked.get(name).cloned().unwrap_or_default();
    let id = field("client_id");
    if id.is_empty()
        && let Some(named) = asserted_as(asked)
    {
        return (named, String::new());
    }
    (id, field("client_secret"))
}

/// 「[Fable 5.2] Who an assertion says it is from, when a request names no client beside it.」
/// 「[Fable 5.2] It only finds the record: a node's assertion is checked where a node's is」
/// 「[Fable 5.2] (issuer.rs), and one from a connector that arrives is not read further,」
/// 「[Fable 5.2] its code being held to the verifier.」
fn asserted_as(asked: &HashMap<String, String>) -> Option<String> {
    let payload = asked.get("client_assertion")?.split('.').nth(1)?;
    let claims: serde_json::Value = serde_json::from_slice(&B64URL.decode(payload).ok()?).ok()?;
    claims.get("sub")?.as_str().map(str::to_string)
}

/// scheme://host, without case.
fn origin(uri: &str) -> Option<String> {
    let (scheme, rest) = uri.split_once("://")?;
    let host = rest.split(['/', '?', '#']).next()?;
    Some(format!("{scheme}://{host}").to_lowercase())
}

/// Whether the resource a request names, if it names one, is the client's
/// node (RFC 8707).
fn for_its_node(
    laye: &Laye<'_>,
    client: &Client,
    asked: &HashMap<String, String>,
) -> Result<(), String> {
    let Some(named) = asked.get("resource") else {
        return Ok(());
    };
    let at = origin(named);
    // "laye owns identity, laye owns login, laye owns A2A"
    // 「[Fable 5.2] laye's own name is an address of the node it stands in front of.」
    let at_laye = at == origin(laye.issuer) && client.node == laye.in_front_of;
    if at.is_some() && (at == origin(&client.resource) || at_laye) {
        Ok(())
    } else {
        Err(laye_said::governance::say("s-tokens-are-for-not", &[("label", &client.label.to_string()), ("resource", &client.resource.to_string()), ("named", &named.to_string())]))
    }
}

/// laye's screen, for a connector sending somebody to sign in.
pub fn authorize(laye: &Laye<'_>, client: &Client, query: &str) -> Said {
    let asked = form(query);
    // 「[Fable 5.2] ROOT's client is known by its secret, and never arrives without it.」
    if client.arrives && client.root {
        return refused(
            400,
            "invalid_client",
            format!(
                "{} is ROOT's client, and ROOT's client presents its secret",
                client.label
            ),
        );
    }
    if asked.get("redirect_uri") != Some(&client.back) {
        return refused(
            400,
            "invalid_request",
            laye_said::governance::say("is-sent-back-to-and-nowhere-else", &[("label", &client.label.to_string()), ("back", &client.back.to_string())]),
        );
    }
    if asked.get("response_type").map(String::as_str) != Some("code") {
        return refused(400, "unsupported_response_type", laye_said::governance::say("laye-answers-with-a-code", &[]));
    }
    let s256 = asked.get("code_challenge_method").map(String::as_str) == Some("S256");
    let has_challenge = asked.get("code_challenge").is_some_and(|c| !c.is_empty());
    if !s256 || !has_challenge {
        return refused(400, "invalid_request", laye_said::governance::say("laye-takes-a-code-challenge-s256", &[]));
    }
    if let Err(why) = for_its_node(laye, client, &asked) {
        return refused(400, "invalid_target", why);
    }
    laye.page(Some(query))
}

/// A sign-in on laye's screen for a connector: who it proves, and the code
/// the connector is sent back with.
pub async fn login(
    laye: &Laye<'_>,
    etcd: &Etcd,
    client: &Client,
    journey: &str,
    body: &[u8],
) -> Said {
    let (_, person, level) = match laye.proven(body) {
        Ok(proven) => proven,
        Err(refusal) => return refusal,
    };
    let asked = form(journey);
    if asked.get("redirect_uri") != Some(&client.back) {
        return refused(
            400,
            "invalid_request",
            laye_said::governance::say("is-sent-back-to-and-nowhere-else", &[("label", &client.label.to_string()), ("back", &client.back.to_string())]),
        );
    }
    if (client.root || client.for_root) && level != issuer::ROOT {
        return refused(
            403,
            "access_denied",
            laye_said::governance::say("is-roots-client-and-is-not-root", &[("label", &client.label.to_string()), ("person", &person.to_string())]),
        );
    }
    let code = random_hex(32);
    let held = Code {
        client: client.did.clone(),
        back: client.back.clone(),
        challenge: asked.get("code_challenge").cloned().unwrap_or_default(),
        person: person.clone(),
        level: level.to_string(),
        until: laye.now + CODE_LIFE,
    };
    let Ok(value) = serde_json::to_vec(&held) else {
        return refused(500, "server_error", laye_said::governance::say("the-code-was-not-written", &[]));
    };
    match etcd
        .txn(&[], vec![Op::Put(format!("{CODES}{}", hash(&code)), value, Stays::For(CODE_LIFE))])
        .await
    {
        Ok(true) => {}
        Ok(false) => return refused(500, "server_error", laye_said::governance::say("etcd-did-not-keep-the-code", &[])),
        Err(why) => return refused(503, "temporarily_unavailable", why),
    }
    eprintln!(
        "laye-front: {person} signed in at laye for {} ({}), and it is sent a code",
        client.label, client.did
    );
    let state = asked.get("state").cloned().unwrap_or_default();
    let joined = if client.back.contains('?') { '&' } else { '?' };
    json(
        200,
        serde_json::json!({
            "redirect": format!(
                "{}{joined}code={}&state={}",
                client.back,
                issuer::encode(&code),
                issuer::encode(&state)
            ),
            // 「[Fable 5.2] What the screen leaves in the person's browser for laye's page to」
            // 「[Fable 5.2] ask by (`came`): the code's hash, which no token is given for.」
            "sent": hash(&code),
        }),
    )
}

/// 「[Fable 5.2] What laye's page asks by the hash of a code laye sent: whether the」
/// 「[Fable 5.2] connector came for its token, and as whom the person is connected. The」
/// 「[Fable 5.2] name is what the person goes by at laye, or what signed in when they」
/// 「[Fable 5.2] have said none.」
pub async fn came(etcd: &Etcd, now: u64, sent: &str) -> Said {
    let a_hash = sent.len() == 64 && sent.bytes().all(|b| b.is_ascii_hexdigit());
    let none = || {
        refused(
            404,
            "invalid_request",
            laye_said::governance::say("laye-sent-no-code-by-this-or", &[]),
        )
    };
    if !a_hash {
        return none();
    }
    let key = format!("{CAME}{sent}");
    match etcd.get(&key).await {
        Ok(Some(kv)) => match serde_json::from_slice::<Came>(&kv.value) {
            Ok(held) if held.until > now => {
                let goes_by = match crate::users::reached(etcd, &held.person).await {
                    Ok(Some(user)) if !user.name.is_empty() => user.name,
                    Ok(_) => held.person.clone(),
                    Err(why) => return refused(503, "temporarily_unavailable", why),
                };
                return json(
                    200,
                    serde_json::json!({ "connected": true, "as": goes_by, "connector": held.label }),
                );
            }
            Ok(_) => return none(),
            Err(e) => {
                return refused(
                    500,
                    "server_error",
                    laye_said::governance::say(
                        "what-is-kept-at-does-not-read",
                        &[("at", &key), ("error", &e.to_string())],
                    ),
                );
            }
        },
        Ok(None) => {}
        Err(why) => return refused(503, "temporarily_unavailable", why),
    }
    match etcd.get(&format!("{CODES}{sent}")).await {
        Ok(Some(kv)) if serde_json::from_slice::<Until>(&kv.value).is_ok_and(|u| u.until > now) => {
            json(200, serde_json::json!({ "connected": false }))
        }
        Ok(_) => none(),
        Err(why) => refused(503, "temporarily_unavailable", why),
    }
}

/// 「[Fable 5.2] A connector coming for its token: with its secret, or, one that arrives」
/// 「[Fable 5.2] as itself, with none.」
pub async fn token(
    laye: &Laye<'_>,
    etcd: &Etcd,
    client: &Client,
    secret: &str,
    asked: &HashMap<String, String>,
) -> Answered {
    if client.arrives && client.root {
        return Answered::Said(refused(
            401,
            "invalid_client",
            format!(
                "{} is ROOT's client, and ROOT's client presents its secret",
                client.label
            ),
        ));
    }
    if !client.arrives && (secret.is_empty() || hash(secret) != client.secret) {
        return Answered::Said(refused(
            401,
            "invalid_client",
            laye_said::governance::say("the-secret-presented-is-not-s", &[("label", &client.label.to_string())]),
        ));
    }
    if let Err(why) = for_its_node(laye, client, asked) {
        return Answered::Said(refused(400, "invalid_target", why));
    }
    match asked.get("grant_type").map(String::as_str) {
        Some("authorization_code") => Answered::Said(by_code(laye, etcd, client, asked).await),
        Some("refresh_token") => by_refresh(laye, etcd, client, asked).await,
        _ => Answered::Said(refused(
            400,
            "unsupported_grant_type",
            laye_said::governance::say("laye-issues-a-connector-a-token-for", &[]),
        )),
    }
}

async fn by_code(
    laye: &Laye<'_>,
    etcd: &Etcd,
    client: &Client,
    asked: &HashMap<String, String>,
) -> Said {
    let code = asked.get("code").map(String::as_str).unwrap_or_default();
    let key = format!("{CODES}{}", hash(code));
    let kv = match etcd.get(&key).await {
        Ok(Some(kv)) => kv,
        Ok(None) => {
            return refused(
                400,
                "invalid_grant",
                laye_said::governance::say("laye-issued-no-such-code-or-it", &[]),
            );
        }
        Err(why) => return refused(503, "temporarily_unavailable", why),
    };
    let Ok(held) = serde_json::from_slice::<Code>(&kv.value) else {
        return refused(
            500,
            "server_error",
            laye_said::governance::say("the-code-kept-at-does-not-read", &[("key", &key.to_string())]),
        );
    };
    let client = &issued_to(laye, client, &held.client);
    let verifier = asked
        .get("code_verifier")
        .map(String::as_str)
        .unwrap_or_default();
    let verified = B64URL.encode(Sha256::digest(verifier.as_bytes())) == held.challenge;
    if held.until <= laye.now
        || held.client != client.did
        || asked.get("redirect_uri") != Some(&held.back)
        || !verified
    {
        return refused(
            400,
            "invalid_grant",
            laye_said::governance::say("the-code-is-not-this-clients-not", &[]),
        );
    }
    let (answer, mut ops, _) = issue(laye.now, client, &held.person, &held.level);
    ops.push(Op::Delete(key.clone()));
    // 「[Fable 5.2] Written with the token or not at all: the page is told of a connector」
    // 「[Fable 5.2] that holds one.」
    if let Ok(came) = serde_json::to_vec(&Came {
        label: client.label.clone(),
        person: held.person.clone(),
        until: laye.now + CAME_LIFE,
    }) {
        ops.push(Op::Put(format!("{CAME}{}", hash(code)), came, Stays::For(CAME_LIFE)));
    }
    match etcd.txn(&[(&key, kv.mod_revision)], ops).await {
        Ok(true) => {
            eprintln!(
                "laye-front: a code was exchanged for a token, client={} person={}",
                client.did, held.person
            );
            json(200, answer)
        }
        Ok(false) => refused(
            400,
            "invalid_grant",
            laye_said::governance::say("the-code-was-spent-at-the-same", &[]),
        ),
        Err(why) => refused(503, "temporarily_unavailable", why),
    }
}

// "A rotation is one etcd transaction: the new refresh token is written and the
// old one revoked together, or neither happens."
async fn by_refresh(
    laye: &Laye<'_>,
    etcd: &Etcd,
    client: &Client,
    asked: &HashMap<String, String>,
) -> Answered {
    let presented = asked
        .get("refresh_token")
        .map(String::as_str)
        .unwrap_or_default();
    let key = format!("{REFRESH}{}", hash(presented));
    let kv = match etcd.get(&key).await {
        Ok(Some(kv)) => kv,
        Ok(None) => return Answered::NotLayes,
        Err(why) => return Answered::Said(refused(503, "temporarily_unavailable", why)),
    };
    let Ok(mut held) = serde_json::from_slice::<Refresh>(&kv.value) else {
        return Answered::Said(refused(
            500,
            "server_error",
            laye_said::governance::say("the-refresh-token-kept-at-does-not", &[("key", &key.to_string())]),
        ));
    };
    let client = &issued_to(laye, client, &held.client);
    if held.client != client.did {
        return Answered::Said(refused(
            400,
            "invalid_grant",
            laye_said::governance::say("the-refresh-token-is-not-s", &[("label", &client.label.to_string())]),
        ));
    }
    // "A refresh token presented twice is still treated as stolen, as qq does now."
    if held.spent.is_some() {
        let revoked = revoke_after(etcd, held.next.clone(), laye.now).await;
        eprintln!(
            "laye-front: a spent refresh token was presented again, client={} person={}; {revoked} issued after it revoked",
            client.did, held.person
        );
        return Answered::Said(refused(
            400,
            "invalid_grant",
            laye_said::governance::say("the-refresh-token-was-already-spent-and", &[]),
        ));
    }
    if held.until <= laye.now {
        return Answered::Said(refused(400, "invalid_grant", laye_said::governance::say("the-refresh-token-has-ended", &[])));
    }
    if !laye.still_as(&held.person, &held.level) {
        return Answered::Said(refused(
            400,
            "invalid_grant",
            laye_said::governance::say("is-no-longer-a-root-or-let", &[("person", &held.person.to_string())]),
        ));
    }
    let (answer, mut ops, next) = issue(laye.now, client, &held.person, &held.level);
    held.spent = Some(laye.now);
    held.next = Some(next);
    let Ok(value) = serde_json::to_vec(&held) else {
        return Answered::Said(refused(
            500,
            "server_error",
            laye_said::governance::say("the-spent-refresh-token-was-not-written", &[]),
        ));
    };
    ops.push(Op::Put(key.clone(), value, Stays::until(held.until, laye.now)));
    match etcd.txn(&[(&key, kv.mod_revision)], ops).await {
        Ok(true) => {
            eprintln!(
                "laye-front: a refresh token was exchanged for the next, client={} person={}",
                client.did, held.person
            );
            Answered::Said(json(200, answer))
        }
        Ok(false) => Answered::Said(refused(
            400,
            "invalid_grant",
            laye_said::governance::say("the-refresh-token-was-spent-at-the", &[]),
        )),
        Err(why) => Answered::Said(refused(503, "temporarily_unavailable", why)),
    }
}

/// A token and a refresh token for the person, and the writes that keep them:
/// what the connector is answered, the writes, and the refresh token's hash.
fn issue(
    now: u64,
    client: &Client,
    person: &str,
    level: &str,
) -> (serde_json::Value, Vec<Op>, String) {
    let seed: [u8; 32] = rand::random();
    let token = format!(
        "{}{}",
        issuer::TOKEN_PREFIX,
        seed.iter().map(|b| format!("{b:02x}")).collect::<String>()
    );
    let refresh = random_hex(32);
    let access = Access {
        client: client.did.clone(),
        person: person.to_string(),
        level: level.to_string(),
        did: did_of_seed(seed),
        until: now + TOKEN_LIFE,
    };
    let renewed = Refresh {
        client: client.did.clone(),
        person: person.to_string(),
        level: level.to_string(),
        until: now + REFRESH_LIFE,
        access: hash(&token),
        spent: None,
        next: None,
    };
    let refresh_hash = hash(&refresh);
    let mut ops = Vec::new();
    if let (Ok(a), Ok(r)) = (serde_json::to_vec(&access), serde_json::to_vec(&renewed)) {
        ops.push(Op::Put(format!("{TOKENS}{}", hash(&token)), a, Stays::For(TOKEN_LIFE)));
        ops.push(Op::Put(format!("{REFRESH}{refresh_hash}"), r, Stays::For(REFRESH_LIFE)));
    }
    let answer = serde_json::json!({
        "access_token": token,
        "token_type": "bearer",
        "expires_in": TOKEN_LIFE,
        "refresh_token": refresh,
    });
    (answer, ops, refresh_hash)
}

/// The did:key an ed25519 seed names (QNTX internal/access MintToken).
fn did_of_seed(mut seed: [u8; 32]) -> String {
    match libp2p_identity::ed25519::SecretKey::try_from_bytes(&mut seed) {
        Ok(secret) => {
            let pair = libp2p_identity::ed25519::Keypair::from(secret);
            laye_me::didkey::encode(&pair.public().to_bytes())
        }
        Err(_) => String::new(),
    }
}

/// Every refresh token issued after a stolen one spent, and its access token
/// deleted. A spent one stays until it ends, so presented again it is
/// answered as laye's, and refused. How many.
async fn revoke_after(etcd: &Etcd, mut next: Option<String>, now: u64) -> usize {
    let mut revoked = 0;
    for _ in 0..CHAIN {
        let Some(at) = next.take() else { break };
        let key = format!("{REFRESH}{at}");
        let Ok(Some(kv)) = etcd.get(&key).await else {
            break;
        };
        let Ok(mut held) = serde_json::from_slice::<Refresh>(&kv.value) else {
            break;
        };
        next = held.next.take();
        held.spent.get_or_insert(now);
        let Ok(value) = serde_json::to_vec(&held) else {
            break;
        };
        let ops = vec![
            Op::Put(key.clone(), value, Stays::until(held.until, now)),
            Op::Delete(format!("{TOKENS}{}", held.access)),
        ];
        if let Err(why) = etcd.txn(&[], ops).await {
            eprintln!(
                "laye-front: a refresh token issued after a stolen one was not revoked: {why}"
            );
            break;
        }
        revoked += 1;
    }
    revoked
}

// "show if your connector is installed. In my case, the root connector."
/// 「[Opus 5.6] Whether ROOT's own connector is signed in as one of `routes`: laye holds a refresh token of it that still」
/// 「[Opus 5.6] lasts. Whoever takes the connector out in Claude tells laye nothing, so it is held until the token ends.」
pub async fn roots_is_signed_in(etcd: &Etcd, laye: &str, routes: &[String], now: u64) -> Result<bool, String> {
    let roots = roots_id(laye);
    Ok(etcd.under(REFRESH).await?.iter().any(|(_, kv)| {
        serde_json::from_slice::<Refresh>(&kv.value)
            .is_ok_and(|r| r.client == roots && r.spent.is_none() && r.until > now && routes.contains(&r.person))
    }))
}

/// 「[Opus 5.6] Where each code and token of these routes' connectors is kept, to take out with their account.」
pub async fn kept_of(etcd: &Etcd, routes: &[String]) -> Result<Vec<String>, String> {
    #[derive(Deserialize)]
    struct Of {
        person: String,
    }
    let mut kept = Vec::new();
    for under in [CODES, TOKENS, REFRESH, CAME] {
        for (at, kv) in etcd.under(under).await? {
            if serde_json::from_slice::<Of>(&kv.value).is_ok_and(|of| routes.contains(&of.person)) {
                kept.push(at);
            }
        }
    }
    Ok(kept)
}

/// Who a token is, to the node asking: a token laye issued a node, or one it
/// issued a connector for that node.
pub async fn introspect(laye: &Laye<'_>, etcd: &Etcd, body: &[u8]) -> Said {
    let asked = form(&String::from_utf8_lossy(body));
    let node = match laye.node_asking(&asked) {
        Ok(node) => node,
        Err(why) => return refused(401, "invalid_client", why),
    };
    let token = asked.get("token").map(String::as_str).unwrap_or_default();
    if let Some(said) = laye.held(&node, token) {
        return said;
    }
    let inactive = json(200, serde_json::json!({ "active": false }));
    let held = match etcd.get(&format!("{TOKENS}{}", hash(token))).await {
        Ok(Some(kv)) => match serde_json::from_slice::<Access>(&kv.value) {
            Ok(held) => held,
            Err(_) => return inactive,
        },
        Ok(None) => return inactive,
        // Not an answer: the node asks again, rather than holding it inactive.
        Err(why) => return refused(503, "temporarily_unavailable", why),
    };
    let client = match client(laye, etcd, &held.client).await {
        Ok(Some(client)) => client,
        Ok(None) => return inactive,
        Err(why) => return refused(503, "temporarily_unavailable", why),
    };
    if held.until <= laye.now || client.node != node || !laye.still_as(&held.person, &held.level) {
        return inactive;
    }
    let mut said = serde_json::json!({
        "active": true,
        "iss": laye.issuer,
        "sub": held.person,
        "client_id": client.did,
        "token_type": "bearer",
        "level": held.level,
        "did": held.did,
        "label": client.label,
        "namespaces": client.namespaces,
        "exp": held.until,
    });
    // 「[Fable 5.2] Of a connector laye keeps itself the node holds no record, so laye」
    // 「[Fable 5.2] says it is one, and what its agent is told (QNTX server/auth/issuer.go).」
    if client.layes
        && let Some(said) = said.as_object_mut()
    {
        said.insert("connector".to_string(), serde_json::json!(true));
        said.insert("instructions".to_string(), serde_json::json!(client.told));
    }
    json(200, said)
}

/// 「[Fable 5.2] Codes, tokens, refresh tokens and who came for one, past their end, deleted. Why any was not.」
pub async fn sweep(etcd: &Etcd, now: u64) -> Vec<String> {
    let mut why = Vec::new();
    for prefix in [CODES, TOKENS, REFRESH, CAME] {
        let held = match etcd.under(prefix).await {
            Ok(held) => held,
            Err(e) => {
                why.push(e);
                continue;
            }
        };
        for (key, kv) in held {
            let ended = serde_json::from_slice::<Until>(&kv.value).is_ok_and(|u| u.until <= now);
            if ended
                && let Err(e) = etcd
                    .txn(&[(&key, kv.mod_revision)], vec![Op::Delete(key.clone())])
                    .await
            {
                why.push(e);
            }
        }
    }
    why
}
