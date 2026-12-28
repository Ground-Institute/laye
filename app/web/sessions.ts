// "You would think that a user is allowed to log out a session from there"

/** 「[Opus 5.6] A key that is signed in, as laye tells it (laye-front you.rs).」 */
export type Session = { key: string; type: 'device' | 'browser'; active: boolean };

/** 「[Opus 5.6] A did:key as a row has room for it.」 */
export function shortened(key: string): string {
  const said = key.replace(/^did:key:/, '');
  return said.length > 16 ? `${said.slice(0, 8)}…${said.slice(-6)}` : said;
}

/** "once all sessions but the active session isn’t active anymore, that’s when a grayed out button “delete account” would be be clickable" */
export const onlyTheActive = (sessions: readonly Session[]) => sessions.every((one) => one.active);
