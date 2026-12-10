// Meetings media signal (app-gaps brief 3): the view maps the
// Core's three honest states and refuses to invent a fourth.
"use strict";
const { test } = require("node:test");
const assert = require("node:assert/strict");
const faces = require("../dist/faces.js");

test("the three states map to their words", () => {
  const unlit = faces.meetingsMediaView({ state: "not_set_up", words: "Meetings are not set on this house yet.", relay_words: "The kingdom's relay is not built yet." });
  assert.equal(unlit.state, "not_set_up");
  assert.match(unlit.words, /not set on this house yet/);
  const answering = faces.meetingsMediaView({ state: "answering", words: "The media server is set up and answering.", relay_words: "" });
  assert.equal(answering.state, "answering");
  const silent = faces.meetingsMediaView({ state: "not_answering", words: "The media server is set up but not answering just now.", relay_words: "" });
  assert.equal(silent.state, "not_answering");
});

test("an unknown state shows nothing", () => {
  assert.equal(faces.meetingsMediaView({ state: "half_lit", words: "?" }), null);
  assert.equal(faces.meetingsMediaView(null), null);
});
