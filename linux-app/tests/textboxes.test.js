"use strict";
const assert = require("node:assert/strict");
const { test } = require("node:test");
const fs = require("node:fs");
const path = require("node:path");

const app = fs.readFileSync(path.join(__dirname, "../dist/app.js"), "utf8");

/* Run #10 Lane A3 — the text box sweep. Every box a member can type
 * into must carry a visible label in plain words beside it: a
 * <label for="id">, a wrapping <label>, or (for the door's own
 * fields) an aria-label paired with a visible heading. A placeholder
 * alone is not a label — it vanishes the moment typing starts. */
test("every id'd input and textarea in the desktop face has a label", () => {
  const labelSpans = [];
  for (const m of app.matchAll(/<label\b[^>]*>[\s\S]*?<\/label>/g)) {
    labelSpans.push([m.index, m.index + m[0].length]);
  }
  const insideLabel = (idx) => labelSpans.some(([a, b]) => idx >= a && idx < b);
  const missing = [];
  for (const m of app.matchAll(/<(input|textarea|select)\b[^>]*>/g)) {
    const tag = m[0];
    if (/type="hidden"/.test(tag)) continue;
    const id = /id="([^"]+)"/.exec(tag)?.[1];
    if (!id) continue;
    if (id.includes("${")) continue; // dynamic ids ride inside their labels
    if (app.includes(`for="${id}"`)) continue;
    if (insideLabel(m.index)) continue;
    if (/aria-label=/.test(tag)) continue;
    missing.push(id);
  }
  assert.deepEqual(missing, [], `unlabelled boxes: ${missing.join(", ")}`);
});

test("the Plaza post and reply boxes name themselves", () => {
  assert.ok(app.includes('<label for="plaza-post-body">Post</label>'));
  assert.ok(app.includes('<label for="plaza-comment-body">Reply</label>'));
});

test("the file choosers name themselves", () => {
  for (const id of ["vault-file", "lib-photo-file", "lib-file-file", "lib-music-file", "play-upload-file"]) {
    assert.ok(app.includes(`for="${id}"`), `${id} carries a visible label`);
  }
});

test("an empty box is refused in plain words, never a bare code or silence", () => {
  assert.ok(!app.includes('noteEl.textContent = "Required."'), "the bare Required. is gone");
  for (const words of [
    "That box is empty \u2014 write something first, then try again.",
    "Write a comment first \u2014 the comment box is empty.",
    "Write your first comment first \u2014 the box is empty.",
    "Write your post first \u2014 the box is empty.",
    "Write the name they will stand under first \u2014 the box is empty.",
    "Write a line first \u2014 the box is empty.",
    "the To box is empty.",
    "the letter box is empty.",
    "the List name box is empty.",
    "the Words box is empty.",
    "Write something to the meeting first \u2014 the box is empty.",
    "Give the meeting a name first \u2014 the name box is empty.",
    "Give the work a title first \u2014 the Title box is empty.",
  ]) {
    assert.ok(app.includes(words), `refusal words stand: ${words}`);
  }
});
