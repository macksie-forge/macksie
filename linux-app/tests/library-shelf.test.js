// Library public shelf (app-gaps brief 5): space 9 has its own
// route and face; the view shapes the Core's cached-reader answer.
"use strict";
const { test } = require("node:test");
const assert = require("node:assert/strict");
const faces = require("../dist/faces.js");

test("space 9 routes to the Library face, and the space count is unchanged", () => {
  assert.equal(faces.spaceByNumber(9).route, "#/library");
  assert.equal(faces.SPACES.length, 33, "no new space; the grid is unchanged");
});

test("shelfView shapes the Core's answer and keeps its count", () => {
  const view = faces.publicShelfView({
    about: "This is the public shelf — works anyone may read and keep.",
    count: 2,
    shelf: [
      { id: "alice", kind: "book", title: "Alice's Adventures in Wonderland", author: "Lewis Carroll", year: 1865, license: "Public domain", source: "https://www.gutenberg.org/ebooks/11", source_name: "Project Gutenberg" },
      { id: "fable", kind: "sound", title: "A Fable, Read Aloud", author: "A. Reader", year: null, license: "Public domain", source: "", source_name: "" },
    ],
  });
  assert.equal(view.count, 2);
  assert.equal(view.rows[0].title, "Alice's Adventures in Wonderland");
  assert.equal(view.rows[0].sourceName, "Project Gutenberg");
  assert.equal(view.rows[1].year, null);
  assert.equal(faces.publicShelfView(null), null);
});
