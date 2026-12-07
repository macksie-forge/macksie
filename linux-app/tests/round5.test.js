"use strict";
const assert = require("node:assert/strict");
const { test } = require("node:test");
const fs = require("node:fs");
const path = require("node:path");
const Faces = require("../dist/faces.js");
const ivy = require("../dist/ivy.js");

/* Round 5 (2026-12-07): brass text to purple, Ivy loader stops hammering,
 * toast titles in plain words, unread count fails soft. */
const dist = path.join(__dirname, "..", "dist");
const read = (f) => fs.readFileSync(path.join(dist, f), "utf8");

test("brass text is gone from the shell: --amber and bigpicture hints read in the purple system", () => {
  const css = read("styles.css");
  assert.doesNotMatch(css.match(/--amber:[^;]*;/)[0], /9A7B24/i);
  assert.match(css, /--amber-bg:\s*rgba\(94, 43, 151/);
  const bp = read("bigpicture.css");
  assert.match(bp, /\.bp-hint b \{ color: #5E2B97/);
  assert.match(bp, /\.crown-member\[data-state="in"\] \{ border-color: #5E2B97/);
  assert.doesNotMatch(bp, /\.bp-hint b[^}]*9A7B24/i);
});

test("brass stays on the butterfly/Xu artwork", () => {
  assert.match(read("styles.css"), /--wing:\s*#9A7B24/);
  assert.match(read("shell-pass.css"), /%239A7B24/);
});

test("Ivy feed: no auto-load while a load is running, once loaded, or while a failure stands", () => {
  assert.equal(ivy.shouldAutoLoadFeed({ feedLoaded: false, feedLoading: false, feedError: null }), true);
  assert.equal(ivy.shouldAutoLoadFeed({ feedLoaded: false, feedLoading: true, feedError: null }), false);
  assert.equal(ivy.shouldAutoLoadFeed({ feedLoaded: true, feedLoading: false, feedError: null }), false);
  assert.equal(ivy.shouldAutoLoadFeed({ feedLoaded: false, feedLoading: false, feedError: "HTTP 500" }), false);
  assert.equal(ivy.shouldAutoLoadFeed(null), false);
});

test("Ivy feed: a failing feed is requested once, then waits for Retry (repaint loop simulated)", () => {
  const st = { feedLoaded: false, feedLoading: false, feedError: null };
  let requests = 0;
  const load = () => { requests++; st.feedError = "HTTP 500"; }; // failed load -> repaint -> setup
  for (let repaint = 0; repaint < 1000; repaint++) if (ivy.shouldAutoLoadFeed(st)) load();
  assert.equal(requests, 1);
  st.feedError = null; st.feedLoaded = false; // the Retry button
  for (let repaint = 0; repaint < 1000; repaint++) if (ivy.shouldAutoLoadFeed(st)) load();
  assert.equal(requests, 2);
});

test("Ivy wiring: setup goes through the gate; Retry clears the error before repainting", () => {
  const app = read("app.js");
  assert.match(app, /ivyLogic\(\)\?\.shouldAutoLoadFeed\(ivyState\)\) ivyLoadFeed\(true\)/);
  assert.doesNotMatch(app, /if \(!ivyState\.feedLoaded && !ivyState\.feedLoading\) ivyLoadFeed/);
  assert.match(app, /ivy-retry"\)\?\.addEventListener\("click", \(\) => \{\s*ivyState\.error = null;\s*ivyState\.feedError = null;/);
});

test("toast titles are plain words, with a fallback for unknown kinds", () => {
  assert.equal(Faces.notificationToastTitle("talk"), "New message");
  assert.equal(Faces.notificationToastTitle("friend_request"), "Friend request");
  assert.equal(Faces.notificationToastTitle("planner.reminder"), "Reminder");
  assert.equal(Faces.notificationToastTitle("kin.request"), "Kin alert");
  for (const k of ["wat_is_this", "", null, undefined, 7]) assert.equal(Faces.notificationToastTitle(k), "Notice");
  const app = read("app.js");
  assert.match(app, /FacesLib\.notificationToastTitle\(n\.kind\)/);
  assert.doesNotMatch(app, /n\.summary \|\| n\.kind/);
});

test("inboxUnreadCount fails soft on a non-array /notifications response", () => {
  assert.equal(Faces.notificationUnreadCount(null, { error: "nope" }), 0);
  assert.equal(Faces.notificationUnreadCount(null, "oops"), 0);
  assert.equal(Faces.notificationUnreadCount(null, null), 0);
  assert.equal(Faces.notificationUnreadCount(null, undefined), 0);
  assert.equal(Faces.notificationUnreadCount(null, [{ read: false }, { read: true }, null]), 1);
  assert.equal(Faces.notificationUnreadCount({ unread: 4 }, { bad: 1 }), 4);
  assert.equal(Faces.notificationUnreadCount({ unread: 0 }, []), 0);
  const app = read("app.js");
  assert.match(app, /function inboxUnreadCount\(\) \{\s*return FacesLib\.notificationUnreadCount\(inboxState\.inbox, state\.notifications\);/);
  assert.match(app, /if \(!Array\.isArray\(state\.notifications\)\) return;/);
});
