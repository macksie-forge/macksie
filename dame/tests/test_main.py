import os
import tempfile
import unittest
from unittest.mock import patch

from dame.config import Settings
from dame.main import gated_to_proceed, job_envelope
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


class JobEnvelopeTests(unittest.TestCase):
    def test_includes_macksie_context_and_request(self):
        selected = Route("codex", "cloud", "code", "test")
        envelope = job_envelope("codex", "implement the thing", selected)
        self.assertIn("implement the thing", envelope)
        self.assertIn("Macksie", envelope)
        self.assertIn("Do not commit, push, deploy", envelope)


if __name__ == "__main__":
    unittest.main()
