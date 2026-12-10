// Wake status view (app-gaps brief 4): four states, one of them
// the key-refusal state, and nothing invented beyond them.
"use strict";
const { test } = require("node:test");
const assert = require("node:assert/strict");
const faces = require("../dist/faces.js");

test("the four wake states map through with their limit line", () => {
  for (const state of ["not_set_up", "answering", "key_not_accepted", "not_answering"]) {
    const view = faces.wakeStatusView({ state, words: "Words.", limit: "It cannot tell you a phone is listening." });
    assert.equal(view.state, state);
    assert.match(view.limit, /cannot tell you a phone is listening/);
  }
});

test("an unknown state shows nothing", () => {
  assert.equal(faces.wakeStatusView({ state: "ringing", words: "?" }), null);
  assert.equal(faces.wakeStatusView(null), null);
});
