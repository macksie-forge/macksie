"use strict";
// Desktop round 8 — a routine re-render must not reload the framed room or steal its focus.
// Renders live in ~/claude-desktop8-rig/shots (persist-new-*.png, r8-*.png).
const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const vm = require("node:vm");
const dist = path.join(__dirname, "..", "dist");
const app = fs.readFileSync(path.join(dist, "app.js"), "utf8");
const pass = fs.readFileSync(path.join(dist, "shell-pass.css"), "utf8");

function grab(name) {
  const start = app.indexOf(`function ${name}(`);
  assert.ok(start >= 0, `${name} exists`);
  const next = app.indexOf("\n}\n", start);
  return app.slice(start, next + 3);
}

// A tiny DOM: just enough tree for mountWardFrame (children, attributes, insert/remove).
class Node_ {
  constructor(tag, attrs = {}, cls = "") { this.tag = tag; this.attrs = attrs; this.cls = cls; this.kids = []; this.parent = null; this.html = null; }
  get children() { return this.kids.slice(); }
  get childNodes() { return this.kids.slice(); }
  getAttribute(k) { return this.attrs[k] ?? null; }
  matches(sel) { return sel === "iframe.ward-frame" && this.tag === "iframe" && this.cls.includes("ward-frame"); }
  remove() { if (this.parent) { this.parent.kids = this.parent.kids.filter((k) => k !== this); this.parent = null; } }
  appendChild(n) { n.remove(); n.parent = this; this.kids.push(n); return n; }
  insertBefore(n, ref) { n.remove(); n.parent = this; this.kids.splice(this.kids.indexOf(ref), 0, n); return n; }
  querySelector() { return this.kids.find((k) => k.matches("iframe.ward-frame")) || null; }
  set innerHTML(h) { this.kids.forEach((k) => { k.parent = null; }); this.kids = parse(h).map((k) => { k.parent = this; return k; }); this.reloads = (this.reloads || 0) + 1; }
}
// html spec: "H|B|F:src" -> header, banner, frame; banner optional
function parse(h) {
  return h.split(",").filter(Boolean).map((t) => t.startsWith("F:") ? new Node_("iframe", { src: t.slice(2), title: "Harp" }, "ward-frame") : new Node_("div", { id: t }, t));
}
function mount(page, html) {
  const ctx = {
    document: { createElement: () => ({ set innerHTML(h) { this.content = { children: parse(h) }; } }) },
    Array,
  };
  vm.createContext(ctx);
  vm.runInContext(grab("mountWardFrame"), ctx);
  ctx.mountWardFrame(page, html);
}

test("round 8: render() routes framed rooms through mountWardFrame, not a bare innerHTML", () => {
  assert.match(app, /integratedWardSlug\(route\)\) mountWardFrame\(el, renderWardFrame\(/);
  assert.doesNotMatch(app, /el\.innerHTML = renderWardFrame/);
});

test("round 8: a re-render with the same room keeps the very same iframe node", () => {
  const page = new Node_("div");
  mount(page, "H,B,F:/ui/index.html#/harp");
  const frame = page.kids.find((k) => k.tag === "iframe");
  const oldHeader = page.kids[0];
  mount(page, "H,B,F:/ui/index.html#/harp");
  assert.equal(page.kids.find((k) => k.tag === "iframe"), frame, "frame node is untouched");
  assert.notEqual(page.kids[0], oldHeader, "the chrome around it is refreshed");
  assert.equal(page.kids.length, 3);
});

test("round 8: the Core banner appearing or vanishing does not rebuild the frame", () => {
  const page = new Node_("div");
  mount(page, "H,F:/ui/index.html#/harp");
  const frame = page.kids[1];
  mount(page, "H,B,F:/ui/index.html#/harp");
  assert.equal(page.kids[2], frame);
  mount(page, "H,F:/ui/index.html#/harp");
  assert.equal(page.kids[1], frame);
});

test("round 8: a different room (or an empty page) is a real rebuild", () => {
  const page = new Node_("div");
  mount(page, "H,B,F:/ui/index.html#/harp");
  const frame = page.kids[2];
  mount(page, "H,B,F:/ui/index.html#/ivy");
  assert.notEqual(page.kids[2], frame);
  assert.equal(page.kids[2].getAttribute("src"), "/ui/index.html#/ivy");
});

test("round 8: a routine re-render of the same route does not move focus out of the frame", () => {
  const fn = grab("dp0AfterRender");
  assert.match(fn, /classList\.contains\("ward-frame"\)/);
  assert.match(fn, /dp0\.engine\.room\(\)\) return;/);
  assert.ok(fn.indexOf("ward-frame") < fn.indexOf("dp0.engine.setRoom("), "the guard runs before setRoom");
});

test("round 8: the dialog layers still outrank toasts below 1200px (round 7 left intact)", () => {
  assert.match(pass, /body:has\(\.bp-dialog-overlay, \.modal-backdrop, \.osk-overlay\) \.toast-root \{ z-index: 40; \}/);
});
