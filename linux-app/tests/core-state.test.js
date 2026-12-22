"use strict";

const assert = require("node:assert/strict");
const { test } = require("node:test");
const { applyCoreResults, coreErrorWords, CORE_UNREACHABLE_WORDS } = require("../dist/core-state.js");

test("a Core that never answered reads in plain words, never raw fetch text", () => {
  for (const reason of [
    new TypeError("Failed to fetch"),
    new TypeError("Load failed"),
    new TypeError("NetworkError when attempting to fetch resource."),
    "Core request failed: error sending request for url (http://127.0.0.1:7331/api/v1/identity)",
    "",
    undefined,
  ]) {
    assert.equal(coreErrorWords(reason), CORE_UNREACHABLE_WORDS);
  }
  assert.doesNotMatch(CORE_UNREACHABLE_WORDS, /fetch|HTTP|Core request|\u2014/);
  const state = {};
  applyCoreResults(state, [["identity", "/identity"]], [{ status: "rejected", reason: new TypeError("Failed to fetch") }]);
  assert.deepEqual(state.errors, { identity: CORE_UNREACHABLE_WORDS });
});

test("the Core's own words about a failure stand as they are", () => {
  assert.equal(coreErrorWords(new Error("identity unavailable")), "identity unavailable");
  assert.equal(coreErrorWords("Sign in first."), "Sign in first.");
});

test("partial Core failure clears only failed state and records its endpoint", () => {
  const state = {
    health: { status: "stale" },
    identity: { identity: "old.example" },
    errors: { old: "old failure" },
  };
  const requests = [["health", "/health"], ["identity", "/identity"]];
  const results = [
    { status: "fulfilled", value: { status: "ok" } },
    { status: "rejected", reason: new Error("identity unavailable") },
  ];

  assert.deepEqual(applyCoreResults(state, requests, results), {
    identity: "identity unavailable",
  });
  assert.deepEqual(state.health, { status: "ok" });
  assert.equal(state.identity, null);
  assert.deepEqual(state.errors, { identity: "identity unavailable" });
});

test("result count mismatch fails instead of assigning the wrong endpoint", () => {
  assert.throws(
    () => applyCoreResults({}, [["health", "/health"]], []),
    /count mismatch/,
  );
});
