import subprocess
import tempfile
import unittest
from pathlib import Path

from dame.evidence import (
    has_risky_current_claim,
    inspect_repository,
    needs_repository_evidence,
    prompt_block,
    render,
)


class EvidenceTests(unittest.TestCase):
    def test_detects_questions_about_current_state(self):
        self.assertTrue(needs_repository_evidence("what is currently working?"))
        self.assertTrue(needs_repository_evidence("did the tests pass?"))
        self.assertFalse(needs_repository_evidence("brainstorm a funny profile name"))

    def test_detects_claims_a_repository_snapshot_cannot_prove(self):
        self.assertTrue(has_risky_current_claim("There are no hidden services."))
        self.assertTrue(has_risky_current_claim("Everything is deployed and running."))
        self.assertFalse(has_risky_current_claim("These seven top-level paths were found."))

    def test_inspects_git_without_counting_generated_heartbeat(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            subprocess.run(["git", "init", "-q"], cwd=root, check=True)
            subprocess.run(
                ["git", "config", "user.email", "dame@macksie.test"],
                cwd=root,
                check=True,
            )
            subprocess.run(
                ["git", "config", "user.name", "Dame Tests"],
                cwd=root,
                check=True,
            )
            (root / "dame").mkdir()
            (root / "dame/main.py").write_text("pass\n", encoding="utf-8")
            (root / ".macksie").mkdir()
            (root / ".macksie/status.json").write_text('{"updated": 1}\n', encoding="utf-8")
            subprocess.run(["git", "add", "."], cwd=root, check=True)
            subprocess.run(["git", "commit", "-qm", "start"], cwd=root, check=True)
            (root / ".macksie/status.json").write_text('{"updated": 2}\n', encoding="utf-8")

            evidence = inspect_repository(root)

        self.assertNotEqual(evidence.commit, "unknown")
        self.assertEqual(evidence.components, ("dame",))
        self.assertEqual(evidence.changed_paths, ())

    def test_prompt_and_display_distinguish_repository_from_live_state(self):
        with tempfile.TemporaryDirectory() as temporary:
            evidence = inspect_repository(Path(temporary))
        self.assertIn("Do not infer live server health", prompt_block(evidence))
        self.assertIn("not exhaustive", prompt_block(evidence))
        self.assertIn("Live realm: not checked", render(evidence))


if __name__ == "__main__":
    unittest.main()
