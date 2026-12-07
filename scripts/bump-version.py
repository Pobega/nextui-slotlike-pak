#!/usr/bin/env python3
"""Update pak.json and Cargo.toml to the given release version."""

import json
import re
import sys


def main():
    if len(sys.argv) != 2 or not sys.argv[1].strip():
        raise SystemExit("Usage: bump-version.py <version>")

    version = sys.argv[1].strip().removeprefix("v")

    with open("pak.json", "r", encoding="utf-8") as f:
        pak = json.load(f)
    pak["version"] = f"v{version}"
    with open("pak.json", "w", encoding="utf-8") as f:
        json.dump(pak, f, indent=2)
        f.write("\n")

    with open("Cargo.toml", "r", encoding="utf-8") as f:
        cargo_raw = f.read()
    cargo_updated, count = re.subn(
        r'(?m)^(\[package\][\s\S]*?^version\s*=\s*")[^"]*(")',
        rf"\g<1>{version}\g<2>",
        cargo_raw,
        count=1,
    )
    if count != 1:
        raise SystemExit("Error: failed to update [package] version in Cargo.toml")
    with open("Cargo.toml", "w", encoding="utf-8") as f:
        f.write(cargo_updated)

    print(f"Bumped pak.json to v{version} and Cargo.toml to {version}")


if __name__ == "__main__":
    main()
