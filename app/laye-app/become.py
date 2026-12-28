#!/usr/bin/env python3
"""Makes this checkout's app/ laye App, for a build that is thrown away.

"i would have two Laye's on my phone in order to test this flow out."
"and i want to shed bevy"

「[Opus 5.6] The same app under an identity of its own, so it stands beside laye on one phone. What differs」
「[Opus 5.6] is what stands in this folder; the rest is laye's. ios-common reads tauri.conf.json and apple.json」
「[Opus 5.6] where they are, so CI writes them there. On a Mac nothing is written:」
「[Opus 5.6] cargo tauri dev --config laye-app/tauri.conf.json」
"""

import json
import pathlib
import plistlib
import shutil

HERE = pathlib.Path(__file__).resolve().parent
APP = HERE.parent


def merged(held, over):
    """A JSON merge, as `cargo tauri --config` does it (RFC 7396)."""
    if not (isinstance(held, dict) and isinstance(over, dict)):
        return over
    return {**held, **{key: merged(held.get(key), value) for key, value in over.items()}}


conf = APP / "tauri.conf.json"
mine = merged(json.loads(conf.read_text()), json.loads((HERE / "tauri.conf.json").read_text()))
conf.write_text(json.dumps(mine, indent=2) + "\n")
shutil.copyfile(HERE / "apple.json", APP / "apple.json")

plist = APP / "Info.ios.plist"
info = plistlib.loads(plist.read_bytes())
(url,) = info["CFBundleURLTypes"]
url["CFBundleURLName"] = mine["identifier"]
url["CFBundleURLSchemes"] = mine["plugins"]["deep-link"]["mobile"][0]["scheme"]
plist.write_bytes(plistlib.dumps(info))
print("app/ is", mine["productName"], mine["identifier"], url["CFBundleURLSchemes"])
