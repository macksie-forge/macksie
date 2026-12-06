"use strict";

const assert = require("node:assert/strict");
const { test } = require("node:test");
const { applyCoreResults } = require("../dist/core-state.js");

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
