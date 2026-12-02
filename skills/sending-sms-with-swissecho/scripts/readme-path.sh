#!/usr/bin/env sh
# Print the path of the swissecho README for the version in this project's Cargo.lock.
set -eu

host=$(rustc -vV | awk '/^host:/ { print $2 }')

meta=$(cargo metadata --format-version 1 --offline --filter-platform "$host" 2>/dev/null || cargo metadata --format-version 1 --filter-platform "$host")

printf '%s' "$meta" | python3 -c '
import json, os, sys
meta = json.load(sys.stdin)
for pkg in meta["packages"]:
    if pkg["name"] == "swissecho":
        print(os.path.join(os.path.dirname(pkg["manifest_path"]), "README.md"))
        sys.exit(0)
sys.exit("swissecho is not a dependency of this project; run `cargo add swissecho`")
'
