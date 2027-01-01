// "use standard normal software and packages so we have to most default boring sentry setup"

// "i prefer the shape of OTEL."

// 「[Opus 5.5] C's Worker and Durable Object, wrapped by @sentry/cloudflare as its
// 「[Opus 5.6] docs show: withSentry on a plain handler, instrumentDurableObjectWithSentry on a」
// 「[Opus 5.6] plain DurableObject class. worker-build exports its classes and their instances」
// 「[Opus 5.6] as Proxies, which Sentry's wrappers cannot set their context on, so the Rust」
// Peer is held inside a plain class rather than wrapped itself.」

import { from, type SacredError } from "sacred-error";
import { durableObject, Told, worker, type Storing } from "sacred-error/cloudflare";
import { DurableObject } from "cloudflare:workers";
// "but these are' layes' what  if laye adds another one"
// 「[Opus 5.5] What at laye's name is C's, as laye names it once (laye-said at_c, src/lib.rs AtC).」
// @ts-expect-error 「[Opus 5.5] worker-build's output, made at deploy (wrangler.jsonc build), has no types.」
import { AtC, Peer as RustPeer } from "../build/index.js";
import { getActiveSpan } from "@sentry/cloudflare";
import { administers, whyNot, asksItsOwn, itsName, signsInElsewhere, askedBehind, saysWhy, HANDS_ON, KEPT_WHY, WATCH, Watched, atItsName, inTime, inTurn, whoIsAsked, own, Kept, NotHeld, keeps, whoAsks, cAnswered, events, handedOn, handedOnByC, halves, notAnswered, refused, BEHIND, merged, onTheRow, remembersNotHeld, routeOf, rowAsJson } from "./front";
import type { Asks, Collected, Heard, Row } from "./front";

// "C will still be my C,"
// "the one of Brandon."
// "but LGI would be getting its own CFLaye"
// 「[Opus 5.6] What one deployment is and another is not: each names itself, and says where it answers」
// 「[Opus 5.6] and whom it takes, in its own wrangler.jsonc. Nothing of any one of them is in here.」
type Env = {
  PEER: DurableObjectNamespace<HeldPeer>;
  NAME: string;
  LAYE?: string;
  ADMITTERS?: string;
  // 「[Opus 5.6] The CFLaye asked next, and the name it is reached at: src/front.ts inTurn.」
  NEXT?: Fetcher;
  NEXT_AT?: string;
  SIGNED_AT_TOO?: string;
  // 「[Opus 5.6] Set where people sign in here too (src/lib.rs PASSKEYS_OF).」
  PASSKEYS_OF?: string;
  PASSKEYS_AT?: string;
  C_KEY: string;
  SESSIONS_FROM: string;
  // 「[Opus 5.6] "yes" where this is a person's own laye (src/lib.rs KEEPS_OWN).」
  KEEPS_OWN?: string;
  // 「[Opus 5.6] The name it signs its operator in at by itself, and who that is (src/lib.rs OWN_NAME, OPERATOR).」
  OWN_NAME?: string;
  // 「[Opus 5.6] Its other names, comma-separated, at which its agents ask it (src/front.ts itsName).」
  ALSO_NAMED?: string;
  OPERATOR?: string;
  // 「[Opus 5.6] The person who administers it, by the name ground's pbt gives them.」
  ADMINISTRATOR?: string;
  NODE?: string;
  SENTRY_DSN?: string;
};

// "no, im saying, it sits next to it, as a 2nd dsn, and we still send to sentry if we cant send to the node"
const reporting = (env: Env) => ({ node: sentAs(env.NODE, env.NAME), dsn: env.SENTRY_DSN, environment: `${env.NAME}-stack`, traces: 1.0, logs: true });

// 「[Opus 5.5] A DSN names who sends as its key: the node keeps its errors under its name.」
function sentAs(dsn: string | undefined, key: string): string | undefined {
  if (!dsn) return dsn;
  const at = new URL(dsn);
  at.username = key;
  return at.href;
}

