import unittest
from unittest.mock import patch

from dame.kingdom import inspect, render


class KingdomTests(unittest.TestCase):
    @patch("dame.kingdom.configured_identities", return_value=("maxwell.macksie.com",))
    @patch("dame.kingdom._get_json")
    def test_reports_fresh_reachable_core(self, get_json, _identities):
        get_json.side_effect = [
            {"status": "ok", "service": "macksie-directory", "version": "0.0.1"},
            {
                "identity": "maxwell.macksie.com",
                "address": "http://127.0.0.1:7501",
                "last_seen_unix": 990,
            },
            {"status": "ok", "service": "macksie-core"},
        ]
        checks = inspect(directory_url="http://directory", ssh_host="", now=1000)
        self.assertEqual([check.state for check in checks], ["PASS", "PASS"])

    @patch("dame.kingdom.configured_identities", return_value=("maxwell.macksie.com",))
    @patch("dame.kingdom._get_json")
    def test_distinguishes_stale_registration_from_health(self, get_json, _identities):
        get_json.side_effect = [
            {"status": "ok", "service": "macksie-directory"},
            {
                "identity": "maxwell.macksie.com",
                "address": "http://127.0.0.1:7501",
                "last_seen_unix": 1,
            },
            {"status": "ok"},
        ]
        checks = inspect(directory_url="http://directory", ssh_host="", now=1000)
        self.assertEqual(checks[1].state, "STALE")
        self.assertIn("stale", render(checks))

    @patch("dame.kingdom.configured_identities", return_value=("scarlett.macksie.com",))
    @patch("dame.kingdom._get_json")
    def test_reports_unreachable_core_as_offline(self, get_json, _identities):
        get_json.side_effect = [
            {"status": "ok", "service": "macksie-directory"},
            {
                "identity": "scarlett.macksie.com",
                "address": "http://127.0.0.1:7601",
                "last_seen_unix": 990,
            },
            OSError("connection refused"),
        ]
        checks = inspect(directory_url="http://directory", ssh_host="", now=1000)
        self.assertEqual(checks[1].state, "OFFLINE")


if __name__ == "__main__":
    unittest.main()
