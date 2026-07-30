#!/usr/bin/env python3

from __future__ import annotations

import contextlib
import hashlib
import hmac
import html
import json
import os
import re
import secrets
import sqlite3
import time
from http import HTTPStatus
from http.cookies import SimpleCookie
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import parse_qs, urlparse

HOST = os.environ.get("PROFILE_HOST", "0.0.0.0")
PORT = int(os.environ.get("PROFILE_PORT", "8000"))

DATA_DIR = Path(os.environ.get("PROFILE_DATA_DIR", "/data"))
DB_PATH = DATA_DIR / "macksie.db"
LEGACY_PROFILE_PATH = DATA_DIR / "profile.json"
SEED_PATH = Path(os.environ.get("PROFILE_SEED_PATH", "/seed/profile.json"))

DATA_DIR.mkdir(parents=True, exist_ok=True)

COOKIE_NAME = "macksie_session"
SESSION_MAX_AGE_SECONDS = int(
    os.environ.get("SESSION_MAX_AGE_SECONDS", str(30 * 24 * 3600))
)

SCRYPT_N = 2**14
SCRYPT_R = 8
SCRYPT_P = 1

VISIBILITIES = ("public", "friends", "private")

POST_BODY_MAX = 5_000
GUESTBOOK_NAME_MAX = 60
GUESTBOOK_MESSAGE_MAX = 1_000
GUESTBOOK_MIN_INTERVAL_SECONDS = 15
GUESTBOOK_REQUIRES_APPROVAL = os.environ.get(
    "GUESTBOOK_REQUIRES_APPROVAL", ""
).strip().lower() in ("1", "true", "yes")

PROFILE_MODULES_MAX = 32
PROFILE_MODULE_FIELD_MAX = 500

SIGNUP_EMAIL_MAX = 254
SIGNUP_SOURCE_MAX = 40
SIGNUP_MIN_INTERVAL_SECONDS = 5
EMAIL_PATTERN = re.compile(r"^[^@\s]+@[^@\s]+\.[^@\s]+$")

SIGNUP_CORS_ORIGINS = {
    "https://macksie.com",
    "https://www.macksie.com",
    "https://maxwell.macksie.com",
}

_last_guestbook_post_by_ip: dict[str, float] = {}
_last_signup_by_ip: dict[str, float] = {}


# ---------------------------------------------------------------------------
# Database
# ---------------------------------------------------------------------------


@contextlib.contextmanager
def db_connection():
    conn = sqlite3.connect(DB_PATH, timeout=5)
    conn.row_factory = sqlite3.Row
    conn.execute("PRAGMA foreign_keys = ON")

    try:
        yield conn
        conn.commit()
    except Exception:
        conn.rollback()
        raise
    finally:
        conn.close()


def init_schema(conn: sqlite3.Connection) -> None:
    conn.execute("PRAGMA journal_mode = WAL")
    conn.executescript(
        """
        CREATE TABLE IF NOT EXISTS users (
            id INTEGER PRIMARY KEY,
            handle TEXT UNIQUE NOT NULL,
            display_name TEXT NOT NULL,
            email TEXT NOT NULL,
            password_hash BLOB NOT NULL,
            password_salt BLOB NOT NULL,
            status TEXT NOT NULL DEFAULT '',
            mood TEXT NOT NULL DEFAULT '',
            location TEXT NOT NULL DEFAULT '',
            tagline TEXT NOT NULL DEFAULT '',
            about TEXT NOT NULL DEFAULT '',
            mission TEXT NOT NULL DEFAULT '',
            modules_json TEXT NOT NULL DEFAULT '[]',
            created_at INTEGER NOT NULL
        );

        CREATE TABLE IF NOT EXISTS sessions (
            token TEXT PRIMARY KEY,
            user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
            created_at INTEGER NOT NULL,
            expires_at INTEGER NOT NULL
        );

        CREATE TABLE IF NOT EXISTS posts (
            id INTEGER PRIMARY KEY,
            user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
            body TEXT NOT NULL,
            visibility TEXT NOT NULL DEFAULT 'public',
            created_at INTEGER NOT NULL
        );

        CREATE TABLE IF NOT EXISTS guestbook_entries (
            id INTEGER PRIMARY KEY,
            handle TEXT NOT NULL,
            name TEXT NOT NULL,
            message TEXT NOT NULL,
            approved INTEGER NOT NULL DEFAULT 1,
            created_at INTEGER NOT NULL
        );

        CREATE TABLE IF NOT EXISTS email_signups (
            id INTEGER PRIMARY KEY,
            email TEXT UNIQUE NOT NULL,
            source TEXT NOT NULL DEFAULT '',
            created_at INTEGER NOT NULL
        );
        """
    )

    existing_columns = {
        row["name"] for row in conn.execute("PRAGMA table_info(guestbook_entries)")
    }

    if "approved" not in existing_columns:
        conn.execute(
            "ALTER TABLE guestbook_entries ADD COLUMN approved INTEGER NOT NULL DEFAULT 1"
        )


