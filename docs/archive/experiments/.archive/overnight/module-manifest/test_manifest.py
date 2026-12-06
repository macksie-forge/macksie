"""Tests for the Macksie Workshop Module Manifest parser and validator."""

import json
import unittest
from pathlib import Path

from manifest import (
    KNOWN_PERMISSIONS,
    BudgetError,
    ManifestError,
    PermissionError,
    SecretError,
    TraversalError,
    parse_manifest,
    validate_manifest,
)


def _minimal_valid() -> dict:
    return {
        "manifest_version": 1,
        "module": {
            "id": "com.example.test",
            "version": "1.0.0",
            "name": "Test Module",
        },
        "budget": {
            "max_cpu_percent": 50,
            "max_memory_bytes": 52428800,
        },
        "permissions": ["core.storage.read"],
    }


class TestManifestVersion(unittest.TestCase):
    def test_rejects_missing_version(self):
        doc = _minimal_valid()
        del doc["manifest_version"]
        with self.assertRaises(ManifestError):
            validate_manifest(doc)

    def test_rejects_wrong_version(self):
        doc = _minimal_valid()
        doc["manifest_version"] = 2
        with self.assertRaises(ManifestError):
            validate_manifest(doc)

    def test_rejects_non_int_version(self):
        doc = _minimal_valid()
        doc["manifest_version"] = "1"
        with self.assertRaises(ManifestError):
            validate_manifest(doc)


class TestModuleSection(unittest.TestCase):
    def test_rejects_missing_module(self):
        doc = _minimal_valid()
        del doc["module"]
        with self.assertRaises(ManifestError):
            validate_manifest(doc)

    def test_rejects_empty_module_id(self):
        doc = _minimal_valid()
        doc["module"]["id"] = ""
        with self.assertRaises(ManifestError):
            validate_manifest(doc)

    def test_rejects_bad_version_format(self):
        doc = _minimal_valid()
        doc["module"]["version"] = "1.0"
        with self.assertRaises(ManifestError):
            validate_manifest(doc)

    def test_accepts_description(self):
        doc = _minimal_valid()
        doc["module"]["description"] = "A test module."
        result = validate_manifest(doc)
        self.assertEqual(
            result["module"]["description"], "A test module."
        )


class TestBudgetValidation(unittest.TestCase):
    def test_rejects_missing_budget(self):
        doc = _minimal_valid()
        del doc["budget"]
        with self.assertRaises(BudgetError):
            validate_manifest(doc)

    def test_rejects_missing_cpu(self):
        doc = _minimal_valid()
        del doc["budget"]["max_cpu_percent"]
        with self.assertRaises(BudgetError):
            validate_manifest(doc)

    def test_rejects_missing_memory(self):
        doc = _minimal_valid()
        del doc["budget"]["max_memory_bytes"]
        with self.assertRaises(BudgetError):
            validate_manifest(doc)

    def test_rejects_zero_cpu(self):
        doc = _minimal_valid()
        doc["budget"]["max_cpu_percent"] = 0
        with self.assertRaises(BudgetError):
            validate_manifest(doc)

    def test_rejects_negative_memory(self):
        doc = _minimal_valid()
        doc["budget"]["max_memory_bytes"] = -1
        with self.assertRaises(BudgetError):
            validate_manifest(doc)

    def test_rejects_non_finite_cpu(self):
        doc = _minimal_valid()
        doc["budget"]["max_cpu_percent"] = float("inf")
        with self.assertRaises(BudgetError):
            validate_manifest(doc)

    def test_accepts_disk_budget(self):
        doc = _minimal_valid()
        doc["budget"]["max_disk_bytes"] = 10485760
        result = validate_manifest(doc)
        self.assertEqual(result["budget"]["max_disk_bytes"], 10485760)

    def test_rejects_excessive_cpu(self):
        doc = _minimal_valid()
        doc["budget"]["max_cpu_percent"] = 101
        with self.assertRaises(BudgetError):
            validate_manifest(doc)


class TestPermissions(unittest.TestCase):
    def test_rejects_missing_permissions(self):
        doc = _minimal_valid()
        del doc["permissions"]
        with self.assertRaises(PermissionError):
            validate_manifest(doc)

    def test_rejects_unknown_permission(self):
        doc = _minimal_valid()
        doc["permissions"] = ["core.storage.read", "unknown.thing"]
        with self.assertRaises(PermissionError):
            validate_manifest(doc)

    def test_rejects_duplicate_permission(self):
        doc = _minimal_valid()
        doc["permissions"] = ["core.storage.read", "core.storage.read"]
        with self.assertRaises(PermissionError):
            validate_manifest(doc)

    def test_rejects_non_list(self):
        doc = _minimal_valid()
        doc["permissions"] = "core.storage.read"
        with self.assertRaises(PermissionError):
            validate_manifest(doc)

    def test_accepts_all_known_permissions(self):
        doc = _minimal_valid()
        doc["permissions"] = sorted(KNOWN_PERMISSIONS)
        result = validate_manifest(doc)
        self.assertCountEqual(result["permissions"], KNOWN_PERMISSIONS)


