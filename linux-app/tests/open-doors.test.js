"use strict";
// Open doors (Lane G): saving takes a name and a password and nothing else, says plainly that it
// does not change rank, and the public rooms read open with a share link.
const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const Faces = require("../dist/faces.js");
const app = fs.readFileSync(path.join(__dirname, "..", "dist", "app.js"), "utf8");

function saveDialogSource() {
  const start = app.indexOf("function dp0SaveDialog()");
  const end = app.indexOf("/* ---------------- a pass: a file or link the app opens", start);
  assert.ok(start > 0 && end > start);
  return app.slice(start, end);
}

test("the save dialog asks for a name and a password only, and says rank does not change", () => {
  const src = saveDialogSource();
  assert.match(src, /Everybody here is a troll unless they sit at the Round Table/);
  assert.match(src, /does not change your rank/);
  assert.match(src, /no invite, no pass file/);
  // Two fields, and the pass file is only an optional extra road.
  assert.equal((src.match(/<input /g) || []).length, 2);
  assert.match(src, /I HAVE A PASS FILE/);
  assert.doesNotMatch(src, /invite code|activation code|required/i);
});

test("the sign-in card and the crown chip say a saved troll stays a troll", () => {
  assert.match(app, /You stay a troll — now a named one/);
  assert.match(app, /unless they sit at the Round Table/);
});

test("a public room carries a share link, a private one still reads as its door", () => {
  const room = Faces.roomView({ topic_id: "t1", name: "Tea", host: "knight", door: "public", link: "/rooms/t1", presence: [{ worn_name: "bramble" }], messages: [] });
  assert.equal(room.isPublic, true);
  assert.equal(room.link, "/rooms/t1");
  const closed = Faces.roomView({ topic_id: "t2", name: "Inner", host: "knight", door: "invited", presence: [] });
  assert.equal(closed.isPublic, false);
  assert.equal(closed.link, "/rooms/t2");
  assert.match(Faces.ROOMS_PUBLIC_WORDS, /anyone can read it/);
});

test("the rooms face offers Copy link on public rooms and a save prompt to an unsaved troll", () => {
  assert.match(app, /id="room-copy-link"/);
  assert.match(app, /Copy link to this room/);
  assert.match(app, /id="room-save-first"/);
  assert.match(app, /To speak, save your account/);
});
