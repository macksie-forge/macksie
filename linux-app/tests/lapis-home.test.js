"use strict";
const assert = require("node:assert/strict");
const { test } = require("node:test");
const fs = require("node:fs");
const path = require("node:path");

const Faces = require("../dist/faces.js");

const read = (rel) => fs.readFileSync(path.join(__dirname, rel), "utf8");
const app = read("../dist/app.js");
const lapis = read("../dist/lapis.css");
const index = read("../dist/index.html");

/* UI-OVERHAUL LANE (brief 2026-12-21): the lapis butterfly is the
 * master reference. These tests pin the home's lapis grid (two wings
 * of eight hexes, the centre disc clear of every tile), the plain
 * sign-in sentences, the end of the typing lag (no backdrop blur, no
 * endless home animation), and the Library's stop on failure. */

/** Pull one top-level function out of app.js and make it callable. */
function appFunction(name) {
  const start = app.indexOf(`function ${name}(`);
  assert.ok(start >= 0, `${name} is in app.js`);
  const open = app.indexOf("{", start);
  let depth = 0;
  let end = open;
  for (; end < app.length; end += 1) {
    if (app[end] === "{") depth += 1;
    else if (app[end] === "}") { depth -= 1; if (depth === 0) break; }
  }
  return new Function(`${app.slice(start, end + 1)}; return ${name};`)();
}

function polygonsOverlap(a, b) {
  for (const poly of [a, b]) {
    for (let i = 0; i < poly.length; i += 1) {
      const [x1, y1] = poly[i];
      const [x2, y2] = poly[(i + 1) % poly.length];
      const nx = y2 - y1;
      const ny = x1 - x2;
      const project = (p) => p.map(([x, y]) => x * nx + y * ny);
      const pa = project(a);
      const pb = project(b);
      if (Math.max(...pa) <= Math.min(...pb) + 0.5 || Math.max(...pb) <= Math.min(...pa) + 0.5) return false;
    }
  }
  return true;
}

