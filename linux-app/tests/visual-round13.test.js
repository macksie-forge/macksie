"use strict";
// Desktop round 13 — a quiet (routine) pass leaves the bp-focused marker on a shell control that still holds DOM focus.
// Body-focus behaviour is unchanged (round 12 bound it). Rig: ~/claude-desktop13-rig/shots (before-*/after-*.png).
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
function el(on) {
  const set = new Set(on ? ["bp-focused"] : []);
  return { set, classList: { add: (c) => set.add(c), remove: (c) => set.delete(c) }, scrollIntoView() {}, focus() { world.active = this; } };
}
let world;
function setup(active, connected) {
  const body = {};
  world = { active, body, live: new Set(connected) };
  const c = {
    document: { get activeElement() { return world.active; }, body, documentElement: {}, contains: (e) => world.live.has(e) },
    dp0: { focusedEl: null, quiet: false },
  };
  vm.createContext(c);
  vm.runInContext(grab("dp0KeepsFocus") + grab("dp0ApplyFocus"), c);
  return c;
}

test("round 13: quiet pass keeps the marker on a connected shell control that holds DOM focus", () => {
  const a = el(true);
  const c = setup(a, [a]);
  c.dp0.focusedEl = a; c.dp0.quiet = true;
  c.dp0ApplyFocus({ el: el() });
  assert.ok(a.set.has("bp-focused"));
  assert.equal(c.dp0.focusedEl, a);
});

test("round 13: quiet pass with body focus still removes the marker (round 12 bound)", () => {
  const a = el(true);
  const c = setup(null, [a]);
  c.dp0.focusedEl = a; c.dp0.quiet = true;
  c.dp0ApplyFocus({ el: el() });
  assert.ok(!a.set.has("bp-focused"));
  assert.equal(c.dp0.focusedEl, null);
});

test("round 13: quiet pass removes the marker when DOM focus is on another element", () => {
  const a = el(true), b = el();
  const c = setup(b, [a, b]);
  c.dp0.focusedEl = a; c.dp0.quiet = true;
  c.dp0ApplyFocus(null);
  assert.ok(!a.set.has("bp-focused"));
  assert.equal(c.dp0.focusedEl, null);
});

test("round 13: quiet pass drops a detached focused element", () => {
  const a = el(true);
  const c = setup(a, []);
  c.dp0.focusedEl = a; c.dp0.quiet = true;
  c.dp0ApplyFocus(null);
  assert.ok(!a.set.has("bp-focused"));
  assert.equal(c.dp0.focusedEl, null);
});

test("round 13: a deliberate (non-quiet) move still clears the old marker and marks the new one", () => {
  const a = el(true), b = el();
  const c = setup(a, [a, b]);
  c.dp0.focusedEl = a;
  c.dp0ApplyFocus({ el: b });
  assert.ok(!a.set.has("bp-focused"));
  assert.ok(b.set.has("bp-focused"));
  assert.equal(c.dp0.focusedEl, b);
  assert.equal(world.active, b);
});

test("round 13: the guard sits before the removal in dp0ApplyFocus", () => {
  const src = grab("dp0ApplyFocus");
  assert.ok(src.indexOf("dp0KeepsFocus") >= 0 && src.indexOf("dp0KeepsFocus") < src.indexOf('remove("bp-focused")'));
});
