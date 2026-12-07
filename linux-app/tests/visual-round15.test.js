"use strict";
// Desktop round 15 — focus across the frame boundary. When focus enters the framed room the shell control that held
// bp-focused is cleared at once (before: it stayed, and even the real 10s timer pass left it). The keyboard ring
// (data-kbd-focus) is still set only for a Tab entry. Rig: ~/claude-desktop15-rig (drive2.js), real Tab/mouse/timer.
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
const handler = (() => {
  const i = app.indexOf('window.addEventListener("blur"');
  assert.ok(i >= 0, "blur handler exists");
  return app.slice(i, app.indexOf('window.addEventListener("focus"', i));
})();

test("round 15: blur handler clears the shell marker when the frame becomes active", () => {
  const frameBranch = handler.slice(handler.indexOf('contains("ward-frame")'));
  assert.match(frameBranch, /dp0ApplyFocus\(null\)/);
  assert.ok(frameBranch.indexOf("dp0ApplyFocus(null)") < frameBranch.indexOf("data-kbd-focus"), "marker cleared before the ring decision");
});

test("round 15: Tab entry still sets the ring, mouse entry still does not", () => {
  assert.match(handler, /Date\.now\(\) - tabbedAt < 500\) frame\.setAttribute\("data-kbd-focus", "true"\)/);
  assert.doesNotMatch(handler, /removeAttribute/);
});

function run(tabbedRecently) {
  const set = new Set();
  const link = { classList: { add: (c) => set.add(c), remove: (c) => set.delete(c) } };
  const attrs = {};
  const frame = { classList: { contains: (c) => c === "ward-frame" }, setAttribute: (k, v) => { attrs[k] = v; } };
  const c = { document: { activeElement: frame }, dp0: { focusedEl: link, quiet: false }, Date: { now: () => (tabbedRecently ? 1000 : 9000) }, tabbedAt: 900, attrs };
  c.dp0KeepsFocus = () => false;
  vm.createContext(c);
  set.add("bp-focused");
  vm.runInContext(grab("dp0ApplyFocus"), c);
  const body = handler.slice(handler.indexOf("const frame"), handler.indexOf("}, 0);"));
  vm.runInContext(body, c);
  return { set, attrs, c };
}

test("round 15: Tab into the room clears bp-focused and lights the ring", () => {
  const r = run(true);
  assert.equal(r.set.has("bp-focused"), false);
  assert.equal(r.c.dp0.focusedEl, null);
  assert.equal(r.attrs["data-kbd-focus"], "true");
});

test("round 15: a mouse click into the room clears bp-focused and leaves the ring off", () => {
  const r = run(false);
  assert.equal(r.set.has("bp-focused"), false);
  assert.equal(r.attrs["data-kbd-focus"], undefined);
});
