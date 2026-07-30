import io
import json
import os
import tempfile
import unittest
from contextlib import redirect_stdout
from pathlib import Path
from unittest.mock import patch

from dame.config import Settings
from dame.health import HealthResult
from dame.main import (
    DEFAULT_DELEGATION_ORDER,
    gated_to_proceed,
    delegation_order,
    ensure_roundtable_structure,
    label_local_analysis,
    job_envelope,
    model_scout_envelope,
    recent_memory,
    record,
    roundtable_fallback,
    roundtable_judge_prompt,
    run_delegate,
    do_summon,
    unusable_answer,
)
from dame.routing import Route


class GatedToProceedTests(unittest.TestCase):
    def test_advise_never_acts(self):
        settings = Settings(autonomy="advise")
        self.assertFalse(gated_to_proceed(settings, "Proceed?"))

    def test_assist_asks_and_respects_the_answer(self):
        settings = Settings(autonomy="assist")
        with patch("builtins.input", return_value="y"):
            self.assertTrue(gated_to_proceed(settings, "Proceed?"))
        with patch("builtins.input", return_value="n"):
            self.assertFalse(gated_to_proceed(settings, "Proceed?"))

    def test_work_always_acts_without_asking(self):
        settings = Settings(autonomy="work")
        with patch("builtins.input", side_effect=AssertionError("should not ask")):
            self.assertTrue(gated_to_proceed(settings, "Proceed?"))


class SummonTests(unittest.TestCase):
    @patch("dame.main.summon", return_value=(True, "codex session complete"))
    def test_explicit_summon_opens_tool_without_second_prompt(self, mock_summon):
        with patch("builtins.input", side_effect=AssertionError("should not ask")):
            do_summon("codex", Settings(safety="regular", autonomy="assist"))
        mock_summon.assert_called_once()

    @patch("dame.main.summon")
    def test_safe_mode_blocks_online_agents(self, mock_summon):
        do_summon("claude", Settings(safety="safe"))
        mock_summon.assert_not_called()

    @patch("dame.main.summon", return_value=(True, "GIMP launched"))
    def test_gui_apps_are_not_blocked_by_safe_mode(self, mock_summon):
        """GUI apps like gimp/chrome are not online AI agents — safe mode doesn't block them."""
        do_summon("gimp", Settings(safety="safe"))
        mock_summon.assert_called_once()

    @patch("dame.main.summon", return_value=(False, "blorp is not installed or not on PATH"))
    def test_missing_tool_reports_error(self, mock_summon):
        import io
        from contextlib import redirect_stdout
        buf = io.StringIO()
        with redirect_stdout(buf):
            do_summon("blorp", Settings())
        self.assertIn("Summoning failed", buf.getvalue())


class ConversationMemoryTests(unittest.TestCase):
    def test_recent_memory_is_bounded_and_ignores_malformed_lines(self):
        with tempfile.TemporaryDirectory() as temporary:
            history = Path(temporary) / "conversation.jsonl"
            entries = [
                {"prompt": f"question {index}", "answer": f"answer {index}"}
                for index in range(6)
            ]
            history.write_text(
                "\n".join(
                    [json.dumps(entries[0]), "not json"]
                    + [json.dumps(entry) for entry in entries[1:]]
                ),
                encoding="utf-8",
            )
            with patch.dict(os.environ, {"DAME_HOME": temporary}):
                memory = recent_memory()

        self.assertNotIn("question 0", memory)
        self.assertNotIn("question 1", memory)
        self.assertIn("question 2", memory)
        self.assertIn("question 5", memory)
        self.assertIn("not verified evidence", memory)

    def test_record_fails_softly_when_history_is_unwritable(self):
        selected = Route("ollama", "local", "general", "test")
        with tempfile.NamedTemporaryFile() as not_a_directory:
            with patch.dict(os.environ, {"DAME_HOME": not_a_directory.name}):
                self.assertFalse(record("hello", "greetings", selected, "test-model"))


