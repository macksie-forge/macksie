// Commons coverage (app-gaps brief 12): the face must read the
// Core's real answer shape. The fixture mirrors
// core/tests/http_directory.rs exactly.
"use strict";
const { test } = require("node:test");
const assert = require("node:assert/strict");
const faces = require("../dist/faces.js");

const CORE_ANSWER = {
  about: "The house's business directory.",
  total_businesses: 4,
  total_records: 5,
  regions: [
    {
      region: "US-FL",
      file: "us-fl.jsonl",
      pack_version: "biz-fixture-1",
      overture_release: "2026-11-18.0",
      ingested_at: "2026-12-01",
      count: 5,
    },
  ],
  attribution: "© Overture Maps Foundation, places theme. Data from Meta. Available under CDLA Permissive 2.0.",
};

test("the view reads the Core's real keys, not the old wrong ones", () => {
  const view = faces.directoryCoverageView(CORE_ANSWER);
  assert.equal(view.totalBusinesses, 4);
  assert.equal(view.totalRecords, 5);
  assert.equal(view.regions.length, 1);
  assert.equal(view.regions[0].region, "US-FL");
  assert.equal(view.regions[0].count, 5);
  assert.equal(view.regions[0].packVersion, "biz-fixture-1");
  assert.equal(view.regions[0].overtureRelease, "2026-11-18.0");
  assert.equal(view.regions[0].ingestedAt, "2026-12-01");
  assert.match(view.attribution, /Overture Maps/);
  // The old wrong keys are not consulted: an answer carrying only
  // them reads as empty, never as a plausible-looking number.
  const wrong = faces.directoryCoverageView({ total: 999, words: "many" });
  assert.equal(wrong.totalBusinesses, 0);
  assert.equal(wrong.regions.length, 0);
});

test("dates and counts render in words", () => {
  assert.equal(faces.commonsDateWords("2026-12-01"), "1 Dec 2026");
  assert.equal(faces.commonsDateWords("2026-11-18"), "18 Nov 2026");
  assert.equal(faces.commonsDateWords(""), "");
  assert.equal(faces.commonsCountWords(1234567), "1,234,567");
  assert.equal(faces.commonsCountWords(0), "0");
});

test("a missing answer stays missing, not zero-shaped", () => {
  assert.equal(faces.directoryCoverageView(null), null);
});
