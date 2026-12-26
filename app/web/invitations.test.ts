import { describe, expect, test } from 'bun:test';
import { DAYS, joinedByDay, rows, type Invitation } from './invitations';

const now = new Date(2026, 11, 26, 9, 0, 0);
const at = (daysAgo: number, hour = 12) => new Date(2026, 11, 26 - daysAgo, hour).getTime() / 1000;
const link = (number: number, state: string, more: Partial<Invitation> = {}): Invitation =>
  ({ id: `i${number}`, number, state, link: `https://laye.example/invite?invite=${number}`, created_at: number, ...more });

describe('Tim: a root opens laye', () => {
  test('the list is numbered in the order it was made, and says of each what became of it', () => {
    expect(rows([link(1, 'claimed'), link(2, 'expired'), link(3, 'open')])).toEqual([
      { number: '1', says: 'claimed' }, { number: '2', says: 'expired' },
      { number: '3', says: 'not claimed', link: 'https://laye.example/invite?invite=3' },
    ]);
  });

  test('a bar is how many joined that day, today last', () => {
    const days = joinedByDay([link(1, 'claimed', { claimed: [{ at: at(0, 8) }] }), link(2, 'claimed', { claimed: [{ at: at(2) }] })], now);
    expect(days).toHaveLength(DAYS);
    expect(days.slice(-3)).toEqual([1, 0, 1]);
  });
});

describe('Spike: the edges of a day and of a state', () => {
  test('midnight begins a day, and the second before it ends the one before', () => {
    const days = joinedByDay([link(1, 'claimed', { claimed: [{ at: at(0, 0) }] }), link(2, 'claimed', { claimed: [{ at: at(0, 0) - 1 }] })], now);
    expect(days.slice(-2)).toEqual([1, 1]);
  });

  test('who joined before the twenty days is in no bar', () => {
    const days = joinedByDay([link(1, 'claimed', { claimed: [{ at: at(20) }, { at: at(19) }] })], now);
    expect(days[0]).toBe(1);
    expect(days.reduce((a, b) => a + b)).toBe(1);
  });

  test('nobody yet, and nothing made yet', () => {
    expect(joinedByDay([], now)).toEqual(Array.from({ length: DAYS }, () => 0));
    expect(rows([])).toEqual([]);
  });

  test('one that was taken back is not listed, and a claimed or expired one has no link to show again', () => {
    expect(rows([link(1, 'cancelled'), link(2, 'expired'), link(3, 'claimed')]).map((row) => 'link' in row)).toEqual([false, false]);
  });
});

describe('Jenny: a laye with invitations from before they were numbered', () => {
  const byName: Invitation = { id: 'a', state: 'accepted', created_at: 1 };
  const kicked = link(2, 'kicked', { created_at: 5, claimed: [{ at: at(1) }] });

  test('one made for a name stands in its place with no number, and one put out since was claimed', () => {
    expect(rows([kicked, byName])).toEqual([{ number: '', says: 'claimed' }, { number: '2', says: 'claimed' }]);
  });

  test('a link for many counts everybody who came by it', () => {
    const many = link(3, 'open', { claimed: [{ at: at(1) }, { at: at(1) }, { at: at(0, 1) }] });
    expect(joinedByDay([many, kicked, byName], now).slice(-2)).toEqual([3, 1]);
  });
});
