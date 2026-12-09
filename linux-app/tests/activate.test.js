"use strict";
// Desktop activation: "Activate with a code" on the sign-in dialog — step 1 (name + code -> ticket),
// step 2 (password, backup email, sealed note -> session through the same adopt() path login uses).
// Contract: core/src/routes/accounts.rs (activate, activate/complete).
const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const vm = require("node:vm");
const { createSession } = require("../dist/session.js");
const app = fs.readFileSync(path.join(__dirname, "..", "dist", "app.js"), "utf8");
const css = fs.readFileSync(path.join(__dirname, "..", "dist", "shell-pass.css"), "utf8");

const fnSrc = (name) => {
  const a = app.indexOf(`function ${name}(`);
  assert.ok(a > 0, name);
  return app.slice(a, app.indexOf("\n}\n", a) + 3);
};

const SESSION = {
  account_name: "knight", device_id: "dev-1", access_token: "a1", refresh_token: "r1", family_id: "f1",
  access_expires_at_ms: 9_000_000, refresh_expires_at_ms: 99_000_000,
};

function harness({ now = () => 1_000_000, fail = {} } = {}) {
  const calls = [];
  const secrets = new Map();
  const session = createSession({
    now,
    secretStore: async (n, v) => { secrets.set(n, v); },
    secretLookup: async (n) => secrets.get(n) || null,
    secretClear: async (n) => { secrets.delete(n); },
    devicePublicKey: async () => "SPKI-KEY",
    request: async (method, p, body, token) => {
      calls.push({ method, path: p, body, token });
      if (fail[p]) throw new Error(fail[p]);
      if (p === "/api/v1/accounts/activate") return { account_name: "knight", ticket: "T1", ticket_expires_at_ms: 1_900_000 };
      if (p === "/api/v1/accounts/activate/complete") return SESSION;
      throw new Error("unscripted " + p);
    },
  });
  return { session, calls, secrets };
}

test("step 1 posts {username, code}, trims, and keeps the ticket", async () => {
  const { session, calls } = harness();
  const begun = await session.beginActivation("  Knight ", "  " + "c".repeat(43) + " ");
  assert.deepEqual(calls[0], { method: "POST", path: "/api/v1/accounts/activate", body: { username: "Knight", code: "c".repeat(43) }, token: null });
  assert.equal(begun.accountName, "knight");
  assert.equal(session.activationTicketLeftMs(), 900_000);
});

test("step 2 sends the ticket, password, backup_email and this computer's device_pubkey; claim only when present", async () => {
  const { session, calls } = harness();
  await session.beginActivation("knight", "code");
  await session.completeActivation({ password: "correct horse battery", backupEmail: " k@example.com ", claim: "" });
  assert.deepEqual(calls[1].body, { ticket: "T1", password: "correct horse battery", backup_email: "k@example.com", device_pubkey: "SPKI-KEY" });
  assert.equal(calls[1].path, "/api/v1/accounts/activate/complete");
  assert.ok(!("claim" in calls[1].body));
  const second = harness();
  await second.session.beginActivation("knight", "code");
  await second.session.completeActivation({ password: "correct horse battery", backupEmail: "k@example.com", claim: " mkc1.x.y " });
  assert.equal(second.calls[1].body.claim, "mkc1.x.y");
});

test("success lands signed in through adopt(): member, joined device, secrets stored, ticket spent", async () => {
  const { session, secrets } = harness();
  await session.beginActivation("knight", "code");
  const member = await session.completeActivation({ password: "correct horse battery", backupEmail: "k@example.com" });
  assert.equal(member.accountName, "knight");
  assert.equal(member.joined, true);
  assert.equal(session.accessToken(), "a1");
  assert.equal(secrets.get("session-refresh-token"), "r1");
  assert.equal(secrets.get("session-device-id"), "dev-1");
  assert.equal(session.activationTicketLeftMs(), 0);
});