def load_legacy_profile() -> dict:
    """Read the pre-database profile.json (live data if present, else seed)."""

    if LEGACY_PROFILE_PATH.exists():
        source = LEGACY_PROFILE_PATH
    elif SEED_PATH.exists():
        source = SEED_PATH
    else:
        raise RuntimeError("No profile seed file exists")

    return json.loads(source.read_text(encoding="utf-8"))


def migrate_seed_if_needed(conn: sqlite3.Connection) -> None:
    existing = conn.execute("SELECT COUNT(*) AS n FROM users").fetchone()["n"]

    if existing:
        return

    password = os.environ.get("PROFILE_ADMIN_PASSWORD")

    if not password:
        raise RuntimeError(
            "PROFILE_ADMIN_PASSWORD must be set for the first boot "
            "(used to create the initial maxwell login)."
        )

    profile = load_legacy_profile()
    digest, salt = hash_password(password)
    handle = str(profile.get("handle", "maxwell.macksie.com")).split(".")[0] or "maxwell"

    conn.execute(
        """
        INSERT INTO users (
            handle, display_name, email, password_hash, password_salt,
            status, mood, location, tagline, about, mission,
            modules_json, created_at
        ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
        """,
        (
            handle,
            profile.get("name", "Maxwell"),
            profile.get("email", "maxwell@macksie.com"),
            digest,
            salt,
            profile.get("status", ""),
            profile.get("mood", ""),
            profile.get("location", ""),
            profile.get("tagline", ""),
            profile.get("about", ""),
            profile.get("mission", ""),
            json.dumps(profile.get("modules", [])),
            int(time.time()),
        ),
    )


# ---------------------------------------------------------------------------
# Passwords and sessions
# ---------------------------------------------------------------------------


def hash_password(password: str, salt: bytes | None = None) -> tuple[bytes, bytes]:
    salt = salt or secrets.token_bytes(16)
    digest = hashlib.scrypt(
        password.encode("utf-8"),
        salt=salt,
        n=SCRYPT_N,
        r=SCRYPT_R,
        p=SCRYPT_P,
        dklen=32,
    )
    return digest, salt


def verify_password(password: str, digest: bytes, salt: bytes) -> bool:
    candidate, _ = hash_password(password, salt)
    return hmac.compare_digest(candidate, digest)


def create_session(conn: sqlite3.Connection, user_id: int) -> tuple[str, int]:
    token = secrets.token_urlsafe(32)
    now = int(time.time())
    expires_at = now + SESSION_MAX_AGE_SECONDS

    conn.execute(
        "INSERT INTO sessions (token, user_id, created_at, expires_at) "
        "VALUES (?, ?, ?, ?)",
        (token, user_id, now, expires_at),
    )

    return token, SESSION_MAX_AGE_SECONDS


def session_user(conn: sqlite3.Connection, cookie_header: str | None) -> sqlite3.Row | None:
    if not cookie_header:
        return None

    jar = SimpleCookie()
    jar.load(cookie_header)
    morsel = jar.get(COOKIE_NAME)

    if not morsel:
        return None

    row = conn.execute(
        """
        SELECT users.* FROM sessions
        JOIN users ON users.id = sessions.user_id
        WHERE sessions.token = ? AND sessions.expires_at > ?
        """,
        (morsel.value, int(time.time())),
    ).fetchone()

    return row


def session_cookie_header(token: str, max_age: int) -> str:
    return (
        f"{COOKIE_NAME}={token}; Path=/; HttpOnly; Secure; "
        f"SameSite=Strict; Max-Age={max_age}"
    )


