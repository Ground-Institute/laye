import type { Answered } from "sacred-error/cloudflare";

// "laye owns identity, laye owns login, laye owns A2A"
// "laye needs to keep being there when qntx is down"
// "ok, so i want C to be the one"
// "can't we have it work in a way that we dont need to build the same parser twice?"

// 「[Fable 5.2] Every request at laye's own name is handed on, as it came, to the laye」
// 「[Fable 5.2] behind C. Who administers laye is laye's to say, from what ground says」
// 「[Fable 5.2] of it (Ground-Institute/laye, governed_by): C reads no pbt.」

// 「[Fable 5.2] Whether a request is handed on: it came for laye's name. At any other」
// 「[Fable 5.2] name C is the peer it always was.」
export function handedOn(url: URL, laye: string | undefined): boolean {
  return !!laye && url.hostname === laye;
}

// "laye.sbvh.nl is my laye"
// 「[Opus 5.6] Which of a laye's own names it is asked at: the one it signs its operator in at, or another it goes」
// 「[Opus 5.6] by. Asked at a name that is none of them, it is the first, which is then not the one asked.」
export function itsName(url: URL, ownName: string | undefined, also: string | undefined): string | undefined {
  return alsoNamed(url, also) ? url.hostname : ownName;
}

function alsoNamed(url: URL, also: string | undefined): boolean {
  return (also ?? "").split(",").some((name) => name.trim() === url.hostname);
}

// 「[Opus 5.6] A passkey is one name's. A sign-in begun at another name of the same laye goes on, as it came, at」
// 「[Opus 5.6] the name the passkey was made at. null: there is nothing to send on.」
export function signsInElsewhere(url: URL, method: string, ownName: string | undefined, also: string | undefined): string | null {
  if (!ownName || method !== "GET" || !alsoNamed(url, also)) return null;
  if (url.pathname !== "/laye/door/home" && url.pathname !== "/laye/door/own") return null;
  return `https://${ownName}${url.pathname}${url.search}`;
}

// "I should be running on my laye, me being myself as my own operator with my own agents."
// "C being the laye i depend on"
// 「[Opus 5.6] Whether this is one of a person's own agents asking their own laye: what it signed, it signed for」
// 「[Opus 5.6] that laye's own name. The laye behind and the CFLaye in front pass on what was signed for another.」
// 「[Opus 5.6] It is answered whole there: what C keeps, and what only the laye behind it has, asked of that one by C.」
export function asksItsOwn(url: URL, ownName: string | undefined, signedForIt: () => boolean, atC: boolean): boolean {
  // 「[Opus 5.6] What layes bring each other is said to C alone, and the watch is the person's, not an agent's.」
  if (!ownName || url.hostname !== ownName || url.pathname.startsWith("/laye/kept/") || url.pathname === WATCH) return false;
  return (atC || behindAlone(url)) && signedForIt();
}

// 「[Opus 5.6] What a session asks of its laye that C has not: a question for the person's phone and what they」
// 「[Opus 5.6] answered.」
export function behindAlone(url: URL): boolean {
  return url.pathname === "/laye/asked" || url.pathname.startsWith("/laye/asked/");
}

// "me being myself as my own operator"
// 「[Opus 5.6] Whether somebody administers a person's own laye, which that laye says of itself to whoever asks, as」
// 「[Opus 5.6] ground does (administers.d). null: this is not asked, or no administrator is named to it.」
export function administers(url: URL, method: string, ownName: string | undefined, administrator: string | undefined): { administers: boolean; administrator: string } | null {
  const at = "/laye/administrator/";
  if (!ownName || !administrator || method !== "GET" || url.hostname !== ownName || !url.pathname.startsWith(at)) return null;
  const name = url.pathname.slice(at.length);
  return { administers: name === administrator, administrator: name };
}

