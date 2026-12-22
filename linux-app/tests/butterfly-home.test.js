"use strict";
const assert = require("node:assert/strict");
const { test } = require("node:test");
const fs = require("node:fs");
const path = require("node:path");

const Faces = require("../dist/faces.js");
const { windowControls } = require("../dist/shell-chrome.js");

const read = (rel) => fs.readFileSync(path.join(__dirname, rel), "utf8");
const close = (a, b) => Math.abs(a - b) < 0.01;

/* FOUNDER FEEDBACK FIX (2026-12-01 ~21:04): "the exit and minimize
 * buttons are gone and where is the butterfly grid? i want it to
 * match the website" — plus ~21:08: "gotta have xu and make him
 * cute." These tests pin the three answers: the Crown's controls
 * stand in the shell's own page and no road hands the window away;
 * the home's lattice is the porch's canonical geometry dressed
 * with the resolved spaces; Xu stands in the Crown and at the
 * home's centre. */

test("the lattice is the porch's canonical geometry: 32 hexagons around the centre", () => {
  const layout = Faces.butterflyLayout();
  assert.equal(layout.viewBox, "0 0 880 560");
  assert.equal(layout.cells.length, 32);
  assert.deepEqual(layout.cells.map((c) => c.n), Array.from({ length: 32 }, (_, i) => i + 1));
  assert.deepEqual(
    { n: layout.centre.n, x: layout.centre.x, y: layout.centre.y, r: layout.centre.r },
    { n: 33, x: 440, y: 286, r: 57 },
  );
  const byN = new Map(layout.cells.map((c) => [c.n, c]));
  // Column-major per wing, the porch's own numbers (entrance
  // public/index.html: colCX / hexCY with S=40, HH=sqrt(3)*40).
  assert.ok(close(byN.get(1).x, 70) && close(byN.get(1).y, 192.641), "space 1 at the left wing's top");
  assert.ok(close(byN.get(16).x, 298) && close(byN.get(16).y, 423.128), "space 16 at the left wing's root");
  assert.ok(close(byN.get(29).x, 582) && close(byN.get(29).y, 215.282), "space 29 opens the right wing");
  assert.ok(close(byN.get(17).x, 810) && close(byN.get(17).y, 192.641), "space 17 at the right wing's shoulder");
  for (const cell of layout.cells) {
    const points = cell.points.split(" ");
    assert.equal(points.length, 6, `space ${cell.n} is a hexagon`);
    assert.ok(close(parseFloat(points[0]), cell.x + 40), `space ${cell.n} starts at its right vertex`);
  }
});

test("every cell carries its space's name in words, split the porch's way", () => {
  assert.deepEqual(Faces.splitSpaceName("Talk"), ["TALK", ""]);
  assert.deepEqual(Faces.splitSpaceName("The Watchpost"), ["THE", "WATCHPOST"]);
  assert.deepEqual(Faces.splitSpaceName("The Commons"), ["THE", "COMMONS"]);
  const { cells } = Faces.butterflyCells(Faces.resolveSpaces(null));
  for (const cell of cells) {
    assert.ok(cell.name.length > 0, `space ${cell.n} is named`);
    assert.equal(cell.nameLines.join(" ").replace(/\s+/g, " ").trim(), cell.name.toUpperCase());
    assert.ok(cell.nameSize >= 7.2 && cell.nameSize <= 10.5, `space ${cell.n}'s name fits its hexagon`);
  }
});

test("doors on the lattice are exactly the SPACES table's routes; non-doors are honest", () => {
  const { cells, centre } = Faces.butterflyCells(Faces.resolveSpaces(null));
  const tableDoors = Faces.SPACES.filter((s) => s.n !== 33 && s.route).length;
  assert.equal(cells.filter((c) => c.door).length, tableDoors);
  const byN = new Map(cells.map((c) => [c.n, c]));
  assert.equal(byN.get(1).route, "#/talk");
  assert.equal(byN.get(5).route, "#/ward/patronage", "a framed ward is still a door: it opens inside the shell now");
  // 2026-12-18: Dù (22) is the settings door and Office took Watchpost's number (24).
  for (const n of [23, 25, 26, 28, 29]) {
    assert.equal(byN.get(n).door, false, `space ${n} is not a door`);
    assert.equal(byN.get(n).route, null);
  }
  assert.equal(byN.get(27).door, true, "Sentry (space 27) is a door now");
  assert.equal(byN.get(27).route, "#/sentry");
  assert.match(centre.name, /Centre/);
  assert.match(centre.line, /heaven and hell/i, "the centre circle is Heaven and Hell, in words");
});

