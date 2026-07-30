import unittest
from unittest.mock import patch

from dame.health import HealthResult, check_all, check_provider, pick_first_available, render


class ClassificationTests(unittest.TestCase):
    @patch("dame.health.ask_claude_cli", return_value=("OK", "claude -p"))
    def test_healthy_provider_reports_ok(self, _ask):
        result = check_provider("claude")
        self.assertEqual(result.status, "ok")
        self.assertEqual(result.name, "claude")

    @patch(
        "dame.health.ask_groq",
        return_value=(
            "Groq (llm) request failed: llm exited 1: Error: rate limit exceeded, "
            "please retry after 30s",
            "groq/llama-3.3-70b-versatile",
        ),
    )
    def test_rate_limited_provider_is_distinguished_from_generic_error(self, _ask):
        result = check_provider("groq")
        self.assertEqual(result.status, "rate_limited")

    @patch(
        "dame.health.ask_gemini_llm",
        return_value=(
            "Gemini (llm) request failed: llm exited 1: 429 RESOURCE_EXHAUSTED: quota exceeded",
            "gemini/gemini-flash-latest",
        ),
    )
    def test_quota_markers_also_classify_as_rate_limited(self, _ask):
        result = check_provider("gemini")
        self.assertEqual(result.status, "rate_limited")

    @patch(
        "dame.health.ask_claude_cli",
        return_value=("Claude CLI request failed: claude is not installed or not on PATH", "claude -p"),
    )
    def test_missing_binary_is_not_installed_not_an_error(self, _ask):
        result = check_provider("claude")
        self.assertEqual(result.status, "not_installed")

    @patch(
        "dame.health.ask_codex_read_only",
        return_value=("Codex request failed: codex timed out after 20s", "codex exec (read-only)"),
    )
    def test_timeout_is_its_own_status(self, _ask):
        result = check_provider("codex")
        self.assertEqual(result.status, "timeout")

    @patch(
        "dame.health.ask_kiro_cli",
        return_value=("Kiro request failed: kiro-cli exited 1: internal server error", "kiro-cli chat"),
    )
    def test_generic_failure_is_a_plain_error(self, _ask):
        result = check_provider("kiro")
        self.assertEqual(result.status, "error")

    def test_unknown_provider_name_returns_error_result_instead_of_raising(self):
        result = check_provider("not-a-real-provider")
        self.assertEqual(result.status, "error")

    @patch("dame.health.ask_claude_cli", side_effect=RuntimeError("boom"))
    def test_probe_never_raises_even_if_provider_call_does(self, _ask):
        result = check_provider("claude")
        self.assertEqual(result.status, "error")
        self.assertIn("boom", result.detail)


class CheckAllTests(unittest.TestCase):
    @patch("dame.health.ask_local", return_value=("OK", "qwen2.5:1.5b"))
    @patch("dame.health.ask_claude_cli", return_value=("OK", "claude -p"))
    def test_checks_multiple_providers_concurrently_in_requested_order(self, _claude, _local):
        results = check_all(("claude", "ollama"))
        self.assertEqual([r.name for r in results], ["claude", "ollama"])
        self.assertTrue(all(r.status == "ok" for r in results))

    def test_empty_names_returns_empty_list(self):
        self.assertEqual(check_all(()), [])


class PickFirstAvailableTests(unittest.TestCase):
    @patch(
        "dame.health.ask_claude_cli",
        return_value=("Claude CLI request failed: quota exceeded, 429", "claude -p"),
    )
    @patch("dame.health.ask_groq", return_value=("OK", "groq/llama-3.3-70b-versatile"))
    def test_skips_rate_limited_leader_and_picks_next_healthy_candidate(self, _groq, _claude):
        chosen, results = pick_first_available(("claude", "groq"))
        self.assertIsNotNone(chosen)
        self.assertEqual(chosen.name, "groq")
        self.assertEqual({r.name for r in results}, {"claude", "groq"})

    @patch("dame.health.ask_claude_cli", return_value=("OK", "claude -p"))
    @patch("dame.health.ask_groq", return_value=("OK", "groq/llama-3.3-70b-versatile"))
    def test_prefers_earlier_candidate_even_if_later_one_also_healthy(self, _groq, _claude):
        chosen, _results = pick_first_available(("claude", "groq"))
        self.assertEqual(chosen.name, "claude")

    @patch(
        "dame.health.ask_claude_cli",
        return_value=("Claude CLI request failed: quota exceeded", "claude -p"),
    )
    @patch(
        "dame.health.ask_groq",
        return_value=("Groq (llm) request failed: rate limit", "groq/x"),
    )
    def test_returns_none_when_nobody_is_available(self, _groq, _claude):
        chosen, results = pick_first_available(("claude", "groq"))
        self.assertIsNone(chosen)
        self.assertEqual(len(results), 2)


class RenderTests(unittest.TestCase):
    def test_render_includes_summary_count(self):
        results = [
            HealthResult("claude", "ok", "OK", "claude -p"),
            HealthResult("groq", "rate_limited", "Groq (llm) request failed: quota exceeded", "groq/x"),
        ]
        output = render(results)
        self.assertIn("claude", output)
        self.assertIn("OUT OF DATA", output)
        self.assertIn("1/2 councillors answered", output)


if __name__ == "__main__":
    unittest.main()