// "Bare error violated error axiom"
// 「[Opus 5.6] The laye behind did not answer, or what stands before it answered for it, with a page or nothing」
// 「[Opus 5.6] at all: who was asked is said, and all that came back. What that laye says itself passes as it is.」
export function saysWhy(name: string, ask: Asks): Asks {
  return async (request) => {
    let answered: Response;
    try {
      answered = await ask(request);
    } catch (unreached: unknown) {
      return Response.json({ error: `${name} was asked, and did not answer: ${String(unreached)}` }, { status: 502 });
    }
    if (answered.status < 500 || (answered.headers.get("Content-Type") ?? "").includes("json")) return answered;
    const { status, statusText } = answered;
    const came = await answered.text().catch((unread: unknown) => String(unread));
    return Response.json({ error: `${name} was asked, and answered ${`${status} ${statusText}`.trim()}: ${came || "nothing more"}` }, { status, headers: carried(answered.headers) });
  };
}

// 「[Opus 5.6] What names the failure and says when to ask again goes with it. What described the page does not.」
function carried(from: Headers): Headers {
  const goes = new Headers(from);
  for (const name of ["Content-Type", "Content-Length", "Content-Encoding", "Transfer-Encoding"]) goes.delete(name);
  return goes;
}

// 「[Opus 5.6] The laye behind, asked by its own name: not reached, that is said, and is not C failing.」
export function askedBehind(name: string, ask: Asks): Asks {
  return saysWhy(name, (request) => ask(atItsName(request, name)));
}

// "ok, but i wanted laye to own A2A, in a proper way."
// "so comms stay online, even when working on a QNTX heavily"
// 「[Opus 5.5] What a session says to a name at laye's name is asked of C first: A2A's」
// 「[Opus 5.5] send and Task to a name, and the receiver's ask for what was said to it」
// 「[Opus 5.5] (src/said.rs). What C answers with HANDS_ON goes on as it came.」
export const HANDS_ON = "x-c-hands-on";

// 「[Opus 5.5] While what waits on a person is kept both at C and at the laye behind it,」
// 「[Opus 5.5] the person is shown both: C's and that laye's, each answered whole.」
export type Collected = { collected?: unknown };

export function merged(atC: Collected | null, behind: Collected | null): { collected: unknown[] } {
  const of = (answer: Collected | null): unknown[] => (answer && Array.isArray(answer.collected) ? answer.collected : []);
  return { collected: [...of(atC), ...of(behind)] };
}

// "The ERROR is never collapsed, dropped, swallowed, truncated or suppressed"
// 「[Opus 5.6] What did not answer of what waits, by name and status, beside what did: a list without it」
// 「[Opus 5.6] reads as if nothing else waits. A refusal, under 500, is an answer.」
export const BEHIND = "the laye behind it";
export type NotAnswered = { at: string; status: number; why: string };

export async function notAnswered(asked: { at: string; answered: Response }[]): Promise<{ not_answered?: NotAnswered[] }> {
  const none = await Promise.all(asked.filter((one) => one.answered.status >= 500).map((one) => whyNot(one.at, one.answered)));
  return none.length > 0 ? { not_answered: none } : {};
}

export async function whyNot(at: string, answered: Response): Promise<NotAnswered> {
  const why = await answered.text().catch((unread: unknown) => String(unread));
  return { at, status: answered.status, why: why || `it answered ${answered.status}, and nothing more` };
}

// "i also dont see them in ag though weirdly enough. but i saw them before"
// 「[Opus 5.6] What a watch says, whole: each half as it was last pushed, and by name each that pushed why it」
// 「[Opus 5.6] could not read what waits in its place.」
export type Half = { at: string; said: Collected & { error?: unknown; status?: number } };

export function onTheWatch(halves: Half[]): { collected: unknown[]; not_answered?: NotAnswered[] } {
  const { collected } = halves.reduce<{ collected: unknown[] }>((all, half) => merged(all, half.said), { collected: [] });
  const none = halves
    .filter((half) => half.said.error !== undefined)
    .map((half) => ({ at: half.at, status: half.said.status ?? 503, why: String(half.said.error) }));
  return none.length > 0 ? { collected, not_answered: none } : { collected };
}

// 「[Opus 5.6] A watch refused, on one line: mycelia takes an empty line for laye saying it is still there」
// 「[Opus 5.6] (pushed.d nextEvent), and would keep an old list as current by whatever page a proxy answers.」
export async function refused(at: string, answered: Response): Promise<Response> {
  return Response.json(await notAnswered([{ at, answered }]), { status: 503 });
}

