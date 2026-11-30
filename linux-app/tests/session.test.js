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
  assert.deepEqual(session.member(), { accountName: "knight", familyId: "fam-1" });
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
