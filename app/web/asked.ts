// "it arrives to me on my phone / via laye / as a live activity / and i answer from my phone"
// "and it should be A2UI native as well"
// "just dont use elements"
//
// 「[Opus 5.5] The question laye answers at /api/laye/asked/<did>/<id>, drawn from its A2UI 1.0 (laye」
// 「[Opus 5.5] island.rs, asked_surface): the basic catalog's Text, Row, Column, ChoicePicker, TextField and」
// 「[Opus 5.5] Button, which are all it says. A press is A2UI's action, as laye's island.rs action reads it.」

export type Json = null | boolean | number | string | Json[] | { [key: string]: Json };
type Said = { [key: string]: Json };

/** 「[Opus 5.5] A2UI's action, as a client sends it.」 */
export type Action = {
  name: string;
  surfaceId: string;
  sourceComponentId: string;
  timestamp: string;
  context: { [key: string]: Json };
};

const isSaid = (v: unknown): v is Said => typeof v === 'object' && v !== null && !Array.isArray(v);

/** 「[Opus 5.5] What a surface says that it cannot be drawn by: thrown, so the page draws it as its failure.」 */
class Undrawn extends Error {
  constructor(message: string) {
    super(message);
    this.name = 'Undrawn';
  }
}

/** 「[Opus 5.5] A JSON pointer's place in the data model: /own, /picked.」 */
const steps = (path: string) => path.split('/').slice(1).map((s) => s.replaceAll('~1', '/').replaceAll('~0', '~'));

function read(data: Said, path: string): Json | undefined {
  let at: Json | undefined = data;
  for (const step of steps(path)) at = isSaid(at) ? at[step] : Array.isArray(at) ? at[Number(step)] : undefined;
  return at;
}

function write(data: Said, path: string, value: Json): void {
  const all = steps(path);
  const last = all.pop();
  if (last === undefined) throw new Undrawn(`${path} names no place in the data model`);
  let at: Said = data;
  for (const step of all) {
    const next = at[step];
    if (!isSaid(next)) throw new Undrawn(`${path} goes through ${step}, which holds no object`);
    at = next;
  }
  at[last] = value;
}

/** 「[Opus 5.5] A bound value: what it says, or what its @path holds.」 */
const valueOf = (said: Json | undefined, data: Said): Json | undefined =>
  isSaid(said) && typeof said['@path'] === 'string' ? read(data, said['@path']) : said;

const pathOf = (said: Json | undefined): string | null =>
  isSaid(said) && typeof said['@path'] === 'string' ? said['@path'] : null;

const words = (said: Json | undefined, data: Said): string => {
  const v = valueOf(said, data);
  return v === undefined || v === null ? '' : String(v);
};

/** 「[Opus 5.5] The surface A2UI's createSurface says, drawn, and what its presses send.」 */
export function drawAsked(messages: Json[], onAction: (action: Action) => Promise<void>): HTMLElement {
  const created = messages.map((m) => (isSaid(m) ? m.createSurface : undefined)).find(isSaid);
  if (!created) throw new Undrawn('laye said no createSurface for the question');
  const surfaceId = String(created.surfaceId ?? '');
  const components = new Map<string, Said>();
  for (const c of Array.isArray(created.components) ? created.components : []) {
    if (isSaid(c) && typeof c.id === 'string') components.set(c.id, c);
  }
  const data: Said = isSaid(created.dataModel) ? structuredClone(created.dataModel) : {};
  const readers: Array<() => void> = [];
  const heard = () => readers.forEach((r) => r());

  const action = (said: Json | undefined, componentId: string): Action => {
    const event = isSaid(said) && isSaid(said.event) ? said.event : null;
    if (!event) throw new Undrawn(`${componentId}'s action is no event`);
    const context: { [key: string]: Json } = {};
    for (const [key, v] of Object.entries(isSaid(event.context) ? event.context : {})) {
      context[key] = structuredClone(valueOf(v, data) ?? null);
    }
    return { name: String(event.name), surfaceId, sourceComponentId: componentId, timestamp: new Date().toISOString(), context };
  };

  const drawn = (id: string, holding: Set<string>): HTMLElement => {
    const c = components.get(id);
    if (!c) throw new Undrawn(`${id} was not said`);
    if (holding.has(id)) throw new Undrawn(`${id} holds itself`);
    const held = new Set(holding).add(id);
    const node = document.createElement('div');
    node.dataset.surfaceComponent = id;
    switch (c.component) {
      case 'Text': {
        if (c.variant === 'caption') node.className = 'caption';
        const say = () => { node.textContent = words(c.text, data); };
        say();
        readers.push(say);
        return node;
      }
      case 'Row':
      case 'Column': {
        node.className = c.component === 'Row' ? 'row' : 'column';
        if (typeof c.justify === 'string') node.dataset.justify = c.justify;
        for (const child of Array.isArray(c.children) ? c.children : []) node.append(drawn(String(child), held));
        return node;
      }
      case 'ChoicePicker': {
        const many = c.variant !== 'mutuallyExclusive';
        const path = pathOf(c.value);
        if (path === null) throw new Undrawn(`${id} keeps what is picked nowhere: its value has no @path`);
        const chosen = () => {
          const v = read(data, path);
          return Array.isArray(v) ? v.map(String) : [];
        };
        node.setAttribute('role', 'group');
        const presses: HTMLButtonElement[] = [];
        for (const option of Array.isArray(c.options) ? c.options : []) {
          if (!isSaid(option) || typeof option.value !== 'string') continue;
          const value = option.value;
          const press = document.createElement('button');
          press.type = 'button';
          press.dataset.option = value;
          press.textContent = words(option.label, data);
          press.addEventListener('click', () => {
            const are = chosen();
            write(data, path, !many ? [value] : are.includes(value) ? are.filter((v) => v !== value) : [...are, value]);
            heard();
          });
          presses.push(press);
          node.append(press);
        }
        const mark = () => {
          const are = chosen();
          for (const press of presses) press.setAttribute('aria-pressed', String(are.includes(press.dataset.option ?? '')));
        };
        mark();
        readers.push(mark);
        return node;
      }
      case 'TextField': {
        const path = pathOf(c.value);
        if (path === null) throw new Undrawn(`${id} keeps what is written nowhere: its value has no @path`);
        const label = document.createElement('label');
        const input = document.createElement('input');
        input.type = 'text';
        input.id = `asked-${id}`;
        label.htmlFor = input.id;
        label.textContent = words(c.label, data);
        if (c.placeholder !== undefined) input.placeholder = words(c.placeholder, data);
        input.value = words(c.value, data);
        input.addEventListener('input', () => { write(data, path, input.value); });
        node.append(label, input);
        return node;
      }
      case 'Button': {
        const child = components.get(String(c.child));
        if (!child || child.component !== 'Text') throw new Undrawn(`${id} says itself by ${String(c.child)}, which is no Text`);
        const press = document.createElement('button');
        press.type = 'button';
        press.textContent = words(child.text, data);
        press.addEventListener('click', async () => {
          press.disabled = true;
          try {
            await onAction(action(c.action, id));
          } finally {
            press.disabled = false;
          }
        });
        node.append(press);
        return node;
      }
      default:
        throw new Undrawn(`${String(c.component)} is not drawn by laye's App`);
    }
  };

  const root = drawn('root', new Set());
  root.dataset.surface = surfaceId;
  return root;
}
