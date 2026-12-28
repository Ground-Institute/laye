// laye, on a phone: the key you are, and the accounts that prove it.
//
// The key is made here and never leaves this app. An account proves itself
// once, in the provider ceremony at CEREMONY, and the binding the ceremony
// signs is held beside the key. A node's login page hands its journey to the
// app as laye://sign?<journey>; the app answers laye's challenge with the key
// and the binding, and opens where laye sends you back to.

// "think of laye like an authentication app"
// "auth and identity"
// "laye is calm"

import { BUILT } from './leave';
import { from, pass, type SacredError } from 'sacred-error';
import { define, type SacredErrorElement } from 'sacred-error/element';
import { shown } from 'sacred-error/report';
import { drawAsked, type Json } from './asked';
import type { Invitation } from './invitations';
import { doorStands, personStands, type Stands, type Way } from './root';
import type { You } from './you';

// 「[Opus 5.6] Said when the page is built (app/page.sh).」
declare const LAYE_AT: string;
declare const LAYE_CEREMONY: string;
const LAYE = LAYE_AT;
const CEREMONY = LAYE_CEREMONY;
// Where the ceremony returns to: a door the node names in am.toml.
const DOOR = 'laye://door';

// 「[Opus 5.5] What of Tauri the page uses, as its globals say it (withGlobalTauri).」
type Tauri = {
  http?: { fetch: typeof fetch };
  core: { invoke(command: string, args: object): Promise<{ url: string }> };
  opener: { openUrl(url: string): Promise<void> };
  deepLink?: {
    getCurrent(): Promise<string[] | null>;
    onOpenUrl(heard: (urls: string[]) => void): Promise<unknown>;
  };
};
const tauri = (window as unknown as { __TAURI__?: Tauri }).__TAURI__;
const ask: typeof fetch = tauri?.http?.fetch ?? window.fetch.bind(window);

// "sure take it"
// "i want A2UI typed sacred error throught the call chain from where it starts to whre it ends in line gwith ground error philosphy and how its done everywhere eles"
// 「[Opus 5.5] What the page did not do is an Error of the page's own origin, made where it failed and drawn by」
// 「[Opus 5.5] sacred-error's render, with what it was doing named and the stack it threw kept. What laye」
// 「[Opus 5.5] refuses is received whole, with the page's one line.」
define();
const here = from('laye app');

// "and that screenshot should be all the proof i need in order to continue"
// 「[Opus 5.5] Every Error the page draws ends with which laye drew it, and what the person is shown is what」
// 「[Opus 5.5] leaves (sacred-error's shown, as leave.ts sends it), whole.」
function showError(error: SacredError) {
  error = pass(error, 'drawn by ' + BUILT);
  let opened = document.querySelector<SacredErrorElement>('sacred-error.opened');
  if (!opened) {
    opened = document.createElement('sacred-error') as SacredErrorElement;
    opened.className = 'opened';
    document.body.append(opened);
  }
  opened.error = error;
  shown(error);
}

// 「[Opus 5.5] Where what was thrown was thrown, as its stack's first frame says it.」
const thrownAt = (e: unknown) =>
  String((e as Error | undefined)?.stack ?? '').split('\n').map((line) => line.trim()).find(Boolean);

function failed(doing: string, e: unknown) {
  const thrown = e as Error | undefined;
  showError(here.make({
    severity: 'error',
    context: { surface: 'laye app', region: doing },
    title: doing + ' failed',
    why: (thrown?.name ? thrown.name + ': ' : '') + String(thrown?.message ?? e),
    location: thrownAt(e),
    js_stack: thrown?.stack ? String(thrown.stack) : undefined,
  }));
}

function refused(asked: string, answered: string, hop: string) {
  showError(pass(here.receive(asked, answered), hop));
}

// 「[Opus 5.5] What is thrown outside a named step is still the page's failure, never dropped.」
window.addEventListener('error', (event) => { failed('the page', event.error ?? event.message); });
window.addEventListener('unhandledrejection', (event) => { failed('the page', event.reason); });

