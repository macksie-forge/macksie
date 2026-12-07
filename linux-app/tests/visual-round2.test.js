"use strict";
// Round 2 (2026-12-07): the room interiors in the purple system.
// These pin the craft so a later pass cannot quietly undo it.
const test = require("node:test");
const assert = require("node:assert");
const fs = require("node:fs");
const path = require("node:path");

const dist = path.join(__dirname, "..", "dist");
const frontend = path.join(__dirname, "..", "..", "frontend", "src");
const read = (...p) => fs.readFileSync(path.join(...p), "utf8");
const walk = (dir) => fs.readdirSync(dir, { withFileTypes: true }).flatMap((e) => (e.isDirectory() ? walk(path.join(dir, e.name)) : [path.join(dir, e.name)]));

test("the framed React rooms carry no teal either — purple is the one accent", () => {
  const offenders = walk(frontend)
    .filter((f) => /\.(css|jsx?|html)$/.test(f))
    .filter((f) => /#0F6657|#0B5448|#094538|15, ?102, ?87/i.test(fs.readFileSync(f, "utf8")));
  assert.deepStrictEqual(offenders, []);
  assert.match(read(frontend, "styles", "tokens.css"), /--m-gold:\s*#5E2B97/);
});

test("the rooms share one stylesheet that carries the spacing scale, the tile, and reduced motion", () => {
  const css = read(frontend, "styles", "room.css");
  for (const step of ["--m-s1", "--m-s2", "--m-s3", "--m-s4", "--m-s5"]) assert.ok(css.includes(step) || read(frontend, "styles", "tokens.css").includes(step));
  assert.match(read(frontend, "styles", "tokens.css"), /--m-s1:\s*4px[\s\S]*--m-s2:\s*8px[\s\S]*--m-s3:\s*12px[\s\S]*--m-s4:\s*16px[\s\S]*--m-s5:\s*24px/);
  assert.match(css, /prefers-reduced-motion:\s*no-preference/);
  assert.match(css, /prefers-reduced-motion:\s*reduce/);
  assert.match(read(frontend, "main.jsx"), /styles\/room\.css/);
});

test("Herald, Harp, Plaza and Ivy empty states are designed (Xu + the room's sentence), not bare lines", () => {
  for (const page of ["HeraldPage", "HarpPage", "PlazaPage", "IvyPage"]) {
    const src = read(frontend, "pages", `${page}.jsx`);
    assert.match(src, /import XuEmpty from "..\/components\/XuEmpty"/, page);
    assert.match(src, /<XuEmpty|<Empty /, page);
  }
  assert.doesNotMatch(read(frontend, "pages", "HarpPage.jsx"), /<p className="harp-empty">/);
  assert.doesNotMatch(read(frontend, "pages", "IvyPage.jsx"), /<div className="ivy-empty">/);
  // the room's own sentences stand unchanged
  assert.match(read(frontend, "pages", "HarpPage.jsx"), /Search to discover shows from Podcast Index\./);
  assert.match(read(frontend, "pages", "PlazaPage.jsx"), /Found the first signed local topic\./);
});

test("Xu in the React rooms is the shell's drawing, brass only on him", () => {
  const xu = read(frontend, "components", "XuEmpty.jsx");
  for (const n of ['cx="29" cy="36" rx="21" ry="13"', 'cx="45.5" cy="49" r="3.2"', "M45.5 57 Q50 61.5 54.5 57"]) assert.ok(xu.includes(n), n);
  const shell = read(dist, "index.html");
  for (const n of ['cx="29" cy="36" rx="21" ry="13"', 'cx="45.5" cy="49" r="3.2"', "M45.5 57 Q50 61.5 54.5 57"]) assert.ok(shell.includes(n), n);
});

test("the shell's Library, Plaza wall and Play boards use designed empty states with the sentences unchanged", () => {
  const app = read(dist, "app.js");
  assert.doesNotMatch(app, /<div class="empty">\$\{escapeHtml\(summary\.(pictures|files|music)\.words\)\}<\/div>/);
  assert.match(app, /emptyStateHtml\(summary\.pictures\.words, "", "compact"\)/);
  assert.match(app, /emptyStateHtml\(emptyWords, "", "compact"\)/);
  assert.match(app, /No races yet on this track\./);
  assert.doesNotMatch(app, /<p class="hint">No (races|matches) yet/);
});

test("the Crown's focus ring is the system's, not the old dark Big Picture box", () => {
  const css = read(dist, "bigpicture.css");
  assert.doesNotMatch(css, /rgba\(0, 0, 0, 0\.85\)/);
  assert.match(css, /#crown-butterfly\.bp-focused/);
  assert.doesNotMatch(css.slice(css.indexOf(".bp-focused::before"), css.indexOf("/* Elements clipped")), /#9A7B24|text-shadow/);
});

test("the desktop shell's room craft sits on the 4/8/12/16/24 scale and waits for reduced motion", () => {
  const css = read(dist, "bigpicture.css");
  assert.match(css, /--s1: 4px; --s2: 8px; --s3: 12px; --s4: 16px; --s5: 24px;/);
  assert.match(css, /@media \(prefers-reduced-motion: no-preference\)[\s\S]*xu-rest/);
  assert.match(css, /\.empty-state\.compact/);
});
