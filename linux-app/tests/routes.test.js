"use strict";
const assert = require("node:assert/strict");
const { test } = require("node:test");
const fs = require("node:fs");
const path = require("node:path");

/* Lane C (2026-12-03): no dead doors. Every literal in-app link in
 * the desktop's own scripts must name a route the shell's router
 * actually handles — a link that falls through to the home page is
 * a door that opens the wrong room. (Found live: the Vault face's
 * "Review access" links pointed at #/portrait, which no branch of
 * the router knows; the Portrait face stands at #/ward/portrait.) */

const read = (rel) => fs.readFileSync(path.join(__dirname, rel), "utf8");

function routerHandles(appJs, route) {
  if (route === "" || route === "home") return true;
  if (route.startsWith("games/") || route.startsWith("ward/")) return true;
  // A literal branch in render(): route === "<route>".
  return appJs.includes(`route === "${route}"`);
}

test("every literal #/ link in the desktop scripts resolves in the router", () => {
  const appJs = read("../dist/app.js");
  const scripts = ["../dist/app.js", "../dist/faces.js", "../dist/play.js", "../dist/session.js", "../dist/core-state.js", "../dist/shell-chrome.js"];
  const seen = new Set();
  for (const rel of scripts) {
    const src = read(rel);
    for (const m of src.matchAll(/href="#\/([a-z0-9/_-]*)"/g)) seen.add(m[1]);
    for (const m of src.matchAll(/location\.hash = `#\/([a-z0-9/_-]*)`/g)) seen.add(m[1]);
  }
  assert.ok(seen.size > 10, "the scan actually found the app's links");
  for (const route of seen) {
    const base = route.replace(/\/$/, "");
    assert.ok(routerHandles(appJs, base), `#/${route} is linked but the router has no branch for it`);
  }
});

test("the Vault's Portrait links stand at the Portrait face's own route", () => {
  const appJs = read("../dist/app.js");
  assert.ok(!appJs.includes('href="#/portrait"'), "no bare #/portrait links remain");
  assert.ok(appJs.includes('href="#/ward/portrait"'), "the Portrait face is linked at #/ward/portrait");
});