class TestSecrets(unittest.TestCase):
    def test_rejects_secret_field(self):
        doc = _minimal_valid()
        doc["secret"] = "super-secret-value"
        with self.assertRaises(SecretError):
            validate_manifest(doc)

    def test_rejects_password_field(self):
        doc = _minimal_valid()
        doc["module"]["password"] = "hunter2"
        with self.assertRaises(SecretError):
            validate_manifest(doc)

    def test_rejects_token_value(self):
        doc = _minimal_valid()
        doc["module"]["api_key"] = "sk_live_" + "abcdef123456"
        with self.assertRaises(SecretError):
            validate_manifest(doc)

    def test_rejects_private_key_value(self):
        doc = _minimal_valid()
        doc["hooks"] = {"private_key": "pk_test_abc123"}
        with self.assertRaises(SecretError):
            validate_manifest(doc)


class TestPathTraversal(unittest.TestCase):
    def test_rejects_dot_dot_prefix(self):
        doc = _minimal_valid()
        doc["storage"] = {"paths": {"data": "../etc/passwd"}}
        with self.assertRaises(TraversalError):
            validate_manifest(doc)

    def test_rejects_dot_dot_in_path(self):
        doc = _minimal_valid()
        doc["storage"] = {"paths": {"data": "data/../../etc"}}
        with self.assertRaises(TraversalError):
            validate_manifest(doc)

    def test_rejects_absolute_path(self):
        doc = _minimal_valid()
        doc["storage"] = {"paths": {"data": "/etc/passwd"}}
        with self.assertRaises(TraversalError):
            validate_manifest(doc)

    def test_accepts_safe_path(self):
        doc = _minimal_valid()
        doc["storage"] = {"paths": {"data": "data/files"}}
        result = validate_manifest(doc)
        self.assertEqual(
            result["storage"]["paths"]["data"], "data/files"
        )


class TestApiDeclarations(unittest.TestCase):
    def test_valid_provides(self):
        doc = _minimal_valid()
        doc["api"] = {
            "provides": [
                {"name": "example.greet", "version": "1.0.0"}
            ]
        }
        result = validate_manifest(doc)
        self.assertEqual(
            result["api"]["provides"],
            [{"name": "example.greet", "version": "1.0.0"}],
        )

    def test_rejects_api_without_version(self):
        doc = _minimal_valid()
        doc["api"] = {"provides": [{"name": "x"}]}
        with self.assertRaises(ManifestError):
            validate_manifest(doc)

    def test_valid_requires(self):
        doc = _minimal_valid()
        doc["api"] = {
            "requires": [
                {"name": "core.storage", "version": "1.0.0"}
            ]
        }
        result = validate_manifest(doc)
        self.assertEqual(
            result["api"]["requires"],
            [{"name": "core.storage", "version": "1.0.0"}],
        )


class TestEvents(unittest.TestCase):
    def test_valid_events(self):
        doc = _minimal_valid()
        doc["events"] = {
            "emits": ["example.something.happened"],
            "consumes": ["core.shutdown"],
        }
        result = validate_manifest(doc)
        self.assertEqual(
            result["events"]["emits"], ["example.something.happened"]
        )
        self.assertEqual(result["events"]["consumes"], ["core.shutdown"])

    def test_rejects_non_string_event(self):
        doc = _minimal_valid()
        doc["events"] = {"emits": [123]}
        with self.assertRaises(ManifestError):
            validate_manifest(doc)


class TestNetwork(unittest.TestCase):
    def test_valid_destinations(self):
        doc = _minimal_valid()
        doc["network"] = {
            "destinations": [
                {"host": "api.example.com", "port": 443}
            ]
        }
        result = validate_manifest(doc)
        self.assertEqual(
            result["network"]["destinations"],
            [{"host": "api.example.com", "port": 443}],
        )

    def test_rejects_bad_port_range(self):
        doc = _minimal_valid()
        doc["network"] = {
            "destinations": [{"host": "x.com", "port": 0}]
        }
        with self.assertRaises(ManifestError):
            validate_manifest(doc)

    def test_rejects_overflow_port(self):
        doc = _minimal_valid()
        doc["network"] = {
            "destinations": [{"host": "x.com", "port": 65536}]
        }
        with self.assertRaises(ManifestError):
            validate_manifest(doc)

    def test_valid_listen(self):
        doc = _minimal_valid()
        doc["network"] = {
            "listen": [
                {"host": "127.0.0.1", "port": 8080, "tls": False}
            ]
        }
        result = validate_manifest(doc)
        self.assertEqual(
            result["network"]["listen"],
            [{"host": "127.0.0.1", "port": 8080, "tls": False}],
        )


