"use strict";
// Desktop round 16 — the two frame-boundary marker gaps carried from rounds 14-15.
// (1) Shift+Tab out of the framed room: the shell control focus lands on is marked bp-focused at once
//     (key events inside the frame never reach the shell, so the marker rides the room's hand-back).
// (2) A mouse click inside a same-origin room ends the Tab ring (data-kbd-focus).
// Rig: ~/claude-desktop16-rig (drive2.js), real Tab / Shift+Tab / mouse / 10s timer.
const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const vm = require("node:vm");
const app = fs.readFileSync(path.join(__dirname, "..", "dist", "app.js"), "utf8");
function grab(name) {
  const start = app.indexOf(`function ${name}(`);
  assert.ok(start >= 0, `${name} exists`);
  return app.slice(start, app.indexOf("\n}\n", start) + 3);
}
const ringBlock = app.slice(app.indexOf("let tabbedAt = 0;"), app.indexOf("function wardManifest("));

test("round 16: entering the room raises the hand-back flag after clearing the marker", () => {
  const i = ringBlock.indexOf("dp0ApplyFocus(null)");
  assert.ok(i >= 0);
  assert.ok(ringBlock.indexOf("dp0.fromFrame = true") > i);
  assert.ok(ringBlock.indexOf("dp0.fromFrame = true") < ringBlock.indexOf('setAttribute("data-kbd-focus"'));
});

test("round 16: round-14 and quiet-pass guards still gate dp0InputFocus", () => {
  const f = grab("dp0InputFocus");
  assert.match(f, /dp0\.quiet \|\| dp0\.osk/);
  assert.match(f, /dp0\.tabbing \|\| dp0\.pointing \|\| handBack/);
});

function run(flags, el) {
  const set = new Set();
  const mk = (cls) => ({ classList: { contains: (c) => c === cls, add: (c) => set.add(c), remove: (c) => set.delete(c) }, focus() {}, scrollIntoView() {} });
  const link = mk("side-ward");
  const frame = mk("ward-frame");
  const target = el === "frame" ? frame : el === "body" ? { tagName: "BODY", classList: { contains: () => false } } : link;
  const calls = [];
  const c = {
    document: { body: { tagName: "BODY" }, contains: () => true, activeElement: target },
    dp0: Object.assign({ engine: { focus: () => false }, quiet: false, osk: false, dialog: null, focusedEl: null }, flags),
    dp0Collect: () => [{ id: "x", el: link }],
    calls,
  };
  c.document.body = target.tagName === "BODY" ? target : c.document.body;
  c.dp0KeepsFocus = () => false;
  vm.createContext(c);
  vm.runInContext(grab("dp0ApplyFocus") + grab("dp0InputFocus"), c);
  vm.runInContext("dp0InputFocus(" + (el === "frame" ? "FRAME" : "TARGET") + ")", Object.assign(c, { TARGET: target, FRAME: frame }));
  return { set, c };
}

test("round 16: shell control focused right after leaving the room is marked, flag is consumed", () => {
  const r = run({ fromFrame: true }, "link");
  assert.equal(r.set.has("bp-focused"), true);
  assert.equal(r.c.dp0.fromFrame, false);
});

test("round 16: with no hand-back, tabbing or pointing, focus is left alone (script/timer paths unchanged)", () => {
  const r = run({ fromFrame: false }, "link");
  assert.equal(r.set.has("bp-focused"), false);
});

test("round 16: the hand-back flag is not spent by focus landing on the frame itself", () => {
  const r = run({ fromFrame: true }, "frame");
  assert.equal(r.c.dp0.fromFrame, true);
});

test("round 16: a quiet pass still blocks marking even on a hand-back", () => {
  const r = run({ fromFrame: true, quiet: true }, "link");
  assert.equal(r.set.has("bp-focused"), false);
});

test("round 16: window focus drops a stale hand-back flag in the next turn", () => {
  const h = ringBlock.slice(ringBlock.indexOf('window.addEventListener("focus"'));
  assert.match(h, /setTimeout\(\(\) => \{ dp0\.fromFrame = false; \}, 0\)/);
});

test("round 16: a same-origin room's mousedown clears the ring; cross-origin is guarded", () => {
  const h = ringBlock.slice(ringBlock.indexOf('document.addEventListener("load"'));
  assert.match(h, /contains\("ward-frame"\)/);
  assert.match(h, /contentDocument\.addEventListener\("mousedown", \(\) => frame\.removeAttribute\("data-kbd-focus"\), true\)/);
  assert.match(h, /try \{[\s\S]*\} catch/);
});

test("round 16: the Tab ring is still set only for Tab entry (round 15 logic intact)", () => {
  assert.match(ringBlock, /Date\.now\(\) - tabbedAt < 500\) frame\.setAttribute\("data-kbd-focus", "true"\)/);
});
