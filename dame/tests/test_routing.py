import unittest

from dame.config import Settings
from dame.routing import route


class RoutingTests(unittest.TestCase):
    def test_smallest_brain_uses_whisper(self):
        result = route("Use your smallest brain", Settings())
        self.assertEqual((result.provider, result.mode), ("ollama", "whisper"))

    def test_smarter_stays_local_and_uses_deep(self):
        result = route("Be smarter about this", Settings())
        self.assertEqual((result.provider, result.mode), ("ollama", "deep"))

    def test_explicit_claude_request(self):
        result = route("Ask Claude to review this", Settings())
        self.assertEqual(result.provider, "claude")

    def test_explicit_codex_request_creates_handoff(self):
        result = route("Ask Codex to implement this", Settings())
        self.assertEqual(result.provider, "codex")

    def test_code_task_selects_coder(self):
        result = route("Implement this Rust patch", Settings())
        self.assertEqual(result.task, "code")

    def test_offline_overrides_cloud_setting(self):
        result = route("Stay offline and think carefully", Settings(intelligence="cloud"))
        self.assertEqual(result.provider, "ollama")

    def test_ops_task_detected(self):
        result = route("Is the directory server healthy and reachable?", Settings())
        self.assertEqual(result.task, "ops")

    def test_regular_ops_task_routes_to_claude(self):
        result = route(
            "Check whether the core is online and reachable",
            Settings(),
        )
        self.assertEqual((result.provider, result.task), ("claude", "ops"))

    def test_safe_mode_overrides_even_explicit_online_request(self):
        result = route(
            "Ask Claude to check whether the core is online",
            Settings(safety="safe"),
        )
        self.assertEqual(result.provider, "ollama")
        self.assertIn("safe mode", result.reason)

    def test_regular_code_task_routes_to_codex(self):
        result = route("Implement this Rust patch", Settings())
        self.assertEqual(result.provider, "codex")


if __name__ == "__main__":
    unittest.main()
