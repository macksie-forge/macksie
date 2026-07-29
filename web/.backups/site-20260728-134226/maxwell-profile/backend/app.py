#!/usr/bin/env python3

from __future__ import annotations

import html
import json
import os
import shutil
import tempfile
import time
from http import HTTPStatus
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import urlparse

HOST = os.environ.get("PROFILE_HOST", "0.0.0.0")
PORT = int(os.environ.get("PROFILE_PORT", "8000"))

DATA_DIR = Path(os.environ.get("PROFILE_DATA_DIR", "/data"))
PROFILE_PATH = DATA_DIR / "profile.json"
SEED_PATH = Path(os.environ.get("PROFILE_SEED_PATH", "/seed/profile.json"))

DATA_DIR.mkdir(parents=True, exist_ok=True)


def validate_profile(value: object) -> dict:
    if not isinstance(value, dict):
        raise ValueError("Profile must be a JSON object")

    required_strings = (
        "name",
        "handle",
        "status",
        "mood",
        "location",
        "tagline",
        "about",
        "mission",
        "email",
    )

    for field in required_strings:
        item = value.get(field)

        if not isinstance(item, str) or not item.strip():
            raise ValueError(f"{field} must be a non-empty string")

    modules = value.get("modules")

    if not isinstance(modules, list):
        raise ValueError("modules must be a list")

    for index, module in enumerate(modules):
        if not isinstance(module, dict):
            raise ValueError(f"modules[{index}] must be an object")

        for field in ("name", "description", "status"):
            item = module.get(field)

            if not isinstance(item, str) or not item.strip():
                raise ValueError(
                    f"modules[{index}].{field} must be a non-empty string"
                )

    return value


def load_profile() -> dict:
    if not PROFILE_PATH.exists():
        if not SEED_PATH.exists():
            raise RuntimeError("No profile seed file exists")

        shutil.copyfile(SEED_PATH, PROFILE_PATH)

    try:
        profile = json.loads(PROFILE_PATH.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError) as error:
        raise RuntimeError(f"Could not read profile: {error}") from error

    return validate_profile(profile)


def save_profile(profile: dict) -> None:
    validated = validate_profile(profile)
    text = json.dumps(validated, indent=2, ensure_ascii=False) + "\n"

    file_descriptor, temporary_name = tempfile.mkstemp(
        dir=DATA_DIR,
        prefix=".profile-",
        suffix=".json",
        text=True,
    )

    try:
        with os.fdopen(file_descriptor, "w", encoding="utf-8") as stream:
            stream.write(text)
            stream.flush()
            os.fsync(stream.fileno())

        os.replace(temporary_name, PROFILE_PATH)
    finally:
        temporary_path = Path(temporary_name)

        if temporary_path.exists():
            temporary_path.unlink()


ADMIN_HTML = """<!doctype html>
<html lang="en">
<head>
    <meta charset="utf-8">
    <meta
        name="viewport"
        content="width=device-width,initial-scale=1"
    >
    <title>Maxwell's Macksie — Private Profile Editor</title>

    <style>
        :root {
            color-scheme: dark;
            font-family: system-ui, sans-serif;
        }

        * {
            box-sizing: border-box;
        }

        body {
            max-width: 1050px;
            margin: 0 auto;
            padding: 25px;
            background: #090b19;
            color: #f4f5ff;
        }

        header {
            padding: 20px;
            background: #171b38;
            border: 2px solid #5965ba;
        }

        h1 {
            margin: 0 0 8px;
        }

        .warning {
            color: #ffe45e;
            font-weight: bold;
        }

        textarea {
            width: 100%;
            min-height: 65vh;
            margin-top: 20px;
            padding: 16px;
            resize: vertical;
            color: #dfffe1;
            background: #040704;
            border: 2px inset #888;
            font: 14px/1.45 monospace;
            tab-size: 2;
        }

        .actions {
            margin-top: 14px;
            display: flex;
            flex-wrap: wrap;
            gap: 10px;
        }

        button {
            padding: 10px 18px;
            color: #111;
            background: #ffe500;
            border: 3px outset #fff;
            font-weight: 900;
            cursor: pointer;
        }

        button:active {
            border-style: inset;
        }

        #status {
            min-height: 24px;
            margin-top: 14px;
            font-family: monospace;
        }

        .good {
            color: #6cff75;
        }

        .bad {
            color: #ff6f6f;
        }
    </style>
</head>

<body>
    <header>
        <h1>Maxwell's Private Profile Editor</h1>

        <p>
            This edits the persistent data used by
            <strong>maxwell.macksie.com</strong>.
        </p>

        <p class="warning">
            This page is bound to the server's localhost and opened through SSH.
        </p>
    </header>

    <textarea
        id="editor"
        spellcheck="false"
        aria-label="Profile JSON"
    ></textarea>

    <div class="actions">
        <button id="save" type="button">SAVE PROFILE</button>
        <button id="reload" type="button">RELOAD FROM SERVER</button>
        <button id="public" type="button">OPEN PUBLIC PROFILE</button>
    </div>

    <div id="status"></div>

    <script>
        const editor = document.querySelector("#editor");
        const status = document.querySelector("#status");

        function report(message, good) {
            status.textContent = message;
            status.className = good ? "good" : "bad";
        }

        async function loadProfile() {
            report("Loading profile…", true);

            try {
                const response = await fetch("/profile", {
                    cache: "no-store"
                });

                const body = await response.json();

                if (!response.ok) {
                    throw new Error(body.error || `HTTP ${response.status}`);
                }

                editor.value = JSON.stringify(body, null, 2);
                report("Profile loaded.", true);
            } catch (error) {
                report(`Load failed: ${error.message}`, false);
            }
        }

        async function saveProfile() {
            let profile;

            try {
                profile = JSON.parse(editor.value);
            } catch (error) {
                report(`Invalid JSON: ${error.message}`, false);
                return;
            }

            report("Saving…", true);

            try {
                const response = await fetch("/profile", {
                    method: "PUT",
                    headers: {
                        "Content-Type": "application/json"
                    },
                    body: JSON.stringify(profile)
                });

                const body = await response.json();

                if (!response.ok) {
                    throw new Error(body.error || `HTTP ${response.status}`);
                }

                editor.value = JSON.stringify(body.profile, null, 2);
                report("Saved. Refresh the public profile.", true);
            } catch (error) {
                report(`Save failed: ${error.message}`, false);
            }
        }

        document.querySelector("#save")
            .addEventListener("click", saveProfile);

        document.querySelector("#reload")
            .addEventListener("click", loadProfile);

        document.querySelector("#public")
            .addEventListener("click", () => {
                window.open("https://maxwell.macksie.com", "_blank");
            });

        loadProfile();
    </script>
</body>
</html>
"""


