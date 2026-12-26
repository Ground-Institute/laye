// "laye is more like a cybernetic ambient presence that is just always there"
//
// 「[Opus 5.6] The dark behind the root's screens: the mist, as laye.ground.institute's own pages have it (Ground-Institute/laye.ground.institute,」
// 「[Opus 5.6] invitation/laye.js), with the numbers locked for the root (locked.ts). Of what is there, the other scenes, tweak and what」
// 「[Opus 5.6] answers a round button are not here: the root's screens have none.」

import { LOCKED as look } from './locked';

type Step = { pace: number; glow: number; near: number; more: number; stir: number; free: number; halo: number };

/** 「[Opus 5.6] One of the coloured lights that hang in the fog: a column of dashes, or a single one.」 */
type Light = {
  x: number; y: number; z: number; shine: number; n: number; tint: number; phase: number; quick: number; slow: number;
  glows: boolean; px: number; py: number; beat: number; id: number; own: number; joins: number; there: number; stir: number; gust: number;
  free: number; halo: number; born: number | null; grown: number; flash: number; pulse: number; grow: number;
};

export type Mist = {
  /** 「[Opus 5.6] Somebody pressed what makes an invitation: the lines become more and nearer, for as long as ms.」 */
  pressed(ms: number): void;
};

/** 「[Opus 5.6] Draws the mist into `cv`, its light resting at `at`, and its lines held back around `words`. What fails is told.」 */
export function mistIn(cv: HTMLCanvasElement, at: () => { x: number; y: number }, words: () => HTMLElement[], failed: (error: Error) => void): Mist {
const g = cv.getContext('2d')!;
const PAD = 40;       // px strewn past each edge, so the shift never bares one
const TINT_RGB = [[150, 160, 255], [226, 232, 255], [110, 225, 225], [236, 128, 196], [96, 112, 255]];
const still = matchMedia('(prefers-reduced-motion: reduce)');
const smooth = (a: number, b: number, x: number) => { const t = Math.min(1, Math.max(0, (x - a) / (b - a))); return t * t * (3 - 2 * t); };
// 「[Opus 5.6] The same seed strews the same dark: nothing moves between two openings. (QNTX-Web ground-scene.)」
function seeded(seed: number) {
  let a = seed;
  return () => {
    a = (a + 0x6D2B79F5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}
let W = 0, H = 0, ratio = 1;
let drifted = 0;      // seconds the mist has drifted, at its own pace; it starts at 0 with every opening

// 「[Opus 5.6] The mist is at rest, or somebody has just pressed: each is a set of dials, and it eases from the ones it is at to the ones it」
// 「[Opus 5.6] is given.」
const REST: Step = { pace: 1, glow: 1, near: 0, more: 0, stir: 0, free: 0, halo: 0 };
const AFTER: Step = {
  pace: look.mistAfterPace, glow: look.mistAfterGlow, near: look.mistAfterNear, more: look.mistAfterMore, stir: look.mistAfterStir,
  free: look.mistAfterOwn, halo: look.mistAfterHalo,
};
// 「[Opus 5.6] The dials that are movement: a person who asked for less motion is given none of them.」
const MOVES = new Set(['pace', 'near', 'stir']);
let mood: 'rest' | 'after' = 'rest';
const feel: Step = { ...REST };
const from: Step = { ...REST };
let wentAt = 0, clock = 0;
// "a breeze of quick glitch flicker gently": it crosses the scene once, from where the scene says, and a place is in its new
// 「[Opus 5.6] state from when the breeze reaches it. Seconds since it reached a place: less than 0 before it has, long ago when there is none.」
const breeze = { on: false, since: 0, takes: 1, lasts: 0.2, flicker: 0, origin: 0 };
const LONG_AGO = 1e3;
const reached = (x: number, own: number) => {
  if (!breeze.on) return LONG_AGO;
  const far = Math.max(breeze.origin, W - breeze.origin) || 1;
  return breeze.since - breeze.takes * Math.min(1, 0.86 * Math.abs(x - breeze.origin) / far + 0.14 * own);
};
// 「[Opus 5.6] One roll of a die per thing per moment, the same whoever asks: what flickers does so in steps, not smoothly.」
const TICK = 45;      // ms one such moment lasts
const roll = (thing: number, moment: number) => {
  let h = (Math.imul(thing | 0, 374761393) + Math.imul(moment | 0, 668265263)) | 0;
  h = Math.imul(h ^ (h >>> 13), 1274126177);
  return ((h ^ (h >>> 16)) >>> 0) / 4294967296;
};
let midX = 0, midY = 0, reach = 1;
// 「[Opus 5.6] Where the words and the round thing are, and how far around them: the lines' own light is held back there.」
const calm = { x: 0, y: 0, rx: 1, ry: 1 };
const home = { x: 0, y: 0 }, aim = { x: 0, y: 0 }, light = { x: 0, y: 0 };

// 「[Opus 5.6] How much of the light falls at a place, and how much the corners keep of what rests there.」
let w2 = 1, far2 = 1;
const lit = (x: number, y: number) => { const dx = x - light.x, dy = y - light.y, d2 = dx * dx + dy * dy; return d2 > far2 ? 0 : Math.exp(-d2 / w2); };
const edgeAt = (x: number, y: number) => 1 - 0.8 * smooth(0.2, 0.9, Math.hypot(x - midX, y - midY) / reach);

// 「[Opus 5.6] The mist's fog is drawn by the graphics card: three sheets of it at three depths, each lit from above, by the light,」
// 「[Opus 5.6] and by the coloured lights that hang in it. It is drawn small, because fog is soft, and laid into the dark from there.」
const FOG_LESS = 2;   // screen px to one px of fog
const MORE_MOST = 6;  // how many times the coloured lines at rest can join them at a step
const GROWS = 0.25;   // seconds a line that joins takes to draw itself
const FOG_VERT = `
attribute vec2 aPos;
varying vec2 vUv;
void main() { vUv = aPos * 0.5 + 0.5; gl_Position = vec4(aPos, 0.0, 1.0); }`;
const fogFrag = (lights: number) => `
#ifdef GL_FRAGMENT_PRECISION_HIGH
precision highp float;
#else
precision mediump float;
#endif
#define LIGHTS ${lights}
uniform sampler2D uNoise;
uniform vec2 uSize, uLight, uShift, uHome;
uniform float uTime, uWide, uLift, uMuch, uLarge, uGlow, uPass, uNear;
uniform vec4 uSeg[LIGHTS];
uniform vec3 uHue[LIGHTS];
uniform int uCount;
varying vec2 vUv;

float lump(vec2 p) { vec2 i = floor(p), f = fract(p); f = f * f * (3.0 - 2.0 * f); return texture2D(uNoise, (i + f + 0.5) / 256.0).r; }
float lumps(vec2 p) { float s = 0.0, a = 0.5; for (int i = 0; i < 4; i++) { s += a * lump(p); p = p * 2.03 + vec2(17.1, 9.2); a *= 0.5; } return s / 0.9375; }
float coarse(vec2 p) { return (0.5 * lump(p) + 0.25 * lump(p * 2.03 + vec2(17.1, 9.2)) + 0.125 * lump(p * 4.12 + vec2(3.7, 41.0))) / 0.875; }
float thick(vec2 q) { return pow(smoothstep(0.42, 0.8, lumps(q)), 1.2); }

// One sheet of fog at depth z: what it sends to the eye, and how thick it is there.
vec4 sheet(vec2 xy, float z, float own) {
  float cell = uLarge * 420.0 * (0.65 + 0.9 * z);
  // As the person comes toward connecting the sheets come nearer the eye, the near one most.
  vec2 at = uHome + (xy - uHome) / (1.0 + uNear * (0.3 + 1.4 * z));
  vec2 p = (at - uShift * z) / cell + own * vec2(31.7, 12.9) + uTime * vec2(0.012, -0.004) * (0.5 + z);
  vec2 q = p + 0.55 * (vec2(coarse(p * 0.7 + vec2(0.0, uTime * 0.010)), coarse(p * 0.7 + vec2(5.2, -uTime * 0.008))) - 0.5);
  float d = thick(q);
  vec2 to = uLight - xy;
  float lit = uLift * exp(-dot(to, to) / (5.12 * uWide * uWide));
  // Thicker fog between here and a light leaves this place in its shade; thinner leaves it lit.
  float above = clamp(1.0 - 2.2 * (thick(q + vec2(0.0, -0.14)) - d), 0.45, 1.6);
  float toward = clamp(1.0 - 3.0 * (thick(q + normalize(to + 0.001) * 0.14) - d), 0.3, 2.0);
  vec3 tint = mix(vec3(0.588, 0.627, 1.0), vec3(0.839, 0.627, 0.925), smoothstep(0.35, 0.75, lump(p * 0.45 + 3.3)));
  vec3 glow = vec3(0.0);
  for (int i = 0; i < LIGHTS; i++) {
    if (i >= uCount) break;
    vec4 s = uSeg[i];
    vec2 off = xy - vec2(s.x, clamp(xy.y, s.y, s.z));
    float r = 12.0 + 30.0 * s.w;
    glow += uHue[i] * exp(-dot(off, off) / (2.0 * r * r)) * exp(-abs(z - s.w) * 2.5);
  }
  float edge = 1.0 - 0.7 * smoothstep(0.25, 0.75, length(vUv - 0.5) * 1.2);
  return vec4(tint * (uMuch * above * edge + 0.09 * lit * toward) * d + glow * uGlow * (0.1 + 0.9 * d), d);
}

void main() {
  vec2 xy = vec2(vUv.x, 1.0 - vUv.y) * uSize;
  float hides = min(0.6, uMuch * 2.4);
  vec3 c = vec3(0.0);
  float a = 0.0;
  if (uPass < 0.5) {            // the far sheet and the middle one, as light
    vec4 far = sheet(xy, 0.2, 1.0), mid = sheet(xy, 0.5, 2.0);
    c = mid.rgb + far.rgb * (1.0 - mid.a * hides);
    a = max(c.r, max(c.g, c.b));
  } else {
    vec4 near = sheet(xy, 0.88, 3.0);
    if (uPass < 1.5) a = near.a * hides;   // the near sheet, as what it hides
    else { c = near.rgb; a = max(c.r, max(c.g, c.b)); }   // and as light
  }
  gl_FragColor = vec4(min(c, vec3(1.0)), min(a, 1.0));
}`;

type Fog = {
  canvas: HTMLCanvasElement; gl: WebGLRenderingContext; U: Record<string, WebGLUniformLocation | null>; lights: number; checked: boolean;
  segs: Float32Array; hues: Float32Array;
};
let fogMade: Fog | null = null;
function fogOf(): Fog {
  if (fogMade) return fogMade;
  const canvas = document.createElement('canvas');
  const gl = canvas.getContext('webgl', { alpha: true, premultipliedAlpha: true, antialias: false, depth: false, stencil: false });
  if (!gl) throw new Error('the mist is drawn with WebGL, and this browser gave no WebGL context');
  // 「[Opus 5.6] As many coloured lights as this card's shader can be told of.」
  const lights = Math.min(40, Math.floor((gl.getParameter(gl.MAX_FRAGMENT_UNIFORM_VECTORS) - 24) / 2));
  if (lights < 1) throw new Error(`the mist's shader needs room for its lights, and this card takes ${gl.getParameter(gl.MAX_FRAGMENT_UNIFORM_VECTORS)} uniform vectors`);
  const compile = (type: number, source: string, what: string) => {
    const shader = gl.createShader(type)!;
    gl.shaderSource(shader, source); gl.compileShader(shader);
    if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) throw new Error(`the mist's ${what} shader did not compile:\n${gl.getShaderInfoLog(shader)}`);
    return shader;
  };
  const program = gl.createProgram()!;
  gl.attachShader(program, compile(gl.VERTEX_SHADER, FOG_VERT, 'vertex'));
  gl.attachShader(program, compile(gl.FRAGMENT_SHADER, fogFrag(lights), 'fragment'));
  gl.linkProgram(program);
  if (!gl.getProgramParameter(program, gl.LINK_STATUS)) throw new Error(`the mist's shaders did not link:\n${gl.getProgramInfoLog(program)}`);
  gl.useProgram(program);
  gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]), gl.STATIC_DRAW);
  const at = gl.getAttribLocation(program, 'aPos');
  gl.enableVertexAttribArray(at); gl.vertexAttribPointer(at, 2, gl.FLOAT, false, 0, 0);
  // 「[Opus 5.6] The lumps the fog is made of: the same seed, the same fog.」
  const next = seeded(23), lumps = new Uint8Array(256 * 256);
  for (let i = 0; i < lumps.length; i++) lumps[i] = Math.floor(next() * 256);
  gl.bindTexture(gl.TEXTURE_2D, gl.createTexture());
  gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
  gl.texImage2D(gl.TEXTURE_2D, 0, gl.LUMINANCE, 256, 256, 0, gl.LUMINANCE, gl.UNSIGNED_BYTE, lumps);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.REPEAT); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.REPEAT);
  const U: Record<string, WebGLUniformLocation | null> = {};
  for (const name of ['uNoise', 'uSize', 'uLight', 'uShift', 'uTime', 'uWide', 'uLift', 'uMuch', 'uLarge', 'uGlow', 'uPass', 'uNear', 'uHome', 'uSeg', 'uHue', 'uCount']) U[name] = gl.getUniformLocation(program, name);
  gl.uniform1i(U.uNoise, 0);
  // 「[Opus 5.6] A card that takes its context back is said; the fog is made again the next time it is drawn.」
  canvas.addEventListener('webglcontextlost', (ev) => {
    ev.preventDefault();
    if (fogMade && fogMade.canvas === canvas) fogMade = null;
    failed(new Error('the mist lost its WebGL context; it is made again when it is next drawn'));
  });
  fogMade = { canvas, gl, U, lights, checked: false, segs: new Float32Array(lights * 4), hues: new Float32Array(lights * 3) };
  return fogMade;
}
// 「[Opus 5.6] One pass of the fog into its own small canvas, which the dark then takes.」
function fogPass(fog: Fog, pass: number) {
  fog.gl.uniform1f(fog.U.uPass, pass);
  fog.gl.drawArrays(fog.gl.TRIANGLE_STRIP, 0, 4);
  if (!fog.checked) {
    fog.checked = true;
    const wrong = fog.gl.getError();
    if (wrong) throw new Error(`the mist's first drawing failed: WebGL error 0x${wrong.toString(16)}`);
  }
}