// "make it structurally impossible, to drop this shit."
// "it means everything should be inspectable, the thing should not be a black box,"
// 「[Opus 5.6] What is thrown here, as an Error of this laye's: at the line it was thrown from.」
function thrown(name: string, title: string, why: unknown): SacredError {
  const threw = why instanceof Error ? why : undefined;
  return from(name).make({ severity: "error", context: { surface: name }, title, why: String(why), js_stack: threw?.stack });
}

type Tells = (error: SacredError) => void;

const failed = (error: SacredError) => Response.json(error, { status: 500 });

// 「[Opus 5.6] Where C's Rust is told whether what its Worker asked answers. Only its own Worker reaches it, by reached.」
const OF_ITSELF = "/of-itself/reached";

// 「[Opus 5.6] Where C keeps what broke the last time it woke and broke.」
const BROKE_ON = "broke-on";

// 「[Opus 5.6] How long after C did not do all it woke for it wakes again, in ms.」
const WOKEN_AGAIN = 600_000;

class HeldPeer extends DurableObject<Env> {
  private peer: { fetch(request: Request): Promise<Response>; alarm(): Promise<Response> };
  // 「[Opus 5.6] This laye's Errors, kept until the node or Sentry has each.」
  private told: Told;

  constructor(ctx: DurableObjectState, env: Env) {
    super(ctx, env);
    this.peer = new RustPeer(ctx, env);
    this.told = new Told(ctx.storage, reporting(env));
    AtC.taken_by(() => this.tells());
  }

  // "Errors are sacred. Never collapsed, dropped, swallowed or suppressed."
  // 「[Opus 5.5] What is C's own failure is reported, whole, as the asker is answered it.」
  async fetch(request: Request): Promise<Response> {
    const { pathname } = new URL(request.url);
    try {
      if (pathname === OF_ITSELF) return Response.json(from(this.env.NAME).make({ severity: "warn", context: { surface: this.env.NAME }, title: "nobody asks this from outside", why: "" }), { status: 404 });
      return await this.peer.fetch(request);
    } catch (why) {
      const error = thrown(this.env.NAME, `${this.env.NAME} did not answer ${routeOf(pathname)}`, why);
      this.tells([error]);
      return failed(error);
    } finally {
      this.tells();
    }
  }

  // 「[Opus 5.6] Asked by this Worker alone: no request from outside reaches what is not fetch.」
  async tell(errors: string[]): Promise<void> {
    await this.told.tell(errors.map((error) => from(this.env.NAME).receive(this.env.NAME, error)));
  }

  // "connectivity is state btw."
  // 「[Opus 5.6] Whether what the Worker asked answers: the id of the Error it is while it does not.」
  async reached(what: string, why: string | null): Promise<string | null> {
    const said = new Request(`https://c${OF_ITSELF}`, { method: "POST", body: JSON.stringify({ what, why }) });
    try {
      const kept = await this.peer.fetch(said);
      if (!kept.ok) throw new Error(await kept.text());
      return (await kept.json<{ id: string | null }>()).id;
    } finally {
      this.tells();
    }
  }

  async errors(): Promise<Awaited<ReturnType<Told["standing"]>>> {
    return this.told.standing();
  }

  // 「[Opus 5.6] What the Rust let go of (src/told.rs), and what was thrown here. Nobody waits for it to leave.」
  private tells(thrown: SacredError[] = []) {
    const gone = [...AtC.let_go(), ...thrown.map((error) => JSON.stringify(error))];
    if (gone.length > 0) this.ctx.waitUntil(this.tell(gone));
  }

  // "if we want to keep things longer that is an intentional act, not something the system should decide to just linger on."
  // 「[Opus 5.6] C wakes to take out what is over (src/kept.rs), and for the Errors nobody has yet. Cloudflare wakes」
  // 「[Opus 5.6] it again for an alarm that threw six times, and then no more: what failed is told, and C asks itself.」
  async alarm(): Promise<void> {
    let did = false;
    try {
      did = (await this.peer.alarm()).ok;
      if ((await this.ctx.storage.get(BROKE_ON)) !== undefined) await this.ctx.storage.delete(BROKE_ON);
    } catch (why) {
      await this.lasts(thrown(this.env.NAME, `${this.env.NAME} woke, and did not do all it woke for`, why));
    }
    if (!did) await this.wakesAgain();
    this.tells();
    await this.told.again();
  }

