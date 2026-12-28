# The app workflow, emitted to .github/workflows/app.yml and never edited by hand:
#   nix eval --json --file ci/app.nix | jq . > .github/workflows/app.yml
#
# "why does our change depend on iPhone?"
#
# 「[Fable 5.2] The app is built when what it is built from changed, and for no other change.」
# 「[Fable 5.2] Its build number is this workflow's run number, which Apple takes only when it is」
# 「[Fable 5.2] higher than the last: in a workflow of another name it would begin at 1.」
let
  # The ios-common tag is the one app/Cargo.toml takes the sheet from, so the
  # sheet and the job that ships it are one version.
  tag = (builtins.fromTOML (builtins.readFile ../app/Cargo.toml)).dependencies.sheet.tag;
  ios = import "${builtins.fetchGit {
    url = "https://github.com/teranos/ios-common";
    ref = "refs/tags/${tag}";
  }}/ci/ios.nix";
  inherit (import ./shared/page.nix) bun;
  # "doesnt eh app have its own code"
  paths = [
    "app/**"
    "ci/app.nix"
    "ci/shared/**"
    ".github/workflows/app.yml"
  ];
in
{
  name = "app";
  on = {
    # "make the Mac jobs after things land on main, not on every commit to a pr"
    push = {
      branches = [ "main" ];
      inherit paths;
    };
    workflow_dispatch = { };
  };
  jobs = {
    # 「[Fable 5.2] The app for a phone: teranos/ios-common's job, with laye's page.」
    ios = ios {
      dir = "app";
      inherit tag;
      profile = (builtins.fromJSON (builtins.readFile ../app/apple.json)).profile;
      # "laye should get it's own island as well"
      # What waits at laye stands on laye's own island, and a press asks laye.
      island = {
        node = "https://laye.ground.institute";
        sentry = "\${{ vars.ISLAND_SENTRY_DSN }}";
      };
      targets = [ "wasm32-unknown-unknown" ];
      cache = {
        path = [
          "target"
          "app/target"
        ];
        key = [
          "Cargo.lock"
          "app/Cargo.lock"
        ];
      };
      prepare = [
        (bun "darwin-aarch64")
        {
          name = "The page";
          run = "./page.sh";
        }
      ];
    };
    # "but i want the 2nd App you know."
    # "and i want to shed bevy"
    # 「[Opus 5.6] laye App: the same app, under an identity of its own (app/laye-app/).」
    # 「[Opus 5.6] Apple says which app it is (app/laye-app/at_apple.py): the repo's APPLE_APP_ID is laye's.」
    laye-app =
      let
        job = ios {
          dir = "app";
          inherit tag;
          profile = (builtins.fromJSON (builtins.readFile ../app/laye-app/apple.json)).profile;
          island = {
            node = "https://laye.ground.institute";
            sentry = "\${{ vars.ISLAND_SENTRY_DSN }}";
          };
          cache = {
            path = [ "app/target" ];
            key = [ "app/Cargo.lock" ];
          };
          prepare = [
            (bun "darwin-aarch64")
            {
              name = "This checkout is laye App";
              run = "python3 laye-app/become.py";
            }
            {
              name = "The page";
              run = "./page.sh";
            }
          ];
        };
        # 「[Opus 5.6] Two apps in one run: an artifact's name is one app's.」
        named =
          step:
          if (step."with".name or "") == "ipa" then
            step // { "with" = step."with" // { name = "ipa-laye-app"; }; }
          else
            step;
        signed = "steps.signing.outputs.held == 'true'";
        sent = "${signed} && steps.apple.outputs.id != '' && (github.ref == 'refs/heads/main' || github.event_name == 'workflow_dispatch')";
        toApple =
          step:
          if (step.name or "") == "Upload to TestFlight" then
            [
              {
                id = "apple";
                name = "Which app at Apple";
                "if" = signed;
                env = removeAttrs step.env [
                  "APPLE_APP_ID"
                  "IPA"
                ];
                run = ''PYTHONPATH="$IOS_COMMON" "$RUNNER_TEMP/asc/bin/python" laye-app/at_apple.py >> "$GITHUB_OUTPUT"'';
              }
              (
                step
                // {
                  "if" = sent;
                  env = step.env // {
                    APPLE_APP_ID = "\${{ steps.apple.outputs.id }}";
                  };
                }
              )
            ]
          else if (step.name or "") == "Delivered to testers" then
            [ (step // { "if" = sent; }) ]
          else
            [ step ];
      in
      job
      // {
        environment = "laye-app";
        steps = builtins.concatMap toApple (map named job.steps);
      };
  };
}
