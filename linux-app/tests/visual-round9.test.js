"use strict";
// Desktop round 9 — a routine re-render keeps the launcher drawer and the page state.
// Renders live in ~/claude-desktop9-rig/shots (r9-drawer-*.png, r9-room-*.png, r9-persist-*.png).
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

test("round 9: only refreshAll's periodic pass is routine; hashchange and actions still walk in fresh", () => {
  assert.equal((app.match(/render\(\{ routine: true \}\)/g) || []).length, 1);
  assert.match(app, /!typingInPage && !document\.hidden\) render\(\{ routine: true \}\)/);
  assert.match(app, /addEventListener\("hashchange", \(\) => \{[^}]*\n  render\(\);/);
});

test("round 9: the drawer is closed only on a non-routine render", () => {
  assert.match(app, /if \(!routine\) setWardDrawer\(false\)/);
  assert.doesNotMatch(app, /^\s*setWardDrawer\(false\); \/\/ walking/m);
});

test("round 9: a routine render keeps scroll and skips the ward-enter replay; a walk resets both", () => {
  assert.match(app, /if \(routine\) restorePageState\(el, kept\);\n\s*else \{ el\.scrollTop = 0; playWardEnter\(el\); \}/);
});

test("round 9: a routine render does not pull focus out of an open drawer", () => {
  assert.match(app, /if \(!\(routine && wardDrawerOpen\(\)\)\) dp0AfterRender\(route(?:, \{ quiet: quietFocus \})?\)/);
});

// minimal fake page for snapshot/restore
const mk = (o) => Object.assign({ scrollTop: 0 }, o);
function page(kids, top = 0) {
  return { scrollTop: top, kids, querySelectorAll(sel) {
    if (sel === "*") return kids;
    if (sel === "details") return kids.filter((k) => k.tag === "details");
    return kids.filter((k) => ["input", "textarea", "select"].includes(k.tag));
  } };
}
function ctx() {
  const c = { Array };
  vm.createContext(c);
  vm.runInContext(["pageTag", "pageLabel", "pageBase", "pageIdentities", "pageEntry", "pageMatch", "pageNodes", "pageScrollable", "pageScrollBase", "pageScrollers", "snapshotPageState", "restorePageState"].map(grab).join(""), c); // round 10: identity helpers
  return c;
}

test("round 9: scroll position, nested scroll, and open details survive a rebuild", () => {
  const c = ctx();
  const before = page([mk({ tag: "div", scrollTop: 40 }), mk({ tag: "details", open: true }), mk({ tag: "details", open: false })], 310);
  const snap = c.snapshotPageState(before);
  const after = page([mk({ tag: "div" }), mk({ tag: "details", open: false }), mk({ tag: "details", open: false })], 0);
  c.restorePageState(after, snap);
  assert.equal(after.scrollTop, 310);
  assert.equal(after.kids[0].scrollTop, 40);
  assert.deepEqual(after.kids.filter((k) => k.tag === "details").map((d) => d.open), [true, false]);
});

test("round 9: an edited unfocused field keeps its text; an untouched field takes the fresh value", () => {
  const c = ctx();
  const f = (id, value, defaultValue) => mk({ tag: "input", type: "text", id, value, defaultValue });
  const snap = c.snapshotPageState(page([f("note", "draft", ""), f("name", "Ada", "Ada")]));
  const after = page([f("name", "Ada Marsh", "Ada Marsh"), f("note", "", "")]);
  c.restorePageState(after, snap);
  assert.equal(after.kids[1].value, "draft");
  assert.equal(after.kids[0].value, "Ada Marsh");
});

test("round 9: a field that is gone from the new page is simply dropped", () => {
  const c = ctx();
  const snap = c.snapshotPageState(page([mk({ tag: "input", type: "text", id: "gone", value: "x", defaultValue: "" })]));
  const after = page([]);
  assert.doesNotThrow(() => c.restorePageState(after, snap));
});
