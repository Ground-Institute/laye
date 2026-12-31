// 「[Opus 5.6] bun test src/front.test.ts」

import assert from "node:assert/strict";
import { test } from "node:test";
import { administers, asksItsOwn, itsName, signsInElsewhere, askedBehind, saysWhy, ALONE, atItsName, inTurn, whoIsAsked, own, HANDS_ON, KEPT, KEPT_FOR, Kept, whoAsks, NOT_HELD_FOR, NotHeld, cAnswered, events, handedOn, handedOnByC, halves, merged, notAnswered, refused, BEHIND, Watched, inTime, onTheRow, ownFailure, remembersNotHeld, rowAsJson, onTheWatch, keeps, routine, ROUTINE_WITHIN } from "./front";

const LAYE = "laye.ground.institute";
const at = (href) => new URL(href);

test("at laye's name, everything is handed on as it came, who administers it too", () => {
  for (const path of ["/", "/laye/administrator/alice", "/laye/me", "/laye/passkey/signin/begin", "/auth/token", "/laye/invitations", "/health", "/peer"]) {
    assert.equal(handedOn(at(`https://laye.ground.institute${path}`), LAYE), true, path);
  }
});

test("at its own name, C is the peer it always was", () => {
  for (const path of ["/", "/health", "/peer", "/laye/administrator/alice", "/laye/me"]) {
    assert.equal(handedOn(at(`https://c.example${path}`), LAYE), false, path);
  }
});

test("what waits is shown whole: C's and the laye behind C's", () => {
  assert.deepEqual(merged({ collected: [{ did: "a" }] }, { collected: [{ did: "b" }] }), { collected: [{ did: "a" }, { did: "b" }] });
  assert.deepEqual(merged({ collected: [] }, { error: "down" }), { collected: [] });
});

// 「[Opus 5.5] An event stream is read as mycelia reads it: each whole event's data, null」
// 「[Opus 5.5] for one that carries none, and what is not whole yet kept for the next piece.」
test("what the laye behind C says on its watch is read event by event", () => {
  const first = events('data: {"collected":[]}\n\n: still here\n\ndata: {"coll');
  assert.deepEqual(first.events, ['{"collected":[]}', null]);
  assert.equal(first.rest, 'data: {"coll');
  const second = events(first.rest + 'ected":[{"did":"a"}]}\n\n');
  assert.deepEqual(second.events, ['{"collected":[{"did":"a"}]}']);
  assert.equal(second.rest, "");
});

// 「[Opus 5.5] News reaches a session off the row: the laye behind C's row, C's items after.」
test("a watch the laye behind C did not answer is not held on C's half alone", async () => {
  let woken = 0;
  const atC = async () => ++woken;
  const down = await halves(async () => new Response("", { status: 502 }), atC);
  assert.equal(down.behind.status, 502, "the asker is not told it did not answer");
  assert.equal(down.atC, null);
  assert.equal(woken, 0, "C was woken for half a watch");
  const up = await halves(async () => new Response("", { status: 200 }), atC);
  assert.equal(up.atC, 1);
});

test("what did not answer of what waits is named, and a refusal is an answer", async () => {
  const at = (name: string, status: number) => ({ at: name, answered: new Response("no", { status }) });
  assert.deepEqual(await notAnswered([at("c", 200), at(BEHIND, 502)]), { not_answered: [{ at: BEHIND, status: 502, why: "no" }] });
  assert.deepEqual(await notAnswered([at("c", 404), at(BEHIND, 200)]), {});
  const bare = await notAnswered([{ at: BEHIND, answered: new Response(null, { status: 502 }) }]);
  assert.deepEqual(bare, { not_answered: [{ at: BEHIND, status: 502, why: "it answered 502, and nothing more" }] });
});