// 「[Opus 5.5] One step of the page, named: what it threw is that step's failure.」
async function step<T>(doing: string, run: () => Promise<T> | T): Promise<T | undefined> {
  try {
    return await run();
  } catch (e) {
    failed(doing, e);
    return undefined;
  }
}

const said = (words: string, bad?: boolean) => {
  const p = document.getElementById('said')!;
  p.textContent = words;
  p.className = bad ? 'bad' : '';
};

function store(): Promise<IDBDatabase> {
  return new Promise((ok, no) => {
    const open = indexedDB.open('laye', 2);
    open.onupgradeneeded = () => {
      for (const name of ['keys', 'held']) {
        if (!open.result.objectStoreNames.contains(name)) open.result.createObjectStore(name);
      }
    };
    open.onsuccess = () => ok(open.result);
    open.onerror = () => no(open.error);
  });
}

async function read<T>(name: string, id: string): Promise<T | undefined> {
  const db = await store();
  return new Promise((ok, no) => {
    const get = db.transaction(name).objectStore(name).get(id);
    get.onsuccess = () => ok(get.result as T | undefined);
    get.onerror = () => no(get.error);
  });
}

async function write(name: string, id: string, value: unknown): Promise<void> {
  const db = await store();
  return new Promise((ok, no) => {
    const tx = db.transaction(name, 'readwrite');
    const done = value === undefined ? tx.objectStore(name).delete(id) : tx.objectStore(name).put(value, id);
    done.onsuccess = () => ok();
    done.onerror = () => no(done.error);
  });
}

async function key(): Promise<CryptoKeyPair> {
  const held = await read<CryptoKeyPair>('keys', 'me');
  if (held) return held;
  const made = (await crypto.subtle.generateKey({ name: 'Ed25519' }, false, ['sign', 'verify'])) as CryptoKeyPair;
  await write('keys', 'me', made);
  return made;
}

const hex = (bytes: Uint8Array) => [...bytes].map((b) => b.toString(16).padStart(2, '0')).join('');

const ALPHABET = '123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz';
function base58(bytes: Uint8Array) {
  let n = 0n;
  for (const b of bytes) n = n * 256n + BigInt(b);
  let out = '';
  while (n > 0n) { out = ALPHABET[Number(n % 58n)] + out; n /= 58n; }
  for (const b of bytes) { if (b !== 0) break; out = '1' + out; }
  return out;
}

const b64url = (bytes: Uint8Array) =>
  btoa(String.fromCharCode(...bytes)).replaceAll('+', '-').replaceAll('/', '_').replace(/=+$/, '');

async function me() {
  const pair = await key();
  const raw = new Uint8Array(await crypto.subtle.exportKey('raw', pair.publicKey));
  return { pair, hex: hex(raw), did: 'did:key:z' + base58(new Uint8Array([0xed, 0x01, ...raw])) };
}

// The account this key is bound to, as the ceremony signed it.
type Held = { binding: { claim?: { canonical_id?: string } }; name?: string; picture?: string };
const proven = () => read<Held>('held', 'binding');

async function prove(provider: string, host: string) {
  const self = await me();
  const asked = new URLSearchParams({ provider, peer_pubkey_hex: self.hex, door: DOOR });
  if (host) asked.set('host', host);
  const url = CEREMONY + '/auth/binding/go?' + asked;
  said('');
  let back: string;
  try {
    back = (await tauri!.core.invoke('plugin:sheet|run', { url, scheme: 'laye' })).url;
  } catch (e) {
    if (String(e) === 'cancelled') return;
    // Off iOS there is no sheet: the browser runs the ceremony, and laye://
    // brings the ticket back.
    await tauri!.opener.openUrl(url);
    return;
  }
  await cameBack(back);
}