// 「[Opus 5.6] The mist's lines are drawn by the graphics card as well, each dash a small box. "page is slow on click": filled as paths on」
// 「[Opus 5.6] the 2D canvas, a few hundred paths a draw and other ones every draw, they made Firefox slow. A few seconds into it every」
// 「[Opus 5.6] large stroke on that canvas took ten to twenty-five ms where it takes a tenth of one.」
// 「[Opus 5.6] A box says where it is and how large, in px of the screen, its colour and how strong it is, and how much halo it has.」
const INK_FLOATS = 9;
const INK_VERT = `
attribute vec2 aCorner;
attribute vec4 aBox;
attribute vec4 aInk;
attribute float aHalo;
uniform vec2 uSize;
uniform float uPx;
varying vec2 vAt;
varying vec2 vBox;
varying vec4 vInk;
varying vec2 vHalo;
void main() {
  // The halo reaches further from a wider box. A box with none is drawn one px of the canvas larger, for its soft edge.
  float reach = aBox.z * 0.9 + 0.75;
  float pad = uPx + step(0.001, aHalo) * 2.3 * reach;
  vAt = aCorner * (aBox.zw + 2.0 * pad) - pad;
  vBox = aBox.zw; vInk = aInk; vHalo = vec2(aHalo, reach);
  vec2 p = (aBox.xy + vAt) / uSize * 2.0 - 1.0;
  gl_Position = vec4(p.x, -p.y, 0.0, 1.0);
}`;
const INK_FRAG = `
#ifdef GL_FRAGMENT_PRECISION_HIGH
precision highp float;
#else
precision mediump float;
#endif
uniform float uPx;
varying vec2 vAt;
varying vec2 vBox;
varying vec4 vInk;
varying vec2 vHalo;
void main() {
  // How much of this px of the canvas the box covers: the same soft edge the 2D canvas gives a box that ends inside a px.
  vec2 low = max(vAt - 0.5 * uPx, 0.0), high = min(vAt + 0.5 * uPx, vBox);
  vec2 cover = clamp((high - low) / uPx, 0.0, 1.0);
  float core = cover.x * cover.y;
  vec2 past = max(max(-vAt, vAt - vBox), 0.0);
  float halo = vHalo.x * exp(-dot(past, past) / (vHalo.y * vHalo.y));
  float a = vInk.a * (core + (1.0 - core) * halo);
  gl_FragColor = vec4(vInk.rgb * a, a);
}`;
type Ink = {
  canvas: HTMLCanvasElement; gl: WebGLRenderingContext; many: ANGLE_instanced_arrays;
  U: { uSize: WebGLUniformLocation | null; uPx: WebGLUniformLocation | null }; boxes: Float32Array; count: number; checked: boolean;
};
let inkMade: Ink | null = null;
function inkOf(): Ink {
  if (inkMade) return inkMade;
  const canvas = document.createElement('canvas');
  const gl = canvas.getContext('webgl', { alpha: true, premultipliedAlpha: true, antialias: false, depth: false, stencil: false });
  if (!gl) throw new Error("the mist's lines are drawn with WebGL, and this browser gave no WebGL context for them");
  const many = gl.getExtension('ANGLE_instanced_arrays');
  if (!many) throw new Error("the mist's lines are drawn as instances, and this browser's WebGL has no ANGLE_instanced_arrays");
  const compile = (type: number, source: string, what: string) => {
    const shader = gl.createShader(type)!;
    gl.shaderSource(shader, source); gl.compileShader(shader);
    if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) throw new Error(`the lines' ${what} shader did not compile:\n${gl.getShaderInfoLog(shader)}`);
    return shader;
  };
  const program = gl.createProgram()!;
  gl.attachShader(program, compile(gl.VERTEX_SHADER, INK_VERT, 'vertex'));
  gl.attachShader(program, compile(gl.FRAGMENT_SHADER, INK_FRAG, 'fragment'));
  gl.linkProgram(program);
  if (!gl.getProgramParameter(program, gl.LINK_STATUS)) throw new Error(`the lines' shaders did not link:\n${gl.getProgramInfoLog(program)}`);
  gl.useProgram(program);
  const corner = gl.getAttribLocation(program, 'aCorner');
  gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([0, 0, 1, 0, 0, 1, 1, 1]), gl.STATIC_DRAW);
  gl.enableVertexAttribArray(corner); gl.vertexAttribPointer(corner, 2, gl.FLOAT, false, 0, 0);
  // 「[Opus 5.6] The boxes: this buffer stays the one bound, and is filled again at every drawing.」
  gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
  for (const [name, size, offset] of [['aBox', 4, 0], ['aInk', 4, 16], ['aHalo', 1, 32]] as const) {
    const at = gl.getAttribLocation(program, name);
    gl.enableVertexAttribArray(at); gl.vertexAttribPointer(at, size, gl.FLOAT, false, INK_FLOATS * 4, offset);
    many.vertexAttribDivisorANGLE(at, 1);
  }
  gl.enable(gl.BLEND); gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
  gl.clearColor(0, 0, 0, 0);
  const U = { uSize: gl.getUniformLocation(program, 'uSize'), uPx: gl.getUniformLocation(program, 'uPx') };
  // 「[Opus 5.6] A card that takes its context back is said; the lines are made again the next time they are drawn.」
  canvas.addEventListener('webglcontextlost', (ev) => {
    ev.preventDefault();
    if (inkMade && inkMade.canvas === canvas) inkMade = null;
    failed(new Error("the mist's lines lost their WebGL context; they are made again when they are next drawn"));
  });
  inkMade = { canvas, gl, many, U, boxes: new Float32Array(INK_FLOATS * 4096), count: 0, checked: false };
  return inkMade;
}
function inkBox(ink: Ink, tint: number, a: number, x: number, y: number, w: number, h: number, halo: number) {
  if (a < 0.004) return;
  if ((ink.count + 1) * INK_FLOATS > ink.boxes.length) { const room = new Float32Array(ink.boxes.length * 2); room.set(ink.boxes); ink.boxes = room; }
  const c = TINT_RGB[tint], b = ink.boxes;
  let i = ink.count++ * INK_FLOATS;
  b[i++] = x; b[i++] = y; b[i++] = w; b[i++] = h;
  b[i++] = c[0] / 255; b[i++] = c[1] / 255; b[i++] = c[2] / 255; b[i++] = Math.min(1, a);
  b[i] = halo;
}
// 「[Opus 5.6] The boxes told so far, into the lines' own canvas, which the dark then takes.」
function inkOut(ink: Ink) {
  if (!ink.count) return;
  const { gl } = ink;
  gl.viewport(0, 0, ink.canvas.width, ink.canvas.height);
  gl.clear(gl.COLOR_BUFFER_BIT);
  gl.uniform2f(ink.U.uSize, W, H); gl.uniform1f(ink.U.uPx, W / ink.canvas.width);
  gl.bufferData(gl.ARRAY_BUFFER, ink.boxes.subarray(0, ink.count * INK_FLOATS), gl.DYNAMIC_DRAW);
  ink.many.drawArraysInstancedANGLE(gl.TRIANGLE_STRIP, 0, 4, ink.count);
  if (!ink.checked) {
    ink.checked = true;
    const wrong = gl.getError();
    if (wrong) throw new Error(`the lines' first drawing failed: WebGL error 0x${wrong.toString(16)}`);
  }
  g.globalAlpha = 1; g.globalCompositeOperation = 'source-over';
  g.drawImage(ink.canvas, 0, 0, W, H);
  ink.count = 0;
}