test("a half that could not be read is named on the watch, beside what the other holds", () => {
  const c = { at: "c", said: { collected: [{ did: "a" }] } };
  assert.deepEqual(onTheWatch([c, { at: BEHIND, said: { collected: [{ did: "b" }] } }]), { collected: [{ did: "a" }, { did: "b" }] });
  assert.deepEqual(onTheWatch([c, { at: BEHIND, said: { error: "etcd is down" } }]), {
    collected: [{ did: "a" }],
    not_answered: [{ at: BEHIND, status: 503, why: "etcd is down" }],
  });
  assert.deepEqual(onTheWatch([c, { at: BEHIND, said: { error: "no session", status: 401 } }]).not_answered, [{ at: BEHIND, status: 401, why: "no session" }]);
});

test("a watch refused holds what was answered whole, and no line mycelia takes for still being there", async () => {
  const page = "<html>\n\n<h1>502</h1>\n\n</html>\n\n";
  const answered = await refused(BEHIND, new Response(page, { status: 502 }));
  assert.equal(answered.status, 503);
  const said = await answered.text();
  assert.deepEqual(events(said).events, [], "mycelia reads an event in a refusal");
  assert.deepEqual(JSON.parse(said), { not_answered: [{ at: BEHIND, status: 502, why: page }] });
});

// "yeah, but the idea is, i have my own laye the C one in Cloudflare and AWS could technically go down and i am fine for laye's A2a"
test("a person's own laye says its half with the other named as not answering, and never as if it were all", () => {
  const said: any[] = [];
  const watch = new Watched(["c"], true, (event) => said.push(...events(event).events.map((data) => JSON.parse(String(data)))));
  watch.atC(0, { collected: [{ did: "a" }] });
  assert.deepEqual(said, [], "half a list was said as if it were the whole");
  watch.fromBehind({ error: "connection refused", status: 504 });
  assert.deepEqual(said.pop(), { collected: [{ did: "a" }], not_answered: [{ at: BEHIND, status: 504, why: "connection refused" }] });
  watch.atC(0, { collected: [] });
  assert.deepEqual(said.pop().collected, [], "a release is not said at once while the other is gone");
  watch.fromBehind({ collected: [{ did: "b" }] });
  assert.deepEqual(said.pop(), { collected: [{ did: "b" }] });
});

test("a laye behind it that fails before C's first word does not have C's half said as empty", () => {
  const said: any[] = [];
  const watch = new Watched(["c"], true, (event) => said.push(...events(event).events.map((data) => JSON.parse(String(data)))));
  watch.fromBehind({ error: "connection refused", status: 504 });
  assert.deepEqual(said, [], "nothing was said to wait before C said what does");
  watch.atC(0, { collected: [{ did: "a" }] });
  assert.deepEqual(said.pop().collected, [{ did: "a" }]);
});

test("with no laye behind it, what C holds is all of it", () => {
  const said: string[] = [];
  new Watched(["c"], false, (event) => said.push(event)).atC(0, { collected: [{ did: "a" }] });
  assert.deepEqual(said, ['data: {"collected":[{"did":"a"}]}\n\n']);
});

test("the laye behind C is waited for so long, and one that answered may go on saying", async () => {
  const never = (signal: AbortSignal) => new Promise<Response>((_, not) => signal.addEventListener("abort", () => not(signal.reason)));
  const late = await inTime(never, 10);
  assert.equal(late.status, 504);
  assert.equal(await late.text(), "Error: nothing was answered within 10 ms");
  const down = await inTime(async () => { throw new Error("connection refused"); }, 10);
  assert.deepEqual([down.status, await down.text()], [504, "Error: connection refused"]);
  let gives: AbortSignal | undefined;
  const up = await inTime(async (signal) => ((gives = signal), new Response("here")), 10);
  await new Promise((done) => setTimeout(done, 30));
  assert.equal(gives?.aborted, false, "a watch that answered is cut off");
  assert.equal(await up.text(), "here");
});

