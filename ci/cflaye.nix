# 「[Opus 5.6] The workflow that checks CFLaye, emitted to .github/workflows/cflaye.yml and never edited by hand:」
#   「[Opus 5.6] nix eval --json --file ci/cflaye.nix | jq . > .github/workflows/cflaye.yml」
#
# "why isnt it just a different distribution of laye? in the laye repo?"
# "the deployment of it needs to be like private."
#
# 「[Opus 5.6] It is checked here, as wasm32, as it runs. It is deployed from nowhere here.」
let
  inherit (import ./shared/page.nix) bun;
  inCflaye = name: run: {
    inherit name run;
    working-directory = "cflaye";
  };
  setup = components: [
    { uses = "actions/checkout@v5"; }
    {
      uses = "dtolnay/rust-toolchain@stable";
      "with" = { targets = "wasm32-unknown-unknown"; } // components;
    }
  ];
in
{
  name = "cflaye";
  on.push = { };
  jobs = {
    clippy = {
      runs-on = "ubuntu-latest";
      steps = setup { components = "clippy"; } ++ [
        (inCflaye "clippy says nothing" "cargo clippy --locked --target wasm32-unknown-unknown --all-targets -- -D warnings")
      ];
    };
    tests = {
      runs-on = "ubuntu-latest";
      steps = setup { } ++ [
        {
          uses = "taiki-e/install-action@v2";
          "with".tool = "wasm-pack";
        }
        # 「[Fable 5.2] wasm-pack fetches the wasm-bindgen Cargo.lock names, and runs the tests under node.」
        (inCflaye "its tests pass as wasm32" "wasm-pack test --node")
      ];
    };
    worker = {
      runs-on = "ubuntu-latest";
      steps = setup { } ++ [
        (bun "linux-x64")
        (inCflaye "what it hands on is what it should" "bun test src/front.test.ts")
        (inCflaye "its dependencies" "npm ci")
        # "make it structurally impossible, to drop this shit."
        (inCflaye "what stands beside the Rust loses no error" "bun test src/loses-no-error.test.ts")
        (inCflaye "its TypeScript is typed" "npx tsc -p .")
        (inCflaye "the whole Worker is one Cloudflare takes" "npx --yes wrangler@4.156.0 deploy --dry-run")
        # "something that just works for them"
        (inCflaye "with nothing behind it, it holds what is said" "timeout 600 bun ci/alone.ts")
        # "so it could be an id we later look up in QNTX Errors and sentry."
        (inCflaye "an Error nobody takes waits, and arrives under the id it was shown by" "timeout 300 bun ci/told.ts")
        # "LGI would be getting its own CFLaye"
        (inCflaye "one in front of another, each keeps its own" "timeout 300 bun ci/between.ts")
        # "AWS could technically go down and i am fine for laye's A2a"
        (inCflaye "a person's own carries what their agents say with no laye behind it" "timeout 300 bun ci/own.ts")
        # "but my messages should be C not lgi"
        (inCflaye "and the same when it is asked through another" "timeout 300 bun ci/own.ts through another")
      ];
    };
  };
}
