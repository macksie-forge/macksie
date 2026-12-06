"""
Macksie Workshop Module Manifest — strict parser and validator.

Pure Python implementation using only the standard library.  Parses a
JSON module-manifest and applies Workshop rules:

* only known permissions are accepted;
* every resource budget must have an explicit finite cap;
* secrets, passwords, tokens, and private keys are rejected;
* storage paths must not permit directory traversal outside the
  module's own prefix.

Manifest schema (version 1):
  manifest_version    int
  module.id           str
  module.version      str
  module.name         str
  module.description  str               (optional)
  api.provides        [ApiDecl]
  api.requires        [ApiDecl]
  events.emits        [str]
  events.consumes     [str]
  storage.paths       {str: str}
  storage.max_bytes   int
  network.destinations [NetDest]
  network.listen      [NetListen]       (optional)
  budget.max_cpu_percent   float
  budget.max_memory_bytes  int
  budget.max_disk_bytes    int           (optional)
  permissions         [str]
  hooks.export        str               (optional)
  hooks.uninstall     str               (optional)

Each ApiDecl:
  name     str
  version  str

Each NetDest:
  host     str
  port     int   (1..65535)

Each NetListen:
  host     str          ("0.0.0.0", "127.0.0.1", or a literal IP)
  port     int          (1..65535)
  tls      bool         (optional, default false)
"""

import json
import os
import re
from typing import Any

KNOWN_PERMISSIONS: set[str] = {
    "core.storage.read",
    "core.storage.write",
    "core.storage.delete",
    "core.messaging.send",
    "core.messaging.receive",
    "core.identity.read",
    "core.events.emit",
    "core.events.subscribe",
    "core.network.connect",
    "core.network.listen",
    "core.process.spawn",
    "core.process.kill",
    "module.install",
    "module.uninstall",
    "module.configure",
}

SECRET_KEYWORDS: set[str] = {
    "secret", "password", "passwd", "token", "api_key", "apikey",
    "private_key", "privatekey", "secret_key", "secretkey",
    "credential", "auth_token", "access_token", "refresh_token",
}


class ManifestError(ValueError):
    pass


class PermissionError(ManifestError):
    pass


class BudgetError(ManifestError):
    pass


class SecretError(ManifestError):
    pass


class TraversalError(ManifestError):
    pass


def _check_no_secrets(obj: Any, path: str = "$") -> None:
    if isinstance(obj, dict):
        for key, val in obj.items():
            child = f"{path}.{key}"
            if isinstance(key, str) and key.lower() in SECRET_KEYWORDS:
                raise SecretError(f"secret field at {child}")
            _check_no_secrets(val, child)
            if isinstance(val, str) and _looks_like_secret_value(val):
                raise SecretError(
                    f"value at {child} looks like a secret"
                )
    elif isinstance(obj, list):
        for i, val in enumerate(obj):
            _check_no_secrets(val, f"{path}[{i}]")


def _looks_like_secret_value(s: str) -> bool:
    if len(s) < 16:
        return False
    if re.match(
        r"^(?:sk_|pk_|secret_|tok_|ghp_|gho_|ghu_|ghs_|ghr_)", s
    ):
        return True
    if re.match(r"^[A-Za-z0-9+/]{40,}(?:[=]{0,2})$", s):
        return True
    return False


def _check_path_traversal(path: str) -> str:
    normal = os.path.normpath(path)
    if normal.startswith("..") or "/.." in normal or normal == "..":
        raise TraversalError(
            f"path traversal detected: {path!r} normalised to {normal!r}"
        )
    if normal.startswith("/"):
        raise TraversalError(f"absolute path not allowed: {path!r}")
    return normal


def _validate_string(val: Any, label: str) -> str:
    if not isinstance(val, str) or not val:
        raise ManifestError(f"{label} must be a non-empty string")
    return val


def _validate_non_empty_string(val: Any, label: str) -> str:
    return _validate_string(val, label)


def _validate_version(val: Any, label: str) -> str:
    s = _validate_string(val, label)
    if not re.match(r"^\d+\.\d+\.\d+$", s):
        raise ManifestError(f"{label} must be semver (x.y.z), got {s!r}")
    return s


