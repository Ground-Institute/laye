// "for the Laye root console, I did check it out. And I think it gets a go."
//
// 「[Opus 5.6] What the person who administers laye sees: the word, the card joined, and in it the invitations, each with its QR code; the」
// 「[Opus 5.6] menu under it all. As agreed on the artifact (https://claude.ai/artifact/QkbYbreY5KfL6CVzFzuL4x), its numbers in locked.ts and」
// 「[Opus 5.6] its look in root.css. The card, the level in it, the swipe out of each and the menu are teranos/elements'.」

import { cardFrom, deeper, gapAt, menuFrom, pressFrom, sizeText } from '@teranos/elements';
import qrcode from 'qrcode-generator';
import { joinedByDay, rows, type Invitation } from './invitations';
import { LOCKED, wearLocked } from './locked';
import { mistIn } from './mist';

export type Root = {
  /** 「[Opus 5.6] Every invitation laye holds. Undefined where laye did not say: what it said instead is shown already.」 */
  all(): Promise<Invitation[] | undefined>;
  /** 「[Opus 5.6] One more, for one person. Undefined as above.」 */
  make(): Promise<Invitation | undefined>;
  /** 「[Opus 5.6] The person's own picture, as Google gave it.」 */
  picture?: string;
  failed(doing: string, error: unknown): void;
};

const SVG = 'http://www.w3.org/2000/svg';
const ms = 1000 * LOCKED.slide;

function el(tag: string, kind = '', text?: string): HTMLElement {
  const made = document.createElement(tag);
  if (kind) made.className = kind;
  if (text !== undefined) made.textContent = text;
  return made;
}

function drawn(tag: string, says: { [name: string]: string | number }): SVGElement {
  const made = document.createElementNS(SVG, tag);
  for (const [name, value] of Object.entries(says)) made.setAttribute(name, String(value));
  return made;
}

const DRAWN = {
  // "we need like some kind of a QR code pictogram" 「[Opus 5.6] Lucide's qr-code (https://lucide.dev, ISC), as one path.」
  qr: 'M4 3h3a1 1 0 0 1 1 1v3a1 1 0 0 1-1 1h-3a1 1 0 0 1-1-1v-3a1 1 0 0 1 1-1zM17 3h3a1 1 0 0 1 1 1v3a1 1 0 0 1-1 1h-3a1 1 0 0 1-1-1v-3a1 1 0 0 1 1-1zM4 16h3a1 1 0 0 1 1 1v3a1 1 0 0 1-1 1h-3a1 1 0 0 1-1-1v-3a1 1 0 0 1 1-1zM21 16h-3a2 2 0 0 0-2 2v3M21 21v.01M12 7v3a2 2 0 0 1-2 2H7M3 12h.01M12 3h.01M12 16v.01M16 12h1M21 12v.01M12 21v-1',
  send: 'M12 15V3M7.5 7.5 12 3l4.5 4.5M5 12v7a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2v-7',
  copy: 'M9 9h10a1 1 0 0 1 1 1v10a1 1 0 0 1-1 1H9a1 1 0 0 1-1-1V10a1 1 0 0 1 1-1zM5 15H4a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1h10a1 1 0 0 1 1 1v1',
};

/** "The top left button will be a square button." 「[Opus 5.6] A square press of elements', wearing a line drawing.」 */
function square(drawing: keyof typeof DRAWN, title: string, does: () => void | Promise<void>): HTMLElement {
  const mark = drawn('svg', { viewBox: '0 0 24 24', fill: 'none', stroke: 'currentColor', 'stroke-linecap': 'round', 'stroke-linejoin': 'round', 'aria-hidden': 'true' }) as SVGSVGElement;
  mark.append(drawn('path', { d: DRAWN[drawing] }));
  const place = el('div', 'square');
  place.append(pressFrom({ id: `laye-${drawing}`, title, square: true, mark, does }).element);
  return place;
}

// 「[Opus 5.6] The bars are one drawing, in the room the card has for them; on the screen the same drawing is wider.」
function bars(chart: SVGElement, days: readonly number[]) {
  const wide = LOCKED['card-wide'] - 2 * LOCKED['card-room'] - 2 * LOCKED['card-weight'], tall = LOCKED['bar-tall'], gap = LOCKED['bar-gap'];
  const one = (wide - gap * (days.length - 1)) / days.length, most = Math.max(...days), none = LOCKED['bar-none-tall'];
  chart.setAttribute('viewBox', `0 0 ${wide} ${tall}`);
  chart.replaceChildren(...days.map((many, i) => {
    const height = many ? Math.max(none, tall * many / most) : none;
    const bar = drawn('rect', { x: i * (one + gap), y: tall - height, width: one, height, rx: Math.min(LOCKED['bar-round'], one / 2, height / 2) });
    if (!many) bar.setAttribute('class', 'none');
    return bar;
  }));
}

