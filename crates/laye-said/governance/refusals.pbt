control {
  name: "name-taken"
  msg: "${name} is taken: another agent holds it. Ask again with another name."
}

control {
  name: "name-not-admitted"
  msg: "${did} is not admitted at laye: a key laye takes admits it first, at /auth/admit"
}

control {
  name: "name-asked-for"
  msg: "${name} was asked for by others as often as this asked ${times} times; ask again"
}

control {
  name: "name-one-line"
  msg: "a name is one line of text"
}

control {
  name: "name-too-long"
  msg: "the name is longer than ${most} characters"
}

control {
  name: "name-not-available"
  msg: "${name} is not available"
}

control {
  name: "name-words"
  msg: "a name is one, two or three words"
}

control {
  name: "name-word"
  msg: "a name is one, two or three words, each a capital letter and then lowercase letters, with a vowel to say it by: ${word} is not one"
}

control {
  name: "not-as-itself"
  msg: "${signer} signed for ${other}, and laye takes a key signing as itself"
}

control {
  name: "only-as-itself"
  msg: "laye answers this to a key signing as itself"
}

control {
  name: "gave-no-name"
  msg: "${did} gave no name, and laye holds none for it: a key says its name before it is put before anyone"
}

control {
  name: "no-person-to-ask"
  msg: "${did} is no session laye admitted, so it has no person here to ask"
}

control {
  name: "no-text"
  msg: "what is said to a name crosses the row as text, and this said none"
}

control {
  name: "questions"
  msg: "AskUserQuestion asks one to four questions, and this asks ${questions}"
}

control {
  name: "no-persons-session-is-presented"
  msg: "no person's session is presented"
}

control {
  name: "the-session-was-not-signed"
  msg: "the session was not signed: ${error}"
}

control {
  name: "who-is-root-is-said-to-a"
  msg: "who is root is said to a root"
}

control {
  name: "a-name-is-said-as-name"
  msg: `a name is said as {"name"}: ${error}`
}

control {
  name: "the-login-does-not-read"
  msg: "the login does not read: ${error}"
}

control {
  name: "a-yes-is-user-code"
  msg: `a yes is {"user_code"}: ${error}`
}

control {
  name: "a-question-is-asked-after-at-did"
  msg: "a question is asked after at ${app-asked}<did>/<id>"
}

control {
  name: "what-waits-for-is-not-s-to"
  msg: "what waits for ${did} is not ${route}'s to act on"
}

control {
  name: "is-no-question"
  msg: "${id} is no question"
}

control {
  name: "asks-nothing-that-is-now-it-was"
  msg: "${did} asks nothing that is ${id} now: it was answered, or denied"
}

control {
  name: "a-phones-token-is-token-waits-phone"
  msg: `a phone's token is {"token", "waits", "phone", "gone"}: ${error}`
}

control {
  name: "this-is-binding-shown"
  msg: `this is {"binding", "shown"}: ${error}`
}

control {
  name: "the-account-proven-is-not"
  msg: "the account proven is not ${person}"
}

control {
  name: "the-binding-is-not-signed-by-a"
  msg: "the binding is not signed by a key laye trusts"
}

control {
  name: "laye-serves-its-wasm-its-js-and"
  msg: "laye serves its wasm, its JS and vitreous's stylesheets, and nothing else here"
}

control {
  name: "laye-does-not-know-where-its-wasm"
  msg: "laye does not know where its wasm is"
}

control {
  name: "layes-wasm-is-not-at"
  msg: "laye's wasm is not at ${dir}: ${error}"
}

control {
  name: "laye-did-not-read-its-connectors"
  msg: "laye did not read its connectors: ${error}"
}

control {
  name: "qntx-did-not-answer-for-the-refresh"
  msg: "QNTX did not answer for the refresh token it issued: ${error}"
}

control {
  name: "this-laye-was-given-nothing-ground-says"
  msg: "this laye was given nothing ground says of it: its settings name no governed_by"
}

control {
  name: "the-body-did-not-arrive"
  msg: "the body did not arrive: ${error}"
}

control {
  name: "layes-card-was-not-made"
  msg: "laye's card was not made: ${error}"
}

control {
  name: "qntx-did-not-answer-and-laye-is"
  msg: "QNTX did not answer, and laye is still here: ${error}"
}

