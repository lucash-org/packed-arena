import re
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
RETRY = ROOT / "release/retry.sh"
WORKFLOW = ROOT / ".github/workflows/verify-registries.yml"
INSTALL = re.compile(r"cargo add |pip install |gem install |npm install ")


class RetryTest(unittest.TestCase):
    def run_until(self, successful_attempt):
        with tempfile.TemporaryDirectory() as directory:
            calls = Path(directory) / "calls"
            script = f'echo "$1" >> "{calls}"; [ "$(wc -l < "{calls}")" -ge {successful_attempt} ] || exit 7'
            result = subprocess.run(
                ["bash", str(RETRY), "bash", "-c", script, "script", "two words"],
                env={"PATH": "/usr/bin:/bin", "RETRY_ATTEMPTS": "3", "RETRY_PAUSE": "0"},
                check=False,
                capture_output=True,
                text=True,
            )
            return result.returncode, calls.read_text().splitlines()

    def test_a_successful_command_runs_once(self):
        self.assertEqual((0, ["two words"]), self.run_until(1))

    def test_a_failed_command_runs_again_until_it_succeeds(self):
        self.assertEqual((0, ["two words"] * 3), self.run_until(3))

    def test_the_last_failure_keeps_its_status(self):
        self.assertEqual((7, ["two words"] * 3), self.run_until(4))

    def test_invalid_overrides_do_not_run_the_command(self):
        for variable, values in {
            "RETRY_ATTEMPTS": ["0", "-1", "01", "1+2", "1000000000", "a[$(echo INJECTED >&2)]"],
            "RETRY_PAUSE": ["-1", "--help", "soon"],
        }.items():
            for value in values:
                with self.subTest(variable=variable, value=value):
                    env = {"PATH": "/usr/bin:/bin", "RETRY_ATTEMPTS": "1", "RETRY_PAUSE": "0"}
                    env[variable] = value
                    result = subprocess.run(
                        ["bash", str(RETRY), "echo", "COMMAND_RAN"],
                        env=env, check=False, capture_output=True, text=True,
                    )
                    self.assertEqual(2, result.returncode)
                    self.assertIn(variable, result.stderr)
                    self.assertNotIn("INJECTED", result.stderr)
                    self.assertNotIn("COMMAND_RAN", result.stdout)

    def test_a_missing_command_fails(self):
        result = subprocess.run(
            ["bash", str(RETRY)], env={"PATH": "/usr/bin:/bin"},
            check=False, capture_output=True, text=True,
        )
        self.assertEqual(2, result.returncode)


class VerifyWorkflowTest(unittest.TestCase):
    def test_every_registry_install_tries_again(self):
        installs = [line.strip() for line in WORKFLOW.read_text().splitlines() if INSTALL.search(line)]
        self.assertEqual(6, len(installs))
        for install in installs:
            with self.subTest(install):
                self.assertTrue(install.startswith('bash "$GITHUB_WORKSPACE/release/retry.sh" '))


if __name__ == "__main__":
    unittest.main()
