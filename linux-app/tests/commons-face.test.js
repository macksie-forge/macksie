"use strict";
const assert = require("node:assert/strict");
const { test } = require("node:test");
const fs = require("node:fs");
const path = require("node:path");
const Faces = require("../dist/faces.js");

/* Lane Commons (2026-12-22): space 14 is Commons, the knowledge commons
 * (forums, free books, the Herald's writing, one search), a framed room
 * like Harp and Tavern. The places and business directory face it used
 * to open stays standing at #/commons, and Commons opens it from inside. */
const app = fs.readFileSync(path.join(__dirname, "..", "dist", "app.js"), "utf8");
const icons = fs.readFileSync(path.join(__dirname, "..", "dist", "space-icons.js"), "utf8");
const i18n = fs.readFileSync(path.join(__dirname, "..", "dist", "i18n.js"), "utf8");
const WORDS = "Read, learn and share what you know.";

test("commons: the desktop frames the Commons room", () => {
  assert.equal(Faces.integratedWardSlug("ward/commons"), "commons");
  assert.equal(Faces.wardFrameSrc("commons"), "/ui/index.html#/commons");
  assert.ok(app.includes(`["commons", "Commons", "${WORDS}",`), "the ward list names it, for the frame's title");
});

test("commons: space 14 is Commons, in its own plain sentence", () => {
  const space = Faces.spaceByNumber(14);
  assert.equal(space.name, "Commons");
  assert.equal(space.line, WORDS);
  assert.equal(space.route, "#/ward/commons");
  assert.ok(icons.includes(`14: "${WORDS}",`), "the home's blurb");
  assert.equal((i18n.match(new RegExp(`"${WORDS.replace(/\./g, "\\.")}":`, "g")) || []).length, 4, "four tongues carry the sentence");
  for (const line of [space.line, space.face]) assert.ok(!line.includes("\u2014"), "no em dash");
  assert.doesNotMatch(space.face, /\b(demo|alpha|beta)\b/i);
});

test("commons: the places and business directory face still stands at #/commons", () => {
  assert.ok(app.includes('else if (route === "commons") pageChanged = setPageHtml(el, routine, renderCommonsFace());'), "the old face is still routed");
  assert.ok(app.includes('if (route === "commons") bindCommonsFace();'));
  assert.ok(app.includes(': route === "commons" ? "Places and businesses"'), "its title says what it is");
});
