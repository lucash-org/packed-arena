"""Keep one release version in every package manifest."""

import argparse
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
STABLE_VERSION = re.compile(r"(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)")
LOCAL_CRATES = ("packed-arena", "packed-arena-python", "packed-arena-wasm", "packed_arena_native")

MANIFEST = re.compile(r'(?m)^(version = ")([^"]+)(")')
LOCK = re.compile(rf'(?m)^(name = "(?:{"|".join(LOCAL_CRATES)})"\nversion = ")([^"]+)(")')
RUBY = re.compile(r'(?m)^(\s*VERSION = ")([^"]+)(")')
NPM = re.compile(r'(?m)^(  "version": ")([^"]+)(")')

VERSION_FILES = {
    "Cargo.toml": MANIFEST,
    "Cargo.lock": LOCK,
    "bindings/python/Cargo.toml": MANIFEST,
    "bindings/python/Cargo.lock": LOCK,
    "bindings/wasm/Cargo.toml": MANIFEST,
    "bindings/wasm/Cargo.lock": LOCK,
    "bindings/wasm/npm/package.json": NPM,
    "ext/packed_arena_native/Cargo.toml": MANIFEST,
    "ext/packed_arena_native/Cargo.lock": LOCK,
    "lib/packed_arena/version.rb": RUBY,
}


class VersionError(Exception):
    """A manifest, tag, or requested version is not valid."""


def read_versions(root):
    found = {}
    for relative, pattern in VERSION_FILES.items():
        matches = pattern.findall((root / relative).read_text())
        if not matches:
            raise VersionError(f"{relative} has no version")
        for position, match in enumerate(matches):
            found[f"{relative}#{position}"] = match[1]
    return found


def common_version(root):
    found = read_versions(root)
    if len(set(found.values())) != 1:
        details = ", ".join(f"{name}={version}" for name, version in found.items())
        raise VersionError(f"the manifests have different versions: {details}")
    return next(iter(found.values()))


def check_tag(root, tag):
    version = common_version(root)
    if tag != f"v{version}":
        raise VersionError(f"tag {tag!r} does not match version {version}")
    return version


def bump(root, version):
    if not STABLE_VERSION.fullmatch(version):
        raise VersionError(f"{version!r} is not a stable MAJOR.MINOR.PATCH version")
    for relative, pattern in VERSION_FILES.items():
        path = root / relative
        path.write_text(pattern.sub(rf"\g<1>{version}\g<3>", path.read_text()))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("show")
    commands.add_parser("check-tag").add_argument("tag")
    commands.add_parser("bump").add_argument("version")
    options = parser.parse_args()
    try:
        if options.command == "check-tag":
            check_tag(ROOT, options.tag)
        if options.command == "bump":
            bump(ROOT, options.version)
        print(common_version(ROOT))
    except VersionError as error:
        sys.exit(f"error: {error}")


if __name__ == "__main__":
    main()