test("a failed step 2 keeps the ticket so step 2 can be retried; success on the retry", async () => {
  const fail = { "/api/v1/accounts/activate/complete": "Core returned HTTP 400: too short" };
  const { session, calls } = harness({ fail });
  await session.beginActivation("knight", "code");
  await assert.rejects(session.completeActivation({ password: "x", backupEmail: "k@example.com" }), /too short/);
  assert.equal(session.activationTicketLeftMs(), 900_000);
  delete fail["/api/v1/accounts/activate/complete"];
  const member = await session.completeActivation({ password: "correct horse battery", backupEmail: "k@example.com" });
  assert.equal(member.accountName, "knight");
  assert.equal(calls.filter((c) => c.path.endsWith("/complete")).length, 2);
});

test("step 2 with no ticket, or after the ticket is spent or cancelled, never calls Core", async () => {
  const { session, calls } = harness();
  await assert.rejects(session.completeActivation({ password: "correct horse battery", backupEmail: "k@example.com" }), /Start over/);
  await session.beginActivation("knight", "code");
  session.cancelActivation();
  await assert.rejects(session.completeActivation({ password: "correct horse battery", backupEmail: "k@example.com" }), /Start over/);
  assert.equal(calls.filter((c) => c.path.endsWith("/complete")).length, 0);
});

test("a computer with no device key cannot complete, and says so in plain words", async () => {
  const session = createSession({
    now: () => 1_000_000,
    request: async (m, p) => (p.endsWith("/activate") ? { account_name: "knight", ticket: "T", ticket_expires_at_ms: 1_900_000 } : SESSION),
  });
  await session.beginActivation("knight", "code");
  await assert.rejects(session.completeActivation({ password: "correct horse battery", backupEmail: "k@example.com" }), /cannot hold a device key/);
});

// ---- the shell's dialog, run for real in a vm over a tiny fake DOM ----

