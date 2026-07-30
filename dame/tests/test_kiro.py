import unittest
from unittest.mock import patch

from dame.config import Settings
from dame.providers import ask_kiro_cli, registry, summon
from dame.routing import route


class KiroProviderTests(unittest.TestCase):
    @patch("dame.providers._run_cli", return_value=("Kiro answers", ""))
    def test_consultation_is_noninteractive_without_automatic_tool_trust(self, run_cli):
        answer, model = ask_kiro_cli("review this architecture")

        self.assertEqual(answer, "Kiro answers")
        self.assertEqual(model, "kiro-cli chat")
        self.assertEqual(
            run_cli.call_args.args[0],
            [
                "kiro-cli",
                "chat",
                "--agent",
                "macksie",
                "--no-interactive",
                "review this architecture",
            ],
        )

    @patch(
        "dame.providers._run_cli",
        return_value=("Kiro is having trouble responding right now: dispatch failure", ""),
    )
    def test_zero_exit_transport_failure_is_reported(self, _run_cli):
        answer, _model = ask_kiro_cli("hello")

        self.assertTrue(answer.startswith("Kiro CLI request failed:"))

    @patch("dame.providers._run_cli", return_value=("work complete", ""))
    def test_tool_enabled_shift_uses_supported_kiro_trust_flag(self, run_cli):
        ask_kiro_cli("implement this", allow_tools=True)

        self.assertEqual(
            run_cli.call_args.args[0],
            [
                "kiro-cli",
                "chat",
                "--agent",
                "macksie",
                "--no-interactive",
                "--trust-all-tools",
                "implement this",
            ],
        )

    @patch("dame.providers.shutil.which")
    def test_registry_detects_installed_kiro_cli(self, which):
        which.side_effect = lambda name: (
            "/usr/bin/kiro-cli" if name == "kiro-cli" else None
        )

        kiro = next(provider for provider in registry("local") if provider.name == "kiro")

        self.assertTrue(kiro.configured)
        self.assertFalse(kiro.private)

    def test_explicit_request_routes_to_kiro(self):
        selected = route("Ask Kiro to examine this architecture", Settings())

        self.assertEqual(selected.provider, "kiro")
        self.assertEqual(selected.reason, "explicit Kiro consultation")

    def test_safe_mode_keeps_explicit_kiro_request_local(self):
        selected = route(
            "Ask Kiro to examine this architecture",
            Settings(safety="safe"),
        )

        self.assertEqual(selected.provider, "ollama")

    @patch("dame.providers.subprocess.run")
    @patch("dame.providers.shutil.which", return_value="/usr/bin/kiro-cli")
    def test_interactive_summon_enters_kiro_chat(self, _which, run):
        run.return_value.returncode = 0

        succeeded, detail = summon("kiro", "/tmp/macksie")

        self.assertTrue(succeeded)
        self.assertIn("session complete", detail)
        run.assert_called_once_with(
            ["/usr/bin/kiro-cli", "chat", "--agent", "macksie"],
            cwd="/tmp/macksie",
            check=False,
        )


if __name__ == "__main__":
    unittest.main()
