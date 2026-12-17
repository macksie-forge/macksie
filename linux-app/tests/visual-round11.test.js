"use strict";
// Desktop round 11 — a routine re-render never moves focus the member had not placed;
// scrollers get a stable identity (id, else anchor + label + ordinal) and are restored only unambiguously.
// Rig evidence: ~/claude-desktop11-rig/shots (r11-*.png), driver ~/claude-desktop11-rig/drive.js.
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
const NAMES = ["pageTag", "pageLabel", "pageBase", "pageIdentities", "pageEntry", "pageMatch", "pageNodes", "pageScrollable", "pageScrollBase", "pageScrollers", "snapshotPageState", "restorePageState"];
function ctx(extra) {
  const c = Object.assign({ Array, Map, String }, extra || {});
  vm.createContext(c);
  vm.runInContext(NAMES.map(grab).join(""), c);
  return c;
}
// a node tree with parentNode links; querySelectorAll("*") returns every descendant
function mk(o, kids) { const n = Object.assign({ scrollTop: 0, scrollHeight: 400, clientHeight: 50 }, o); (n.kids = kids || []).forEach((k) => { k.parentNode = n; }); return n; }
function root(kids, top = 0) {
  const r = mk({ tag: "div", scrollTop: top }, kids);
  const all = []; (function walk(n) { n.kids.forEach((k) => { all.push(k); walk(k); }); })(r);
  r.querySelectorAll = (sel) => (sel === "*" ? all : all.filter((k) => sel.split(",").map((s) => s.trim()).includes(k.tag)));
  return r;
}
const pane = (o) => mk(Object.assign({ tag: "div", className: "pane" }, o));

test("round 11: an id'd scroller keeps its position when a new scroller appears above it; the new one starts at the top", () => {
  const c = ctx();
  const snap = c.snapshotPageState(root([pane({ id: "feed", scrollTop: 120 }), pane({ id: "log", scrollTop: 60 })]));
  const after = root([pane({ id: "fresh" }), pane({ id: "feed" }), pane({ id: "log" })]);
  c.restorePageState(after, snap);
  assert.deepEqual(after.kids.map((k) => k.scrollTop), [0, 120, 60]);
});

test("round 11: class-only scrollers in separate id'd sections survive a same-class scroller and a non-scrolling card added above", () => {
  const c = ctx();
  const sec = (id, top) => mk({ tag: "section", id }, [pane({ scrollTop: top })]);
  const snap = c.snapshotPageState(root([sec("col-a", 33), sec("col-b", 18)]));
  const card = pane({ scrollHeight: 20, clientHeight: 20 }); // does not scroll
  const after = root([sec("col-new", 0), card, sec("col-a", 0), sec("col-b", 0)]);
  c.restorePageState(after, snap);
  const tops = after.kids.filter((k) => k.tag === "section").map((s) => s.kids[0].scrollTop);
  assert.deepEqual(tops, [0, 33, 18]);
  assert.equal(card.scrollTop, 0);
});

test("round 11: unidentifiable twins whose count changed are skipped, never guessed", () => {
  const c = ctx();
  const snap = c.snapshotPageState(root([pane({ scrollTop: 40 }), pane({ scrollTop: 25 })]));
  const after = root([pane(), pane(), pane()]);
  c.restorePageState(after, snap);
  assert.deepEqual(after.kids.map((k) => k.scrollTop), [0, 0, 0]);
});

test("round 11: unidentifiable twins of the SAME count are restored by ordinal", () => {
  const c = ctx();
  const snap = c.snapshotPageState(root([pane({ scrollTop: 40 }), pane({ scrollTop: 25 })]));
  const after = root([pane(), pane()]);
  c.restorePageState(after, snap);
  assert.deepEqual(after.kids.map((k) => k.scrollTop), [40, 25]);
});

test("round 11: a duplicated id is ambiguous and skipped", () => {
  const c = ctx();
  const snap = c.snapshotPageState(root([pane({ id: "x", scrollTop: 50 })]));
  const after = root([pane({ id: "x" }), pane({ id: "x" })]);
  c.restorePageState(after, snap);
  assert.deepEqual(after.kids.map((k) => k.scrollTop), [0, 0]);
});