  // "connectivity is state btw."
  // 「[Opus 5.6] C wakes for the same again and again: what it breaks on is told once, until it breaks on another.」
  private async lasts(error: SacredError) {
    try {
      if ((await this.ctx.storage.get(BROKE_ON)) === error.why) return;
      await this.ctx.storage.put(BROKE_ON, error.why);
    } catch (why) {
      this.tells([thrown(this.env.NAME, `what ${this.env.NAME} broke on as it woke was not kept`, why)]);
    }
    this.tells([error]);
  }

  private async wakesAgain() {
    const at = Date.now() + WOKEN_AGAIN;
    const asked = await this.ctx.storage.getAlarm();
    if (asked === null || asked > at) await this.ctx.storage.setAlarm(at);
  }

  // 「[Opus 5.5] A watch of what waits on a person is a WebSocket C keeps while it sleeps」
  // 「[Opus 5.5] (src/lib.rs watching): it only hands to the person, and hears nothing.」
  webSocketMessage() {}

  webSocketClose(ws: WebSocket, code: number, reason: string) {
    closes(ws, code, reason, (error) => this.tells([error]), this.env.NAME);
  }

  // 「[Opus 5.6] Cloudflare calls this for what is no disconnection.」
  webSocketError(_ws: WebSocket, why: unknown) {
    this.tells([thrown(this.env.NAME, "a watch broke", why)]);
  }
}

// 「[Opus 5.6] Closed from this side too, unless it is already. 1005, 1006 and 1015 say how a socket ended, and may」
// 「[Opus 5.6] not be sent.」
function closes(ws: WebSocket, code: number, reason: string, tells: Tells, name: string) {
  if (ws.readyState === WebSocket.CLOSED) return;
  try {
    ws.close([1005, 1006, 1015].includes(code) ? 1000 : code, reason);
  } catch (why) {
    tells(thrown(name, "a watch was not closed", why));
  }
}

// 「[Opus 5.5] How often a watch says it is still there with nothing new: mycelia takes a」
// 「[Opus 5.5] watch silent for 90 s as gone (pushed.d SILENT_SECONDS), laye says so every 25.」
const STILL_THERE = 25_000;

