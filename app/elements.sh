#!/usr/bin/env bash
# "i see the island as a way to open the App and decide in the App via its own element"
# "and it should be A2UI native as well"
#
# 「[Opus 5.5] @teranos/elements' surface (content/surface.ts), built into the page at web/elements/: what draws the」
# 「[Opus 5.5] question laye answers at /api/laye/asked/<did>/<id>, as A2UI's basic catalog says it. One ESM file, by bun.」
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
rev=084963c7342f75102284edd645e47d39330b958c
# 「[Opus 5.5] The bun on PATH, else nix's, as scene.sh takes wasm-bindgen.」
bun=(bun)
if ! command -v bun >/dev/null 2>&1; then
  bun=(nix shell "github:NixOS/nixpkgs/nixos-unstable#bun" --command bun)
fi
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
curl --fail --silent --show-error --location \
  "https://codeload.github.com/teranos/elements/tar.gz/$rev" | tar -xz -C "$work" --strip-components=1
mkdir -p "$here/web/elements"
"${bun[@]}" build "$work/content/surface.ts" --format esm --target browser --outfile "$here/web/elements/surface.js"
echo "elements.sh: web/elements/surface.js from teranos/elements $rev"
