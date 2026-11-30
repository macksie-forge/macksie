"use strict";
const assert = require("node:assert/strict");
const { test } = require("node:test");
const { createKeyboardModel } = require("../dist/onscreen-keyboard.js");

test("typing builds the visible text; backspace and space behave", () => {
  const seen = [];
  const model = createKeyboardModel("", (t) => seen.push(t));
  for (const key of ["k", "a", "r", "t"]) model.press(key);
  model.press("SPACE");
  model.press("⌫"); // eats the space
  model.press("⌫"); // eats the t
  assert.equal(model.text(), "kar");
  assert.equal(seen[seen.length - 1], "kar");
});

test("done and cancel are signals, not characters", () => {
  const model = createKeyboardModel("ab");
  assert.equal(model.press("✓"), "done");
  assert.equal(model.press("✕"), "cancel");
  assert.equal(model.text(), "ab");
});

test("the layout is a walkable grid: unique keys, ordered rows, wide keys wider", () => {
  const model = createKeyboardModel("");
  const layout = model.layout();
  const keys = layout.map((entry) => entry.key);
  assert.equal(new Set(keys).size, keys.length);
  assert.ok(keys.includes("q") && keys.includes("✓") && keys.includes("⌫"));
  const space = layout.find((entry) => entry.key === "SPACE");
  const q = layout.find((entry) => entry.key === "q");
  assert.ok(space.rect.w > q.rect.w);
  const rows = new Set(layout.map((entry) => entry.rect.y));
  assert.equal(rows.size, 5);
});