test("what C left on the row stands after the row's own", () => {
  const behind = { items: [{ name: "QNTX" }], deploys: [{ plugin: "p" }] };
  assert.deepEqual(onTheRow(behind, { items: [{ id: "n-1" }] }), {
    items: [{ name: "QNTX" }, { id: "n-1" }],
    deploys: [{ plugin: "p" }],
  });
  assert.deepEqual(onTheRow(null, { items: [{ id: "n-1" }] }), { items: [{ id: "n-1" }], deploys: [] });
  const at = (href) => new URL(href);
  assert.equal(rowAsJson(at("https://laye.ground.institute/am/statusline?format=json"), "GET"), true);
  assert.equal(rowAsJson(at("https://laye.ground.institute/am/statusline?format=tmux"), "GET"), false);
  assert.equal(rowAsJson(at("https://laye.ground.institute/am/statusline/n-1"), "GET"), false);
});

// "the refusals you want to keep, right? You don't want to lose the refusals."
test("a statusline answered as always is sent once in a thousand; one refused, failed or slow always is", () => {
  const usual = { trace: "f".repeat(32), method: "GET", path: "/am/statusline", status: 200, failed: false, took: 150 };
  assert.equal(routine(usual), true);
  assert.equal(routine({ ...usual, path: "/am/statusline/n-1" }), true);
  assert.equal(routine({ ...usual, took: ROUTINE_WITHIN - 1 }), true);
  const sent = {
    slow: { took: ROUTINE_WITHIN },
    refused: { status: 401, failed: true },
    "not found": { status: 404, failed: true },
    failed: { status: 503, failed: true },
    "thrown before it was answered": { status: undefined, failed: true },
    "said, not asked": { method: "POST", path: "/am/statusline/n-1" },
    "what waits": { path: "/laye/collected" },
    "a path under an item": { path: "/am/statusline/n-1/more" },
    "a path that begins alike": { path: "/am/statuslines" },
    "one in a thousand": { trace: "f".repeat(24) + "00000000" },
  };
  for (const [why, how] of Object.entries(sent)) assert.equal(routine({ ...usual, ...how }), false, why);

  let one = 0;
  for (let i = 0; i < 100_000; i++) if (!routine({ ...usual, trace: crypto.randomUUID().replaceAll("-", "") })) one++;
  assert.ok(one > 40 && one < 170, `${one} of 100,000 were sent, 100 are expected`);
});

test("a C that is told no name for laye hands nothing on", () => {
  assert.equal(handedOn(at("https://laye.ground.institute/laye/me"), undefined), false);
  assert.equal(handedOn(at("https://laye.ground.institute/laye/me"), ""), false);
});

// "how are we treating error's ? is any of it in line with the recent sacred-error work ?"
test("what C answers from 500 is C's own, to report; under it, the asker's", async () => {
  const error = JSON.stringify({ id: "c-1", severity: "error", context: { surface: "c" }, title: "C could not read or write what it keeps", why: "Exceeded allowed rows written.", at: "" });
  const refused = new Response(error, { status: 503 });
  assert.equal(await ownFailure(refused), error);
  assert.equal(await refused.text(), error, "the asker is still answered the Error whole");
  assert.equal(await ownFailure(new Response("{}", { status: 401 })), null);
  assert.equal(await ownFailure(new Response("{}", { status: 200 })), null);
});

// "you would think C being down, should bring the entire A2A down, how do you plan on making us more resilient still?"
test("C down is no answer: what C failed at, the laye behind C is asked", () => {
  assert.equal(cAnswered(new Response("{}", { status: 200 })), true);
  assert.equal(cAnswered(new Response("{}", { status: 401 })), true, "how C was asked is C's to answer");
  assert.equal(cAnswered(new Response("{}", { status: 503 })), false);
  assert.equal(cAnswered(new Response("{}", { status: 500 })), false);
  assert.equal(cAnswered(new Response("", { status: 404, headers: { [HANDS_ON]: "1" } })), false);
});

