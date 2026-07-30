import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from dame.agent import AgentAction, execute_action, parse_action, run_agent
from dame.config import Settings


class ParseActionTests(unittest.TestCase):
    def test_parses_read(self):
        action = parse_action("ACTION: read\nPATH: dame/main.py\n")
        self.assertEqual(action.kind, "read")
        self.assertEqual(action.fields["path"], "dame/main.py")

    def test_parses_multiline_write_block(self):
        text = "ACTION: write\nPATH: foo.py\nCONTENT:\nline one\nline two\nACTION_END\n"
        action = parse_action(text)
        self.assertEqual(action.kind, "write")
        self.assertEqual(action.fields["content"], "line one\nline two")

    def test_parses_delegate(self):
        text = "ACTION: delegate\nAGENT: codex\nTASK:\nreview this function\nACTION_END\n"
        action = parse_action(text)
        self.assertEqual(action.fields["agent"], "codex")
        self.assertEqual(action.fields["task"], "review this function")

    def test_parses_done(self):
        text = "ACTION: done\nSUMMARY:\nFinished the thing.\nACTION_END\n"
        action = parse_action(text)
        self.assertEqual(action.kind, "done")
        self.assertEqual(action.fields["summary"], "Finished the thing.")

    def test_returns_none_without_an_action_line(self):
        self.assertIsNone(parse_action("I'm thinking about it but not acting yet."))

    def test_tolerates_prose_around_the_action(self):
        text = "Let me look at that.\n\nACTION: list\nPATH: .\n\nThanks!"
        action = parse_action(text)
        self.assertEqual(action.kind, "list")
        self.assertEqual(action.fields["path"], ".")


class ExecuteActionTests(unittest.TestCase):
    def repo(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        root = Path(temporary.name)
        (root / "sub").mkdir()
        (root / "sub" / "file.txt").write_text("hello", encoding="utf-8")
        return root

    def test_read_returns_file_contents(self):
        root = self.repo()
        action = AgentAction("read", {"path": "sub/file.txt"})
        self.assertEqual(execute_action(action, root), "hello")

    def test_read_missing_file_is_a_clear_message_not_a_crash(self):
        root = self.repo()
        action = AgentAction("read", {"path": "sub/nope.txt"})
        self.assertIn("No such file", execute_action(action, root))

    def test_write_creates_file_and_reports_bytes_written(self):
        root = self.repo()
        action = AgentAction("write", {"path": "new/dir/out.txt", "content": "abc"})
        result = execute_action(action, root)
        self.assertIn("Wrote 3 bytes", result)
        self.assertEqual((root / "new/dir/out.txt").read_text(), "abc")

    def test_write_refuses_to_escape_the_repository(self):
        root = self.repo()
        action = AgentAction("write", {"path": "../outside.txt", "content": "x"})
        result = execute_action(action, root)
        self.assertIn("escapes the repository", result)
        self.assertFalse((root.parent / "outside.txt").exists())

    def test_write_refuses_protected_paths(self):
        root = self.repo()
        action = AgentAction("write", {"path": ".env", "content": "SECRET=1"})
        result = execute_action(action, root)
        self.assertIn("protected path", result)
        self.assertFalse((root / ".env").exists())

    def test_list_shows_directory_entries(self):
        root = self.repo()
        action = AgentAction("list", {"path": "."})
        self.assertIn("sub/", execute_action(action, root))

    def test_run_executes_a_real_command(self):
        root = self.repo()
        action = AgentAction("run", {"command": "echo hi"})
        result = execute_action(action, root)
        self.assertIn("exit 0", result)
        self.assertIn("hi", result)

    def test_run_refuses_denied_commands(self):
        root = self.repo()
        action = AgentAction("run", {"command": "rm -rf /"})
        result = execute_action(action, root)
        self.assertIn("Refused", result)

    @patch("dame.agent.ask_codex_read_only", return_value=("advice text", "codex exec (read-only)"))
    def test_delegate_calls_the_named_agent(self, ask_codex):
        root = self.repo()
        action = AgentAction("delegate", {"agent": "codex", "task": "review this"})
        result = execute_action(action, root)
        self.assertIn("advice text", result)
        ask_codex.assert_called_once()

    def test_delegate_rejects_unknown_agent(self):
        root = self.repo()
        action = AgentAction("delegate", {"agent": "not-a-real-agent", "task": "x"})
        result = execute_action(action, root)
        self.assertIn("Unknown delegate target", result)


class RunAgentTests(unittest.TestCase):
    def repo(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        return Path(temporary.name)

    def test_safe_mode_refuses_to_run(self):
        with self.assertRaises(PermissionError):
            run_agent("do something", Settings(safety="safe"), repo_root=self.repo())

    def test_empty_goal_is_rejected(self):
        with self.assertRaises(ValueError):
            run_agent("   ", Settings(), repo_root=self.repo())

    def test_loop_runs_actions_until_done(self):
        root = self.repo()
        responses = iter([
            "ACTION: write\nPATH: out.txt\nCONTENT:\nhi\nACTION_END\n",
            "ACTION: done\nSUMMARY:\nWrote out.txt.\nACTION_END\n",
        ])
        summary = run_agent(
            "write a file", Settings(), repo_root=root, driver=lambda _prompt: next(responses)
        )
        self.assertEqual(summary, "Wrote out.txt.")
        self.assertEqual((root / "out.txt").read_text(), "hi")

    def test_unparseable_reply_gets_a_correction_and_can_still_finish(self):
        root = self.repo()
        responses = iter([
            "I'm not sure what to do.",
            "ACTION: done\nSUMMARY:\nGave up gracefully.\nACTION_END\n",
        ])
        summary = run_agent(
            "do something", Settings(), repo_root=root, driver=lambda _prompt: next(responses)
        )
        self.assertEqual(summary, "Gave up gracefully.")

    def test_stops_at_step_limit_instead_of_looping_forever(self):
        root = self.repo()
        summary = run_agent(
            "loop forever",
            Settings(),
            repo_root=root,
            max_steps=2,
            driver=lambda _prompt: "ACTION: list\nPATH: .\n",
        )
        self.assertIn("step limit", summary)


if __name__ == "__main__":
    unittest.main()
