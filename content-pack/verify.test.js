"use strict";
// Offline check of the staged pack: every item names its license and its source,
// every file is exactly the bytes the manifest says, nothing carries engagement
// numbers, and Tally has at least 30 consecutive days of Daily Questions.
//   node --test content-pack/verify.test.js
const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const crypto = require("node:crypto");
const ROOMS = ["herald", "library", "ivy", "harp", "forge", "plaza", "tally"];
const load = (room) => JSON.parse(fs.readFileSync(path.join(__dirname, room, "manifest.json"), "utf8"));

for (const room of ROOMS) {
  test(`${room}: every item records license, basis and source; files match their hashes`, () => {
    const m = load(room);
    assert.equal(m.room, room);
    assert.ok(m.items.length >= (room === "tally" ? 30 : 20), `${room} should feel full: ${m.items.length}`);
    const ids = new Set();
    for (const item of m.items) {
      assert.ok(!ids.has(item.id), `duplicate id ${item.id}`); ids.add(item.id);
      assert.ok(item.license && item.license_basis, `${item.id} lacks a license or its basis`);
      const original = /^Original seed copy/.test(item.license);
      if (!original) assert.match(item.source_url || "", /^https:\/\//, `${item.id} lacks a source URL`);
      if (item.file) {
        const bytes = fs.readFileSync(path.join(__dirname, room, item.file));
        assert.equal(bytes.length, item.bytes, item.id);
        assert.equal(crypto.createHash("sha256").update(bytes).digest("hex"), item.sha256, item.id);
      } else if (!original) {
        assert.ok(item.manifest_only_reason || item.listing_only, `${item.id}: manifest-only without a reason`);
      }
      for (const banned of ["views", "likes", "stars", "rank", "score", "trending", "followers"]) {
        assert.ok(!(banned in item), `${item.id} carries ${banned}`);
      }
    }
  });
}

test("tally: Daily Questions run on consecutive dates, at least 30 of them", () => {
  const days = load("tally").items.map((i) => i.date);
  assert.ok(days.length >= 30);
  for (let i = 1; i < days.length; i++) {
    const gap = (Date.parse(days[i]) - Date.parse(days[i - 1])) / 86400000;
    assert.equal(gap, 1, `${days[i - 1]} -> ${days[i]}`);
  }
  for (const item of load("tally").items) assert.ok(item.poll.choices.length >= 2);
});

test("only the licenses the brief admits appear", () => {
  const ok = /^(Public domain|CC0|CC BY|CC BY-SA|Original seed copy|The Unlicense|MIT|Apache|GPL|AGPL|LGPL|MPL|BSD|Unlicense|ISC|GNU|Mozilla|PD|Creative Commons)/i;
  for (const room of ROOMS) for (const item of load(room).items) assert.match(item.license, ok, `${room}/${item.id}: ${item.license}`);
});
