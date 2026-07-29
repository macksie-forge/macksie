import os
import tempfile
import unittest
from unittest.mock import patch

from dame.config import Settings, load_settings, save_settings


class SettingsTests(unittest.TestCase):
    def test_round_trip(self):
        with tempfile.TemporaryDirectory() as directory:
            with patch.dict(os.environ, {"DAME_HOME": directory}):
                expected = Settings("deep", "work", "safe")
                save_settings(expected)
                self.assertEqual(load_settings(), expected)

    def test_defaults_when_missing(self):
        with tempfile.TemporaryDirectory() as directory:
            with patch.dict(os.environ, {"DAME_HOME": directory}):
                self.assertEqual(load_settings(), Settings())

    def test_legacy_cloud_settings_migrate_to_regular_assist(self):
        with tempfile.TemporaryDirectory() as directory:
            with patch.dict(os.environ, {"DAME_HOME": directory}):
                path = os.path.join(directory, "settings.json")
                with open(path, "w", encoding="utf-8") as handle:
                    handle.write(
                        '{"intelligence": "local", "autonomy": "advise", '
                        '"allow_cloud": false}\n'
                    )
                self.assertEqual(load_settings(), Settings())


if __name__ == "__main__":
    unittest.main()
