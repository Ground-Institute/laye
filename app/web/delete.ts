// "Tap on that button once and it and nothing happens immediately, well, everything everything’s red for a split moment"
// "Forget about the red part of the transition" "the red warn blimp was nice though"
//
// 「[Opus 5.6] Deleting the account: held, the page itself goes over into white and asks; the answer is underlined, and a swipe up confirms it.」
// 「[Opus 5.6] As agreed on the artifact (https://claude.ai/artifact/XUczEkA8N7Nyiwzh2ziykV).」

import { wayOut } from '@teranos/elements';
import { LOCKED } from './locked';
import { calm, EASE, el, fades, ms } from './made';

export type Deleting = {
  /** 「[Opus 5.6] What stands on the screen when it begins, from the back: the dark, and the screen over it.」 */
  looks: HTMLElement[];
  /** 「[Opus 5.6] Asks laye. Whether the account is gone; what laye said instead is shown already.」 */
  deletes(): Promise<boolean>;
  /** 「[Opus 5.6] The question stands over the whole screen: what is under it is what it goes back to.」 */
  stands(): void;
  failed(doing: string, error: unknown): void;
};

const HOLDS = [' ', 'Enter'];
const LETS_GO = ['pointerup', 'pointercancel', 'keyup', 'blur'] as const;

function blip() {
  const red = el('div', 'red');
  document.body.append(red);
  void red.animate([{ opacity: LOCKED['red-lit'] }, { opacity: 0 }], { duration: 1000 * LOCKED['red-takes'], easing: 'ease-out', fill: 'forwards' }).finished.then(() => { red.remove(); });
}

let holding = false;
/** "if you keep your finger on it" 「[Opus 5.6] Held long enough, the page itself, as it stands, goes over into the white one.」 */
export function deletes(row: HTMLElement, deleting: Deleting): void {
  const down = (ev: PointerEvent | KeyboardEvent) => {
    if (ev instanceof KeyboardEvent ? ev.repeat || !HOLDS.includes(ev.key) : !ev.isPrimary || ev.button) return;
    if (holding || document.querySelector('.sure')) return;
    ev.preventDefault();
    let held = true;
    holding = true;
    blip();
    const waits = setTimeout(() => {
      sure(deleting, () => held).catch((e) => { deleting.failed('asking whether to delete the account', e); }).finally(off);
    }, 1000 * LOCKED['hold-takes']);
    const up = (e: Event) => {
      if (e instanceof KeyboardEvent && !HOLDS.includes(e.key)) return;
      held = false;
      off();
    };
    function off() {
      holding = false;
      clearTimeout(waits);
      for (const kind of LETS_GO) window.removeEventListener(kind, up, true);
    }
    for (const kind of LETS_GO) window.addEventListener(kind, up, true);
  };
  row.addEventListener('pointerdown', down);
  row.addEventListener('keydown', down);
  row.addEventListener('contextmenu', (ev) => { ev.preventDefault(); });
  // 「[Opus 5.6] The finger that holds this is not one that swipes out of the page.」
  row.addEventListener('touchstart', (ev) => { ev.stopPropagation(); }, { passive: true });
}

