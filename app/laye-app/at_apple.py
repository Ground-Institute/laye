#!/usr/bin/env python3
"""Which app at Apple laye App is, asked of Apple by its identifier.

"Isn’t the issue that I still don’t have a way to get the second app on my phone? The non root one"

「[Opus 5.6] Apple's API makes no app: a person does, at App Store Connect. From then on its Apple ID is Apple's to say,」
「[Opus 5.6] and nobody keeps it in this repo. Prints id=<the Apple ID>, for GITHUB_OUTPUT; empty while there is none, which」
「[Opus 5.6] is a warning, and the build is not sent. Run from app/, with ios-common's apple/ on PYTHONPATH and the three」
「[Opus 5.6] APPLE_API_ values it reads.」
"""

import sys

from delivered import BUNDLE_ID, get

held = [app for app in get("/apps", **{"filter[bundleId]": BUNDLE_ID})["data"]
        if app["attributes"]["bundleId"] == BUNDLE_ID]
if not held:
    print(f"::warning::App Store Connect has no app {BUNDLE_ID} yet: this build is signed, and not sent", file=sys.stderr)
for app in held:
    print("app", app["id"], app["attributes"]["name"], file=sys.stderr)
    for group in get(f"/apps/{app['id']}/betaGroups")["data"]:
        a = group["attributes"]
        print(f"  {a['name']!r} internal={a['isInternalGroup']} allBuilds={a.get('hasAccessToAllBuilds')}", file=sys.stderr)
print("id=" + (held[0]["id"] if held else ""))
