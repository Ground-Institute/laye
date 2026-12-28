// "then what you could do is press your profile picture, and then from there you're supposed to see something about yourself."
// "I just want a normal U page."
// "You would think that there has to be a button on the you page that lets you log out. And another button brings you to a user specific settings element and sessions would be there"
//
// 「[Opus 5.6] The you page and its settings, as agreed on the artifact (https://claude.ai/artifact/XUczEkA8N7Nyiwzh2ziykV).」

import { deeper, type Level } from '@teranos/elements';
import { deletes } from './delete';
import { calm, createTable, drawn, EASE, el, mark, ms, pressed, rowsOf, type Rows } from './made';
import { LOCKED } from './locked';
import { onlyTheActive, shortened, type Session } from './sessions';

/** 「[Opus 5.6] Who laye has the person as. `connector` is root's own, and null for everybody else.」 */
export type You = {
  name: string;
  picture: string;
  level: string;
  identities: { provider: string; account: string }[];
  sessions: Session[];
  connector: boolean | null;
  deletable: boolean;
};

export type Yours = {
  /** 「[Opus 5.6] Undefined where laye did not say: what it said instead is shown already.」 */
  you(): Promise<You | undefined>;
  /** 「[Opus 5.6] Whether laye did it. What it said instead is shown already.」 */
  ends(key: string): Promise<boolean>;
  deletes(): Promise<boolean>;
  logOut(): void;
  /** 「[Opus 5.6] Opens an address outside the app.」 */
  goes(url: string): void;
  failed(doing: string, error: unknown): void;
};

const ADDS = `https://claude.ai/customize/connectors?${new URLSearchParams({
  modal: 'add-custom-connector', connectorName: 'Laye root', connectorUrl: 'https://laye.ground.institute/mcp/laye/root',
})}`;

/** 「[Opus 5.6] The person's own picture, or one of nobody where their account gave none.」 */
export function picture(from: string): Element {
  const size = LOCKED['who-size'];
  if (from) {
    const img = el('img');
    Object.assign(img, { src: from, alt: '', referrerPolicy: 'no-referrer', width: size, height: size });
    return img;
  }
  const svg = drawn('svg', { viewBox: '0 0 44 44', width: size, height: size, 'aria-hidden': 'true' });
  svg.append(
    drawn('rect', { width: 44, height: 44, fill: 'rgb(var(--page-ink) / 0.14)' }),
    drawn('circle', { cx: 22, cy: 17, r: 7.5, fill: 'rgb(var(--page-ink) / 0.6)' }),
    drawn('path', { d: 'M7 44a15 13 0 0 1 30 0z', fill: 'rgb(var(--page-ink) / 0.6)' }),
  );
  return svg;
}

export type YouPage = { opens(): void; shuts(): Promise<void> };

