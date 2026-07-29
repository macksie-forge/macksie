import unittest

from dame.selfcare import SelfCheck, improvement_envelope, render_checks


class SelfCareTests(unittest.TestCase):
    def test_check_renderer_reports_total(self):
        output = render_checks(
            [
                SelfCheck("one", True, "ok"),
                SelfCheck("two", False, "broken"),
            ]
        )
        self.assertIn("Result: 1/2 checks passed", output)
        self.assertIn("FAIL", output)

    def test_improvement_envelope_is_scoped_and_non_destructive(self):
        envelope = improvement_envelope(
            "make model routing better",
            [SelfCheck("Dame tests", True, "ok")],
        )
        self.assertIn("make model routing better", envelope)
        self.assertIn("Work only in `dame/`", envelope)
        self.assertIn("Do not commit, push, deploy, delete data", envelope)
        self.assertIn('"passed": true', envelope)


if __name__ == "__main__":
    unittest.main()
