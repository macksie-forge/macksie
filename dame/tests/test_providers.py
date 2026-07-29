import unittest
from unittest.mock import patch

from dame.providers import ask_claude_cli, ask_codex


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


if __name__ == "__main__":
    unittest.main()
