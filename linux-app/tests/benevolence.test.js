"use strict";
// Gifts (space 5): the Benevolence boards face at #/ward/benevolence — read-only.
// Contract: core/src/routes/benevolence.rs (list_boards, board_cards).
const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const vm = require("node:vm");
const Faces = require("../dist/faces.js");
const app = fs.readFileSync(path.join(__dirname, "..", "dist", "app.js"), "utf8");

const fnSrc = (name) => {
  const a = app.indexOf(`function ${name}(`);
  assert.ok(a > 0, name);
  const b = app.indexOf("\n}\n", a);
  return app.slice(a, b + 3);
};
const asyncFnSrc = (name) => {
  const a = app.indexOf(`async function ${name}(`);
  assert.ok(a > 0, name);
  return app.slice(a, app.indexOf("\n}\n", a) + 3);
};

const BOARDS = { places: [
  { place: "Riverside", open: 2, cards: 3, unmet_needs: 1 },
  { place: "Hilltop", open: 0, cards: 1, unmet_needs: 0 },
] };
const BOARD = {
  place: "Riverside", words: "Benevolence records and witnesses help between people.",
  emergency: "This board is neighbors, not rescue. If someone is in danger, call emergency services first.",
  unmet_needs: 1,
  cards: [
    { id: "c1", author: "ann", board: "Riverside", hearth: null, kind: "offer", title: "Fresh bread <b>", words: "Two loaves, Fridays.", band: "errand", risky: false, risk_note: null, state: "open" },
    { id: "c2", author: "bob", board: "Riverside", hearth: { id: "h", name: "Oak Hearth", state: "proven" }, kind: "ask", title: "A ladder", words: "", band: "task", risky: true, risk_note: "Risky work: stated is not certified.", state: "answered" },
  ],
  composted: [{ id: "c3", author: "cy", kind: "ask", title: "Old ask", words: "gone", band: "day", state: "composted" }],
};

// Build the face's functions in a vm with the real helpers and a stubbed Faces/fetch layer.
function harness({ boards = BOARDS, board = BOARD, failList = false, failBoard = false } = {}) {
  const calls = [];
  const page = { html: "" };
  const faces = {
    benevolenceBoards: async () => { calls.push("boards"); if (failList) throw new Error('Core returned HTTP 500: {"error":"the store is down"}'); return Faces.benevolenceBoardsView(boards); },
    benevolenceBoard: async (p) => { calls.push("board:" + p); if (failBoard) throw new Error("Core returned HTTP 404: No such board."); return Faces.benevolenceBoardView(board); },
  };
  const src = [
    fnSrc("escapeHtml"), fnSrc("emptyStateHtml"), fnSrc("emptyHintHtml"), fnSrc("playCleanError"),
    fnSrc("bbLoading"), fnSrc("benevolenceCardHtml"), fnSrc("renderBenevolenceFace"),
    asyncFnSrc("loadBenevolenceFace"), asyncFnSrc("openBenevolenceBoard"),
    `let benevolenceState = { list: null, board: null, openPlace: "", loading: false, failed: false, boardLoading: false, error: null, note: "", noteTone: "" };`,
    `globalThis.__s = () => benevolenceState;`,
  ].join("\n");
  const ctx = {
    FacesLib: Faces, dp0Faces: () => faces,
    bbRepaint: (_r, renderFn) => { page.html = renderFn(); },
    bindBenevolenceFace: () => {},
  };
  ctx.globalThis = ctx;
  vm.createContext(ctx);
  vm.runInContext(src, ctx);
  return { ctx, page, calls, run: (code) => vm.runInContext(code, ctx) };
}

test("benevolence: the pure views read the Core's own boards shape", () => {
  const list = Faces.benevolenceBoardsView(BOARDS);
  assert.deepEqual(list, [
    { place: "Riverside", open: 2, cards: 3, unmetNeeds: 1 },
    { place: "Hilltop", open: 0, cards: 1, unmetNeeds: 0 },
  ]);
  assert.deepEqual(Faces.benevolenceBoardsView(null), []);
  assert.deepEqual(Faces.benevolenceBoardsView({}), []);
  const b = Faces.benevolenceBoardView(BOARD);
  assert.equal(b.place, "Riverside");
  assert.equal(b.cards[0].kind, "offer");
  assert.equal(b.cards[1].kind, "ask");
  assert.equal(b.cards[1].state, "answered");
  assert.equal(b.cards[1].hearthName, "Oak Hearth");
  assert.equal(b.cards[1].riskNote, "Risky work: stated is not certified.");
  assert.equal(b.composted.length, 1);
  assert.equal(b.unmetNeeds, 1);
  assert.equal(Faces.benevolenceBoardView(null), null);
});

test("benevolence: the faces layer reads the two read-only endpoints, place encoded", async () => {
  const calls = [];
  const faces = Faces.createFaces({
    authedRequest: async (method, p, body) => { calls.push([method, p, body]); return p.endsWith("/boards") ? BOARDS : BOARD; },
    rawRequest: async () => { throw new Error("no raw"); },
  });
  assert.equal((await faces.benevolenceBoards()).length, 2);
  assert.equal((await faces.benevolenceBoard("Rock & Roll/Ave")).place, "Riverside");
  assert.deepEqual(calls, [
    ["GET", "/api/v1/benevolence/boards", null],
    ["GET", "/api/v1/benevolence/boards/Rock%20%26%20Roll%2FAve", null],
  ]);
});