// 「[Opus 5.6] What the mist is made of is strewn once, and drawn as often as it drifts or the light moves.」
type Made = { lights: Light[]; behind: number; grain: CanvasPattern };
let made: Made | null = null;
function strew(next: () => number): Made {
  const fog = fogOf();
  const fw = Math.ceil(W / FOG_LESS), fh = Math.ceil(H / FOG_LESS);
  if (fog.canvas.width !== fw || fog.canvas.height !== fh) { fog.canvas.width = fw; fog.canvas.height = fh; }
  const ink = inkOf();
  if (ink.canvas.width !== cv.width || ink.canvas.height !== cv.height) { ink.canvas.width = cv.width; ink.canvas.height = cv.height; }
  // 「[Opus 5.6] The lights: short columns of dashes, and single ones.」
  const lights: Light[] = [];
  const columns = Math.round(W * H / 30000 * look.mistStreaks);
  for (let i = 0; i < columns * 3; i++) {
    const column = i < columns;
    const x = next() * W, y = next() * (H + 2 * PAD) - PAD, long = next() * next(), shine = 0.3 + 0.7 * next(), hue = next(), z = 0.1 + 0.9 * next(), beat = next(), pace = next();
    lights.push({
      x, y, z, shine,
      n: column ? 2 + Math.floor(long * 15) : 1,
      tint: column ? (hue < 0.45 ? 3 : hue < 0.85 ? 4 : 2) : (hue < 0.5 ? 4 : 2),
      phase: beat * Math.PI * 2, quick: 0.45 + 0.4 * pace, slow: 0.5 + 0.5 * beat,
      glows: false, px: 0, py: 0, beat: 1,
      id: 0, own: 0, joins: -1, there: 1, stir: 0, gust: 0, free: 0, halo: 0, born: null, grown: 1, flash: 0, pulse: 1, grow: 1,
    });
  }
  // 「[Opus 5.6] The strongest columns are the ones the fog is lit by, as many as the shader takes.」
  lights.filter((l) => l.n > 1).sort((a, b) => b.shine * (0.4 + b.z) - a.shine * (0.4 + a.z)).slice(0, fog.lights).forEach((l) => { l.glows = true; });
  // "the colored lines, becomeing more, and closer": lines that are not there at rest and join as a step asks for more,
  // 「[Opus 5.6] each at its own point of how much more: many of them far and fine, a few nearer the eye than any line at rest is. They are strewn」
  // 「[Opus 5.6] from a seed of their own, so the dark at rest is the same dark with or without them.」
  const also = seeded(41), rested = lights.length;
  lights.forEach((l, i) => { l.id = i; l.own = also(); });
  for (let i = 0; i < rested * MORE_MOST; i++) {
    const long = also() * also(), hue = also(), beat = also();
    lights.push({
      x: also() * W, y: also() * (H + 2 * PAD) - PAD, z: 0.25 + 0.85 * Math.pow(also(), 1.8), shine: 0.45 + 0.55 * also(),
      n: 3 + Math.floor(long * 16), tint: hue < 0.45 ? 3 : hue < 0.85 ? 4 : 2,
      phase: beat * Math.PI * 2, quick: 0.45 + 0.4 * also(), slow: 0.5 + 0.5 * beat,
      glows: false, px: 0, py: 0, beat: 1, id: rested + i, own: also(), joins: (i + 0.5) / rested, there: 0, stir: 0, gust: 0,
      free: 0, halo: 0, born: null, grown: 0, flash: 0, pulse: 1, grow: 1,
    });
  }
  lights.sort((a, b) => a.z - b.z);
  // 「[Opus 5.6] Grain, so the soft light does not fall into bands.」
  const tile = document.createElement('canvas');
  tile.width = tile.height = 128;
  const t = tile.getContext('2d')!, dots = t.createImageData(128, 128);
  for (let i = 0; i < dots.data.length; i += 4) { dots.data[i] = 226; dots.data[i + 1] = 232; dots.data[i + 2] = 255; dots.data[i + 3] = Math.floor(next() * 256); }
  t.putImageData(dots, 0, 0);
  return { lights, behind: lights.findIndex((l) => l.z >= 0.62), grain: g.createPattern(tile, 'repeat')! };
}
function drawMist({ lights, behind, grain }: Made) {
  const fog = fogOf(), ink = inkOf(), { gl, U } = fog;
  const leanX = -(light.x - midX) * look.mistDepth, leanY = -(light.y - midY) * look.mistDepth;
  // 「[Opus 5.6] Where each light is now: it rises, the near ones quicker, and comes back in from below. As the person comes toward」
  // 「[Opus 5.6] connecting every light comes nearer the eye and grows, the near ones most. When the person commits a line stays at the」
  // 「[Opus 5.6] dials the dark had then until the breeze reaches it, and is at the dark's own from there: brighter, stirring, and joined」
  // 「[Opus 5.6] by the lines that were not there. For a few moments as the breeze reaches it, it flickers.」
  let glowing = 0;
  for (const l of lights) {
    const since = reached(l.x, l.own), passed = since >= LONG_AGO ? 1 : smooth(0, 0.12, since);
    l.there = l.joins < 0 ? 1 : smooth(l.joins, l.joins + 0.12, from.more + (feel.more - from.more) * passed);
    if (l.there <= 0) { l.born = null; continue; }
    // "it doesnt seem like there's more of them": a line that joins is seen to. It flares, and draws itself from its head
    // 「[Opus 5.6] down. Not for a person who asked for less motion: theirs is there at once.」
    if (l.joins >= 0 && l.born == null) l.born = clock;
    const age = l.joins < 0 || still.matches ? 9 : (clock - l.born!) / 1000;
    l.grown = smooth(0, GROWS, age);
    l.flash = age < 1.5 ? look.mistBorn * Math.exp(-age / 0.18) : 0;
    const pitch = 6 + 6 * l.z, long = l.n * pitch, span = H + 2 * PAD + long;
    const y = (((l.y - drifted * (1 + 4 * l.z) * l.slow + PAD + long) % span) + span) % span - PAD - long;
    const nearer = 1 + feel.near * (0.3 + 1.4 * l.z);
    l.grow = 1 + feel.near * l.z;
    l.px = home.x + (l.x + leanX * l.z - home.x) * nearer; l.py = home.y + (y + leanY * l.z - home.y) * nearer;
    l.pulse = 0.8 + 0.2 * Math.sin(drifted * l.quick + l.phase);
    l.beat = l.pulse * (from.glow + (feel.glow - from.glow) * passed);
    l.stir = from.stir + (feel.stir - from.stir) * passed;
    l.free = from.free + (feel.free - from.free) * passed;
    l.halo = from.halo + (feel.halo - from.halo) * passed;
    l.gust = since > 0 && since < LONG_AGO ? breeze.flicker * smooth(0, 0.03, since) * Math.exp(-since / breeze.lasts) : 0;
    if (l.gust < 0.02) l.gust = 0;
    if (l.glows) {
      const k = 0.26 * l.shine * (0.5 + 0.8 * l.z) * l.beat / 255, c = TINT_RGB[l.tint];
      fog.segs.set([l.px, l.py, l.py + (long - pitch + 3 + 4 * l.z) * l.grow, l.z], glowing * 4);
      fog.hues.set([c[0] * k, c[1] * k, c[2] * k], glowing * 3);
      glowing++;
    }
  }
  gl.viewport(0, 0, fog.canvas.width, fog.canvas.height);
  gl.uniform2f(U.uSize, W, H); gl.uniform2f(U.uLight, light.x, light.y); gl.uniform2f(U.uShift, leanX, leanY);
  gl.uniform1f(U.uTime, drifted); gl.uniform1f(U.uWide, look.wide); gl.uniform1f(U.uLift, look.lift);
  gl.uniform1f(U.uMuch, look.mistMuch); gl.uniform1f(U.uLarge, look.mistLarge); gl.uniform1f(U.uGlow, look.mistGlow);
  gl.uniform2f(U.uHome, home.x, home.y); gl.uniform1f(U.uNear, feel.near);
  gl.uniform1i(U.uCount, glowing);
  if (glowing) { gl.uniform4fv(U.uSeg, fog.segs); gl.uniform3fv(U.uHue, fog.hues); }
  const lay = (pass: number, how: GlobalCompositeOperation) => {
    fogPass(fog, pass);
    g.globalAlpha = 1; g.globalCompositeOperation = how;
    g.drawImage(fog.canvas, 0, 0, W, H);
    g.globalCompositeOperation = 'source-over';
  };
  const moment = Math.floor(clock / TICK);
  const hang = (first: number, to: number) => {
    for (let i = first; i < to; i++) {
      const l = lights[i];
      if (l.there <= 0) continue;
      const wide = (1 + 2.2 * l.z) * l.grow, high = l.n > 1 ? (3 + 4 * l.z) * l.grow : wide, pitch = (6 + 6 * l.z) * l.grow;
      const edge = edgeAt(l.px, l.py);
      const rests = look.mistMuch * 2.4 * l.shine * edge * (0.6 + 0.9 * l.z);
      const lifts = look.lift * (0.3 + 0.7 * l.shine);
      // "its let go": a line's own light, for when the pointer's is no longer what it is seen by. The near ones are the
      // 「[Opus 5.6] brightest, and the far ones stay far.」
      const deep = Math.min(1, l.z), own = lifts * l.free * (0.16 + 0.84 * deep * Math.sqrt(deep)) * (0.5 + 0.5 * edge) * l.pulse;
      const cx = (l.px - calm.x) / calm.rx, keeps = look.mistAfterCalm;
      // "a breeze of quick glitch flicker gently": for a few moments the line drops out or flares, jumps aside, loses
      // 「[Opus 5.6] dashes, and shows a ghost of itself in another colour beside it.」
      let x = l.px, level = l.there * (1 + l.flash), ghost = 0;
      if (l.gust) {
        level *= roll(l.id, moment) < 0.3 * l.gust ? 0.12 : 1 + 0.5 * l.gust * roll(l.id + 7919, moment);
        if (roll(l.id + 104729, moment) < 0.35 * l.gust) x += Math.round((roll(l.id + 1299709, moment) - 0.5) * 2 * (3 + 9 * l.z));
        if (roll(l.id + 15485863, moment) < 0.3 * l.gust) ghost = (roll(l.id + 32452843, moment) < 0.5 ? -1 : 1) * Math.round(4 + 8 * l.z);
      }
      const halo = Math.min(1, l.halo * (1 + l.flash));
      for (let d = 0, shown = Math.ceil(l.n * l.grown); d < shown; d++) {
        if (l.gust && roll(l.id * 31 + d + 49979687, moment) < 0.22 * l.gust) continue;
        const y = l.py + d * pitch, shone = lit(l.px, y);
        // "more animated": light runs along the line, dash after dash.
        const runs = l.stir ? 1 + l.stir * (Math.sin(d * 1.7 - drifted * (2.5 + 3 * l.quick) + l.phase * 3) > 0.2 ? 0.9 : -0.75) : 1;
        const cy = (y - calm.y) / calm.ry, held = own ? 1 - keeps * Math.exp(-(cx * cx + cy * cy)) : 1;
        const a = ((rests + lifts * shone) * l.beat + own * held * (1 - shone)) * level * runs;
        inkBox(ink, l.tint, a, x - wide / 2, y, wide, high, halo);
        if (ghost) inkBox(ink, l.tint === 2 ? 3 : 2, a * 0.5, x + ghost - wide / 2, y, wide, high, halo);
      }
    }
    inkOut(ink);
  };
  lay(0, 'lighter');
  hang(0, behind < 0 ? lights.length : behind);
  lay(1, 'source-over');
  lay(2, 'lighter');
  if (behind >= 0) hang(behind, lights.length);
  if (look.mistGrain > 0) { g.globalAlpha = look.mistGrain; g.fillStyle = grain; g.fillRect(0, 0, W, H); }
}