// "C being up matters"
// "like, duh, those will occur, many many many times over, and C should not care about bad senders, "
// "period."
// "nto the clients responsibility to play nice"
test("what C handed on says so, whole, so the laye behind C does not ask C again", async () => {
  const asked = new Request("https://laye.ground.institute/am/statusline/n-1", {
    method: "POST",
    headers: { Authorization: "Signed x" },
    body: "said",
  });
  const on = handedOnByC(asked);
  assert.equal(on.headers.get(HANDS_ON), "1");
  assert.equal(on.headers.get("Authorization"), "Signed x");
  assert.equal(on.url, asked.url);
  assert.equal(await on.text(), "said");
});

// "C being up matters"
test("a GET C holds nothing of is not asked of C again for a while, and then is", () => {
  let now = 0;
  const notHeld = new NotHeld(() => now);
  const href = "https://laye.ground.institute/am/statusline/n-1";
  assert.equal(notHeld.has(href), false);
  notHeld.add(href);
  now = NOT_HELD_FOR - 1;
  assert.equal(notHeld.has(href), true);
  assert.equal(notHeld.has("https://laye.ground.institute/am/statusline/n-2"), false);
  now = NOT_HELD_FOR;
  assert.equal(notHeld.has(href), false, "C is asked again once the while is over");
  const laye = (path) => at(`https://laye.ground.institute${path}`);
  assert.equal(remembersNotHeld(laye("/am/statusline/n-1"), "GET"), true);
  assert.equal(remembersNotHeld(laye("/a2a/Slate/tasks/01a1"), "GET"), true);
  assert.equal(remembersNotHeld(laye("/a2a/Slate/message:send"), "POST"), false, "what is said is always C's to take");
  assert.equal(remembersNotHeld(laye("/laye/collected"), "GET"), false, "what waits is shown whole");
});


// "c should not care about a bad sender"
test("the same ask within KEPT_FOR is answered as before, without asking C again", async () => {
  let now = 0;
  const kept = new Kept(() => now);
  const ask = (auth) => new Request("https://laye.ground.institute/am/statusline/n-1", { headers: auth ? { Authorization: auth } : {} });
  const key = Kept.key(ask("Bearer a"), "Bearer a", false);
  assert.equal(await kept.get(key), null);
  const given = await kept.keep(key, Response.json({ said: 1 }, { status: 200 }));
  assert.deepEqual(await given.json(), { said: 1 });
  now = KEPT_FOR - 1;
  const again = await kept.get(key);
  assert.equal(again.status, 200);
  assert.equal(again.headers.get(KEPT), String(KEPT_FOR - 1), "a kept answer says it was kept, and since when");
  assert.equal(given.headers.get(KEPT), null, "C's own answer does not");
  assert.deepEqual(await again.json(), { said: 1 });
  assert.equal(await kept.get(Kept.key(ask("Bearer b"), "Bearer b", false)), null, "who asked is part of the ask");
  now = KEPT_FOR;
  assert.equal(await kept.get(key), null, "after KEPT_FOR C is asked again");
});

test("a signed ask is kept by who signed it, and one that does not verify for no one", async () => {
  const signerOf = (authorization) => ({ "Signed one": "did:key:a", "Signed two": "did:key:a" })[authorization] || null;
  assert.equal(whoAsks("Signed one", signerOf), "signed did:key:a");
  assert.equal(whoAsks("Signed two", signerOf), whoAsks("Signed one", signerOf), "a fresh signature by the same key is the same asker");
  assert.equal(whoAsks("Signed forged", signerOf), null);
  assert.equal(whoAsks("Bearer s", signerOf), "Bearer s");
  assert.equal(whoAsks(null, signerOf), "");
  const kept = new Kept(() => 0);
  const ask = new Request("https://c.example/am/statusline/n-1");
  assert.equal(Kept.key(ask, null, false), null);
  const answered = Response.json({ said: 1 });
  assert.equal(await kept.keep(null, answered), answered, "kept for no one, answered as it came");
  assert.equal(await kept.get(null), null);
});

