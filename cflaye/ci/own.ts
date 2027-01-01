// "yeah, but the idea is, i have my own laye the C one in Cloudflare and AWS could technically go down and i am fine for laye's A2a"
// "i care about a couple of things"
// "agent harness sessions"
// "them receiving and being able to send"
// "Code that lands on main has ran somewhere before."
// 「[Opus 5.6] A person's own CFLaye, at laye's name, with the laye behind it not there, as Cloudflare's own」
// 「[Opus 5.6] runtime runs it: one of their agents says something to another, the person sees it on the watch」
// 「[Opus 5.6] as it is said, lets it go, and it is received. What nobody lets go goes by itself.」
//
// "but my messages should be C not lgi"
// 「[Opus 5.6] Asked at its own name's front, or through another CFLaye that stands at laye's name (lgi).」
//
// 「[Opus 5.6] bun ci/own.ts [through another]」

import { createHash, generateKeyPairSync, randomBytes, sign, type KeyObject } from "node:crypto";
import { mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const through = process.argv[2] === "through";
// 「[Opus 5.6] A port each: on GitHub the walk before this one was still answering at it, 2026-12-28 20:28 UTC.」
const PORT = through ? 8796 : 8790;
const LAYE = "laye.localhost";
const OWN = "c.localhost";
// "laye.sbvh.nl is my laye"
const ALSO = "mine.localhost";
const WAIT = 12;
const ALPHABET = "123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz";
type Key = { did: string; key: KeyObject; kept: string };

function base58(bytes: Uint8Array): string {
  let n = BigInt("0x" + Buffer.from(bytes).toString("hex"));
  let out = "";
  for (; n > 0n; n /= 58n) out = ALPHABET[Number(n % 58n)] + out;
  return out;
}

function fresh(): Key {
  const { publicKey, privateKey } = generateKeyPairSync("ed25519");
  const pub = Buffer.from(publicKey.export({ format: "jwk" }).x as string, "base64url");
  const seed = Buffer.from(privateKey.export({ format: "jwk" }).d as string, "base64url");
  return {
    did: `did:key:z${base58(Buffer.concat([Buffer.from([0xed, 0x01]), pub]))}`,
    key: privateKey,
    kept: Buffer.concat([Buffer.from([0x08, 0x01, 0x12, 0x40]), seed, pub]).toString("base64"),
  };
}

function token(k: Key, more: object): string {
  const part = (o: object) => Buffer.from(JSON.stringify(o)).toString("base64url");
  const claims = { iss: k.did, exp: Math.floor(Date.now() / 1000) + 600, jti: randomBytes(16).toString("hex"), ...more };
  const input = `${part({ alg: "EdDSA", typ: "JWT" })}.${part(claims)}`;
  return `${input}.${sign(null, Buffer.from(input), k.key).toString("base64url")}`;
}

const signed = (k: Key) => `Signed ${token(k, { sub: k.did, aud: `https://${LAYE}`, exp: Math.floor(Date.now() / 1000) + 60 })}`;

const [itself, signsIn, person, slate, alder, node] = [fresh(), fresh(), fresh(), fresh(), fresh(), fresh()];
const session = `Bearer ${token(signsIn, { sub: "alice", route: "github:1", label: "ROOT", aud: "laye person" })}`;

// "it arrives to me on my phone / via laye / as a live activity / and i answer from my phone"
// 「[Opus 5.6] Remote Notification Service as far as this walk needs it: what it was asked, in order, and the option」
// 「[Opus 5.6] the person pressed. Its answers are protobuf by hand: field 1 is start, 2 is proposal, 3 is Answer.」
const heard: { service: string; method: string; body: string; by: string }[] = [];
let pressed: string | null = null;
const field = (n: number, b: Uint8Array | string) => Buffer.concat([Buffer.from([(n << 3) | 2, Buffer.from(b).length]), Buffer.from(b)]);
// "we will never everpay a cent to cloudfront as along as we can do something on our side"
// 「[Fable 5.2] What agents want to say to each other is A2A2HService's. Its press is read with Answer, once this laye」
// 「[Fable 5.2] was told of it: field 1 is start, 2 a press, of which 1 is its number, 2 its option and 3 its action.」
const A2A2H = "rns.v1.A2A2HService";
const ACTIVITY = "rns.v1.ActivityService";
let pressedOn: { number: number; option: string; action: Buffer } | null = null;
const varint = (n: number) => {
  const out: number[] = [];
  for (; n > 127; n = Math.floor(n / 128)) out.push((n % 128) + 128);
  return Buffer.from([...out, n]);
};
const wide = (n: number, b: Uint8Array | string) => Buffer.concat([Buffer.from([(n << 3) | 2]), varint(Buffer.from(b).length), Buffer.from(b)]);
// 「[Fable 5.2] google.protobuf.Struct, of strings and of what holds them.」
type Held = { [name: string]: string | Held };
const struct = (of: Held): Buffer =>
  Buffer.concat(Object.entries(of).map(([name, value]) => wide(1, Buffer.concat([wide(1, name), wide(2, typeof value === "string" ? wide(3, value) : wide(5, struct(value)))]))));
const rns = Bun.serve({
  port: 0,
  async fetch(request) {
    const [service = "", method = ""] = new URL(request.url).pathname.split("/").slice(-2);
    const by = JSON.parse(Buffer.from((request.headers.get("Authorization") ?? "..").split(".")[1] ?? "", "base64url").toString() || "{}");
    heard.push({ service, method, body: Buffer.from(await request.arrayBuffer()).toString("utf8"), by: by.iss });
    if (method === "Start") return new Response(field(1, "started#1"));
    if (method !== "Answer") return new Response("");
    if (service === A2A2H) {
      const press = pressedOn ? [wide(2, Buffer.concat([Buffer.from([8]), varint(pressedOn.number), wide(2, pressedOn.option), wide(3, pressedOn.action)]))] : [];
      return new Response(Buffer.concat([field(1, "started#1"), ...press]));
    }
    return new Response(Buffer.concat([field(1, "started#1"), field(2, "Which colour?"), ...(pressed ? [field(3, field(1, pressed))] : [])]));
  },
});

// "i see, first of all, that should be me, and second of all, LGI also should get one, but it should be it's own namespace"
// 「[Opus 5.6] The person's own node: what it was handed back, and by whom.」
const handedBack: { path: string; by: string; aud: string[]; said: any }[] = [];
const nodeAt = Bun.serve({
  port: 0,
  async fetch(request) {
    const { iss, aud } = JSON.parse(Buffer.from((request.headers.get("Authorization") ?? "..").split(".")[1] ?? "", "base64url").toString() || "{}");
    handedBack.push({ path: new URL(request.url).pathname, by: iss, aud, said: await request.json() });
    // 「[Opus 5.6] Once it does not take it: it is handed again.」
    return handedBack.length === 1 ? new Response("the node starts", { status: 503 }) : Response.json({ task: "t" });
  },
});

const vars = { NODES: `${node.did}=http://localhost:${nodeAt.port}`, RNS: `http://localhost:${rns.port}`, RNS_PHONE: "operator", ADMINISTRATOR: "one", LAYE, KEEPS_OWN: "yes", WAIT_SECONDS: String(WAIT), ADMITTERS: person.did, SESSIONS_FROM: signsIn.did, C_KEY: itself.kept, PASSKEYS_OF: LAYE, PASSKEYS_AT: `https://${LAYE}`, OWN_NAME: OWN, ALSO_NAMED: ALSO, OPERATOR: "github:1", SIGNED_AT_TOO: `${OWN},${ALSO}` };
const root = join(import.meta.dir, "..");
const dir = mkdtempSync(join(tmpdir(), "own-"));
// 「[Opus 5.6] As cflaye/wrangler.jsonc says it, but for what a laye is told itself.」
async function as(name: string, more: object, besides: object): Promise<string> {
  const { default: cflaye } = await import(join(root, "wrangler.jsonc"));
  const { build: _, ...rest } = cflaye;
  const file = join(dir, `${name}.json`);
  writeFileSync(file, JSON.stringify({ ...rest, name, main: join(root, "src/sentry.ts"), vars: { ...cflaye.vars, ...more, NAME: name }, ...besides }));
  return file;
}
const told = through
  ? ["-c", await as("lgi", { LAYE, NEXT_AT: "c.localhost", ADMITTERS: "", SIGNED_AT_TOO: "", SESSIONS_FROM: signsIn.did, C_KEY: fresh().kept }, { services: [{ binding: "NEXT", service: "c" }] }), "-c", await as("c", vars, {})]
  : Object.entries(vars).flatMap(([name, value]) => ["--var", `${name}:${value}`]);
const wrangler = Bun.spawn(
  ["npx", "--yes", "wrangler@4.177.0", "dev", "--port", String(PORT), "--persist-to", join(dir, "kept"), ...told],
  { cwd: root, stdout: "inherit", stderr: "inherit", env: { ...process.env, CI: "1" } },
);

async function ask(said: string, path: string, init: RequestInit, want = 200): Promise<any> {
  const began = Date.now();
  const answered = await fetch(`http://localhost:${PORT}${path}`, { ...init, headers: { ...(init.headers as object), Host: LAYE } });
  const body = await answered.text();
  console.log(`${said} (${Date.now() - began} ms): ${answered.status} ${body.slice(0, 300)}`);
  if (answered.status !== want) throw new Error(`${said}: wanted ${want}, was answered ${answered.status}`);
  return JSON.parse(body);
}

// 「[Opus 5.6] The person's watch, as mycelia holds it: each whole it said, and when. curl reads it: Bun 1.3.9's node:http」
// 「[Opus 5.6] lost an event the Worker had written in 8 of 96 runs, and curl beside it had each of them.」
const whole: { at: number; list: any }[] = [];
const reads = { over: false, stop: () => {} };
async function watches(): Promise<void> {
  for (;;) {
    const watching = Bun.spawn(
      ["curl", "-sSN", "--fail-with-body", "-H", `Host: ${LAYE}`, "-H", `Authorization: ${session}`, `http://localhost:${PORT}/laye/collected/watch`],
      { stdin: "ignore", stdout: "pipe", stderr: "inherit" },
    );
    reads.stop = () => watching.kill();
    const decoder = new TextDecoder();
    let said = "";
    for await (const piece of watching.stdout) {
      said += decoder.decode(piece, { stream: true });
      for (let end = said.indexOf("\n\n"); end >= 0; end = said.indexOf("\n\n")) {
        const event = said.slice(0, end);
        said = said.slice(end + 2);
        if (event.startsWith("data: ")) whole.push({ at: Date.now(), list: JSON.parse(event.slice(6)) });
      }
    }
    const ended = await watching.exited;
    if (reads.over) return;
    if (ended !== 0) throw new Error(`the watch ended with curl's ${ended}: ${said}`);
  }
}

async function onTheWatch(what: string, since: number, is: (list: any) => boolean, within = 2_000): Promise<number> {
  while (Date.now() - since < within) {
    const seen = whole.find((one) => one.at >= since && is(one.list));
    if (seen) {
      console.log(`${what}: on the watch after ${seen.at - since} ms`);
      return seen.at;
    }
    await Bun.sleep(10);
  }
  throw new Error(`${what}: not on the watch within ${within} ms; last said ${JSON.stringify(whole.at(-1)?.list)}`);
}

const waiting = (list: any): string[] => list.collected.flatMap((c: any) => c.waiting.map((w: any) => w.says));

// 「[Opus 5.6] CBOR, as much as an attestation is made of (RFC 8949).」
const head = (kind: number, n: number) => Buffer.from(n < 24 ? [(kind << 5) | n] : n < 256 ? [(kind << 5) | 24, n] : [(kind << 5) | 25, n >> 8, n & 255]);
const int = (n: number) => (n < 0 ? head(1, -1 - n) : head(0, n));
const bytes = (b: Uint8Array) => Buffer.concat([head(2, b.length), b]);
const text = (t: string) => Buffer.concat([head(3, t.length), Buffer.from(t)]);
const map = (...of: Buffer[]) => Buffer.concat([head(5, of.length / 2), ...of]);
const url64 = (b: Uint8Array | string) => Buffer.from(b).toString("base64url");
const sha = (b: Uint8Array | string) => createHash("sha256").update(b).digest();

// "agent harness sessions"
// "them receiving and being able to send"
// 「[Opus 5.6] Two sessions that have C as their laye, by its own name, with the laye behind it not there.」
async function sessionsAtItsOwnName(): Promise<void> {
  const by = (k: Key, aud = OWN) => `Signed ${token(k, { sub: k.did, aud: `https://${aud}`, exp: Math.floor(Date.now() / 1000) + 60 })}`;
  const at = async (what: string, path: string, authorization: string, want: number, body?: string) => {
    const answered = await fetch(`http://localhost:${PORT}${path}`, { method: body ? "POST" : "GET", headers: { Host: OWN, Authorization: authorization }, body });
    const said = await answered.text();
    console.log(`at ${OWN}, ${what}: ${answered.status} ${said.slice(0, 200)}`);
    if (answered.status !== want) throw new Error(`${what}: wanted ${want}, was answered ${answered.status}`);
    return said;
  };
  await at("Slate keeps its name", "/i/name", by(slate), 200, JSON.stringify({ name: "Slate" }));
  await at("Alder says something", "/a2a/Slate/message:send", by(alder), 200, JSON.stringify({ message: { messageId: "o", role: "ROLE_USER", parts: [{ text: "said at C itself" }] } }));
  await ask("the person lets it go", "/laye/collected/release", { method: "POST", headers: { Authorization: session }, body: JSON.stringify({ to: slate.did }) });
  // 「[Opus 5.6] The CFLaye in front asks C for the same session at the same address, for what C holds alone.」
  const rowAt = `/am/statusline?format=json&at=${Date.now()}`;
  const alone = JSON.parse(await at("the CFLaye in front asks Slate's row", rowAt, by(slate, LAYE), 200));
  const whole = JSON.parse(await at("Slate reads its row", rowAt, by(slate), 200));
  if (alone.not_answered || !whole.not_answered?.[0]?.why.includes(`${LAYE} was asked, and did not answer`)) throw new Error("Slate's row does not say that the laye behind C did not answer");
  const row = whole.items;
  const notes = await Promise.all(row.map((item: { id: string }) => at("Slate receives it", `/am/statusline/${item.id}`, by(slate), 200)));
  if (!notes.some((note) => note.includes("said at C itself"))) throw new Error("Slate did not receive what was said at C itself");
  if (!JSON.parse(await at("who administers it, asked by nobody in particular", "/laye/administrator/one", "", 200)).administers) throw new Error("C does not say who administers it");
  const asked = await at("a question it was never asked, the laye behind not there", "/laye/asked/a1", by(slate), 502);
  if (!asked.includes(`${LAYE} was asked, and did not answer`)) throw new Error("who did not answer is not named");
  await asksThePerson(at, by);
  await pressedOnThePhone(at, by);
  await itsNodeHands(at, by);
  const also = await fetch(`http://localhost:${PORT}/am/statusline?format=json&at=${Date.now()}`, { headers: { Host: ALSO, Authorization: by(slate, ALSO) } });
  if (!(await also.json<{ not_answered?: unknown[] }>()).not_answered) throw new Error(`at ${ALSO}, C's other name, Slate is not answered whole`);
  const signsIn = await fetch(`http://localhost:${PORT}/laye/door/home?door=x`, { headers: { Host: ALSO }, redirect: "manual" });
  if (signsIn.headers.get("Location") !== `https://${OWN}/laye/door/home?door=x`) throw new Error(`a sign-in at ${ALSO} went to ${signsIn.headers.get("Location")}`);
  console.log(`at ${ALSO}, C is the same laye, and signs in at ${OWN}`);
  await at("signed for laye's name, a question C was never asked", "/laye/asked/a1", by(slate, LAYE), 404);
}

async function soon(what: string, is: () => boolean | Promise<boolean>, within = 10_000): Promise<void> {
  for (const until = Date.now() + within; Date.now() < until; await Bun.sleep(50)) if (await is()) return;
  throw new Error(`${what}: not within ${within} ms; the phone was asked ${heard.map((one) => one.method).join(", ")}`);
}

// "laye should be your own, C."
// "we will never everpay a cent to cloudfront as along as we can do something on our side"
// 「[Fable 5.2] What Alder wants to say comes up on the phone by this laye itself, with where the service tells it of a」
// 「[Fable 5.2] press. Told, it reads the press from the service once and lets the message go. Told by another word, it」
// 「[Fable 5.2] does nothing. It asked the service for no press before it was told.」
async function pressedOnThePhone(at: At, by: (k: Key) => string): Promise<void> {
  const spoken = () => heard.filter((one) => one.service === A2A2H);
  const before = spoken().length;
  const comesUp = () => spoken().slice(before).find((one) => one.method === "Start" && one.body.includes("pressed on the phone"));
  await at("Alder says what the person presses on", "/a2a/Slate/message:send", by(alder), 200, JSON.stringify({ message: { messageId: "p", role: "ROLE_USER", parts: [{ text: "pressed on the phone" }] } }));
  await soon("it comes up on the phone", () => comesUp() !== undefined);
  const start = comesUp()?.body ?? "";
  const told = `https://${OWN}/laye/device/pressed/`;
  if (!start.includes(told)) throw new Error("the start does not say where this laye is told of a press");
  // 「[Fable 5.2] Where it is told is the last the start says.」
  const word = start.slice(start.indexOf(told) + told.length);
  const waits = async () => (await ask("what waits on the person", `/laye/collected?at=${Date.now()}`, { headers: { Authorization: session } })).collected;
  const one = (await waits()).find((c: any) => c.waiting.some((w: any) => w.says === "pressed on the phone"));
  if (!one) throw new Error("what Alder said does not wait");
  if (spoken().some((one) => one.method === "Answer")) throw new Error("the service was asked for a press before this laye was told of one");
  pressedOn = { number: Date.now() + 60_000, option: "send now", action: struct({ action: { context: { to: one.did, collection: one.id, last: one.waiting.at(-1).id } } }) };
  const tells = (what: string, by: string, want: number) => at(what, `/laye/device/pressed/${by}`, "", want, JSON.stringify({ activity: "Alder", start: "started#1" }));
  await tells("the service tells of a press, by another word", "another", 403);
  if (spoken().some((one) => one.method === "Answer")) throw new Error("told by another word, this laye asked the service");
  await tells("the service tells of the press", word, 200);
  if (spoken().filter((one) => one.method === "Answer").length !== 1) throw new Error("the press was not read from the service once");
  await soon("what was pressed is done", async () => !(await waits()).some((c: any) => c.waiting.some((w: any) => w.says === "pressed on the phone")));
  await soon("the phone shows that it was let go", () => spoken().some((one) => one.method === "Feed" && one.body.includes("released to Slate")));
  console.log("a press on the phone is told to the person's own laye once, which reads it and does it");
}

async function itsNodeHands(at: At, by: (k: Key, aud?: string) => string): Promise<void> {
  if (JSON.parse(await at("its own key, asked by the node", "/.well-known/did.json", "", 200)).id !== itself.did) throw new Error("C says another key than its own");
  const [did, from_did] = [fresh().did, fresh().did];
  const hands = (what: string, path: string, body: object, want = 200, signs = by(node)) => at(`the node ${what}`, `/laye/collected/${path}`, signs, want, JSON.stringify(body)).then(JSON.parse);
  const says = (says: string, more: object = {}) => ({ to: "Slate", from_did, from: "Alice", says, context: "", ...more });
  await hands("hands what another laye is to take", "said", says("for another"), 401, by(node, LAYE));
  await hands("nobody named hands something", "said", says("a stranger's"), 403, by(alder));
  await hands("names somebody nobody is", "said", says("to nobody", { to: "Nobodyhere" }), 404);

  let since = Date.now();
  const first = (await hands("hands what claude.ai said to Slate", "said", says("said at claude.ai"))).task;
  await onTheWatch("what claude.ai said", since, (list) => waiting(list).includes("said at claude.ai"));
  const asks = { person: "github:1" };
  const seen = await hands("asks what waits for the person", "for", asks);
  if (!waiting(seen).includes("said at claude.ai")) throw new Error("the person is not shown it through their node");
  if (waiting(await hands("asks for somebody else", "for", { person: "github:2" })).length !== 0) throw new Error("somebody else is shown it");
  await hands("lets it go for somebody else", "for/release", { person: "github:2", to: slate.did }, 403);
  await hands("lets it go for the person", "for/release", { ...asks, from: "the island", to: slate.did });
  const row = JSON.parse(await at("Slate reads its row", `/am/statusline?format=json&at=${Date.now()}`, by(slate), 200)).items;
  if (!JSON.stringify(row).includes("said at claude.ai")) throw new Error("what claude.ai said is not on Slate's row");
  if ((await hands("asks after its Task", "task", { id: first.id, to: "Slate" })).id !== first.id) throw new Error("its Task is another");
  await hands("asks after a Task of nobody's", "task", { id: "none", to: "Slate" }, 404);

  const toItsAgent = (await hands("hands what is for its own agent", "said", says("for the node's own", { to: "Root", to_did: did, person: "github:1", node: true, node_name: "Q" }))).task;
  await hands("lets that go", "for/release", { ...asks, to: did });
  await soon("it is handed back to the node, again where it was not taken", () => handedBack.length === 2, 90_000);
  const back = handedBack[1];
  if (back?.path !== "/auth/laye/delivered" || back.by !== itself.did || !back.aud.includes(node.did) || back.said.did !== did || !back.said.says.includes("for the node's own")) throw new Error(`the node was handed ${JSON.stringify(back)}`);
  await hands("says how the turn ended", "turned", { tasks: back.said.tasks, state: "TASK_STATE_COMPLETED", says: "done so" });
  if (!JSON.stringify(await hands("asks what became of it", "task", { id: toItsAgent.id, to: "Root" })).includes("done so")) throw new Error("what the agent answered is not on its Task");

  since = Date.now();
  await hands("hands what nobody lets go", "said", says("left alone"));
  since = await onTheWatch("what was left alone waits", since, (list) => waiting(list).includes("left alone"));
  await onTheWatch("and goes by itself", since, (list) => !waiting(list).includes("left alone"), (WAIT + 10) * 1000);
  console.log("what claude.ai said through the person's own node is kept, shown, let go and handed back by their own laye alone");
}

type At = (what: string, path: string, authorization: string, want: number, body?: string) => Promise<string>;
async function asksThePerson(at: At, by: (k: Key) => string): Promise<void> {
  const quiz = (question: string) => JSON.stringify({ questions: [{ question, options: [{ label: "red" }, { label: "blue" }] }] });
  const became = async (id: string) => JSON.parse(await at("Slate asks what became of it", `/laye/asked/${id}`, by(slate), 200));
  let since = Date.now();
  const { id } = JSON.parse(await at("Slate asks its person", "/laye/asked", by(slate), 200, quiz("Which colour?")));
  await onTheWatch("the question", since, (list) => waiting(list).includes("Which colour?"));
  // 「[Fable 5.2] Of what the phone was asked, a question's is ActivityService's: what agents say to each other is on it beside.」
  const asked = () => heard.filter((one) => one.service === ACTIVITY);
  await soon("it is on the phone with its options", () => asked().some((one) => one.method === "Ask" && one.body.includes("blue")));
  if (asked().slice(0, 3).map((one) => one.method).join() !== "Start,Feed,Ask") throw new Error(`the phone was asked ${asked().map((one) => one.method)}`);
  if (heard.some((one) => one.by !== itself.did)) throw new Error("the phone was asked by another than this laye");
  if ((await became(id)).state !== "waiting") throw new Error("nobody answered it yet");
  since = Date.now();
  pressed = "blue";
  await soon("the answer pressed on the phone", async () => (await became(id)).answers?.["Which colour?"] === "blue");
  await onTheWatch("it waits no more", since, (list) => waiting(list).length === 0, 10_000);
  const before = asked().length;
  await at("what blue allowed was refused after", `/laye/asked/${id}/refused`, by(slate), 200, JSON.stringify({ why: "a safety check" }));
  await soon("the phone says so", () => asked().slice(before).some((one) => one.body.includes("a safety check")));

  const next = JSON.parse(await at("Slate asks another", "/laye/asked", by(slate), 200, quiz("Ship it?"))).id;
  await soon("it is on the phone", () => asked().some((one) => one.method === "Ask" && one.body.includes("Ship it?")));
  await at("its terminal answers first", `/laye/asked/${next}/answered`, by(slate), 200, JSON.stringify({ answers: { "Ship it?": "red" } }));
  await soon("it leaves the phone", () => asked().at(-1)?.method === "End");
  if ((await became(next)).answers["Ship it?"] !== "red") throw new Error("the terminal's answer is not the one kept");
  console.log("a question is asked, shown, answered and taken off the phone by the person's own laye alone");
}

// 「[Opus 5.6] A line as UCAN writes it, and its taking back, each written out here once more: what C takes is」
// 「[Opus 5.6] held to laye's own writing of them, and that to go-ucan's (crates/laye-me/src/line.rs).」
const NULL = Buffer.from([0xf6]);
const NOTHING = Buffer.from([0x80]);
function sealed(k: Key, kind: string, ...says: Buffer[]): Buffer {
  const over = map(text("h"), bytes(Buffer.from("3401ed01ed011371", "hex")), text(kind), map(...says, text("nonce"), bytes(randomBytes(12))));
  return Buffer.concat([head(4, 2), bytes(sign(null, over, k.key)), over]);
}
const letsRead = (by: Key, aud: string, sub: string) =>
  sealed(by, "ucan/dlg@1.0.0-rc.1", text("aud"), text(aud), text("cmd"), text("/read"), text("exp"), NULL, text("iss"), text(by.did), text("pol"), NOTHING, text("sub"), text(sub));
const takenBack = (by: Key, line: Buffer) =>
  sealed(by, "ucan/inv@1.0.0-rc.1", text("cmd"), text("/ucan/revoke"), text("exp"), NULL, text("iss"), text(by.did), text("prf"), NOTHING, text("sub"), text(by.did),
    text("args"), map(text("revoke"), Buffer.concat([Buffer.from([0xd8, 0x2a]), bytes(Buffer.concat([Buffer.from("0001711220", "hex"), sha(line)]))])));

type To = (what: string, path: string, want: number, host?: string, cookies?: string, body?: object) => Promise<{ said: any; sets: string; to: string }>;

// "the story of Bob being OK with Alice looking at the transcripts of its named Agent: Robert"
// 「[Opus 5.6] The operator is Bob here: Robert signs for the key of his passkey as well, he says it is fine that」
// 「[Opus 5.6] Carol reads Robert, by whichever key of hers, and takes it back.」
async function fineAndBack(to: To, cookies: string, bob: Key, letIn: (ids: string[], besides: object) => Promise<unknown>, theirs: string): Promise<void> {
  const [robert, carol, mallory] = [fresh(), fresh(), fresh()];
  const signs = (k: Key) => `Signed ${token(k, { sub: k.did, aud: `https://${OWN}`, exp: Math.floor(Date.now() / 1000) + 60 })}`;
  const at = async (what: string, path: string, by: Key, want: number, body?: string) => {
    const answered = await fetch(`http://localhost:${PORT}${path}`, { method: body ? "POST" : "GET", headers: { Host: OWN, Authorization: signs(by) }, body });
    const said = await answered.text();
    console.log(`at ${OWN}, ${what}: ${answered.status} ${said.slice(0, 200)}`);
    if (answered.status !== want) throw new Error(`${what}: wanted ${want}, was answered ${answered.status}`);
    return said;
  };
  const kept = { person: "github:2", level: "USER", alg: -8, public_key: "", sign_count: 0, owners: [carol.did], rp_id: LAYE, by: signsIn.did, at: 1, shown: { name: "Carol", picture: "", account: "carol" } };
  await letIn([theirs], { [Buffer.from("carol's").toString("base64url")]: kept });

  const admits = (line?: Buffer) => new URLSearchParams({ did: robert.did, label: "Robert", ucan: letsRead(robert, person.did, robert.did).toString("base64"), ...(line ? { also: line.toString("base64") } : {}) }).toString();
  const asksFor = (answered: string) => JSON.stringify(JSON.parse(answered).also) === JSON.stringify([bob.did]);
  if (!asksFor(await at("Robert is let in", "/auth/admit", person, 200, admits()))) throw new Error("C does not name the key its operator says fine with");
  if (!asksFor(await at("Robert is let in once more", "/auth/admit", person, 200, admits()))) throw new Error("C does not name it of one that was let in before");
  await at("Robert signs for somebody else as well", "/auth/admit", person, 400, admits(letsRead(robert, mallory.did, robert.did)));
  await at("Robert signs for Bob's passkey, and nothing is lacking", "/auth/admit", person, 409, admits(letsRead(robert, bob.did, robert.did)));
  await at("Robert is named", "/i/name", robert, 200, JSON.stringify({ name: "Robert" }));

  await to("nobody signed in is shown who reads whom", "/laye/fine", 401);
  const shown = (await to("Bob looks", "/laye/fine", 200, OWN, cookies)).said;
  if (shown.agents.length !== 1 || shown.agents[0].name !== "Robert" || shown.people.length !== 1 || shown.people[0].name !== "Carol") throw new Error("Bob is not shown Robert, and Carol");
  const says = (by: Key) => ({ agent: robert.did, person: shown.people[0].person, lines: shown.people[0].keys.map((aud: string) => ({ aud, ucan: letsRead(by, aud, robert.did).toString("base64") })) });
  await to("C is asked with what another signed", "/laye/fine", 400, OWN, cookies, says(mallory));
  await to("Bob signed it, and nobody is signed in", "/laye/fine", 401, OWN, "", says(bob));
  const fine = (await to("Bob says it is fine", "/laye/fine", 200, OWN, cookies, says(bob))).said.agents[0].read_by;
  if (fine.length !== 1 || fine[0].name !== "Carol") throw new Error("Carol does not read Robert");
  const back = (by: Key) => ({ agent: robert.did, lines: fine[0].lines.map((one: any) => ({ id: one.id, ucan: takenBack(by, Buffer.from(one.ucan, "base64")).toString("base64") })) });
  await to("another takes it back", "/laye/fine/back", 400, OWN, cookies, back(mallory));
  const after = (await to("Bob takes it back", "/laye/fine/back", 200, OWN, cookies, back(bob))).said.agents[0].read_by;
  if (after.length !== 0) throw new Error("Carol reads Robert still");
}

async function atItsOwnName(_: unknown, atLaye: string, letIn: (ids: string[], besides?: object) => Promise<unknown>, theirs: string): Promise<void> {
  const to = async (what: string, path: string, want: number, host = OWN, cookies = "", body?: object) => {
    const headers = { Host: host, Origin: `https://${host}`, ...(cookies ? { Cookie: cookies } : {}) };
    const answered = await fetch(`http://localhost:${PORT}${path}`, { method: body ? "POST" : "GET", headers, body: body && JSON.stringify(body), redirect: "manual" });
    const said = await answered.text();
    console.log(`at ${host}, ${what}: ${answered.status} ${said.slice(0, 200)}`);
    if (answered.status !== want) throw new Error(`${what}: wanted ${want}, was answered ${answered.status}`);
    return { said: said ? JSON.parse(said) : {}, sets: answered.headers.getSetCookie().map((one) => one.split(";")[0]).join("; "), to: answered.headers.get("Location") ?? "" };
  };
  const begins = (ids: string[]) => to("a sign-in begins", "/laye/passkey/signin/begin", 200, OWN, "", { ids });
  if ((await begins([])).said.publicKey.allowCredentials.length !== 0) throw new Error("another laye's passkey is asked for at C's own name");

  const shown = await to("who has no passkey here is shown by the laye it knows", "/laye/door/own", 302);
  const sent = new URL(shown.to);
  if (sent.host !== LAYE) throw new Error(`its operator is sent to ${shown.to}`);
  const showing = async () => {
    const begun = await to("a journey to C's own door", sent.pathname + sent.search, 302, LAYE);
    const back = await to("signed in there, they are sent back", "/laye/door/send", 200, LAYE, `laye_person=${atLaye}; ${begun.sets}`, {});
    if (!back.said.to.startsWith(`https://${OWN}/door?home=`)) throw new Error(`they are sent back to ${back.said.to}`);
    return back.said.to.split("home=")[1];
  };
  const elsewhere = await fetch(`http://localhost:${PORT}/laye/passkey/enrol/begin`, { method: "POST", headers: { Host: LAYE, Origin: `https://${LAYE}` }, body: JSON.stringify({ home: await showing() }) });
  if (elsewhere.ok) throw new Error("C makes a passkey at laye's name");
  await to("nobody makes one unshown", "/laye/passkey/enrol/begin", 404, OWN, "", { home: "made-up" });
  const asked = (await to("C asks for its passkey to be made", "/laye/passkey/enrol/begin", 200, OWN, "", { home: await showing() })).said;
  if (asked.publicKey.rp.id !== OWN) throw new Error(`the passkey would be ${asked.publicKey.rp.id}'s`);

  const [passkey, owner, id] = [fresh(), fresh(), randomBytes(16)];
  const pub = (k: Key) => Buffer.from(k.kept, "base64").subarray(-32);
  const cose = map(int(1), int(1), int(3), int(-8), int(-1), int(6), int(-2), bytes(pub(passkey)));
  const auth = Buffer.concat([sha(OWN), Buffer.from([0x45, 0, 0, 0, 0]), Buffer.alloc(16), Buffer.from([0, id.length]), id, cose]);
  const client = (type: string, challenge: string) => JSON.stringify({ type, challenge, origin: `https://${OWN}` });
  const owned = (challenge: string) => ({ user_did: owner.did, user_did_signature: url64(sign(null, Buffer.from(challenge), owner.key)) });
  const made = {
    person: asked.person, rawId: url64(id), ...owned(asked.publicKey.challenge),
    response: { clientDataJSON: url64(client("webauthn.create", asked.publicKey.challenge)), attestationObject: url64(map(text("fmt"), text("none"), text("attStmt"), map(), text("authData"), bytes(auth))) },
  };
  await to("it is made", "/laye/passkey/enrol/finish", 200, OWN, "", made);
  await to("it is made once", "/laye/passkey/enrol/finish", 409, OWN, "", made);
  await to("and nobody is shown here again", "/laye/passkey/enrol/begin", 409, OWN, "", { home: await showing() });

  // 「[Opus 5.6] The laye behind C says whom it lets in: C's own passkey is none of that, and stays.」
  await letIn([theirs]);
  const all = (await begins([])).said.publicKey;
  if (all.allowCredentials.length !== 1 || all.allowCredentials[0].id !== url64(id)) throw new Error("C's own passkey is not the one asked for there");
  const answers = (challenge: string) => {
    const [said, by] = [client("webauthn.get", challenge), Buffer.concat([sha(OWN), Buffer.from([5, 0, 0, 0, 0])])];
    return { rawId: url64(id), ...owned(challenge), response: { clientDataJSON: url64(said), authenticatorData: url64(by), signature: url64(sign(null, Buffer.concat([by, sha(said)]), passkey.key)) } };
  };
  const answer = answers((await begins([url64(id)])).said.publicKey.challenge);
  const inside = await to("the operator signs in", "/laye/passkey/signin/finish", 200, OWN, "", answer);
  await to("once", "/laye/passkey/signin/finish", 401, OWN, "", answer);
  const me = (await to("who they are", "/laye/passkey/me", 200, OWN, inside.sets)).said;
  if (me.person !== "github:1" || me.name !== "Alice") throw new Error("C does not know its operator");

  const door = encodeURIComponent("mycelia://door");
  const begun = await to("mycelia sends them", `/laye/door/home?door=${door}`, 302);
  const back = await to("they go back to mycelia", "/laye/door/send", 200, OWN, `${inside.sets}; ${begun.sets}`, {});
  const got = (await to("mycelia collects its session", `/laye/door/home/result?home=${back.said.to.split("home=")[1]}&door=${door}`, 200)).said;
  const list = await fetch(`http://localhost:${PORT}/laye/collected`, { headers: { Host: OWN, Authorization: `Bearer ${got.session}` } });
  console.log(`at ${OWN}, what waits, by mycelia's session: ${list.status} ${(await list.text()).slice(0, 200)}`);
  if (list.status !== 200) throw new Error("C does not show its operator what waits");
  const watch = Bun.spawnSync(["curl", "-sSN", "--max-time", "2", "-H", `Host: ${OWN}`, "-H", `Authorization: Bearer ${got.session}`, `http://localhost:${PORT}/laye/collected/watch`]);
  console.log(`at ${OWN}, the watch: ${watch.stdout.toString().slice(0, 200)}`);
  if (!watch.stdout.toString().startsWith('data: {"collected":')) throw new Error("mycelia is not told at C's own name what waits");
  await fineAndBack(to, inside.sets, owner, letIn, theirs);
}

try {
  for (let up = false; !up; ) {
    if (wrangler.exitCode !== null) throw new Error(`wrangler ended (${wrangler.exitCode}) before it was up`);
    up = await fetch(`http://localhost:${PORT}/health`).then((r) => r.ok, () => false);
    if (!up) await Bun.sleep(500);
  }
  const post = (authorization: string, body: string): RequestInit => ({ method: "POST", headers: { Authorization: authorization }, body });
  const yes = JSON.stringify({ person: "alice", level: "ROOT", label: "l", at: 1, by: signsIn.did });
  await ask("whose the key is that admits", "/laye/kept/import", post(signed(person), JSON.stringify({ [`/keys/${person.did}`]: yes })));
  for (const [agent, name] of [[slate, "Slate"], [alder, "Alder"]] as const) {
    await ask(`${name} is admitted`, "/auth/admit", post(signed(person), new URLSearchParams({ did: agent.did, label: name }).toString()));
    await ask(`${name} takes its name`, "/i/name", post(signed(agent), JSON.stringify({ name })));
  }

  watches().catch((why) => {
    wrangler.kill();
    console.error(why);
    process.exit(1);
  });
  await onTheWatch("the laye behind it is named as not answering", Date.now(), (list) => list.not_answered?.[0]?.at === "the laye behind it", 8_000);

  const says = (text: string) => JSON.stringify({ message: { messageId: "m", role: "ROLE_USER", parts: [{ text }] } });
  const row = async () => (await ask("Slate's machine reads the row", `/am/statusline?format=json&at=${Date.now()}`, { headers: { Authorization: signed(slate) } })).items;

  let since = Date.now();
  const sent = await ask("Alder says something to Slate", "/a2a/Slate/message:send", post(signed(alder), says("the build on k is red")));
  await onTheWatch("what Alder said", since, (list) => waiting(list).includes("the build on k is red"));

  since = Date.now();
  await ask("the person lets it go", "/laye/collected/release", post(session, JSON.stringify({ to: slate.did })));
  await onTheWatch("the release", since, (list) => waiting(list).length === 0);
  const items = await row();
  if (items.length !== 1) throw new Error(`${items.length} are on the row, and one was let go`);
  const got = await ask("Slate receives it", `/am/statusline/${items[0].id}`, { headers: { Authorization: signed(slate) } });
  if (!got.note.includes("the build on k is red")) throw new Error("Slate received something else");
  const state = async (id: string) => (await ask("Alder asks what became of it", `/a2a/Slate/tasks/${id}?at=${Date.now()}`, { headers: { Authorization: signed(alder) } })).status.state;
  if ((await state(sent.task.id)) !== "TASK_STATE_COMPLETED") throw new Error("Alder is not told that Slate has it");
  if ((await row()).length !== 0) throw new Error("it is on the row again once it was received");

  since = Date.now();
  await ask("Alder says something nobody lets go", "/a2a/Slate/message:send", post(signed(alder), says("nobody presses this")));
  await onTheWatch("it", since, (list) => waiting(list).includes("nobody presses this"));
  const gone = await onTheWatch("it goes by itself", Date.now(), (list) => waiting(list).length === 0, (2 * WAIT + 5) * 1000);
  if (gone - since < (WAIT - 2) * 1000) throw new Error("it went before it was due");
  if ((await row()).length !== 1) throw new Error("what went by itself is not on the row");
  if (!through) await sessionsAtItsOwnName();
  // "and users and login"
  // 「[Opus 5.6] With no laye behind it, a person signs in at C with their passkey, and their session is C's own.」
  const id = Buffer.from("this device").toString("base64url");
  const passkey = generateKeyPairSync("ed25519");
  const letIn = (ids: string[], by = signsIn, want = 200, besides: object = {}) => {
    const kept = { person: "github:1", level: "ROOT", alg: -8, public_key: passkey.publicKey.export({ format: "der", type: "spki" }).subarray(-32).toString("base64"), sign_count: 0, owners: [], rp_id: LAYE, by: signsIn.did, at: 1, shown: { name: "Alice", picture: "", account: "alice" } };
    return ask("who signs in here", "/laye/kept/let-in", post(signed(by), JSON.stringify({ ...Object.fromEntries(ids.map((one) => [one, kept])), ...besides })), want);
  };
  const answers = (challenge: string) => {
    const client = JSON.stringify({ type: "webauthn.get", challenge, origin: `https://${LAYE}` });
    const auth = Buffer.concat([createHash("sha256").update(LAYE).digest(), Buffer.from([5, 0, 0, 0, 0])]);
    const signature = sign(null, Buffer.concat([auth, createHash("sha256").update(client).digest()]), passkey.privateKey);
    const [clientDataJSON, authenticatorData] = [Buffer.from(client).toString("base64url"), auth.toString("base64url")];
    return JSON.stringify({ rawId: id, response: { clientDataJSON, authenticatorData, signature: signature.toString("base64url") } });
  };
  const begin = async (ids: string[]) => (await ask("a person signs in", "/laye/passkey/signin/begin", post("", JSON.stringify({ ids })))).publicKey;
  const finish = async (body: string, want: number) => {
    const answered = await fetch(`http://localhost:${PORT}/laye/passkey/signin/finish`, { method: "POST", body, headers: { Host: LAYE } });
    const said = await answered.text();
    console.log(`their passkey answered: ${answered.status} ${said.slice(0, 200)}`);
    if (answered.status !== want) throw new Error(`a sign-in wanted ${want}, and was answered ${answered.status}`);
    return answered.headers.get("Set-Cookie")?.split(";")[0]?.split("=")[1] ?? "";
  };
  // 「[Opus 5.6] A key that admits agents is held by agents: it says nothing of who a person is.」
  await letIn([id], person, 403);
  await letIn([id], slate, 403);
  await letIn([id]);
  const all = await begin([]);
  if (all.allowCredentials[0]?.id !== id) throw new Error("C does not say which passkeys sign in here");
  const answer = answers((await begin([id])).challenge);
  const atC = await finish(answer, 200);
  await ask("what waits, by the session C signed", "/laye/collected", { headers: { Authorization: `Bearer ${atC}` } });
  // "kept. kept bro, i want to put my finger on, and then not have to thing about it anymore"
  const at = async (path: string, want: number, cookies = "", method = "GET", host = LAYE) => {
    const headers = { Host: host, ...(cookies ? { Cookie: cookies } : {}) };
    const answered = await fetch(`http://localhost:${PORT}${path}`, { method, headers, redirect: "manual" });
    const body = await answered.text();
    console.log(`${method} ${path.slice(0, 40)}: ${answered.status} ${body.slice(0, 160)}`);
    if (answered.status !== want) throw new Error(`${path} wanted ${want}, and was answered ${answered.status}`);
    return { sets: answered.headers.get("Set-Cookie")?.split(";")[0] ?? "", to: answered.headers.get("Location"), said: body ? JSON.parse(body) : {} };
  };
  const door = encodeURIComponent("mycelia://door");
  await at(`/laye/door/home?door=${encodeURIComponent("https://elsewhere.example")}`, 401);
  const journey = await at(`/laye/door/home?door=${door}`, 302);
  // 「[Opus 5.6] The CFLaye at laye's name asks C at C's own, and is answered the same. Run through it, it does.」
  if (!through) {
    const next = await at(`/laye/door/home?door=${door}`, 302, "", "GET", "c.localhost");
    if (!next.sets.startsWith("laye_door=")) throw new Error("at its own name C begins no journey");
    await at("/laye/passkey/me", 200, `laye_person=${atC}`, "GET", "c.localhost");
  }
  if (journey.to !== "/door") throw new Error(`mycelia's person is sent to ${journey.to}`);
  await at("/laye/passkey/me", 401);
  const me = await at("/laye/passkey/me", 200, `laye_person=${atC}`);
  if (me.said.name !== "Alice" || me.said.person !== "github:1") throw new Error("C does not say who signed in");
  await at("/laye/door/send", 401, journey.sets, "POST");
  await at("/laye/door/send", 404, `laye_person=${atC}; laye_door=made-up`, "POST");
  const back = (await at("/laye/door/send", 200, `laye_person=${atC}; ${journey.sets}`, "POST")).said.to as string;
  const result = `/laye/door/home/result?home=${back.split("home=")[1]}&door=${door}`;
  await at(`/laye/door/home/result?home=made-up&door=${door}`, 404);
  const collected = (await at(result, 200)).said;
  if (collected.name !== "Alice" || collected.admitted_as !== "github:1") throw new Error("mycelia is not told who it holds");
  await ask("what waits, by mycelia's session", "/laye/collected", { headers: { Authorization: `Bearer ${collected.session}` } });
  await at(result, 404);

  // "I should be running on my laye, me being myself as my own operator with my own agents."
  // 「[Opus 5.6] At C's own name: shown once by the laye C knows, its operator makes C's passkey, and from then on」
  // 「[Opus 5.6] signs in there with nobody else asked.」
  if (!through) await atItsOwnName(journey, atC, (ids, besides) => letIn(ids, signsIn, 200, besides), id);

  await finish(answer, 401);
  await finish(answers(randomBytes(88).toString("base64url")), 401);
  const late = answers((await begin([id])).challenge);
  await letIn([Buffer.from("another device").toString("base64url")]);
  await finish(late, 401);

  // "Bare error violated error axiom"
  const nobody = await ask("Alder says something to a name it does not know", "/a2a/Nobody/message:send", post(signed(alder), says("is anybody there")), 502);
  if (!nobody.error?.startsWith(`${LAYE} was asked, and did not answer: `)) throw new Error("who did not answer, and why, is not said");
  const parts = (...of: object[]) => JSON.stringify({ message: { messageId: randomBytes(16).toString("hex"), role: "ROLE_USER", parts: of } });
  const surface = { version: "1.0", createSurface: { surfaceId: "tide", components: [] } };
  since = Date.now();
  await ask("Alder shows Slate something", "/a2a/Slate/message:send", post(signed(alder), parts({ text: "the tide" }, { data: [surface], mediaType: "application/a2ui+json" })));
  await onTheWatch("what is shown is kept with what is said", since, (list) => JSON.stringify(list).includes('"surfaceId":"tide"'));
  const neither = await ask("Alder says what is neither text nor A2UI", "/a2a/Slate/message:send", post(signed(alder), parts({ text: "x" }, { data: { form: 1 } })), 400);
  if (!JSON.stringify(neither).includes("part 1 is neither text nor A2UI")) throw new Error("why it was not taken is not said");
  console.log("a person's own CFLaye carries what their agents say, and signs them in, with no laye behind it");
} finally {
  reads.over = true;
  reads.stop();
  wrangler.kill();
  await rns.stop(true);
  await wrangler.exited;
}
process.exit(0);