// "so comms stay online, even when working on a QNTX heavily"
// 「[Opus 5.5] A person's watch at laye's name, as an event stream, as mycelia holds it:」
// 「[Opus 5.5] each event what waits on them whole, C's and the laye behind C's, merged.」
// 「[Opus 5.6] At a person's own laye the watch is held whether or not the laye behind it answers. At C's own」
// 「[Opus 5.6] name there is none behind it: the laye that holds the person's phone watches there.」
async function watched(request: Request, tells: Tells, asks: Asks[], name: string, stands: "alone" | "before another" | "with another"): Promise<Response> {
  const authorization = request.headers.get("Authorization") || "";
  const open = () => Promise.all(asks.map((ask) => ask(new Request(request.url, { headers: { Upgrade: "websocket", Authorization: authorization } }))));
  let behind: Promise<Response> | null = null;
  let watches: Response[];
  if (stands === "with another") {
    const both = await halves(() => fetch(request), open);
    if (!both.atC) return refused(BEHIND, both.behind);
    watches = both.atC;
    behind = Promise.resolve(both.behind);
  } else {
    watches = await open();
    if (stands === "before another") behind = inTime((signal) => fetch(request, { signal }));
  }
  const sockets = watches.flatMap((watch) => (watch.webSocket ? [watch.webSocket] : []));
  if (sockets.length === 0) return behind ?? watches[0] ?? refused(name, new Response("no watch was opened", { status: 503 }));
  for (const ws of sockets) ws.accept();

  const { readable, writable } = new TransformStream();
  const writer = writable.getWriter();
  const encoder = new TextEncoder();
  let held = true;
  const write = (text: string) => {
    if (!held) return;
    writer.write(encoder.encode(text)).catch(end);
  };
  const says = new Watched(sockets.map(() => name), behind !== null, write);
  const still = setInterval(() => write(": still here\n\n"), STILL_THERE);
  const end = () => {
    if (!held) return;
    held = false;
    clearInterval(still);
    // 「[Opus 5.6] null: the asker went away, and there is nobody to end it for.」
    if (writer.desiredSize !== null) writer.close().catch((why: unknown) => tells(thrown(name, "a watch was not ended", why)));
    for (const ws of sockets) closes(ws, 1000, "the watch ended", tells, name);
  };

  sockets.forEach((ws, one) => {
    ws.addEventListener("message", (e) => {
      try {
        says.atC(one, JSON.parse(String(e.data)));
      } catch (why) {
        // 「[Opus 5.6] What C handed is not what waits: kept as it was, and said.」
        tells(thrown(name, `what ${name} said on a watch did not read`, why));
      }
    });
    ws.addEventListener("close", end);
  });

  if (behind) {
    (async () => {
      const answered = await behind;
      // 「[Opus 5.6] Refused by the laye behind C: said beside C's half, and asked again as mycelia opens this again.」
      if (!answered.ok || !answered.body) {
        says.fromBehind({ error: await answered.text().catch((unread: unknown) => String(unread)), status: answered.status });
        setTimeout(end, STILL_THERE);
        return;
      }
      const reader = answered.body.getReader();
      const decoder = new TextDecoder();
      let said = "";
      for (;;) {
        const { value, done } = await reader.read();
        if (done) break;
        said += decoder.decode(value, { stream: true });
        const read = events(said);
        said = read.rest;
        for (const data of read.events) {
          if (data === null) continue;
          try {
            says.fromBehind(JSON.parse(data));
          } catch (why) {
            // 「[Opus 5.6] What the laye behind C said is not what waits: kept as it was, and said.」
            tells(thrown(name, `what ${BEHIND} said on a watch did not read`, why));
          }
        }
      }
      // 「[Opus 5.5] The laye behind C ended its watch, as it does after its hour: this one」
      // 「[Opus 5.5] ends too, and mycelia opens both again.」
      end();
    })().catch((why: unknown) => {
      // 「[Opus 5.6] The asker went away: that is how a watch ends, and nothing broke.」
      if (held) tells(thrown(name, `the watch at ${BEHIND} broke off`, why));
      end();
    });
  }

  return new Response(readable, {
    headers: { "Content-Type": "text/event-stream", "Cache-Control": "no-cache" },
  });
}

export const Peer = durableObject(reporting, HeldPeer);

// 「[Opus 5.5] What C answered it holds nothing of, for this isolate (src/front.js NotHeld).」
const notHeld = new NotHeld();

// 「[Opus 5.5] What C answered the same ask, for this isolate (src/front.js Kept).」
let kept: Kept | null = null;
const keptBy = (env: Env): Kept =>
  (kept ??= new Kept(Date.now, typeof caches === "undefined" ? null : caches.default, (why) => {
    gone.push(JSON.stringify(thrown(env.NAME, `what ${env.NAME} answered was not kept to answer again`, why)));
  }));

// 「[Opus 5.6] What is let go of beside any one request, for this isolate: it goes with the next that ends.」
const gone: string[] = [];

const itself = (env: Env) => env.PEER.get(env.PEER.idFromName(env.NAME));

// 「[Opus 5.6] A Worker keeps nothing: its Errors are its Durable Object's to keep and send. Where that takes none,」
// 「[Opus 5.6] they are sent from here, and said in the log.」
async function handsOver(env: Env, errors: string[]): Promise<void> {
  try {
    await itself(env).tell(errors);
  } catch (why) {
    const all = [thrown(env.NAME, `${env.NAME} took no Errors of its Worker`, why), ...errors.map((error) => from(env.NAME).receive(env.NAME, error))];
    await new Told(NOWHERE, reporting(env)).tell(all);
  }
}

const NOWHERE: Storing = {
  get: async () => undefined,
  put: async () => Promise.reject(new Error("a Worker has no storage")),
  delete: async () => false,
  list: async () => new Map(),
  getAlarm: async () => null,
  setAlarm: async () => {},
};

