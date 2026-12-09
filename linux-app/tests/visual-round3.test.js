"use strict";
// Round 3 (2026-12-07): the leftovers from round 2 — the shell's plain-hint
// empties, the Play freeze, the Play host/join buttons, and the React pages'
// stray green and brass. Pinned at the source so a later pass cannot undo it.
const test = require("node:test");
const assert = require("node:assert");
const fs = require("node:fs");
const path = require("node:path");

const dist = path.join(__dirname, "..", "dist");
const frontend = path.join(__dirname, "..", "..", "frontend", "src");
const read = (...p) => fs.readFileSync(path.join(...p), "utf8");

/** The text of one top-level `function name(` in app.js, up to the next top-level function. */
function fnBody(src, name) {
  const start = src.search(new RegExp(`^(?:async )?function ${name}\\(`, "m"));
  assert.ok(start >= 0, `${name} not found`);
  const rest = src.slice(start + 1);
  const next = rest.search(/^(?:async )?function \w+\(/m);
  return next < 0 ? src.slice(start) : src.slice(start, start + 1 + next);
}

test("shell faces use the designed empty state, and only the desktop-3 faces still carry plain hint empties", () => {
  const app = read(dist, "app.js");
  assert.match(app, /function emptyHintHtml\(sentenceHtml\)/);
  // the faces converted this round, each by name
  for (const face of ["renderPlaySearchResults", "renderSyncFace", "plannerCalendarHtml", "renderKnowFace", "renderRoomsFace",
    "commonsThreadHtml", "renderCommonsFace", "renderShopsFace", "renderMeetingsFace", "renderWorkbenchFace",
    "renderFairFace", "renderSearchFace", "renderArrangeFace", "renderMailFace"]) {
    assert.match(fnBody(app, face), /emptyHintHtml\(/, `${face} should use the designed empty state`);
  }
  // any plain `<p class="hint">No …/Nothing …</p>` left must live in a desktop-3 face
  const left = [];
  const lines = app.split("\n");
  let current = "";
  for (const line of lines) {
    const m = line.match(/^(?:async )?function (\w+)\(/);
    if (m) current = m[1];
    if (/<p class="hint">(?:No |Nothing |Type a name)/.test(line)) left.push(current);
  }
  const desktop3 = new Set(["renderTalkFace", "renderCentreFace", "renderSavesSection", "kartFactsHtml", "arenaFactsHtml", "renderLanternFace"]);
  assert.deepStrictEqual(left.filter((f) => !desktop3.has(f)), []);
});

test("the shell's empty sentences are unchanged by the conversion", () => {
  const app = read(dist, "app.js");
  for (const words of ["No mesh peers are known to this Core right now.", "Nothing stands on that day.",
    "No posts stand on this board yet.", "No lines stand in the kept stretch yet.",
    "No one has spoken here yet. The first word opens the thread.", "No businesses stand in this list.",
    "Nothing stands on this shop's shelf.", "No words stand in this meeting yet.", "No work stands on the board.",
    "No papers rest here.", "No houses stand.", "No storage stands offered.", "No compute stands offered.",
    "Your box stands empty. No letters have landed yet.", "No groupings yet — make the first one below."]) {
    assert.ok(app.includes(words), words);
  }
});

test("Play no longer restarts a failed load from its own repaint (the #/games freeze)", () => {
  const app = read(dist, "app.js");
  assert.match(fnBody(app, "refreshPlay"), /bindPlay\(route, true\)/);
  const bind = fnBody(app, "bindPlay");
  assert.match(bind, /function bindPlay\(route, repainted = false\)/);
  assert.match(bind, /!repainted\) playLoadLibrary\(\)/);
  assert.match(bind, /if \(!repainted\) playLoadShelf/);
  assert.match(bind, /bindSavesSection\(repainted\)/);
  assert.match(fnBody(app, "bindSavesSection"), /!repainted\) loadSavesSection\(\)/);
});

test("the Play host / join / board buttons are styled, not bare browser buttons", () => {
  const css = read(dist, "bigpicture.css");
  assert.match(css, /\.bp-dialog-actions > button\s*\{[^}]*var\(--gold\)|\.bp-dialog-actions > button:hover[^}]*var\(--gold\)/);
  assert.match(css, /\.bp-dialog-actions > button\s*\{[^}]*border-radius:\s*6px/);
});

test("the React pages carry no green accent chrome and no brass text", () => {
  for (const f of ["PatronagePage", "MeleePage"]) assert.doesNotMatch(read(frontend, "styles", `${f}.css`), /#1E7B34/i, f);
  assert.doesNotMatch(read(frontend, "styles", "SanctuaryPage.css"), /accent-color:\s*#1E7B34/i);
  assert.match(read(frontend, "styles", "tokens.css"), /--m-amber:\s*#4A5550/);
  for (const f of ["CourtPage", "PlazaPage", "PortraitPage"]) assert.doesNotMatch(read(frontend, "styles", `${f}.css`), /#9A7B24/i, f);
  // hairlines on the pages were white on white
  for (const f of ["ChroniclePage", "ForgePage", "MeleePage", "PatronagePage", "SentinelPage", "TreasuryPage", "VaultPage"]) {
    assert.doesNotMatch(read(frontend, "styles", `${f}.css`), /solid #FFFFFF/i, f);
  }
  // an error line never wears the "saved" green
  assert.match(read(frontend, "styles", "room.css"), /\.portrait-saved\[role="alert"\]\s*\{\s*color:\s*var\(--m-red\)/);
});

test("the pages with their own empties wear Xu and the shared wash; their sentences stand", () => {
  for (const f of ["Court", "Guild", "Sentinel", "Treasury", "Chronicle", "Sanctuary", "Portrait", "Com"]) {
    assert.match(read(frontend, "pages", `${f}Page.jsx`), /<XuMark \/>/, f);
  }
  for (const f of ["Forge", "Saves", "Vault", "Patronage", "Dashboard"]) {
    assert.match(read(frontend, "pages", `${f}Page.jsx`), /<XuEmpty className="xu-empty--compact"/, f);
  }
  assert.match(read(frontend, "pages", "IvyFeed.jsx"), /<XuEmpty className="ivy-empty"/);
  const css = read(frontend, "styles", "room.css");
  assert.match(css, /\.court-empty, \.guild-empty, \.sentinel-empty/);
  assert.match(css, /dashed var\(--m-wash-line\)/);
  assert.match(read(frontend, "pages", "ChroniclePage.jsx"), /A blank page in your history\./);
  assert.match(read(frontend, "pages", "ForgePage.jsx"), /No public repos stand in this Forge yet\./);
});

test("the Chronicle and Sanctuary primaries are the purple accent, not ink", () => {
  assert.match(read(frontend, "styles", "ChroniclePage.css"), /\.chronicle-primary[^}]*background: var\(--m-gold\)/);
  assert.match(read(frontend, "styles", "SanctuaryPage.css"), /\.sanctuary-save[^}]*background: var\(--m-gold\)/);
});
