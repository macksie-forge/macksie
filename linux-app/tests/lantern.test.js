"use strict";
const assert = require("node:assert/strict");
const { test } = require("node:test");

/* Lantern (Run #3, Lane 4): the built-in browser's pure heart.
 * These tests pin the founder's link-opening ranking, the search
 * wiring the audit actually found, and the Tor rules — including
 * the honest transport gap. No fake Tor: where the transport is
 * missing, the plan must say so. */

const Lantern = require("../dist/lantern.js");

test("bare words are a search; a host-shaped word is an address", () => {
  assert.equal(Lantern.normalizeInput("hello world").kind, "search");
  assert.equal(Lantern.normalizeInput("example.org/page").kind, "url");
  assert.equal(Lantern.normalizeInput("example.org/page").url, "https://example.org/page");
  assert.equal(Lantern.normalizeInput("  ").kind, "empty");
});

test("default search is Macksie's own search face (the engine the audit found)", () => {
  const plan = Lantern.planOpen("crestview bakery", {});
  assert.equal(plan.chosen, "macksie-search");
  assert.equal(plan.steps[0].route, "#/search");
  assert.equal(plan.steps[0].query, "crestview bakery");
});

test("the ranking stands in order: native window, then opt-in stream, then iframe, then proxy", () => {
  const plan = Lantern.planOpen("https://example.org/page", { remoteOptIn: true, iframeAllowed: true });
  assert.deepEqual(plan.steps.map((s) => s.how), ["native-window", "remote-stream", "iframe", "proxy"]);
  assert.equal(plan.chosen, "native-window");
});

test("remote streaming is absent unless the member opted in", () => {
  const plan = Lantern.planOpen("https://example.org/page", { iframeAllowed: true });
  assert.ok(!plan.steps.some((s) => s.how === "remote-stream"));
});

test("the iframe road appears only when the page is known to allow framing", () => {
  const plan = Lantern.planOpen("https://example.org/page", {});
  assert.ok(!plan.steps.some((s) => s.how === "iframe"));
});

test("a signed-in-looking page is never offered the proxy", () => {
  for (const url of [
    "https://example.org/account",
    "https://example.org/login",
    "https://example.org/page?token=abc123",
    "https://example.org/oauth/callback?code=xyz",
  ]) {
    const plan = Lantern.planOpen(url, {});
    assert.ok(!plan.steps.some((s) => s.how === "proxy"), url);
    assert.match(plan.note, /never proxied/);
  }
});

test("the proxy road, when offered, names that the Core proxy is not built yet", () => {
  const plan = Lantern.planOpen("https://example.org/public", {});
  const proxy = plan.steps.find((s) => s.how === "proxy");
  assert.ok(proxy);
  assert.equal(proxy.available, false);
  assert.match(proxy.whyUnavailable, /not built into the Core yet/);
});

test(".onion refuses outside Tor mode", () => {
  const plan = Lantern.planOpen("http://abcdef.onion/page", {});
  assert.equal(plan.chosen, null);
  assert.match(plan.refused, /Tor mode/);
});

test(".onion inside Tor mode is planned as Tor — and the missing transport is named", () => {
  const plan = Lantern.planOpen("http://abcdef.onion/page", { torMode: true });
  assert.equal(plan.chosen, "tor-onion");
  assert.equal(plan.transport, "missing");
  assert.match(plan.note, /does not|not.*travel|no Tor program/i);
});

test("a Tor window never falls back to a direct connection for clearnet", () => {
  const plan = Lantern.planOpen("https://example.org/page", { torMode: true });
  assert.equal(plan.chosen, "tor-clearnet");
  assert.equal(plan.transport, "missing");
  assert.ok(!plan.steps.some((s) => s.how === "native-window"));
});

test("Macksie addresses refuse Tor mode and open in the normal signed-in window", () => {
  const plan = Lantern.planOpen("https://macksie.com/plaza", { torMode: true });
  assert.equal(plan.chosen, "native-window");
  assert.match(plan.note, /never travel over Tor/);
});

test("the Tor context carries no Macksie sign-in", () => {
  const ctx = Lantern.torContext();
  assert.equal(ctx.carriesMacksieAuth, false);
  assert.equal(ctx.separate, true);
  assert.equal(ctx.cookiesPersist, false);
});

test("Tor-mode words search Ahmia", () => {
  const plan = Lantern.planOpen("hidden wiki", { torMode: true });
  assert.equal(plan.chosen, "ahmia");
  assert.equal(plan.steps[0].url, "https://ahmia.fi/search/?q=hidden%20wiki");
});

test("an in-app door opens inside Macksie", () => {
  const plan = Lantern.planOpen("#/commons", {});
  assert.equal(plan.chosen, "in-app-route");
  assert.equal(plan.steps[0].route, "#/commons");
});

test("the honesty words say plainly that no Tor program is installed", () => {
  assert.match(Lantern.TOR_HONESTY, /no Tor program is installed/);
  assert.match(Lantern.TOR_HONESTY, /carries no Macksie sign-in/);
});
