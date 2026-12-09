"use strict";
// Invite (space 6): the founders' read-only Scroll waiting list.
// Contract: core/src/routes/joining.rs (scroll_waiting), GET /api/v1/joining/waiting.
const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const vm = require("node:vm");
const Faces = require("../dist/faces.js");
const app = fs.readFileSync(path.join(__dirname, "..", "dist", "app.js"), "utf8");

const fnSrc = (name) => {
  const a = app.indexOf(`function ${name}(`);
  assert.ok(a > 0, name);
  return app.slice(a, app.indexOf("\n}\n", a) + 3);
};
const asyncFnSrc = (name) => {
  const a = app.indexOf(`async function ${name}(`);
  assert.ok(a > 0, name);
  return app.slice(a, app.indexOf("\n}\n", a) + 3);
};

const FOUNDER = { account_name: "maxwell", invites_used: 3, invites_left: null };
const MEMBER = { account_name: "ann", invites_used: 1, invites_left: 2 };
const WAITING = { waiting: [
  { name: "Ada", place: "Crestview", created_at: "2026-12-08T10:00:00Z" },
  { name: "<b>Eve</b>", place: "", created_at: "2026-12-07T09:30:00Z" },
] };

function harness({ me = FOUNDER, waiting = WAITING, waitingError = null, issueFails = false } = {}) {
  const calls = [];
  const page = { html: "" };
  const faces = {
    inviteStanding: async () => { calls.push("standing"); return Faces.inviteStandingView(me); },
    inviteWaiting: async () => { calls.push("waiting"); if (waitingError) throw new Error(waitingError); return Faces.waitingView(waiting); },
    inviteIssue: async (n) => { calls.push("issue:" + n); if (issueFails) throw new Error("Core returned HTTP 500: nope"); return Faces.inviteIssueView({ inviter: "maxwell", invitee: n, code: "CODE-1" }); },
  };
  const src = [
    fnSrc("escapeHtml"), fnSrc("playCleanError"), fnSrc("bbLoading"),
    fnSrc("inviteWaitingHtml"), fnSrc("renderInviteFace"), asyncFnSrc("loadInviteFace"), fnSrc("bindInviteFace"),
    `let inviteState = { standing: null, issued: null, waiting: null, waitingFailed: "", waitingHidden: false, loading: false, failed: false, error: null, note: "", noteTone: "", draftInvitee: "" };`,
    `globalThis.__s = () => inviteState;`,
  ].join("\n");
  const els = {};
  const ctx = {
    FacesLib: Faces, dp0Faces: () => faces,
    bbHead: (t, s, i, st) => `<h1>${t}</h1>${st.error ? `<div class="err">${st.error}</div>` : ""}`,
    bbRepaint: (_r, renderFn) => { page.html = renderFn(); },
    document: { getElementById: (id) => els[id] || null },
  };
  ctx.globalThis = ctx;
  vm.createContext(ctx);
  vm.runInContext(src, ctx);
  return { ctx, page, calls, els, state: () => vm.runInContext("__s()", ctx) };
}

test("waitingView shapes rows; null and {} give []", () => {
  assert.deepEqual(Faces.waitingView(WAITING), [
    { name: "Ada", place: "Crestview", createdAtUnix: Date.parse("2026-12-08T10:00:00Z") / 1000 },
    { name: "<b>Eve</b>", place: "", createdAtUnix: Date.parse("2026-12-07T09:30:00Z") / 1000 },
  ]);
  assert.deepEqual(Faces.waitingView(null), []);
  assert.deepEqual(Faces.waitingView({}), []);
});

test("the faces layer calls GET /api/v1/joining/waiting with no body", async () => {
  const seen = [];
  const faces = Faces.createFaces({ authedRequest: async (m, p, b) => { seen.push([m, p, b]); return WAITING; } });
  const rows = await faces.inviteWaiting();
  assert.deepEqual(seen, [["GET", "/api/v1/joining/waiting", null]]);
  assert.equal(rows.length, 2);
});

test("a founder sees each name, place and date, and the nothing-here-sends-one line", async () => {
  const h = harness();
  await h.ctx.loadInviteFace();
  assert.deepEqual(h.calls, ["standing", "waiting"]);
  assert.match(h.page.html, /Ada/);
  assert.match(h.page.html, /Crestview/);
  assert.match(h.page.html, /2026-12-08 10:00/);
  assert.match(h.page.html, /nothing here sends one/);
  assert.match(h.page.html, /five minutes/);
  assert.doesNotMatch(h.page.html, /<button[^>]*waiting/i);
  assert.equal((h.page.html.match(/<button/g) || []).length, 1); // only "Give the invite"
});

test("HTML in a name is escaped", async () => {
  const h = harness();
  await h.ctx.loadInviteFace();
  assert.doesNotMatch(h.page.html, /<b>Eve/);
  assert.match(h.page.html, /&lt;b&gt;Eve/);
});

test("a non-founder never calls the road", async () => {
  const h = harness({ me: MEMBER });
  await h.ctx.loadInviteFace();
  assert.deepEqual(h.calls, ["standing"]);
  assert.doesNotMatch(h.page.html, /Waiting on the Scroll/);
});

test("a 403 hides the section with no error banner", async () => {
  const h = harness({ waitingError: "The Scroll's waiting list is the founders' to read." });
  await h.ctx.loadInviteFace();
  assert.doesNotMatch(h.page.html, /Waiting on the Scroll/);
  assert.doesNotMatch(h.page.html, /class="err"/);
  assert.match(h.page.html, /invite-give/);
});

test("an empty list says so in words", async () => {
  const h = harness({ waiting: { waiting: [] } });
  await h.ctx.loadInviteFace();
  assert.match(h.page.html, /Waiting on the Scroll/);
  assert.match(h.page.html, /No one is waiting that this computer can see\./);
});

test("a failed call speaks in words and the invite box stays usable", async () => {
  const h = harness({ waitingError: "Core returned HTTP 500: the store is down" });
  await h.ctx.loadInviteFace();
  assert.match(h.page.html, /could not be read just now/);
  assert.match(h.page.html, /id="invite-name"/);
  assert.match(h.page.html, /id="invite-give"/);
});

test("regression: the invite-give flow still issues an invite", async () => {
  const h = harness();
  await h.ctx.loadInviteFace();
  const listeners = {};
  h.els["invite-name"] = { value: "Zed", addEventListener: () => {} };
  h.els["invite-give"] = { addEventListener: (_e, fn) => { listeners.give = fn; } };
  h.ctx.FacesLib = Object.assign({}, Faces, { loadGate: () => false });
  h.ctx.bindInviteFace();
  await listeners.give();
  assert.ok(h.calls.includes("issue:Zed"));
  assert.match(h.page.html, /An invite for Zed/);
  assert.match(h.page.html, /CODE-1/);
});