function draw() {
  if (!made) return;
  g.setTransform(ratio, 0, 0, ratio, 0, 0);
  g.globalAlpha = 1; g.globalCompositeOperation = 'source-over';
  g.clearRect(0, 0, W, H);
  w2 = 2 * look.wide * look.wide; far2 = 7 * w2;
  // 「[Opus 5.6] The light's own haze on the dark.」
  const haze = g.createRadialGradient(light.x, light.y, 0, light.x, light.y, look.wide * 2.6);
  haze.addColorStop(0, `rgb(150 160 255 / ${look.haze})`);
  haze.addColorStop(0.45, `rgb(150 160 255 / ${look.haze * 0.35})`);
  haze.addColorStop(1, 'rgb(150 160 255 / 0)');
  g.fillStyle = haze;
  g.fillRect(0, 0, W, H);
  drawMist(made);
  g.globalAlpha = 1;
}

// 「[Opus 5.6] The light follows a finger with a little weight, and the mist drifts on its own, slowly. A person who asked for less motion」
// 「[Opus 5.6] sees it still, and gets the light of a press without its movement.」
let running = false, last = 0, drewAt = 0;
const pace = () => (still.matches ? 0 : look.mistDrift);
function step(now: number) {
  // 「[Opus 5.6] Nothing is drawn while the page has no size; being given one starts it again.」
  if (!W || !H) { running = false; last = 0; return; }
  const gap = last ? Math.min(64, now - last) : 16.7; last = now;
  const k = 1 - Math.exp(-gap / 170);
  light.x += (aim.x - light.x) * k; light.y += (aim.y - light.y) * k;
  const following = Math.hypot(aim.x - light.x, aim.y - light.y) > 0.3, speed = pace();
  clock = now;
  const to = mood === 'after' ? AFTER : REST, reaches = Math.max(1, look.mistEase * 1000);
  const e = 1 - Math.exp(-gap / (mood === 'rest' ? reaches * 2.5 : reaches));
  let easing = false;
  for (const dial of Object.keys(feel) as (keyof Step)[]) {
    const want = still.matches && MOVES.has(dial) ? REST[dial] : to[dial];
    if (Math.abs(want - feel[dial]) < 0.002) feel[dial] = want; else { feel[dial] += (want - feel[dial]) * e; easing = true; }
  }
  breeze.on = false;
  if (mood === 'after' && !still.matches) {
    breeze.on = true; breeze.since = Math.max(0, now - wentAt) / 1000;
    breeze.takes = look.mistBreezeTakes; breeze.lasts = look.mistBreezeLasts; breeze.flicker = look.mistBreeze;
    const b: number = look.mistBreezeFrom;
    breeze.origin = b < 0 ? home.x * (1 + b) : home.x + (W - home.x) * b;
  }
  drifted += gap / 1000 * speed * feel.pace;
  // 「[Opus 5.6] What only drifts is drawn thirty times a second; what follows a finger or answers a press, as often as the screen.」
  const lively = following || easing || (mood === 'after' && speed > 0);
  if (lively || !speed || now - drewAt > 30) { draw(); drewAt = now; }
  if (lively || speed) requestAnimationFrame(tick);
  else { running = false; last = 0; }
}
// 「[Opus 5.6] A drawing that fails is said once, and the dark stops there.」
function tick(now: number) {
  try { step(now); } catch (e) { running = false; failed(e as Error); }
}
function wake() { if (!running) { running = true; requestAnimationFrame(tick); } }
function goHome() { aim.x = home.x; aim.y = home.y; wake(); }

