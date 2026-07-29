import os
import tempfile
import unittest
from unittest.mock import patch

from dame.config import Settings
from dame.main import (
    gated_to_proceed,
    ensure_roundtable_structure,
    label_local_analysis,
    job_envelope,
    model_scout_envelope,
    roundtable_fallback,
    roundtable_judge_prompt,
    summon_aid,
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


class SummonAidTests(unittest.TestCase):
    @patch("dame.main.summon_interactive", return_value=(True, "codex shift complete"))
    def test_explicit_summon_opens_provider_without_second_prompt(self, summon):
        with patch("builtins.input", side_effect=AssertionError("should not ask")):
            summon_aid("codex", Settings(safety="regular", autonomy="assist"))
        summon.assert_called_once()

    @patch("dame.main.summon_interactive")
    def test_safe_mode_blocks_online_summon(self, summon):
        summon_aid("claude", Settings(safety="safe"))
        summon.assert_not_called()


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


if __name__ == "__main__":
    unittest.main()