def _validate_port(val: Any, label: str) -> int:
    if not isinstance(val, int) or val < 1 or val > 65535:
        raise ManifestError(f"{label} must be an integer 1..65535")
    return val


def _validate_list_of_strings(val: Any, label: str) -> list[str]:
    if not isinstance(val, list):
        raise ManifestError(f"{label} must be a list of strings")
    result: list[str] = []
    for i, item in enumerate(val):
        if not isinstance(item, str) or not item:
            raise ManifestError(f"{label}[{i}] must be a non-empty string")
        result.append(item)
    return result


def _validate_api_decl(val: Any, label: str) -> dict:
    if not isinstance(val, dict):
        raise ManifestError(f"{label} must be an object with name and version")
    name = _validate_non_empty_string(val.get("name"), f"{label}.name")
    version = _validate_version(val.get("version"), f"{label}.version")
    return {"name": name, "version": version}


def _validate_net_dest(val: Any, label: str) -> dict:
    if not isinstance(val, dict):
        raise ManifestError(f"{label} must be an object with host and port")
    host = _validate_non_empty_string(val.get("host"), f"{label}.host")
    port = _validate_port(val.get("port"), f"{label}.port")
    return {"host": host, "port": port}


def _validate_net_listen(val: Any, label: str) -> dict:
    if not isinstance(val, dict):
        raise ManifestError(f"{label} must be an object with host and port")
    host = _validate_non_empty_string(val.get("host"), f"{label}.host")
    port = _validate_port(val.get("port"), f"{label}.port")
    tls = val.get("tls", False)
    if not isinstance(tls, bool):
        raise ManifestError(f"{label}.tls must be a boolean")
    return {"host": host, "port": port, "tls": tls}


def parse_manifest(data: bytes | str) -> dict:
    if isinstance(data, bytes):
        data = data.decode("utf-8")
    try:
        root = json.loads(data)
    except json.JSONDecodeError as e:
        raise ManifestError(f"invalid JSON: {e}")

    return validate_manifest(root)


