"use strict";
// Desktop round 14 — Tab- and mouse-driven focus mark the focused control bp-focused at the moment of focus
// (same marker the pad/arrow path sets), without changing the round-11/13 quiet-pass behaviour.
// Rig: ~/claude-desktop14-rig/shots (before-*/after-*.png), real Tab + real mouse via BiDi input.performActions.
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
let world;
function el() {
  const set = new Set();
  return { set, classList: { add: (c) => set.add(c), remove: (c) => set.delete(c) }, scrollIntoView() {}, focus() { world.active = this; } };
}
// engineHits: whether engine.focus(id) finds the item (true) or the registered set is stale (false)
function setup({ active, listed = [], engineHits = true, flags = {} } = {}) {
  const body = {};
  world = { active, body, live: new Set(listed.map((e) => e.el)), engineCalls: [] };
  const c = {
    document: { get activeElement() { return world.active; }, body, documentElement: {}, contains: (e) => world.live.has(e) },
    dp0: { focusedEl: null, quiet: false, osk: null, dialog: null, tabbing: false, pointing: false, ...flags,
      engine: { focus(id) { world.engineCalls.push(id); if (!engineHits) return null; const it = listed.find((e) => e.id === id); if (!it) return null; c.dp0ApplyFocus({ el: it.el }); return it; } } },
    dp0Collect: () => listed.map((e) => ({ id: e.id, el: e.el })),
  };
  vm.createContext(c);
  vm.runInContext(grab("dp0KeepsFocus") + grab("dp0ApplyFocus") + grab("dp0InputFocus"), c);
  return c;
}

test("round 14: Tab-driven focus on a listed control marks it at once and syncs the engine", () => {
  const a = el();
  const c = setup({ active: a, listed: [{ id: "bp:A", el: a }], flags: { tabbing: true } });
  c.dp0InputFocus(a);
  assert.ok(a.set.has("bp-focused"));
  assert.equal(c.dp0.focusedEl, a);
  assert.deepEqual(world.engineCalls, ["bp:A"]);
});

test("round 14: the new Tab stop takes the marker from the old one (single marker)", () => {
  const a = el(), b = el();
  const c = setup({ active: a, listed: [{ id: "bp:A", el: a }, { id: "bp:B", el: b }], flags: { tabbing: true } });
  c.dp0InputFocus(a);
  world.active = b;
  c.dp0InputFocus(b);
  assert.ok(!a.set.has("bp-focused"));
  assert.ok(b.set.has("bp-focused"));
  assert.equal(c.dp0.focusedEl, b);
});

test("round 14: a mouse press focus marks the control the same way", () => {
  const a = el();
  const c = setup({ active: a, listed: [{ id: "bp:A", el: a }], flags: { pointing: true } });
  c.dp0InputFocus(a);
  assert.ok(a.set.has("bp-focused"));
  assert.equal(c.dp0.focusedEl, a);
});

test("round 14: script / timer focus (no Tab, no press) is left alone", () => {
  const a = el();
  const c = setup({ active: a, listed: [{ id: "bp:A", el: a }] });
  c.dp0InputFocus(a);
  assert.ok(!a.set.has("bp-focused"));
  assert.deepEqual(world.engineCalls, []);
});

test("round 14: a stale engine registration falls back to marking the element directly", () => {
  const a = el();
  const c = setup({ active: a, listed: [{ id: "bp:A", el: a }], engineHits: false, flags: { tabbing: true } });
  c.dp0InputFocus(a);
  assert.ok(a.set.has("bp-focused"));
  assert.equal(c.dp0.focusedEl, a);
});

test("round 14: Tab onto something the engine does not list clears the marker it left behind", () => {
  const a = el(), x = el();
  const c = setup({ active: a, listed: [{ id: "bp:A", el: a }], flags: { tabbing: true } });
  c.dp0InputFocus(a);
  world.active = x;
  c.dp0InputFocus(x);
  assert.ok(!a.set.has("bp-focused"));
  assert.ok(!x.set.has("bp-focused"));
  assert.equal(c.dp0.focusedEl, null);
});

test("round 14: no marking during a quiet pass, an open keyboard, or for body focus", () => {
  const a = el();
  for (const flags of [{ quiet: true }, { osk: {} }]) {
    const c = setup({ active: a, listed: [{ id: "bp:A", el: a }], flags: { tabbing: true, ...flags } });
    c.dp0InputFocus(a);
    assert.ok(!a.set.has("bp-focused"));
  }
  const c = setup({ active: null, listed: [{ id: "bp:A", el: a }], flags: { tabbing: true } });
  c.dp0InputFocus(c.document.body);
  assert.ok(!a.set.has("bp-focused"));
});

test("round 14: quiet-pass behaviour is unchanged — a Tab-marked control that still holds focus keeps its marker", () => {
  const a = el();
  const c = setup({ active: a, listed: [{ id: "bp:A", el: a }], flags: { tabbing: true } });
  c.dp0InputFocus(a);
  c.dp0.tabbing = false; c.dp0.quiet = true;
  c.dp0ApplyFocus(null);
  assert.ok(a.set.has("bp-focused"));
  assert.equal(c.dp0.focusedEl, a);
});

test("round 14: quiet pass with body focus still removes a Tab-set marker (round 11/12 bound)", () => {
  const a = el();
  const c = setup({ active: a, listed: [{ id: "bp:A", el: a }], flags: { tabbing: true } });
  c.dp0InputFocus(a);
  world.active = null;
  c.dp0.tabbing = false; c.dp0.quiet = true;
  c.dp0ApplyFocus(null);
  assert.ok(!a.set.has("bp-focused"));
  assert.equal(c.dp0.focusedEl, null);
});

test("round 14: wiring — Tab keydown/keyup, mousedown/mouseup and a capture focusin drive the flags", () => {
  const i = app.indexOf("function dp0Init()");
  const src = app.slice(i, app.indexOf("\n}\n", i));
  assert.match(src, /event\.key === "Tab"\) dp0\.tabbing = true/);
  assert.match(src, /"keyup", \(event\) => \{ if \(event\.key === "Tab"\) dp0\.tabbing = false; \}, true/);
  assert.match(src, /"mousedown", \(\) => \{ dp0\.tabbing = false; dp0\.pointing = true; \}, true/);
  assert.match(src, /"mouseup"[\s\S]{0,400}dp0\.pointing = false;[\s\S]{0,300}dp0ApplyFocus\(null\)/);
  assert.match(src, /"focusin", \(event\) => dp0InputFocus\(event\.target\), true/);
});

test("round 14: the mouseup clear spares dialogs and the on-screen keyboard", () => {
  const i = app.indexOf('"mouseup"');
  const seg = app.slice(i, app.indexOf("}, true);", i));
  assert.match(seg, /!dp0\.dialog && !dp0\.osk/);
  assert.match(seg, /document\.activeElement !== dp0\.focusedEl/);
});

test("round 14: the round-13 guard still leads dp0ApplyFocus", () => {
  const src = grab("dp0ApplyFocus");
  assert.ok(src.indexOf("dp0KeepsFocus(dp0.focusedEl)") < src.indexOf('classList.remove("bp-focused")'));
});