// "So laye has its own island?"
// "I havent seen it yet."
// The island asks laye in the session this page holds, under the key the app
// names (apple.json island.session; ios-common island/app/WaitsNode.swift).
// laye gives one for this key and the account it is bound to, as it lets them
// log in; it lasts an hour, so it is asked for again while the page stands.
const SESSION = 'session';
const SESSION_AGAIN = 30 * 60 * 1000;

// "invitation link with max x who can claim"
// 「[Opus 5.6] The code of the invitation link the person gave the app, kept until laye let them in by it.」
const INVITE = 'laye.invite';
const carried = () => localStorage.getItem(INVITE) ?? undefined;

// 「[Opus 5.6] Whether laye gave this key a session since the app opened.」
let inside = false;

async function hold() {
  const held = await proven();
  inside = false;
  if (!held) {
    try { localStorage.removeItem(SESSION); } catch { /* kept nowhere */ }
    return;
  }
  const self = await me();
  const { challenge } = (await (await ask(LAYE + '/laye/challenge')).json()) as { challenge: string };
  const signature = new Uint8Array(await crypto.subtle.sign('Ed25519', self.pair.privateKey, new TextEncoder().encode(challenge)));
  const answer = await ask(LAYE + '/laye/session', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ did: self.did, signature: b64url(signature), challenge, bindings: [held.binding], invite: carried() }),
  });
  // What laye says is read as it came: a laye without /laye/session answers in
  // plain text, and parsing that as JSON says only that it is not JSON.
  const text = await answer.text();
  if (!answer.ok) {
    refused('laye /laye/session', text, 'the app asked laye for a session and was answered ' + answer.status);
    // "a user is allowed to log out a session from there"
    // 「[Opus 5.6] Not let in, or logged out from somewhere else: the app stands where whoever is not signed in does. Anything else that」
    // 「[Opus 5.6] laye did wrong leaves the account held, and what stood standing.」
    if (answer.status === 403) { await forgotten(); await drawn(); } else if (screen?.of === 'door') await shows(null);
    return;
  }
  const { session, level } = JSON.parse(text) as { session: string; level: string };
  localStorage.setItem(SESSION, session);
  localStorage.removeItem(INVITE);
  inside = true;
  drawInvitation();
  await stands(held, level === 'ROOT');
}

// 「[Opus 5.6] An invitation link is laye's page with its code: https://laye.ground.institute/?invite=<code>.」
function codeOf(link: string): string | null {
  try { return new URL(link.trim()).searchParams.get('invite'); } catch { return null; }
}

// 「[Opus 5.6] The link, pasted, or handed over as laye-app://invite?invite=<code>.」
async function invitedBy(link: string) {
  const code = codeOf(link);
  if (!code) { said('that is no invitation link', true); return; }
  localStorage.setItem(INVITE, code);
  if (!(await proven())) { said('now sign in'); return; }
  said('');
  await hold();
}

function field(label: string, type: string): HTMLInputElement {
  const input = document.createElement('input');
  input.type = type;
  input.placeholder = label;
  input.setAttribute('aria-label', label);
  return input;
}

// 「[Opus 5.6] Where an invitation link goes, until laye lets the person in. A root's invitations are the root's screens'.」
function drawInvitation() {
  const place = document.getElementById('invitation')!;
  if (inside) { place.replaceChildren(); return; }
  const link = field('paste your invitation link', 'url');
  place.replaceChildren(link, press('take the invitation', false, async () => {
    await invitedBy(link.value);
  }));
}

// "for the Laye root console, I did check it out. And I think it gets a go."
// "So yeah, I think we need to like just go for this essentially."
// 「[Opus 5.6] The console stands once laye let somebody in: a root's with the invitations, anybody else's without. laye is asked in the」
// 「[Opus 5.6] session it just gave: it gives it as its page's cookie too, and the app's http keeps that and says it back (laye-front」
// 「[Opus 5.6] the_app_holds_a_laye_session.rs); the you page's asks carry it themselves.」
let screen: { of: 'door' | 'person'; stands: Stands } | null = null;
// 「[Opus 5.6] One change of screen at a time.」
let changing: Promise<unknown> = Promise.resolve();
const change = <T>(to: () => Promise<T>): Promise<T> => {
  const done = changing.then(to, to);
  changing = done.catch(() => {});
  return done;
};