control {
  name: "a-name-is-asked-for-as-name"
  msg: `a name is asked for as {"name": ...}: ${error}`
}

control {
  name: "the-name-does-not-read"
  msg: "the name ${name} does not read: ${error}"
}

control {
  name: "path-to-asker-did-and-person-are"
  msg: "path, to, asker_did and person are each named"
}

control {
  name: "not-what-a-refusal-lacked"
  msg: "not what a refusal lacked: ${error}"
}

control {
  name: "hands-what-refused"
  msg: "${signer} hands what ${node-did} refused"
}

control {
  name: "did-and-person-are-each-named"
  msg: "did and person are each named"
}

control {
  name: "not-a-key-a-node-holds-nothing"
  msg: "not a key a node holds nothing for: ${error}"
}

control {
  name: "hands-what-holds-nothing-for"
  msg: "${signer} hands what ${node-did} holds nothing for"
}

control {
  name: "asked-nothing-at-laye-that-is"
  msg: "${subject} asked nothing at laye that is ${id}"
}

control {
  name: "what-the-terminal-answered-is-answers"
  msg: `what the terminal answered is {"answers"}: ${error}`
}

control {
  name: "asks-nothing-at-laye-that-is"
  msg: "${subject} asks nothing at laye that is ${id}"
}

control {
  name: "is-asked-with-post-and-what-became"
  msg: "${asked-path} is asked with POST, and what became of a question with GET ${asked-path}/<id>"
}

control {
  name: "what-is-asked-is-askuserquestions-input-with"
  msg: "what is asked is AskUserQuestion's input, with its questions: ${error}"
}

control {
  name: "tasks-and-a-state-as-a2a-names"
  msg: "tasks and a state, as A2A names it, are each named"
}

control {
  name: "not-how-a-turn-ended"
  msg: "not how a turn ended: ${error}"
}

control {
  name: "person-names-whom-it-is-asked-for"
  msg: "person names whom it is asked for"
}

control {
  name: "not-what-is-asked-for-a-person"
  msg: "not what is asked for a person: ${error}"
}

control {
  name: "id-and-to-are-each-named"
  msg: "id and to are each named"
}

control {
  name: "not-a-task-asked-after"
  msg: "not a Task asked after: ${error}"
}

control {
  name: "laye-keeps-no-task-of-what-was"
  msg: "laye keeps no Task ${id} of what was said to ${to}"
}

control {
  name: "to-from-did-and-says-are-each"
  msg: "to, from_did and says are each named"
}

control {
  name: "not-what-a-connector-said"
  msg: "not what a connector said: ${error}"
}

control {
  name: "nobody-holds-the-name"
  msg: "nobody holds the name ${to}"
}

control {
  name: "did-not-answer"
  msg: "${at} did not answer: ${elapsed}"
}

control {
  name: "answered-and-its-body-was-not-read"
  msg: "${at} answered ${status}, and its body was not read: ${error}"
}

control {
  name: "answered"
  msg: "${at} answered ${status}: ${body}"
}

control {
  name: "answered-what-is-not-a-card"
  msg: "${at} answered what is not a card: ${error}"
}

control {
  name: "the-signature-was-already-presented"
  msg: "the signature ${jti} was already presented"
}

control {
  name: "qntx-did-not-answer-and-laye-could"
  msg: "QNTX did not answer, and laye could not keep what was said: ${error}"
}

control {
  name: "the-client-kept-at-does-not-read"
  msg: "the client kept at ${key} does not read: ${error}"
}

control {
  name: "s-tokens-are-for-not"
  msg: "${label}'s tokens are for ${resource}, not ${named}"
}

control {
  name: "is-sent-back-to-and-nowhere-else"
  msg: "${label} is sent back to ${back}, and nowhere else"
}

control {
  name: "laye-answers-with-a-code"
  msg: "laye answers with a code"
}

control {
  name: "laye-takes-a-code-challenge-s256"
  msg: "laye takes a code challenge, S256"
}

control {
  name: "is-roots-client-and-is-not-root"
  msg: "${label} is ROOT's client, and ${person} is not ROOT"
}

control {
  name: "the-code-was-not-written"
  msg: "the code was not written"
}

control {
  name: "etcd-did-not-keep-the-code"
  msg: "etcd did not keep the code"
}

