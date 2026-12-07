"use strict";
// Desktop round 17 — cross-origin room: a press inside it ends the Tab ring.
// The shell cannot read a cross-origin frame, but (Firefox rig, genuinely cross-origin localhost vs 127.0.0.1)
// the press is also delivered to the .ward-frame element in the shell; same-origin rooms only show hover there.
// The shell has no "..." overflow menu (round 17 survey), so nothing is pinned for one.
// Rig: ~/claude-desktop17-rig (drive17b.js, XHOST unset = cross-origin).
const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const vm = require("node:vm");
const app = fs.readFileSync(path.join(__dirname, "..", "dist", "app.js"), "utf8");
const ringBlock = app.slice(app.indexOf("let tabbedAt = 0;"), app.indexOf("function wardManifest("));

test("round 17: pointerdown and mousedown are caught on the document in capture phase", () => {
  assert.match(ringBlock, /document\.addEventListener\("pointerdown", frameRingEnd, true\)/);
  assert.match(ringBlock, /document\.addEventListener\("mousedown", frameRingEnd, true\)/);
});

function handler() {
  const a = ringBlock.indexOf("const frameRingEnd");
  const b = ringBlock.indexOf("};", a) + 2;
  return vm.runInNewContext(`(function(){${ringBlock.slice(a, b)}; return frameRingEnd;})()`);
}
const mkEl = (cls) => {
  const attrs = new Map([["data-kbd-focus", "true"]]);
  return { classList: { contains: (c) => c === cls }, removeAttribute: (n) => attrs.delete(n), has: (n) => attrs.has(n) };
};

test("round 17: a press whose target is the ward frame removes data-kbd-focus", () => {
  const frame = mkEl("ward-frame");
  handler()({ target: frame });
  assert.equal(frame.has("data-kbd-focus"), false);
});

test("round 17: a press on anything else leaves the ring alone", () => {
  const other = mkEl("side-ward");
  handler()({ target: other });
  assert.equal(other.has("data-kbd-focus"), true);
  assert.doesNotThrow(() => handler()({ target: null }));
});

test("round 17: round-16 same-origin mousedown binding and window focus/blur ring logic are intact", () => {
  assert.match(ringBlock, /frame\.contentDocument\.addEventListener\("mousedown"/);
  assert.match(ringBlock, /Date\.now\(\) - tabbedAt < 500\) frame\.setAttribute\("data-kbd-focus", "true"\)/);
  assert.match(ringBlock, /window\.addEventListener\("focus"[\s\S]*removeAttribute\("data-kbd-focus"\)/);
  assert.match(ringBlock, /dp0\.fromFrame = true/);
});
