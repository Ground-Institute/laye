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

const LAYE = 'https://laye.ground.institute';
const CEREMONY = 'https://api.q.sbvh.nl';
// Where the ceremony returns to: a door the node names in am.toml.
const DOOR = 'laye://door';

const tauri = window.__TAURI__;
const ask = tauri?.http?.fetch ?? window.fetch.bind(window);

// "sure take it"
// "i want A2UI typed sacred error throught the call chain from where it starts to whre it ends in line gwith ground error philosphy and how its done everywhere eles"
// 「[Opus 5.5] What the page did not do is an Error of the page's own origin, made where it failed and drawn by」
// 「[Opus 5.5] sacred-error's render (app/sacred-error.sh builds both in), with what it was doing named and the」
// 「[Opus 5.5] stack it threw kept. What laye refuses is received whole, with the page's one line. Only if」
// 「[Opus 5.5] sacred-error itself cannot be loaded is a failure said as words, and that it could not be is said too.」
let sacred = null;
const sacredError = () => (sacred ??= Promise.all([import('./sacred-error/error.js'), import('./sacred-error/element.js')])
  .then(([error, element]) => { element.define(); return { ...error, here: error.from('laye app') }; }));
const stamp = () => import('./sacred-error/stamp.js').then((s) => s.default, () => 'laye, build not stamped');

// "and that screenshot should be all the proof i need in order to continue"
// 「[Opus 5.5] Every Error the page draws ends with which laye drew it.」
async function showError(error) {
  const { pass } = await sacredError();
  error = pass(error, 'drawn by ' + (await stamp()));
  let shown = document.querySelector('sacred-error.opened');
  if (!shown) {
    shown = document.createElement('sacred-error');
    shown.className = 'opened';
    document.body.append(shown);
  }
  shown.error = error;
}

// 「[Opus 5.5] Where what was thrown was thrown, as its stack's first frame says it.」
const thrownAt = (e) => String(e?.stack ?? '').split('\n').map((line) => line.trim()).find(Boolean);

async function failed(doing, e) {
  let made;
  try {
    const { here } = await sacredError();
    made = here.make({
      severity: 'error',
      context: { surface: 'laye app', region: doing },
      title: doing + ' failed',
      why: (e?.name ? e.name + ': ' : '') + String(e?.message ?? e),
      location: thrownAt(e),
      js_stack: e?.stack ? String(e.stack) : undefined,
    });
  } catch (loading) {
    said(doing + ' failed: ' + String(e) + ' (and sacred-error did not load: ' + String(loading) + ')', true);
    return;
  }
  await showError(made);
}

async function refused(asked, answered, hop) {
  try {
    const { here, pass } = await sacredError();
    await showError(pass(here.receive(asked, answered), hop));
  } catch (loading) {
    said(asked + ' answered: ' + answered + ' (and sacred-error did not load: ' + String(loading) + ')', true);
  }
}

// 「[Opus 5.5] What is thrown outside a named step is still the page's failure, never dropped.」
window.addEventListener('error', (event) => { failed('the page', event.error ?? event.message); });
window.addEventListener('unhandledrejection', (event) => { failed('the page', event.reason); });

// 「[Opus 5.5] One step of the page, named: what it threw is that step's failure.」
async function step(doing, run) {
  try {
    return await run();
  } catch (e) {
    await failed(doing, e);
    return undefined;
  }
}

const said = (words, bad) => {
  const p = document.getElementById('said');
  p.textContent = words;
  p.className = bad ? 'bad' : '';
};

// The scene: drawn behind everything, told when laye knows you.
let scene = null;
import('./scene/laye_scene.js')
  .then(async (built) => { await built.default(); scene = built; drawn(); })
  .catch(() => { /* No scene built: the page stands on its own ground. */ });

