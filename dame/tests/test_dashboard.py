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

    def test_advise_rejects_opencode_build(self):
        with self.assertRaises(PermissionError):
            self.state(Settings(autonomy="advise")).create_job(
                {
                    "provider": "opencode",
                    "prompt": "implement it",
                    "work_mode": "build",
                }
            )

    @patch("dame.dashboard.execute_work", return_value=("built", "opencode/test"))
    def test_bounded_opencode_build_runs_from_dashboard(self, execute):
        state = self.state(Settings(autonomy="assist"))
        job_id = state.create_job(
            {
                "provider": "opencode",
                "prompt": "implement it",
                "work_mode": "build",
            }
        )
        for _ in range(100):
            job = state.job(job_id)
            if job["status"] != "working":
                break
            time.sleep(0.01)
        self.assertEqual(job["status"], "complete")
        self.assertEqual(job["timeout_seconds"], 120)
        self.assertEqual(execute.call_args.kwargs["timeout"], 120)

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
        self.assertGreaterEqual(job["elapsed_seconds"], 0)
        # 120s, not 45 — local costs no quota, and this desktop's Ollama
        # queues a second request behind whatever's already running.
        self.assertEqual(job["timeout_seconds"], 120)

    @patch("dame.dashboard.cancel_active_provider_processes")
    @patch("dame.dashboard.ask_local")
    def test_active_dashboard_shift_can_be_cancelled(self, ask_local, cancel):
        release = __import__("threading").Event()
        ask_local.side_effect = lambda *_args, **_kwargs: (
            release.wait(1) and "late answer",
            "local",
        )
        state = self.state()
        job_id = state.create_job({"provider": "dame", "prompt": "wait"})
        self.assertEqual(state.cancel_jobs([job_id]), 1)
        self.assertEqual(state.job(job_id)["status"], "cancelled")
        cancel.assert_called_once()
        release.set()

    def test_dashboard_has_external_script_for_strict_csp(self):
        html = (Path(__file__).parents[1] / "dashboard/index.html").read_text()
        self.assertNotIn("<script>", html)
        self.assertIn('src="/app.js"', html)

    @patch("dame.dashboard.run_agent", return_value="Wrote the file.")
    def test_agent_job_runs_dames_own_tool_loop(self, run_agent):
        state = self.state(Settings(autonomy="assist"))
        job_id = state.create_job({"provider": "agent", "prompt": "write a file"})
        for _ in range(100):
            job = state.job(job_id)
            if job["status"] != "working":
                break
            time.sleep(0.01)
        self.assertEqual(job["status"], "complete")
        self.assertEqual(job["answer"], "Wrote the file.")
        self.assertEqual(job["timeout_seconds"], 300)
        run_agent.assert_called_once()
        self.assertEqual(run_agent.call_args.args[0], "write a file")

    def test_agent_job_respects_safe_mode(self):
        state = self.state(Settings(safety="regular"))
        # create_job itself doesn't gate "agent" the way it gates
        # ONLINE_PROVIDERS (Dame's own loop reasons locally by default) —
        # the safety check happens inside run_agent, surfaced as a failed
        # job rather than a rejected request.
        state.settings.safety = "safe"
        job_id = state.create_job({"provider": "agent", "prompt": "do something"})
        for _ in range(100):
            job = state.job(job_id)
            if job["status"] != "working":
                break
            time.sleep(0.01)
        self.assertEqual(job["status"], "failed")
        self.assertIn("Vigil", job["error"])

    @patch("dame.dashboard.check_all")
    def test_check_health_returns_real_probe_results_not_just_configured_flag(self, check_all):
        from dame.health import HealthResult

        check_all.return_value = [
            HealthResult("claude", "ok", "OK", "claude -p"),
            HealthResult("groq", "rate_limited", "Groq (llm) request failed: quota exceeded", "groq/x"),
        ]
        state = self.state()
        payload = state.check_health()
        self.assertEqual(
            [item["name"] for item in payload["results"]], ["claude", "groq"]
        )
        self.assertEqual(payload["results"][1]["status"], "rate_limited")


if __name__ == "__main__":
    unittest.main()
