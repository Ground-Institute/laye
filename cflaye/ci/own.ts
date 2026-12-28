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

const [itself, signsIn, person, slate, alder] = [fresh(), fresh(), fresh(), fresh(), fresh()];
const session = `Bearer ${token(signsIn, { sub: "alice", route: "github:1", label: "ROOT", aud: "laye person" })}`;

const vars = { LAYE, KEEPS_OWN: "yes", WAIT_SECONDS: String(WAIT), ADMITTERS: person.did, SESSIONS_FROM: signsIn.did, C_KEY: itself.kept, PASSKEYS_OF: LAYE, PASSKEYS_AT: `https://${LAYE}` };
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
  // "and users and login"
  // 「[Opus 5.6] With no laye behind it, a person signs in at C with their passkey, and their session is C's own.」
  const id = Buffer.from("this device").toString("base64url");
  const passkey = generateKeyPairSync("ed25519");
  const letIn = (ids: string[], by = signsIn, want = 200) => {
    const kept = { person: "github:1", level: "ROOT", alg: -8, public_key: passkey.publicKey.export({ format: "der", type: "spki" }).subarray(-32).toString("base64"), sign_count: 0, owners: [], rp_id: LAYE, by: signsIn.did, at: 1, shown: { name: "Alice", picture: "", account: "alice" } };
    return ask("who signs in here", "/laye/kept/let-in", post(signed(by), JSON.stringify(Object.fromEntries(ids.map((one) => [one, kept])))), want);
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

  await finish(answer, 401);
  await finish(answers(randomBytes(88).toString("base64url")), 401);
  const late = answers((await begin([id])).challenge);
  await letIn([Buffer.from("another device").toString("base64url")]);
  await finish(late, 401);

  console.log("a person's own CFLaye carries what their agents say, and signs them in, with no laye behind it");
} finally {
  reads.over = true;
  reads.stop();
  wrangler.kill();
  await wrangler.exited;
}
process.exit(0);
