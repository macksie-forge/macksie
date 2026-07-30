import tempfile
import time
import unittest
from pathlib import Path
from unittest.mock import patch

from dame.config import Settings
from dame.dashboard import DashboardState


class DashboardStateTests(unittest.TestCase):
    def state(self, settings=None):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        return DashboardState(settings or Settings(), Path(temporary.name))

    def test_safe_mode_rejects_online_job(self):
        with self.assertRaises(PermissionError):
            self.state(Settings(safety="safe")).create_job(
                {"provider": "kiro", "prompt": "hello"}
            )

    def test_advise_rejects_tool_enabled_kiro(self):
        with self.assertRaises(PermissionError):
            self.state(Settings(autonomy="advise")).create_job(
                {"provider": "kiro", "prompt": "inspect", "allow_tools": True}
            )

    def test_prompt_length_is_bounded(self):
        with self.assertRaises(ValueError):
            self.state().create_job({"provider": "dame", "prompt": "x" * 20_001})

    @patch("dame.dashboard.ask_local", return_value=("At thy service.", "local"))
    def test_local_job_completes(self, _ask_local):
        state = self.state()
        job_id = state.create_job({"provider": "dame", "prompt": "hello"})
        for _ in range(100):
            job = state.job(job_id)
            if job["status"] != "working":
                break
            time.sleep(0.01)
        self.assertEqual(job["status"], "complete")
        self.assertEqual(job["answer"], "At thy service.")

    def test_dashboard_has_external_script_for_strict_csp(self):
        html = (Path(__file__).parents[1] / "dashboard/index.html").read_text()
        self.assertNotIn("<script>", html)
        self.assertIn('src="/app.js"', html)


if __name__ == "__main__":
    unittest.main()
