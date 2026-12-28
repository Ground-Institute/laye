import { describe, expect, test } from 'bun:test';
import { onlyTheActive, shortened, type Session } from './sessions';

const one = (key: string, active = false): Session => ({ key, type: 'browser', active });

describe('Tim: his sessions', () => {
  test('a key is said as short as a row has room for', () => {
    expect(shortened('did:key:z6Mkutz8H9BWp4fuomWZ1hp8FUp5fJfG1j5jwtnRx7RBNAN8')).toBe('z6Mkutz8…RBNAN8');
  });
  test('the account can be deleted once the active session is the only one', () => {
    expect(onlyTheActive([one('a', true), one('b')])).toBe(false);
    expect(onlyTheActive([one('a', true)])).toBe(true);
  });
});

describe('Spike: what laye may say', () => {
  test('a key that is short already is said whole', () => {
    expect(shortened('did:key:z6Mk')).toBe('z6Mk');
  });
  test('another session is left where laye knows none to be active', () => {
    expect(onlyTheActive([one('a')])).toBe(false);
  });
});