// "connectivity is state btw."
// 「[Opus 5.6] Whether the laye behind answers, as this isolate last heard it. This laye's Durable Object holds it」
// 「[Opus 5.6] (src/told.rs Standings), and is told as it changes, and each minute while it is down.」
const heardOf = new Map<string, { why: string | null; id: string | undefined; at: number }>();
const SAID_AGAIN = 60_000;
// 「[Opus 5.6] That it answers is said again too: another isolate may have said since that it does not.」
const ANSWERS_AGAIN = 600_000;

function hears(env: Env, what: string, tells: Tells, waits: (on: Promise<unknown>) => void): Heard {
  const says = async (why: string | null): Promise<string | undefined> => {
    try {
      const id = (await itself(env).reached(what, why)) ?? undefined;
      heardOf.set(what, { why, id, at: Date.now() });
      return id;
    } catch (unheard) {
      const error = thrown(env.NAME, `whether ${what} answers was not kept`, `${unheard}${why ? `, and it does not: ${why}` : ""}`);
      tells(error);
      return error.id;
    }
  };
  return async (why) => {
    const was = heardOf.get(what);
    if (was && was.why === why && Date.now() - was.at < (why === null ? ANSWERS_AGAIN : SAID_AGAIN)) return was.id;
    if (why !== null) return says(why);
    heardOf.set(what, { why, id: undefined, at: Date.now() });
    waits(says(null));
    return undefined;
  };
}

// 「[Opus 5.5] Who signed an ask, by the origins C's Durable Object takes signatures for.」
const signerOf = (env: Env) => (authorization: string): string | null => AtC.signer(authorization, env.LAYE || "", env.SIGNED_AT_TOO || "") ?? null;

export default worker(reporting, {
  async fetch(request: Request, env: Env, ctx: ExecutionContext) {
    AtC.named_as(env.NAME);
    const waits = (on: Promise<unknown>) => ctx.waitUntil(on);
    const tells: Tells = (error) => waits(handsOver(env, [JSON.stringify(error)]));
    // "stop writing loglines for banale things"
    // 「[Opus 5.5] No line from here: what C fails at reaches the node, and Sentry, whole.」
    try {
      return await answer(request, env, tells, hears(env, env.LAYE || BEHIND, tells, waits));
    } catch (why) {
      const error = thrown(env.NAME, `${env.NAME} did not answer ${routeOf(new URL(request.url).pathname)}`, why);
      tells(error);
      return failed(error);
    } finally {
      const let_go = [...gone.splice(0), ...AtC.let_go()];
      if (let_go.length > 0) waits(handsOver(env, let_go));
    }
  },
});

// "nothing you create is a black box"
// 「[Fable 5.2] Where what was said is kept, and why C kept it, on the trace of the send.」
function keptAt(where: string, why: string | null) {
  const span = getActiveSpan();
  if (!span) return;
  span.setAttribute("said.kept_at", where);
  if (why) span.setAttribute("said.kept_why", why);
}

// "c should not care about a bad sender"
const SIGN_IN = "/laye/passkey/signin/";

