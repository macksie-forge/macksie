"use strict";
// Desktop round 18 — the ward-launcher drawer is a focus trap: arrows / pad drive its items after a click-open.
// Cause (rig, Firefox, 640px): the engine's controls were registered while the drawer was hidden, so after a
// click-open its current stayed on the Modules dock key and arrows walked the room behind the scrim.
// Rig: ~/claude-desktop18-rig (drive18a.js reproduction, drive18b.js full scenario).
const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const vm = require("node:vm");
const { createFocusEngine } = require("../dist/focus-engine.js");
const app = fs.readFileSync(path.join(__dirname, "..", "dist", "app.js"), "utf8");

const fnSrc = (name) => {
  const a = app.indexOf(`function ${name}(`);
  assert.ok(a > 0, name);
  const b = app.indexOf("\n}\n", a) + 3;
  return app.slice(a, b);
};

test("round 18: setWardDrawer hands the open/closed state to the focus trap", () => {
  assert.match(fnSrc("setWardDrawer"), /dp0DrawerTrap\(open\);/);
  assert.match(app, /drawerTrapped: false,/);
});

// A harness: three drawer items and two room controls in a real engine, with the real dp0DrawerTrap.
function rig() {
  const rects = {
    "bp:dock": { x: 0, y: 700, w: 100, h: 40 },
    "bp:page": { x: 300, y: 100, w: 100, h: 40 },
    "bp:talk": { x: 0, y: 100, w: 100, h: 40 },
    "bp:play": { x: 0, y: 200, w: 100, h: 40 },
    "bp:ivy": { x: 0, y: 300, w: 100, h: 40 },
  };
  const inDrawer = new Set(["bp:talk", "bp:play", "bp:ivy"]);
  const dp0 = { engine: null, dialog: null, osk: null, drawerTrapped: false };
  const drawer = { contains: (el) => inDrawer.has(el.id) };
  const state = { hidden: true, hides: 0 };
  const ctx = {
    dp0, currentPage: () => "home",
    dp0Collect: () => Object.keys(rects).filter((id) => !state.hidden || !inDrawer.has(id))
      .map((id) => ({ id, el: { id }, rect: rects[id] })),
    document: { getElementById: () => drawer },
  };
  vm.createContext(ctx);
  ctx.setWardDrawer = (open) => { state.hidden = !open; if (!open) state.hides += 1; vm.runInContext(`dp0DrawerTrap(${open})`, ctx); };
  vm.runInContext(fnSrc("dp0DrawerTrap"), ctx);
  dp0.engine = createFocusEngine({});
  dp0.engine.setRoom("home", ctx.dp0Collect(), true);
  dp0.engine.focus("bp:dock"); // the click on the Modules key left the engine here
  return { ctx, dp0, state, open: () => ctx.setWardDrawer(true), close: () => ctx.setWardDrawer(false) };
}

test("round 18: after a click-open the engine is on a drawer item and arrows stay inside the drawer", () => {
  const r = rig();
  r.open();
  assert.equal(r.dp0.engine.trapDepth(), 1);
  assert.equal(r.dp0.engine.current().id, "bp:talk");
  r.dp0.engine.move("down");
  assert.equal(r.dp0.engine.current().id, "bp:play");
  r.dp0.engine.move("right"); // the room control to the right is behind the scrim: not reachable
  assert.equal(r.dp0.engine.current().id, "bp:play");
  r.dp0.engine.move("down");
  r.dp0.engine.move("up");
  assert.equal(r.dp0.engine.current().id, "bp:play");
});

test("round 18: closing (Escape / CLOSE / route) pops the trap and returns the engine to where it was", () => {
  const r = rig();
  r.open();
  r.dp0.engine.move("down");
  r.close();
  assert.equal(r.dp0.engine.trapDepth(), 0);
  assert.equal(r.dp0.drawerTrapped, false);
  assert.equal(r.dp0.engine.current().id, "bp:dock");
});

test("round 18: pad B pops the trap, which hides the drawer exactly once", () => {
  const r = rig();
  r.open();
  const before = r.state.hides;
  assert.equal(r.dp0.engine.back(), "trap");
  assert.equal(r.dp0.engine.trapDepth(), 0);
  assert.equal(r.state.hides - before, 1);
  assert.equal(r.state.hidden, true);
});

test("round 18: opening twice does not stack traps; a dialog in flight is left alone; no engine is a no-op", () => {
  const r = rig();
  r.open(); r.open();
  assert.equal(r.dp0.engine.trapDepth(), 1);
  const d = rig(); d.dp0.dialog = {}; d.open();
  assert.equal(d.dp0.engine.trapDepth(), 0);
  const n = rig(); n.dp0.engine = null;
  assert.doesNotThrow(() => { n.open(); n.close(); });
});

test("round 18: routine passes still skip dp0AfterRender while the drawer is open (round 9-11 restore untouched)", () => {
  assert.match(app, /if \(!\(routine && wardDrawerOpen\(\)\)\) dp0AfterRender\(route, \{ quiet: quietFocus \}\);/);
  assert.match(app, /if \(!routine\) setWardDrawer\(false\);/);
  assert.match(app, /if \(event\.key === "Escape" && wardDrawerOpen\(\)\) \{\s*setWardDrawer\(false\);/);
});
