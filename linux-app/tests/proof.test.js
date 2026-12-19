"use strict";
const assert = require("node:assert/strict");
const { test } = require("node:test");
const fs = require("node:fs");
const path = require("node:path");

const P = require("../dist/proof.js");
const Faces = require("../dist/faces.js");
const read = (rel) => fs.readFileSync(path.join(__dirname, rel), "utf8");
const app = read("../dist/app.js");
const css = read("../dist/beauty.css");

test("the top of Proof carries the one plain sentence", () => {
  assert.equal(P.PROOF_SENTENCE, "People bring claims here. Together we find the proof and stamp the answer.");
  assert.ok(app.includes("P.PROOF_SENTENCE"));
});

test("the grid is 33: Proof is an app attached to the Plaza, not grid space 35", () => {
  const lattice = Faces.butterflyCells(Faces.resolveSpaces(null));
  assert.equal(lattice.cells.length, 32);
  assert.equal(lattice.centre.n, 33);
  assert.equal(lattice.tail, undefined);
  assert.equal(lattice.tail2, undefined);
  assert.ok(Faces.ATTACHED_APPS.some((a) => a.name === "Proof" && a.route === "#/proof"));
  assert.ok(app.includes('href="#/proof">Proof'), "the Plaza links to Proof");
  assert.ok(!app.includes("Space 35") && !app.includes("lattice.tail2"));
  assert.match(app, /sixteen apps in four wings, around the Centre/);
  // The home draws the 16 (founder 2026-12-18); the 33 stay beneath as routes.
  const home = Faces.butterfly16Cells(Faces.resolveSpaces(null));
  assert.equal(home.cells.length, 16);
  assert.equal(new Set(home.cells.map((c) => c.n)).size, 16);
});

test("a claim needs words; a Plaza post carries itself in", () => {
  assert.equal(P.claimBody({ text: "  " }).error, "Write the claim first: \"Is it true that…?\"");
  assert.deepEqual(P.claimBody({ text: " Is it true? " }).body, { text: "Is it true?" });
  const carried = P.claimBody({ text: "", plaza_post_id: "p1", context: "the post" });
  assert.deepEqual(carried.body, { text: "", context: "the post", plaza_post_id: "p1" });
  assert.match(P.claimBody({ text: "x".repeat(501) }).error, /500/);
});

test("evidence is labelled by kind and carries a link or words", () => {
  assert.deepEqual(P.PROOF_KINDS.map((k) => k.name), ["Original source", "News report", "Document", "Photo", "Someone's post"]);
  assert.match(P.evidenceBody({ kind: "rumor", url: "https://a.b" }).error, /kind/);
  assert.match(P.evidenceBody({ kind: "photo" }).error, /link/);
  assert.match(P.evidenceBody({ kind: "photo", url: "javascript:alert(1)" }).error, /http/);
  assert.deepEqual(P.evidenceBody({ kind: "document", url: "https://a.b/x", note: " the study " }).body, { kind: "document", note: "the study", url: "https://a.b/x" });
  assert.equal(P.kindLabel("news_report"), "News report");
});

test("no source, no stamp: the stamp body needs key evidence and a real verdict", () => {
  assert.match(P.stampBody({ verdict: "TRUE", key_evidence: [] }).error, /No source, no stamp/);
  assert.match(P.stampBody({ verdict: "MAYBE", key_evidence: ["e"] }).error, /verdict/);
  assert.deepEqual(P.stampBody({ verdict: "false", key_evidence: ["e1"], note: " plain " }).body, { verdict: "FALSE", key_evidence: ["e1"], note: "plain" });
  assert.deepEqual(P.PROOF_VERDICTS, ["TRUE", "FALSE", "MIXED", "UNPROVEN", "OUTDATED"]);
});

test("reopening takes new evidence in the same act", () => {
  assert.match(P.reopenBody({ kind: "photo" }).error, /link/);
  assert.deepEqual(P.reopenBody({ kind: "photo", url: "https://a.b" }).body, { evidence: { kind: "photo", note: "", url: "https://a.b" } });
});

test("the people's count keeps the poll's fixed order and never sorts by votes", () => {
  const people = { voters: 4, true: 1, false: 3, mixed: 0, unproven: 0 };
  assert.deepEqual(P.peopleRows(people).map((r) => r.label), ["True", "False", "Mixed", "Unproven"]);
  assert.deepEqual(P.peopleRows(people).map((r) => r.percent), [25, 75, 0, 0]);
  assert.equal(P.peopleWords(people), "4 people have voted · True 1 · False 3 · Mixed 0 · Unproven 0");
  assert.equal(P.peopleWords({ voters: 0 }), "No votes yet.");
});

