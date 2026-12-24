import base64
import hashlib
import json
import sys
import tempfile
import unittest
import urllib.error
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "release"))

import registry

SHA = hashlib.sha256(b"payload").hexdigest()
INTEGRITY = "sha512-" + base64.b64encode(hashlib.sha512(b"payload").digest()).decode()


class RegistryTest(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.directory = Path(temporary.name)

    def write(self, *names):
        for name in names:
            (self.directory / name).write_bytes(b"payload")

    def missing(self, name, response):
        return registry.missing_files(name, "1.2.3", self.directory, lambda url: response)

    def test_a_new_package_needs_every_file(self):
        self.write("packed-arena-1.2.3.crate")
        self.assertEqual(["packed-arena-1.2.3.crate"], self.missing("crates", None))

    def test_an_identical_published_file_is_complete(self):
        cases = {
            "crates": ("packed-arena-1.2.3.crate", {"version": {"checksum": SHA}}),
            "npm": ("packed-arena-1.2.3.tgz", {"versions": {"1.2.3": {"dist": {"integrity": INTEGRITY}}}}),
            "pypi": (
                "packed_arena-1.2.3.tar.gz",
                {"urls": [{"filename": "packed_arena-1.2.3.tar.gz", "digests": {"sha256": SHA}}]},
            ),
            "rubygems": ("packed_arena-1.2.3.gem", [{"number": "1.2.3", "platform": "ruby", "sha": SHA}]),
        }
        for name, (filename, response) in cases.items():
            with self.subTest(name):
                self.write(filename)
                self.assertEqual([], self.missing(name, response))
                (self.directory / filename).unlink()

    def test_a_partial_release_needs_only_the_absent_platforms(self):
        self.write("packed_arena-1.2.3.gem", "packed_arena-1.2.3-arm64-darwin.gem")
        response = [
            {"number": "1.2.3", "platform": "arm64-darwin", "sha": SHA},
            {"number": "1.2.2", "platform": "ruby", "sha": "0"},
        ]
        self.assertEqual(["packed_arena-1.2.3.gem"], self.missing("rubygems", response))

    def test_a_different_published_file_stops_the_release(self):
        self.write("packed-arena-1.2.3.crate")
        with self.assertRaisesRegex(registry.RegistryError, "different contents"):
            self.missing("crates", {"version": {"checksum": "0" * 64}})

    def test_an_unexpected_published_file_stops_the_release(self):
        self.write("packed_arena-1.2.3.tar.gz")
        response = {"urls": [{"filename": "packed_arena-1.2.3-py3-none-any.whl", "digests": {"sha256": SHA}}]}
        with self.assertRaisesRegex(registry.RegistryError, "not part of this release"):
            self.missing("pypi", response)

    def test_an_empty_directory_is_an_error(self):
        with self.assertRaisesRegex(registry.RegistryError, "no files"):
            self.missing("npm", None)

    def test_wait_returns_after_the_files_appear(self):
        self.write("packed-arena-1.2.3.crate")
        responses = iter([None, {"version": {"checksum": SHA}}])
        pauses = []
        registry.wait_until_published(
            "crates", "1.2.3", self.directory, lambda url: next(responses), attempts=3, pause=pauses.append
        )
        self.assertEqual(1, len(pauses))

    def test_attestations_beside_the_files_are_not_release_files(self):
        self.write("packed_arena-1.2.3.tar.gz", "packed_arena-1.2.3.tar.gz.publish.attestation")
        response = {"urls": [{"filename": "packed_arena-1.2.3.tar.gz", "digests": {"sha256": SHA}}]}
        self.assertEqual([], self.missing("pypi", response))

    def test_npm_uses_the_document_that_installs_use(self):
        self.write("packed-arena-1.2.3.tgz")
        urls = []
        document = {"versions": {"1.2.3": {"dist": {"integrity": INTEGRITY}}}}
        self.assertEqual([], registry.missing_files("npm", "1.2.3", self.directory, lambda url: urls.append(url) or document))
        self.assertEqual(["https://registry.npmjs.org/packed-arena"], urls)
        self.assertEqual(["packed-arena-1.2.3.tgz"], self.missing("npm", {"versions": {"0.0.0-stage": {}}}))

    def test_wait_continues_after_a_temporary_error(self):
        self.write("packed-arena-1.2.3.crate")
        for error in [TimeoutError("slow"), urllib.error.URLError("reset"), json.JSONDecodeError("bad", "", 0)]:
            with self.subTest(type(error).__name__):
                results = iter([error, {"version": {"checksum": SHA}}])

                def fetch(url, results=results):
                    result = next(results)
                    if isinstance(result, Exception):
                        raise result
                    return result

                registry.wait_until_published(
                    "crates", "1.2.3", self.directory, fetch, attempts=2, pause=lambda seconds: None
                )

    def test_wait_stops_at_once_when_the_contents_differ(self):
        self.write("packed-arena-1.2.3.crate")
        pauses = []
        with self.assertRaisesRegex(registry.RegistryError, "different contents"):
            registry.wait_until_published(
                "crates",
                "1.2.3",
                self.directory,
                lambda url: {"version": {"checksum": "0" * 64}},
                attempts=3,
                pause=pauses.append,
            )
        self.assertEqual([], pauses)

    def test_wait_fails_when_the_files_do_not_appear(self):
        self.write("packed-arena-1.2.3.crate")
        with self.assertRaisesRegex(registry.RegistryError, "packed-arena-1.2.3.crate"):
            registry.wait_until_published(
                "crates", "1.2.3", self.directory, lambda url: None, attempts=2, pause=lambda seconds: None
            )


if __name__ == "__main__":
    unittest.main()