def cleared_session_cookie_header() -> str:
    return f"{COOKIE_NAME}=; Path=/; HttpOnly; Secure; SameSite=Strict; Max-Age=0"


# ---------------------------------------------------------------------------
# Serialization
# ---------------------------------------------------------------------------


def profile_payload(user: sqlite3.Row) -> dict:
    return {
        "name": user["display_name"],
        "handle": f"{user['handle']}.macksie.com",
        "status": user["status"],
        "mood": user["mood"],
        "location": user["location"],
        "tagline": user["tagline"],
        "about": user["about"],
        "mission": user["mission"],
        "email": user["email"],
        "modules": json.loads(user["modules_json"]),
    }


def validated_modules(value) -> list[dict[str, str]]:
    if not isinstance(value, list):
        raise ValueError("modules must be an array")

    if len(value) > PROFILE_MODULES_MAX:
        raise ValueError(f"modules may contain at most {PROFILE_MODULES_MAX} entries")

    modules = []

    for index, module in enumerate(value):
        if not isinstance(module, dict):
            raise ValueError(f"modules[{index}] must be an object")

        unknown_fields = set(module) - {"name", "description", "status"}

        if unknown_fields:
            fields = ", ".join(sorted(unknown_fields))
            raise ValueError(f"modules[{index}] has unknown fields: {fields}")

        normalized = {}

        for field in ("name", "description", "status"):
            field_value = module.get(field, "")

            if not isinstance(field_value, str):
                raise ValueError(f"modules[{index}].{field} must be a string")

            if len(field_value) > PROFILE_MODULE_FIELD_MAX:
                raise ValueError(
                    f"modules[{index}].{field} exceeds "
                    f"{PROFILE_MODULE_FIELD_MAX} characters"
                )

            normalized[field] = field_value

        if not normalized["name"].strip():
            raise ValueError(f"modules[{index}].name is required")

        modules.append(normalized)

    return modules


def post_payload(row) -> dict:
    return {
        "id": row["id"],
        "body": row["body"],
        "visibility": row["visibility"],
        "created_at": row["created_at"],
    }


def guestbook_payload(row) -> dict:
    return {
        "id": row["id"],
        "name": row["name"],
        "message": row["message"],
        "approved": bool(row["approved"]),
        "created_at": row["created_at"],
    }


# ---------------------------------------------------------------------------
# HTTP handler
# ---------------------------------------------------------------------------


