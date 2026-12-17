# The release workflow, emitted to .github/workflows/release.yml and never edited by hand:
#   nix eval --json --file ci/release.nix | jq . > .github/workflows/release.yml
#
# laye's browser key, as the package QNTX-Web and every other page loads.
#
# "decouple laye from QNTX, it run's independently from it, and it is no longer inside of QNTX, instead they are two pieces of software"
#
# A tag v* builds crates/laye-p2p for the browser and attaches it to that
# tag's release as laye-p2p-<version>.tgz.
#
# "nothing about ground or mycelia or laye or QNTX demands it to be custom compiled for their standard users"
# "if they dont offer it, make them offer it, it's that simple."
#
# 「[Opus 5.5] And laye-peer, for a person's own Linux machine: one file, linked to nothing,」
# 「[Opus 5.5] attached as laye-peer-x86_64-linux. A file in a release is not a release: a」
# 「[Opus 5.5] plain debian with no Nix and no Rust downloads it from the release and must」
# 「[Opus 5.5] see it start and say where to dial it, or the release fails. A pull request」
# 「[Opus 5.5] touching it proves the same of the file it built.」
let
  tagged = "startsWith(github.ref, 'refs/tags/v')";
in
{
  name = "release";
  on = {
    push.tags = [ "v*" ];
    # "but i dont want pinning, i just want it to always have the latest Mycelia, and this should be true for everything, including R, Q, T"
    # 「[Opus 5.5] lq-stack is what q's peer runs, and T's peer is that peer. A push to it builds」
    # 「[Opus 5.5] laye-peer as a tag does, proves it starts where nothing was built, and puts it on」
    # 「[Opus 5.5] built-lq-stack as laye-peer-x86_64-linux-<commit>, as mycelia's built-<branch> holds」
    # 「[Opus 5.5] mycelia's: a machine fetches the commit it follows and builds nothing itself.」
    # 「[Opus 5.5] qntx.cachix.org held lq-stack's laye-peer of 2026-12-09 and no longer did on」
    # 「[Opus 5.5] 2026-12-12 (its narinfo answers 404), so a cache is not where it is offered.」
    push.branches = [ "lq-stack" ];
    pull_request.paths = [
      ".github/workflows/release.yml"
      "ci/release.nix"
      "crates/laye-peer/**"
      "crates/laye-net/**"
      "crates/laye-me/**"
      "crates/laye-protocol/**"
      "Cargo.lock"
    ];
  };
  permissions.contents = "write";
  jobs.laye-p2p = {
    "if" = tagged;
    runs-on = "ubuntu-latest";
    steps = [
      { uses = "actions/checkout@v5"; }
      {
        uses = "dtolnay/rust-toolchain@stable";
        "with".targets = "wasm32-unknown-unknown";
      }
      {
        uses = "jetli/wasm-pack-action@v0.4.0";
        "with".version = "v0.13.1";
      }
      {
        name = "Build laye-p2p for the browser";
        working-directory = "crates/laye-p2p";
        run = ''
          wasm-pack build --target web
          version="''${GITHUB_REF_NAME#v}"
          cd pkg
          npm pkg set version="$version"
          npm pack --pack-destination "$GITHUB_WORKSPACE"
        '';
      }
      {
        uses = "softprops/action-gh-release@v2";
        "with".files = "laye-p2p-*.tgz";
      }
    ];
  };
  jobs.laye-peer = {
    name = "laye-peer, for a person's own Linux machine";
    runs-on = "ubuntu-latest";
    steps = [
      { uses = "actions/checkout@v5"; }
      {
        uses = "dtolnay/rust-toolchain@stable";
        "with".targets = "x86_64-unknown-linux-musl";
      }
      {
        name = "musl, so the binary carries what it needs";
        run = "sudo apt-get update && sudo apt-get install -y musl-tools";
      }
      {
        name = "Build laye-peer, linked to nothing";
        run = ''
          cargo build --release --locked -p laye-peer --target x86_64-unknown-linux-musl
          cp target/x86_64-unknown-linux-musl/release/laye-peer laye-peer-x86_64-linux
          strip laye-peer-x86_64-linux
          file laye-peer-x86_64-linux
          if ldd laye-peer-x86_64-linux 2>&1 | grep -q '=>'; then
            echo "laye-peer-x86_64-linux is linked to libraries a person's machine may not have:"
            ldd laye-peer-x86_64-linux
            exit 1
          fi
          if strings laye-peer-x86_64-linux | grep -q '/nix/store'; then
            echo 'laye-peer-x86_64-linux names /nix/store'
            exit 1
          fi
        '';
      }
      {
        uses = "actions/upload-artifact@v4";
        "with" = {
          name = "laye-peer-x86_64-linux";
          path = "laye-peer-x86_64-linux";
        };
      }
      {
        "if" = tagged;
        uses = "softprops/action-gh-release@v2";
        "with".files = "laye-peer-x86_64-linux";
      }
    ];
  };
  jobs.built = {
    name = "laye-peer on built-<branch>, named by its commit";
    "if" = "github.ref_type == 'branch' && github.event_name == 'push'";
    needs = "laye-peer-starts";
    runs-on = "ubuntu-latest";
    steps = [
      {
        uses = "actions/download-artifact@v4";
        "with".name = "laye-peer-x86_64-linux";
      }
      {
        name = "on built-\${{ github.ref_name }}";
        env = {
          GH_TOKEN = "\${{ github.token }}";
          GH_REPO = "\${{ github.repository }}";
          RELEASE = "built-\${{ github.ref_name }}";
        };
        run = ''
          gh release view "$RELEASE" >/dev/null 2>&1 || gh release create "$RELEASE" --prerelease --target "''${{ github.sha }}" \
            --title "laye-peer as ''${{ github.ref_name }} has it" \
            --notes "laye-peer for x86_64 Linux at each commit of ''${{ github.ref_name }}, as one static binary named by its commit."
          mv laye-peer-x86_64-linux "laye-peer-x86_64-linux-''${{ github.sha }}"
          gh release upload "$RELEASE" "laye-peer-x86_64-linux-''${{ github.sha }}" --clobber
          gh release view "$RELEASE" --json assets --jq '.assets | sort_by(.createdAt) | reverse | .[5:] | .[].name' |
            while read -r old; do gh release delete-asset "$RELEASE" "$old" --yes; done
        '';
      }
    ];
  };
  jobs.laye-peer-starts = {
    name = "laye-peer starts where nothing was built";
    needs = "laye-peer";
    runs-on = "ubuntu-latest";
    container = "debian:bookworm-slim";
    steps = [
      {
        name = "A machine with no Nix and no Rust";
        run = ''
          test ! -e /nix
          ! command -v cargo
          apt-get update && apt-get install -y --no-install-recommends curl ca-certificates
        '';
      }
      {
        "if" = tagged;
        name = "laye-peer, as a person downloads it from the release";
        run = ''
          curl -fsSL -o laye-peer "https://github.com/''${{ github.repository }}/releases/download/''${{ github.ref_name }}/laye-peer-x86_64-linux"
        '';
      }
      {
        "if" = "!${tagged}";
        uses = "actions/download-artifact@v4";
        "with".name = "laye-peer-x86_64-linux";
      }
      {
        "if" = "!${tagged}";
        name = "laye-peer, as it was built";
        run = "mv laye-peer-x86_64-linux laye-peer";
      }
      {
        name = "It starts, listens, and says where to dial it";
        run = ''
          chmod +x laye-peer
          ./laye-peer --help
          ./laye-peer --help | grep -q -- "--listen <multiaddr>"
          set +e
          timeout 15 ./laye-peer --key ./key --listen /ip4/127.0.0.1/tcp/0/ws > said 2>&1
          status=$?
          set -e
          cat said
          # 「[Opus 5.5] It runs until it is stopped: timeout stopping it is 124.」
          if [ "$status" -ne 124 ]; then
            echo "laye-peer ended by itself, with $status"
            exit 1
          fi
          grep -q '"peer"' said
          grep -q '"dial"' said
        '';
      }
    ];
  };
}
