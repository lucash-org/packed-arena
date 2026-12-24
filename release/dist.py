"""Seal the release files with checksums, then verify them before publication."""

import argparse
import hashlib
import json
import sys
from pathlib import Path

from versions import ROOT, VersionError, common_version

GEM_PLATFORMS = ("aarch64-linux-gnu", "arm64-darwin", "x86_64-darwin", "x86_64-linux-gnu")
WHEEL_PLATFORMS = (
    "macosx_10_12_x86_64",
    "macosx_11_0_arm64",
    "manylinux_2_28_aarch64",
    "manylinux_2_28_x86_64",
    "win_amd64",
)
CHECKSUMS = "SHA256SUMS"
METADATA = "release.json"


class DistError(Exception):
    """The release files are not complete or not correct."""


def expected_files(version):
    return sorted(
        [
            f"crates/packed-arena-{version}.crate",
            f"npm/packed-arena-{version}.tgz",
            f"pypi/packed_arena-{version}.tar.gz",
            f"rubygems/packed_arena-{version}.gem",
        ]
        + [f"pypi/packed_arena-{version}-cp39-abi3-{platform}.whl" for platform in WHEEL_PLATFORMS]
        + [f"rubygems/packed_arena-{version}-{platform}.gem" for platform in GEM_PLATFORMS]
    )


def checksums(root, files):
    return "".join(f"{hashlib.sha256((root / name).read_bytes()).hexdigest()}  {Path(name).name}\n" for name in files)


def check_inventory(root, version):
    present = {path.relative_to(root).as_posix() for path in root.rglob("*") if path.is_file()}
    present -= {CHECKSUMS, METADATA}
    expected = set(expected_files(version))
    if expected - present:
        raise DistError(f"missing files: {', '.join(sorted(expected - present))}")
    if present - expected:
        raise DistError(f"unexpected files: {', '.join(sorted(present - expected))}")


def seal(root, version, commit):
    check_inventory(root, version)
    (root / METADATA).write_text(json.dumps({"commit": commit, "version": version}) + "\n")
    (root / CHECKSUMS).write_text(checksums(root, [*expected_files(version), METADATA]))


def verify(root, version):
    check_inventory(root, version)
    actual = checksums(root, [*expected_files(version), METADATA]).splitlines()
    recorded = (root / CHECKSUMS).read_text().splitlines()
    if actual != recorded:
        raise DistError(f"checksums differ: {', '.join(sorted(set(actual) ^ set(recorded)))}")
    metadata = json.loads((root / METADATA).read_text())
    if metadata["version"] != version:
        raise DistError(f"the files are for version {metadata['version']}, not {version}")
    return metadata["commit"]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("command", choices=["seal", "verify"])
    parser.add_argument("directory", type=Path)
    parser.add_argument("commit")
    options = parser.parse_args()
    try:
        version = common_version(ROOT)
        if options.command == "seal":
            seal(options.directory, version, options.commit)
        commit = verify(options.directory, version)
        if commit != options.commit:
            raise DistError(f"the files are from commit {commit}, not {options.commit}")
        print(f"{version} {commit}")
    except (DistError, VersionError) as error:
        sys.exit(f"error: {error}")


if __name__ == "__main__":
    main()
