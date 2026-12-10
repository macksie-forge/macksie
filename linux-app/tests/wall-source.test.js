// Wall kit source label (app-gaps brief 7): each kit says where it
// comes from — the Forge repo commit it was published from and its
// source fingerprint — with the honesty sentence that this is not
// a signature.
"use strict";
const { test } = require("node:test");
const assert = require("node:assert/strict");
const faces = require("../dist/faces.js");

const KIT = {
  id: "lantern",
  name: "Lantern",
  one_word: "Browse",
  version: "1.2",
  maker: "knight",
  tier: "house",
  tier_words: "Made in the house.",
  open: true,
  price: "",
  binding: { kind: "space", space: 4 },
  source: { recipe_repo_head: "abc1234def567890", fingerprint: "9f2c41aa88bb77cc66dd55ee44ff33" },
};

test("kitView carries the source fields off the wire shape", () => {
  const view = faces.kitView(KIT, [], {});
  assert.equal(view.sourceHead, "abc1234def567890");
  assert.equal(view.sourceFingerprint, "9f2c41aa88bb77cc66dd55ee44ff33");
});

test("the source line shortens head and fingerprint, title keeps them whole", () => {
  const view = faces.kitView(KIT, [], {});
  const words = faces.kitSourceWords(view);
  assert.match(words.text, /commit abc1234/);
  assert.match(words.text, /fingerprint 9f2c41aa88bb…/);
  assert.match(words.title, /abc1234def567890/);
  assert.match(words.title, /9f2c41aa88bb77cc66dd55ee44ff33/);
});

test("a kit with no repo head says so, never a blank", () => {
  const bare = { ...KIT, source: { recipe_repo_head: null, fingerprint: "9f2c41aa88bb77cc66dd55ee44ff33" } };
  const words = faces.kitSourceWords(faces.kitView(bare, [], {}));
  assert.match(words.text, /Not built from a Forge repo/);
  assert.match(words.text, /9f2c41aa88bb…/);
});

test("the honesty sentence names what the label is not", () => {
  assert.match(faces.KIT_SOURCE_HONESTY, /not a signature/);
  assert.match(faces.KIT_SOURCE_HONESTY, /kit signing is not built yet/);
});
