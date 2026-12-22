"use strict";
const assert = require("node:assert/strict");
const { test } = require("node:test");
const fs = require("node:fs");
const path = require("node:path");
const Faces = require("../dist/faces.js");

/* Lane Tavern (2026-12-22): Rooms (space 10) is Tavern, the chat rooms
 * app, a framed room like Harp. The old #/rooms address, the room
 * notifications and the Talk tabs all lead there, and "Message in Talk"
 * from a room opens Talk on that person: private messages stay in Talk. */
const app = fs.readFileSync(path.join(__dirname, "..", "dist", "app.js"), "utf8");
const icons = fs.readFileSync(path.join(__dirname, "..", "dist", "space-icons.js"), "utf8");
const i18n = fs.readFileSync(path.join(__dirname, "..", "dist", "i18n.js"), "utf8");
const WORDS = "Hang out and talk in chat rooms.";

test("tavern: the desktop frames the Tavern room", () => {
  assert.equal(Faces.integratedWardSlug("ward/tavern"), "tavern");
  assert.equal(Faces.wardFrameSrc("tavern"), "/ui/index.html#/tavern");
  assert.ok(app.includes(`["tavern", "Tavern", "${WORDS}",`), "the ward list names it, for the frame's title");
});

test("tavern: space 10 is Tavern, in its own plain sentence", () => {
  const space = Faces.spaceByNumber(10);
  assert.equal(space.name, "Tavern");
  assert.equal(space.line, WORDS);
  assert.equal(space.route, "#/ward/tavern");
  assert.ok(icons.includes(`10: "${WORDS}",`), "the home's blurb");
  assert.equal((i18n.match(new RegExp(`"${WORDS.replace(/\./g, "\\.")}":`, "g")) || []).length, 4, "four tongues carry the sentence");
  for (const line of [space.line, space.face]) assert.ok(!line.includes("\u2014"), "no em dash");
});

test("tavern: the old #/rooms address lands in Tavern before any face is chosen", () => {
  const redirect = app.indexOf('if (currentPage() === "rooms") window.history.replaceState(null, "", "#/ward/tavern");');
  const route = app.indexOf("const route = currentPage();", redirect);
  assert.ok(redirect > 0 && route > redirect, "the redirect stands before the route is read");
});

test("tavern: a room notification opens that room in Tavern", () => {
  assert.match(app, /else if \(action === "room"\) \{\s*\/\/[^\n]*\n[^\n]*\n\s*tavernOpenRoom\(value\);/);
  assert.match(app, /function tavernOpenRoom\(topicId\) \{[\s\S]*?localStorage\.setItem\(TAVERN_OPEN_KEY, String\(topicId\)\)[\s\S]*?window\.location\.hash = "#\/ward\/tavern";/);
});

test("tavern: Message in Talk opens Talk on that person", () => {
  assert.match(app, /window\.macksieOpenTalk = \(member\) => \{[\s\S]*?talkState\.selected = name; talkState\.draftTo = name;[\s\S]*?window\.location\.hash = "#\/talk";/);
});

test("tavern: Talk's tab strip leads to the rooms", () => {
  assert.ok(app.includes('${tab("tavern", "#/ward/tavern", "Tavern")}</nav>'));
});
