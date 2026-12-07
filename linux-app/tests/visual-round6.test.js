"use strict";
// Desktop round 6 — the merged shell, rendered at phone width and around framed rooms.
// These pin the deliberate shell decisions; the renders live in ~/claude-desktop6-rig/shots.
const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const dist = path.join(__dirname, "..", "dist");
const pass = fs.readFileSync(path.join(dist, "shell-pass.css"), "utf8");
const round6 = pass.slice(pass.indexOf("Round 6 — the merged shell"));

test("round 6: a framed room fills the page — one scrollbar, the room's own", () => {
  assert.match(round6, /\.page:has\(> \.ward-frame\)\s*\{[^}]*overflow: hidden/);
  assert.match(round6, /\.page:has\(> \.ward-frame\) > \.ward-frame\s*\{[^}]*flex: 1 1 0[^}]*height: auto/);
  assert.match(round6, /\.ward-frame:focus-visible\s*\{[^}]*outline: 2px solid var\(--gold\)/);
});

test("round 6: the framed head keeps the title and drops what the Crown already says", () => {
  assert.match(round6, /module-head \.hint,[^{]*module-head \.page-sub\s*\{ display: none/);
  assert.match(round6, /> \.banner\.ok \{ display: none/);
  assert.doesNotMatch(round6, /\.banner\.bad[^{]*\{ display: none/, "a Core-unreachable banner is never hidden");
});

test("round 6: the shell still frames the rooms (the wiring this CSS depends on)", () => {
  const app = fs.readFileSync(path.join(dist, "app.js"), "utf8");
  assert.match(app, /<header class="module-head">[\s\S]*<iframe class="ward-frame"/);
});

test("round 6: at 420px and below the Crown holds who/what/bell on one row", () => {
  assert.match(round6, /@media \(max-width: 420px\)\s*\{[\s\S]*?\.systembar \.core-pill\s*\{[^}]*font-size: 10px/);
  assert.match(round6, /@media \(max-width: 420px\)[\s\S]*?\.sys-btn-word\s*\{ letter-spacing: 0\.6px/);
});

test("round 6: the window is never narrower than the phone-width the shell was rendered at", () => {
  const conf = JSON.parse(fs.readFileSync(path.join(__dirname, "..", "tauri.conf.json"), "utf8"));
  assert.ok(conf.app.windows[0].minWidth >= 390, "minWidth 390 is the narrowest real window");
});

test("round 6: a waiting join code is the whole dialog at phone width, and the way out stays", () => {
  assert.match(round6, /@media \(max-width: 560px\)\s*\{[\s\S]*?\.bp-dialog:has\(#dp0-join-panel:not\(:empty\)\) #dp0-login-pass/);
  const app = fs.readFileSync(path.join(dist, "app.js"), "utf8");
  assert.match(app, /data-drawer-close|dp0-join-stop/, "STOP WAITING exists");
  assert.match(app, /id="dp0-join-stop"/);
  assert.doesNotMatch(round6, /dp0-join-stop[^{]*\{ display: none/);
});

test("round 6: the launcher scrim is purple ink and its tiles centre wrapped names", () => {
  assert.match(round6, /\.drawer-scrim \{ background: rgba\(38, 22, 64, 0\.58\)/);
  assert.match(round6, /\.drawer-rail \.rail-ward \{ text-align: center/);
});

test("round 6: the file button wears the shell's button; no teal and no brass in the round 6 CSS", () => {
  assert.match(round6, /input\[type="file"\]::file-selector-button/);
  assert.doesNotMatch(round6, /9A7B24|teal|#0[0-9a-f]{2}[89a-f][0-9a-f]{2}\b/i);
});