control {
  name: "the-secret-presented-is-not-s"
  msg: "the secret presented is not ${label}'s"
}

control {
  name: "laye-issues-a-connector-a-token-for"
  msg: "laye issues a connector a token for a code or a refresh token"
}

control {
  name: "laye-issued-no-such-code-or-it"
  msg: "laye issued no such code, or it is spent"
}

control {
  name: "laye-sent-no-code-by-this-or"
  msg: "laye sent no code by this, or the connector it was sent to did not come for its token in time"
}

control {
  name: "the-code-kept-at-does-not-read"
  msg: "the code kept at ${key} does not read"
}

control {
  name: "the-code-is-not-this-clients-not"
  msg: "the code is not this client's, not for here, or the verifier is not its"
}

control {
  name: "the-code-was-spent-at-the-same"
  msg: "the code was spent at the same moment"
}

control {
  name: "the-refresh-token-kept-at-does-not"
  msg: "the refresh token kept at ${key} does not read"
}

control {
  name: "the-refresh-token-is-not-s"
  msg: "the refresh token is not ${label}'s"
}

control {
  name: "the-refresh-token-was-already-spent-and"
  msg: "the refresh token was already spent, and what it was spent for is revoked"
}

control {
  name: "the-refresh-token-has-ended"
  msg: "the refresh token has ended"
}

control {
  name: "is-no-longer-a-root-or-let"
  msg: "${person} is no longer a root, or let in by an invitation"
}

control {
  name: "the-spent-refresh-token-was-not-written"
  msg: "the spent refresh token was not written"
}

control {
  name: "the-refresh-token-was-spent-at-the"
  msg: "the refresh token was spent at the same moment"
}

control {
  name: "laye-logs-nobody-in-for"
  msg: "laye logs nobody in for ${client}"
}

control {
  name: "is-sent-back-to-not"
  msg: "${client} is sent back to ${back}, not ${back2}"
}

control {
  name: "the-login-does-not-read-2"
  msg: "the login does not read"
}

control {
  name: "laye-issued-no-such-challenge-or-it"
  msg: "laye issued no such challenge, or it is spent"
}

control {
  name: "a-node-asks-by-signing-as-its"
  msg: "a node asks by signing as its did:key"
}

control {
  name: "the-assertion-is-s-about-and-the"
  msg: "the assertion is ${iss}'s about ${sub}, and the request names ${client}"
}

control {
  name: "laye-knows-no-node"
  msg: "laye knows no node ${client}"
}

control {
  name: "the-assertion-is-for-not"
  msg: "the assertion is for ${aud}, not ${token-address}"
}

control {
  name: "the-assertion-is-out-of-its-time"
  msg: "the assertion is out of its time"
}

control {
  name: "the-assertion-was-already-presented"
  msg: "the assertion ${jti} was already presented"
}

control {
  name: "laye-issues-for-a-code-alone"
  msg: "laye issues for a code alone"
}

control {
  name: "the-code-is-not-this-nodes-not"
  msg: "the code is not this node's, not for here, or the verifier is not its"
}

control {
  name: "nothing-presented-is-a-root-or-an"
  msg: "nothing presented is a root, or an account a root invited"
}

control {
  name: "the-binding-was-reached-by-no-longer"
  msg: "the binding ${person} was reached by no longer verifies: ${error}"
}

control {
  name: "the-binding-was-reached-by-is-signed"
  msg: "the binding ${person} was reached by is signed by a key laye no longer trusts"
}

control {
  name: "the-binding-kept-is-s-not-s"
  msg: "the binding kept is ${canonical-id}'s, not ${person}'s"
}

control {
  name: "is-not-a-root-and-only-a"
  msg: "${did} is not a root, and only a root invites"
}

control {
  name: "a-root-signs-what-it-asks-of"
  msg: "a root signs what it asks of invitations"
}

control {
  name: "an-invitation-is-accounts-provider-account-email"
  msg: `an invitation is {"accounts": [{"provider", "account"}], "email"}, or a link: {"seats", "email"}`
}

control {
  name: "a-withdrawal-is-id"
  msg: `a withdrawal is {"id"}, or {"id", "account"} for one who claimed a link`
}

control {
  name: "a-link-has-at-least-one-seat"
  msg: "an invitation link lets at least one person claim it"
}

