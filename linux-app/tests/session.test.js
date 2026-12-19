"use strict";
const assert = require("node:assert/strict");
const { test } = require("node:test");
const { createSession, SESSION_SECRET_NAME } = require("../dist/session.js");

function fakeWorld() {
  const calls = [];
  const secrets = new Map();
  const request = async (method, path, body, token) => {
    calls.push({ method, path, body, token });
    if (path === "/api/v1/accounts/login") {
      if (body.username === "knight" && body.password === "correct horse battery")
        return { account_name: "knight", access_token: "acc-1", refresh_token: "ref-1", family_id: "fam-1", access_expires_at_ms: 1, refresh_expires_at_ms: 2 };
      throw new Error("Name or word not accepted.");
    }
    if (path === "/api/v1/accounts/me") {
      if (token === "acc-1") return { account_name: "knight", family_id: "fam-1" };
      throw new Error("Name or word not accepted.");
    }
    if (path === "/api/v1/accounts/logout") return { ok: true };
    throw new Error(`unexpected ${path}`);
  };
  const session = createSession({
    request,
    secretStore: async (name, value) => { secrets.set(name, value); },
    secretLookup: async (name) => secrets.get(name) || null,
    secretClear: async (name) => { secrets.delete(name); },
  });
  return { session, calls, secrets };
}

test("login opens the shell as the member; the refresh token goes to the secret store, never the session face", async () => {
  const { session, secrets } = fakeWorld();
  const member = await session.login("knight", "correct horse battery");
  assert.equal(member.accountName, "knight");
  assert.deepEqual(session.member(), { accountName: "knight", familyId: "fam-1", deviceId: null, joined: false, ageBand: "adult" });
  assert.equal(secrets.get(SESSION_SECRET_NAME), "ref-1");
  assert.equal(await session.hasStoredToken(), true);
  const me = await session.me();
  assert.equal(me.account_name, "knight");
});

test("a bad word is refused and nothing is stored", async () => {
  const { session, secrets } = fakeWorld();
  await assert.rejects(() => session.login("knight", "wrong"), /not accepted/);
  assert.equal(session.member(), null);
  assert.equal(secrets.size, 0);
});

test("logout kills the family at the Core and clears the secret", async () => {
  const { session, calls, secrets } = fakeWorld();
  await session.login("knight", "correct horse battery");
  await session.logout();
  assert.equal(session.member(), null);
  assert.equal(secrets.size, 0);
  const logout = calls.find((call) => call.path === "/api/v1/accounts/logout");
  assert.equal(logout.body.refresh_token, "ref-1");
});

test("restore never pretends: with no live access token the member is signed out", async () => {
  const { session } = fakeWorld();
  assert.equal(await session.restore(), null);
  assert.equal(session.member(), null);
});


/* ---- LOG IN ONCE: join, silent refresh, restore, approve ---- */

