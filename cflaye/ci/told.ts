// "for laye i want to try and see how we make it structurally impossible, to drop this shit."
// "so it could be an id we later look up in QNTX Errors and sentry."
// "connectivity is state btw."
// 「[Opus 5.6] A CFLaye as Cloudflare's own runtime runs it, with the laye behind it not there and the node its」
// 「[Opus 5.6] Errors go to not there either: who asks is shown an id, it is one Error however often it is asked, it」
// 「[Opus 5.6] waits, and once the node is up it arrives under that id.」
//
// 「[Opus 5.6] bun ci/told.ts」

import { generateKeyPairSync } from "node:crypto";
import { mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const PORT = 8799;
const LAYE = "laye.localhost";

const { publicKey, privateKey } = generateKeyPairSync("ed25519");
const raw = (k: typeof publicKey, part: "x" | "d") => Buffer.from(k.export({ format: "jwk" })[part] as string, "base64url");
const kept = Buffer.concat([Buffer.from([0x08, 0x01, 0x12, 0x40]), raw(privateKey, "d"), raw(publicKey, "x")]).toString("base64");

// 「[Opus 5.6] The node, as far as an Error needs it (QNTX server/ix_sentry.go): down until it is let up.」
type Came = { id: string; title: string; why: string };
const came: Came[] = [];
let up = false;
const node = Bun.serve({
  port: 0,
  async fetch(request) {
    const [, , event] = (await request.text()).split("\n");
    if (!up) return new Response("the node starts", { status: 503 });
    const one = JSON.parse(event ?? "{}").contexts?.sacred_error;
    if (one) came.push(one);
    return Response.json({});
  },
});

const vars = { NAME: "c", LAYE, C_KEY: kept, SIGNED_AT_TOO: "c.localhost", NODE: `http://key@localhost:${node.port}/ix/sentry/1` };
const wrangler = Bun.spawn(
  ["npx", "--yes", "wrangler@4.177.0", "dev", "--port", String(PORT), "--persist-to", mkdtempSync(join(tmpdir(), "told-")), ...Object.entries(vars).flatMap(([name, value]) => ["--var", `${name}:${value}`])],
  { cwd: join(import.meta.dir, ".."), stdout: "inherit", stderr: "inherit", env: { ...process.env, CI: "1" } },
);

const at = (host: string, path: string) => fetch(`http://localhost:${PORT}${path}`, { headers: { Host: host } });
const health = async () => (await at("c.localhost", "/health")).json();
const must = (so: boolean, said: string) => {
  if (!so) throw new Error(said);
  console.log(said.replace("not: ", ""));
};

async function until(what: string, ms: number, so: () => Promise<boolean>) {
  for (const began = Date.now(); !(await so()); await Bun.sleep(500)) {
    if (Date.now() - began > ms) throw new Error(`not in ${ms} ms: ${what}; its health says ${JSON.stringify(await health())}`);
  }
  console.log(what);
}

try {
  for (let why = ""; ; await Bun.sleep(500)) {
    if (wrangler.exitCode !== null) throw new Error(`wrangler ended (${wrangler.exitCode}) before it was up: ${why}`);
    const ok = await health().then((said) => said.c === "up", (not) => ((why = String(not)), false));
    if (ok) break;
  }

  const first = await (await at(LAYE, "/laye/me")).json();
  console.log(`asked while the laye behind is not there: ${JSON.stringify(first)}`);
  must(typeof first.error_id === "string", "not: who asked was shown an id");
  const second = await (await at(LAYE, "/laye/me")).json();
  must(second.error_id === first.error_id, "not: asked again, it is the same Error still");

  await until("the Error waits, and its health says so, and that the node is down", 20_000, async () => {
    const { errors } = await health();
    return errors.waits > 0 && errors.node?.state === "down";
  });
  const waited = (await health()).errors;
  console.log(`its health, with the node down: ${JSON.stringify(waited)}`);

  up = true;
  await until(`it arrived at the node under the id it was shown by, ${first.error_id}`, 100_000, async () => came.some((one) => one.id === first.error_id));
  const [arrived] = came.filter((one) => one.id === first.error_id);
  must(!!arrived && `${arrived.title} ${arrived.why}`.includes("did not answer"), "not: and says what did not answer");
  await until("nothing waits any more, and the node is up", 20_000, async () => {
    const { errors } = await health();
    return errors.waits === 0 && errors.node?.state === "up";
  });
  must(came.filter((one) => one.id === first.error_id).length === 1, "not: it arrived once");
  console.log(`what arrived: ${JSON.stringify(came.map(({ id, title }) => ({ id, title })))}`);
} finally {
  wrangler.kill();
  await wrangler.exited;
  await node.stop(true);
}