class ProfileHandler(BaseHTTPRequestHandler):
    server_version = "MacksieProfile/0.1"

    def log_message(self, format_string: str, *arguments: object) -> None:
        print(
            f"{self.address_string()} "
            f"{self.log_date_time_string()} "
            f"{format_string % arguments}",
            flush=True,
        )

    def send_bytes(
        self,
        body: bytes,
        content_type: str,
        status: HTTPStatus = HTTPStatus.OK,
    ) -> None:
        self.send_response(status)
        self.send_header("Content-Type", content_type)
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", "no-store")
        self.send_header("X-Content-Type-Options", "nosniff")
        self.end_headers()
        self.wfile.write(body)

    def send_json(
        self,
        value: object,
        status: HTTPStatus = HTTPStatus.OK,
    ) -> None:
        body = (
            json.dumps(value, ensure_ascii=False, separators=(",", ":"))
            + "\n"
        ).encode("utf-8")

        self.send_bytes(
            body,
            "application/json; charset=utf-8",
            status,
        )

    def send_error_json(
        self,
        message: str,
        status: HTTPStatus,
    ) -> None:
        self.send_json({"error": message}, status)

    def request_path(self) -> str:
        return urlparse(self.path).path

    def do_GET(self) -> None:
        path = self.request_path()

        try:
            if path in ("/", "/admin"):
                self.send_bytes(
                    ADMIN_HTML.encode("utf-8"),
                    "text/html; charset=utf-8",
                )
                return

            if path == "/profile":
                self.send_json(load_profile())
                return

            if path == "/status":
                profile = load_profile()

                self.send_json(
                    {
                        "status": "ok",
                        "service": "macksie-profile-api",
                        "version": "0.1.0",
                        "handle": profile["handle"],
                        "unix_time": int(time.time()),
                    }
                )
                return

            self.send_error_json(
                "Not found",
                HTTPStatus.NOT_FOUND,
            )
        except (RuntimeError, ValueError) as error:
            self.send_error_json(
                str(error),
                HTTPStatus.INTERNAL_SERVER_ERROR,
            )

    def do_PUT(self) -> None:
        if self.request_path() != "/profile":
            self.send_error_json(
                "Not found",
                HTTPStatus.NOT_FOUND,
            )
            return

        try:
            content_length = int(self.headers.get("Content-Length", "0"))

            if content_length <= 0 or content_length > 1_000_000:
                raise ValueError("Invalid request size")

            raw_body = self.rfile.read(content_length)
            profile = json.loads(raw_body.decode("utf-8"))

            save_profile(profile)

            self.send_json(
                {
                    "saved": True,
                    "profile": load_profile(),
                }
            )
        except (
            UnicodeDecodeError,
            json.JSONDecodeError,
            ValueError,
            RuntimeError,
            OSError,
        ) as error:
            self.send_error_json(
                str(error),
                HTTPStatus.BAD_REQUEST,
            )


def main() -> None:
    profile = load_profile()

    print(
        f"Macksie Profile API serving {profile['handle']} "
        f"on {HOST}:{PORT}",
        flush=True,
    )

    server = ThreadingHTTPServer((HOST, PORT), ProfileHandler)
    server.serve_forever()


if __name__ == "__main__":
    main()
