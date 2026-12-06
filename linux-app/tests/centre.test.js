"use strict";
const assert = require("node:assert/strict");
const { test } = require("node:test");
const Faces = require("../dist/faces.js");

/* Run #10 lane B — THE CENTRE (space 33, Heaven and Hell) in
 * the desktop app: the shaping functions for the Dark Side
 * room, the public ledger, and the cast verdict, proven
 * against answers shaped exactly as core/src/routes/centre.rs
 * and routes/table.rs shape them. Fixtures are plainly fake. */

test("a lit dark room names its items, each wearing the red mark", () => {
  const view = Faces.darkSideView({
    standing: "lit",
    line: "The Dark Side: what the Table weighed.",
    items: [
      { id: 1, kind: "talk", source_id: "7", author: "fixture-dame", body: "lawful but flagged", marked_red: true, case_id: 3, cast_at_unix: 100 },
      { id: 2, kind: "ivy_comment", source_id: "c-9", author: "fixture-knight", body: "ripe words", marked_red: true, case_id: 4, cast_at_unix: 200 },
    ],
  });
  assert.equal(view.standing, "lit");
  assert.equal(view.items.length, 2);
  assert.equal(view.items[0].markedRed, true);
  assert.equal(view.items[0].markWords, "Marked red");
  assert.equal(view.items[0].caseId, 3);
  assert.equal(view.items[1].kind, "ivy_comment");
});

test("a dark room names nothing that stands inside it", () => {
  const view = Faces.darkSideView({ standing: "dark", line: "It is dark.", items: [] });
  assert.equal(view.standing, "dark");
  assert.deepEqual(view.items, []);
  // Even if a stray answer carried items, a dark room shows none.
  const stray = Faces.darkSideView({ standing: "dark", items: [{ id: 1, body: "must not show" }] });
  assert.deepEqual(stray.items, []);
  assert.ok(!JSON.stringify(stray).includes("must not show"));
});

test("a child's answer shapes as no room at all", () => {
  // The Core answers a child 404 — the shell hands the face
  // an error, not a room. The shaping must not invent one.
  for (const answer of [null, undefined, { error: "No room by that name." }, "No room by that name."]) {
    const view = Faces.darkSideView(answer);
    assert.equal(view.standing, "none");
    assert.equal(view.line, "No room by that name.");
    assert.deepEqual(view.items, []);
  }
});

test("case verdict words speak the Centre's three endings", () => {
  assert.match(Faces.caseVerdictWords({ status: "kept", weighed_and_cleared: true }), /Weighed and cleared/);
  assert.match(Faces.caseVerdictWords({ status: "cast" }), /Cast to the Dark Side/);
  assert.match(Faces.caseVerdictWords({ status: "removed" }), /Removed/);
  assert.match(Faces.caseVerdictWords({ status: "open" }), /not yet weighed/);
});

test("ledger lines name cast and cleared verdicts in plain words", () => {
  const view = Faces.centreLedgerView({
    ledger: [
      { seq: 1, kind: "case_opened", case_id: 3, actor: "fixture-knight" },
      { seq: 2, kind: "verdict", case_id: 3, actor: "fixture-dame", verdict: "cast", reason: "Behind the gate." },
      { seq: 3, kind: "verdict", case_id: 4, actor: "fixture-dame", verdict: "keep" },
      { seq: 4, kind: "verdict", case_id: 5, actor: "fixture-dame", verdict: "remove", ground: "illegality" },
    ],
  });
  assert.equal(view.count, 4);
  assert.match(view.lines[0], /Case 3 opened/);
  assert.match(view.lines[1], /CAST to the Dark Side/);
  assert.match(view.lines[2], /weighed and cleared/);
  assert.match(view.lines[3], /REMOVED · ground: illegality/);
});

test("the cast request rides the vote road with no ground", () => {
  const request = Faces.centreCastRequest(7, "Lawful, but behind the gate.");
  assert.deepEqual(request, { case_id: 7, verdict: "cast", reason: "Lawful, but behind the gate." });
  assert.ok(!("ground" in request));
});

test("the dark flag request names only the item", () => {
  assert.deepEqual(Faces.centreDarkFlagRequest(3), { item_id: 3 });
});

test("the Centre explains itself in one plain sentence first", () => {
  assert.match(Faces.CENTRE_INTRO, /^The Centre — Heaven and Hell: where the Table's verdicts land\./);
  assert.match(Faces.CENTRE_INTRO, /marked red/);
  assert.match(Faces.CENTRE_INTRO, /removed, never relocated/);
});
