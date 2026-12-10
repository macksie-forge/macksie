// Table seated counts (app-gaps brief 2): the Centre face turns
// the Core's seated_count / panel_size / votes_needed into one
// plain sentence per open case, and shows nothing for a case from
// an older Core that carries no fields.
"use strict";
const { test } = require("node:test");
const assert = require("node:assert/strict");
const faces = require("../dist/faces.js");

const OPEN = {
  status: "open",
  seated_count: 2,
  panel_size: 2,
  votes_needed: 2,
  votes: [],
  panel: null,
};

test("before the first vote, the panel is drawn at the first vote", () => {
  const words = faces.centreCountWords(OPEN, 0);
  assert.match(words, /2 members are seated/);
  assert.match(words, /The panel is drawn at the first vote/);
  assert.match(words, /will need 2 of the 2/);
});

test("once drawn, the sentence counts who has spoken", () => {
  const drawn = { ...OPEN, panel: { members: ["flagger", "judge"] } };
  assert.match(faces.centreCountWords(drawn, 0), /0 have spoken so far/);
  assert.match(faces.centreCountWords(drawn, 1), /A verdict needs 2 of the 2/);
  assert.match(faces.centreCountWords(drawn, 1), /1 has spoken so far/);
});

test("singular grammar for one seated member", () => {
  const one = { ...OPEN, seated_count: 1, panel_size: 1, votes_needed: 1 };
  assert.match(faces.centreCountWords(one, 0), /1 member is seated/);
});

test("an older Core's case shows nothing rather than a guess", () => {
  const bare = { status: "open", votes: [] };
  assert.equal(faces.centreCountWords(bare, 0), "");
  const decided = { ...OPEN, status: "decided" };
  assert.equal(faces.centreCountWords(decided, 0), "");
});
