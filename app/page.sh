#!/usr/bin/env bash
# "and i would prefer it greatly if we just used typescript primarily"
# "just because there is wasm-bindgen, doesnt mean we a re a js shop"
#
# 「[Opus 5.6] The page, from its TypeScript (web/*.ts), by bun: web/laye.js, and web/asked.js and web/root.js that CI's」
# 「[Opus 5.6] ci/asked.html and ci/root.html draw the question and the root's screens with. sacred-error and Sentry's browser SDK are the packages」
# 「[Opus 5.5] package.json pins, as bun.lock has them.」
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
# 「[Fable 5.2] The bun on PATH, else nix's.」
bun=(bun)
if ! command -v bun >/dev/null 2>&1; then
  bun=(nix shell "github:NixOS/nixpkgs/nixos-unstable#bun" --command bun)
fi
cd "$here"
"${bun[@]}" install --frozen-lockfile
"${bun[@]}" x tsc --noEmit
"${bun[@]}" test web
# "and that screenshot should be all the proof i need in order to continue"
# 「[Opus 5.5] Which laye the page is, said on every Error it draws and every one that leaves: its commit,」
# 「[Opus 5.5] and when it was built. LAYE_APP_SENTRY_DSN, where the App's errors go when the node does not」
# 「[Opus 5.5] take them; none, the node alone.」
built="laye $(git rev-parse --short=12 HEAD 2>/dev/null || echo 'no commit'), built $(date -u +%Y-%m-%dT%H:%MZ)"
# 「[Fable 5.2] LAYE_AT and LAYE_CEREMONY are the laye and the ceremony the page asks: laye's own, or the」
# 「[Fable 5.2] ones on this machine it is walked against.」
quoted() { printf '%s' "$1" | python3 -c 'import json,sys; print(json.dumps(sys.stdin.read()))'; }
"${bun[@]}" build web/laye.ts web/asked.ts web/root.ts --format esm --target browser --outdir web \
  --define "LAYE_AT=$(quoted "${LAYE_AT:-https://laye.ground.institute}")" \
  --define "LAYE_CEREMONY=$(quoted "${LAYE_CEREMONY:-https://api.q.sbvh.nl}")" \
  --define "LAYE_BUILT=$(quoted "$built")" \
  --define "LAYE_APP_SENTRY_DSN=$(quoted "${LAYE_APP_SENTRY_DSN:-}")"
echo "page.sh: web/laye.js, web/asked.js and web/root.js, $built"