// 「[Opus 5.6] A watch says what waits whole, or is not held: where the laye behind C did not answer as it」
// 「[Opus 5.6] was opened, the asker gets that, C is not woken, and mycelia opens it again (pushed.d). Held」
// 「[Opus 5.6] on C's half alone it said that half was all of it, with no end, from 2026-12-25 10:33:25 UTC.」
export async function halves<T>(behind: () => Promise<Response>, atC: () => Promise<T>): Promise<{ behind: Response; atC: T | null }> {
  const answered = await behind();
  return { behind: answered, atC: answered.status >= 500 ? null : await atC() };
}

// "yeah, but the idea is, i have my own laye the C one in Cloudflare and AWS could technically go down and i am fine for laye's A2a"
// 「[Opus 5.6] How long the laye behind C is waited for beside what C holds itself, in milliseconds. After」
// 「[Opus 5.6] it, C's own is answered, and that the other did not answer is said by name.」
export const BEHIND_WAIT = 5_000;

export async function inTime(ask: (signal: AbortSignal) => Promise<Response>, wait: number = BEHIND_WAIT): Promise<Response> {
  const gives = new AbortController();
  const timer = setTimeout(() => gives.abort(new Error(`nothing was answered within ${wait} ms`)), wait);
  try {
    return await ask(gives.signal);
  } catch (unreached: unknown) {
    return new Response(String(gives.signal.aborted ? gives.signal.reason : unreached), { status: 504 });
  } finally {
    // 「[Opus 5.6] Answered in time, it may go on saying: a watch lasts an hour.」
    clearTimeout(timer);
  }
}

// 「[Opus 5.6] A watch of C's own and what the laye behind C adds. C's is said at once where that laye was」
// 「[Opus 5.6] heard, and nothing is said before it is heard or did not answer: half a list, unsaid to be」
// 「[Opus 5.6] half, reads as if nothing else waits.」
export class Watched {
  private each: Half[];
  private behind: Half | null;
  // 「[Opus 5.6] Who has not said its first word yet.」
  private unheard: Set<Half>;
  private write: (said: string) => void;

  constructor(names: string[], hasBehind: boolean, write: (said: string) => void) {
    this.each = names.map((at) => ({ at, said: { collected: [] } }));
    this.behind = hasBehind ? { at: BEHIND, said: { collected: [] } } : null;
    this.unheard = new Set(this.behind ? [...this.each, this.behind] : this.each);
    this.write = write;
  }

  atC(one: number, said: Half["said"]): void {
    const half = this.each[one];
    if (!half) return;
    this.hears(half, said);
  }

  fromBehind(said: Half["said"]): void {
    if (!this.behind) return;
    this.hears(this.behind, said);
  }

  private hears(half: Half, said: Half["said"]): void {
    half.said = said;
    this.unheard.delete(half);
    if (this.unheard.size === 0) this.say();
  }

  private say(): void {
    this.write(`data: ${JSON.stringify(onTheWatch(this.behind ? [...this.each, this.behind] : this.each))}\n\n`);
  }
}

// 「[Opus 5.5] The row as the laye behind C draws it, with what C left on it: its items」
// 「[Opus 5.5] after the row's own. C's alone when the laye behind C did not answer.」
export type Row = { items?: unknown; deploys?: unknown };

export function onTheRow(behind: Row | null, atC: Row | null): Row & { items: unknown[] } {
  const items = (row: Row | null): unknown[] | null => (row && Array.isArray(row.items) ? row.items : null);
  const theirs = items(behind);
  const row: Row = behind && theirs ? behind : { deploys: [] };
  return { ...row, items: [...(theirs ?? []), ...(items(atC) ?? [])] };
}

// 「[Opus 5.5] Whether the row is asked as JSON, the only way news is read off it.」
export function rowAsJson(url: URL, method: string): boolean {
  return method === "GET" && url.pathname === "/am/statusline" && url.searchParams.get("format") === "json";
}

