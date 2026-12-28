// 「[Opus 5.6] What every screen of the console is made with: an element, a drawing, and elements' own rows wearing the one set of values.」

import { createTable, pressFrom } from '@teranos/elements';
import { phoneFrom, type Phone } from '@teranos/elements/phone';
import { LOCKED } from './locked';
import { providerMark } from './marks';

export const SVG = 'http://www.w3.org/2000/svg';
/** 「[Opus 5.6] How long going deeper takes, and what moves with it.」 */
export const ms = 1000 * LOCKED.slide;
export const EASE = 'cubic-bezier(.2,.8,.2,1)';
export const calm = () => matchMedia('(prefers-reduced-motion: reduce)').matches;

export function el<K extends keyof HTMLElementTagNameMap>(tag: K, kind = '', text?: string): HTMLElementTagNameMap[K] {
  const made = document.createElement(tag);
  if (kind) made.className = kind;
  if (text !== undefined) made.textContent = text;
  return made;
}

export function drawn(tag: string, says: { [name: string]: string | number }): SVGElement {
  const made = document.createElementNS(SVG, tag);
  for (const [name, value] of Object.entries(says)) made.setAttribute(name, String(value));
  return made;
}

export const fades = (one: Element, from: number, to: number, takes: number) =>
  one.animate([{ opacity: from }, { opacity: to }], { duration: calm() ? 0 : takes, fill: 'forwards', easing: 'ease' }).finished;

// "I just want one set of values that we use everywhere."
const LINE = 'var(--card-weight) solid rgb(var(--page-ink) / var(--card-border))';
const GROUND = 'hsl(var(--card-hue) var(--card-much) var(--card-light) / var(--card-dark))';

const DRAWN = {
  // "we need like some kind of a QR code pictogram" 「[Opus 5.6] Lucide's qr-code (https://lucide.dev, ISC), as one path.」
  qr: 'M4 3h3a1 1 0 0 1 1 1v3a1 1 0 0 1-1 1h-3a1 1 0 0 1-1-1v-3a1 1 0 0 1 1-1zM17 3h3a1 1 0 0 1 1 1v3a1 1 0 0 1-1 1h-3a1 1 0 0 1-1-1v-3a1 1 0 0 1 1-1zM4 16h3a1 1 0 0 1 1 1v3a1 1 0 0 1-1 1h-3a1 1 0 0 1-1-1v-3a1 1 0 0 1 1-1zM21 16h-3a2 2 0 0 0-2 2v3M21 21v.01M12 7v3a2 2 0 0 1-2 2H7M3 12h.01M12 3h.01M12 16v.01M16 12h1M21 12v.01M12 21v-1',
  send: 'M12 15V3M7.5 7.5 12 3l4.5 4.5M5 12v7a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2v-7',
  copy: 'M9 9h10a1 1 0 0 1 1 1v10a1 1 0 0 1-1 1H9a1 1 0 0 1-1-1V10a1 1 0 0 1 1-1zM5 15H4a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1h10a1 1 0 0 1 1 1v1',
};

/** "The top left button will be a square button." 「[Opus 5.6] A square press of elements', wearing a line drawing.」 */
export function square(drawing: keyof typeof DRAWN, title: string, does: () => void | Promise<void>): HTMLElement {
  const mark = drawn('svg', { viewBox: '0 0 24 24', fill: 'none', stroke: 'currentColor', 'stroke-linecap': 'round', 'stroke-linejoin': 'round', 'aria-hidden': 'true' }) as SVGSVGElement;
  mark.append(drawn('path', { d: DRAWN[drawing] }));
  const place = el('div', 'square'), { element } = pressFrom({ id: `laye-${drawing}`, title, square: true, mark, does });
  // 「[Opus 5.6] elements holds a square's look by itself (forms/press.ts), so the one set is worn over it.」
  for (const [name, is] of [['border-radius', 'var(--card-round)'], ['border', LINE], ['background', GROUND]] as const) element.style.setProperty(name, is, 'important');
  place.append(element);
  return place;
}

