// Harp -> Library link (app-gaps brief 9): a link and honest
// words, not a feed — Harp does not play the public shelf, and
// the page must not claim it does.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const page = readFileSync(new URL("../src/pages/HarpPage.jsx", import.meta.url), "utf8");

test("the Harp page links to the Library route", () => {
  assert.match(page, /href="#\/library"/);
  assert.match(page, /Where your music lives/);
});

test("the words are honest: not a feed, and no shelf playback claim", () => {
  assert.match(page, /Harp adds track details and a queue on top\./);
  assert.match(page, /The public shelf's sounds are on the Library page/);
  assert.doesNotMatch(page, /plays the public shelf|play the public shelf/i);
});
