"""Tests for dame.discovery — persistent model/tool discovery module."""

from __future__ import annotations

import json
import tempfile
import unittest
from pathlib import Path
from unittest.mock import MagicMock, patch

from dame.discovery import (
    CANDIDATE_CLI_TOOLS,
    CANDIDATE_MODELS,
    DiscoveryState,
    ModelScan,
    ToolScan,
    _safe_model_tag,
    apply_recommendation,
    extract_top_recommendation,
    load_state,
    render_log,
    render_state,
    run_scan,
    save_state,
)


class DiscoveryPersistenceTests(unittest.TestCase):
    def test_round_trip_empty_state(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            with patch("dame.discovery.data_home", return_value=Path(tmp)):
                state = DiscoveryState()
                save_state(state)
                loaded = load_state()
        self.assertEqual(loaded.last_scan, "")
        self.assertEqual(loaded.tools, [])
        self.assertEqual(loaded.models, [])

    def test_round_trip_with_data(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            with patch("dame.discovery.data_home", return_value=Path(tmp)):
                state = DiscoveryState(
                    last_scan="2026-07-29T15:00:00+00:00",
                    last_research="2026-07-29T16:00:00+00:00",
                    top_recommendation="ollama pull qwen2.5-coder:7b",
                )
                save_state(state)
                loaded = load_state()
        self.assertEqual(loaded.last_scan, "2026-07-29T15:00:00+00:00")
        self.assertEqual(loaded.top_recommendation, "ollama pull qwen2.5-coder:7b")

    def test_load_state_returns_defaults_on_missing_file(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            with patch("dame.discovery.data_home", return_value=Path(tmp)):
                state = load_state()
        self.assertIsInstance(state, DiscoveryState)
        self.assertEqual(state.last_scan, "")

    def test_save_is_atomic(self) -> None:
        """Saving should not leave a .tmp file behind."""
        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = Path(tmp)
            with patch("dame.discovery.data_home", return_value=tmp_path):
                save_state(DiscoveryState())
            tmp_files = list(tmp_path.glob("*.tmp"))
        self.assertEqual(tmp_files, [])


class DiscoveryModelTagTests(unittest.TestCase):
    def test_valid_tags(self) -> None:
        for tag in ("qwen3.5:4b", "llama3.2:3b", "nomic-embed-text", "phi4:14b"):
            self.assertTrue(_safe_model_tag(tag), f"expected {tag!r} to be safe")

    def test_invalid_tags(self) -> None:
        for tag in ("../etc/passwd", "model; rm -rf /", "model$(evil)", "", "a" * 200):
            self.assertFalse(_safe_model_tag(tag), f"expected {tag!r} to be unsafe")


class DiscoveryApplyTests(unittest.TestCase):
    def test_rejects_non_pull_commands(self) -> None:
        success, detail = apply_recommendation("pip install aider-chat")
        self.assertFalse(success)
        self.assertIn("ollama pull", detail)

    def test_rejects_unsafe_model_tag(self) -> None:
        success, detail = apply_recommendation("ollama pull ../../etc/passwd")
        self.assertFalse(success)
        self.assertIn("unsafe", detail)

    def test_accepts_valid_pull(self) -> None:
        with patch("subprocess.run") as mock_run:
            mock_run.return_value = MagicMock(returncode=0, stderr="", stdout="")
            success, detail = apply_recommendation("ollama pull qwen2.5-coder:7b")
        self.assertTrue(success)
        self.assertIn("qwen2.5-coder:7b", detail)

    def test_handles_pull_failure(self) -> None:
        with patch("subprocess.run") as mock_run:
            mock_run.return_value = MagicMock(
                returncode=1, stderr="model not found", stdout=""
            )
            success, detail = apply_recommendation("ollama pull nonexistent:model")
        self.assertFalse(success)
        self.assertIn("failed", detail)


class DiscoveryExtractionTests(unittest.TestCase):
    def test_extracts_top_recommendation(self) -> None:
        text = (
            "FINDINGS\nSome interesting new models.\n\n"
            "OUTDATED\nqwen2.5-coder:3b has a 7b version now.\n\n"
            "TOP RECOMMENDATION\nollama pull qwen2.5-coder:7b\n\n"
            "RATIONALE\nBetter code quality for moderate VRAM cost."
        )
        recs = extract_top_recommendation(text)
        self.assertTrue(recs)
        self.assertIn("ollama pull", recs[0])

    def test_returns_empty_on_missing_section(self) -> None:
        recs = extract_top_recommendation("Just some text with no sections.")
        self.assertEqual(recs, [])


class DiscoveryRenderTests(unittest.TestCase):
    def test_render_empty_state_prompts_scan(self) -> None:
        state = DiscoveryState()
        output = render_state(state)
        self.assertIn("dame discover scan", output)

    def test_render_with_tools(self) -> None:
        state = DiscoveryState(
            last_scan="2026-07-29T15:00:00+00:00",
            tools=[
                {"tool": "ollama", "installed": True, "path": "/usr/local/bin/ollama", "version": "0.3.0", "scanned_at": ""},
                {"tool": "llm", "installed": False, "path": "", "version": "", "scanned_at": ""},
            ],
            models=[
                {"model": "qwen3.5:4b", "installed": True, "size": "3.4 GB", "modified": "", "scanned_at": ""},
            ],
        )
        output = render_state(state)
        self.assertIn("ollama", output)
        self.assertIn("llm", output)
        self.assertIn("qwen3.5:4b", output)

    def test_render_log_empty(self) -> None:
        state = DiscoveryState()
        output = render_log(state)
        self.assertIn("dame discover research", output)

    def test_render_log_with_entries(self) -> None:
        state = DiscoveryState(
            research_log=[{
                "researched_at": "2026-07-29T15:00:00+00:00",
                "summary": "Found some new models.",
                "recommendations": ["ollama pull phi4:14b"],
                "source": "claude-cli",
                "model": "claude -p",
            }]
        )
        output = render_log(state)
        self.assertIn("phi4:14b", output)
        self.assertIn("2026-07-29", output)


class DiscoveryScanTests(unittest.TestCase):
    def test_run_scan_persists_state(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            with (
                patch("dame.discovery.data_home", return_value=Path(tmp)),
                patch("subprocess.run") as mock_run,
            ):
                # Simulate ollama list output
                mock_run.return_value = MagicMock(
                    returncode=0,
                    stdout="NAME                    ID         SIZE     MODIFIED\nqwen3.5:4b  abc123  3.4 GB  2 days ago\n",
                    stderr="",
                )
                state = run_scan()

        self.assertTrue(state.last_scan)
        self.assertGreater(len(state.tools), 0)
        self.assertGreater(len(state.models), 0)

    def test_candidate_tools_are_known(self) -> None:
        """CANDIDATE_CLI_TOOLS must all have required keys."""
        required_keys = {"desc", "install", "priority"}
        for tool, meta in CANDIDATE_CLI_TOOLS.items():
            missing = required_keys - set(meta.keys())
            self.assertEqual(missing, set(), f"{tool} missing keys: {missing}")

    def test_candidate_models_are_known(self) -> None:
        """CANDIDATE_MODELS must all have required keys."""
        required_keys = {"desc", "size", "use", "priority"}
        for model, meta in CANDIDATE_MODELS.items():
            missing = required_keys - set(meta.keys())
            self.assertEqual(missing, set(), f"{model} missing keys: {missing}")