function store() {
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

async function read(name, id) {
  const db = await store();
  return new Promise((ok, no) => {
    const get = db.transaction(name).objectStore(name).get(id);
    get.onsuccess = () => ok(get.result);
    get.onerror = () => no(get.error);
  });
}

async function write(name, id, value) {
  const db = await store();
  return new Promise((ok, no) => {
    const tx = db.transaction(name, 'readwrite');
    const done = value === undefined ? tx.objectStore(name).delete(id) : tx.objectStore(name).put(value, id);
    done.onsuccess = () => ok();
    done.onerror = () => no(done.error);
  });
}

async function key() {
  const held = await read('keys', 'me');
  if (held) return held;
  const made = await crypto.subtle.generateKey({ name: 'Ed25519' }, false, ['sign', 'verify']);
  await write('keys', 'me', made);
  return made;
}

const hex = (bytes) => [...bytes].map((b) => b.toString(16).padStart(2, '0')).join('');

const ALPHABET = '123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz';
function base58(bytes) {
  let n = 0n;
  for (const b of bytes) n = n * 256n + BigInt(b);
  let out = '';
  while (n > 0n) { out = ALPHABET[Number(n % 58n)] + out; n /= 58n; }
  for (const b of bytes) { if (b !== 0) break; out = '1' + out; }
  return out;
}

const b64url = (bytes) => btoa(String.fromCharCode(...bytes)).replaceAll('+', '-').replaceAll('/', '_').replace(/=+$/, '');

async function me() {
  const pair = await key();
  const raw = new Uint8Array(await crypto.subtle.exportKey('raw', pair.publicKey));
  return { pair, hex: hex(raw), did: 'did:key:z' + base58(new Uint8Array([0xed, 0x01, ...raw])) };
}

// The account this key is bound to, as the ceremony signed it.
const proven = () => read('held', 'binding');

async function prove(provider, host) {
  const self = await me();
  const asked = new URLSearchParams({ provider, peer_pubkey_hex: self.hex, door: DOOR });
  if (host) asked.set('host', host);
  const url = CEREMONY + '/auth/binding/go?' + asked;
  said('');
  let back;
  try {
    back = (await tauri.core.invoke('plugin:sheet|run', { url, scheme: 'laye' })).url;
  } catch (e) {
    if (String(e) === 'cancelled') return;
    // Off iOS there is no sheet: the browser runs the ceremony, and laye://
    // brings the ticket back.
    await tauri.opener.openUrl(url);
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

async function hold() {
  const held = await proven();
  if (!held) {
    try { localStorage.removeItem(SESSION); } catch { /* kept nowhere */ }
    return;
  }
  const self = await me();
  const { challenge } = await (await ask(LAYE + '/laye/challenge')).json();
  const signature = new Uint8Array(await crypto.subtle.sign('Ed25519', self.pair.privateKey, new TextEncoder().encode(challenge)));
  const answer = await ask(LAYE + '/laye/session', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ did: self.did, signature: b64url(signature), challenge, bindings: [held.binding] }),
  });
  // What laye says is read as it came: a laye without /laye/session answers in
  // plain text, and parsing that as JSON says only that it is not JSON.
  const text = await answer.text();
  if (!answer.ok) { await refused('laye /laye/session', text, 'the app asked laye for a session and was answered ' + answer.status); return; }
  localStorage.setItem(SESSION, JSON.parse(text).session);
}

async function cameBack(url) {
  const ticket = new URL(url).searchParams.get('ceremony');
  if (!ticket) return;
  said('...');
  const answer = await ask(CEREMONY + '/auth/binding/result?ceremony=' + encodeURIComponent(ticket));
  if (!answer.ok) { said(''); await refused('the ceremony /auth/binding/result', await answer.text(), 'the app asked whether the account was proven and was answered ' + answer.status); return; }
  const { binding, name, picture } = await answer.json();
  await write('held', 'binding', { binding, name, picture });
  said('');
  await drawn();
  await hold();
}

// A node's journey, handed over by its login page: laye's challenge answered
// with this key and the account it holds, and the browser sent where laye says.
async function signIn(journey) {
  const self = await me();
  const held = await proven();
  said('...');
  const { challenge } = await (await ask(LAYE + '/laye/challenge')).json();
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
    }),
  });
  const text = await answer.text();
  if (!answer.ok) { said(''); await refused('laye /laye/login', text, 'the app signed in at laye and was answered ' + answer.status); return; }
  const body = JSON.parse(text);
  said('');
  await tauri.opener.openUrl(body.redirect);
}