function deviceWorld() {
  const calls = [];
  const secrets = new Map();
  const state = {
    refreshToken: null, // the live refresh token; rotation replaces it
    refreshCount: 0,
    join: null,
    approved: false,
    denied: false,
    accessValid: true,
  };
  const request = async (method, path, body, token) => {
    calls.push({ method, path, body, token });
    if (path === "/api/v1/door/device-join") {
      state.join = { join_id: "join-1", user_code: "ABCD2345", poll_secret: "poll-1", device_pubkey: body.device_pubkey };
      return { join_id: "join-1", user_code: "ABCD2345", poll_secret: "poll-1", expires_at_ms: 999999 };
    }
    if (path === "/api/v1/door/device-join/poll") {
      if (!state.approved) return { status: state.denied ? "denied" : "pending" };
      state.refreshToken = "ref-join";
      return {
        status: "approved", account_name: "knight", device_id: "dev-desk",
        access_token: "acc-join", refresh_token: "ref-join", family_id: "fam-join",
        access_expires_at_ms: Date.now() + 900_000, refresh_expires_at_ms: Date.now() + 9_000_000,
      };
    }
    if (path === "/api/v1/accounts/refresh/challenge") {
      if (body.refresh_token !== state.refreshToken) throw new Error("HTTP 401: Name or word not accepted.");
      return { nonce: "bm9uY2UtMQ" };
    }
    if (path === "/api/v1/accounts/refresh") {
      if (body.refresh_token !== state.refreshToken || body.signature !== "sig:bm9uY2UtMQ")
        throw new Error("HTTP 401: Name or word not accepted.");
      state.refreshCount += 1;
      state.refreshToken = `ref-r${state.refreshCount}`;
      return {
        account_name: "knight", device_id: "dev-desk",
        access_token: `acc-r${state.refreshCount}`, refresh_token: state.refreshToken,
        family_id: "fam-join", access_expires_at_ms: Date.now() + 900_000,
        refresh_expires_at_ms: Date.now() + 9_000_000,
      };
    }
    if (path === "/api/v1/accounts/me") {
      if (token && token.startsWith("acc-r")) return { account_name: "knight", family_id: "fam-join" };
      if (!state.accessValid) throw new Error("HTTP 401: Name or word not accepted.");
      if (token && token.startsWith("acc-")) return { account_name: "knight", family_id: "fam-join" };
      throw new Error("HTTP 401: Name or word not accepted.");
    }
    if (path === "/api/v1/accounts/devices/pending") {
      return { pending: [{ join_id: "join-2", user_code: "WXYZ6789", class: "tv", name: "Lounge TV", device_pubkey: "PUB2" }] };
    }
    if (path === "/api/v1/accounts/devices/approve") return { ok: true, device: { id: "dev-tv" } };
    if (path === "/api/v1/accounts/devices/deny") return { ok: true };
    if (path === "/api/v1/accounts/logout") return { ok: true };
    throw new Error(`unexpected ${path}`);
  };
  const deps = {
    request,
    secretStore: async (name, value) => { secrets.set(name, value); },
    secretLookup: async (name) => secrets.get(name) || null,
    secretClear: async (name) => { secrets.delete(name); },
    devicePublicKey: async () => "DESK-PUBKEY",
    deviceSignNonce: async (nonce) => `sig:${nonce}`,
    deviceSignJoin: async (grant) => `grant:${grant.joinId}:${grant.devicePubkey}:${grant.userCode}`,
    deviceName: async () => "megadesk",
  };
  return { calls, secrets, state, deps };
}

test("join: the code is shown, the poll adopts the delivered session once, and this computer stands joined", async () => {
  const world = deviceWorld();
  const session = createSession(world.deps);
  const join = await session.startJoin();
  assert.equal(join.userCode, "ABCD2345");
  const create = world.calls.find((c) => c.path === "/api/v1/door/device-join");
  assert.deepEqual(create.body, { device_pubkey: "DESK-PUBKEY", class: "desktop", name: "megadesk" });
  assert.equal(create.token, null);
  assert.deepEqual(await session.pollJoin(), { status: "pending" });
  world.state.approved = true;
  const outcome = await session.pollJoin();
  assert.equal(outcome.status, "approved");
  assert.equal(session.member().accountName, "knight");
  assert.equal(session.isJoinedDevice(), true);
  assert.equal(world.secrets.get(SESSION_SECRET_NAME), "ref-join");
  assert.equal(world.secrets.get("session-device-id"), "dev-desk");
});

