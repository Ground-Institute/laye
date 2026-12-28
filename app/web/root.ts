// "for the Laye root console, I did check it out. And I think it gets a go."
// "So yeah, I think we need to like just go for this essentially."
//
// 「[Opus 5.6] What somebody sees in laye: the word, and for the person who administers laye the card joined, with the invitations in it, each」
// 「[Opus 5.6] with its QR code; the menu under it all, with their picture, which leads to the you page (you.ts). Somebody who is not signed in」
// 「[Opus 5.6] sees the word and each way to sign in. As agreed on the artifact (https://claude.ai/artifact/XUczEkA8N7Nyiwzh2ziykV), its numbers」
// 「[Opus 5.6] in locked.ts and its look in root.css. The card, the levels, the swipe out of each, the menu, the rows and the tables are elements'.」

import { cardFrom, deeper, gapAt, menuFrom, sizeText } from '@teranos/elements';
import qrcode from 'qrcode-generator';
import { joinedByDay, rows, type Invitation } from './invitations';
import { LOCKED, wearLocked } from './locked';
import { createTable, drawn, el, fades, mark, ms, pressed, rowsOf, square } from './made';
import { mistIn, type Mist } from './mist';
import { picture, youPage, type You, type Yours } from './you';

/** 「[Opus 5.6] What only the person who administers laye asks of it. Undefined where laye did not say: what it said instead is shown already.」 */
export type Roots = {
  /** 「[Opus 5.6] Every invitation laye holds.」 */
  all(): Promise<Invitation[] | undefined>;
  /** 「[Opus 5.6] One more, for one person.」 */
  make(): Promise<Invitation | undefined>;
};

export type Person = Yours & { roots?: Roots };

/** 「[Opus 5.6] What stands on the screen, and takes it away again.」 */
export type Stands = { gone(): Promise<void> };

/** 「[Opus 5.6] The dark is one for as long as the app is open, and holds its lines back around the word that stands.」 */
let dark: { canvas: HTMLCanvasElement; mist: Mist } | null = null;
let word: HTMLElement;

function screen(failed: Yours['failed']): { home: HTMLElement; dark: { canvas: HTMLCanvasElement; mist: Mist } } {
  const home = el('section', 'root');
  word = el('h1', 'word', 'laye');
  home.append(word);
  if (!dark) {
    wearLocked(document.documentElement.style);
    const canvas = el('canvas', 'dark');
    canvas.setAttribute('aria-hidden', 'true');
    document.body.prepend(canvas);
    document.documentElement.classList.add('is-root');
    // 「[Opus 5.6] The light rests where it does on the artifact: at the top, in the middle, under the word.」
    dark = { canvas, mist: mistIn(canvas, () => ({ x: window.innerWidth / 2 + 0.5, y: 58.5 }), () => [word], (e) => { failed('drawing the mist', e); }) };
  }
  dark.canvas.after(home);
  return { home, dark };
}

async function leaves(home: HTMLElement): Promise<void> {
  await fades(home, 1, 0, ms);
  home.remove();
}

export type Way = { id: string; label: string; does: () => void };