async function arrived(url) {
  const at = new URL(url);
  if (at.host === 'door') return cameBack(url);
  if (at.host === 'sign') return signIn(at.search.replace(/^\?/, ''));
  if (at.host === 'error') return opened(at.searchParams.get('e') ?? '');
  if (at.host === 'asked') return answering(at.pathname.replace(/^\//, ''));
}

// "it arrives to me on my phone / via laye / as a live activity / and i answer from my phone"
// "i see the island as a way to open the App and decide in the App via its own element"
// 「[Opus 5.5] A tap on the island opens laye://asked/<did>/<id> (laye island.rs, asked_link): the question laye」
// 「[Opus 5.5] answers there, drawn by @teranos/elements' surface (app/elements.sh), in the session this page holds.」
// 「[Opus 5.5] Send and deny are A2UI's action, to laye as the island's presses go (/api/phones/action).」
const ASKED = '/api/laye/asked/';
const ACTION = '/api/phones/action';

async function answering(rest) {
  const session = localStorage.getItem(SESSION);
  if (!session) { await failed('opening the question ' + rest, new Error('this page holds no laye session: sign in first')); return; }
  const by = { Authorization: 'Bearer ' + session };
  const got = await ask(LAYE + ASKED + rest, { headers: by });
  const text = await got.text();
  const place = document.getElementById('asked');
  if (got.status === 410) { place.replaceChildren(); said(JSON.parse(text).gone); return; }
  if (!got.ok) { await refused('laye ' + ASKED + rest, text, 'the app asked laye for the question and was answered ' + got.status); return; }
  const { surfaceFrom } = await import('./elements/surface.js');
  const surface = surfaceFrom({
    messages: JSON.parse(text).a2ui,
    onAction: async (action) => {
      const sent = await ask(LAYE + ACTION, {
        method: 'POST',
        headers: { ...by, 'Content-Type': 'application/json' },
        body: JSON.stringify({ version: '1.0', action }),
      });
      const back = await sent.text();
      if (!sent.ok) { await refused('laye ' + ACTION, back, 'the app sent what was pressed on the question and was answered ' + sent.status); return; }
      place.replaceChildren();
      said(action.context?.option === 'deny' ? 'denied' : 'answered');
    },
  });
  said('');
  place.replaceChildren(surface.element);
}

// "and pressing it sould open up the bigger one on the laye app. the bigger expanded full callchain error , ready for me to take a screenshot of"
// "observability doesnt start at sentry, or OTEL, it starts at the user experience"
// 「[Opus 5.5] A press the island did not do, opened whole: laye://error?e=<the Error, base64url>, as the」
// 「[Opus 5.5] island keeps it (ios-common island/widget/IslandWidget.swift, errorURL). It is received as every」
// 「[Opus 5.5] layer receives one (sacred-error's from, receive), passed with the app's one line, and drawn by」
// 「[Opus 5.5] sacred-error's own render. What is no Error is the app's finding, with what came kept as its raw.」
async function opened(said) {
  const { here, pass } = await sacredError();
  let answered = said;
  const base64 = said.replaceAll('-', '+').replaceAll('_', '/');
  try {
    const bytes = Uint8Array.from(atob(base64 + '='.repeat((4 - (base64.length % 4)) % 4)), (c) => c.charCodeAt(0));
    answered = new TextDecoder().decode(bytes);
  } catch (e) {
    // 「[Opus 5.5] Not base64: what came is received as it is, and is the app's finding with it as raw.」
    answered = said + ' (not base64url: ' + String(e) + ')';
  }
  const error = pass(here.receive('the island', answered), 'the app opened it from the island');
  await showError(error);
}

function press(words, quiet, then) {
  const button = document.createElement('button');
  button.type = 'button';
  button.textContent = words;
  if (quiet) button.className = 'quiet';
  button.addEventListener('click', () => step(words, then));
  return button;
}

// One drawing at a time: the scene arriving and the page starting both ask.
let drawing = Promise.resolve();
const drawn = () => (drawing = drawing.then(draw, draw));

async function draw() {
  const held = await proven();
  scene?.known(Boolean(held));
  const presses = document.getElementById('presses');
  const shown = [];
  const you = document.getElementById('you');
  you.hidden = !held;
  if (held) {
    const claim = held.binding?.claim ?? {};
    document.getElementById('name').textContent = held.name || claim.canonical_id || '';
    document.getElementById('account').textContent = held.name ? claim.canonical_id ?? '' : (await me()).did;
    shown.push(press('forget this account', true, async () => {
      await write('held', 'binding', undefined);
      await hold();
      await drawn();
    }));
    presses.replaceChildren(...shown);
    return;
  }
  const { providers } = await (await ask(CEREMONY + '/auth/binding/providers?door=' + encodeURIComponent(DOOR))).json();
  for (const p of providers.filter((p) => p.kind === 'redirect')) {
    shown.push(press('Sign in with ' + p.label, false, async () => {
      let host = '';
      if (p.host_prompt) {
        host = prompt(p.host_prompt, p.host_placeholder);
        if (!host) return;
      }
      await prove(p.id, host);
    }));
  }
  presses.replaceChildren(...shown);
}

// 「[Opus 5.5] Each step named, so what fails as the app opens says which step it was.」
async function begin() {
  if (!('subtle' in crypto)) { await failed('making the key this app is', new Error('this web view has no crypto.subtle')); return; }
  await step('drawing the page', drawn);
  step('holding a laye session', hold);
  setInterval(() => step('holding a laye session again', hold), SESSION_AGAIN);
  const deepLink = tauri?.deepLink;
  if (!deepLink) return;
  const urls = await step('reading the link the app was opened by (deep-link getCurrent)', () => deepLink.getCurrent());
  for (const url of urls ?? []) await step('opening ' + url, () => arrived(url));
  await step('listening for links (deep-link onOpenUrl)', () =>
    deepLink.onOpenUrl((more) => more.forEach((url) => step('opening ' + url, () => arrived(url)))));
}

step('starting the page', begin);