control {
  name: "a-link-names-no-accounts"
  msg: "an invitation names the accounts it lets in, or is a link with seats, not both"
}

control {
  name: "laye-holds-no-such-link"
  msg: "laye holds no invitation link with the code this browser carries"
}

control {
  name: "the-link-was-withdrawn"
  msg: "the invitation link this browser carries was withdrawn"
}

control {
  name: "an-invitation-is-made-by-somebody"
  msg: "An invitation is made by somebody, and this request says nobody: it carries no signature and no session."
}

control {
  name: "laye-made-an-invitation-and-does-not-hold-it"
  msg: "laye made invitation ${id} and does not find it among the ones it holds"
}

control {
  name: "laye-holds-no-such-sigil"
  msg: "laye holds no sigil ${sigil}"
}

control {
  name: "a-link-is-claimed-by-an-account"
  msg: "an invitation link is claimed by signing in with an account, and none was proven"
}

control {
  name: "was-kicked-from-this-link"
  msg: "${account} was kicked from this invitation link"
}

control {
  name: "the-invitation-was-claimed-already"
  msg: "this invitation has already been claimed"
}

control {
  name: "the-invitation-expired"
  msg: "this invitation has expired"
}

control {
  name: "every-seat-of-the-link-is-taken"
  msg: "the invitation link let ${seats} in, and every one of them is taken"
}

control {
  name: "claimed-no-seat-of-invitation"
  msg: "${account} claimed no seat of invitation ${id}"
}

control {
  name: "is-kicked-from-invitation-already"
  msg: "${account} is kicked from invitation ${id} already"
}

control {
  name: "invitation-is-no-link"
  msg: "invitation ${id} is no link: it names the accounts it lets in"
}

control {
  name: "the-link-was-not-drawn-as-a-qr-code"
  msg: "the invitation link was not drawn as a QR code: ${error}"
}

control {
  name: "is-not-a-did-key"
  msg: "${did} is not a did:key: ${error}"
}

control {
  name: "is-not-an-ed25519-key"
  msg: "${did} is not an ed25519 key: ${error}"
}

control {
  name: "the-signature-is-not-base64url"
  msg: "the signature is not base64url: ${error}"
}

control {
  name: "the-signature-is-not-s-over-the"
  msg: "the signature is not ${did}'s over the challenge"
}

control {
  name: "nothing-presented-is-one-of-layes-root"
  msg: "nothing presented is one of laye's root identities"
}

control {
  name: "every-question-is-answered-already"
  msg: "every question is answered already"
}

control {
  name: "offers-no"
  msg: "${question} offers no ${p}"
}

control {
  name: "nothing-is-chosen-for"
  msg: "nothing is chosen for ${question}"
}

control {
  name: "each-question-says-itself-and-has-options"
  msg: "each question says itself and has options, and ${question} does not"
}

control {
  name: "on-at"
  msg: "on ${day} at ${time}"
}

control {
  name: "and"
  msg: "${rest} and ${last}"
}

control {
  name: "what-waits-for-does-not-read"
  msg: "what waits for ${did} does not read: ${error}"
}

control {
  name: "does-not-read"
  msg: "${key} does not read: ${error}"
}

control {
  name: "task-does-not-read"
  msg: "Task ${id} does not read: ${error}"
}

control {
  name: "is-the-agent-of-another-node-than"
  msg: "${called} is the agent of another node than the one that hands this: it was not collected"
}

control {
  name: "what-waits-for-kept-changing-under-laye"
  msg: "what waits for ${called} kept changing under laye"
}

control {
  name: "nothing-waits-for-at-this-laye"
  msg: "nothing waits for ${did} at this laye"
}

control {
  name: "no-collection-that-waits-for-is"
  msg: "no collection that waits for ${did} is ${id}"
}

control {
  name: "it-waits-no-more-to-take-back"
  msg: "it waits no more, so it is not taken back: ${says}"
}

control {
  name: "only-who-said-it-takes-it-back"
  msg: "${from} said it, and only ${from} takes it back"
}

control {
  name: "nothing-that-waits-for-is-that"
  msg: "nothing that waits for ${did} is that"
}

control {
  name: "nothing-that-waits-for-asks-a-question"
  msg: "nothing that waits for ${to} asks a question"
}

control {
  name: "no-turn-of-has-ended-to-dismiss"
  msg: "no turn of ${to} stands to dismiss"
}

