import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "release"))

import dist

SHA = "a" * 40


class DistTest(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)
        for relative in dist.expected_files("1.2.3"):
            target = self.root / relative
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_text(relative)

    def test_seal_then_verify(self):
        dist.seal(self.root, "1.2.3", SHA)
        self.assertEqual(SHA, dist.verify(self.root, "1.2.3"))

    def test_checksums_name_files_as_a_release_page_serves_them(self):
        dist.seal(self.root, "1.2.3", SHA)
        lines = (self.root / "SHA256SUMS").read_text().splitlines()
        self.assertIn("packed-arena-1.2.3.crate", [line.split("  ")[1] for line in lines])

    def test_seal_rejects_a_missing_artifact(self):
        (self.root / "npm/packed-arena-1.2.3.tgz").unlink()
        with self.assertRaisesRegex(dist.DistError, "missing.*npm/packed-arena-1.2.3.tgz"):
            dist.seal(self.root, "1.2.3", SHA)

    def test_seal_rejects_an_extra_artifact(self):
        (self.root / "npm/other.tgz").write_text("other")
        with self.assertRaisesRegex(dist.DistError, "unexpected.*npm/other.tgz"):
            dist.seal(self.root, "1.2.3", SHA)

    def test_verify_rejects_a_changed_artifact(self):
        dist.seal(self.root, "1.2.3", SHA)
        (self.root / "npm/packed-arena-1.2.3.tgz").write_text("changed")
        with self.assertRaisesRegex(dist.DistError, "packed-arena-1.2.3.tgz"):
            dist.verify(self.root, "1.2.3")


if __name__ == "__main__":
    unittest.main()