def validate_manifest(root: dict) -> dict:
    if not isinstance(root, dict):
        raise ManifestError("manifest root must be a JSON object")

    _check_no_secrets(root)

    mv = root.get("manifest_version")
    if mv != 1:
        raise ManifestError(
            f"unsupported manifest_version: {mv}, expected 1"
        )

    module = root.get("module")
    if not isinstance(module, dict):
        raise ManifestError("module section is required")

    validated: dict[str, Any] = {
        "manifest_version": 1,
        "module": {
            "id": _validate_non_empty_string(
                module.get("id"), "module.id"
            ),
            "version": _validate_version(
                module.get("version"), "module.version"
            ),
            "name": _validate_non_empty_string(
                module.get("name"), "module.name"
            ),
        },
    }
    desc = module.get("description")
    if desc is not None:
        validated["module"]["description"] = _validate_string(
            desc, "module.description"
        )

    api = root.get("api", {})
    if not isinstance(api, dict):
        raise ManifestError("api must be an object")

    if "provides" in api:
        provides = api["provides"]
        if not isinstance(provides, list):
            raise ManifestError("api.provides must be a list")
        validated["api"] = validated.get("api", {})
        validated["api"]["provides"] = [
            _validate_api_decl(d, f"api.provides[{i}]")
            for i, d in enumerate(provides)
        ]
    if "requires" in api:
        requires = api["requires"]
        if not isinstance(requires, list):
            raise ManifestError("api.requires must be a list")
        validated["api"] = validated.get("api", {})
        validated["api"]["requires"] = [
            _validate_api_decl(d, f"api.requires[{i}]")
            for i, d in enumerate(requires)
        ]

    events = root.get("events", {})
    if not isinstance(events, dict):
        raise ManifestError("events must be an object")
    if "emits" in events:
        validated["events"] = validated.get("events", {})
        validated["events"]["emits"] = _validate_list_of_strings(
            events["emits"], "events.emits"
        )
    if "consumes" in events:
        validated["events"] = validated.get("events", {})
        validated["events"]["consumes"] = _validate_list_of_strings(
            events["consumes"], "events.consumes"
        )

    storage = root.get("storage")
    if storage is not None:
        if not isinstance(storage, dict):
            raise ManifestError("storage must be an object")
        validated["storage"] = {}
        paths = storage.get("paths")
        if paths is not None:
            if not isinstance(paths, dict):
                raise ManifestError("storage.paths must be an object")
            validated["storage"]["paths"] = {}
            for key, val in paths.items():
                if not isinstance(key, str) or not key:
                    raise ManifestError(
                        f"storage.paths key must be a non-empty string"
                    )
                if not isinstance(val, str):
                    raise ManifestError(
                        f"storage.paths.{key} must be a string"
                    )
                normalised = _check_path_traversal(val)
                validated["storage"]["paths"][key] = normalised

        max_bytes = storage.get("max_bytes")
        if max_bytes is not None:
            if not isinstance(max_bytes, int) or max_bytes < 1:
                raise ManifestError(
                    "storage.max_bytes must be a positive integer"
                )
            validated["storage"]["max_bytes"] = max_bytes

    network = root.get("network")
    if network is not None:
        if not isinstance(network, dict):
            raise ManifestError("network must be an object")
        validated["network"] = {}
        dests = network.get("destinations")
        if dests is not None:
            if not isinstance(dests, list):
                raise ManifestError("network.destinations must be a list")
            validated["network"]["destinations"] = [
                _validate_net_dest(d, f"network.destinations[{i}]")
                for i, d in enumerate(dests)
            ]
        listen = network.get("listen")
        if listen is not None:
            if not isinstance(listen, list):
                raise ManifestError("network.listen must be a list")
            validated["network"]["listen"] = [
                _validate_net_listen(d, f"network.listen[{i}]")
                for i, d in enumerate(listen)
            ]

    budget = root.get("budget")
    if budget is None:
        raise BudgetError("budget section is required")
    if not isinstance(budget, dict):
        raise BudgetError("budget must be an object")
    validated["budget"] = _validate_budget(budget)

    permissions = root.get("permissions")
    if permissions is None:
        raise PermissionError("permissions list is required")
    validated["permissions"] = _validate_permissions(permissions)

    hooks = root.get("hooks", {})
    if not isinstance(hooks, dict):
        raise ManifestError("hooks must be an object")
    validated["hooks"] = {}
    export_hook = hooks.get("export")
    if export_hook is not None:
        validated["hooks"]["export"] = _validate_non_empty_string(
            export_hook, "hooks.export"
        )
    uninstall_hook = hooks.get("uninstall")
    if uninstall_hook is not None:
        validated["hooks"]["uninstall"] = _validate_non_empty_string(
            uninstall_hook, "hooks.uninstall"
        )

    return validated


def _validate_budget(budget: dict) -> dict:
    validated_budget: dict[str, Any] = {}

    cpu = budget.get("max_cpu_percent")
    if cpu is None:
        raise BudgetError("budget.max_cpu_percent is required")
    if not isinstance(cpu, (int, float)):
        raise BudgetError("budget.max_cpu_percent must be a number")
    if cpu <= 0 or cpu > 100:
        raise BudgetError(
            f"budget.max_cpu_percent must be in (0, 100], got {cpu}"
        )
    validated_budget["max_cpu_percent"] = float(cpu)

    mem = budget.get("max_memory_bytes")
    if mem is None:
        raise BudgetError("budget.max_memory_bytes is required")
    if not isinstance(mem, int) or mem < 1:
        raise BudgetError(
            "budget.max_memory_bytes must be a positive integer"
        )
    validated_budget["max_memory_bytes"] = mem

    disk = budget.get("max_disk_bytes")
    if disk is not None:
        if not isinstance(disk, int) or disk < 1:
            raise BudgetError(
                "budget.max_disk_bytes must be a positive integer"
            )
        validated_budget["max_disk_bytes"] = disk

    return validated_budget


def _validate_permissions(permissions: Any) -> list[str]:
    if not isinstance(permissions, list):
        raise PermissionError("permissions must be a list of strings")
    result: list[str] = []
    for i, perm in enumerate(permissions):
        if not isinstance(perm, str) or not perm:
            raise PermissionError(
                f"permissions[{i}] must be a non-empty string"
            )
        if perm not in KNOWN_PERMISSIONS:
            raise PermissionError(
                f"unknown permission: {perm!r}"
            )
        if perm in result:
            raise PermissionError(f"duplicate permission: {perm!r}")
        result.append(perm)
    return result
