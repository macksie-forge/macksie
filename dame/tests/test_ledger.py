import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from dame import ledger


class LedgerTests(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.home = Path(temporary.name)
        patcher = patch("dame.ledger.data_home", return_value=self.home)
        patcher.start()
        self.addCleanup(patcher.stop)

    def test_record_and_load_round_trips(self):
        ledger.record("claude", "ok", "OK")
        ledger.record("claude", "rate_limited", "quota exceeded")
        outcomes = ledger.load_recent()
        self.assertEqual([o.status for o in outcomes], ["ok", "rate_limited"])

    def test_summarize_counts_ok_and_failed_separately(self):
        ledger.record("claude", "ok", "")
        ledger.record("claude", "ok", "")
        ledger.record("claude", "rate_limited", "quota")
        summary = ledger.summarize()
        self.assertEqual(summary["claude"].ok, 2)
        self.assertEqual(summary["claude"].failed, 1)
        self.assertEqual(summary["claude"].last_status, "rate_limited")

    def test_load_recent_excludes_entries_outside_the_window(self):
        ledger.record("groq", "ok", "")
        outcomes = ledger.load_recent(window_seconds=-1)
        self.assertEqual(outcomes, [])

    def test_render_reports_no_history_gracefully(self):
        self.assertIn("No provider outcomes", ledger.render())

    def test_render_includes_recorded_providers(self):
        ledger.record("codex", "ok", "")
        output = ledger.render()
        self.assertIn("codex", output)
        self.assertIn("ok=1", output)

    def test_record_never_raises_on_unwritable_home(self):
        with patch("dame.ledger.data_home", return_value=Path("/nonexistent/\x00bad")):
            ledger.record("claude", "ok", "")  # must not raise

    def test_trims_file_once_it_grows_past_the_cap(self):
        with patch("dame.ledger.MAX_ENTRIES", 5):
            for _ in range(20):
                ledger.record("claude", "ok", "")
            lines = ledger.ledger_path().read_text(encoding="utf-8").splitlines()
            self.assertEqual(len(lines), 5)


if __name__ == "__main__":
    unittest.main()
