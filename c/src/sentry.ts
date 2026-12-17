// "use standard normal software and packages so we have to most default boring sentry setup"

// "i prefer the shape of OTEL."

// 「[Opus 5.5] C's Worker and Durable Object, wrapped by @sentry/cloudflare as its
// docs show: withSentry on a plain handler, instrumentDurableObjectWithSentry on a
// plain DurableObject class. worker-build exports its classes and their instances
// as Proxies, which Sentry's wrappers cannot set their context on, so the Rust
// Peer is held inside a plain class rather than wrapped itself.」

// "oh, but the idea is that we dont send to Sentry directly anymore, we send to QNTX"
// "and sacred error was supposed to centralise this."
// 「[Opus 5.5] C's errors go to Q's ix/sentry first, kept as c, and to SENTRY_DSN only when Q does not take
// them (sacred-error's cloudflare.ts, nodeFirst).」

import { durableObject, worker } from "sacred-error/cloudflare";
import { DurableObject } from "cloudflare:workers";
// @ts-expect-error 「[Opus 5.5] worker-build's output, made at deploy (wrangler.jsonc build), has no types.」
import { Peer as RustPeer } from "../build/index.js";

type Env = { SENTRY_DSN?: string; PEER: DurableObjectNamespace };

const NODE = "https://c" + String.fromCharCode(64) + "api.q.sbvh.nl/ix/sentry/1";

const reporting = (env: Env) => ({ node: NODE, dsn: env.SENTRY_DSN, environment: "c-stack", traces: 1.0, logs: true });

class HeldPeer extends DurableObject<Env> {
  peer: { fetch(request: Request): Promise<Response> };

  constructor(ctx: DurableObjectState, env: Env) {
    super(ctx, env);
    this.peer = new RustPeer(ctx, env);
  }

  fetch(request: Request) {
    return this.peer.fetch(request);
  }
}

export const Peer = durableObject(reporting, HeldPeer);

export default worker(reporting, {
  async fetch(request: Request, env: Env) {
    const peer = env.PEER.get(env.PEER.idFromName("c"));
    if (new URL(request.url).pathname === "/health") {
      const said = await (await peer.fetch("https://c/peer")).json();
      return Response.json({ c: "up", peer: said });
    }
    return peer.fetch(request);
  },
});