// "true transitional glitch"
/** 「[Opus 5.6] A picture of what stands on the screen, drawn from where it stands: its fills, its edges and its text.」 */
function pictured(parts: readonly HTMLElement[]): HTMLCanvasElement {
  const many = Math.min(3, devicePixelRatio || 1), canvas = el('canvas'), on = canvas.getContext('2d')!;
  canvas.width = Math.round(innerWidth * many);
  canvas.height = Math.round(innerHeight * many);
  on.scale(many, many);
  on.fillStyle = getComputedStyle(document.body).backgroundColor;
  on.fillRect(0, 0, innerWidth, innerHeight);
  const text = (node: Text, look: CSSStyleDeclaration, lit: number) => {
    const range = document.createRange(), lines: { says: string; left: number; top: number }[] = [];
    for (let i = 0; i < node.data.length; i++) {
      range.setStart(node, i);
      range.setEnd(node, i + 1);
      const box = range.getClientRects()[0];
      if (!box?.width) continue;
      const last = lines.at(-1);
      if (last && Math.abs(last.top - box.top) < 2) last.says += node.data[i]; else lines.push({ says: node.data[i]!, left: box.left, top: box.top });
    }
    on.globalAlpha = lit;
    on.fillStyle = look.color;
    on.font = `${look.fontWeight} ${look.fontSize} ${look.fontFamily}`;
    on.textBaseline = 'alphabetic';
    for (const { says, left, top } of lines) on.fillText(says, left, top + on.measureText(says).fontBoundingBoxAscent);
  };
  const shape = (box: DOMRect, look: CSSStyleDeclaration) => { on.beginPath(); on.roundRect(box.left, box.top, box.width, box.height, parseFloat(look.borderTopLeftRadius) || 0); };
  const draws = (one: Element, from: number) => {
    const look = getComputedStyle(one);
    if (look.display === 'none' || look.visibility === 'hidden' || one.tagName === 'STYLE') return;
    const lit = from * Number(look.opacity), box = one.getBoundingClientRect();
    if (box.right > 0 && box.left < innerWidth && box.width && box.height) {
      on.globalAlpha = lit;
      if (one instanceof HTMLCanvasElement) on.drawImage(one, box.left, box.top, box.width, box.height);
      const top = parseFloat(look.borderTopWidth), all = parseFloat(look.borderLeftWidth) && top;
      shape(box, look);
      on.fillStyle = look.backgroundColor;
      on.fill();
      if (all) { on.lineWidth = top; on.strokeStyle = look.borderTopColor; on.stroke(); } else if (top) { on.fillStyle = look.borderTopColor; on.fillRect(box.left, box.top, box.width, top); }
    }
    // "some other piece of text comes through" 「[Opus 5.6] What is folded away, or scrolled out of its box, is not on the screen and not in the picture.」
    const cuts = look.overflowX !== 'visible' || look.overflowY !== 'visible';
    if (cuts) {
      if (!box.width || !box.height) return;
      on.save();
      shape(box, look);
      on.clip();
    }
    for (const node of (one.shadowRoot ?? one).childNodes) if (node instanceof Text) text(node, look, lit); else if (node instanceof Element) draws(node, lit);
    if (cuts) on.restore();
  };
  for (const one of parts) draws(one, 1);
  return canvas;
}

// "make the glitch transition a lot more calm and easier on the eyes"
// 「[Opus 5.6] Strips of the page slide a little aside and settle, and each goes over into the white one softly, in its own time. Nothing jumps from」
// 「[Opus 5.6] one moment to the next, and nothing gets brighter than the two pictures are. At 0 it is the page as it stands, at 1 the white one.」
const TEARS = `precision highp float;
uniform sampler2D a, b; uniform vec2 size; uniform float many, p, force, seed;
float h(vec2 v) { return fract(sin(dot(v, vec2(12.9898, 78.233)) + seed) * 43758.5453); }
void main() {
  vec2 px = vec2(gl_FragCoord.x, size.y * many - gl_FragCoord.y) / many;
  float s = sin(3.14159265 * p); s *= s;
  float g = floor(px.y / 72.), k = h(vec2(g, 1.)), tall = k < .3 ? 9. : k < .65 ? 24. : 72.;
  float row = g * 16. + floor(mod(px.y, 72.) / tall);
  float broad = size.x * mix(.35, 1.4, h(vec2(row, 31.)));
  vec2 cell = vec2(floor((px.x + h(vec2(row, 33.)) * broad) / broad), row);
  float far = h(vec2(row, 7.)) * 2. - 1.;
  float moves = far * abs(far) * size.x * .5 + sin(6.2831853 * (h(vec2(row, 5.)) + p)) * 14.;
  vec2 q = px + vec2(moves * s * force, 0.);
  float soft = mix(.5, .14, force), lag = .03 * force;
  float n = .4 * h(vec2(g, 21.)) + .3 * h(vec2(row, 22.)) + .3 * h(cell + 9.);
  vec3 from = lag + (1. - soft - 2. * lag) * n + vec3(lag, 0., -lag);
  vec3 over = smoothstep(from, from + soft, vec3(p));
  float apart = 9. * s * force * far;
  vec2 l = clamp((q + vec2(apart, 0.)) / size, 0., 1.), m = clamp(q / size, 0., 1.), o = clamp((q - vec2(apart, 0.)) / size, 0., 1.);
  vec3 was = vec3(texture2D(a, l).r, texture2D(a, m).g, texture2D(a, o).b);
  vec3 is = vec3(texture2D(b, l).r, texture2D(b, m).g, texture2D(b, o).b);
  gl_FragColor = vec4(mix(was, is, over), 1.);
}`;

