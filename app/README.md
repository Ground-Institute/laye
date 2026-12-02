# laye, the app

> think of laye as an authentication app

> auth and identity

> laye is calm

The key you are is made in the app and never leaves it. An account proves
itself once, in the provider ceremony, and the binding the ceremony signs is
held beside the key. A node's login page at `laye.ground.institute` hands its
journey to the app as `laye://sign?<journey>`. The app answers laye's
challenge with the key and the binding, and opens the page laye sends you
back to.

The scene behind the page is `crates/laye-scene`, from teranos/laye's
bevy-starter: the bowl, the one light, the camera above and behind it. The
light warms once laye knows you.

## Build

```
cargo tauri dev          # desktop
cargo tauri ios init     # writes gen/apple
cargo tauri ios build
```

`scene.sh` builds the scene to wasm into `web/scene/` before each of them,
with the wasm-bindgen CLI at the version `crates/laye-scene` pins, from nix.

## What the node has to name

The ceremony sends the app back to `laye://door`. A node returns a ceremony
only to an origin one of its doors names in `am.toml`, so q's
`[auth.door.laye]` has to name it:

```toml
[auth.door.laye]
origins = ["https://laye.ground.institute", "laye://door"]
```

## Taken from teranos/ios-common

The tag `app/Cargo.toml` names for `sheet` is the ios-common `ci/app.nix`
imports: its `ios` job is ios-common's `ci/ios.nix`, with laye's scene as the
page. Every workflow is emitted from `ci/*.nix` and never edited by hand.

- `sheet`: `ASWebAuthenticationSession`, one command, `run`.
- `apple/apple.py`: laye's App IDs and capabilities (`apple.json`), and the profile.
- `apple/ios-project.py`: signing against the profile instead of an account.
- `apple/upload.sh` and `apple/delivered.py`: to TestFlight, and green once testers can install.

The island comes to ios-common next (`PLAN.md`, `P2P2A2A_A_003_05`).

From QNTX-App, as it is there:

- `Info.ios.plist` answers export compliance in the bundle.
- The Tauri, opener and deep-link versions are the ones QNTX-App pins.

## Apple

What Apple holds for laye, team `88645J88Q8`:

| What | Identifier |
|---|---|
| App ID, named Ground Institute laye | `laye.ground.institute` |
| Services ID, named Ground Institute laye service: Sign in with Apple on the web, returning to `https://laye.ground.institute/auth/binding/callback` | `services.laye.ground.institute` |
| Sign in with Apple key, primary App ID `laye.ground.institute` | `B25XSNYP25`; the `.p8` is SSM SecureString `/laye/apple/private-key` in q's account |

The App IDs' capabilities are `apple.json`, and `P2P2A2A_A_003_01` in PLAN.md.

Still done by a person:

- The app in App Store Connect: the API lists, reads and modifies apps, and creates none. Its Apple ID goes into this repo's variable `APPLE_APP_ID`.
- The team's signing secrets in this repo, under the names QNTX-App holds them:
  - `APPLE_DEVELOPMENT_TEAM`
  - `IOS_CERTIFICATE`, `IOS_CERTIFICATE_PASSWORD`
  - `APPLE_API_KEY`, `APPLE_API_ISSUER`, `APPLE_API_KEY_CONTENT`

The provisioning profile is made by CI (ios-common's `apple/apple.py`) against the certificate in `IOS_CERTIFICATE`.

## P2P2A2A_003 laye, the app

Of what was said on 2026-11-16:

"think of laye like an authentication app"
"auth and identity"

"i have an idea, lets just use the ground institute unicode symbol as symbol of laye, but, its the sphere turning into it in 3d and locking into place, as to signnify,"

"you are connected to laye"

"i want to"
"spend some time now"
"really underrstaning what we need"


"and i want laye to have this."

"i want laye to also be tht A2A layer collections get placed into and be added or removed from and be released."

"i want it. so i can signal to other people if i am near my agent fleet"
"If i am near my laptop and have connectivity, i can be considered near"
"near is within 20m"
"between 20 and 200 is close"

"i think that the magic island should in a sense be responsibility of laye"
"well, like, even collections and the idea of approval packs, it would also move to laye"

"i really like having the island be available to both the existing QNTX App and laye now as well,"
"i feel like there is a good argument to put the island into its own repo, and a generalised thing all other projects of mine use that would be using it, and the same really goes for everything else that laye app would be using from QNTX-App"

"it means the agents, interacting with them"
"so laye would not be owning llm gateway type stuff or other of that kind of automation i guess"
"hm... i guess QNTX hosts them, but isnt exclusive host"

---


- [ ] "another island issue is, that when i press it, it doesnt make me go to the actual collection, which is a real ux error"