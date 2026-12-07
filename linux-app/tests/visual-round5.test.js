"use strict";
const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const play = require("../dist/play.js");
const app = fs.readFileSync(path.join(__dirname, "..", "dist", "app.js"), "utf8");
const css = fs.readFileSync(path.join(__dirname, "..", "dist", "styles.css"), "utf8");

test("Kart board date: ISO strings read as plain human dates, no T, no timezone shift", () => {
  assert.equal(play.formatBoardDate("2026-11-29T20:00:00"), "29 Nov 2026, 20:00");
  assert.equal(play.formatBoardDate("2026-01-05T07:05:09.123"), "5 Jan 2026, 07:05");
  assert.equal(play.formatBoardDate("2026-11-29T20:00:00Z"), "29 Nov 2026, 20:00");
  assert.equal(play.formatBoardDate("2026-11-29"), "29 Nov 2026");
});

test("Kart board date: unreadable input stands as it came; the stored board is untouched", () => {
  assert.equal(play.formatBoardDate("last Tuesday"), "last Tuesday");
  assert.equal(play.formatBoardDate("2026-13-01T10:00:00"), "2026-13-01T10:00:00");
  assert.equal(play.formatBoardDate(null), "");
  const board = { version: 1, tracks: { t: { display: "T", races: [{ id: "r", ts: "2026-11-29T20:00:00", entries: [] }] } }, nights: [] };
  assert.equal(play.kartBoardView(board).tracks[0].races[0].ts, "2026-11-29T20:00:00");
});

test("Plaza: New Post carries an inline mark, not an emoji; the crumb and wall loader have their own rhythm", () => {
  assert.doesNotMatch(app, /✏|✎/);
  assert.match(app, /plaza-compose-mark/);
  assert.match(app, /class="plaza-wall-loading"/);
  assert.match(css, /\.plaza-crumbs\s*\{[^}]*margin: var\(--s4\)/);
});

test("Ivy: slide hands use inline marks, the overlay stands on a purple-ink scrim, the pill matches the tabs", () => {
  assert.doesNotMatch(app, /👍|💬/);
  assert.match(app, /ivy-hand-icon/);
  assert.match(app, /\.ivy-slide-overlay \{[^}]*linear-gradient/);
  assert.match(app, /\.ivy-feed-switch \.btn\.small \{ padding: 6px 14px; font-size: 0\.85rem/);
});
