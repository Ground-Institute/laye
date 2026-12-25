#!/usr/bin/env bash
# "and i would prefer it greatly if we just used typescript primarily"
# "just because there is wasm-bindgen, doesnt mean we a re a js shop"
#
# 「[Opus 5.5] The page, from its TypeScript (web/*.ts), by bun: web/laye.js, and web/asked.js that CI's」
# 「[Opus 5.5] ci/asked.html draws the question with. sacred-error and Sentry's browser SDK are the packages」
# 「[Opus 5.5] package.json pins, as bun.lock has them.」
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
# 「[Opus 5.5] The bun on PATH, else nix's, as scene.sh takes wasm-bindgen.」
bun=(bun)
if ! command -v bun >/dev/null 2>&1; then
  bun=(nix shell "github:NixOS/nixpkgs/nixos-unstable#bun" --command bun)
fi
cd "$here"
"${bun[@]}" install --frozen-lockfile
"${bun[@]}" x tsc --noEmit
# "and that screenshot should be all the proof i need in order to continue"
# 「[Opus 5.5] Which laye the page is, said on every Error it draws and every one that leaves: its commit,」
# 「[Opus 5.5] and when it was built. LAYE_APP_SENTRY_DSN, where the App's errors go when the node does not」
# 「[Opus 5.5] take them; none, the node alone.」
built="laye $(git rev-parse --short=12 HEAD 2>/dev/null || echo 'no commit'), built $(date -u +%Y-%m-%dT%H:%MZ)"
# "and i want to shed bevy"
# 「[Opus 5.6] LAYE_SCENE=false is a page with no scene, laye App's. LAYE_AT and LAYE_CEREMONY are the laye」
# 「[Opus 5.6] and the ceremony the page asks: laye's own, or the ones on this machine it is walked against.」
quoted() { printf '%s' "$1" | python3 -c 'import json,sys; print(json.dumps(sys.stdin.read()))'; }
"${bun[@]}" build web/laye.ts web/asked.ts --format esm --target browser --outdir web \
  --external './scene/laye_scene.js' \
  --define "LAYE_AT=$(quoted "${LAYE_AT:-https://laye.ground.institute}")" \
  --define "LAYE_CEREMONY=$(quoted "${LAYE_CEREMONY:-https://api.q.sbvh.nl}")" \
  --define "LAYE_SCENE=${LAYE_SCENE:-true}" \
  --define "LAYE_BUILT=$(quoted "$built")" \
  --define "LAYE_APP_SENTRY_DSN=$(quoted "${LAYE_APP_SENTRY_DSN:-}")"
echo "page.sh: web/laye.js and web/asked.js, $built"