function resize() {
  W = window.innerWidth; H = window.innerHeight; ratio = Math.min(window.devicePixelRatio || 1, 2);
  if (!W || !H) return;
  midX = W / 2; midY = H / 2; reach = Math.hypot(midX, midY);
  cv.width = Math.round(W * ratio); cv.height = Math.round(H * ratio);
  const rests = at();
  home.x = aim.x = light.x = rests.x; home.y = aim.y = light.y = rests.y;
  const read = words().map((one) => one.getBoundingClientRect());
  const left = Math.min(...read.map((b) => b.left)), right = Math.max(...read.map((b) => b.right));
  const top = Math.min(...read.map((b) => b.top)), bottom = Math.max(...read.map((b) => b.bottom));
  calm.x = (left + right) / 2; calm.y = (top + bottom) / 2; calm.rx = (right - left) * 0.62 + 40; calm.ry = (bottom - top) * 0.62 + 40;
  made = strew(seeded(23));
  draw();
  if (pace()) wake();
}

addEventListener('resize', () => { try { resize(); } catch (e) { failed(e as Error); } });
still.addEventListener('change', wake);
addEventListener('pointermove', (ev) => { if (still.matches || mood === 'after') return; aim.x = ev.clientX; aim.y = ev.clientY; wake(); });
addEventListener('pointerup', (ev) => { if (ev.pointerType !== 'mouse') goHome(); });
addEventListener('pointercancel', goHome);
addEventListener('blur', goHome);
resize();

let resting: ReturnType<typeof setTimeout> | undefined;
return {
  pressed(ms) {
    clearTimeout(resting);
    if (mood !== 'after') { Object.assign(from, feel); wentAt = performance.now(); mood = 'after'; }
    goHome();
    resting = setTimeout(() => { mood = 'rest'; wake(); }, ms);
  },
};
}