ADMIN_HTML = """<!doctype html>
<html lang="en">
<head>
    <meta charset="utf-8">
    <meta name="viewport" content="width=device-width,initial-scale=1">
    <title>Maxwell's Macksie — Private Profile Editor</title>

    <style>
        :root { color-scheme: dark; font-family: system-ui, sans-serif; }
        * { box-sizing: border-box; }
        body {
            max-width: 720px;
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
        h1 { margin: 0 0 8px; }
        label { display: block; margin: 14px 0 4px; font-weight: bold; }
        input, textarea {
            width: 100%;
            padding: 8px;
            color: #dfffe1;
            background: #040704;
            border: 2px inset #888;
            font: 14px/1.4 monospace;
        }
        textarea { min-height: 90px; resize: vertical; }
        .actions { margin-top: 16px; display: flex; gap: 10px; flex-wrap: wrap; }
        button {
            padding: 10px 16px;
            background: #3d73c9;
            color: #fff;
            border: 2px outset #7896d2;
            font-weight: bold;
            cursor: pointer;
        }
        #message { margin-top: 12px; font-weight: bold; }
        .ok { color: #63ff5f; }
        .err { color: #ff5f5f; }
        #editor { display: none; }
    </style>
</head>
<body>
    <header>
        <h1>Private Profile Editor</h1>
        <p>Log in to edit Maxwell's identity fields. This does not post to the Wall.</p>
    </header>

    <section id="login">
        <label for="password">Password</label>
        <input id="password" type="password" autocomplete="current-password">
        <div class="actions">
            <button id="login-button" type="button">Log in</button>
        </div>
    </section>

    <section id="editor">
        <label for="status">Status</label>
        <input id="status">
        <label for="mood">Mood</label>
        <input id="mood">
        <label for="location">Location</label>
        <input id="location">
        <label for="tagline">Tagline</label>
        <input id="tagline">
        <label for="about">About</label>
        <textarea id="about"></textarea>
        <label for="mission">Mission</label>
        <textarea id="mission"></textarea>

        <div class="actions">
            <button id="save-button" type="button">Save</button>
            <button id="logout-button" type="button">Log out</button>
        </div>
    </section>

    <p id="message"></p>

    <script>
        const fields = ["status", "mood", "location", "tagline", "about", "mission"];
        let ownerHandle = "maxwell";

        async function loadOwnerHandle() {
            const response = await fetch("/status", { cache: "no-store" });
            const status = await response.json();
            ownerHandle = (status.handle || ownerHandle).split(".")[0];
        }

        function report(text, ok) {
            const el = document.querySelector("#message");
            el.textContent = text;
            el.className = ok ? "ok" : "err";
        }

        async function loadProfile() {
            const response = await fetch("/profile", { cache: "no-store" });
            const profile = await response.json();
            fields.forEach((field) => {
                document.querySelector(`#${field}`).value = profile[field] || "";
            });
        }

        async function login() {
            try {
                const response = await fetch("/auth/login", {
                    method: "POST",
                    headers: { "Content-Type": "application/json" },
                    body: JSON.stringify({
                        handle: ownerHandle,
                        password: document.querySelector("#password").value,
                    }),
                });

                if (!response.ok) {
                    const body = await response.json();
                    throw new Error(body.error || `HTTP ${response.status}`);
                }

                document.querySelector("#login").style.display = "none";
                document.querySelector("#editor").style.display = "block";
                await loadProfile();
                report("Logged in.", true);
            } catch (error) {
                report(`Login failed: ${error.message}`, false);
            }
        }

        async function save() {
            try {
                const payload = {};
                fields.forEach((field) => {
                    payload[field] = document.querySelector(`#${field}`).value;
                });

                const response = await fetch("/profile", {
                    method: "PATCH",
                    headers: { "Content-Type": "application/json" },
                    body: JSON.stringify(payload),
                });

                const body = await response.json();

                if (!response.ok) {
                    throw new Error(body.error || `HTTP ${response.status}`);
                }

                report("Saved. Refresh the public profile to see changes.", true);
            } catch (error) {
                report(`Save failed: ${error.message}`, false);
            }
        }

        async function logout() {
            await fetch("/auth/logout", { method: "POST" });
            document.querySelector("#editor").style.display = "none";
            document.querySelector("#login").style.display = "block";
            report("Logged out.", true);
        }

        document.querySelector("#login-button").addEventListener("click", login);
        document.querySelector("#save-button").addEventListener("click", save);
        document.querySelector("#logout-button").addEventListener("click", logout);
        loadOwnerHandle();
    </script>
</body>
</html>
"""


