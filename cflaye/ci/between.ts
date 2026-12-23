// "Brandon get's its own C"
// "LGI get's it's C"
// "Code that lands on main has ran somewhere before."
// 「[Opus 5.6] Two CFLayes, one in front of the other at laye's name, as Cloudflare's own runtime runs them:」
// 「[Opus 5.6] an agent the second one admitted is admitted, named and spoken to at laye's name, and what is」
// 「[Opus 5.6] said to it is kept by the second one alone.」
//
// 「[Opus 5.6] Once with nobody the front one admits, when it is not woken, and once with somebody.」
//
// 「[Opus 5.6] bun ci/between.ts」

import { generateKeyPairSync, randomBytes, sign, type KeyObject } from "node:crypto";
import { mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const LAYE = "laye.localhost";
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

function signed(k: Key): string {
  const part = (o: object) => Buffer.from(JSON.stringify(o)).toString("base64url");
  const claims = { iss: k.did, sub: k.did, aud: `https://${LAYE}`, exp: Math.floor(Date.now() / 1000) + 60, jti: randomBytes(16).toString("hex") };
  const input = `${part({ alg: "EdDSA", typ: "JWT" })}.${part(claims)}`;
  return `Signed ${input}.${sign(null, Buffer.from(input), k.key).toString("base64url")}`;
}

const root = join(import.meta.dir, "..");
async function proven(admits: boolean, PORT: number): Promise<void> {
  const [person, slate, alder, theirs] = [fresh(), fresh(), fresh(), fresh()];
  const dir = mkdtempSync(join(tmpdir(), `between-${PORT}-`));
  const one = (name: string, vars: object, more: object) => {
    const at = join(dir, `${name}.json`);
    writeFileSync(
      at,
      JSON.stringify({
        name,
        main: join(root, "src/sentry.ts"),
        compatibility_date: "2026-11-01",
        compatibility_flags: ["nodejs_compat"],
        durable_objects: { bindings: [{ name: "PEER", class_name: "Peer" }] },
        migrations: [{ tag: "v1", new_sqlite_classes: ["Peer"] }],
        vars: { NAME: name, LISTEN: `/dns4/${name}.localhost/tcp/443/wss`, TOPICS: "laye/cluster", ADMITTERS: "", SESSIONS_FROM: "", C_KEY: fresh().kept, ...vars },
        ...more,
      }),
    );
    return at;
  };
  const front = one(`front-${PORT}`, { LAYE, NEXT_AT: "next.localhost", ADMITTERS: admits ? theirs.did : "" }, { services: [{ binding: "NEXT", service: `next-${PORT}` }] });
  const next = one(`next-${PORT}`, { LAYE: "", SIGNED_AT_TOO: `next.localhost,${LAYE}`, ADMITTERS: person.did }, {});

  const wrangler = Bun.spawn(["npx", "--yes", "wrangler@4.177.0", "dev", "-c", front, "-c", next, "--port", String(PORT), "--persist-to", join(dir, "kept")], {
    cwd: root,
    stdout: "inherit",
    stderr: "inherit",
    env: { ...process.env, CI: "1" },
  });

  async function ask(said: string, path: string, init: RequestInit, want: number): Promise<any> {
    const answered = await fetch(`http://localhost:${PORT}${path}`, { ...init, headers: { ...(init.headers as object), Host: LAYE } });
    const body = await answered.text();
    console.log(`${said}: ${answered.status} ${body.slice(0, 400)}`);
    if (answered.status !== want) throw new Error(`${said}: wanted ${want}, was answered ${answered.status}`);
    return JSON.parse(body);
  }

  try {
    for (let up = false; !up; ) {
      if (wrangler.exitCode !== null) throw new Error(`wrangler ended (${wrangler.exitCode}) before it was up`);
      up = await fetch(`http://localhost:${PORT}/health`).then((r) => r.ok, () => false);
      if (!up) await Bun.sleep(500);
    }
    const post = (by: Key, body: string): RequestInit => ({ method: "POST", headers: { Authorization: signed(by) }, body });
    const form = new URLSearchParams({ did: slate.did, label: "Slate" }).toString();
    await ask("a key neither knows admits no one", "/auth/admit", post(alder, form), 403);
    await ask("a key the next one knows admits an agent", "/auth/admit", post(person, form), 200);
    await ask("the agent takes its name", "/i/name", post(slate, JSON.stringify({ name: "Slate" })), 200);
    const sent = await ask("another says something to it", "/a2a/Slate/message:send", post(alder, JSON.stringify({ message: { messageId: "m-1", role: "ROLE_USER", parts: [{ text: "the build on k is red" }] } })), 200);
    const after = await ask("and is told it waits", `/a2a/Slate/tasks/${sent.task.id}`, { headers: { Authorization: signed(alder) } }, 200);
    if (after.id !== sent.task.id) throw new Error("it was told of another Task");
    if (admits) {
      const wren = fresh();
      await ask("a key the front one knows admits an agent there", "/auth/admit", post(theirs, new URLSearchParams({ did: wren.did, label: "Wren" }).toString()), 200);
      await ask("which takes its name there", "/i/name", post(wren, JSON.stringify({ name: "Wren" })), 200);
    }
    console.log("one CFLaye in front of another: what is the second one's stays the second one's");
  } finally {
    wrangler.kill();
    await wrangler.exited;
  }
}

await proven(false, 8788);
await proven(true, 8789);
