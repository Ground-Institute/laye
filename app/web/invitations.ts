// "number them sequentially"
//
// 「[Opus 5.6] What laye answers a root of its invitations (laye-front issuer.rs, invitations), read into what the root's screens show.」

/** 「[Opus 5.6] An invitation, as laye tells it. Times are seconds.」 */
export type Invitation = {
  id: string;
  state: string;
  number?: number;
  link?: string;
  created_at: number;
  claimed?: { at: number }[];
};

export type Row = { number: string; says: 'claimed' | 'not claimed' | 'expired'; link?: string };

const SAYS: { [state: string]: Row['says'] | undefined } = {
  open: 'not claimed', expired: 'expired',
  // 「[Opus 5.6] Somebody let in by name, a link whose every place is taken, and somebody let in and put out since: it was claimed.」
  claimed: 'claimed', accepted: 'claimed', full: 'claimed', kicked: 'claimed',
  // 「[Opus 5.6] One that was taken back is in no list: `cancelled` has no word here.」
};

/** 「[Opus 5.6] The list, in the order they were made. Only one that can still be claimed has a link to show again.」 */
export function rows(all: readonly Invitation[]): Row[] {
  return [...all].sort((a, b) => a.created_at - b.created_at || (a.number ?? 0) - (b.number ?? 0)).flatMap((one) => {
    const says = SAYS[one.state];
    if (!says) return [];
    return [{ number: one.number === undefined ? '' : String(one.number), says, ...(says === 'not claimed' && one.link ? { link: one.link } : {}) }];
  });
}

export const DAYS = 20;

/** 「[Opus 5.6] How many joined on each of the last 20 days, today last: days as the phone has them. laye keeps no day of somebody it let in by name.」 */
export function joinedByDay(all: readonly Invitation[], now: Date): number[] {
  const days = Array.from({ length: DAYS }, () => 0);
  const starts = days.map((_, i) => new Date(now.getFullYear(), now.getMonth(), now.getDate() - (DAYS - 1 - i)).getTime());
  for (const { at } of all.flatMap((one) => one.claimed ?? [])) {
    const day = starts.findLastIndex((start) => at * 1000 >= start);
    if (day >= 0) days[day]!++;
  }
  return days;
}