test("silent refresh rotates: challenge, sign, rotate — and the second refresh spends the rotated token", async () => {
  const world = deviceWorld();
  const session = createSession(world.deps);
  await session.startJoin();
  world.state.approved = true;
  await session.pollJoin();
  const first = await session.refresh();
  assert.equal(first.accountName, "knight");
  assert.equal(world.secrets.get(SESSION_SECRET_NAME), "ref-r1");
  const second = await session.refresh();
  assert.equal(second.accountName, "knight");
  assert.equal(world.secrets.get(SESSION_SECRET_NAME), "ref-r2");
  const refreshCalls = world.calls.filter((c) => c.path === "/api/v1/accounts/refresh");
  assert.equal(refreshCalls[0].body.refresh_token, "ref-join");
  assert.equal(refreshCalls[1].body.refresh_token, "ref-r1");
  assert.equal(refreshCalls[0].body.signature, "sig:bm9uY2UtMQ");
});

test("restore after a restart renews from the stored token with no password", async () => {
  const world = deviceWorld();
  const first = createSession(world.deps);
  await first.startJoin();
  world.state.approved = true;
  await first.pollJoin();
  // A restart: a brand-new session object over the same secret store.
  const restarted = createSession(world.deps);
  assert.equal(restarted.member(), null);
  const member = await restarted.restore();
  assert.equal(member.accountName, "knight");
  assert.equal(restarted.isJoinedDevice(), true);
  assert.equal(world.calls.some((c) => c.path === "/api/v1/accounts/login"), false);
});

test("a 401 renews once and retries once", async () => {
  const world = deviceWorld();
  const session = createSession(world.deps);
  await session.startJoin();
  world.state.approved = true;
  await session.pollJoin();
  world.state.accessValid = false; // the access token died early
  const me = await session.me();
  assert.equal(me.account_name, "knight");
  assert.equal(world.state.refreshCount, 1);
  const meCalls = world.calls.filter((c) => c.path === "/api/v1/accounts/me");
  assert.equal(meCalls.length, 2);
  assert.equal(meCalls[0].token, "acc-join");
  assert.equal(meCalls[1].token, "acc-r1");
});

test("the approve surface signs the grant with this device's key in the Core's shape", async () => {
  const world = deviceWorld();
  const session = createSession(world.deps);
  await session.startJoin();
  world.state.approved = true;
  await session.pollJoin();
  const pending = await session.pendingJoins();
  assert.equal(pending.length, 1);
  await session.approveJoin(pending[0]);
  const approve = world.calls.find((c) => c.path === "/api/v1/accounts/devices/approve");
  assert.deepEqual(approve.body, { user_code: "WXYZ6789", signature: "grant:join-2:PUB2:WXYZ6789" });
  await session.denyJoin(pending[0]);
  const deny = world.calls.find((c) => c.path === "/api/v1/accounts/devices/deny");
  assert.deepEqual(deny.body, { user_code: "WXYZ6789" });
});

test("a password sign-in is not a joined-device session", async () => {
  const { session } = fakeWorld();
  await session.login("knight", "correct horse battery");
  assert.equal(session.isJoinedDevice(), false);
});

test("the session hands out authedRequest — the road every desktop face rides", async () => {
  const { session, calls } = fakeWorld();
  await session.login("knight", "correct horse battery");
  assert.equal(typeof session.authedRequest, "function");
  const me = await session.authedRequest("GET", "/api/v1/accounts/me", null);
  assert.equal(me.account_name, "knight");
  const meCall = calls.find((call) => call.path === "/api/v1/accounts/me");
  assert.equal(meCall.token, "acc-1");
});

test("authedRequest renews a dead access token once and retries once", async () => {
  const world = deviceWorld();
  const session = createSession(world.deps);
  await session.startJoin();
  world.state.approved = true;
  await session.pollJoin();
  world.state.accessValid = false; // the access token died early
  const me = await session.authedRequest("GET", "/api/v1/accounts/me", null);
  assert.equal(me.account_name, "knight");
  assert.equal(world.state.refreshCount, 1);
  const meCalls = world.calls.filter((c) => c.path === "/api/v1/accounts/me");
  assert.equal(meCalls.length, 2);
  assert.equal(meCalls[0].token, "acc-join");
  assert.equal(meCalls[1].token, "acc-r1");
});