control {
  name: "nothing-that-waits-for-is"
  msg: "nothing that waits for ${to} is ${id}"
}

control {
  name: "nothing-that-waits-for-is-among-those"
  msg: "nothing that waits for ${to} is among those"
}

control {
  name: "tried-times-and-another-write-came-between"
  msg: "tried ${tries} times, and another write came between each"
}

control {
  name: "was-kept-already"
  msg: "${key} was kept already"
}

control {
  name: "does-not-read-2"
  msg: "${asked}${id} does not read: ${error}"
}

control {
  name: "what-asks-kept-changing-under-laye"
  msg: "what ${did} asks kept changing under laye"
}

control {
  name: "what-waits-for-is-its-nodes-to"
  msg: "what waits for ${to} is its node's to run"
}

control {
  name: "a-nodes-own-agent-has-no-fork"
  msg: "a node's own agent has no fork to release it into"
}

control {
  name: "what-waits-for-is-not-released-into"
  msg: "what waits for ${to} is not released into ${said}"
}

control {
  name: "they-are-not-one-persons-agents"
  msg: "they are not one person's agents"
}

control {
  name: "what-waits-for-it-kept-changing-under"
  msg: "what waits for it kept changing under laye"
}

control {
  name: "is-not-admitted-at-laye-so-laye"
  msg: "${did} is not admitted at laye, so laye knows nobody's row to deliver to"
}

control {
  name: "the-admission-of-names-no-key-that"
  msg: "the admission of ${did} names no key that admitted it"
}

control {
  name: "no-person-said-yes-at-laye-to"
  msg: "no person said yes at laye to ${by}, the key that admitted ${did}, so laye knows nobody's row to deliver to"
}

control {
  name: "an-act-is-did-act"
  msg: `an act is {"did", "act"}: ${error}`
}

control {
  name: "into-takes-into-the-agent-it-is"
  msg: "into takes into, the agent it is released into"
}

control {
  name: "hold-takes-until-as-rfc-3339"
  msg: "hold takes until, as RFC 3339"
}

control {
  name: "edit-takes-the-id-and-what-it"
  msg: "edit takes the id and what it says"
}

control {
  name: "is-no-act-release-into-hold-later"
  msg: "${other} is no act: release, into, hold, later, cancel, dismiss, edit, choose, next"
}

control {
  name: "label-names-the-key-asking-which-the"
  msg: "label names the key asking, which the person reads before saying yes"
}

control {
  name: "did-is-no-did-key"
  msg: "did is no did:key: ${error}"
}

control {
  name: "the-sign-in-was-not-written-down"
  msg: "the sign-in was not written down"
}

control {
  name: "that-user-code-is-taken-ask-again"
  msg: "that user code is taken; ask again"
}

control {
  name: "no-sign-in-waits-under-this-code"
  msg: "no sign-in waits under this code"
}

control {
  name: "this-sign-in-waited-past-its-time"
  msg: "this sign-in waited past its time"
}

control {
  name: "this-sign-in-was-already-said-yes"
  msg: "this sign-in was already said yes to"
}

control {
  name: "this-sign-in-was-denied"
  msg: "this sign-in was denied"
}

control {
  name: "the-no-was-not-written-down"
  msg: "the no was not written down"
}

control {
  name: "the-yes-was-not-written-down"
  msg: "the yes was not written down"
}

control {
  name: "the-sign-in-changed-while-you-said"
  msg: "the sign-in changed while you said yes; look again"
}

control {
  name: "no-sign-in-is-held-under-this"
  msg: "no sign-in is held under this device code"
}

control {
  name: "does-not-read-3"
  msg: "${at-code} does not read"
}

# "this was never the real thing"
control {
  name: "the-page-for-a-person-is-gone"
  msg: "This page is gone. It was never the real thing. What it did is written down in laye's LOST.md, and is not rebuilt yet."
}

control {
  name: "waiting-for-the-person-at-laye-me"
  msg: "waiting for the person at ${approve-at}/laye/me"
}

control {
  name: "the-signature-does-not-verify"
  msg: "the signature does not verify: ${error}"
}

control {
  name: "the-signature-is-for-and-this-is"
  msg: "the signature is for ${aud}, and this is ${origins}"
}