/** 「[Opus 5.6] The you page of whoever is signed in, over `into`, the screen it goes deeper from.」 */
export function youPage(into: HTMLElement, first: You, yours: Yours, looks: HTMLElement[]): YouPage {
  let you = first, inYou: Level | null = null, inSettings: Level | null = null;

  const about: Rows = rowsOf(() => [you.name, you.picture, you.identities, you.connector], (it) => {
    // "In a normal place, top left."
    const person = it.set(you.name, '');
    person.classList.add('person');
    person.firstElementChild!.prepend(picture(you.picture));
    // "why hide like data now from the identities?"
    const identities = you.identities.map(({ provider, account }) => {
      const row = it.set(account, '');
      row.firstElementChild!.prepend(...mark(provider));
      return row;
    });
    const cards = [it.card([person, ...identities])];
    if (you.connector !== null) {
      // "Like root connector not installed is on 2 lines."
      const row = it.set('root connector', you.connector ? 'installed' : 'not installed'), dot = el('span'), tone = you.connector ? 'green' : 'red';
      dot.style.cssText = `width:var(--dot-size);height:var(--dot-size);border-radius:50%;background:hsl(var(--${tone}-hue) var(--${tone}-much) var(--${tone}-light))`;
      row.lastElementChild!.append(dot);
      if (!you.connector) {
        row.lastElementChild!.append('+');
        pressed(row, 'root connector, not installed: add it', () => { yours.goes(ADDS); });
      }
      cards.push(it.card([row]));
    }
    cards.push(it.card([pressed(it.set('settings', '›'), 'settings', settings)]), it.card([pressed(it.set('log out', ''), 'log out', yours.logOut)]));
    return cards;
  });

  // "sessions would be there" "a user is allowed to log out a session from there"
  const set: Rows = rowsOf(() => [you.sessions, you.deletable], (it) => {
    const table = createTable('sessions', ['type', 'key', ''], you.sessions.map((one) => {
      const last = el('td');
      if (one.active) { last.className = 'active'; last.textContent = 'active'; } else {
        const out = el('button', '', 'log out');
        out.type = 'button';
        out.setAttribute('aria-label', `log out ${one.type} ${one.key.slice(-6)}`);
        out.addEventListener('click', () => { ends(one.key).catch((e) => { yours.failed('logging out a session', e); }); });
        last.append(out);
      }
      return { id: one.key, cells: [one.type, shortened(one.key), last] };
    }));
    const cards = [it.short({ key: 'sessions', name: 'sessions', number: String(you.sessions.length), inside: [table] })];
    // "the root account should it be deletable. I don't think so." 「[Opus 5.6] So it has no such row.」
    if (you.deletable) {
      const gone = it.set('delete account', '');
      gone.setAttribute('role', 'button');
      gone.classList.add('delete');
      if (onlyTheActive(you.sessions)) {
        gone.tabIndex = 0;
        gone.classList.add('held');
        deletes(gone, { looks, deletes: yours.deletes, failed: yours.failed, stands: () => { void inSettings?.out(); } });
      } else gone.setAttribute('aria-disabled', 'true');
      cards.push(it.card([gone]));
    }
    return cards;
  });

  let ending = false;
  async function ends(key: string) {
    if (ending) return;
    ending = true;
    try {
      if (!await yours.ends(key)) return;
      const root = set.host.shadowRoot!, all = () => [...root.querySelectorAll<HTMLElement>('tbody tr')];
      const row = all().find((one) => one.dataset.id === key), at = row ? all().indexOf(row) : -1, high = row?.offsetHeight ?? 0;
      await row?.animate([{ opacity: 1 }, { opacity: 0 }], { duration: calm() ? 0 : 120, fill: 'forwards' }).finished;
      you = { ...you, sessions: you.sessions.filter((one) => one.key !== key) };
      set.draw();
      // 「[Opus 5.6] What was under it slides up into its place.」
      const under = [...(at < 0 ? [] : all().slice(at)), root.querySelector('.delete')?.closest('.source')];
      for (const one of under) one?.animate([{ transform: `translateY(${high}px)` }, { transform: 'none' }], { duration: calm() ? 0 : 220, easing: EASE });
    } finally { ending = false; }
  }

  const again = async () => {
    const now = await yours.you();
    if (now) told(now);
  };
  const reads = () => { again().catch((e) => { yours.failed('reading who you are again', e); }); };

  function settings() {
    if (inSettings) return;
    const page = el('div', 'you');
    page.append(set.host);
    inSettings = deeper(into, page, { ms, onOut: () => { inSettings = null; } });
    reads();
  }

  function told(now: You) {
    you = now;
    about.draw();
    set.draw();
  }

  return {
    async shuts() {
      await inSettings?.out();
      await inYou?.out();
    },
    opens() {
      if (inYou) return;
      const page = el('div', 'you');
      page.append(about.host);
      inYou = deeper(into, page, { ms, onOut: () => { inYou = null; } });
      reads();
    },
  };
}
