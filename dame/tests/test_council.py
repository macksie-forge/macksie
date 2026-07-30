import threading
import time
import unittest
from unittest.mock import patch

from dame.council import _failed, _parallel_turn, _progress_lines


class ParallelCouncilTests(unittest.TestCase):
    def test_members_start_together(self):
        barrier = threading.Barrier(3)

        def answer(agent, prompt, *, timeout):
            barrier.wait(timeout=1)
            return f"{agent}: {prompt}"

        with patch("dame.council._call", side_effect=answer):
            responses = _parallel_turn(
                ["dame", "groq", "gemini"],
                {"dame": "one", "groq": "two", "gemini": "three"},
                timeout=2,
            )

        self.assertEqual(set(responses), {"dame", "groq", "gemini"})
        self.assertEqual(responses["groq"], "groq: two")

    def test_fast_failure_does_not_discard_successful_members(self):
        def answer(agent, _prompt, *, timeout):
            if agent == "gemini":
                return "Gemini request failed: no connection"
            time.sleep(0.01)
            return "usable advice"

        with patch("dame.council._call", side_effect=answer):
            responses = _parallel_turn(
                ["gemini", "dame"],
                {"gemini": "topic", "dame": "topic"},
                timeout=2,
            )

        self.assertTrue(_failed(responses["gemini"]))
        self.assertFalse(_failed(responses["dame"]))

    def test_progress_is_labeled_as_elapsed_time_and_provider_state(self):
        lines = _progress_lines(
            ["dame", "groq"],
            {"dame": "THINKING", "groq": "DONE"},
            elapsed=5.0,
            timeout=20,
        )
        display = "\n".join(lines)
        self.assertIn("5.0s elapsed / 20s deadline", display)
        self.assertIn("DAME", display)
        self.assertIn("THINKING", display)
        self.assertIn("GROQ", display)
        self.assertIn("DONE", display)
        self.assertIn("Ctrl+C", display)


if __name__ == "__main__":
    unittest.main()