class TestHooks(unittest.TestCase):
    def test_valid_export_hook(self):
        doc = _minimal_valid()
        doc["hooks"] = {"export": "hooks/export.sh"}
        result = validate_manifest(doc)
        self.assertEqual(result["hooks"]["export"], "hooks/export.sh")

    def test_valid_uninstall_hook(self):
        doc = _minimal_valid()
        doc["hooks"] = {"uninstall": "hooks/uninstall.sh"}
        result = validate_manifest(doc)
        self.assertEqual(
            result["hooks"]["uninstall"], "hooks/uninstall.sh"
        )


class TestParseFromBytes(unittest.TestCase):
    def test_parse_from_bytes(self):
        doc = _minimal_valid()
        raw = json.dumps(doc).encode("utf-8")
        result = parse_manifest(raw)
        self.assertEqual(result["module"]["id"], "com.example.test")

    def test_parse_invalid_json(self):
        with self.assertRaises(ManifestError):
            parse_manifest(b"not json")

    def test_parse_empty(self):
        with self.assertRaises(ManifestError):
            parse_manifest(b"{}")


class TestLooksLikeSecretValue(unittest.TestCase):
    def test_short_string_not_secret(self):
        from manifest import _looks_like_secret_value
        self.assertFalse(_looks_like_secret_value("hi"))

    def test_prefix_sk_detected(self):
        from manifest import _looks_like_secret_value
        self.assertTrue(_looks_like_secret_value("sk_live_" + "abcdefghijklmnopqrstuvwxyz"))

    def test_prefix_ghp_detected(self):
        from manifest import _looks_like_secret_value
        self.assertTrue(_looks_like_secret_value("ghp_" + "abcdefghijklmnopqrstuvwxyz"))

    def test_base64_long_detected(self):
        from manifest import _looks_like_secret_value
        self.assertTrue(_looks_like_secret_value("abcdefghijklmnopqrstuvwxyzABCDefghijklmnopqrstuvw=="))

    def test_plain_text_not_secret(self):
        from manifest import _looks_like_secret_value
        self.assertFalse(_looks_like_secret_value("hello world this is just a normal sentence"))

    def test_long_but_not_base64_not_secret(self):
        from manifest import _looks_like_secret_value
        self.assertFalse(_looks_like_secret_value("this is a long string with spaces and no base64 chars!!!!"))


class TestExampleFiles(unittest.TestCase):
    def test_valid_greeter_passes(self):
        example_dir = Path(__file__).parent / "examples"
        raw = (example_dir / "valid-greeter.json").read_bytes()
        result = parse_manifest(raw)
        self.assertEqual(result["module"]["id"], "com.example.workshop.greeter")

    def test_bad_overreaching_fails(self):
        example_dir = Path(__file__).parent / "examples"
        raw = (example_dir / "bad-overreaching.json").read_bytes()
        with self.assertRaises((ManifestError, BudgetError, PermissionError, SecretError, TraversalError)):
            parse_manifest(raw)


class TestFullExample(unittest.TestCase):
    def test_full_example(self):
        manifest = {
            "manifest_version": 1,
            "module": {
                "id": "com.example.hello",
                "version": "1.2.3",
                "name": "Hello Workshop",
                "description": "A polite module.",
            },
            "api": {
                "provides": [
                    {"name": "hello.greet", "version": "1.0.0"}
                ],
                "requires": [
                    {"name": "core.messaging", "version": "1.0.0"}
                ],
            },
            "events": {
                "emits": ["hello.greeting.sent"],
                "consumes": ["core.shutdown"],
            },
            "storage": {
                "paths": {"data": "data/", "config": "config/"},
                "max_bytes": 10485760,
            },
            "network": {
                "destinations": [
                    {"host": "api.example.com", "port": 443}
                ],
            },
            "budget": {
                "max_cpu_percent": 25.0,
                "max_memory_bytes": 104857600,
                "max_disk_bytes": 52428800,
            },
            "permissions": [
                "core.storage.read",
                "core.storage.write",
                "core.messaging.send",
                "core.events.emit",
            ],
            "hooks": {
                "export": "hooks/export.py",
                "uninstall": "hooks/uninstall.py",
            },
        }
        result = validate_manifest(manifest)
        self.assertEqual(result["module"]["id"], "com.example.hello")
        self.assertEqual(
            result["api"]["provides"][0]["name"], "hello.greet"
        )
        self.assertEqual(
            result["events"]["consumes"], ["core.shutdown"]
        )
        self.assertEqual(result["storage"]["max_bytes"], 10485760)
        self.assertEqual(len(result["permissions"]), 4)


if __name__ == "__main__":
    unittest.main()
