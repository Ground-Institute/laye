# 「[Fable 5.2] The workflow that offers laye to be put on a machine, emitted to .github/workflows/built.yml and never edited by hand:」
#   「[Fable 5.2] nix eval --json --file ci/built.nix | jq . > .github/workflows/built.yml」
#
# "nothing about ground or mycelia or laye or QNTX demands it to be custom compiled for their standard users"
# "if they dont offer it, make them offer it, it's that simple."
# "No more custom scripts"
# "Mycelia owned in the way that Mycelia will update itself, and the rest without needing the rest"
# "and then, when Mycelia truly owns it, the stacks can die"
#
# 「[Fable 5.2] A machine that serves laye has it put by mycelia (Ground-Institute/mycelia stands.d),」
# 「[Fable 5.2] which asks a project for one thing: a release built-main holding a tree for each」
# 「[Fable 5.2] commit of main, laye-x86_64-linux-<commit>.tar.gz, and a file `head` naming the」
# 「[Fable 5.2] newest. A pull request has built-pull-<number>, laid out the same, while it is」
# 「[Fable 5.2] open; it goes when the pull request closes.」
#
# 「[Fable 5.2] The tree is what a machine runs of laye, whole: bin/laye-front and bin/laye-peer,」
# 「[Fable 5.2] each linked to nothing; share/laye/web, the page laye-front serves from beside」
# 「[Fable 5.2] itself; and `commit`, the commit it was built from. Nothing in it names /nix/store.」
let
  closed = "github.event.action == 'closed'";
  ours = "(github.event_name == 'push' || github.event.pull_request.head.repo.full_name == github.repository)";
  commit = "\${{ github.event.pull_request.head.sha || github.sha }}";
  # 「[Opus 5.5] A pushed branch is built onto its own release, built-<branch>: built-main for main.」
  release = "\${{ github.event_name == 'pull_request' && format('built-pull-{0}', github.event.pull_request.number) || format('built-{0}', github.ref_name) }}";
