import json
import os
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from dame.work_protocol import (
    WorkLimits,
    create_envelope,
    execute,
    is_local_model,
    parse_arguments,
    runtime_config,
    save_envelope,
)


class WorkEnvelopeTests(unittest.TestCase):
    def test_build_envelope_grants_only_local_build_permissions(self):
        root = Path("/tmp/macksie")
        envelope = create_envelope("implement parser", root, mode="build")

        self.assertEqual(envelope.coordinator, "Dame")
        self.assertTrue(envelope.permissions.edit_repository)
        self.assertTrue(envelope.permissions.run_bounded_checks)
        self.assertFalse(envelope.permissions.use_network)
        self.assertFalse(envelope.permissions.commit)
        envelope.validate(root)

    def test_plan_and_review_are_read_only(self):
        for mode in ("plan", "review"):
            envelope = create_envelope("inspect parser", Path("/tmp/macksie"), mode=mode)
            self.assertFalse(envelope.permissions.edit_repository)
            self.assertFalse(envelope.permissions.run_bounded_checks)

    def test_rejects_invalid_model_and_excessive_limits(self):
        with self.assertRaisesRegex(ValueError, "provider/model"):
            create_envelope(
                "test",
                Path("/tmp/macksie"),
                mode="build",
                model="not a model id",
            )
        with self.assertRaisesRegex(ValueError, "step limit"):
            create_envelope(
                "test",
                Path("/tmp/macksie"),
                mode="build",
                limits=WorkLimits(max_steps=1_000),
            )

    def test_runtime_policy_is_deny_by_default(self):
        envelope = create_envelope("build", Path("/tmp/macksie"), mode="build")
        permission = runtime_config(envelope)["permission"]

        self.assertEqual(permission["*"], "deny")
        self.assertEqual(permission["external_directory"], "deny")
        self.assertEqual(permission["webfetch"], "deny")
        self.assertEqual(permission["bash"]["rm *"], "deny")
        self.assertEqual(permission["bash"]["cargo test*"], "allow")
        self.assertEqual(permission["read"]["**/.env"], "deny")

    def test_private_envelope_is_saved_atomically(self):
        with tempfile.TemporaryDirectory() as temporary:
            envelope = create_envelope("build", Path("/tmp/macksie"), mode="build")
            with patch.dict(os.environ, {"DAME_HOME": temporary}):
                path = save_envelope(envelope)
            loaded = json.loads(path.read_text(encoding="utf-8"))

            self.assertEqual(loaded["job_id"], envelope.job_id)
            self.assertEqual(path.stat().st_mode & 0o777, 0o600)


class WorkRuntimeTests(unittest.TestCase):
    @patch("dame.work_protocol.ask_opencode", return_value=("done", "test model"))
    def test_execute_uses_build_agent_and_runtime_policy(self, ask):
        envelope = create_envelope("build", Path("/tmp/macksie"), mode="build")
        answer, model = execute(envelope)

        self.assertEqual((answer, model), ("done", "test model"))
        self.assertEqual(ask.call_args.kwargs["agent"], "build")
        self.assertEqual(ask.call_args.kwargs["cwd"], "/tmp/macksie")
        self.assertEqual(
            ask.call_args.kwargs["config"]["permission"]["external_directory"],
            "deny",
        )

    def test_argument_parser_supports_specific_experimental_model(self):
        mode, model, goal = parse_arguments(
            ["build", "model=lmstudio/qwen-experimental", "write", "a", "parser"]
        )
        self.assertEqual(mode, "build")
        self.assertEqual(model, "lmstudio/qwen-experimental")
        self.assertEqual(goal, "write a parser")

    def test_safe_mode_local_model_detection_is_explicit(self):
        self.assertTrue(is_local_model("ollama/qwen3-coder"))
        self.assertTrue(is_local_model("lmstudio/experimental"))
        self.assertFalse(is_local_model("opencode/free-model"))
        self.assertFalse(is_local_model(None))


if __name__ == "__main__":
    unittest.main()
