// Shops standing sentence (app-gaps brief 6a): every shop page
// says, in plain words, that Macksie does not take payment — and
// no fee/tax/refund wording ever stands beside it.
"use strict";
const { test } = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const faces = require("../dist/faces.js");

test("the standing sentence says the whole honest shape", () => {
  assert.match(faces.PAYMENT_WORDS, /Macksie does not take payment/);
  assert.match(faces.PAYMENT_WORDS, /an ask/);
  assert.match(faces.PAYMENT_WORDS, /settle up between yourselves/);
  assert.match(faces.PAYMENT_WORDS, /takes no cut/);
});

test("the sentence carries no fee, tax, refund or checkout words", () => {
  assert.doesNotMatch(faces.PAYMENT_WORDS, /fee|tax|refund|checkout|commission/i);
});

test("the Shops face renders the sentence on the list and the shelf", () => {
  const app = fs.readFileSync(path.join(__dirname, "..", "dist", "app.js"), "utf8");
  const shopsFace = app.slice(app.indexOf("function renderShopsFace()"), app.indexOf("async function loadShopsFace()"));
  const placements = shopsFace.split("PAYMENT_WORDS").length - 1;
  assert.ok(placements >= 2, `standing sentence placed on both views (found ${placements})`);
});

test("shopView carries the seller's payment words (brief 6b)", () => {
  const view = faces.shopView({
    member: "dame",
    sign: "Dame's Shelf",
    open: true,
    pay_words: "Cash at pickup.",
    listings: [],
  });
  assert.equal(view.payWords, "Cash at pickup.");
  const bare = faces.shopView({ member: "dame", sign: "S", open: true, listings: [] });
  assert.equal(bare.payWords, "");
});

test("the shop page shows the words as plain text, never a control", () => {
  const app = fs.readFileSync(path.join(__dirname, "..", "dist", "app.js"), "utf8");
  const shopsFace = app.slice(app.indexOf("function renderShopsFace()"), app.indexOf("async function loadShopsFace()"));
  assert.match(shopsFace, /likes to be paid, in their own words/);
  assert.doesNotMatch(shopsFace, /payWords[^<]*<button|payWords[^<]*<a /);
});
