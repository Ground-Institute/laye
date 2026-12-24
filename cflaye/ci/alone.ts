// "something that just works for them"
// "Code that lands on main has ran somewhere before."
// 「[Opus 5.6] A CFLaye with nothing behind it, as Cloudflare's own runtime runs it: it starts by its own」
// 「[Opus 5.6] key, an agent is admitted and takes a name, and what another says to that name is kept.」
//
// 「[Opus 5.6] bun ci/alone.ts」

import { generateKeyPairSync, randomBytes, sign, type KeyObject } from "node:crypto";
import { join } from "node:path";

const PORT = 8787;
const AT = `http://localhost:${PORT}`;
const ALPHABET = "123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz";

function base58(bytes: Uint8Array): string {
  let n = BigInt("0x" + Buffer.from(bytes).toString("hex"));
  let out = "";
  for (; n > 0n; n /= 58n) out = ALPHABET[Number(n % 58n)] + out;
  return out;
}

type Key = { did: string; key: KeyObject; seed: Buffer; pub: Buffer };

function fresh(): Key {
  const { publicKey, privateKey } = generateKeyPairSync("ed25519");
  const pub = Buffer.from(publicKey.export({ format: "jwk" }).x as string, "base64url");
  const seed = Buffer.from(privateKey.export({ format: "jwk" }).d as string, "base64url");
  return { did: `did:key:z${base58(Buffer.concat([Buffer.from([0xed, 0x01]), pub]))}`, key: privateKey, seed, pub };
}

// 「[Opus 5.6] C_KEY, as laye-me loads it: libp2p's protobuf of an ed25519 keypair, in base64.」
const asKept = (k: Key) => Buffer.concat([Buffer.from([0x08, 0x01, 0x12, 0x40]), k.seed, k.pub]).toString("base64");

function signed(k: Key): string {
  const part = (o: object) => Buffer.from(JSON.stringify(o)).toString("base64url");
  const claims = { iss: k.did, sub: k.did, aud: "https://localhost", exp: Math.floor(Date.now() / 1000) + 60, jti: randomBytes(16).toString("hex") };
  const input = `${part({ alg: "EdDSA", typ: "JWT" })}.${part(claims)}`;
  return `Signed ${input}.${sign(null, Buffer.from(input), k.key).toString("base64url")}`;
}

const [itself, person, slate, alder] = [fresh(), fresh(), fresh(), fresh()];

// 「[Opus 5.6] The runtime wrangler 4.156.0 brings ends at compatibility date 2026-10-30, and a CFLaye」
// 「[Opus 5.6] runs at 2026-11-01 (wrangler.jsonc): this one knows that date.」
const wrangler = Bun.spawn(
  ["npx", "--yes", "wrangler@4.177.0", "dev", "--port", String(PORT), "--var", `ADMITTERS:${person.did}`, "--var", `C_KEY:${asKept(itself)}`],
  { cwd: join(import.meta.dir, ".."), stdout: "inherit", stderr: "inherit", env: { ...process.env, CI: "1" } },
);

async function ask(said: string, path: string, init: RequestInit, want: number): Promise<any> {
  const answered = await fetch(AT + path, init);
  const body = await answered.text();
  console.log(`${said}: ${answered.status} ${body.slice(0, 400)}`);
  if (answered.status !== want) throw new Error(`${said}: wanted ${want}, was answered ${answered.status}`);
  return JSON.parse(body);
}

try {
  for (let up = false; !up; ) {
    if (wrangler.exitCode !== null) throw new Error(`wrangler ended (${wrangler.exitCode}) before it was up`);
    up = await fetch(`${AT}/health`).then((r) => r.ok, () => false);
    if (!up) await Bun.sleep(500);
  }
  const health = await ask("it is up, by its own name", "/health", {}, 200);
  if (health.cflaye !== "up") throw new Error("its health does not say its name");

  const form = (to: Key, label: string) => new URLSearchParams({ did: to.did, label }).toString();
  const post = (by: Key, body: string): RequestInit => ({ method: "POST", headers: { Authorization: signed(by) }, body });
  await ask("a key nobody named admits no one", "/auth/admit", post(alder, form(slate, "Slate")), 403);
  await ask("the person's key admits an agent", "/auth/admit", post(person, form(slate, "Slate")), 200);
  await ask("the agent takes its name", "/i/name", post(slate, JSON.stringify({ name: "Slate" })), 200);

  const words = "the build on k is red";
  const sent = await ask("another agent says something to it", "/a2a/Slate/message:send", post(alder, JSON.stringify({ message: { messageId: "m-1", role: "ROLE_USER", parts: [{ text: words }] } })), 200);
  if (sent.task?.status?.state !== "TASK_STATE_INPUT_REQUIRED") throw new Error("what was said does not wait on a person");
  const after = await ask("and is told it waits", `/a2a/Slate/tasks/${sent.task.id}`, { headers: { Authorization: signed(alder) } }, 200);
  if (after.id !== sent.task.id) throw new Error("it was told of another Task");
  console.log("a CFLaye alone holds what is said");

  // 「[Opus 5.6] Asked of names and of what waits, it holds no peer awake. Dialled, it does, and when the」
  // 「[Opus 5.6] dialer has gone it lets the peer go (src/lib.rs NOBODY_FOR).」
  const awake = async (): Promise<boolean> => (await (await fetch(`${AT}/health`)).json()).peer.awake;
  if (await awake()) throw new Error("it is awake with nobody connected");
  const dialled = new WebSocket(`ws://localhost:${PORT}/`);
  await new Promise((up, not) => ((dialled.onopen = up), (dialled.onerror = not)));
  if (!(await awake())) throw new Error("it was dialled and holds no peer");
  dialled.close();
  const gone = Date.now();
  while (await awake()) {
    if (Date.now() - gone > 90_000) throw new Error("nobody is connected and it stays awake");
    await Bun.sleep(5_000);
  }
  console.log(`a CFLaye nobody is connected to is let go after ${Math.round((Date.now() - gone) / 1000)} s`);
} finally {
  wrangler.kill();
  await wrangler.exited;
}