/** 「[Opus 5.6] What stands gives way to what stands next, or to the page under it.」 */
async function shows(next: typeof screen) {
  await screen?.stands.gone();
  screen = next;
  document.documentElement.classList.toggle('is-standing', Boolean(next));
}

/** 「[Opus 5.6] What laye answered, or undefined where it refused, which is shown.」 */
async function asks(what: string, path: string, how: { method: string; headers?: Record<string, string>; body?: string } = { method: 'GET' }): Promise<string | undefined> {
  const answer = await ask(LAYE + path, how);
  const text = await answer.text();
  if (answer.ok) return text;
  refused('laye ' + path, text, `the app asked laye ${what} and was answered ${answer.status}`);
  return undefined;
}

/** 「[Opus 5.6] The same, in the session this page holds.」 */
const mine = (what: string, path: string, method: 'GET' | 'POST' = 'GET', body?: object) => asks(what, path, {
  method,
  headers: { Authorization: 'Bearer ' + (localStorage.getItem(SESSION) ?? ''), ...(body ? { 'Content-Type': 'application/json' } : {}) },
  ...(body ? { body: JSON.stringify(body) } : {}),
});

const stands = (held: Held, root: boolean) => change(async () => {
  if (screen?.of === 'person') return;
  const person = await personStands({
    failed,
    async you() {
      const text = await mine('who it has you as', '/laye/you');
      if (text === undefined) return undefined;
      const you = JSON.parse(text) as You;
      return { ...you, name: you.name || held.name || '', picture: you.picture || held.picture || '' };
    },
    ends: async (key) => (await mine('to log out a session', '/laye/you/out', 'POST', { key })) !== undefined,
    async deletes() {
      if (await mine('to delete the account', '/laye/you/delete', 'POST', {}) === undefined) return false;
      await forgotten();
      await write('keys', 'me', undefined);
      return true;
    },
    logOut: () => { void step('logging out', logOut); },
    goes: (url) => { void step('opening ' + url, () => tauri!.opener.openUrl(url)); },
    ...(root ? {
      roots: {
        async all() {
          const text = await asks('for its invitations', '/laye/invitations');
          return text === undefined ? undefined : (JSON.parse(text) as { invitations: Invitation[] }).invitations;
        },
        async make() {
          const text = await asks('for an invitation', '/laye/invitations', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ seats: 1 }) });
          return text === undefined ? undefined : JSON.parse(text) as Invitation;
        },
      },
    } : {}),
  });
  if (!person) return;
  await shows({ of: 'person', stands: person });
});

/** 「[Opus 5.6] What this app holds of who was signed in, gone from it.」 */
async function forgotten() {
  await write('held', 'binding', undefined);
  try { localStorage.removeItem(SESSION); } catch { /* kept nowhere */ }
}

// "You would think that there has to be a button on the you page that lets you log out."
// 「[Opus 5.6] laye logs this key out, and the app forgets the account whether or not laye answered: what laye did not do is shown.」
async function logOut() {
  await step('logging out at laye', async () => mine('to log this session out', '/laye/you/out', 'POST', { key: (await me()).did }));
  await forgotten();
  await drawn();
}

// 「[Opus 5.6] What was said over the console goes at the next touch.」
document.addEventListener('pointerdown', () => { if (screen) said(''); });

async function cameBack(url: string) {
  const ticket = new URL(url).searchParams.get('ceremony');
  if (!ticket) return;
  said('...');
  const answer = await ask(CEREMONY + '/auth/binding/result?ceremony=' + encodeURIComponent(ticket));
  if (!answer.ok) {
    said('');
    refused('the ceremony /auth/binding/result', await answer.text(), 'the app asked whether the account was proven and was answered ' + answer.status);
    return;
  }
  const { binding, name, picture } = (await answer.json()) as Held;
  await write('held', 'binding', { binding, name, picture });
  said('');
  await drawn();
  await hold();
}