/** 「[Opus 5.6] Somebody who is not signed in: laye's name, and each way in.」 */
export function doorStands(ways: readonly Way[], failed: Yours['failed']): Stands {
  const { home } = screen(failed);
  const list = rowsOf(() => ways.length, (it) => [it.card(ways.map(({ id, label, does }) => {
    const row = pressed(it.set(`Sign in with ${label}`, ''), `Sign in with ${label}`, does);
    row.firstElementChild!.prepend(...mark(id));
    return row;
  }))]);
  home.classList.add('door');
  home.append(list.host);
  list.draw();
  return { gone: () => leaves(home) };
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


/** 「[Opus 5.6] The card joined, and the invitations in it.」 */
function joinedCard(home: HTMLElement, first: Invitation[], roots: Roots, mist: Mist, failed: Yours['failed']) {
  let all = first;
  const chart = drawn('svg', { class: 'bars', preserveAspectRatio: 'none', role: 'img', 'aria-label': 'Who joined on each of the last 20 days' });
  // "the like first row isn't like really explaining what is like in it? It's not a table."
  const list = rowsOf(() => rows(all), (it) => {
    const each = rows(all), table = createTable('invitations', ['invitation', 'status'], each.map(({ number, says, link }) => (
      { id: number, cells: [number, says], ...(link ? { onPress: () => { into(link, false); } } : {}) }
    )));
    for (const { number, link } of each) if (link) {
      const row = table.querySelector<HTMLElement>(`tbody tr[data-id="${number}"]`)!;
      row.tabIndex = 0;
      row.setAttribute('aria-label', `Invitation ${number}, not claimed: show its QR code`);
      row.addEventListener('keydown', (ev) => { if (ev.key === 'Enter') into(link, false); });
    }
    return each.length ? [it.card([table])] : [];
  });
  const show = () => {
    bars(chart, joinedByDay(all, new Date()));
    list.draw();
  };
  const again = async () => {
    const now = await roots.all();
    if (now) { all = now; show(); }
  };
  const reads = () => { again().catch((e) => { failed('reading the invitations again', e); }); };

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
        const made = await roots.make();
        if (!made?.link) return;
        all = [...all, made];
        mist.pressed(1600);
        into(made.link, true);
        setTimeout(show, ms);   // 「[Opus 5.6] It stands in the list once the list is out of sight.」
      });
      making.classList.add('making');
      held.append(making, list.host);
      return held;
    },
  });
  const into = (link: string, fresh: boolean) => { deeper(card.body, invitation(link, fresh), { ms }); };
  let grown = 0;
  card.onGrown((part) => {
    // 「[Opus 5.6] Nobody is told when one is claimed: it is seen the next time the list is opened, so it is read again then.」
    if (grown === 0 && part > 0) reads();
    grown = part;
    home.style.opacity = String(1 - part);
  });
  show();
  home.append(card.element);
  return { reads };
}

/** 「[Opus 5.6] Whoever laye let in: their screens, over the page. Undefined where laye did not say who they are, or, to a root, its」 
 *  「[Opus 5.6] invitations.」 */
export async function personStands(person: Person): Promise<Stands | undefined> {
  const [you, all] = await Promise.all([person.you(), person.roots?.all()]);
  if (!you || (person.roots && !all)) return undefined;

  const { home, dark: { canvas, mist } } = screen(person.failed);
  const joined = person.roots && all ? joinedCard(home, all, person.roots, mist, person.failed) : undefined;

  // "a tiny green dot by your picture" "if it is not connected yet, it's like a tiny red dot." "Top right from your profile picture."
  const head = el('div'), press = el('button', 'you-press'), dot = el('span', 'tiny');
  press.type = 'button';
  press.dataset.ownBox = '';
  press.setAttribute('aria-label', 'you');
  const wears = (now: You) => {
    press.replaceChildren(picture(now.picture), ...(now.connector === null ? [] : [dot]));
    dot.classList.toggle('green', now.connector === true);
  };
  wears(you);
  const page = youPage(home, you, {
    ...person,
    async you() {
      const now = await person.you();
      if (now) wears(now);
      return now;
    },
  }, [canvas, home]);
  head.append(press);
  const menu = menuFrom({ id: 'menu', label: 'the menu', className: 'menu', head, rows: [] });
  press.addEventListener('click', () => { menu.shut(); page.opens(); });

  const seen = () => { if (document.visibilityState === 'visible') joined?.reads(); };
  document.addEventListener('visibilitychange', seen);
  return {
    async gone() {
      document.removeEventListener('visibilitychange', seen);
      menu.gone();
      await fades(home, 1, 0, ms);
      await page.shuts();
      home.remove();
    },
  };
}