for (const narrow of [false, true]) {
  const width = narrow ? "phone" : "desktop";

  test(`lapis home (${width}): sixteen tiles in two wings of eight, four lobes of four`, () => {
    const layout = Faces.lapisHomeLayout(narrow);
    assert.equal(layout.cells.length, 16);
    assert.equal(layout.narrow, narrow);
    const bySide = { left: 0, right: 0 };
    for (const cell of layout.cells) bySide[cell.x < layout.centre.x ? "left" : "right"] += 1;
    assert.deepEqual(bySide, { left: 8, right: 8 });
    assert.equal(layout.wings.length, 4);
    for (const wing of layout.wings) assert.match(wing.d, /^M[\d.\- ,]+C/);
    assert.match(layout.viewBox, /^-?[\d.]+ -?[\d.]+ [\d.]+ [\d.]+$/);
  });

  test(`lapis home (${width}): no tile overlaps another, none covers the centre disc`, () => {
    const layout = Faces.lapisHomeLayout(narrow);
    const hexes = layout.cells.map((c) => c.points.split(" ").map((p) => p.split(",").map(Number)));
    for (const h of hexes) assert.equal(h.length, 6);
    for (let i = 0; i < hexes.length; i += 1) {
      for (let j = i + 1; j < hexes.length; j += 1) {
        assert.equal(polygonsOverlap(hexes[i], hexes[j]), false, `tiles ${i} and ${j} overlap`);
      }
    }
    for (const c of layout.cells) {
      const gap = Math.hypot(c.x - layout.centre.x, c.y - layout.centre.y);
      assert.ok(gap > layout.centre.r + layout.hexRadius * 0.85, `a tile sits on the centre disc (${gap})`);
    }
  });

  test(`lapis home (${width}): every tile is a door to one of the sixteen apps`, () => {
    const { cells } = Faces.lapisHomeCells(undefined, narrow);
    const doors = cells.filter((c) => c.route);
    assert.equal(doors.length, 16);
    assert.equal(new Set(doors.map((c) => c.route)).size, 16);
    for (const c of doors) assert.match(c.route, /^#\//);
  });
}

test("the home draws the lapis grid with the centre and the Round Table under it", () => {
  assert.ok(app.includes('class="bfly-grid lapis-grid'));
  assert.ok(app.includes("FacesLib.lapisHomeCells(resolvedSpaces(), narrow)"));
  assert.ok(app.includes('href="#/centre"'));
  assert.ok(app.includes("The Round Table keeps Macksie fair: reports, holds and appeals, in the open."));
  assert.ok(app.includes("Open the Round Table"));
  assert.ok(index.includes('href="lapis.css"'), "lapis.css is linked");
  assert.ok(index.indexOf('href="lapis.css"') > index.indexOf('href="v2.css"'), "lapis.css comes last");
});

test("typing lag: no backdrop blur anywhere, no endless animation on the home", () => {
  assert.match(lapis, /backdrop-filter:\s*none\s*!important/);
  assert.match(lapis, /\.home \*,[^{]*\.bfly-grid \*\s*\{[^}]*animation:\s*none/);
});

test("lapis colours: violet anchor, lavender wash, no teal", () => {
  assert.ok(lapis.includes("#5E2B97"));
  assert.ok(lapis.includes("#EDE5F7"));
  const css = lapis.replace(/\/\*[\s\S]*?\*\//g, "");
  assert.doesNotMatch(css, /\bteal\b|#008080|#14b8a6|#0d9488|#2dd4bf/i);
});

test("sign-in errors are plain sentences, never raw JSON", () => {
  const plain = appFunction("plainSignInError");
  const refused = new Error('Core returned HTTP 401: {"error":"Name or word not accepted."}');
  assert.equal(plain(refused, "login"), "That name and password do not match. Check both and try again.");
  assert.equal(plain(refused, "join"), "This computer could not start joining. Sign in with your name and password instead.");
  assert.equal(plain(refused, "save"), "That name could not be saved. Try a different name.");
  assert.equal(plain(new Error("Core returned HTTP 429: {\"error\":\"Too many attempts\"}"), "login"),
    "Too many tries in a row. Wait a minute, then try again.");
  assert.equal(plain(new Error("Core returned HTTP 409: {\"error\":\"taken\"}"), "save"), "That name is taken. Pick another one.");
  assert.equal(plain(new TypeError("Failed to fetch"), "login"),
    "Macksie is not answering on this computer right now. Try again in a moment.");
  assert.equal(plain(new Error("Core returned HTTP 500: {}"), "login"),
    "Something went wrong on this computer's Macksie. Try again in a moment.");
  for (const out of [plain(refused), plain(new Error("HTTP 400: {\"x\":1}"))]) assert.doesNotMatch(out, /[{}]/);
});

test("room errors speak plain words and let the Core's own sentences through", () => {
  const words = appFunction("plainCoreWords");
  assert.equal(words("Core returned HTTP 403: {\"error\":\"Only members can open this.\"}"), "Only members can open this.");
  assert.equal(words("Core returned HTTP 502: <html>bad gateway</html>"),
    "Something went wrong on this computer's Macksie. Try again in a moment.");
  assert.equal(words("TypeError: Failed to fetch"), "Macksie is not answering on this computer right now. Try again in a moment.");
  assert.equal(words("Core returned HTTP 400: {\"code\":7}"), "This room could not open just now. Try again in a moment.");
});

test("the sign-in dialog is a real form: Enter submits, typing only clears the old error", () => {
  assert.ok(app.includes('id="dp0-login-form"'));
  assert.ok(app.includes('id="dp0-login-go"'));
  assert.ok(app.includes("Type your name first."));
  assert.ok(app.includes("Type your password too."));
});

test("the Library stops asking after a failure and offers Try again", () => {
  assert.ok(app.includes('id="lib-retry"'));
  assert.match(app, /libraryState\.failed && libraryState\.asked === want/);
});

test("the website home is built from the app's own butterfly and is current", () => {
  const { execFileSync } = require("node:child_process");
  const kit = path.join(__dirname, "..", "..", "web", "lapis-home");
  const out = execFileSync(process.execPath, [path.join(kit, "build.mjs"), "--check"], { encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] });
  assert.match(out, /is current/);
  const html = fs.readFileSync(path.join(kit, "index.html"), "utf8");
  assert.equal((html.match(/class="bfly-hex lz-tile door"/g) || []).length, 32, "sixteen tiles, drawn for wide and for phone");
  assert.doesNotMatch(html, /<script/i, "the website home needs no script");
  assert.doesNotMatch(html.replace(/<!--[\s\S]*?-->/g, ""), /\u2014/);
  assert.ok(!/href="\/enter/.test(html), "Sign in never goes to the Scroll");
});