/** 「[Opus 5.6] A provider's own mark, in a row beside the account it names. None for one laye has no drawing of.」 */
export function mark(provider: string): SVGSVGElement[] {
  const made = providerMark(provider);
  if (!made) return [];
  made.setAttribute('width', '20');
  made.setAttribute('height', '20');
  made.setAttribute('role', 'img');
  made.removeAttribute('aria-hidden');
  made.setAttribute('aria-label', provider);
  return [made];
}

// "They all have different size, different fonts. Like doesn't make sense."
// 「[Opus 5.6] elements draws the rows in a root of its own (phone/look.ts); these are the one set's values for it, and a table in it.」
const ONE = `
:host{padding:0!important;--in:var(--card-room);--text-xs:var(--card-letters);--text-sm:var(--card-letters);--text-md:var(--card-letters);--near:10px;--between:var(--margin)}
.phone{font-family:inherit;color:rgb(var(--page-ink) / var(--card-lit))}
.source,.source.line{border:${LINE};border-radius:var(--card-round);background:${GROUND}}
.set,button.set,.soft{color:inherit}
.set{height:auto;min-height:var(--tall);border-top:${LINE}}
.source > :first-child{border-top:0}
.set > span{display:flex;align-items:center;gap:var(--near);white-space:nowrap}
.set > span:first-child{white-space:normal;overflow-wrap:anywhere}
.set svg,.set img{flex:none}
.set.person{padding:var(--card-room)}
.person :is(svg,img){display:block;border-radius:50%}
.set[role=button]{cursor:pointer;transition:background .35s ease-out;-webkit-user-select:none;user-select:none}
.set[role=button]:active{background:#2a2a2a;transition-duration:0s}
.set[aria-disabled=true]{opacity:.35;cursor:default}
.set[aria-disabled=true]:active{background:none}
.set.held{touch-action:none;-webkit-touch-callout:none}
.element-table{display:table;width:100%;border-collapse:collapse}
.element-table tr{height:var(--tall);border-top:${LINE}}
.source > .element-table thead tr{border-top:0}
.element-table th,.element-table td{padding:0 var(--in);font-weight:400;text-align:left;white-space:nowrap}
.element-table th{opacity:.6}
.element-table :is(th,td) + :is(th,td){padding-left:0}
.element-table :is(th,td):last-child{text-align:right}
.element-table tr[tabindex]{cursor:pointer}
.element-table td button{height:var(--tall);margin:0 calc(-1 * var(--in));padding:0 var(--in)}
.element-table .active{opacity:.6}
`;

export type Rows = { host: HTMLElement; draw(): void };

// "Why can't there be a row component, a table component, a list component?" "But it has rows, lists, and tables."
/** 「[Opus 5.6] A screen's rows, drawn by elements. `stands` is what they show: drawn again when it changed.」 */
export function rowsOf(stands: () => unknown, draws: (it: Phone) => HTMLElement[]): Rows {
  const host = el('div', 'rows');
  const phone = phoneFrom(host, { stands, draws });
  for (const [name, is] of [['background', 'none'], ['width', 'auto'], ['height', 'auto'], ['max-height', '100%'], ['--out', 'var(--margin)']] as const) host.style.setProperty(name, is);
  host.style.setProperty('padding', '0', 'important');
  host.style.margin = '0';   // 「[Opus 5.6] elements takes back the padding of an area of its own; here it stands in none.」
  const look = el('style');
  look.textContent = ONE;
  host.shadowRoot!.append(look);
  return { host, draw: () => { phone.draw(); } };
}

/** 「[Opus 5.6] A row that is pressed.」 */
export function pressed(row: HTMLElement, label: string, does: () => void): HTMLElement {
  row.setAttribute('role', 'button');
  row.tabIndex = 0;
  row.setAttribute('aria-label', label);
  row.addEventListener('click', does);
  row.addEventListener('keydown', (ev) => { if (ev.key === 'Enter') does(); });
  return row;
}

export { createTable };