// "c should not care about a bad sender"
test("what one machine kept, another machine of the data centre gives without asking C", async () => {
  let now = 0;
  const store = new Map();
  const shared = { match: async (r) => store.get(r.url)?.clone() ?? undefined, put: async (r, res) => void store.set(r.url, res) };
  const one = new Kept(() => now, shared);
  const other = new Kept(() => now, shared);
  const key = Kept.key(new Request("https://c.example/am/statusline/n-1"), "signed did:key:a", false);
  await one.keep(key, Response.json({ said: 1 }, { headers: { "x-c-hands-on": "1" } }));
  now = 1_000;
  const given = await other.get(key);
  assert.equal(given.headers.get(KEPT), "1000");
  assert.equal(given.headers.get("x-c-hands-on"), "1");
  assert.equal(given.headers.get("cache-control"), null, "how long it is kept is the cache's, not the asker's");
  assert.deepEqual(await given.json(), { said: 1 });
  assert.equal(await other.get(Kept.key(new Request("https://c.example/am/statusline/n-1"), "signed did:key:b", false)), null, "nobody else's");
  now = KEPT_FOR;
  assert.equal(await new Kept(() => now, shared).get(key), null, "after KEPT_FOR C is asked again");
});

test("what the shared cache fails at is reported, and the asker answered anyway", async () => {
  const failures = [];
  const broken = { match: async () => { throw new Error("no match"); }, put: async () => { throw new Error("no put"); } };
  const kept = new Kept(() => 0, broken, (why) => failures.push(String(why)));
  const key = Kept.key(new Request("https://c.example/am/statusline/n-2"), "", false);
  assert.deepEqual(await (await kept.keep(key, Response.json({ said: 2 }))).json(), { said: 2 });
  assert.equal(await new Kept(() => 0, broken, (why) => failures.push(String(why))).get(key), null);
  assert.deepEqual(failures, ["Error: no put", "Error: no match"]);
});

// "so LGI doesnt own my own users, those stay mine."
// "so comms stay online, even when working on a QNTX heavily"
test("what a person's own agents say is their own laye's, and C's when that laye does not take it", async () => {
  const said = () => new Request(`https://${LAYE}/a2a/Slate/message:send`, { method: "POST", body: "the build on k is red" });
  const atC = async (r) => new Response(`C kept ${await r.text()}`, { headers: { alone: r.headers.get(ALONE) } });
  const told = [];
  const tell = (where, why) => told.push([where, why]);
  const took = await own(said(), async (r) => new Response(`theirs kept ${await r.text()} ${r.headers.get(HANDS_ON)}`), () => assert.fail("C was asked again"), tell);
  assert.equal(await took.text(), "theirs kept the build on k is red 1");
  const down = async (r) => { await r.text(); throw new Error("connection refused"); };
  const answers = (status) => async () => new Response("no", { status });
  for (const behind of [down, answers(502), answers(404)]) {
    const kept = await own(said(), behind, atC, tell);
    assert.equal(kept.headers.get("alone"), "1");
    assert.equal(await kept.text(), "C kept the build on k is red");
  }
  assert.deepEqual(told, [
    ["their own laye", null],
    ["C", "their own laye did not take it: Error: connection refused"],
    ["C", "their own laye did not take it: it answered 502: no"],
    ["C", "their own laye did not take it: it answered 404: no"],
  ]);
});

