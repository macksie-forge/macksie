"use strict";

// Dù's "Your account" tile (name, picture, password and sign-in) opens
// the member's own account: the Crown's member chip, which signs a
// stranger in and shows a member their account. It once linked to
// #/profile, which is the Photos face, so "Your page and account"
// opened somebody's pictures instead.

const assert = require("node:assert/strict");
const { test } = require("node:test");
const fs = require("node:fs");
const path = require("node:path");

const app = fs.readFileSync(path.join(__dirname, "..", "dist", "app.js"), "utf8");
const start = app.indexOf("function renderDuFace(");
const du = app.slice(start, app.indexOf("\nfunction ", start + 1));

test("Dù's account tile opens the account through the member chip, not Photos", () => {
  assert.ok(start > 0, "renderDuFace is in app.js");
  const tile = du.slice(du.indexOf('duTile("people", "Your account"'));
  const line = tile.slice(0, tile.indexOf("\n"));
  assert.match(line, /data-signin="1"/);
  assert.match(line, /Open your account/);
  assert.doesNotMatch(line, /#\/profile/);
  // The chip's click is the road: signed out it signs in, signed in it is the account.
  assert.match(app, /closest\?\.\("\[data-signin\]"\)\) document\.getElementById\("crown-member"\)\?\.click\(\)/);
  assert.match(app, /if \(member\) dp0AccountDialog\(member\);\s*else dp0SignInDialog\(\);/);
});

test("the narrow-window dock names real rooms: Talk opens Talk, Dù opens Dù", () => {
  const index = fs.readFileSync(path.join(__dirname, "..", "dist", "index.html"), "utf8");
  const dock = index.slice(index.indexOf('<nav class="bottom-dock"'), index.indexOf("</nav>", index.indexOf('<nav class="bottom-dock"')));
  assert.match(dock, /<a href="#\/talk" data-dock="messages">.*Talk<\/a>/);
  assert.match(dock, /<a href="#\/du" data-dock="profile">.*Dù<\/a>/);
  // #/messages is the legacy Com face and #/profile is Photos: neither is a dock destination.
  assert.doesNotMatch(dock, /#\/messages|#\/profile/);
  assert.match(app, /route === "profile" \|\| route === "du" \? "profile"/);
});
