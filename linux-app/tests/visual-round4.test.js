"use strict";
const assert = require("node:assert/strict");
const { test } = require("node:test");
const fs = require("node:fs");
const path = require("node:path");
const play = require("../dist/play.js");

/* Round 4 (2026-12-07): the views nobody had rendered, now rendered. */
const app = fs.readFileSync(path.join(__dirname, "..", "dist", "app.js"), "utf8");

test("Kart board: the keeper writes ts as an ISO date string, and the board carries it as it stands", () => {
  // update_leaderboard.py writes datetime.isoformat(timespec="seconds"), e.g. 2026-11-29T20:00:00.
  const board = { version: 1, tracks: { t: { display: "T", races: [{ id: "r", ts: "2026-11-29T20:00:00", entries: [] }] } }, nights: [] };
  const view = play.kartBoardView(board);
  assert.equal(view.tracks[0].races[0].ts, "2026-11-29T20:00:00");
  assert.match(app, /escapeHtml\(PlayLib\.formatBoardDate\(race\.ts\)\)/, "the board prints the keeper's date string, formatted for display only");
  assert.doesNotMatch(app, /new Date\(race\.ts/, "no timestamp conversion: the store already holds a date string");
});

test("Ivy's inline styles use tokens the shell defines (--text-muted never existed, so meta read as ink)", () => {
  assert.doesNotMatch(app, /var\(--text-muted\)/);
  const css = fs.readFileSync(path.join(__dirname, "..", "dist", "styles.css"), "utf8");
  assert.match(css, /--dim:\s*#5C6862/);
  assert.match(app, /\.ivy-card-meta \{[^}]*color: var\(--dim\)/);
});
