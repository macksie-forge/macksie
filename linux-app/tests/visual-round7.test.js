"use strict";
// Desktop round 7 — Vault framing verdict, toasts under dialogs, the framed room's keyboard ring.
// Renders live in ~/claude-desktop7-rig/shots.
const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const dist = path.join(__dirname, "..", "dist");
const pass = fs.readFileSync(path.join(dist, "shell-pass.css"), "utf8");
const round7 = pass.slice(pass.indexOf("Round 7 — toasts and dialogs"));
const app = fs.readFileSync(path.join(dist, "app.js"), "utf8");
const faces = require(path.join(dist, "faces.js"));

test("round 7: Vault stays the shell's own face (the React room is sharing-only, not the fuller surface)", () => {
  assert.ok(!faces.INTEGRATED_WARDS.includes("vault"));
  assert.equal(faces.integratedWardSlug("ward/vault"), null);
  assert.match(app, /route === "ward\/vault"\) pageChanged = setPageHtml\(el, routine, renderVault\(\)/);
  assert.match(app, /id="vault-upload"/, "the shell face is where uploading lives");
});

test("round 7: a toast sits under a standing dialog, modal or keyboard below 1200px", () => {
  assert.match(round7, /@media \(max-width: 1199px\)\s*\{\s*body:has\(\.bp-dialog-overlay, \.modal-backdrop, \.osk-overlay\) \.toast-root \{ z-index: 40; \}/);
  const bp = fs.readFileSync(path.join(dist, "bigpicture.css"), "utf8");
  assert.match(bp, /\.bp-dialog-overlay \{[^}]*z-index: 80/);
  assert.match(bp, /\.osk-overlay \{[^}]*z-index: 90/);
});

test("round 7: wide toasts (1200px+) are untouched", () => {
  assert.doesNotMatch(round7, /min-width/);
  assert.match(pass, /\.toast-root \{ bottom: var\(--s5\); right: var\(--s5\)/);
});

test("round 7: the framed room's ring is drawn inside the frame, lit by a Tab that lands on it", () => {
  assert.match(pass, /\.ward-frame\[data-kbd-focus="true"\], \.ward-frame:focus-visible \{ outline: 3px solid var\(--gold\); outline-offset: -3px; \}/);
  assert.match(app, /event\.key === "Tab"\) tabbedAt = Date\.now\(\)/);
  assert.match(app, /setAttribute\("data-kbd-focus", "true"\)/);
  assert.match(app, /removeAttribute\("data-kbd-focus"\)/);
});

test("round 7: the purple law holds in the round-7 CSS", () => {
  assert.doesNotMatch(round7, /teal|#0[0-9a-f]{2}[89a-f][0-9a-f]{2}|#9A7B24/i);
});
