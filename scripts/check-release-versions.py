#!/usr/bin/env python3
"""Refuse a tree whose release version files disagree.

The release guard (.github/workflows/release.yaml) compares the tag with
Cargo.toml's [workspace.package] version and with greenharness.toml's
[extension] version. v6.3.0 was tagged with only the first bumped and was
never published. This runs the same comparison between the two files in
`make lint` and CI, so a bump that misses one fails before the tag.

Usage: check-release-versions.py [root]   (root defaults to the repository)
Exit 0 when the two versions agree, 1 when they differ or cannot be read.
Python 3.11 or later (tomllib); run it as `python3 -I`.
"""

import pathlib
import sys
import tomllib


def read(path: pathlib.Path, *keys: str) -> str:
    try:
        node = tomllib.loads(path.read_text())
        for key in keys:
            node = node[key]
        if not isinstance(node, str):
            raise TypeError("not a string")
        return node
    except (OSError, KeyError, TypeError, tomllib.TOMLDecodeError) as err:
        print(f"check-release-versions: {path.name} {'.'.join(keys)}: {err!r}", file=sys.stderr)
        sys.exit(1)


def main() -> None:
    root = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else pathlib.Path(__file__).resolve().parent.parent
    cargo = read(root / "Cargo.toml", "workspace", "package", "version")
    manifest = read(root / "greenharness.toml", "extension", "version")
    if cargo != manifest:
        print(
            f"check-release-versions: Cargo.toml [workspace.package] version {cargo} "
            f"differs from greenharness.toml [extension] version {manifest}; "
            "a release bump moves both.",
            file=sys.stderr,
        )
        sys.exit(1)
    print(f"release versions agree: {cargo}")


if __name__ == "__main__":
    main()