// "C will still be my C,"
// "the one of Brandon."
// "but LGI would be getting its own CFLaye"
test("what one CFLaye does not hold is asked of the next, and what it holds is not", async () => {
  const said = () => new Request(`https://${LAYE}/a2a/Slate/message:send`, { method: "POST", body: "the build on k is red" });
  const next = async (r: Request) => new Response(`the next took ${await r.text()}`);
  const answers = (status: number, headers = {}) => async (r: Request) => {
    await r.text();
    return new Response("here", { status, headers });
  };
  for (const here of [answers(404, { [HANDS_ON]: "1" }), answers(401), answers(403), answers(503)]) {
    assert.equal(await (await inTurn(here, next)(said())).text(), "the next took the build on k is red");
  }
  const never = () => assert.fail("the next was asked");
  assert.equal(await (await inTurn(answers(200), never)(said())).text(), "here");
  assert.equal((await inTurn(answers(400), never)(said())).status, 400, "how it was asked is said here");
  assert.equal((await inTurn(answers(404, { [HANDS_ON]: "own" }), never)(said())).headers.get(HANDS_ON), "own");
  assert.equal((await inTurn(answers(403), null)(said())).status, 403, "alone, its refusal stands");
});

test("the next is asked at its own name, as it came", async () => {
  const asked = new Request(`https://${LAYE}/am/statusline/n-1?format=json`, { method: "POST", headers: { Authorization: "Signed x" }, body: "said" });
  const at = atItsName(asked, "c.example");
  assert.equal(at.url, "https://c.example/am/statusline/n-1?format=json");
  assert.equal(at.method, "POST");
  assert.equal(at.headers.get("Authorization"), "Signed x");
  assert.equal(await at.text(), "said");
});

test("one no key admits at is not woken while there is a next one", () => {
  const here = async () => new Response("here");
  const next = async () => new Response("next");
  assert.deepEqual(whoIsAsked(here, next, false), [next]);
  assert.deepEqual(whoIsAsked(here, next, true), [here, next]);
  assert.deepEqual(whoIsAsked(here, null, false), [here], "alone, it answers for itself");
});

// "and users and login"
test("who somebody is, and mycelia's session, are remembered for nobody", () => {
  const kept = (path: string) => keeps(new URL(`https://laye.ground.institute${path}`), "GET");
  for (const path of ["/laye/passkey/me", "/laye/door/home?door=x", "/laye/door/home/result?home=x"]) assert.equal(kept(path), false, path);
  assert.equal(kept("/am/statusline/01a1"), true);
});

// "I should be running on my laye, me being myself as my own operator with my own agents."
test("a session that has C as its laye is answered whole there, and nobody else is", async () => {
  const asks = (path: string, signed = true, atC = true, host = "c.example") => asksItsOwn(new URL(`https://${host}${path}`), "c.example", () => signed, atC);
  assert.equal(asks("/am/statusline"), true);
  assert.equal(asks("/a2a/Slate/message:send"), true);
  assert.equal(asks("/laye/asked", true, false), true, "a question for the person's phone");
  assert.equal(asks("/laye/asked/a1", true, false), true);
  assert.equal(asks("/am/statusline", false), false, "signed for another name: the laye behind, or the CFLaye in front, passes it on");
  assert.equal(asks("/am/statusline", true, true, "laye.example"), false);
  assert.equal(asks("/laye/kept/import"), false);
  assert.equal(asks("/laye/collected/watch"), false);
  assert.equal(asks("/mcp/laye", true, false), false, "C stands for nothing else of the laye behind it");

  let at = "";
  const behind = askedBehind("laye.example", async (asked) => ((at = asked.url), new Response("yes")));
  assert.equal(await (await behind(new Request("https://c.example/laye/asked/a1"))).text(), "yes");
  assert.equal(at, "https://laye.example/laye/asked/a1");
  const down = await askedBehind("laye.example", () => Promise.reject(new Error("refused")))(new Request("https://c.example/laye/asked/a1"));
  assert.equal(down.status, 502);
  assert.equal((await down.json<{ error: string }>()).error, "laye.example was asked, and did not answer: Error: refused");
});

