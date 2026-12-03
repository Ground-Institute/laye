#!/usr/bin/env bash
# "and pressing it sould open up the bigger one on the laye app. the bigger expanded full callchain error"
#
# 「[Opus 5.5] sacred-error's TypeScript half and its one render, built into the page at web/sacred-error/:」
# 「[Opus 5.5] its src/error.ts and src/element.ts at the commit laye pins in Cargo.toml, types taken out by node (its transform: error.ts has a parameter property).」
# 「[Opus 5.5] The page receives an Error the island opens with it and draws it, as QNTX-Web draws one.」
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
root="$(dirname "$here")"
rev=$(sed -n 's/^sacred-error = .*rev = "\([0-9a-f]*\)".*/\1/p' "$root/Cargo.toml")
[ -n "$rev" ] || { echo "sacred-error.sh: Cargo.toml pins no sacred-error rev" >&2; exit 1; }
# 「[Opus 5.5] The node on PATH when it can take types out (22.13 and after), else nix's, as scene.sh」
# 「[Opus 5.5] takes wasm-bindgen.」
node=(node)
if ! node -e 'process.exit(typeof require("node:module").stripTypeScriptTypes === "function" ? 0 : 1)' 2>/dev/null; then
  node=(nix shell "github:NixOS/nixpkgs/nixos-unstable#nodejs_22" --command node)
fi
mkdir -p "$here/web/sacred-error"
for one in error element; do
  curl --fail --silent --show-error --location \
    "https://raw.githubusercontent.com/teranos/sacred-error/$rev/src/$one.ts" \
    | "${node[@]}" --no-warnings "$here/strip-types.cjs" > "$here/web/sacred-error/$one.js"
done
# "and that screenshot should be all the proof i need in order to continue"
# 「[Opus 5.5] Which laye the page is, said on every Error it draws: its commit, and when it was built.」
built=$(git -C "$root" rev-parse --short=12 HEAD 2>/dev/null || echo "no commit")
printf "export default %s;\n" "$(printf '%s' "laye $built, built $(date -u +%Y-%m-%dT%H:%MZ)" | python3 -c 'import json,sys; print(json.dumps(sys.stdin.read()))')" > "$here/web/sacred-error/stamp.js"
echo "sacred-error.sh: web/sacred-error/{error,element}.js from teranos/sacred-error $rev" "and stamp.js ($built)"
