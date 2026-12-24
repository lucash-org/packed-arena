import re
import unittest
from pathlib import Path

WORKFLOW = Path(__file__).resolve().parents[2] / ".github/workflows/release.yml"


class ReleaseWorkflowTest(unittest.TestCase):
    def setUp(self):
        self.workflow = WORKFLOW.read_text()

    def job(self, name):
        return re.search(rf"(?ms)^  {name}:\n(.*?)(?=^  \S|\Z)", self.workflow).group(1)

    def test_rubygems_credentials_are_set_once_per_job(self):
        self.assertEqual(1, self.job("publish-rubygems").count("rubygems/configure-rubygems-credentials@"))

    def test_only_the_github_token_is_a_stored_credential(self):
        self.assertNotIn("secrets.", self.workflow)

    def test_every_publish_job_uses_the_release_environment(self):
        for name in ["crates", "npm", "pypi", "rubygems"]:
            with self.subTest(name):
                self.assertIn("name: release\n", self.job(f"publish-{name}"))
                self.assertIn("id-token: write\n", self.job(f"publish-{name}"))


if __name__ == "__main__":
    unittest.main()