test("the member's arrangement draws on the lattice: quiet, pinned, a hung kit's name", () => {
  const layout = { spaces: { 3: { kit: "kart-kit" }, 9: { quiet: true }, 12: { pinned: true } } };
  const kits = { "kart-kit": { id: "kart-kit", name: "Kingdom Kart", route: "#/games", face: "Kart" } };
  const { cells } = Faces.butterflyCells(Faces.resolveSpaces(layout, kits));
  const byN = new Map(cells.map((c) => [c.n, c]));
  assert.equal(byN.get(3).hungKitName, "Kingdom Kart", "the hung kit's name stands with its space");
  assert.equal(byN.get(9).quiet, true);
  assert.equal(byN.get(12).pinned, true);
  assert.equal(byN.get(22).quiet, false, "Dù's post is never quieted by a layout");
});

test("the framed wards are one named list, and the shell frames them, never surrenders the window", () => {
  // Notes, Calls and Passwords joined the framed rooms (2026-12-19);
  // Tavern, the chat rooms (space 10), joined them (lane Tavern, 2026-12-22);
  // Commons, the knowledge commons (space 14), joined them (lane Commons, 2026-12-22).
  assert.equal(Faces.INTEGRATED_WARDS.length, 23);
  assert.ok(Faces.INTEGRATED_WARDS.includes("tavern"));
  assert.ok(Faces.INTEGRATED_WARDS.includes("commons"));
  for (const added of ["notes", "calls", "passwords", "texts", "teddy", "docs", "sheets", "slides"]) assert.ok(Faces.INTEGRATED_WARDS.includes(added));
  for (const slug of Faces.INTEGRATED_WARDS) {
    assert.equal(Faces.integratedWardSlug(`ward/${slug}`), slug);
    assert.equal(Faces.wardFrameSrc(slug), `/ui/index.html#/${slug}`);
  }
  assert.equal(Faces.integratedWardSlug("ward/portrait"), null, "Portrait is a shell face, not a framed ward");
  assert.equal(Faces.integratedWardSlug("ward/vault"), null);
  assert.equal(Faces.integratedWardSlug("home"), null);
  const app = read("../dist/app.js");
  assert.ok(
    !/window\.location\.href\s*=\s*`\/ui\/index\.html/.test(app),
    "the whole-window road to /ui: the trap: is gone from the shell",
  );
  assert.match(app, /renderWardFrame/, "the framed-ward face stands in the shell");
  assert.match(app, /class="ward-frame"/, "the room stands in a frame inside the page");
});
test("a framed ward fills the page; the room itself says what it does (UI v2)", () => {
  const app = read("../dist/app.js");
  const frame = app.slice(app.indexOf("function renderWardFrame"), app.indexOf("function standSpaceDetail"));
  assert.match(frame, /ward-frame--full/, "the room fills the page");
  assert.doesNotMatch(frame, /MINIMIZE|FULLSCREEN/, "no stale window-control note above the room");
  assert.doesNotMatch(frame, /page-title/, "no second title above the room's own");
});

test("the home renders the lattice, not only the card grid", () => {
  const app = read("../dist/app.js");
  assert.match(app, /function renderButterflyHome\(\)/, "the lattice renderer stands");
  assert.match(app, /renderButterflyHome\(\)\}/, "the home (renderManor) opens on the lattice");
  assert.match(app, /bfly-centre/, "the centre circle stands on the home");
  assert.match(app, /Heaven and Hell/, "the centre is named in words on the home");
  // Founder 2026-12-16 (UI v2): the home greets the member in one quiet line; no "Via Lactea" title clutter.
  assert.match(app, /<h1 class="page-title home-greet">\$\{escapeHtml\(homeGreeting\(\)\)\}<\/h1>/, "the home heading is the greeting");
  assert.match(app, /Pick a space to open it\./, "one plain sentence under it");
  assert.ok(!app.includes("Your butterfly</h1>"), "the old heading is gone");
});

test("the Crown's window controls stand in the shell's page, in words", () => {
  const html = read("../dist/index.html");
  for (const control of windowControls()) {
    assert.ok(html.includes(`id="${control.id}"`), `${control.id} stands in the shell page`);
    assert.ok(html.includes(`>${control.word}<`), `${control.word} is written on its button`);
  }
  assert.match(html, /id="sys-fullscreen-word">FULLSCREEN</, "the fullscreen word names what the click does");
});

test("Xu stands in the Crown and at the home's centre: one sleek mark (founder 2026-12-16)", () => {
  const html = read("../dist/index.html");
  assert.ok(html.includes('id="xu-symbol"'), "Xu is drawn once, in the shell's own defs");
  const symbol = html.slice(html.indexOf('id="xu-symbol"'), html.indexOf("</symbol>"));
  assert.match(symbol, /url\(#xu-up\)/, "Xu's upper wings wear the light violet");
  assert.match(symbol, /url\(#xu-low\)/, "Xu's lower wings wear the deep violet");
  assert.ok(!/xu-eye|xu-smile|xu-cheek/.test(html), "no cartoon face: Xu is a mark now");
  const crown = html.slice(html.indexOf('id="crown-butterfly"'), html.indexOf('id="crown-butterfly"') + 2600);
  assert.ok(crown.includes('href="#xu-symbol"'), "the Crown's standing anchor is Xu himself");
  assert.match(crown, /Xu, your butterfly/, "the anchor names Xu in words");
  const app = read("../dist/app.js");
  assert.ok(
    app.includes('href="#xu-symbol" width="100" height="100"'),
    "Xu rests at the home lattice's centre, at his own size: a <use> of a <symbol> defaults to 100% of the viewport, which threw him huge into the corner on his first night (seen live 2026-12-01)",
  );
  assert.match(app, /sixteen apps in four wings, around the Centre/, "the home says who Xu is, in words (aria label)");
});

test("wave 2 faces stand in the shell: the hand flip, the grouping manager, search, the picker", () => {
  const app = read("../dist/app.js");
  // The stack flip: cards turn by hand in the space detail, and
  // the word for it says nothing rotates on its own.
  assert.match(app, /function spaceCardStandingHtml\(/, "one card of a stack renders in words");
  assert.match(app, /data-space-flip/, "the flip control stands");
  assert.match(app, /nothing here rotates on its own/, "the flip is by hand, said in words");
  assert.match(app, /groupingsById/, "the shell resolves stacks from the member's groupings");
  // The grouping manager inside Arrange my butterfly.
  assert.match(app, /data-grouping-create/, "a grouping can be made in the Arrange door");
  assert.match(app, /data-grouping-save/, "a grouping can be renamed and re-filled there");
  assert.match(app, /data-grouping-remove/, "a grouping can be removed there");
  assert.match(app, /data-arrange-stack-add/, "a grouping can be put on its space's stack there");
  // The unified search face and the first-run picker face.
  assert.match(app, /route === "search"/, "the search face has its route");
  assert.match(app, /function renderSearchFace\(\)/, "the search face renders");
  assert.match(app, /unifiedSearch/, "the search face reads the one search heart");
  assert.match(app, /route === "picker"/, "the picker face has its route");
  assert.match(app, /function renderPickerFace\(\)/, "the picker face renders");
  assert.match(app, /pickerBlankArrangement/, "begin-blank rides the picker's own heart");
  assert.match(app, /pickerHouseArrangement/, "the house set and the skip ride the picker's own heart");
  assert.match(app, /href="#\/picker"/, "the first-run invitation leads to the picker");
});
