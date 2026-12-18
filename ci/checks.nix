# 「[Fable 5.2] The checks workflow, emitted to .github/workflows/checks.yml and never edited by hand:」
#   「[Fable 5.2] nix eval --json --file ci/checks.nix | jq . > .github/workflows/checks.yml」
#
# "make it so i get to see a screenshot of the screen"
# "make sure it has serious ci. ilike QNTX app does"
let
  inherit (import ./shared/page.nix) bindgen bun;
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
    # 「[Fable 5.2] The workspace answers for itself, the scene builds for the browser, and」
    # 「[Fable 5.2] every workflow is what its nix says.」
    checks = {
      runs-on = "ubuntu-latest";
      steps = [
        { uses = "actions/checkout@v5"; }
        (rust "wasm32-unknown-unknown" "clippy")
        (cache "workspace")
        # 「[Fable 5.2] laye-grant builds its proto with prost, which runs protoc.」
        {
          name = "protoc";
          run = "sudo apt-get install -y --no-install-recommends protobuf-compiler";
        }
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
        {
          name = "Every crate's tests";
          run = "cargo test --workspace --exclude laye-scene";
        }
        {
          name = "The scene answers for every warning";
          env.RUSTFLAGS = ''--cfg getrandom_backend="wasm_js"'';
          run = "cargo clippy --target wasm32-unknown-unknown -p laye-scene -- -D warnings";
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

    # 「[Fable 5.2] The page as a phone shows it, photographed: the stranger screen, the light」
    # 「[Fable 5.2] becoming the symbol, and the symbol locked.」
    screens = {
      runs-on = "ubuntu-latest";
      steps = [
        { uses = "actions/checkout@v5"; }
        (rust "wasm32-unknown-unknown" null)
        (cache "scene")
        (bindgen "x86_64-unknown-linux-musl")
        (bun "linux-x64")
        {
          name = "The scene, into the page";
          run = "app/scene.sh";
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
            node app/ci/screens.mjs 9333 http://127.0.0.1:8932/ci/known.html 4000:screens/becoming.png 30000:screens/known.png
            node app/ci/screens.mjs 9333 http://127.0.0.1:8932/ci/asked.html 3000:screens/asked.png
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
