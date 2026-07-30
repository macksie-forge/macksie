#!/usr/bin/env python3

import os
import shutil
import tempfile
import unittest

_TEST_DATA_DIR = tempfile.mkdtemp(prefix="macksie-profile-test-")
os.environ["PROFILE_DATA_DIR"] = _TEST_DATA_DIR

from app import EMAIL_PATTERN, PROFILE_MODULES_MAX, validated_modules

unittest.addModuleCleanup(shutil.rmtree, _TEST_DATA_DIR)


class EmailPatternTests(unittest.TestCase):
    def test_accepts_ordinary_emails(self):
        for email in ("maxwell@macksie.com", "a.b+tag@example.co"):
            self.assertTrue(EMAIL_PATTERN.match(email), email)

    def test_rejects_missing_at_or_domain_dot(self):
        for email in ("not-an-email", "missing-domain@", "@missing-local.com", "no-dot@localhost"):
            self.assertFalse(EMAIL_PATTERN.match(email), email)


class ValidatedModulesTests(unittest.TestCase):
    def test_accepts_the_profile_module_shape(self):
        modules = [
            {
                "name": "Com",
                "description": "Private communion.",
                "status": "UNDER SIEGE OF WORK",
            }
        ]

        self.assertEqual(validated_modules(modules), modules)

    def test_fills_optional_text_fields(self):
        self.assertEqual(
            validated_modules([{"name": "Pic"}]),
            [{"name": "Pic", "description": "", "status": ""}],
        )

    def test_rejects_non_array_modules(self):
        with self.assertRaisesRegex(ValueError, "modules must be an array"):
            validated_modules({"name": "Com"})

    def test_rejects_blank_name(self):
        with self.assertRaisesRegex(ValueError, "name is required"):
            validated_modules([{"name": " "}])

    def test_rejects_unknown_fields(self):
        with self.assertRaisesRegex(ValueError, "unknown fields: url"):
            validated_modules([{"name": "Com", "url": "/com"}])

    def test_rejects_too_many_modules(self):
        modules = [{"name": str(index)} for index in range(PROFILE_MODULES_MAX + 1)]

        with self.assertRaisesRegex(ValueError, "at most"):
            validated_modules(modules)


if __name__ == "__main__":
    unittest.main()