class ProfileHandler(BaseHTTPRequestHandler):
    server_version = "MacksieProfile/0.2"

    def log_message(self, format_string: str, *arguments: object) -> None:
        print(
            f"{self.address_string()} "
            f"{self.log_date_time_string()} "
            f"{format_string % arguments}",
            flush=True,
        )

    # -- low-level response helpers ---------------------------------------

    def send_bytes(
        self,
        body: bytes,
        content_type: str,
        status: HTTPStatus = HTTPStatus.OK,
        extra_headers: dict[str, str] | None = None,
    ) -> None:
        self.send_response(status)
        self.send_header("Content-Type", content_type)
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", "no-store")
        self.send_header("X-Content-Type-Options", "nosniff")

        for name, value in (extra_headers or {}).items():
            self.send_header(name, value)

        self.end_headers()
        self.wfile.write(body)

    def send_json(
        self,
        value: object,
        status: HTTPStatus = HTTPStatus.OK,
        extra_headers: dict[str, str] | None = None,
    ) -> None:
        body = (
            json.dumps(value, ensure_ascii=False, separators=(",", ":")) + "\n"
        ).encode("utf-8")

        self.send_bytes(
            body,
            "application/json; charset=utf-8",
            status,
            extra_headers,
        )

    def send_error_json(
        self,
        message: str,
        status: HTTPStatus,
        extra_headers: dict[str, str] | None = None,
    ) -> None:
        self.send_json({"error": message}, status, extra_headers)

    def cors_headers(self) -> dict[str, str]:
        origin = self.headers.get("Origin", "")

        if origin not in SIGNUP_CORS_ORIGINS:
            return {}

        return {
            "Access-Control-Allow-Origin": origin,
            "Vary": "Origin",
        }

    def request_path(self) -> str:
        return urlparse(self.path).path

    def query_param(self, name: str, default: str | None = None) -> str | None:
        query = parse_qs(urlparse(self.path).query)
        values = query.get(name)
        return values[0] if values else default

    def read_json_body(self, max_size: int) -> dict:
        content_length = int(self.headers.get("Content-Length", "0"))

        if content_length <= 0 or content_length > max_size:
            raise ValueError("Invalid request size")

        raw_body = self.rfile.read(content_length)
        value = json.loads(raw_body.decode("utf-8"))

        if not isinstance(value, dict):
            raise ValueError("Request body must be a JSON object")

        return value

    # -- GET -----------------------------------------------------------

    def do_GET(self) -> None:
        path = self.request_path()

        try:
            if path in ("/", "/admin"):
                self.send_bytes(ADMIN_HTML.encode("utf-8"), "text/html; charset=utf-8")
                return

            if path == "/profile":
                self.handle_get_profile()
                return

            if path == "/status":
                self.handle_get_status()
                return

            if path == "/posts":
                self.handle_get_posts()
                return

            if path == "/guestbook":
                self.handle_get_guestbook()
                return

            if path == "/guestbook/pending":
                self.handle_get_guestbook_pending()
                return

            if path == "/auth/me":
                self.handle_get_session()
                return

            self.send_error_json("Not found", HTTPStatus.NOT_FOUND)
        except (RuntimeError, ValueError, sqlite3.Error) as error:
            self.send_error_json(str(error), HTTPStatus.INTERNAL_SERVER_ERROR)

    def handle_get_profile(self) -> None:
        handle = self.query_param("handle", "")

        with db_connection() as conn:
            if handle:
                user = conn.execute(
                    "SELECT * FROM users WHERE handle = ?", (handle,)
                ).fetchone()
            else:
                user = conn.execute("SELECT * FROM users ORDER BY id LIMIT 1").fetchone()

        if not user:
            self.send_error_json("Unknown profile", HTTPStatus.NOT_FOUND)
            return

        self.send_json(profile_payload(user))

    def handle_get_status(self) -> None:
        with db_connection() as conn:
            user = conn.execute(
                "SELECT * FROM users ORDER BY id LIMIT 1"
            ).fetchone()

        self.send_json(
            {
                "status": "ok",
                "service": "macksie-profile-api",
                "version": "0.2.0",
                "handle": profile_payload(user)["handle"] if user else "unknown",
                "unix_time": int(time.time()),
            }
        )

    def handle_get_posts(self) -> None:
        handle = self.query_param("handle", "maxwell")

        with db_connection() as conn:
            owner = conn.execute(
                "SELECT * FROM users WHERE handle = ?", (handle,)
            ).fetchone()

            if not owner:
                self.send_error_json("Unknown profile", HTTPStatus.NOT_FOUND)
                return

            viewer = session_user(conn, self.headers.get("Cookie"))
            is_owner = bool(viewer) and viewer["id"] == owner["id"]

            if is_owner:
                rows = conn.execute(
                    "SELECT * FROM posts WHERE user_id = ? "
                    "ORDER BY created_at DESC LIMIT 100",
                    (owner["id"],),
                ).fetchall()
            else:
                rows = conn.execute(
                    "SELECT * FROM posts WHERE user_id = ? AND visibility = 'public' "
                    "ORDER BY created_at DESC LIMIT 100",
                    (owner["id"],),
                ).fetchall()

        self.send_json({"posts": [post_payload(row) for row in rows]})

    def handle_get_guestbook(self) -> None:
        handle = self.query_param("handle", "maxwell")

        with db_connection() as conn:
            rows = conn.execute(
                "SELECT * FROM guestbook_entries WHERE handle = ? AND approved = 1 "
                "ORDER BY created_at DESC LIMIT 100",
                (handle,),
            ).fetchall()

        self.send_json({"entries": [guestbook_payload(row) for row in rows]})

    def handle_get_guestbook_pending(self) -> None:
        with db_connection() as conn:
            user = session_user(conn, self.headers.get("Cookie"))

            if not user:
                self.send_error_json("Not logged in", HTTPStatus.UNAUTHORIZED)
                return

            rows = conn.execute(
                "SELECT * FROM guestbook_entries WHERE handle = ? AND approved = 0 "
                "ORDER BY created_at DESC LIMIT 100",
                (user["handle"],),
            ).fetchall()

        self.send_json({"entries": [guestbook_payload(row) for row in rows]})

    def handle_get_session(self) -> None:
        with db_connection() as conn:
            user = session_user(conn, self.headers.get("Cookie"))

        if not user:
            self.send_error_json("Not logged in", HTTPStatus.UNAUTHORIZED)
            return

        self.send_json({"handle": user["handle"], "display_name": user["display_name"]})

    # -- POST ------------------------------------------------------------

    def do_POST(self) -> None:
        path = self.request_path()

        try:
            if path == "/auth/login":
                self.handle_login()
                return

            if path == "/auth/logout":
                self.handle_logout()
                return

            if path == "/auth/change-password":
                self.handle_change_password()
                return

            if path == "/posts":
                self.handle_create_post()
                return

            if path == "/guestbook":
                self.handle_create_guestbook_entry()
                return

            if path.startswith("/guestbook/") and path.endswith("/approve"):
                self.handle_moderate_guestbook_entry(path, approve=True)
                return

            if path.startswith("/guestbook/") and path.endswith("/reject"):
                self.handle_moderate_guestbook_entry(path, approve=False)
                return

            if path == "/signup":
                self.handle_create_signup()
                return

            self.send_error_json("Not found", HTTPStatus.NOT_FOUND)
        except (
            UnicodeDecodeError,
            json.JSONDecodeError,
            ValueError,
            RuntimeError,
            sqlite3.Error,
        ) as error:
            self.send_error_json(str(error), HTTPStatus.BAD_REQUEST)

    def handle_login(self) -> None:
        body = self.read_json_body(max_size=2_000)
        handle = str(body.get("handle", "")).strip()
        password = str(body.get("password", ""))

        if not handle or not password:
            raise ValueError("a handle and password are both required")

        with db_connection() as conn:
            user = conn.execute(
                "SELECT * FROM users WHERE handle = ?", (handle,)
            ).fetchone()

            if not user or not verify_password(
                password, user["password_hash"], user["password_salt"]
            ):
                self.send_error_json("Incorrect password", HTTPStatus.UNAUTHORIZED)
                return

            token, max_age = create_session(conn, user["id"])

        self.send_json(
            {"logged_in": True},
            extra_headers={"Set-Cookie": session_cookie_header(token, max_age)},
        )

    def handle_logout(self) -> None:
        cookie_header = self.headers.get("Cookie")

        if cookie_header:
            jar = SimpleCookie()
            jar.load(cookie_header)
            morsel = jar.get(COOKIE_NAME)

            if morsel:
                with db_connection() as conn:
                    conn.execute(
                        "DELETE FROM sessions WHERE token = ?", (morsel.value,)
                    )

        self.send_json(
            {"logged_out": True},
            extra_headers={"Set-Cookie": cleared_session_cookie_header()},
        )

    def handle_change_password(self) -> None:
        with db_connection() as conn:
            user = session_user(conn, self.headers.get("Cookie"))

            if not user:
                self.send_error_json("Not logged in", HTTPStatus.UNAUTHORIZED)
                return

            body = self.read_json_body(max_size=2_000)
            current_password = str(body.get("current_password", ""))
            new_password = str(body.get("new_password", ""))

            if not verify_password(
                current_password, user["password_hash"], user["password_salt"]
            ):
                self.send_error_json(
                    "Current password is incorrect", HTTPStatus.UNAUTHORIZED
                )
                return

            if len(new_password) < 8:
                raise ValueError("New password must be at least 8 characters")

            digest, salt = hash_password(new_password)
            conn.execute(
                "UPDATE users SET password_hash = ?, password_salt = ? WHERE id = ?",
                (digest, salt, user["id"]),
            )

        self.send_json({"changed": True})

    def handle_create_post(self) -> None:
        with db_connection() as conn:
            user = session_user(conn, self.headers.get("Cookie"))

            if not user:
                self.send_error_json("Not logged in", HTTPStatus.UNAUTHORIZED)
                return

            body = self.read_json_body(max_size=POST_BODY_MAX + 200)
            text = str(body.get("body", "")).strip()
            visibility = str(body.get("visibility", "public")).strip().lower()

            if not text:
                raise ValueError("you must write something before posting")

            if len(text) > POST_BODY_MAX:
                raise ValueError(f"your post exceeds {POST_BODY_MAX} characters")

            if visibility not in VISIBILITIES:
                raise ValueError(f"visibility must be one of {VISIBILITIES}")

            escaped = html.escape(text)
            now = int(time.time())
            cursor = conn.execute(
                "INSERT INTO posts (user_id, body, visibility, created_at) "
                "VALUES (?, ?, ?, ?)",
                (user["id"], escaped, visibility, now),
            )
            post_id = cursor.lastrowid

        self.send_json(
            {
                "id": post_id,
                "body": escaped,
                "visibility": visibility,
                "created_at": now,
            },
            status=HTTPStatus.CREATED,
        )

    def handle_create_guestbook_entry(self) -> None:
        client_ip = self.client_address[0]
        now = time.time()
        last = _last_guestbook_post_by_ip.get(client_ip)

        if last is not None and now - last < GUESTBOOK_MIN_INTERVAL_SECONDS:
            self.send_error_json(
                "Please wait a moment before signing again", HTTPStatus.TOO_MANY_REQUESTS
            )
            return

        body = self.read_json_body(
            max_size=GUESTBOOK_NAME_MAX + GUESTBOOK_MESSAGE_MAX + 200
        )
        name = str(body.get("name", "")).strip()
        message = str(body.get("message", "")).strip()

        if not name or not message:
            raise ValueError("a name and message are both required")

        if len(name) > GUESTBOOK_NAME_MAX:
            raise ValueError(f"your name exceeds {GUESTBOOK_NAME_MAX} characters")

        if len(message) > GUESTBOOK_MESSAGE_MAX:
            raise ValueError(f"your message exceeds {GUESTBOOK_MESSAGE_MAX} characters")

        handle = self.query_param("handle", "maxwell")
        created_at = int(now)
        escaped_name = html.escape(name)
        escaped_message = html.escape(message)
        approved = 0 if GUESTBOOK_REQUIRES_APPROVAL else 1

        with db_connection() as conn:
            cursor = conn.execute(
                "INSERT INTO guestbook_entries "
                "(handle, name, message, approved, created_at) "
                "VALUES (?, ?, ?, ?, ?)",
                (handle, escaped_name, escaped_message, approved, created_at),
            )
            entry_id = cursor.lastrowid

        _last_guestbook_post_by_ip[client_ip] = now

        self.send_json(
            {
                "id": entry_id,
                "name": escaped_name,
                "message": escaped_message,
                "approved": bool(approved),
                "created_at": created_at,
            },
            status=HTTPStatus.CREATED,
        )

    def handle_moderate_guestbook_entry(self, path: str, *, approve: bool) -> None:
        parts = path.strip("/").split("/")

        if len(parts) != 3 or not parts[1].isdigit():
            self.send_error_json("Not found", HTTPStatus.NOT_FOUND)
            return

        entry_id = int(parts[1])

        with db_connection() as conn:
            user = session_user(conn, self.headers.get("Cookie"))

            if not user:
                self.send_error_json("Not logged in", HTTPStatus.UNAUTHORIZED)
                return

            entry = conn.execute(
                "SELECT * FROM guestbook_entries WHERE id = ? AND handle = ?",
                (entry_id, user["handle"]),
            ).fetchone()

            if not entry:
                self.send_error_json("Unknown guestbook entry", HTTPStatus.NOT_FOUND)
                return

            if approve:
                conn.execute(
                    "UPDATE guestbook_entries SET approved = 1 WHERE id = ?",
                    (entry_id,),
                )
            else:
                conn.execute(
                    "DELETE FROM guestbook_entries WHERE id = ?", (entry_id,)
                )

        self.send_json({"id": entry_id, "approved": approve})

    def handle_create_signup(self) -> None:
        client_ip = self.client_address[0]
        now = time.time()
        last = _last_signup_by_ip.get(client_ip)

        try:
            if last is not None and now - last < SIGNUP_MIN_INTERVAL_SECONDS:
                raise ValueError("Please wait a moment before signing up again")

            body = self.read_json_body(max_size=SIGNUP_EMAIL_MAX + SIGNUP_SOURCE_MAX + 200)
            email = str(body.get("email", "")).strip().lower()
            source = str(body.get("source", "")).strip()

            if not email:
                raise ValueError("an email is required to sign up")

            if len(email) > SIGNUP_EMAIL_MAX or not EMAIL_PATTERN.match(email):
                raise ValueError("that does not look like a real email")

            if len(source) > SIGNUP_SOURCE_MAX:
                raise ValueError(f"source exceeds {SIGNUP_SOURCE_MAX} characters")
        except ValueError as error:
            status = (
                HTTPStatus.TOO_MANY_REQUESTS
                if "Patience" in str(error)
                else HTTPStatus.BAD_REQUEST
            )
            self.send_error_json(str(error), status, extra_headers=self.cors_headers())
            return

        created_at = int(now)

        with db_connection() as conn:
            try:
                cursor = conn.execute(
                    "INSERT INTO email_signups (email, source, created_at) "
                    "VALUES (?, ?, ?)",
                    (email, source, created_at),
                )
                signup_id = cursor.lastrowid
                already = False
            except sqlite3.IntegrityError:
                already = True
                signup_id = None

        _last_signup_by_ip[client_ip] = now

        self.send_json(
            {
                "id": signup_id,
                "email": email,
                "already": already,
                "message": (
                    "You're already signed up."
                    if already
                    else "You're signed up. We'll let you know when it opens."
                ),
            },
            status=HTTPStatus.OK if already else HTTPStatus.CREATED,
            extra_headers=self.cors_headers(),
        )

    # -- PATCH -------------------------------------------------------------

    def do_PATCH(self) -> None:
        if self.request_path() != "/profile":
            self.send_error_json("Not found", HTTPStatus.NOT_FOUND)
            return

        try:
            with db_connection() as conn:
                user = session_user(conn, self.headers.get("Cookie"))

                if not user:
                    self.send_error_json("Not logged in", HTTPStatus.UNAUTHORIZED)
                    return

                body = self.read_json_body(max_size=20_000)
                editable = ("status", "mood", "location", "tagline", "about", "mission")
                updates = {}

                for field in editable:
                    if field in body:
                        value = body[field]

                        if not isinstance(value, str):
                            raise ValueError(f"{field} must be a string")

                        updates[field] = value

                if "modules" in body:
                    updates["modules_json"] = json.dumps(
                        validated_modules(body["modules"])
                    )

                if not updates:
                    raise ValueError("No editable fields were provided")

                assignments = ", ".join(f"{field} = ?" for field in updates)
                conn.execute(
                    f"UPDATE users SET {assignments} WHERE id = ?",
                    (*updates.values(), user["id"]),
                )

                refreshed = conn.execute(
                    "SELECT * FROM users WHERE id = ?", (user["id"],)
                ).fetchone()

            self.send_json({"saved": True, "profile": profile_payload(refreshed)})
        except (
            UnicodeDecodeError,
            json.JSONDecodeError,
            ValueError,
            RuntimeError,
            sqlite3.Error,
        ) as error:
            self.send_error_json(str(error), HTTPStatus.BAD_REQUEST)

    # -- OPTIONS (CORS preflight, /signup only) -----------------------------

    def do_OPTIONS(self) -> None:
        if self.request_path() != "/signup":
            self.send_error_json("Not found", HTTPStatus.NOT_FOUND)
            return

        headers = self.cors_headers()
        headers["Access-Control-Allow-Methods"] = "POST, OPTIONS"
        headers["Access-Control-Allow-Headers"] = "Content-Type"
        self.send_bytes(b"", "text/plain", HTTPStatus.NO_CONTENT, headers)

    # -- PUT (retired) -------------------------------------------------------

    def do_PUT(self) -> None:
        self.send_error_json(
            "PUT /profile is retired. POST /auth/login, then PATCH /profile.",
            HTTPStatus.GONE,
        )


def main() -> None:
    with db_connection() as conn:
        init_schema(conn)
        migrate_seed_if_needed(conn)

    print(f"Macksie Profile API listening on {HOST}:{PORT}", flush=True)

    server = ThreadingHTTPServer((HOST, PORT), ProfileHandler)
    server.serve_forever()


if __name__ == "__main__":
    main()
