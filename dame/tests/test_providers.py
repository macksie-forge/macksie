import json
import unittest
from unittest.mock import patch

from dame.providers import (
    ask_claude_cli,
    ask_codex,
    ask_codex_read_only,
    ask_codex_game,
    ask_opencode,
    _opencode_text,
    registry,
    summon_interactive,
)


class MissingBinaryTests(unittest.TestCase):
    def test_ask_codex_reports_missing_binary_instead_of_hanging(self):
        with patch("shutil.which", return_value=None):
            answer, model = ask_codex("do something")
        self.assertIn("not installed", answer)
        self.assertEqual(model, "codex exec")

    @patch("dame.providers._run_cli", return_value=("advice", ""))
    def test_council_codex_is_ephemeral_and_read_only(self, run_cli):
        answer, model = ask_codex_read_only("review")
        self.assertEqual(answer, "advice")
        command = run_cli.call_args.args[0]
        self.assertIn("--ephemeral", command)
        self.assertEqual(command[command.index("--sandbox") + 1], "read-only")

    @patch("dame.providers._run_cli")
    def test_opencode_receives_inline_scoped_configuration(self, run_cli):
        run_cli.return_value = (
            '{"type":"text","part":{"type":"text","text":"done"}}',
            "",
        )
        answer, model = ask_opencode(
            "work",
            cwd="/tmp/macksie",
            model="local/test",
            agent="build",
            config={"permission": {"*": "deny"}},
        )
        self.assertEqual(answer, "done")
        self.assertIn("local/test", model)
        command = run_cli.call_args.args[0]
        self.assertIn("--pure", command)
        self.assertNotIn("--auto", command)
        environment = run_cli.call_args.kwargs["environment"]
        self.assertEqual(
            json.loads(environment["OPENCODE_CONFIG_CONTENT"])["permission"]["*"],
            "deny",
        )

    def test_opencode_json_parser_ignores_tools_and_joins_text(self):
        output = "\n".join(
            [
                '{"type":"tool_use","part":{"tool":"read"}}',
                '{"type":"text","part":{"text":"first"}}',
                "not json",
                '{"type":"text","part":{"text":"second"}}',
            ]
        )
        self.assertEqual(_opencode_text(output), "first\n\nsecond")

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