// A node's journey, handed over by its login page: laye's challenge answered
// with this key and the account it holds, and the browser sent where laye says.
async function signIn(journey: string) {
  const self = await me();
  const held = await proven();
  said('...');
  const { challenge } = (await (await ask(LAYE + '/laye/challenge')).json()) as { challenge: string };
  const signature = new Uint8Array(await crypto.subtle.sign('Ed25519', self.pair.privateKey, new TextEncoder().encode(challenge)));
  const answer = await ask(LAYE + '/laye/login', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({
      did: self.did,
      signature: b64url(signature),
      challenge,
      bindings: held ? [held.binding] : [],
      authorize: journey,
      invite: carried(),
    }),
  });
  const text = await answer.text();
  if (!answer.ok) { said(''); refused('laye /laye/login', text, 'the app signed in at laye and was answered ' + answer.status); return; }
  const body = JSON.parse(text) as { redirect: string };
  said('');
  await tauri!.opener.openUrl(body.redirect);
}

async function arrived(url: string) {
  const at = new URL(url);
  if (at.host === 'door') return cameBack(url);
  if (at.host === 'sign') return signIn(at.search.replace(/^\?/, ''));
  if (at.host === 'invite') return invitedBy(url);
  if (at.host === 'error') return opened(at.searchParams.get('e') ?? '');
  if (at.host === 'asked') return answering(at.pathname.replace(/^\//, ''));
}

// "it arrives to me on my phone / via laye / as a live activity / and i answer from my phone"
// "i see the island as a way to open the App and decide in the App via its own element"
// 「[Opus 5.5] A tap on the island opens laye://asked/<did>/<id> (laye island.rs, asked_link): the question laye」
// 「[Opus 5.5] answers there, drawn by the App itself from its A2UI (asked.ts), in the session this page holds.」
// 「[Opus 5.5] Send and deny are A2UI's action, to laye as the island's presses go (/api/phones/action).」
const ASKED = '/api/laye/asked/';
const ACTION = '/api/phones/action';

async function answering(rest: string) {
  const session = localStorage.getItem(SESSION);
  if (!session) { failed('opening the question ' + rest, new Error('this page holds no laye session: sign in first')); return; }
  const by = { Authorization: 'Bearer ' + session };
  const got = await ask(LAYE + ASKED + rest, { headers: by });
  const text = await got.text();
  const place = document.getElementById('asked')!;
  if (got.status === 410) { place.replaceChildren(); said(JSON.parse(text).gone); return; }
  if (!got.ok) { refused('laye ' + ASKED + rest, text, 'the app asked laye for the question and was answered ' + got.status); return; }
  const surface = drawAsked((JSON.parse(text) as { a2ui: Json[] }).a2ui, async (action) => {
    await step('sending what was pressed on the question ' + rest, async () => {
      const sent = await ask(LAYE + ACTION, {
        method: 'POST',
        headers: { ...by, 'Content-Type': 'application/json' },
        body: JSON.stringify({ version: '1.0', action }),
      });
      const back = await sent.text();
      if (!sent.ok) { refused('laye ' + ACTION, back, 'the app sent what was pressed on the question and was answered ' + sent.status); return; }
      place.replaceChildren();
      said(action.context.option === 'deny' ? 'denied' : 'answered');
    });
  });
  said('');
  place.replaceChildren(surface);
}

// "and pressing it sould open up the bigger one on the laye app. the bigger expanded full callchain error , ready for me to take a screenshot of"
// "observability doesnt start at sentry, or OTEL, it starts at the user experience"
// 「[Opus 5.5] A press the island did not do, opened whole: laye://error?e=<the Error, base64url>, as the」
// 「[Opus 5.5] island keeps it (ios-common island/widget/IslandWidget.swift, errorURL). It is received as every」
// 「[Opus 5.5] layer receives one (sacred-error's from, receive), passed with the app's one line, and drawn by」
// 「[Opus 5.5] sacred-error's own render. What is no Error is the app's finding, with what came kept as its raw.」
function opened(said: string) {
  let answered = said;
  const base64 = said.replaceAll('-', '+').replaceAll('_', '/');
  try {
    const bytes = Uint8Array.from(atob(base64 + '='.repeat((4 - (base64.length % 4)) % 4)), (c) => c.charCodeAt(0));
    answered = new TextDecoder().decode(bytes);
  } catch (e) {
    // 「[Opus 5.5] Not base64: what came is received as it is, and is the app's finding with it as raw.」
    answered = said + ' (not base64url: ' + String(e) + ')';
  }
  showError(pass(here.receive('the island', answered), 'the app opened it from the island'));
}

function press(words: string, quiet: boolean, then: () => Promise<void>) {
  const button = document.createElement('button');
  button.type = 'button';
  button.textContent = words;
  if (quiet) button.className = 'quiet';
  button.addEventListener('click', () => step(words, then));
  return button;
}

// 「[Fable 5.2] One drawing at a time.」
let drawing: Promise<void> = Promise.resolve();
const drawn = () => (drawing = drawing.then(draw, draw));

type Provider = { id: string; kind: string; label: string; host_prompt?: string; host_placeholder?: string };

async function draw(): Promise<void> {
  const held = await proven();
  const presses = document.getElementById('presses')!;
  const you = document.getElementById('you')!;
  you.hidden = !held;
  if (held) {
    const claim = held.binding?.claim ?? {};
    document.getElementById('name')!.textContent = held.name || claim.canonical_id || '';
    document.getElementById('account')!.textContent = held.name ? claim.canonical_id ?? '' : (await me()).did;
    // 「[Opus 5.6] What stands where laye did not let the account in: who it is, and the way to another.」
    presses.replaceChildren(press('forget this account', true, async () => { await logOut(); drawInvitation(); }));
    return;
  }
  const ways: Way[] = [];
  const { providers } = (await (await ask(CEREMONY + '/auth/binding/providers?door=' + encodeURIComponent(DOOR))).json()) as { providers: Provider[] };
  for (const p of providers.filter((p) => p.kind === 'redirect')) {
    ways.push({
      id: p.id,
      label: p.label,
      does: () => {
        void step('Sign in with ' + p.label, async () => {
          let host = '';
          if (p.host_prompt) {
            host = prompt(p.host_prompt, p.host_placeholder) ?? '';
            if (!host) return;
          }
          await prove(p.id, host);
        });
      },
    });
  }
  presses.replaceChildren();
  await change(async () => {
    if (screen?.of !== 'door') await shows({ of: 'door', stands: doorStands(ways, failed) });
  });
}

// 「[Opus 5.5] Each step named, so what fails as the app opens says which step it was.」
async function begin() {
  if (!('subtle' in crypto)) { failed('making the key this app is', new Error('this web view has no crypto.subtle')); return; }
  const opening = document.documentElement.classList;
  if (await step('reading the account this app holds', proven)) opening.add('is-opening');
  await step('drawing the page', drawn);
  step('holding a laye session', async () => {
    await hold();
    if (!inside) drawInvitation();
  }).finally(() => opening.remove('is-opening'));
  setInterval(() => step('holding a laye session again', hold), SESSION_AGAIN);
  const deepLink = tauri?.deepLink;
  if (!deepLink) return;
  const urls = await step('reading the link the app was opened by (deep-link getCurrent)', () => deepLink.getCurrent());
  for (const url of urls ?? []) await step('opening ' + url, () => arrived(url));
  await step('listening for links (deep-link onOpenUrl)', () =>
    deepLink.onOpenUrl((more) => more.forEach((url) => step('opening ' + url, () => arrived(url)))));
}

step('starting the page', begin);