control {
  name: "the-signature-ended-at"
  msg: "the signature ended at ${exp}"
}

control {
  name: "the-signature-lasts-past-the-seconds-one"
  msg: "the signature lasts past the ${max-life} seconds one may"
}

control {
  name: "the-signatures-jti-is-not-16-bytes"
  msg: "the signature's jti ${jti} is not 16 bytes in hex"
}

control {
  name: "is-not-a-key-that-asks-the-phone"
  msg: "${signer} is no key of the person whose phone this is, and asks nothing on it"
}

control {
  name: "a-question-on-the-phone-is-signed"
  msg: "a question reaches a phone only signed, and this is not"
}

control {
  name: "this-laye-reaches-no-phone"
  msg: "this laye's settings name no phone to ask on"
}

control {
  name: "nobody-administers-this-laye"
  msg: "nobody administers this laye, so there is nobody to ask"
}

control {
  name: "nobody-answered-on-the-phone"
  msg: "nobody answered on the phone in time"
}

control {
  name: "the-phone-was-not-asked"
  msg: "the phone was not asked: ${error}"
}

control {
  name: "is-not-a-key-laye-takes-to"
  msg: "${signer} is not a key laye takes to admit a session's key"
}

control {
  name: "a-key-does-not-admit-itself"
  msg: "a key does not admit itself"
}

control {
  name: "label-is-what-the-session-is-called"
  msg: "label is what the session is called, and is required"
}

control {
  name: "is-already-held"
  msg: "${did} is already held"
}

control {
  name: "is-not-who-gives-a-name"
  msg: "${given} is not who gives a name: ${givers}"
}

control {
  name: "what-is-kept-at-does-not-read"
  msg: "what is kept at ${at} does not read: ${error}"
}

control {
  name: "the-session-does-not-verify"
  msg: "the session does not verify: ${error}"
}

control {
  name: "the-session-is-s-and-this-laye"
  msg: "the session is ${iss}'s, and this laye is ${laye}"
}

control {
  name: "the-token-is-no-persons-session"
  msg: "the token is no person's session"
}

control {
  name: "the-session-is-over"
  msg: "the session is over"
}

control {
  name: "the-doors-session-does-not-verify"
  msg: "the door's session does not verify: ${error}"
}

control {
  name: "the-doors-session-is-s-and-this"
  msg: "the door's session is ${iss}'s, and this laye is ${laye}"
}

control {
  name: "the-token-is-no-doors-session"
  msg: "the token is no door's session"
}

control {
  name: "the-doors-session-is-over"
  msg: "the door's session is over"
}

# "just give laye it's own tablet"
# The Tablet of Reach, where a line of it does not read.
control {
  name: "a-line-of-the-tablet-is-about-reach"
  msg: "The Tablet of Reach holds lines about REACH, and this one is not: ${line}"
}

control {
  name: "a-line-of-the-tablet-grants-nothing"
  msg: "This line of the Tablet of Reach says by whom, and names no level that can be granted: ${line}"
}

control {
  name: "a-line-of-the-tablet-names-nobody-after-by"
  msg: "This line of the Tablet of Reach names nobody after by who can grant: ${line}"
}

# 「[Opus 5.6] Two ways of granting that do not know about each other:」
# "which is not something I want."
control {
  name: "the-tablet-of-reach-does-not-let-you-grant"
  msg: "laye's Tablet of Reach does not name you after by for ${level}, so you cannot grant it."
}

control {
  name: "a-line-of-the-tablet-names-no-path"
  msg: "This line of the Tablet of Reach names no path: ${line}"
}

control {
  name: "a-line-of-the-tablet-names-no-level"
  msg: "This line of the Tablet of Reach names no level: ${line}"
}

control {
  name: "a-line-of-the-tablet-names-what-is-no-level"
  msg: "This line of the Tablet of Reach names ${level}, which is not a level: ${line}"
}

control {
  name: "a-path-of-the-tablet-is-quoted"
  msg: "A path of the Tablet of Reach stands in single quotes, and ${path} does not: ${line}"
}

control {
  name: "a-path-is-in-the-tablet-twice"
  msg: "${path} is in the Tablet of Reach twice"
}

control {
  name: "the-tablet-of-reach-does-not-hold-it-for-you"
  msg: "laye's Tablet of Reach does not hold ${path} for you."
}