// "Yeah, so like 200, that's not very interesting. Yeah, gets the same rule as the other two."
// 「[Opus 5.6] Whether a request ended as it always does, and so is not sent as spans: a ground asking for its」
// 「[Opus 5.6] row or an item on it, answered 200 within ROUTINE_WITHIN. One of those in a thousand is sent all」
// 「[Opus 5.6] the same. One refused, failed or slow is always sent. QNTX has the same rule for what its peers」
// 「[Opus 5.6] ask (server/accesslog.go RoutineSpan).」
//
// 「[Opus 5.6] Asked through two layes, one ask is three request spans, a fetch and about ten storage spans:」
// 「[Opus 5.6] some 15,000 request spans and most of 69,000 storage spans in a day (2026-12-31).」
export const ROUTINE_WITHIN = 1_000;

export function routine({ trace, method, path, status, failed, took }: Answered): boolean {
  if (method !== "GET" || status !== 200 || failed || took >= ROUTINE_WITHIN) return false;
  if (!path || !/^\/am\/statusline(\/[^/]+)?$/.test(path)) return false;
  // 「[Opus 5.6] By the trace's id, so each laye a request goes through says the same of it.」
  return parseInt(trace.slice(-8), 16) >= 2 ** 32 / 1000;
}

// "so comms stay online, even when working on a QNTX heavily"
// 「[Opus 5.5] Where a person watches what waits on them, as mycelia holds it.」
export const WATCH = "/laye/collected/watch";

// 「[Opus 5.5] The events whole in what an event stream said so far, and what is left of」
// 「[Opus 5.5] it: each event's data, or null for one that carries none (laye saying it is」
// 「[Opus 5.5] still there), as mycelia reads them (pushed.d nextEvent).」
export function events(said: string): { events: (string | null)[]; rest: string } {
  const out: (string | null)[] = [];
  let rest = said;
  for (;;) {
    const end = rest.indexOf("\n\n");
    if (end < 0) break;
    const event = rest.slice(0, end);
    rest = rest.slice(end + 2);
    const data = event.startsWith("data: ") ? event.slice("data: ".length) : null;
    out.push(data);
  }
  return { events: out, rest };
}

// "how are we treating error's ? is any of it in line with the recent sacred-error work ?"
// 「[Opus 5.5] What C's peer answered when it is C's own failure, from 500, as it came; else null.」
// 「[Opus 5.5] Under 500 it was how C was asked, and the asker is answered the Error.」
export async function ownFailure(answered: Response): Promise<string | null> {
  if (answered.status < 500) return null;
  return answered.clone().text().catch((unread: unknown) => String(unread));
}

// "you would think C being down, should bring the entire A2A down, how do you plan on making us more resilient still?"
// 「[Opus 5.5] Whether C's answer is the one the asker gets. C's own failure, from 500, is not: the laye」
// 「[Opus 5.5] behind C is asked as if C had handed it on, and answers what it holds.」
export function cAnswered(answered: Response): boolean {
  return !answered.headers.has(HANDS_ON) && answered.status < 500;
}

// "so LGI doesnt own my own users, those stay mine."
// "so comms stay online, even when working on a QNTX heavily"
// 「[Fable 5.2] What one of a person's agents says to another is their own laye's to keep: C says so」
// 「[Fable 5.2] with HANDS_ON "own" (src/said.rs Own). Where that laye does not take it, down or not」
// 「[Fable 5.2] knowing the name, C is asked again with ALONE, and keeps it.」
export const ALONE = "x-c-alone";

// 「[Fable 5.2] On C's answer to a send it kept: why it was C's to keep (src/said.rs between).」
export const KEPT_WHY = "x-c-kept-why";

// 「[Fable 5.2] said: told where what was said is kept, and when C kept it, why (src/sentry.js keptAt).」
export type Asks = (request: Request) => Promise<Response>;

// "C will still be my C,"
// "the one of Brandon."
// "but LGI would be getting its own CFLaye"
// 「[Opus 5.6] One CFLaye stands in front of another: what is here is answered here, and what is not is」
// 「[Opus 5.6] asked of the next. Not here is what it hands on, a key it does not know (401, 403), and what」
// 「[Opus 5.6] it failed at. Two agents it knows as one person's ("own") are known here. The last one asked」
// 「[Opus 5.6] is who answers, its refusal too.」
export function inTurn(here: Asks, next: Asks | null): Asks {
  if (!next) return here;
  return async (request) => {
    const again = request.clone();
    const answered = await here(request);
    const whose = answered.headers.get(HANDS_ON);
    const notHere = whose === null ? answered.status === 401 || answered.status === 403 || answered.status >= 500 : whose !== "own";
    return notHere ? next(again) : answered;
  };
}