// "couldn’t uncommit when glitch started"
/** 「[Opus 5.6] Let go before it is white, and it goes back the way it came. Whether it got there.」 */
async function glitch(canvas: HTMLCanvasElement, page: HTMLElement, from: readonly HTMLElement[], to: readonly HTMLElement[], held: () => boolean): Promise<boolean> {
  const gl = canvas.getContext('webgl', { alpha: false, antialias: false });
  if (!gl) throw new Error('this web view gives no webgl for the glitch');
  await new Promise(requestAnimationFrame);
  const pictures = [pictured(from), pictured(to)] as const;
  canvas.width = pictures[0].width;
  canvas.height = pictures[0].height;
  gl.viewport(0, 0, canvas.width, canvas.height);
  const program = gl.createProgram()!;
  for (const [kind, says] of [[gl.VERTEX_SHADER, 'attribute vec2 at; void main() { gl_Position = vec4(at, 0., 1.); }'], [gl.FRAGMENT_SHADER, TEARS]] as const) {
    const one = gl.createShader(kind)!;
    gl.shaderSource(one, says);
    gl.compileShader(one);
    if (!gl.getShaderParameter(one, gl.COMPILE_STATUS)) throw new Error(`the glitch: ${gl.getShaderInfoLog(one)}`);
    gl.attachShader(program, one);
  }
  gl.linkProgram(program);
  gl.useProgram(program);
  gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
  const at = gl.getAttribLocation(program, 'at');
  gl.enableVertexAttribArray(at);
  gl.vertexAttribPointer(at, 2, gl.FLOAT, false, 0, 0);
  const is = (name: string) => gl.getUniformLocation(program, name);
  pictures.forEach((picture, i) => {
    gl.activeTexture(gl.TEXTURE0 + i);
    gl.bindTexture(gl.TEXTURE_2D, gl.createTexture());
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, picture);
    for (const [name, value] of [[gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE], [gl.TEXTURE_MIN_FILTER, gl.LINEAR], [gl.TEXTURE_MAG_FILTER, gl.LINEAR]] as const) gl.texParameteri(gl.TEXTURE_2D, name, value);
    gl.uniform1i(is(i ? 'b' : 'a'), i);
  });
  gl.uniform2f(is('size'), innerWidth, innerHeight);
  gl.uniform1f(is('many'), canvas.width / innerWidth);
  gl.uniform1f(is('seed'), Math.random() * 6);
  gl.uniform1f(is('force'), LOCKED['glitch-much']);
  const p = is('p');
  const there = await new Promise<boolean>((done) => {
    let last = 0, part = 0;
    const turn = (time: number) => {
      last ||= time;
      const moved = time - last;
      part = Math.max(0, Math.min(1, part + (held() ? moved / (1000 * LOCKED['glitch-takes']) : -moved / (1000 * LOCKED['back-takes']))));
      last = time;
      gl.uniform1f(p, part);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
      page.style.opacity = '1';
      if (part >= 1) done(true); else if (part <= 0 && !held()) done(false); else requestAnimationFrame(turn);
    };
    requestAnimationFrame(turn);
  });
  if (there) gl.getExtension('WEBGL_lose_context')?.loseContext();
  return there;
}

const SLOP = 6;   // 「[Opus 5.6] elements' own (way-out.ts).」
const nothing = { follow() {}, out() {}, stay() {} };