test("stamp and count can disagree, and both stay visible", () => {
  const stamp = { verdict: "TRUE", stamped_by: "knight", stamped_at_unix: 1797200000 };
  assert.equal(P.stampWords(stamp), "TRUE · stamped by knight on 13 Dec 2026");
  assert.equal(P.disagrees(stamp, { voters: 3, true: 1, false: 2 }), true);
  assert.equal(P.disagrees(stamp, { voters: 3, true: 3, false: 0 }), false);
  assert.equal(P.disagrees({ verdict: "OUTDATED" }, { voters: 3, true: 3 }), false);
  assert.match(P.historyWords({ ...stamp, reopened_at_unix: 1797300000, reopened_by: "page" }), /reopened 15 Dec 2026 by page/);
  assert.match(P.historyWords(stamp), /standing$/);
});

test("lists are time-ordered only", () => {
  const claims = [{ claim_id: "a", created_at_unix: 1, evidence_count: 99 }, { claim_id: "b", created_at_unix: 3 }, { claim_id: "c", created_at_unix: 2 }];
  assert.deepEqual(P.newestFirst(claims).map((c) => c.claim_id), ["b", "c", "a"]);
  assert.equal(P.statusWords({ status: "gathering", ever_stamped: true }), "Reopened — gathering again");
  assert.equal(P.verdictTag({ stamp: null }), "GATHERING");
});

test("the claim page: evidence newest-first as the Core sent it, solid marks as counts, vote shut until evidence", () => {
  assert.ok(app.includes("function renderProofFace"));
  assert.ok(app.includes("c.vote_unlocked") && app.includes("proof-locked"));
  assert.ok(app.includes("A solid mark never moves a piece."));
  // The face never re-sorts evidence: no sort call inside the Proof block.
  const block = app.slice(app.indexOf("Proof — the fact-checking app"), app.indexOf("function bindMailFace"));
  assert.ok(!/\.sort\(/.test(block), "Proof's face sorts nothing");
  assert.ok(block.includes("The stamp") && block.includes("The people's count"));
});

test("purple law: no teal and no brass in Proof's styles; reduced motion respected", () => {
  const block = css.slice(css.indexOf("Proof (space 35)"));
  assert.ok(block.length > 400);
  assert.ok(!/#0{2}[89a-f][0-9a-f]{3}|teal|#2[0-9a-f]{2}8[0-9a-f]{2}|gold|brass|#c9a/i.test(block), "no teal or brass hues");
  assert.ok(/prefers-reduced-motion: reduce/.test(block));
  const colours = block.match(/#[0-9a-fA-F]{6}\b/g) || [];
  const allowed = new Set(["#1B0B33", "#5E2B97", "#B38AE6", "#F3ECFB", "#EDE4F7", "#FFFFFF", "#0A0A10", "#3B1A66", "#6B5A85"].map((c) => c.toLowerCase()));
  for (const c of colours) assert.ok(allowed.has(c.toLowerCase()), `${c} is in the purple/black/white family`);
});

test("the face is routed, railed, titled, and the script is loaded", () => {
  assert.ok(app.includes('route === "proof" || route === "proof/book" || route.startsWith("proof/")'));
  assert.ok(app.includes('"#/proof"'));
  assert.ok(app.includes('? "Proof"'));
  assert.ok(read("../dist/index.html").includes('src="proof.js"'));
});

test("proof.js shares the page with tally.js and the other scripts without a clash (browser-style load)", () => {
  const vm = require("node:vm");
  const ctx = vm.createContext({ window: {}, console });
  // Plain scripts in one global scope, in index.html's order: a repeated top-level
  // const (MONTHS, newestFirst…) would throw here, as it did in the browser.
  for (const file of ["tally.js", "proof.js"]) vm.runInContext(read(`../dist/${file}`), ctx, { filename: file });
  assert.equal(ctx.window.ProofLib.PROOF_SENTENCE, "People bring claims here. Together we find the proof and stamp the answer.");
  assert.ok(ctx.window.TallyLib.TALLY_SENTENCE);
  const html = read("../dist/index.html");
  assert.ok(html.indexOf('src="tally.js"') < html.indexOf('src="proof.js"'));
});