in
{
  name = "built";
  on = {
    # "not prod branches, something else first so its clear it will be removed later"
    push.branches = [
      "main"
      "*-stack"
      "testdev"
      "test-delme"
    ];
    pull_request.types = [ "opened" "synchronize" "reopened" "closed" ];
  };
  concurrency = {
    group = "built-\${{ github.event.pull_request.number || github.ref_name }}";
    cancel-in-progress = false;
  };
  permissions.contents = "write";
  jobs.tree = {
    name = "laye, as a tree a machine is put";
    "if" = "!(${closed}) && ${ours}";
    runs-on = "ubuntu-latest";
    env = {
      COMMIT = commit;
      RELEASE = release;
      GH_TOKEN = "\${{ github.token }}";
    };
    steps = [
      {
        uses = "actions/checkout@v5";
        "with".ref = commit;
      }
      {
        uses = "dtolnay/rust-toolchain@stable";
        "with".targets = "x86_64-unknown-linux-musl";
      }
      {
        name = "musl, so each binary carries what it needs";
        run = "sudo apt-get update && sudo apt-get install -y musl-tools";
      }
      {
        # 「[Fable 5.2] Each in its own cargo call. Built in one, cargo gives laye-peer the features」
        # 「[Fable 5.2] laye-front asks of rustls, aws-lc among them, whose finding of the processor」
        # 「[Fable 5.2] holds an AVX instruction: that laye-peer died of an illegal instruction on a」
        # 「[Fable 5.2] machine whose processor has no AVX (2026-12-12, b3faea6). Built alone it holds」
        # 「[Fable 5.2] ring only, as the release's does (ci/release.nix).」
        # 「[Opus 5.5] And the C in it (ring's) is compiled for every x86-64: compiled as the runner」
        # 「[Opus 5.5] compiles by default, ring's OPENSSL_cpuid_setup held vmovd (AVX), which a」
        # 「[Opus 5.5] Westmere refused, and the peer held vpbroadcastd ymm (AVX2), which T refused.」
        # 「[Opus 5.5] Compiled so, the peer stayed up on both (Ground-Institute/laye#123).」
        name = "Build laye-front, then laye-peer alone, linked to nothing";
        run = ''
          cargo build --release --locked -p laye-front --target x86_64-unknown-linux-musl
          musl-gcc -Q --help=target | grep -F -e '-march=' -e '-mavx' | head -4
          CFLAGS_x86_64_unknown_linux_musl='-march=x86-64 -mtune=generic' cargo build --release --locked -p laye-peer --target x86_64-unknown-linux-musl
        '';
      }
      {
        uses = "cachix/install-nix-action@v31";
        "with".extra_nix_config = "experimental-features = nix-command flakes";
      }
      {
        name = "Build the page laye-front serves";
        run = "nix build .#laye-web --out-link web --print-build-logs";
      }
      {
        uses = "actions/upload-artifact@v4";
        "with" = {
          name = "laye-web";
          path = "web/";
        };
      }
      {
        name = "The tree";
        run = ''
          mkdir -p tree/bin tree/share/laye
          cp target/x86_64-unknown-linux-musl/release/laye-front target/x86_64-unknown-linux-musl/release/laye-peer tree/bin/
          strip tree/bin/laye-front tree/bin/laye-peer
          cp -rL web tree/share/laye/web
          chmod -R u+w tree
          printf '%s\n' "$COMMIT" > tree/commit
          for f in tree/bin/laye-front tree/bin/laye-peer; do
            file "$f"
            if ldd "$f" 2>&1 | grep -q '=>'; then
              echo "$f is linked to libraries a machine may not have:"
              ldd "$f"
              exit 1
            fi
          done
          if grep -r -l -a -F '/nix/store' tree; then
            echo 'the tree names /nix/store in the files above'
            exit 1
          fi
          # 「[Fable 5.2] laye-peer starts on a processor of 2010, which has no AVX.」
          sudo apt-get install -y qemu-user gdb
          qemu-x86_64 -cpu Westmere tree/bin/laye-peer --help | grep -- "--listen <multiaddr>"
          # 「[Opus 5.5] And stays up, dialing C, on T's processor (an i5-2500S, AVX without」
          # 「[Opus 5.5] AVX2) and R's: on T, 2026-12-12, c7cf6c5's peer said its did and peer and」
          # 「[Opus 5.5] died of vpbroadcastd ymm, an AVX2 instruction; --help had passed. Should it」
          # 「[Opus 5.5] die, gdb names where, from the binary before it was stripped.」
          for cpu in Westmere SandyBridge; do
            rm -rf peer-ci && mkdir peer-ci
            set +e
            (cd peer-ci && ulimit -c unlimited && timeout 20 qemu-x86_64 -cpu "$cpu" ../target/x86_64-unknown-linux-musl/release/laye-peer \
              --key key --listen /ip4/127.0.0.1/tcp/0/ws --topic laye/ci \
              --dial /dns4/c.sbvh.nl/tcp/443/wss/p2p/12D3KooWLrTsPf4vJh1B16jPMvG3WbvSRDVUy8GwQtUXuvDq3y7b)
            ended=$?
            set -e
            if [ "$ended" != 124 ]; then
              echo "laye-peer ended ($ended) on a $cpu"
              for core in peer-ci/*.core; do
                [ -e "$core" ] && gdb -batch -ex 'info threads' -ex 'thread apply all x/i $pc' -ex 'thread apply all bt 12' target/x86_64-unknown-linux-musl/release/laye-peer "$core"
              done
              exit 1
            fi
            echo "laye-peer stayed up 20s on a $cpu"
          done
          tar -czf "laye-x86_64-linux-$COMMIT.tar.gz" -C tree .
          ls -l "laye-x86_64-linux-$COMMIT.tar.gz"
        '';
      }
      {
        name = "It starts from the tree, opened where nothing was built";
        run = ''
          mkdir opened
          tar -xzf "laye-x86_64-linux-$COMMIT.tar.gz" -C opened
          test "$(cat opened/commit)" = "$COMMIT"
          docker run --rm -v "$PWD/opened":/laye:ro debian:bookworm-slim sh -c '
            test ! -e /nix
            /laye/bin/laye-peer --help | grep -q -- "--listen <multiaddr>"
            test -e /laye/share/laye/web/laye_p2p_bg.wasm
            echo "laye-peer starts from the tree, and the page is beside laye-front"
          '
        '';
      }
      {
        name = "On the release a machine asks";
        run = ''
          if ! gh release view "$RELEASE" > /dev/null 2>&1; then
            gh release create "$RELEASE" --prerelease --target "$COMMIT" --title "$RELEASE" \
              --notes "laye for x86_64 and arm64 Linux and arm64 macOS as a tree for each commit, and head naming the newest: what mycelia puts on a machine that serves laye." || gh release view "$RELEASE" > /dev/null
          fi
          gh release upload "$RELEASE" "laye-x86_64-linux-$COMMIT.tar.gz" --clobber
        '';
      }
    ];
  };
  # 「[Opus 5.5] L is an arm64 Mac, and built laye-front and laye-peer itself (l.sbvh.nl's」
  # 「[Opus 5.5] make laye). The Mac's tree is built as the Linux one, on GitHub's Mac; each」
  # 「[Opus 5.5] binary is linked to what every Mac holds alone. mycelia signs it on the Mac」
  # 「[Opus 5.5] it puts it on.」
  jobs.tree-macos = {
    name = "laye, as a tree a Mac is put";
    # "make the Mac jobs after things land on main, not on every commit to a pr"
    "if" = "github.event_name == 'push'";
    needs = [ "tree" ];
    runs-on = "macos-latest";
    env = {
      COMMIT = commit;
      RELEASE = release;
      GH_TOKEN = "\${{ github.token }}";
    };
    steps = [
      {
        uses = "actions/checkout@v5";
        "with".ref = commit;
      }
      { uses = "dtolnay/rust-toolchain@stable"; }
      {
        name = "Build laye-front, then laye-peer alone";
        run = ''
          cargo build --release --locked -p laye-front
          cargo build --release --locked -p laye-peer
        '';
      }
      {
        # 「[Opus 5.5] The page is wasm, the same for every machine: the one the Linux tree holds.」
        uses = "actions/download-artifact@v4";
        "with" = {
          name = "laye-web";
          path = "web";
        };
      }
      {
        name = "The tree";
        run = ''
          mkdir -p tree/bin tree/share/laye
          cp target/release/laye-front target/release/laye-peer tree/bin/
          strip tree/bin/laye-front tree/bin/laye-peer
          cp -rL web tree/share/laye/web
          chmod -R u+w tree
          printf '%s\n' "$COMMIT" > tree/commit
          for f in tree/bin/laye-front tree/bin/laye-peer; do
            file "$f"
            otool -L "$f"
            if otool -L "$f" | tail -n +2 | awk '{print $1}' | grep -v -e '^/usr/lib/' -e '^/System/Library/'; then
              echo "$f is linked to libraries a Mac may not have"
              exit 1
            fi
          done
          if grep -r -l -a -F '/nix/store' tree; then
            echo 'the tree names /nix/store in the files above'
            exit 1
          fi
          tar -czf "laye-aarch64-macos-$COMMIT.tar.gz" -C tree .
          ls -l "laye-aarch64-macos-$COMMIT.tar.gz"
        '';
      }
      {
        name = "It starts from the tree, opened where nothing was built";
        run = ''
          mkdir opened
          tar -xzf "laye-aarch64-macos-$COMMIT.tar.gz" -C opened
          test "$(cat opened/commit)" = "$COMMIT"
          env -i HOME="$PWD/opened" PATH=/usr/bin:/bin opened/bin/laye-peer --help | grep -q -- "--listen <multiaddr>"
          test -e opened/share/laye/web/laye_p2p_bg.wasm
          echo "laye-peer starts from the tree, and the page is beside laye-front"
        '';
      }
      {
        name = "On the release a machine asks";
        run = ''
          if ! gh release view "$RELEASE" > /dev/null 2>&1; then
            gh release create "$RELEASE" --prerelease --target "$COMMIT" --title "$RELEASE" \
              --notes "laye for x86_64 and arm64 Linux and arm64 macOS as a tree for each commit, and head naming the newest: what mycelia puts on a machine that serves laye." || gh release view "$RELEASE" > /dev/null
          fi
          gh release upload "$RELEASE" "laye-aarch64-macos-$COMMIT.tar.gz" --clobber
        '';
      }
    ];
  };
  # 「[Opus 5.6] An arm64 Linux machine's tree, built and started on one. Like the Mac's it holds up no head.」
  jobs.tree-arm = {
    name = "laye, as a tree an arm64 machine is put";
    "if" = "!(${closed}) && ${ours}";
    needs = [ "tree" ];
    runs-on = "ubuntu-24.04-arm";
    env = {
      COMMIT = commit;
      RELEASE = release;
      GH_TOKEN = "\${{ github.token }}";
    };
    steps = [
      {
        uses = "actions/checkout@v5";
        "with".ref = commit;
      }
      {
        uses = "dtolnay/rust-toolchain@stable";
        "with".targets = "aarch64-unknown-linux-musl";
      }
      {
        name = "musl, so each binary carries what it needs";
        run = "sudo apt-get update && sudo apt-get install -y musl-tools";
      }
      {
        name = "Build laye-front, then laye-peer alone";
        run = ''
          cargo build --release --locked -p laye-front --target aarch64-unknown-linux-musl
          cargo build --release --locked -p laye-peer --target aarch64-unknown-linux-musl
        '';
      }
      {
        # 「[Opus 5.5] The page is wasm, the same for every machine: the one the x86_64 tree holds.」
        uses = "actions/download-artifact@v4";
        "with" = {
          name = "laye-web";
          path = "web";
        };
      }
      {
        name = "The tree";
        run = ''
          mkdir -p tree/bin tree/share/laye
          cp target/aarch64-unknown-linux-musl/release/laye-front target/aarch64-unknown-linux-musl/release/laye-peer tree/bin/
          strip tree/bin/laye-front tree/bin/laye-peer
          cp -rL web tree/share/laye/web
          chmod -R u+w tree
          printf '%s\n' "$COMMIT" > tree/commit
          for f in tree/bin/laye-front tree/bin/laye-peer; do
            file "$f"
            if ldd "$f" 2>&1 | grep -q '=>'; then
              echo "$f is linked to libraries a machine may not have:"
              ldd "$f"
              exit 1
            fi
          done
          if grep -r -l -a -F '/nix/store' tree; then
            echo 'the tree names /nix/store in the files above'
            exit 1
          fi
          tar -czf "laye-aarch64-linux-$COMMIT.tar.gz" -C tree .
          ls -l "laye-aarch64-linux-$COMMIT.tar.gz"
        '';
      }
      {
        name = "It starts from the tree, opened where nothing was built";
        run = ''
          mkdir opened
          tar -xzf "laye-aarch64-linux-$COMMIT.tar.gz" -C opened
          test "$(cat opened/commit)" = "$COMMIT"
          docker run --rm -v "$PWD/opened":/laye:ro debian:bookworm-slim sh -c '
            test ! -e /nix
            /laye/bin/laye-peer --help | grep -q -- "--listen <multiaddr>"
            test -e /laye/share/laye/web/laye_p2p_bg.wasm
            echo "laye-peer starts from the tree, and the page is beside laye-front"
          '
          # 「[Opus 5.6] And stays up, dialing C.」
          mkdir peer-ci && cd peer-ci
          set +e
          timeout 20 ../opened/bin/laye-peer --key key --listen /ip4/127.0.0.1/tcp/0/ws --topic laye/ci \
            --dial /dns4/c.sbvh.nl/tcp/443/wss/p2p/12D3KooWLrTsPf4vJh1B16jPMvG3WbvSRDVUy8GwQtUXuvDq3y7b
          ended=$?
          set -e
          if [ "$ended" != 124 ]; then
            echo "laye-peer ended ($ended)"
            exit 1
          fi
          echo "laye-peer stayed up 20s"
        '';
      }
      {
        name = "On the release a machine asks";
        run = ''
          if ! gh release view "$RELEASE" > /dev/null 2>&1; then
            gh release create "$RELEASE" --prerelease --target "$COMMIT" --title "$RELEASE" \
              --notes "laye for x86_64 and arm64 Linux and arm64 macOS as a tree for each commit, and head naming the newest: what mycelia puts on a machine that serves laye." || gh release view "$RELEASE" > /dev/null
          fi
          gh release upload "$RELEASE" "laye-aarch64-linux-$COMMIT.tar.gz" --clobber
        '';
      }
    ];
  };
  # 「[Fable 5.2] head names the commit once its Linux tree is on the release. A Mac that asks before」
  # 「[Fable 5.2] its own tree is there keeps what stands, and asks again. q was not given 5e6d819, whose」
  # 「[Fable 5.2] tree for it was done, because GitHub had no Mac to build the other (2026-12-17 20:06Z).」
  jobs.head = {
    name = "head names the commit the tree is of";
    needs = [ "tree" ];
    runs-on = "ubuntu-latest";
    env = {
      COMMIT = commit;
      RELEASE = release;
      GH_TOKEN = "\${{ github.token }}";
      GH_REPO = "\${{ github.repository }}";
    };
    steps = [
      {
        name = "head, and the oldest trees go";
        run = ''
          printf '%s\n' "$COMMIT" > head
          gh release upload "$RELEASE" head --clobber
          gh release view "$RELEASE" --json assets --jq '.assets | map(select(.name != "head")) | sort_by(.createdAt) | reverse | .[15:] | .[].name' |
            while read -r old; do gh release delete-asset "$RELEASE" "$old" --yes; done
        '';
      }
    ];
  };
  jobs.over = {
    name = "a closed pull request's trees go";
    "if" = "github.event_name == 'pull_request' && ${closed} && github.event.pull_request.head.repo.full_name == github.repository";
    runs-on = "ubuntu-latest";
    env = {
      RELEASE = release;
      GH_TOKEN = "\${{ github.token }}";
      GH_REPO = "\${{ github.repository }}";
    };
    steps = [
      {
        name = "The release of the pull request is deleted";
        run = "gh release delete \"$RELEASE\" --cleanup-tag --yes 2>/dev/null || echo \"$RELEASE was not there\"";
      }
    ];
  };
}
