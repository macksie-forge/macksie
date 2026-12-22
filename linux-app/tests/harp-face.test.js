"use strict";
const assert = require("node:assert/strict");
const { test } = require("node:test");
const fs = require("node:fs");
const path = require("node:path");
const Faces = require("../dist/faces.js");

/* Lane Harp (2026-12-22): Harp is the finished framed room, reached from
 * the desktop the same way every time, and the shell says what it is in
 * the room's own plain sentence. */
const app = fs.readFileSync(path.join(__dirname, "..", "dist", "app.js"), "utf8");
const HARP_WORDS = "Listen to music and podcasts.";

test("harp: the desktop frames the Harp room, never the foretold stub", () => {
  assert.equal(Faces.integratedWardSlug("ward/harp"), "harp");
  assert.equal(Faces.wardFrameSrc("harp"), "/ui/index.html#/harp");
  // The framed branch stands before the generic ward branch (where the
  // foretold door lives), so #/ward/harp always opens the real room.
  const framed = app.indexOf("else if (FacesLib.integratedWardSlug(route)) mountWardFrame");
  const generic = app.indexOf('else if (route.startsWith("ward/")) pageChanged = setPageHtml(el, routine, renderWard(');
  assert.ok(framed > 0 && generic > framed, "framed rooms are matched first");
});

test("harp: the shell speaks the room's own plain sentence", () => {
  assert.ok(app.includes(`["harp", "Harp", "${HARP_WORDS}",`), "the ward list");
  const space = Faces.SPACES.find((s) => s.name === "Harp");
  assert.equal(space.line, HARP_WORDS);
  assert.equal(space.route, "#/ward/harp");
  // The butterfly home's line is drawn into the website home too
  // (web/lapis-home), so it keeps its own accurate words.
  const cell = Faces.HOME16.find((c) => c.name === "Harp");
  assert.match(cell.line, /music/i);
  for (const line of [space.line, cell.line]) assert.ok(!line.includes("\u2014"), "no em dash");
});