async function sure(deleting: Deleting, held: () => boolean): Promise<void> {
  const page = el('div', 'sure'), white = el('div', 'white'), torn = el('canvas'), asks = el('div', 'asks'), two = el('div', 'two');
  const yes = el('button', '', 'YES'), no = el('button', '', 'NO'), under = el('span', 'under'), then = el('div', 'then');
  for (const one of [yes, no]) { one.type = 'button'; one.setAttribute('aria-pressed', 'false'); }
  const asked = 'Are you sure you want to delete your account?';
  for (const [name, is] of [['role', 'alertdialog'], ['aria-modal', 'true'], ['aria-label', asked]] as const) page.setAttribute(name, is);
  page.tabIndex = -1;
  then.setAttribute('role', 'status');
  two.append(yes, el('span', '', '/'), no, under, then);
  asks.append(el('p', '', asked), two);
  page.append(white, asks, torn);
  page.style.opacity = '0';
  document.body.append(page);
  page.addEventListener('contextmenu', (ev) => { ev.preventDefault(); });
  const still = wayOut(nothing);   // 「[Opus 5.6] Nothing under this page is swiped while it stands.」
  if (!calm()) try {
    if (!await glitch(torn, page, deleting.looks, [white, asks], held)) {
      await fades(page, 1, 0, 200);
      still();
      page.remove();
      return;
    }
  } catch (e) { deleting.failed('the glitch', e); }
  page.style.opacity = '';
  torn.remove();
  page.focus({ preventScroll: true });
  deleting.stands();

  // "You do have to press yes." "The choice is marked by an underline" "That line visually moves under the yes or no, you can change your mind here"
  let choice: HTMLElement | null = null, ready = false, waits: ReturnType<typeof setTimeout> | undefined, gone = false;
  const lines = (moves: boolean) => {
    if (!choice) return;
    const range = document.createRange();
    range.selectNodeContents(choice);
    const word = range.getBoundingClientRect(), left = word.left - two.getBoundingClientRect().left, to = `translateX(${left}px) scaleX(${word.width})`;
    const was = under.style.transform || `translateX(${left + word.width / 2}px) scaleX(0)`;
    under.style.opacity = '1';
    under.style.transform = to;
    if (moves && !calm()) under.animate([{ transform: was }, { transform: to }], { duration: ms, easing: EASE });
  };
  const chosen = (one: HTMLElement) => {
    if (gone || choice === one) return;
    choice = one;
    for (const is of [yes, no]) is.setAttribute('aria-pressed', String(is === one));
    lines(true);
    clearTimeout(waits);
    ready = false;
    then.classList.remove('says');
    // "One helpful sentence shows when the line has been there"
    if (one === yes) waits = setTimeout(() => {
      ready = true;
      then.replaceChildren('Swipe up to confirm account deletion.', el('br'), 'This action cannot be reversed.');
      then.classList.add('says');
    }, 1000 * LOCKED['says-after']);
  };
  yes.addEventListener('click', () => { chosen(yes); });
  no.addEventListener('click', () => { chosen(no); });
  new ResizeObserver(() => { lines(false); }).observe(two);

  // "keep the “going back “ behaviour" "you can always go back"
  let across = 0;
  const slides = (one: HTMLElement, axis: 'X' | 'Y', from: number, to: number, takes: number) => {
    one.style.transform = to ? `translate${axis}(${to}px)` : '';
    return one.animate([{ transform: `translate${axis}(${from}px)` }, { transform: `translate${axis}(${to}px)` }], { duration: calm() ? 0 : takes, easing: EASE }).finished;
  };
  const back = async () => {
    if (gone) return;
    gone = true;
    clearTimeout(waits);
    off();
    await slides(page, 'X', across, innerWidth, ms);
    still();
    page.remove();
  };
  const off = wayOut({
    element: page,
    follow: (px) => { across = px; page.style.transform = `translateX(${px}px)`; },
    stay: () => { const from = across; across = 0; void slides(page, 'X', from, 0, ms); },
    out: () => { void back(); },
  });

  // "Swipe up to confirm account deletion."
  let down: { x: number; y: number; on: boolean } | null = null, up = 0;
  const confirmed = async () => {
    if (gone || !ready) return;
    gone = true;
    off();
    await slides(asks, 'Y', -up, -innerHeight, 320);
    asks.style.visibility = 'hidden';
    // 「[Opus 5.6] It says deleted once laye deleted it, and goes back where laye did not.」
    if (await deleting.deletes()) return deleted(page, white);
    await fades(page, 1, 0, 1000 * LOCKED['back-takes']);
    still();
    page.remove();
  };
  const confirms = () => { confirmed().catch((e) => { deleting.failed('deleting the account', e); still(); page.remove(); }); };
  page.addEventListener('pointerdown', (ev) => { if (!gone && ready && ev.isPrimary) down = { x: ev.clientX, y: ev.clientY, on: false }; });
  page.addEventListener('pointermove', (ev) => {
    if (!down || gone) return;
    const high = down.y - ev.clientY, wide = Math.abs(ev.clientX - down.x);
    if (!down.on) {
      if (Math.abs(high) < SLOP && wide < SLOP) return;
      if (high <= 0 || wide >= high) { down = null; return; }
      down.on = true;
      page.setPointerCapture(ev.pointerId);
    }
    up = Math.max(0, high);
    asks.style.transform = up ? `translateY(${-up}px)` : '';
  });
  const lets = (ev: PointerEvent) => {
    if (!down || gone) return;
    const was = down.on;
    down = null;
    if (!was) return;
    if (ev.type === 'pointerup' && ready && up >= innerHeight * LOCKED['up-far']) { confirms(); return; }
    const from = -up;
    up = 0;
    void slides(asks, 'Y', from, 0, ms);
  };
  page.addEventListener('pointerup', lets);
  page.addEventListener('pointercancel', lets);
  page.addEventListener('keydown', (ev) => { if (ev.key === 'Escape') void back(); else if (ev.key === 'ArrowUp') confirms(); });
}

// "everything fades to pitch black, you last piece of text you see, white on black"
async function deleted(page: HTMLElement, white: HTMLElement): Promise<void> {
  page.classList.add('gone');
  page.removeAttribute('aria-label');
  await fades(white, 1, 0, 1000 * LOCKED['dark-takes']);
  const last = el('div', 'asks'), said = el('p', '', 'Your account has successfully been deleted.');
  said.setAttribute('role', 'status');
  last.append(said);
  page.append(last);
  await fades(last, 0, 1, 1000 * LOCKED['dark-takes']);
}
