// "just all the things that like the AI took a decision on for me. I want to put back into my hands"
// "I lock them in."
// "for the Laye root console, I did check it out. And I think it gets a go."
//
// 「[Opus 5.6] Every number of the root's screens, as locked in tweak on the artifact "laye root console"」
// 「[Opus 5.6] (https://claude.ai/artifact/QkbYbreY5KfL6CVzFzuL4x), by the names tweak gives them. A number is changed there.」

export const LOCKED = {
  // 「[Opus 5.6] The word laye.」
  size: 1.27, space: 0.53, glow: 0.37, 'word-top': 35,

  // 「[Opus 5.6] The light in the dark, and the mist it falls on.」
  lift: 1.3, wide: 167, haze: 0.085,
  mistMuch: 0.05, mistLarge: 0.68, mistStreaks: 1.27, mistGrain: 0.015, mistDrift: 1, mistDepth: 0.08, mistGlow: 1, mistEase: 0.2,
  mistAfterPace: 3, mistAfterGlow: 2.6, mistAfterNear: 0.36, mistAfterMore: 3, mistAfterStir: 1, mistAfterOwn: 1, mistAfterHalo: 0.2,
  mistAfterCalm: 0.7, mistBorn: 1.5, mistBreeze: 0.7, mistBreezeTakes: 0.9, mistBreezeLasts: 0.22, mistBreezeFrom: 0,

  // 「[Opus 5.6] The card joined, and its bars.」
  'card-round': 16, 'card-from-logo': 27.25, 'card-margin-left': 16, 'card-room': 14, 'card-wide': 172,
  'card-weight': 1, 'card-border': 0.13, 'card-hue': 220, 'card-much': 23, 'card-light': 2.5, 'card-dark': 0.5, 'card-lit': 0.92,
  'open-left': 84, 'open-top': 20,
  'bar-tall': 46, 'bar-gap': 2, 'bar-round': 1.5, 'bar-hue': 234.3, 'bar-much': 100, 'bar-light': 79.4, 'bar-lit': 0.62,
  'bar-none-tall': 2, 'bar-none-lit': 0.16,

  // 「[Opus 5.6] The list of invitations.」
  'list-round': 10.5, 'list-top': 109, 'list-margin': 16, 'list-weight': 0, 'list-border': 0.08,
  'list-hue': 187.3, 'list-much': 23, 'list-light': 2.5, 'list-dark': 0.69,
  'list-room': 8.5, 'list-side': 6.5, 'list-line-weight': 2.25, 'list-line': 0.14, 'list-lit': 0.94,

  // 「[Opus 5.6] The QR code.」
  'qr-round': 7.5, 'qr-top': 68, 'qr-margin': 36, 'qr-room': 18, 'qr-comes': 0.3,
  'qr-hue': 126.5, 'qr-much': 35.8, 'qr-light': 100, 'qr-glow': 0.16, 'qr-spread': 131,

  // 「[Opus 5.6] The square buttons, the menu's head, and how long going deeper takes.」
  drawn: 37.5, 'drawn-line': 1.75, 'make-left': 16, 'make-top': 20, 'ways-under': 40, 'ways-apart': 26,
  'who-size': 44, 'who-room': 16, slide: 0.28,
} as const;

type Name = keyof typeof LOCKED;

/** 「[Opus 5.6] What of them the stylesheet reads (root.css), each with its unit.」 */
const PX: readonly Name[] = [
  'word-top', 'card-round', 'card-from-logo', 'card-margin-left', 'card-room', 'card-wide', 'card-weight', 'open-left', 'open-top',
  'bar-tall', 'list-round', 'list-top', 'list-margin', 'list-weight', 'list-room', 'list-side', 'list-line-weight',
  'qr-round', 'qr-top', 'qr-margin', 'qr-room', 'qr-spread', 'drawn', 'make-left', 'make-top', 'ways-under', 'ways-apart', 'who-size', 'who-room',
];
const PERCENT: readonly Name[] = ['card-much', 'card-light', 'bar-much', 'bar-light', 'list-much', 'list-light', 'qr-much', 'qr-light'];
const PLAIN: readonly Name[] = [
  'size', 'glow', 'card-border', 'card-hue', 'card-dark', 'card-lit', 'bar-hue', 'bar-lit', 'bar-none-lit', 'list-border', 'list-hue',
  'list-dark', 'list-line', 'list-lit', 'qr-hue', 'qr-glow', 'drawn-line',
];

export function wearLocked(root: CSSStyleDeclaration): void {
  const say = (names: readonly Name[], unit: string) => names.forEach((name) => root.setProperty(`--${name}`, LOCKED[name] + unit));
  say(PX, 'px');
  say(PERCENT, '%');
  say(PLAIN, '');
  say(['space'], 'em');
  say(['qr-comes'], 's');
}
