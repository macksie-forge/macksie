import unittest
from unittest.mock import patch

from dame.providers import (
    ask_claude_cli,
    ask_codex,
    ask_codex_game,
    registry,
    summon_interactive,
)


class MissingBinaryTests(unittest.TestCase):
    def test_ask_codex_reports_missing_binary_instead_of_hanging(self):
        with patch("shutil.which", return_value=None):
            answer, model = ask_codex("do something")
        self.assertIn("not installed", answer)
        self.assertEqual(model, "codex exec")

    @patch("dame.providers._run_cli")
    def test_game_generation_uses_ephemeral_read_only_codex(self, run_cli):
        run_cli.return_value = ("{}", "")
        ask_codex_game("make a game")
        command = run_cli.call_args.args[0]
        self.assertIn("--ephemeral", command)
        self.assertEqual(command[command.index("--sandbox") + 1], "read-only")
        self.assertEqual(command[command.index("-C") + 1], "/tmp")

    def test_ask_claude_cli_reports_missing_binary_instead_of_hanging(self):
        with patch("shutil.which", return_value=None):
            answer, model = ask_claude_cli("do something")
        self.assertIn("not installed", answer)
        self.assertEqual(model, "claude -p")

    def test_summon_reports_missing_binary(self):
        with patch("shutil.which", return_value=None):
            succeeded, detail = summon_interactive("codex")
        self.assertFalse(succeeded)
        self.assertIn("not installed", detail)


class InteractiveSummonTests(unittest.TestCase):
    @patch("dame.providers.subprocess.run")
    @patch("dame.providers.shutil.which", return_value="/usr/bin/codex")
    def test_summon_inherits_terminal_and_uses_requested_directory(
        self, _which, run
    ):
        run.return_value.returncode = 0
        succeeded, detail = summon_interactive("codex", "/tmp/macksie")
        self.assertTrue(succeeded)
        self.assertIn("complete", detail)
        run.assert_called_once_with(
            ["codex"], cwd="/tmp/macksie", check=False
        )


class RegistryTests(unittest.TestCase):
    def test_every_provider_declares_capabilities_and_data_policy(self):
        for provider in registry("local"):
            self.assertTrue(provider.kind)
            self.assertTrue(provider.capabilities)
            self.assertTrue(provider.data_policy)


if __name__ == "__main__":
    unittest.main()
