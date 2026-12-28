// "just all the things that like the AI took a decision on for me. I want to put back into my hands"
// "I lock them in."
// "for the Laye root console, I did check it out. And I think it gets a go."
//
// "I just want one set of values that we use everywhere."
//
// 「[Opus 5.6] Every number of the console's screens, as locked in tweak on the artifact "laye root console, you" on 2026-12-28」
// 「[Opus 5.6] (https://claude.ai/artifact/XUczEkA8N7Nyiwzh2ziykV), by the names tweak gives them. A number is changed there.」

export const LOCKED = {
  // 「[Opus 5.6] Everywhere: every card, list, square button, QR code and the menu.」
  margin: 19, 'card-round': 14.5, 'card-room': 8, 'card-weight': 0, 'card-border': 0.13,
  'card-hue': 232.5, 'card-much': 3.7, 'card-light': 0, 'card-dark': 0.45, 'card-letters': 13, 'card-lit': 0.8,

  // 「[Opus 5.6] The word laye.」
  size: 1.22, space: 0.53, glow: 0.37, 'word-top': 62,

  // 「[Opus 5.6] The light in the dark, and the mist it falls on.」
  lift: 1.3, wide: 167, haze: 0.085,
  mistMuch: 0.025, mistLarge: 0.78, mistStreaks: 0.84, mistGrain: 0.015, mistDrift: 0.75, mistDepth: 0.08, mistGlow: 1.65, mistEase: 0.2,
  mistAfterPace: 3, mistAfterGlow: 2.6, mistAfterNear: 0.36, mistAfterMore: 3, mistAfterStir: 1, mistAfterOwn: 1, mistAfterHalo: 0.2,
  mistAfterCalm: 0.7, mistBorn: 1.5, mistBreeze: 0.7, mistBreezeTakes: 0.9, mistBreezeLasts: 0.22, mistBreezeFrom: 0,

  // 「[Opus 5.6] The card joined, and its bars.」
  'card-from-logo': 27.25, 'card-wide': 172,
  'bar-tall': 46, 'bar-gap': 2, 'bar-round': 1.5, 'bar-hue': 234.3, 'bar-much': 100, 'bar-light': 79.4, 'bar-lit': 0.62,
  'bar-none-tall': 2, 'bar-none-lit': 0.16,

  // 「[Opus 5.6] The QR code.」
  'qr-top': 68, 'qr-margin': 36, 'qr-comes': 0.3,
  'qr-hue': 126.5, 'qr-much': 35.8, 'qr-light': 100, 'qr-glow': 0.16, 'qr-spread': 131,

  // 「[Opus 5.6] The square buttons, the picture and its dot, and how long going deeper takes.」
  drawn: 37.5, 'drawn-line': 1.75, 'ways-under': 40, 'ways-apart': 26, 'who-size': 44, slide: 0.28,
  'dot-size': 10, 'dot-top': 1, 'dot-right': 1, 'green-hue': 140, 'green-much': 62, 'green-light': 55, 'red-hue': 0, 'red-much': 85, 'red-light': 62,

  // 「[Opus 5.6] Deleting the account.」
  'red-lit': 0.62, 'red-takes': 0.55, 'hold-takes': 0.3, 'glitch-takes': 1.8, 'glitch-much': 0.05, 'back-takes': 0.6,
  'sure-letters': 30, 'says-after': 0.95, 'up-far': 0.4, 'dark-takes': 1.2,
} as const;

type Name = keyof typeof LOCKED;

/** 「[Opus 5.6] What of them the stylesheet reads (root.css), each with its unit.」 */
const PX: readonly Name[] = [
  'margin', 'card-round', 'card-room', 'card-weight', 'card-letters', 'word-top', 'card-from-logo', 'card-wide', 'bar-tall',
  'qr-top', 'qr-margin', 'qr-spread', 'drawn', 'ways-under', 'ways-apart', 'who-size', 'dot-size', 'dot-top', 'dot-right', 'sure-letters',
];
const PERCENT: readonly Name[] = [
  'card-much', 'card-light', 'bar-much', 'bar-light', 'qr-much', 'qr-light', 'green-much', 'green-light', 'red-much', 'red-light',
];
const PLAIN: readonly Name[] = [
  'size', 'glow', 'card-border', 'card-hue', 'card-dark', 'card-lit', 'bar-hue', 'bar-lit', 'bar-none-lit', 'qr-hue', 'qr-glow',
  'drawn-line', 'green-hue', 'red-hue',
];

export function wearLocked(root: CSSStyleDeclaration): void {
  const say = (names: readonly Name[], unit: string) => names.forEach((name) => root.setProperty(`--${name}`, LOCKED[name] + unit));
  say(PX, 'px');
  say(PERCENT, '%');
  say(PLAIN, '');
  say(['space'], 'em');
  say(['qr-comes'], 's');
}