/** 「[Opus 5.6] An invitation: its QR code, and under it the square that sends it and the one that copies its URL.」 */
function invitation(link: string, fresh: boolean): HTMLElement {
  const code = qrcode(0, 'M');
  code.addData(link);
  code.make();
  const many = code.getModuleCount();
  let d = '';
  for (let y = 0; y < many; y++) for (let x = 0; x < many; x++) if (code.isDark(y, x)) d += `M${x} ${y}h1v1h-1z`;
  const svg = drawn('svg', { viewBox: `0 0 ${many} ${many}`, role: 'img', 'aria-label': 'The invitation as a QR code', 'shape-rendering': 'crispEdges' });
  svg.append(drawn('path', { d, fill: '#050608' }));
  const page = el('div', 'invitation'), qr = el('div', fresh ? 'qr new' : 'qr'), ways = el('div', 'ways');
  qr.append(svg);
  ways.append(
    square('send', 'Send the invitation', async () => {
      // 「[Opus 5.6] Closing the phone's own sheet sends nothing, and is no failure.」
      try { await navigator.share({ url: link }); } catch (e) { if ((e as Error).name !== 'AbortError') throw e; }
    }),
    square('copy', 'Copy its URL', () => navigator.clipboard.writeText(link)),
  );
  page.append(qr, ways);
  return page;
}

/** 「[Opus 5.6] The menu's head: the person's own picture, from Google, as QNTX-Web has it.」 */
function who(picture?: string): HTMLElement {
  const head = el('div');
  if (picture) {
    const img = document.createElement('img');
    Object.assign(img, { className: 'who', src: picture, alt: 'you', referrerPolicy: 'no-referrer' });
    head.append(img);
  }
  return head;
}

/** 「[Opus 5.6] Draws the root's screens over the page, once laye said its invitations. True where they stand.」 */
export async function rootStands(root: Root): Promise<boolean> {
  let all = await root.all();
  if (!all) return false;

  wearLocked(document.documentElement.style);
  const dark = document.createElement('canvas'), home = el('section', 'root'), word = el('h1', 'word', 'laye');
  dark.className = 'dark';
  dark.setAttribute('aria-hidden', 'true');
  home.append(word);

  const chart = drawn('svg', { class: 'bars', preserveAspectRatio: 'none', role: 'img', 'aria-label': 'Who joined on each of the last 20 days' });
  const list = el('div', 'list');
  const show = () => {
    bars(chart, joinedByDay(all!, new Date()));
    list.replaceChildren(...rows(all!).map(({ number, says, link }) => {
      const row = el(link ? 'button' : 'div', 'inv');
      gapAt(row, 'lg');
      sizeText(row, 'lg');
      row.append(el('span', 'n', number), el('span', '', says));
      if (link) {
        (row as HTMLButtonElement).type = 'button';
        row.dataset.ownBox = '';
        row.addEventListener('click', () => into(link, false));
      }
      return row;
    }));
  };
  const again = async () => {
    const now = await root.all();
    if (now) { all = now; show(); }
  };

  const card = cardFrom({
    id: 'joined', title: 'joined', className: 'card', ms,
    face: () => {
      const face = el('div', 'face'), says = el('h3', '', 'joined');
      gapAt(face, 'lg');
      sizeText(says, 'lg');
      face.append(says, chart);
      return face;
    },
    renderContent: () => {
      const held = el('div', 'held'), making = square('qr', 'Make an invitation', async () => {
        const made = await root.make();
        if (!made?.link) return;
        all = [...all!, made];
        mist.pressed(1600);
        into(made.link, true);
        setTimeout(show, ms);   // 「[Opus 5.6] It stands in the list once the list is out of sight.」
      });
      making.classList.add('making');
      held.append(making, list);
      return held;
    },
  });
  const into = (link: string, fresh: boolean) => { deeper(card.body, invitation(link, fresh), { ms }); };
  let grown = 0;
  card.onGrown((part) => {
    // 「[Opus 5.6] Nobody is told when one is claimed: it is seen the next time the list is opened, so it is read again then.」
    if (grown === 0 && part > 0) again().catch((e) => root.failed('reading the invitations again', e));
    grown = part;
    home.style.opacity = String(1 - part);
  });
  show();
  home.append(card.element);
  document.body.prepend(dark, home);
  document.documentElement.classList.add('is-root');
  menuFrom({ id: 'menu', label: 'the menu', className: 'menu', head: who(root.picture), rows: [] });
  document.addEventListener('visibilitychange', () => {
    if (document.visibilityState === 'visible') again().catch((e) => root.failed('reading the invitations again', e));
  });

  // 「[Opus 5.6] The light rests where it does on the artifact: at the top, in the middle, under the word.」
  const mist = mistIn(dark, () => ({ x: window.innerWidth / 2 + 0.5, y: 58.5 }), () => [word], (e) => root.failed('drawing the mist', e));
  return true;
}
