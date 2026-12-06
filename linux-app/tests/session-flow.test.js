"use strict";

const assert = require("node:assert/strict");
const { test } = require("node:test");
const { createSession } = require("../dist/session.js");

// Flow edges the first session suite did not walk: a join that is
// denied or expires clears the pending join for good, deny and the
// pending list ride the authed road in shape, logout forgets
// everything even when the Core cannot be told, concurrent
// refreshes share one challenge, and the stored-token probe answers
// honestly.

function harness(overrides = {}) {
  const calls = [];
  const secrets = new Map();
  const deps = {
    now: () => 1_000_000,
    secretStore: async (name, value) => { secrets.set(name, value); },
    secretLookup: async (name) => secrets.get(name) || null,
    secretClear: async (name) => { secrets.delete(name); },
    devicePublicKey: async () => "pubkey",
    deviceName: async () => "Lab Desk",
    deviceSignNonce: async () => "sig",
    deviceSignJoin: async () => "join-sig",
    request: async (method, path, body, token) => {
      calls.push({ method, path, body, token });
      throw new Error(`unscripted request ${method} ${path}`);
    },
    ...overrides,
  };
  return { session: createSession(deps), calls, secrets };
}

const SESSION_BODY = {
  account_name: "knight",
  access_token: "access-1",
  refresh_token: "refresh-1",
  family_id: "family-1",
  device_id: "device-1",
  access_expires_at_ms: 9_000_000,
  refresh_expires_at_ms: 99_000_000,
};

test("a denied join clears the pending join: later polls answer none without asking the Core", async () => {
  const { session, calls } = harness({
    request: async (method, path, body) => {
      calls.push({ method, path, body });
      if (path === "/api/v1/door/device-join") {
        return { join_id: "j1", user_code: "123456", poll_secret: "ps", expires_at_ms: 2_000_000 };
      }
      if (path === "/api/v1/door/device-join/poll") return { status: "denied" };
      throw new Error(`unscripted ${path}`);
    },
  });
  const shown = await session.startJoin();
  assert.equal(shown.userCode, "123456");
  assert.deepEqual(await session.pollJoin(), { status: "denied" });
  const before = calls.length;
  assert.deepEqual(await session.pollJoin(), { status: "none" });
  assert.equal(calls.length, before, "no second poll reaches the Core");
});

test("an expired join clears the pending join the same way, and cancelJoin forgets a live one", async () => {
  const scripted = (status) => async (method, path) => {
    if (path === "/api/v1/door/device-join") {
      return { join_id: "j2", user_code: "654321", poll_secret: "ps", expires_at_ms: 2_000_000 };
    }
    if (path === "/api/v1/door/device-join/poll") return { status };
    throw new Error(`unscripted ${path}`);
  };
  const expired = harness({ request: scripted("expired") });
  await expired.session.startJoin();
  assert.deepEqual(await expired.session.pollJoin(), { status: "expired" });
  assert.deepEqual(await expired.session.pollJoin(), { status: "none" });

  const cancelled = harness({ request: scripted("pending") });
  await cancelled.session.startJoin();
  cancelled.session.cancelJoin();
  assert.deepEqual(await cancelled.session.pollJoin(), { status: "none" });
});

test("denyJoin posts the code down the authed road, and pendingJoins defaults to an empty list", async () => {
  const { session, calls } = harness({
    request: async (method, path, body, token) => {
      calls.push({ method, path, body, token });
      if (path === "/api/v1/accounts/login") return SESSION_BODY;
      if (path === "/api/v1/accounts/devices/pending") return {};
      if (path === "/api/v1/accounts/devices/deny") return { ok: true };
      throw new Error(`unscripted ${path}`);
    },
  });
  await session.login("knight", "a long winding word");
  assert.deepEqual(await session.pendingJoins(), []);
  await session.denyJoin({ user_code: "998877" });
  const deny = calls.find((c) => c.path === "/api/v1/accounts/devices/deny");
  assert.equal(deny.method, "POST");
  assert.deepEqual(deny.body, { user_code: "998877" });
  assert.equal(deny.token, "access-1", "the denial rides the member's session");
});

test("logout clears every secret and the member even when the Core logout call fails", async () => {
  const { session, secrets } = harness({
    request: async (method, path) => {
      if (path === "/api/v1/accounts/login") return SESSION_BODY;
      if (path === "/api/v1/accounts/logout") throw new Error("Core unreachable");
      throw new Error(`unscripted ${path}`);
    },
  });
  await session.login("knight", "a long winding word");
  assert.equal(secrets.size, 3, "refresh token, device id, and account name rest");
  await session.logout();
  assert.equal(session.member(), null);
  assert.equal(secrets.size, 0, "forgetting is local and total");
});

test("two refreshes at once share one challenge and one rotation", async () => {
  let challenges = 0;
  let rotations = 0;
  const { session, secrets } = harness({
    request: async (method, path, body) => {
      if (path === "/api/v1/accounts/refresh/challenge") {
        challenges += 1;
        return { nonce: "nonce-1" };
      }
      if (path === "/api/v1/accounts/refresh") {
        rotations += 1;
        assert.equal(body.refresh_token, "refresh-stored");
        return { ...SESSION_BODY, access_token: "access-2", refresh_token: "refresh-2" };
      }
      throw new Error(`unscripted ${path}`);
    },
  });
  secrets.set("session-refresh-token", "refresh-stored");
  const [one, two] = await Promise.all([session.refresh(), session.refresh()]);
  assert.equal(challenges, 1);
  assert.equal(rotations, 1);
  assert.deepEqual(one, two);
  assert.equal(one.accountName, "knight");
  assert.equal(secrets.get("session-refresh-token"), "refresh-2", "the rotated token replaces the spent one");
});

test("hasStoredToken answers from the secret store and survives its failure", async () => {
  const empty = harness();
  assert.equal(await empty.session.hasStoredToken(), false);
  const stored = harness();
  stored.secrets.set("session-refresh-token", "refresh-stored");
  assert.equal(await stored.session.hasStoredToken(), true);
  const broken = harness({ secretLookup: async () => { throw new Error("secret service gone"); } });
  assert.equal(await broken.session.hasStoredToken(), false);
});