function shell(sessionOverrides = {}, inShell = true) {
  const dialogs = [];
  const toasts = [];
  const mkEl = (id) => ({ id, value: "", textContent: "", listeners: {}, addEventListener(t, f) { this.listeners[t] = f; }, click() { return this.listeners.click(); } });
  const ctx = {
    escapeHtml: (x) => String(x),
    toast: (...a) => toasts.push(a),
    document: {
      createElement: () => {
        const els = new Map();
        const overlay = {
          className: "", dataset: {},
          set innerHTML(html) { this._html = html; for (const m of html.matchAll(/id="([^"]+)"/g)) els.set(m[1], mkEl(m[1])); },
          get innerHTML() { return this._html; },
          querySelector: (sel) => els.get(sel.slice(1)),
        };
        return overlay;
      },
    },
    dp0OpenDialog: (o) => dialogs.push(o),
    dp0CloseDialog: () => dialogs.push("closed"),
    dp0SignInDialog: () => dialogs.push("signin"),
    dp0: { session: sessionOverrides },
    window: inShell ? { __TAURI_INTERNALS__: { invoke: () => null } } : {},
  };
  vm.createContext(ctx);
  vm.runInContext(fnSrc("dp0ActivationError") + fnSrc("dp0CanActivateHere") + fnSrc("dp0ActivateDialog") + "this.dp0ActivateDialog = dp0ActivateDialog; this.dp0ActivationError = dp0ActivationError;", ctx);
  const open = (o) => { ctx.dp0ActivateDialog(o); return dialogs.filter((d) => d !== "closed" && d !== "signin").slice(-1)[0]; };
  return { ctx, dialogs, toasts, open };
}
const flush = () => new Promise((r) => setImmediate(r));
const field = (o, id, v) => { o.querySelector("#" + id).value = v; };

test("the sign-in dialog carries the entry, and it opens step 1", () => {
  const sign = fnSrc("dp0SignInDialog");
  assert.match(sign, /id="dp0-activate-go">ACTIVATE WITH A CODE</);
  assert.match(sign, /dp0ActivateDialog\(\{ step: 1 \}\)/);
});

test("step 1 form: NAME and CODE, one plain code field, no splitting, no auto-formatting", () => {
  const { open } = shell({});
  const o = open({ step: 1 });
  assert.match(o.innerHTML, /<label for="dp0-act-name">NAME<\/label>/);
  assert.match(o.innerHTML, /<label for="dp0-act-code">CODE<\/label>/);
  assert.equal((o.innerHTML.match(/<input /g) || []).length, 2);
  assert.ok(!/maxlength|pattern=|oninput|inputmode/.test(o.innerHTML), "nothing limits, splits or reformats the pasted code");
  assert.match(o.innerHTML, /type="text"/);
});

test("step 2 form: PASSWORD with the 12+ rule in words, BACKUP EMAIL, SEALED NOTE", () => {
  const { open } = shell({});
  const o = open({ step: 2, accountName: "knight" });
  assert.match(o.innerHTML, /<label for="dp0-act-pass">PASSWORD<\/label>/);
  assert.match(o.innerHTML, /At least 12 characters/);
  assert.match(o.innerHTML, /<label for="dp0-act-email">BACKUP EMAIL<\/label>/);
  assert.match(o.innerHTML, /<label for="dp0-act-claim">Sealed note \(optional\) — only if you were given one<\/label>/);
  assert.match(o.innerHTML, /type="password"/);
});

test("step 1: a 401 shows the plain words; Core's 429 throttle shows verbatim", async () => {
  let err = new Error('Core returned HTTP 401: {"error":"Name or word not accepted."}');
  const s = shell({ beginActivation: async () => { throw err; } });
  const o = s.open({ step: 1 });
  field(o, "dp0-act-name", "knight"); field(o, "dp0-act-code", "x");
  await o.querySelector("#dp0-act-next").click();
  assert.equal(o.querySelector("#dp0-act-error").textContent, "That name and code don't match. Check the code and try again.");
  err = new Error('Core returned HTTP 429: {"error":"Too many attempts. Wait 37 seconds and try again."}');
  await o.querySelector("#dp0-act-next").click();
  assert.equal(o.querySelector("#dp0-act-error").textContent, "Too many attempts. Wait 37 seconds and try again.");
  err = new Error('Core returned HTTP 429: {"error":"Activation is closed for now."}');
  await o.querySelector("#dp0-act-next").click();
  assert.equal(o.querySelector("#dp0-act-error").textContent, "Activation is closed for now.");
});

test("step 1 success opens step 2 for the named account; empty boxes are refused in words", async () => {
  const s = shell({ beginActivation: async () => ({ accountName: "knight", expiresAtMs: 5 }) });
  const o = s.open({ step: 1 });
  await o.querySelector("#dp0-act-next").click();
  assert.match(o.querySelector("#dp0-act-error").textContent, /box is empty/);
  field(o, "dp0-act-name", "knight"); field(o, "dp0-act-code", "c".repeat(43));
  await o.querySelector("#dp0-act-next").click();
  const next = s.dialogs[s.dialogs.length - 1];
  assert.match(next.innerHTML, /Finish activating knight/);
});

test("step 2: success closes the dialog and greets the member; failure keeps the form for a retry", async () => {
  let calls = 0;
  const s = shell({
    activationTicketLeftMs: () => 500_000,
    completeActivation: async (a) => { calls++; if (calls === 1) throw new Error('Core returned HTTP 400: {"error":"That word is too common."}'); return { accountName: "knight" }; },
  });
  const o = s.open({ step: 2, accountName: "knight" });
  field(o, "dp0-act-pass", "a".repeat(12)); field(o, "dp0-act-email", "k@example.com");
  await o.querySelector("#dp0-act-finish").click();
  assert.equal(o.querySelector("#dp0-act-error").textContent, "That word is too common.");
  assert.ok(!s.dialogs.includes("closed"), "the dialog stays open for the retry");
  await o.querySelector("#dp0-act-finish").click();
  assert.equal(calls, 2);
  assert.ok(s.dialogs.includes("closed"));
  assert.equal(s.toasts[0][0], "Activated");
});

test("step 2: a short password or empty email is refused before Core is asked", async () => {
  let asked = 0;
  const s = shell({ activationTicketLeftMs: () => 1, completeActivation: async () => { asked++; } });
  const o = s.open({ step: 2, accountName: "knight" });
  field(o, "dp0-act-pass", "short"); field(o, "dp0-act-email", "k@example.com");
  await o.querySelector("#dp0-act-finish").click();
  assert.match(o.querySelector("#dp0-act-error").textContent, /at least 12 characters/);
  field(o, "dp0-act-pass", "a".repeat(12)); field(o, "dp0-act-email", " ");
  await o.querySelector("#dp0-act-finish").click();
  assert.match(o.querySelector("#dp0-act-error").textContent, /backup email/);
  assert.equal(asked, 0);
});

test("step 2: an expired ticket says so in words and starts over at step 1 (locally, and when Core refuses)", async () => {
  let cancelled = 0;
  const local = shell({ activationTicketLeftMs: () => 0, cancelActivation: () => { cancelled++; }, completeActivation: async () => { throw new Error("must not be called"); } });
  let o = local.open({ step: 2, accountName: "knight" });
  field(o, "dp0-act-pass", "a".repeat(12)); field(o, "dp0-act-email", "k@example.com");
  await o.querySelector("#dp0-act-finish").click();
  const again = local.dialogs[local.dialogs.length - 1];
  assert.match(again.innerHTML, /Activate with a code/);
  assert.match(again.querySelector("#dp0-act-error").textContent, /fifteen minutes and has run out/);
  assert.equal(cancelled, 1);

  const remote = shell({ activationTicketLeftMs: () => 10, cancelActivation: () => {}, completeActivation: async () => { throw new Error('Core returned HTTP 401: {"error":"Name or word not accepted."}'); } });
  o = remote.open({ step: 2, accountName: "knight" });
  field(o, "dp0-act-pass", "a".repeat(12)); field(o, "dp0-act-email", "k@example.com");
  await o.querySelector("#dp0-act-finish").click();
  const restarted = remote.dialogs[remote.dialogs.length - 1];
  assert.match(restarted.innerHTML, /Activate with a code/);
  assert.match(restarted.querySelector("#dp0-act-error").textContent, /Start over with your name and code/);
});

test("purple tokens only: the new hint rule introduces no hex colour, and the dialog adds no inline style", () => {
  const rule = css.split("\n").find((l) => l.includes(".bp-field-hint"));
  assert.ok(rule && !/#[0-9a-fA-F]{3,8}\b/.test(rule));
  const dialog = fnSrc("dp0ActivateDialog");
  assert.ok(!/style=|#[0-9a-fA-F]{6}\b/.test(dialog));
});

test("outside the Tauri shell the dialog refuses in words and never asks Core (the code is not spent)", async () => {
  let asked = 0;
  const s = shell({ beginActivation: async () => { asked++; return { accountName: "knight", expiresAtMs: 5 }; } }, false);
  const o = s.open({ step: 1 });
  assert.match(o.querySelector("#dp0-act-error").textContent, /only works in the Macksie desktop app/);
  field(o, "dp0-act-name", "knight"); field(o, "dp0-act-code", "c".repeat(43));
  await o.querySelector("#dp0-act-next").click();
  assert.equal(asked, 0);
});

test("the sealed-note label carries the Android activation wording", () => {
  const { open } = shell({});
  assert.match(open({ step: 2, accountName: "k" }).innerHTML, /Sealed note \(optional\) — only if you were given one/i);
});
