import unittest
from unittest.mock import patch

from dame.providers import ask_claude_cli, ask_codex, registry


class MissingBinaryTests(unittest.TestCase):
    def test_ask_codex_reports_missing_binary_instead_of_hanging(self):
        with patch("shutil.which", return_value=None):
            answer, model = ask_codex("do something")
        self.assertIn("not installed", answer)
        self.assertEqual(model, "codex exec")

    def test_ask_claude_cli_reports_missing_binary_instead_of_hanging(self):
        with patch("shutil.which", return_value=None):
            answer, model = ask_claude_cli("do something")
        self.assertIn("not installed", answer)
        self.assertEqual(model, "claude -p")


class RegistryTests(unittest.TestCase):
    def test_every_provider_declares_capabilities_and_data_policy(self):
        for provider in registry("local"):
            self.assertTrue(provider.kind)
            self.assertTrue(provider.capabilities)
            self.assertTrue(provider.data_policy)


if __name__ == "__main__":
    unittest.main()