// 「[Opus 5.6] Who is asked, in order. One no key admits at holds nothing, so while it has a next one it is」
// 「[Opus 5.6] not woken to say so: its Durable Object sleeps, and the next one is asked straight away.」
export function whoIsAsked(here: Asks, next: Asks | null, admits: boolean): Asks[] {
  if (!next) return [here];
  return admits ? [here, next] : [next];
}

// 「[Opus 5.6] The next one is asked at its own name, where it hands nothing on itself: the ask as it came,」
// 「[Opus 5.6] its signature for the name it was made for.」
export function atItsName(request: Request, name: string): Request {
  const at = new URL(request.url);
  at.protocol = "https:";
  at.port = "";
  at.hostname = name;
  return new Request(at.href, request);
}

export async function own(asIt: Request, behind: Asks, atC: Asks, said: (where: string, why: string | null) => void = () => {}): Promise<Response> {
  const again = new Request(asIt.clone());
  again.headers.set(ALONE, "1");
  let why: string | null = null;
  const taken = await behind(handedOnByC(asIt)).catch((unreached: unknown) => {
    why = String(unreached);
    return null;
  });
  if (taken && taken.ok) {
    said("their own laye", null);
    return taken;
  }
  const kept = await atC(again);
  if (taken) why = `it answered ${taken.status}: ${await taken.text().catch((unread: unknown) => String(unread))}`;
  said("C", `their own laye did not take it: ${why}`);
  return kept;
}

// "C being up matters"
// "like, duh, those will occur, many many many times over, and C should not care about bad senders, "
// "period."
// "nto the clients responsibility to play nice"
// 「[Opus 5.5] What C asked itself and handed on says so with HANDS_ON: the laye behind C」
// 「[Opus 5.5] answers it without asking C again, so C is asked it once.」
export function handedOnByC(request: Request): Request {
  const headers = new Headers(request.headers);
  headers.set(HANDS_ON, "1");
  return new Request(request, { headers });
}

// "C being up matters"
// 「[Opus 5.5] A GET C answered it holds nothing of is remembered for NOT_HELD_FOR: asked again,」
// 「[Opus 5.5] it goes on without C asking itself. Only where it goes is remembered, nobody's」
// 「[Opus 5.5] answer, so no signature is needed for it.」
export const NOT_HELD_FOR = 30_000;
const MOST_REMEMBERED = 10_000;

export function remembersNotHeld(url: URL, method: string): boolean {
  return method === "GET" && url.pathname !== "/laye/collected";
}

export class NotHeld {
  private seen = new Map<string, number>();
  private now: () => number;

  constructor(now: () => number = Date.now) {
    this.now = now;
  }

  has(href: string): boolean {
    const at = this.seen.get(href);
    if (at === undefined) return false;
    if (this.now() - at < NOT_HELD_FOR) return true;
    this.seen.delete(href);
    return false;
  }

  add(href: string): void {
    if (this.seen.size >= MOST_REMEMBERED) this.seen.clear();
    this.seen.set(href, this.now());
  }
}

// "c should not care about a bad sender"
// 「[Opus 5.5] What C answered a GET of a statusline item or a Task is kept for KEPT_FOR, by what was」
// 「[Opus 5.5] asked and who asked it: asked again within it, the same answer is given without」
// 「[Opus 5.5] waking C's Durable Object, so the same ask over and over is one ask of it.」
export const KEPT_FOR = 5_000;
export const KEPT = "x-c-kept";
const KEPT_AT = "x-c-kept-at";

export function keeps(url: URL, method: string): boolean {
  return method === "GET" && url.pathname !== "/laye/collected" && url.pathname !== WATCH && !signsIn(url);
}

// 「[Opus 5.6] Who somebody is, and the session mycelia collects once: each is that asker's alone, by what no」
// 「[Opus 5.6] signature says, so it is given to nobody twice.」
function signsIn(url: URL): boolean {
  return url.pathname.startsWith("/laye/passkey/") || url.pathname.startsWith("/laye/door/");
}

