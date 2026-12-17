// Aerial (Phase 8): the split — Ivy is videos only, Aerial is
// live TV with the member's own login; the face's views carry
// names and refs, never an address or a credential.
"use strict";
const { test } = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const faces = require("../dist/faces.js");

test("the channels view carries names and refs only", () => {
  const view = faces.aerialChannelsView({
    configured: true,
    channels: [
      { ref_id: "c0", name: "Channel One", group: "News", logo: "" },
      { ref_id: "c1", name: "Channel Two", group: "News", logo: "" },
    ],
  });
  assert.equal(view.configured, true);
  assert.equal(view.channels[0].refId, "c0");
  assert.equal(view.channels[1].group, "News");
  const unconfigured = faces.aerialChannelsView({ configured: false, words: "Aerial has no TV login yet.", channels: [] });
  assert.equal(unconfigured.configured, false);
});

test("the guide view shapes now and next", () => {
  const view = faces.aerialGuideView({ listings: [{ title: "Now Playing", start: "20:00", end: "21:00" }] });
  assert.equal(view.listings[0].title, "Now Playing");
});

test("Ivy's words carry no TV claim, and the rail leads to Aerial in-app", () => {
  const ivy = faces.SPACES.find((s) => s.n === 11);
  assert.doesNotMatch(ivy.line, /IPTV/);
  const app = fs.readFileSync(path.join(__dirname, "..", "dist", "app.js"), "utf8");
  assert.match(app, /\["aerial", "Aerial", "Live TV with your own TV login"/); // UI v2 short rail line
  assert.match(app, /"#\/aerial", false\]/);
  assert.doesNotMatch(app, /\["iptv", "IPTV"/);
  assert.match(app, /function renderAerialFace\(\)/);
});