test("round 11: aria-label distinguishes scrollers sharing a class", () => {
  const c = ctx();
  const lab = (l, top) => pane({ scrollTop: top, getAttribute: (k) => (k === "aria-label" ? l : null) });
  const snap = c.snapshotPageState(root([lab("Inbox", 30)]));
  const after = root([lab("Drafts", 0), lab("Inbox", 0)]);
  c.restorePageState(after, snap);
  assert.deepEqual(after.kids.map((k) => k.scrollTop), [0, 30]);
});

test("round 11: the page's own scroll is still restored", () => {
  const c = ctx();
  const snap = c.snapshotPageState(root([pane({ id: "a" })], 310));
  const after = root([pane({ id: "a" })]);
  c.restorePageState(after, snap);
  assert.equal(after.scrollTop, 310);
});

// ---- focus ----
function focusCtx(active, page) {
  const body = { tag: "body" };
  const doc = { activeElement: active === "body" ? body : active, body, documentElement: { tag: "html" }, contains: (n) => n.connected !== false };
  const c = { document: doc, Array, Map, String };
  vm.createContext(c);
  vm.runInContext(["dp0QuietFocus"].map(grab).join(""), c);
  return { c, doc, body };
}
test("round 11: nothing focused (body) or a surviving control outside the page is quiet; a control inside the page is not", () => {
  const inside = { tag: "button" }, outside = { tag: "a", connected: true };
  const page = { contains: (n) => n === inside };
  assert.equal(focusCtx("body").c.dp0QuietFocus(page), true);
  assert.equal(focusCtx(null).c.dp0QuietFocus(page), true);
  assert.equal(focusCtx(outside).c.dp0QuietFocus(page), true);
  assert.equal(focusCtx(inside).c.dp0QuietFocus(page), false);
  assert.equal(focusCtx({ tag: "a", connected: false }).c.dp0QuietFocus(page), false);
});

test("round 11: quiet mode registers the room but never focuses or scrolls; normal mode still does (navigation, first load)", () => {
  const calls = [];
  const mkEl = () => ({ classList: { add: (n) => calls.push("add:" + n), remove: (n) => calls.push("rm:" + n) }, scrollIntoView: () => calls.push("scroll"), focus: () => calls.push("focus") });
  const c = { dp0: { quiet: false, focusedEl: null }, calls };
  vm.createContext(c);
  vm.runInContext(grab("dp0ApplyFocus"), c);
  const item = { el: mkEl() };
  c.dp0.quiet = true; c.dp0ApplyFocus(item);
  assert.deepEqual(calls, []);
  assert.equal(c.dp0.focusedEl, null);
  c.dp0.quiet = false; c.dp0ApplyFocus(item);
  assert.ok(calls.includes("focus") && calls.includes("scroll"));
  assert.equal(c.dp0.focusedEl, item.el);
});

test("round 11: dp0AfterRender sets quiet only for the one setRoom call and always clears it", () => {
  const seen = [];
  const c = { dp0: { engine: { room: () => "home", setRoom() { seen.push(c.dp0.quiet); if (seen.length === 3) throw new Error("boom"); } }, dialog: null, osk: null },
    document: { activeElement: null }, currentPage: () => "home", dp0Collect: () => [] };
  vm.createContext(c);
  vm.runInContext(grab("dp0AfterRender"), c);
  c.dp0AfterRender("home", { quiet: true });
  c.dp0AfterRender("home");
  assert.throws(() => c.dp0AfterRender("home", { quiet: true }));
  assert.deepEqual(seen, [true, false, true]);
  assert.equal(c.dp0.quiet, false);
});

test("round 11: render() asks for quiet only on a routine pass, and navigation/first-load callers never pass it", () => {
  assert.match(app, /const quietFocus = routine && dp0QuietFocus\(el\);/);
  assert.match(app, /dp0AfterRender\(route, \{ quiet: quietFocus \}\)/);
  assert.ok(!/dp0AfterRender\([^)]*quiet/.test(app.replace(/dp0AfterRender\(route, \{ quiet: quietFocus \}\)/, "")), "no other caller passes quiet");
  // the quiet check is taken BEFORE the page is rebuilt (the rebuild would reset activeElement to body)
  assert.ok(app.indexOf("dp0QuietFocus(el)") < app.indexOf('if (route === "home") pageChanged = setPageHtml(el, routine, renderManor());'));
});