export type Shared = { match(at: Request): Promise<Response | undefined>; put(at: Request, answered: Response): Promise<void> };
type KeptAnswer = { at: number; status: number; headers: [string, string][]; body: ArrayBuffer };

export class Kept {
  private answers = new Map<string, KeptAnswer>();
  private now: () => number;
  private shared: Shared | null;
  private failed: (why: unknown) => void;

  // 「[Opus 5.5] shared: where every machine of a Cloudflare data centre keeps the same (caches.default),」
  // 「[Opus 5.5] as this isolate's memory is only its own.」
  // 「[Opus 5.5] failed: where what the shared cache failed at is reported; the asker is answered anyway.」
  constructor(now: () => number = Date.now, shared: Shared | null = null, failed: (why: unknown) => void = () => {}) {
    this.now = now;
    this.shared = shared;
    this.failed = failed;
  }

  // "laye should be your own, C."
  // 「[Opus 5.6] whole: C's answer with that of the laye behind it. The CFLaye in front asks C at the same name, for」
  // 「[Opus 5.6] the same session, what C holds alone: kept as one, on 2026-12-29 a session was given that for its row.」
  static key(request: Request, who: string | null, whole: boolean): string | null {
    return who === null ? null : `${request.url}\n${who}${whole ? "\nwhole" : ""}`;
  }

  // 「[Opus 5.5] Where a kept answer is in the shared cache: at the asked name, by the key's digest.」
  static async at(key: string): Promise<Request> {
    const digest = new Uint8Array(await crypto.subtle.digest("SHA-256", new TextEncoder().encode(key)));
    const hex = [...digest].map((b) => b.toString(16).padStart(2, "0")).join("");
    return new Request(`${new URL(key.split("\n")[0] ?? key).origin}/.c-kept/${hex}`);
  }

  async get(key: string | null): Promise<Response | null> {
    if (key === null) return null;
    let kept = this.answers.get(key);
    if (kept === undefined && this.shared) {
      const found = await this.shared.match(await Kept.at(key)).catch((why: unknown) => void this.failed(why));
      if (found) {
        const headers = pairs(found.headers).filter(([name]) => name !== KEPT_AT && name !== "cache-control");
        kept = { at: Number(found.headers.get(KEPT_AT)), status: found.status, headers, body: await found.arrayBuffer() };
      }
    }
    if (kept === undefined) return null;
    if (this.now() - kept.at >= KEPT_FOR) {
      this.answers.delete(key);
      return null;
    }
    // 「[Opus 5.5] Said on the answer: KEPT, and how long ago C answered it, so it can be seen live.」
    const headers = new Headers(kept.headers);
    headers.set(KEPT, String(this.now() - kept.at));
    return new Response(kept.body, { status: kept.status, headers });
  }

  async keep(key: string | null, answered: Response): Promise<Response> {
    if (key === null) return answered;
    const body = await answered.arrayBuffer();
    if (this.answers.size >= MOST_REMEMBERED) this.answers.clear();
    const kept: KeptAnswer = { at: this.now(), status: answered.status, headers: pairs(answered.headers), body };
    this.answers.set(key, kept);
    if (this.shared) {
      const headers = new Headers(kept.headers);
      headers.set(KEPT_AT, String(kept.at));
      headers.set("cache-control", `max-age=${KEPT_FOR / 1000}`);
      await this.shared.put(await Kept.at(key), new Response(body, { status: kept.status, headers })).catch((why: unknown) => this.failed(why));
    }
    return new Response(body, { status: kept.status, headers: kept.headers });
  }
}

// 「[Opus 5.5] Who asks, as C's answer depends on it: a signed ask by who signed it, as C's Durable」
// 「[Opus 5.5] Object reads it (signerOf, src/lib.rs AtC.signer), since each signature is made fresh;」
// 「[Opus 5.5] any other by what it bears. A signature that does not verify is kept for no one: null.」
export function whoAsks(authorization: string | null, signerOf: (authorization: string) => string | null): string | null {
  if (!authorization) return "";
  if (!authorization.startsWith("Signed ")) return authorization;
  const signer = signerOf(authorization);
  return signer ? `signed ${signer}` : null;
}

function pairs(headers: Headers): [string, string][] {
  const all: [string, string][] = [];
  headers.forEach((value, name) => all.push([name, value]));
  return all;
}