test("benevolence: registered in the ward registry, the rail, the route chain and the system bar", () => {
  assert.match(app, /\["benevolence", "Benevolence", "Space 5 · The Gifts — Offers & Asks by Place", "\\u2740", "Offers & Asks"\]/);
  // UI v2: the rail names the space (Gifts) and opens its board
  assert.match(app, /\["benevolence", "Gifts", "Offers and asks near you", "\\u2740", "#\/ward\/benevolence", false\]/);
  assert.match(app, /route === "ward\/benevolence"\) pageChanged = setPageHtml\(el, routine, renderBenevolenceFace\(\)/);
  assert.match(app, /route === "ward\/benevolence"\) bindBenevolenceFace\(\)/);
  assert.match(app, /route === "ward\/benevolence" \? "Benevolence — Space 5"/);
  // the face is native: it must come before the generic ward fallthrough
  assert.ok(app.indexOf('route === "ward/benevolence") pageChanged = setPageHtml') < app.indexOf('route.startsWith("ward/")) pageChanged = setPageHtml(el, routine, renderWard'));
  assert.ok(!Faces.INTEGRATED_WARDS.includes("benevolence"), "a native face, not a framed React room");
});

test("benevolence: space 5 still opens Patronage and also reaches the boards face", () => {
  const five = Faces.spaceByNumber(5);
  assert.equal(five.route, "#/ward/patronage");
  assert.deepEqual(five.also.map((a) => a.route), ["#/ward/benevolence"]);
  assert.match(app, /It has another room: /);
  assert.equal(Faces.SPACES.filter((s) => s.route).length, 26, "no new space; the door count is unchanged since Sentry became a door (space 27)");
});

test("benevolence: the boards list names itself, shows the Core's counts, and has labelled buttons", async () => {
  const h = harness();
  h.page.html = h.run("renderBenevolenceFace()");
  assert.doesNotMatch(h.page.html, /SPACE \d+/, "no numbered space labels (UI v2)");
  assert.match(h.page.html, /<h1 class="page-title ward-title">Gifts<\/h1>/);
  assert.match(h.page.html, /offers and asks of time, talent, and treasure, sorted by place/);
  assert.match(h.page.html, /are loading/, "loading is said in words");
  await h.run("loadBenevolenceFace()");
  assert.match(h.page.html, /Riverside/);
  assert.match(h.page.html, /2 open · 3 cards in all · 1 unmet need\b/);
  assert.match(h.page.html, /0 open · 1 card in all · 0 unmet needs/);
  assert.match(h.page.html, />Open the board for Riverside</);
  assert.match(h.page.html, /posting from this face is not built yet/);
  assert.match(h.page.html, /href="#\/ward\/patronage"/);
  assert.doesNotMatch(h.page.html, /<textarea|<input/, "read-only: no posting controls");
});

test("benevolence: opening a board shows each card's kind, text and state, escaped", async () => {
  const h = harness();
  await h.run("loadBenevolenceFace()");
  await h.run(`openBenevolenceBoard("Riverside")`);
  assert.deepEqual(h.calls, ["boards", "board:Riverside"]);
  const html = h.page.html;
  assert.match(html, /<span class="badge neutral">offer<\/span><span class="badge info">open<\/span>/);
  assert.match(html, /<span class="badge neutral">ask<\/span><span class="badge info">answered<\/span>/);
  assert.match(html, /Fresh bread &lt;b&gt;/, "card text is escaped");
  assert.doesNotMatch(html, /Fresh bread <b>/);
  assert.match(html, /Two loaves, Fridays\./);
  assert.match(html, /Risky work: stated is not certified\./);
  assert.match(html, /neighbors, not rescue/);
  assert.match(html, /Cards that have lapsed/);
  assert.match(html, /1 need has gone unmet/);
  assert.match(html, /id="benevolence-back">Back to all boards</);
});

test("benevolence: an empty list and an empty board say so in words", async () => {
  const empty = harness({ boards: { places: [] } });
  await empty.run("loadBenevolenceFace()");
  assert.match(empty.page.html, /No boards stand yet/);
  const bare = harness({ board: { place: "Hilltop", cards: [], composted: [], unmet_needs: 0 } });
  await bare.run("loadBenevolenceFace()");
  await bare.run(`openBenevolenceBoard("Hilltop")`);
  assert.match(bare.page.html, /No cards stand on this board just now/);
});

test("benevolence: failures are spoken, never a dead end", async () => {
  const down = harness({ failList: true });
  await down.run("loadBenevolenceFace()");
  assert.match(down.page.html, /The boards could not be read just now\. the store is down/);
  assert.doesNotMatch(down.page.html, /could not be fetched/, "the Core's reason is said once, not twice");
  assert.match(down.page.html, /href="#\/ward\/patronage"/, "a way onward stays on the page");
  const bad = harness({ failBoard: true });
  await bad.run("loadBenevolenceFace()");
  await bad.run(`openBenevolenceBoard("Nowhere")`);
  assert.match(bad.page.html, /The board for Nowhere could not be read just now\. No such board\./);
  assert.match(bad.page.html, /Open the board for Riverside/, "the boards list is still there to go back to");
});