class JobEnvelopeTests(unittest.TestCase):
    def test_includes_macksie_context_and_request(self):
        selected = Route("codex", "cloud", "code", "test")
        envelope = job_envelope("codex", "implement the thing", selected)
        self.assertIn("implement the thing", envelope)
        self.assertIn("Macksie", envelope)
        self.assertIn("Do not commit, push, deploy", envelope)

    def test_roundtable_judge_must_choose_a_decision(self):
        prompt = roundtable_judge_prompt("What next?", "Build Com", "Build Git")
        self.assertIn("Judge the claims", prompt)
        self.assertIn("DECISION", prompt)
        self.assertIn("NEXT ACTION", prompt)

    def test_empty_model_output_is_unusable(self):
        self.assertTrue(unusable_answer("The local model returned an empty response."))
        self.assertFalse(unusable_answer("Use authenticated reverse proxies."))

    def test_roundtable_fallback_never_claims_consensus(self):
        answer = roundtable_fallback(
            "The local model returned an empty response.",
            "Install Gitea.",
        )
        self.assertIn("not a Round Table decision", answer)
        self.assertIn("verify every referenced repository path", answer)

    def test_roundtable_structure_adds_missing_next_action(self):
        answer = ensure_roundtable_structure(
            "AGREEMENT\nYes\nDISAGREEMENT\nNone\nDECISION\nBuild it."
        )
        self.assertIn("NEXT ACTION", answer)

    def test_roundtable_structure_rejects_missing_decision(self):
        answer = ensure_roundtable_structure("AGREEMENT\nYes")
        self.assertIn("not a Round Table decision", answer)

    def test_grounded_local_answer_declares_evidence_limit(self):
        answer = label_local_analysis("The files exist.", True)
        self.assertIn("repository evidence inspected", answer)
        self.assertIn("live services not checked", answer)

    def test_ordinary_local_answer_is_not_noisily_labeled(self):
        self.assertEqual(label_local_analysis("A fun idea.", False), "A fun idea.")

    def test_risky_local_claim_gets_deterministic_warning(self):
        answer = label_local_analysis("Everything is deployed and running.", True)
        self.assertIn("not proven", answer)
        self.assertIn("Treat that claim as unverified", answer)

    def test_provider_scout_is_read_only_and_privacy_scoped(self):
        envelope = model_scout_envelope()
        self.assertIn("Do not install, download, edit, deploy, or sign up", envelope)
        self.assertIn("Do not send repository contents", envelope)
        self.assertIn("primary sources", envelope)


class DelegationOrderTests(unittest.TestCase):
    def test_defaults_when_no_override_set(self):
        with patch.dict(os.environ, {}, clear=False):
            os.environ.pop("DAME_DELEGATE_ORDER", None)
            self.assertEqual(delegation_order(), DEFAULT_DELEGATION_ORDER)

    def test_env_override_is_parsed_and_trimmed(self):
        with patch.dict(os.environ, {"DAME_DELEGATE_ORDER": "groq, kiro ,claude"}):
            self.assertEqual(delegation_order(), ("groq", "kiro", "claude"))


class RunDelegateTests(unittest.TestCase):
    def test_rejects_empty_goal(self):
        with self.assertRaises(ValueError):
            run_delegate("   ", Settings())

    def test_safe_mode_refuses_to_leave_the_device(self):
        with self.assertRaises(PermissionError):
            run_delegate("plan the next milestone", Settings(safety="safe"))

    @patch("dame.main.ask_groq", return_value=("Plan: do the thing.", "groq/llama-3.3-70b-versatile"))
    @patch("dame.main.pick_first_available")
    def test_dispatches_the_real_goal_to_the_provider_that_passed_health_check(
        self, pick_first_available, ask_groq
    ):
        chosen = HealthResult("groq", "ok", "OK", "groq/llama-3.3-70b-versatile")
        skipped = HealthResult("claude", "rate_limited", "Claude CLI request failed: quota exceeded", "claude -p")
        pick_first_available.return_value = (chosen, [skipped, chosen])

        buffer = io.StringIO()
        with redirect_stdout(buffer):
            run_delegate("plan the next milestone", Settings())

        output = buffer.getvalue()
        self.assertIn("skipped claude", output)
        self.assertIn("Delegating to GROQ", output)
        self.assertIn("Plan: do the thing.", output)
        ask_groq.assert_called_once()
        self.assertIn("plan the next milestone", ask_groq.call_args.args[0])

    @patch("dame.main.ask_local", return_value=("Local plan.", "qwen3.5:4b"))
    @patch("dame.main.pick_first_available")
    def test_falls_back_to_local_brain_when_nobody_is_available(
        self, pick_first_available, ask_local
    ):
        skipped = HealthResult("claude", "timeout", "claude timed out after 20s", "claude -p")
        pick_first_available.return_value = (None, [skipped])

        buffer = io.StringIO()
        with redirect_stdout(buffer):
            run_delegate("plan the next milestone", Settings())

        output = buffer.getvalue()
        self.assertIn("falling back to the local brain", output)
        self.assertIn("Local plan.", output)
        ask_local.assert_called_once()


if __name__ == "__main__":
    unittest.main()
