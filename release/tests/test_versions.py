import shutil
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "release"))

import versions


class VersionsTest(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)
        for relative in versions.VERSION_FILES:
            target = self.root / relative
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy(ROOT / relative, target)

    def test_repository_manifests_agree(self):
        self.assertRegex(versions.common_version(ROOT), r"^\d+\.\d+\.\d+$")

    def test_bump_changes_every_manifest(self):
        versions.bump(self.root, "9.8.7")
        self.assertEqual({"9.8.7"}, set(versions.read_versions(self.root).values()))

    def test_bump_keeps_dependency_versions(self):
        lock = "bindings/python/Cargo.lock"
        before = (self.root / lock).read_text()
        versions.bump(self.root, "9.8.7")
        after = (self.root / lock).read_text()
        self.assertEqual(2, after.count('version = "9.8.7"'))
        self.assertEqual(before.count('name = "pyo3"'), after.count('name = "pyo3"'))

    def test_rejects_a_manifest_that_differs(self):
        manifest = self.root / "Cargo.toml"
        current = versions.common_version(self.root)
        manifest.write_text(manifest.read_text().replace(f'version = "{current}"', 'version = "9.9.9"', 1))
        with self.assertRaisesRegex(versions.VersionError, "Cargo.toml"):
            versions.common_version(self.root)

    def test_tag_must_match_the_version(self):
        version = versions.common_version(self.root)
        self.assertEqual(version, versions.check_tag(self.root, f"v{version}"))
        for tag in [version, "v9.9.9", f"v{version}-rc1", ""]:
            with self.assertRaises(versions.VersionError):
                versions.check_tag(self.root, tag)

    def test_bump_rejects_an_unstable_or_malformed_version(self):
        for value in ["1.2", "v1.2.3", "1.2.3-rc.1", "01.2.3"]:
            with self.assertRaises(versions.VersionError):
                versions.bump(self.root, value)


if __name__ == "__main__":
    unittest.main()
