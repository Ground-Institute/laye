# 「[Fable 5.2] The workflow that builds laye's Signum for a QNTX node, emitted to .github/workflows/signum.yml and never edited by hand:」
#   「[Fable 5.2] nix eval --json --file ci/signum.nix | jq . > .github/workflows/signum.yml」
#
# "a plugin exposes a signum, and that plugin is a connector to something,"
# "you would expect it's signum to be the only real authority on what goes in there."
#
# 「[Fable 5.2] A node takes a plugin as an artifact of a run in the repository and on the branch」
# 「[Fable 5.2] its record names (teranos/QNTX ADR-043): the archive, named as below, and its」
# 「[Fable 5.2] .sha256. The binary is linked to nothing, as laye's own are (ci/built.nix).」
let
  crate = "qntx/laye/Cargo.toml";
  target = "x86_64-unknown-linux-musl";
in
{
  name = "signum";
  on = {
    push.paths = [
      "qntx/laye/**"
      ".github/workflows/signum.yml"
    ];
    workflow_dispatch = null;
  };
  permissions.contents = "read";
  jobs.linux-amd64 = {
    name = "laye's Signum, as a node takes it";
    runs-on = "ubuntu-latest";
    timeout-minutes = 30;
    steps = [
      { uses = "actions/checkout@v5"; }
      {
        uses = "dtolnay/rust-toolchain@stable";
        "with".targets = target;
      }
      {
        name = "musl, so the binary carries what it needs, and protoc for the node's shapes";
        run = "sudo apt-get update && sudo apt-get install -y musl-tools protobuf-compiler";
      }
      {
        name = "It answers as it says";
        run = "cargo test --locked --manifest-path ${crate}";
      }
      {
        name = "Build, linked to nothing";
        run = "cargo build --release --locked --manifest-path ${crate} --target ${target}";
      }
      {
        id = "package";
        name = "Package";
        run = ''
          VERSION="$(cargo metadata --no-deps --format-version 1 --manifest-path ${crate} | jq -r '.packages[0].version')"
          ARTIFACT="qntx-laye-plugin-$VERSION-linux-amd64.tar.gz"
          rm -rf package && mkdir package
          cp qntx/laye/target/${target}/release/qntx-laye-plugin package/qntx-laye-plugin
          package/qntx-laye-plugin --version
          tar -czf "$ARTIFACT" -C package qntx-laye-plugin
          sha256sum "$ARTIFACT" > "$ARTIFACT.sha256"
          echo "artifact=$ARTIFACT" >> "$GITHUB_OUTPUT"
        '';
      }
      {
        name = "Upload artifact";
        uses = "actions/upload-artifact@v4";
        "with" = {
          name = "\${{ steps.package.outputs.artifact }}";
          path = ''
            ''${{ steps.package.outputs.artifact }}
            ''${{ steps.package.outputs.artifact }}.sha256
          '';
        };
      }
    ];
  };
}
