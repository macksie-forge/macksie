"use strict";
/* The 2026-12-06 visual pass: purple accent, the bell wired to the real
 * inbox, Search hidden until it works, Xu one mark. */
const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");

const dist = path.join(__dirname, "..", "dist");
const read = (f) => fs.readFileSync(path.join(dist, f), "utf8");

test("the accent is purple, never the rejected teal", () => {
  for (const f of ["styles.css", "bigpicture.css", "shared/palette.css", "app.js"]) {
    assert.ok(!/0f6657|0b5546|15,\s*102,\s*87/i.test(read(f)), `${f} carries no teal`);
  }
  assert.match(read("styles.css"), /--gold:\s+#5E2B97/);
});

test("the bell is a real link to the notifications inbox and carries the unread count", () => {
  const html = read("index.html");
  assert.match(html, /<a class="sys-bell" id="sys-bell" href="#\/inbox"/);
  assert.match(html, /aria-label="Notifications/);
  assert.match(read("app.js"), /function setBell\(\)/);
  assert.match(read("app.js"), /setBell\(\);\s*\n}/, "the bell repaints with the Core pill");
});

test("Search is hidden until it works, and its '/' shortcut is gone", () => {
  assert.match(read("index.html"), /id="global-search" type="button" hidden/);
  assert.match(read("styles.css"), /\.global-search\[hidden\]\s*\{\s*display:\s*none/);
  assert.ok(!/event\.key === "\/"/.test(read("app.js")), "no dead '/' key");
});

test("Xu is the one mark in the Crown, drawn once (sleek mark, 2026-12-16)", () => {
  const html = read("index.html");
  assert.ok(!html.includes("sigil-smiley"), "the pixel smiley no longer competes with Xu");
  assert.equal((html.match(/id="xu-symbol"/g) || []).length, 1);
  assert.match(html, /<symbol id="xu-symbol"[\s\S]*?xu-half/);
});
