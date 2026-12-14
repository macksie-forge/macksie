"use strict";
const assert = require("node:assert/strict");
const { test } = require("node:test");
const fs = require("node:fs");
const path = require("node:path");

const T = require("../dist/tally.js");
const Faces = require("../dist/faces.js");
const read = (rel) => fs.readFileSync(path.join(__dirname, rel), "utf8");
const app = read("../dist/app.js");
const css = read("../dist/beauty.css");

test("the top of Tally carries the one plain sentence", () => {
  assert.equal(T.TALLY_SENTENCE, "Ask a question, let people vote, watch the count together.");
  assert.ok(app.includes("T.TALLY_SENTENCE"));
});

test("the grid grew by one: Tally is space 34 in the tail; the 32 cells and the Centre stand", () => {
  const { cells, centre, tail } = Faces.butterflyCells(Faces.resolveSpaces(null));
  assert.equal(cells.length, 32);
  assert.equal(centre.n, 33);
  assert.equal(tail.n, 34);
  assert.equal(tail.route, "#/tally");
  assert.equal(tail.door, true);
  assert.equal(Faces.SPACES.length, 33, "the canonical 33 are untouched");
  // The tail clears the centre circle and both wings' root hexagons.
  assert.ok(tail.y - 34 * Math.sqrt(3) / 2 > centre.y + centre.r + 8);
  for (const c of cells) {
    const dx = Math.abs(c.x - tail.x), dy = Math.abs(c.y - tail.y);
    assert.ok(dx > 74 || dy > 70, `space ${c.n} does not touch the tail`);
  }
});

test("a Yes/No poll is one tap; kinds build the Core's body", () => {
  const yn = T.pollCreateBody({ question: " Pizza? ", kind: "yes_no" });
  assert.equal(yn.body.yes_no, true);
  assert.equal(yn.body.kind, "pick_one");
  assert.equal(yn.body.question, "Pizza?");
  assert.equal(T.pollCreateBody({ question: "" }).error, "Write your question first.");
  assert.match(T.pollCreateBody({ question: "x", kind: "pick_one", choices: ["a"] }).error, /two choices/);
  assert.match(T.pollCreateBody({ question: "x", kind: "pick_one", choices: ["1", "2", "3", "4", "5", "6", "7"] }).error, /Six/);
  const ok = T.pollCreateBody({ question: "x", kind: "ranked", choices: ["a", "b", ""], named: true, hide_until_voted: true, lock_votes: true, closes_in: "week", attach_surface: "room", attach_target: "t1" });
  assert.deepEqual(ok.body.choices, [{ label: "a" }, { label: "b" }]);
  assert.equal(ok.body.allow_change, false);
  assert.deepEqual(ok.body.attach, { surface: "room", target_id: "t1" });
  assert.match(T.pollCreateBody({ question: "x", kind: "rate", attach_surface: "plaza" }).error, /which post/);
  assert.deepEqual(T.pollCreateBody({ question: "x", kind: "rate" }).body.choices, []);
  const photo = T.pollCreateBody({ question: "x", choices: [{ label: "This", photo: "p1" }, { label: "That" }] });
  assert.equal(photo.body.choices[0].photo, "p1");
});

test("answers match the Core's shapes", () => {
  assert.deepEqual(T.answerBody({ kind: "pick_one" }, ["a"]), { answer: { type: "choices", value: ["a"] } });
  assert.deepEqual(T.answerBody({ kind: "rate" }, "4"), { answer: { type: "rating", value: 4 } });
  assert.deepEqual(T.answerBody({ kind: "scale" }, 30), { answer: { type: "scale", value: 30 } });
  assert.deepEqual(T.answerBody({ kind: "ranked" }, ["b", "a"]), { answer: { type: "ranking", value: ["b", "a"] } });
});

test("the deadline is printed, and closed means FINAL", () => {
  const poll = { closes_at_unix: 1797200000 };
  assert.match(T.deadlineWords(poll, 1797190000), /^Closes Sun 13 Dec 2026, 22:13 UTC \(3 hours left\)$/);
  assert.match(T.deadlineWords({}, 0), /Never closes/);
  assert.match(T.deadlineWords({ final: true, closed_at_unix: 1797200000 }, 0), /^FINAL — closed/);
});

test("results are counts: choice order kept, three ways, never sorted by votes", () => {
  const poll = { kind: "pick_one", counts: { voters: 4, choices: [{ label: "A", votes: 1 }, { label: "B", votes: 3 }] } };
  const rows = T.resultRows(poll);
  assert.deepEqual(rows.map((r) => r.label), ["A", "B"]);
  assert.deepEqual(rows.map((r) => r.percent), [25, 75]);
  assert.deepEqual(T.resultRows({ kind: "pick_one", counts: null }), []);
  assert.equal(T.summaryWords(poll), "4 people have voted");
  assert.equal(T.summaryWords({ counts: null }), "Vote to see the count.");
  const rate = T.resultRows({ kind: "rate", counts: { voters: 2, stars: [0, 0, 0, 1, 1], average: 4.5 } });
  assert.equal(rate.length, 5);
});

test("home lists are time-ordered only", () => {
  const polls = [
    { poll_id: "a", created_at_unix: 1, closes_at_unix: 50, votes: 99 },
    { poll_id: "b", created_at_unix: 3, closes_at_unix: 20, votes: 0 },
    { poll_id: "c", created_at_unix: 2, final: true },
  ];
  assert.deepEqual(T.newestFirst(polls).map((p) => p.poll_id), ["b", "c", "a"]);
  assert.deepEqual(T.closingSoonFirst(polls).map((p) => p.poll_id), ["b", "a"]);
});

test("purple law: no teal and no brass in Tally's styles; reduced motion respected", () => {
  const block = css.slice(css.indexOf("Tally (space 34)"));
  assert.ok(block.length > 200);
  assert.ok(!/#0{2}[89a-f][0-9a-f]{3}|teal|#2[0-9a-f]{2}8[0-9a-f]{2}|gold|brass|#c9a/i.test(block), "no teal or brass hues");
  assert.ok(/prefers-reduced-motion: reduce/.test(block));
});

test("the face is routed, railed, and counts up only when motion is welcome", () => {
  assert.ok(app.includes('route === "tally" || route.startsWith("tally/")'));
  assert.ok(app.includes('"#/tally"'));
  assert.ok(app.includes("prefers-reduced-motion: reduce") && app.includes("function tallyCountUp"));
  assert.ok(read("../dist/index.html").includes('src="tally.js"'));
});
