# 「[Fable 5.2] The checks workflow, emitted to .github/workflows/checks.yml and never edited by hand:」
#   「[Fable 5.2] nix eval --json --file ci/checks.nix | jq . > .github/workflows/checks.yml」
#
# "make it so i get to see a screenshot of the screen"
# "make sure it has serious ci. ilike QNTX app does"
let
  inherit (import ./shared/page.nix) bun;
  rust = targets: components: {
    id = "rust";
    uses = "dtolnay/rust-toolchain@stable";
    "with" = { inherit targets; } // (if components == null then { } else { inherit components; });
  };
  cache = name: {
    uses = "actions/cache@v4";
    "with" = {
      path = "target";
      key = "${name}-\${{ steps.rust.outputs.cachekey }}-\${{ hashFiles('Cargo.lock') }}";
      restore-keys = "${name}-\${{ steps.rust.outputs.cachekey }}-";
    };
  };
in
{
  name = "checks";
  on = {
    push = { };
    pull_request = { };
    workflow_dispatch = { };
  };
  jobs = {
    # 「[Fable 5.2] The workspace answers for itself, and every workflow is what its nix says.」
    checks = {
      runs-on = "ubuntu-latest";
      steps = [
        { uses = "actions/checkout@v5"; }
        (rust "wasm32-unknown-unknown" "clippy")
        (cache "workspace")
        # 「[Fable 5.2] Names are kept in etcd, and their tests run a real one: the version」
        # 「[Fable 5.2] q, k and l run.」
        {
          name = "etcd 3.7.3";
          run = ''
            curl -fsSLO https://github.com/etcd-io/etcd/releases/download/v3.7.3/etcd-v3.7.3-linux-amd64.tar.gz
            echo "5dfa9cc3b3ce3b4b491fbcc2057d3daa166bcc6676f743fcd20f8e5760cb9775  etcd-v3.7.3-linux-amd64.tar.gz" | sha256sum --check
            tar -xzf etcd-v3.7.3-linux-amd64.tar.gz
            echo "$PWD/etcd-v3.7.3-linux-amd64" >> "$GITHUB_PATH"
          '';
        }
        # "Just use NATS"
        # 「[Fable 5.2] The version q, k and l run.」
        {
          name = "nats-server 2.14.6";
          run = ''
            curl -fsSLO https://github.com/nats-io/nats-server/releases/download/v2.14.6/nats-server-v2.14.6-linux-amd64.tar.gz
            echo "61c3d55f69f61ec616b75782250936445f2819e9e5f2ae6159b10a31abd2200c  nats-server-v2.14.6-linux-amd64.tar.gz" | sha256sum --check
            tar -xzf nats-server-v2.14.6-linux-amd64.tar.gz
            echo "$PWD/nats-server-v2.14.6-linux-amd64" >> "$GITHUB_PATH"
          '';
        }
        # "like, i expect laye from now on, to be more communicative about what doesnt work."
        # 「[Opus 5.6] clippy.toml refuses what loses an error; crates/laye-refuses, among the tests, refuses the rest.」
        {
          name = "No error is lost";
          run = "cargo clippy --locked --workspace";
        }
        {
          name = "No error is lost in the browser";
          run = "cargo clippy --locked -p laye-p2p --target wasm32-unknown-unknown";
        }
        {
          name = "Every crate's tests";
          run = "cargo test --workspace";
        }
        { uses = "cachix/install-nix-action@v31"; }
        {
          name = "Every workflow is what its nix says";
          run = ''
            for f in ci/*.nix; do
              nix eval --json --file "$f" | jq . | diff - ".github/workflows/$(basename "$f" .nix).yml"
            done
          '';
        }
      ];
    };

    # 「[Fable 5.2] The page as a phone shows it, photographed: the stranger screen, a question asked, and the root's.」
    screens = {
      runs-on = "ubuntu-latest";
      steps = [
        { uses = "actions/checkout@v5"; }
        (bun "linux-x64")
        {
          name = "The page";
          run = "app/page.sh";
        }
        {
          name = "Photograph the screen";
          run = ''
            python3 -m http.server 8932 --directory app >/dev/null 2>&1 &
            google-chrome --headless=new --no-sandbox --enable-unsafe-swiftshader --use-angle=swiftshader \
              --remote-debugging-port=9333 --user-data-dir="$RUNNER_TEMP/chrome" about:blank >/dev/null 2>&1 &
            until curl -s 127.0.0.1:9333/json/version >/dev/null; do sleep 0.5; done
            mkdir -p screens
            node app/ci/screens.mjs 9333 http://127.0.0.1:8932/web/index.html 8000:screens/laye.png
            node app/ci/screens.mjs 9333 http://127.0.0.1:8932/ci/asked.html 3000:screens/asked.png
            node app/ci/screens.mjs 9333 http://127.0.0.1:8932/ci/root.html 4000:screens/root.png
            node app/ci/screens.mjs 9333 'http://127.0.0.1:8932/ci/root.html?open' 4000:screens/invitations.png
          '';
        }
        {
          uses = "actions/upload-artifact@v4";
          "with" = {
            name = "screens";
            path = "screens/*.png";
          };
        }
      ];
    };
  };
}
