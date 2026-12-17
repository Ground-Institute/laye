// "oh, but the idea is that we dont send to Sentry directly anymore, we send to QNTX"
// "and sacred error was supposed to centralise this."
//
// 「[Opus 5.5] The App's errors leave as sacred-error's report sends them: to the node first, Q's ix/sentry,」
// 「[Opus 5.5] kept as laye-app, and to Sentry only when the node does not take them and a DSN was built in」
// 「[Opus 5.5] (app/page.sh). They are sent as the page asks anything, by Tauri's http (capabilities/default.json),」
// 「[Opus 5.5] as QNTX-Web's ts/leave.ts starts its own.」

import { createTransport } from '@sentry/browser';
import { report, type Reporting } from 'sacred-error/report';

declare const LAYE_BUILT: string;
declare const LAYE_APP_SENTRY_DSN: string;

/** 「[Opus 5.5] Which laye this page is: its commit, and when it was built (app/page.sh).」 */
export const BUILT = LAYE_BUILT;

const NODE = 'https://laye-app' + String.fromCharCode(64) + 'api.q.sbvh.nl/ix/sentry/1';

type Asking = { http?: { fetch: typeof fetch } };
const ask: typeof fetch =
  (window as unknown as { __TAURI__?: Asking }).__TAURI__?.http?.fetch ?? window.fetch.bind(window);

const sending: NonNullable<Reporting['transport']> = (options) =>
  createTransport(options, async (request) => {
    const answered = await ask(options.url, { method: 'POST', body: request.body as BodyInit, headers: options.headers });
    await answered.text().catch(() => '');
    return {
      statusCode: answered.status,
      headers: {
        'x-sentry-rate-limits': answered.headers.get('X-Sentry-Rate-Limits'),
        'retry-after': answered.headers.get('Retry-After'),
      },
    };
  });

report({ node: NODE, dsn: LAYE_APP_SENTRY_DSN, release: LAYE_BUILT, environment: 'laye app', transport: sending });
