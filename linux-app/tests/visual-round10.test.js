"use strict";
// Desktop round 10 — restoration by identity, not index; focus returns to the same button.
// Rig evidence: ~/claude-desktop10-rig/shots (r10-*.png), driver ~/claude-desktop10-rig/drive.js.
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
const NAMES = ["pageTag", "pageLabel", "pageBase", "pageIdentities", "pageEntry", "pageMatch", "pageNodes", "pageScrollable", "pageScrollBase", "pageScrollers", "snapshotPageState", "restorePageState", "snapshotFocus", "restoreFocus"];
const el = (o) => Object.assign({ scrollTop: 0 }, o);
function page(kids, top = 0) {
  return { scrollTop: top, kids, contains(n) { return kids.includes(n); }, querySelectorAll(sel) {
    if (sel === "*") return kids;
    const tags = sel.split(",").map((s) => s.trim());
    return kids.filter((k) => tags.includes(k.tag));
  } };
}
function ctx(active) {
  const c = { Array, Map, String, document: { activeElement: active || null, body: { tag: "body" } } };
  vm.createContext(c);
  vm.runInContext(NAMES.map(grab).join(""), c);
  return c;
}
const det = (summary, open, extra) => el(Object.assign({ tag: "details", open, querySelector: () => ({ textContent: summary }) }, extra));
const fld = (o) => el(Object.assign({ tag: "input", type: "text", value: "", defaultValue: "" }, o));

test("round 10: details are matched by their summary, so a section inserted above does not shift state onto a neighbour", () => {
  const c = ctx();
  const snap = c.snapshotPageState(page([det("Notes", true), det("Garden", false)]));
  const after = page([det("Extra", false), det("Notes", false), det("Garden", false)]);
  c.restorePageState(after, snap);
  assert.deepEqual(after.kids.map((d) => d.open), [false, true, false]);
});

test("round 10: unlabelled twins whose count changed are not restored (ambiguous), never onto the wrong one", () => {
  const c = ctx();
  const snap = c.snapshotPageState(page([det("", true), det("", false)]));
  const after = page([det("", false), det("", false), det("", false)]);
  c.restorePageState(after, snap);
  assert.deepEqual(after.kids.map((d) => d.open), [false, false, false]);
});

test("round 10: an edited field is not restored onto a different-type element that took its place", () => {
  const c = ctx();
  const snap = c.snapshotPageState(page([fld({ id: "q", value: "draft" })]));
  const after = page([fld({ id: "q", type: "checkbox", checked: false, value: "on" })]);
  c.restorePageState(after, snap);
  assert.equal(after.kids[0].value, "on");
  assert.equal(after.kids[0].checked, false);
});

test("round 10: duplicate ids are ambiguous and skipped; passwords are never carried", () => {
  const c = ctx();
  const snap = c.snapshotPageState(page([fld({ id: "d", value: "a" }), fld({ id: "d", value: "b" }), fld({ name: "pw", type: "password", value: "secret" })]));
  assert.equal(snap.fields.length, 0);
});

test("round 10: unnamed fields match by placeholder and ordinal; a shifted group is skipped", () => {
  const c = ctx();
  const snap = c.snapshotPageState(page([fld({ placeholder: "A" }), fld({ placeholder: "B", value: "typed" })]));
  const ok = page([fld({ placeholder: "A" }), fld({ placeholder: "B" })]);
  c.restorePageState(ok, snap);
  assert.equal(ok.kids[1].value, "typed");
  const shifted = page([fld({ placeholder: "A" }), fld({ placeholder: "B" }), fld({ placeholder: "B" })]);
  c.restorePageState(shifted, snap);
  assert.deepEqual(shifted.kids.map((f) => f.value), ["", "", ""]);
});

test("round 10: nested scroll is matched by identity, not by position in the whole tree", () => {
  const c = ctx();
  const snap = c.snapshotPageState(page([el({ tag: "p", className: "x" }), el({ tag: "div", className: "list", scrollTop: 70 })]));
  const after = page([el({ tag: "p", className: "x" }), el({ tag: "p", className: "x" }), el({ tag: "div", className: "list" })]);
  c.restorePageState(after, snap);
  assert.equal(after.kids[2].scrollTop, 70);
  assert.equal(after.kids[1].scrollTop, 0);
});

const btn = (text, focus) => el({ tag: "button", textContent: text, focus });
test("round 10: focus returns to the same button after a rebuild", () => {
  const other = btn("Refresh list");
  const c = ctx(other);
  const snap = c.snapshotFocus(page([btn("Mark read"), other]));
  assert.ok(snap);
  let got = null;
  const no = btn("Refresh list", () => { got = "refresh"; });
  c.document.activeElement = c.document.body;
  assert.equal(c.restoreFocus(page([btn("Mark read", () => { got = "mark"; }), no]), snap), no);
  assert.equal(got, "refresh");
});

test("round 10: no focus restore when the control is gone, duplicated, or the member is typing", () => {
  const b = btn("Save");
  const c = ctx(b);
  const snap = c.snapshotFocus(page([b]));
  c.document.activeElement = c.document.body;
  assert.equal(c.restoreFocus(page([btn("Other")]), snap), null);
  assert.equal(c.restoreFocus(page([btn("Save"), btn("Save")]), snap), null);
  c.document.activeElement = el({ tag: "input" });
  const p3 = page([btn("Save", () => assert.fail("must not steal"))]);
  p3.contains = () => true;
  assert.equal(c.restoreFocus(p3, snap), null);
});

test("round 10: only a focused button or link is remembered, and only inside the page", () => {
  const f = fld({ id: "x" });
  assert.equal(ctx(f).snapshotFocus(page([f])), null);
  assert.equal(ctx(btn("Dock")).snapshotFocus(page([btn("Dock")])), null);
});

test("round 10: render() restores focus after the focus engine has run, and only on a routine pass", () => {
  assert.match(app, /const keptFocus = routine \? snapshotFocus\(el\) : null;/);
  assert.match(app, /dp0AfterRender\(route, \{ quiet: quietFocus \}\);\n[^\n]*\n\s*if \(routine && keptFocus\) \{\n\s*const back = restoreFocus\(el, keptFocus\);/);
});
