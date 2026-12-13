"use strict";
// No-login build: the troll walks in with no screen, is saved with a name and a password, and a pass
// file or link opens without anyone typing its secret.
const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const { createSession } = require("../dist/session.js");
const { parsePass } = require("../dist/passfile.js");
const app = fs.readFileSync(path.join(__dirname, "..", "dist", "app.js"), "utf8");

const TROLL = {
  account_name: "troll:moth-0a1b2c", display_name: "troll:moth-0a1b2c", troll: true,
  device_id: "dev-1", access_token: "a1", refresh_token: "r1", family_id: "f1",
  access_expires_at_ms: 9_000_000, refresh_expires_at_ms: 99_000_000,
};

function harness({ secrets = new Map(), fail = {} } = {}) {
  const calls = [];
  const changes = [];
  const session = createSession({
    now: () => 1_000_000,
    secretStore: async (n, v) => { secrets.set(n, v); },
    secretLookup: async (n) => secrets.get(n) || null,
    secretClear: async (n) => { secrets.delete(n); },
    devicePublicKey: async () => "SPKI-KEY",
    deviceSignNonce: async (nonce) => "signed:" + nonce,
    onChange: (m) => changes.push(m),
    request: async (method, p, body, token) => {
      calls.push({ method, path: p, body, token });
      if (fail[p]) throw new Error(fail[p]);
      if (p === "/api/v1/accounts/troll/challenge") return { nonce: "N1" };
      if (p === "/api/v1/accounts/troll") return TROLL;
      if (p === "/api/v1/accounts/troll/save") return { account_name: TROLL.account_name, display_name: "bramble", troll: false };
      throw new Error("unscripted " + p);
    },
  });
  return { session, calls, changes, secrets };
}

test("with no account the computer walks in as a troll on its own key, asking the person nothing", async () => {
  const { session, calls, secrets } = harness();
  const member = await session.enterTroll();
  assert.equal(member.troll, true);
  assert.equal(member.accountName, TROLL.account_name);
  assert.equal(member.joined, true, "a troll renews itself quietly");
  assert.deepEqual(calls[1].body, { device_pubkey: "SPKI-KEY", nonce: "N1", signature: "signed:N1" });
  assert.equal(secrets.get("session-account-name"), TROLL.account_name);
});

test("a computer that remembers a member stays signed out instead", async () => {
  const { session, calls } = harness({ secrets: new Map([["session-account-name", "knight"]]) });
  assert.equal(await session.enterTroll(), null);
  assert.equal(calls.length, 0);
});

test("a Core that refuses (saved account, old Core, offline) leaves the app signed out, quietly", async () => {
  const { session } = harness({ fail: { "/api/v1/accounts/troll/challenge": "Core returned HTTP 404" } });
  assert.equal(await session.enterTroll(), null);
});

test("saving sends a name and a password and nothing else; the session carries on under the new name", async () => {
  const { session, calls, changes } = harness();
  await session.enterTroll();
  const member = await session.saveTroll({ name: " bramble ", password: "a long enough passphrase" });
  assert.deepEqual(calls.at(-1).body, { name: "bramble", password: "a long enough passphrase" });
  assert.equal(calls.at(-1).token, "a1");
  assert.equal(member.troll, undefined);
  assert.equal(member.displayName, "bramble");
  assert.equal(member.accountName, TROLL.account_name, "the key never changes, so nothing is left behind");
  assert.equal(changes.at(-1).displayName, "bramble");
  assert.equal(session.accessToken(), "a1");
});

const NOW = 1_000_000_000_000;
const PASS = { v: 1, kind: "member", pass_id: "ps_1", node: "", seat: "bo", secret: "A".repeat(43), issued: 1, expires: NOW / 1000 + 60, issuer: "ann" };
const link = (p) => "macksie://pass#" + Buffer.from(JSON.stringify(p)).toString("base64url");

test("a pass reads from the file, the app link and the web link alike", () => {
  const want = { seat: "bo", secret: PASS.secret, expiresAtMs: NOW + 60_000 };
  assert.deepEqual(parsePass(JSON.stringify(PASS, null, 2), NOW), want);
  assert.deepEqual(parsePass(link(PASS), NOW), want);
  assert.deepEqual(parsePass(link(PASS).replace("macksie://pass", "https://macksie.com/pass"), NOW), want);
});

test("anything else is refused whole, and no refusal repeats the secret", () => {
  const bad = [
    "", "hello", "macksie://pass#%%%", "{}", JSON.stringify({ ...PASS, v: 2 }),
    JSON.stringify({ ...PASS, seat: "<img>" }), JSON.stringify({ ...PASS, secret: "short" }),
    JSON.stringify({ ...PASS, expires: "soon" }), "x".repeat(20000), "https://evil.example/pass#abc",
    JSON.stringify({ ...PASS, expires: NOW / 1000 }),
  ];
  for (const input of bad) {
    assert.throws(() => parsePass(input, NOW), (error) => {
      assert.ok(!error.message.includes(PASS.secret));
      return true;
    }, input.slice(0, 40));
  }
});

test("the shell walks in at start, asks before spending a pass, and offers the save as name and password only", () => {
  assert.match(app, /restore\(\)\s*\.then\(\(member\) => member \|\| dp0\.session\.enterTroll\(\)\)/);
  const save = app.slice(app.indexOf("function dp0SaveDialog("), app.indexOf("function dp0PassDialog("));
  assert.equal((save.match(/<input /g) || []).length, 2);
  assert.ok(!/type="email"|consent/i.test(save));
  const offer = app.slice(app.indexOf("function dp0OfferPass("), app.indexOf("function dp0ListenForPasses("));
  assert.match(offer, /Open a pass for \$\{escapeHtml\(pass\.seat\)\}\?/);
  assert.ok(offer.indexOf("#dp0-offer-open\").addEventListener") < offer.indexOf("beginActivation"), "only the button spends it");
});
