import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


class CIWorkflowTest(unittest.TestCase):
    def setUp(self):
        self.workflow = (ROOT / ".github/workflows/ci.yml").read_text()

    def job(self, name):
        return re.search(rf"(?ms)^  {name}:\n(.*?)(?=^  \S|\Z)", self.workflow).group(1)

    def action(self, name):
        return (ROOT / ".github/actions" / name / "action.yml").read_text()

    def test_mac_arm_consumers_are_not_replaced_with_other_platforms(self):
        mac15 = self.job("arm64-macos-15")
        mac26 = self.job("arm64-macos-26")
        self.assertIn("runs-on: macos-15\n", mac15)
        self.assertIn("runs-on: macos-26\n", mac26)
        self.assertIn("platform: arm64-darwin\n", mac15)
        self.assertIn("platform: arm64-darwin\n", mac26)
        self.assertIn("artifact-os: macos-15\n", mac15)
        self.assertIn("needs: [source-gem, wheel]\n", mac15)
        self.assertIn("needs: arm64-macos-15\n", mac26)
        self.assertLess(mac15.index("/build-native-gem"), mac15.index("/test-wheel"))
        self.assertLess(mac26.index("/test-core"), mac26.index("/test-native-gems"))
        wheel = self.job("wheel")
        self.assertIn("{ os: macos-26, target: aarch64, artifact_os: macos-15 }", wheel)
        self.assertIn("MACOSX_DEPLOYMENT_TARGET=11.0", wheel)

    def test_original_consumer_versions_and_checks_are_retained(self):
        wheel = self.action("test-wheel")
        self.assertIn("name: dist-pypi-${{ inputs.artifact-os }}", wheel)
        for version in ("3.9", "3.15"):
            self.assertIn(f"python-version: '{version}'", wheel)
            self.assertIn(f'python -m venv "$RUNNER_TEMP/wheel-{version}"', wheel)
        self.assertEqual(2, wheel.count("--no-index --find-links dist/pypi --only-binary :all:"))
        self.assertEqual(2, wheel.count("unittest discover -s bindings/python/tests -v"))
        self.assertEqual(2, wheel.count("test/consumers/python/consumer.py"))
        producer = self.action("build-native-gem")
        consumer = self.action("test-native-gems")
        for version in ("3.1", "3.2", "3.3", "3.4", "4.0"):
            self.assertIn(f"ruby-version: '{version}'", producer)
            self.assertIn(f"ruby-version: '{version}'", consumer)
        self.assertIn("name: dist-rubygems-${{ inputs.platform }}", producer)
        self.assertIn("name: dist-rubygems-${{ inputs.platform }}", consumer)
        self.assertIn("if-no-files-found: error", producer)
        self.assertIn("gem install --local", self.action("test-native-gem"))
        self.assertIn("cargo test --locked", self.action("test-core"))
        self.assertIn('cargo "+$oldest" test --locked', self.action("test-core"))

    def test_release_gate_requires_both_combined_jobs_and_inventory(self):
        release = self.job("release-files")
        self.assertIn("      - arm64-macos-15\n", release)
        self.assertIn("      - arm64-macos-26\n", release)
        self.assertIn("      - native-gem\n", release)
        self.assertIn("      - native-gem-test\n", release)
        self.assertIn("      - wheel\n", release)
        self.assertIn("      - wheel-test\n", release)
        self.assertIn("pattern: dist-*", release)
        self.assertIn('release/dist.py seal dist "$GITHUB_SHA"', release)
        self.assertNotIn("continue-on-error:", self.workflow)


if __name__ == "__main__":
    unittest.main()