// 「[Opus 5.6] What the Worker says of a sign-in without waking C: one begun for the passkeys the browser」
// 「[Opus 5.6] names, the way to the page for whom mycelia sent, and no to what no laye began or signed.」
// 「[Opus 5.6] Null is C's to say.」
async function signingIn(request: Request, env: Env, url: URL): Promise<Response | null> {
  const { PASSKEYS_OF: of, PASSKEYS_AT: at, C_KEY: key, SESSIONS_FROM: behind } = env;
  const { pathname: path, searchParams: asked } = url;
  if (!of || !at) return null;
  const own = env.OWN_NAME ?? "";
  const origin = request.headers.get("Origin") ?? "";
  const no = (status: number, error: string) => Response.json({ error }, { status });
  if (path === `${SIGN_IN}begin`) {
    const begun = AtC.begun(await request.clone().text(), origin, of, at, own, key);
    return begun ? new Response(begun, { headers: { "Content-Type": "application/json" } }) : null;
  }
  if (path === `${SIGN_IN}finish`) {
    const why = AtC.no_sign_in(await request.clone().text(), origin, of, at, own, key, behind);
    return why ? no(401, why) : null;
  }
  // "LGI being laye.ground.institute's laye that my C laye recognises, just like how another operator's laye could recognise it"
  // 「[Opus 5.6] Until it has a passkey of its own, its operator is shown to it by the laye it knows them from.」
  if (own && path === "/laye/door/own" && url.hostname === own) {
    return Response.redirect(`https://${of}/laye/door/home?door=${encodeURIComponent(`https://${own}/door`)}`, 302);
  }
  if (path === "/laye/door/home") {
    const door = asked.get("door") ?? "";
    const journey = AtC.journey(door, own, key);
    if (!journey) return no(401, `laye sends nobody back to "${door}"`);
    return new Response(null, { status: 302, headers: { Location: "/door", "Set-Cookie": journey } });
  }
  if (path === "/laye/passkey/me" || path === "/laye/door/send" || path === "/laye/door/home/result" || path === "/laye/fine" || path === "/laye/fine/back") {
    const why = AtC.nobodys(path, request.headers.get("Cookie") ?? "", asked.get("home") ?? "", own, key, behind);
    return why ? no(path === "/laye/door/home/result" ? 404 : 401, why) : null;
  }
  return null;
}

async function answer(request: Request, env: Env, tells: Tells, heard: Heard): Promise<Response> {
  const kept = keptBy(env);
  const url = new URL(request.url);
  // "ok, so i want C to be the one"
  // 「[Fable 5.2] At laye's own name C stands in front: what it does not answer itself」
  // 「[Fable 5.2] goes on, as it came, to the laye that name's record points at.」
  const peer = itself(env);
  // "we will never everpay a cent to cloudfront as along as we can do something on our side"
  // 「[Fable 5.2] A press the service tells of is this laye's own to read and do: no laye behind it is asked」
  // 「[Fable 5.2] (src/lib.rs told_of_a_press).」
  if (request.method === "POST" && url.pathname.startsWith("/laye/device/pressed/")) return peer.fetch(request);
  // 「[Opus 5.6] At C's own name too: there it is asked by the CFLaye in front of it (src/front.ts inTurn).」
  const elsewhere = signsInElsewhere(url, request.method, env.OWN_NAME, env.ALSO_NAMED);
  if (elsewhere) return Response.redirect(elsewhere, 302);
  const signsIn = AtC.at_c(request.method, url.pathname) || url.pathname === "/laye/door/own" ? await signingIn(request, env, url) : null;
  if (signsIn) return signsIn;
  const name = itsName(url, env.OWN_NAME, env.ALSO_NAMED);
  const said = administers(url, request.method, name, env.ADMINISTRATOR);
  if (said) return Response.json(said);
  const signedForIt = () => AtC.signer(request.headers.get("Authorization") ?? "", name ?? "", "") !== undefined;
  const itsOwn = !!env.LAYE && asksItsOwn(url, name, signedForIt, AtC.at_c(request.method, url.pathname));
  if (itsOwn || handedOn(url, env.LAYE)) {
    const behindIt: Asks = itsOwn ? askedBehind(env.LAYE ?? "", (asked) => fetch(asked), heard) : (asked) => fetch(asked);
    const passOn = itsOwn ? behindIt : saysWhy(env.LAYE ?? "", behindIt, heard);
    const here: Asks = (asked) => peer.fetch(asked);
    const { NEXT, NEXT_AT } = env;
    const next: Asks | null = NEXT && NEXT_AT ? (asked) => NEXT.fetch(atItsName(asked, NEXT_AT)) : null;
    const each = whoIsAsked(here, next, !!env.ADMITTERS);
    const ask = each.length > 1 ? inTurn(here, next) : (each[0] ?? here);
    const keepsOwn = env.KEEPS_OWN === "yes";
    // "but my messages should be C not lgi"
    // 「[Opus 5.6] What a person's own laye keeps is shown as that laye says it, though it was asked through another.」
    if (request.method === "GET" && url.pathname === WATCH) return watched(request, tells, each, env.NAME, keepsOwn || next ? "before another" : "with another");
    // 「[Opus 5.5] The row a session reads its news off: the laye behind C's, with C's.」
    if (rowAsJson(url, request.method)) {
      const key = Kept.key(request, whoAsks(request.headers.get("Authorization"), signerOf(env)), true);
      const given = await kept.get(key);
      if (given) return given;
      const asIt = request.clone();
      const [behind, ...rows] = await Promise.all([inTime((signal) => behindIt(new Request(asIt, { signal }))), ...each.map((one) => one(request.clone()))]);
      const left = rows.filter((row) => row.ok && !row.headers.has(HANDS_ON));
      if (left.length === 0) return saysWhy(env.LAYE ?? "", async () => behind)(asIt);
      const unread = (why: unknown) => {
        tells(thrown(env.NAME, `the row at ${BEHIND} did not read`, why));
        return null;
      };
      let row = behind.ok ? await behind.json<Row>().catch(unread) : null;
      for (const one of left) row = onTheRow(row, await one.json<Row>());
      return kept.keep(key, Response.json(behind.ok ? row : { ...row, not_answered: [await whyNot(BEHIND, behind)] }));
    }
    // "so comms stay online, even when working on a QNTX heavily"
    // 「[Opus 5.5] What is said to a name is C's to answer first; what C does not」
    // 「[Opus 5.5] hold goes on as it came, its body read once by C and once there.」
    if (AtC.at_c(request.method, url.pathname)) {
      const asIt = request.clone();
      const once = remembersNotHeld(url, request.method);
      if (once && notHeld.has(url.href)) return passOn(handedOnByC(asIt));
      const key = Kept.key(request, whoAsks(request.headers.get("Authorization"), signerOf(env)), true);
      const given = keeps(url, request.method) ? await kept.get(key) : null;
      if (given) return given;
      // 「[Opus 5.5] What waits on a person is shown whole: C's and the laye behind C's.」
      if (request.method === "GET" && url.pathname === "/laye/collected") {
        const [behind, ...atC] = await Promise.all([inTime((signal) => behindIt(new Request(asIt, { signal }))), ...each.map((one) => one(request.clone()))]);
        // 「[Opus 5.5] C not answering is no reason to show the person less than they saw before.」
        const shown = [...atC, behind].filter((one) => one.ok && !one.headers.has(HANDS_ON));
        if (shown.length === 0) return saysWhy(env.LAYE ?? "", async () => behind)(asIt);
        let whole: Collected = { collected: [] };
        for (const one of shown) whole = merged(whole, await one.json<Collected>());
        const asked = [...atC.map((answered) => ({ at: env.NAME, answered })), { at: BEHIND, answered: behind }];
        return Response.json({ ...whole, ...(await notAnswered(asked)) });
      }
      const answered = await ask(request);
      if (cAnswered(answered)) return keeps(url, request.method) ? kept.keep(key, answered) : answered;
      if (answered.headers.get(HANDS_ON) === "own") return own(asIt, behindIt, ask, keptAt);
      if (answered.headers.has(KEPT_WHY)) keptAt("C", answered.headers.get(KEPT_WHY));
      if (once && answered.headers.has(HANDS_ON)) notHeld.add(url.href);
      return passOn(handedOnByC(asIt));
    }
    return passOn(request);
  }
  if (url.pathname === "/health") {
    const said = await (await peer.fetch("https://c/peer")).json();
    // "nothing you create is a black box"
    return Response.json({ [env.NAME]: "up", peer: said, errors: await peer.errors() });
  }
  if (request.method === "GET" && url.pathname === WATCH && request.headers.get("Upgrade") !== "websocket") {
    return watched(request, tells, [(asked) => peer.fetch(asked)], env.NAME, "alone");
  }
  // "c should not care about a bad sender"
  // 「[Opus 5.5] At C's own name too, the same ask is one ask of C's Durable Object.」
  if (!keeps(url, request.method) || !AtC.at_c(request.method, url.pathname)) return peer.fetch(request);
  const key = Kept.key(request, whoAsks(request.headers.get("Authorization"), signerOf(env)), false);
  const given = await kept.get(key);
  if (given) return given;
  const answered = await peer.fetch(request);
  return answered.status < 500 ? kept.keep(key, answered) : answered;
}