// "Bare error violated error axiom"
test("what the laye behind fails at is said by name, with all that came back", async () => {
  const send = () => new Request(`https://${LAYE}/a2a/Nobody/message:send`, { method: "POST", body: "hello" });
  const through = (answered: () => Promise<Response>) => saysWhy(LAYE, answered)(send());
  const error = async (r: Response) => (await r.json<{ error: string }>()).error;

  const down = await through(() => Promise.reject(new Error("Network connection lost.")));
  assert.equal(down.status, 502);
  assert.equal(await error(down), `${LAYE} was asked, and did not answer: Error: Network connection lost.`);

  const bare = await through(async () => new Response(null, { status: 502, statusText: "Bad Gateway", headers: { Via: "1.1 Caddy", "Content-Length": "0" } }));
  assert.equal(bare.status, 502);
  assert.equal(bare.headers.get("Via"), "1.1 Caddy");
  assert.equal(bare.headers.get("Content-Length"), null, "the length of the page is not the length of this");
  assert.equal(await error(bare), `${LAYE} was asked, and answered 502 Bad Gateway: nothing more`);

  const page = `<html>${"origin is unreachable ".repeat(400)}</html>`;
  assert.equal(await error(await through(async () => new Response(page, { status: 521, headers: { "Content-Type": "text/html" } }))), `${LAYE} was asked, and answered 521: ${page}`, "what came is said whole");

  for (const its of [Response.json({ error: "its own" }, { status: 503 }), new Response("no such agent", { status: 404 }), new Response("yes")]) {
    assert.equal(await through(async () => its), its, "what it says itself passes as it is");
  }
});

// "laye should be your own, C."
test("what the CFLaye in front asks of C alone is not given to the session for its whole row", async () => {
  const kept = new Kept(() => 0);
  const ask = new Request("https://c.example/am/statusline?format=json");
  await kept.keep(Kept.key(ask, "signed did:key:a", false), new Response("C alone"));
  assert.equal(await kept.get(Kept.key(ask, "signed did:key:a", true)), null);
  await kept.keep(Kept.key(ask, "signed did:key:a", true), new Response("whole"));
  assert.equal(await (await kept.get(Kept.key(ask, "signed did:key:a", false)))?.text(), "C alone");
});

// "laye.sbvh.nl is my laye"
test("a laye is itself at each of its names, and signs in at the one its passkey is of", () => {
  const [own, also] = ["c.example", "laye.one.example, other.example"];
  const at = (host: string, path = "/am/statusline") => new URL(`https://${host}${path}`);
  assert.equal(itsName(at("c.example"), own, also), "c.example");
  assert.equal(itsName(at("laye.one.example"), own, also), "laye.one.example");
  assert.equal(itsName(at("other.example"), own, also), "other.example");
  assert.equal(itsName(at("laye.example"), own, also), "c.example", "another laye's name is none of its own");
  assert.equal(itsName(at("laye.one.example"), own, undefined), "c.example");
  assert.equal(asksItsOwn(at("laye.example"), itsName(at("laye.example"), own, also), () => true, true), false);

  const home = "/laye/door/home?door=x%2Fy";
  assert.equal(signsInElsewhere(at("laye.one.example", home), "GET", own, also), `https://c.example${home}`);
  assert.equal(signsInElsewhere(at("c.example", home), "GET", own, also), null, "there it is at the right name");
  assert.equal(signsInElsewhere(at("laye.one.example", "/laye/door/home/result?home=x"), "GET", own, also), null, "mycelia collects where it asked");
  assert.equal(signsInElsewhere(at("laye.one.example", home), "GET", undefined, also), null);
});

// "me being myself as my own operator"
test("a person's own laye says itself who administers it, to whoever asks", () => {
  const asks = (at: string, administrator: string | undefined = "one") => administers(new URL(at), "GET", "c.example", administrator);
  assert.deepEqual(asks("https://c.example/laye/administrator/one"), { administers: true, administrator: "one" });
  assert.deepEqual(asks("https://c.example/laye/administrator/two"), { administers: false, administrator: "two" });
  assert.equal(asks("https://laye.example/laye/administrator/one"), null, "the laye behind says it of itself");
  assert.equal(asks("https://c.example/laye/administrator/one", ""), null);
});
