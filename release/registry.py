"""Compare release files with the files that a public registry serves."""

import argparse
import base64
import hashlib
import json
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path

RELEASE_SUFFIXES = {".crate", ".gem", ".gz", ".tgz", ".whl"}
TEMPORARY_ERRORS = (urllib.error.URLError, TimeoutError, ConnectionError, json.JSONDecodeError)


class RegistryError(Exception):
    """The registry state does not permit this release to continue."""


def hexadecimal_sha256(contents):
    return hashlib.sha256(contents).hexdigest()


def npm_integrity(contents):
    return "sha512-" + base64.b64encode(hashlib.sha512(contents).digest()).decode()


def crates_files(version, response):
    return {f"packed-arena-{version}.crate": response["version"]["checksum"]}


def npm_files(version, response):
    if version not in response["versions"]:
        return {}
    return {f"packed-arena-{version}.tgz": response["versions"][version]["dist"]["integrity"]}


def pypi_files(version, response):
    return {entry["filename"]: entry["digests"]["sha256"] for entry in response["urls"]}


def gem_filename(version, platform):
    if platform == "ruby":
        return f"packed_arena-{version}.gem"
    return f"packed_arena-{version}-{platform}.gem"


def rubygems_files(version, response):
    return {
        gem_filename(version, entry["platform"]): entry["sha"]
        for entry in response
        if entry["number"] == version
    }


REGISTRIES = {
    "crates": ("https://crates.io/api/v1/crates/packed-arena/{version}", crates_files, hexadecimal_sha256),
    "npm": ("https://registry.npmjs.org/packed-arena", npm_files, npm_integrity),
    "pypi": ("https://pypi.org/pypi/packed-arena/{version}/json", pypi_files, hexadecimal_sha256),
    "rubygems": ("https://rubygems.org/api/v1/versions/packed_arena.json", rubygems_files, hexadecimal_sha256),
}


def fetch_json(url):
    request = urllib.request.Request(url, headers={"User-Agent": "release-check", "Cache-Control": "no-cache"})
    try:
        with urllib.request.urlopen(request, timeout=30) as response:
            return json.load(response)
    except urllib.error.HTTPError as error:
        if error.code == 404:
            return None
        raise


def missing_files(name, version, directory, fetch=fetch_json):
    url, published_files, digest = REGISTRIES[name]
    local = {path.name: digest(path.read_bytes()) for path in sorted(directory.iterdir()) if path.suffix in RELEASE_SUFFIXES}
    if not local:
        raise RegistryError(f"{directory} has no files")
    response = fetch(url.format(version=version))
    published = published_files(version, response) if response is not None else {}
    unexpected = sorted(set(published) - set(local))
    if unexpected:
        raise RegistryError(f"{name} has files that are not part of this release: {', '.join(unexpected)}")
    different = [filename for filename in published if published[filename] != local[filename]]
    if different:
        raise RegistryError(f"{name} has different contents for {', '.join(sorted(different))}")
    return sorted(set(local) - set(published))


def wait_until_published(name, version, directory, fetch=fetch_json, attempts=40, pause=time.sleep):
    problem = "no response"
    for attempt in range(attempts):
        try:
            missing = missing_files(name, version, directory, fetch)
        except TEMPORARY_ERRORS as error:
            problem = f"no usable response: {error}"
        else:
            if not missing:
                return
            problem = f"no {', '.join(missing)}"
        if attempt + 1 < attempts:
            pause(15)
    raise RegistryError(f"{name} has {problem}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("command", choices=["missing", "wait"])
    parser.add_argument("registry", choices=sorted(REGISTRIES))
    parser.add_argument("version")
    parser.add_argument("directory", type=Path)
    options = parser.parse_args()
    try:
        if options.command == "wait":
            wait_until_published(options.registry, options.version, options.directory)
            return
        for filename in missing_files(options.registry, options.version, options.directory):
            print(filename)
    except (RegistryError, *TEMPORARY_ERRORS) as error:
        sys.exit(f"error: {error}")


if __name__ == "__main__":
    main()
